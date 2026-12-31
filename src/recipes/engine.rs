//! The drawing engine of chart recipes: Vega and Vega-Lite (BSD-3-Clause, `assets/vega/`) inside QuickJS, on a thread of its own.
//!
//! A recipe comes from outside, so the engine has nothing to misuse: QuickJS holds no file, network, process or browser function; the
//! loader Vega asks for data refuses every address; `eval` and `Function` are taken away before a recipe is read, and a recipe's
//! expressions are walked by Vega's own interpreter, never compiled. Memory, stack and time are limited. An engine that ran into a
//! limit is thrown away.

use super::shapes::{self, Picture};
use crate::charts::layout::Measure;
use crate::charts::pdf::PdfMeasure;
use rquickjs_core::{CatchResultExt, Context, Ctx, Function, Runtime};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const BOOT: &str = include_str!("../../assets/vega/boot.js");
const VEGA: &str = include_str!("../../assets/vega/vega.min.js");
const VEGA_LITE: &str = include_str!("../../assets/vega/vega-lite.min.js");
const INTERPRETER: &str = include_str!("../../assets/vega/vega-interpreter.js");
const HOST: &str = include_str!("../../assets/vega/host.js");

/// The most memory a recipe may take.
const MEMORY: usize = 384 << 20;
const STACK: usize = 6 << 20;
const THREAD_STACK: usize = 16 << 20;
/// A recipe that is not drawn by then is given up.
pub const TIME_LIMIT: Duration = Duration::from_secs(20);
/// The engine's memory is given back after this long without a recipe to draw.
const IDLE: Duration = Duration::from_secs(30);

/// What the engine draws. Each has a thread and a script engine of its own, so that neither waits for the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Chart recipes: Vega and Vega-Lite, for text that comes from outside.
    Recipe,
    /// The app's own ready-made designs (`crate::designs`).
    Design,
}

impl Kind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::Recipe => "recipe",
            Kind::Design => "design",
        }
    }

    fn scripts(self) -> &'static [&'static str] {
        match self {
            Kind::Recipe => &[BOOT, VEGA, VEGA_LITE, INTERPRETER, HOST],
            Kind::Design => &[crate::designs::DISTRICTS, crate::designs::ICONS, crate::designs::SCRIPT, crate::designs::EVERYDAY],
        }
    }

    fn no_engine(self) -> String {
        format!("The {} engine could not start. Close other programs to free memory, then try again.", self.name())
    }
}

enum Ask {
    /// Calls a function of the scripts and hands back its answer as it is.
    Tell(&'static str, String, Sender<Result<String, String>>),
    Draw(String, Box<dyn FnOnce(Result<Picture, String>) + Send>),
}

type Queue = Mutex<Option<Sender<Ask>>>;

fn queue(kind: Kind) -> &'static Queue {
    static QUEUES: OnceLock<[Queue; 2]> = OnceLock::new();
    let q = QUEUES.get_or_init(Default::default);
    match kind {
        Kind::Recipe => &q[0],
        Kind::Design => &q[1],
    }
}

/// Hands `ask` to the engine's thread, which is started on first use (and again if it ever stopped).
fn send(kind: Kind, mut ask: Ask) -> Result<(), String> {
    let mut q = queue(kind).lock().unwrap_or_else(|p| p.into_inner());
    for _ in 0..2 {
        if let Some(tx) = q.as_ref() {
            match tx.send(ask) {
                Ok(()) => return Ok(()),
                Err(back) => ask = back.0,
            }
        }
        let (tx, rx) = channel();
        std::thread::Builder::new().name(format!("chart {}s", kind.name())).stack_size(THREAD_STACK).spawn(move || work(kind, rx)).map_err(|_| kind.no_engine())?;
        *q = Some(tx);
    }
    Err(kind.no_engine())
}

/// What the recipe reads and what is missing, as the engine's JSON answer.
pub fn inspect(text: &str) -> Result<String, String> {
    tell(Kind::Recipe, "recipeInspect", text.to_string())
}

/// The JSON answer of one of the scripts' functions. Waits for it.
pub fn tell(kind: Kind, function: &'static str, text: String) -> Result<String, String> {
    let (tx, rx) = channel();
    send(kind, Ask::Tell(function, text, tx))?;
    rx.recv().unwrap_or_else(|_| Err(kind.no_engine()))
}

/// Draws a recipe or a design; `request` is the engine's JSON question. Waits for the drawing.
pub fn draw(kind: Kind, request: String) -> Result<Picture, String> {
    let (tx, rx) = channel();
    draw_then(kind, request, move |p| {
        let _ = tx.send(p);
    });
    rx.recv().unwrap_or_else(|_| Err(kind.no_engine()))
}

/// Draws without waiting: `then` gets the drawing, on the engine's thread.
pub fn draw_then(kind: Kind, request: String, then: impl FnOnce(Result<Picture, String>) + Send + 'static) {
    // when the engine cannot start, the question is dropped and the caller's channel says so
    let _ = send(kind, Ask::Draw(request, Box::new(then)));
}

fn work(kind: Kind, rx: Receiver<Ask>) {
    let mut engine: Option<Engine> = None;
    loop {
        let ask = match engine {
            Some(_) => match rx.recv_timeout(IDLE) {
                Ok(a) => a,
                Err(RecvTimeoutError::Timeout) => {
                    engine = None;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match rx.recv() {
                Ok(a) => a,
                Err(_) => return,
            },
        };
        let mut run = |function: &str, text: &str| -> Result<(String, Rc<PdfMeasure>), String> {
            if engine.is_none() {
                engine = Some(Engine::new(kind)?);
            }
            let Some(e) = engine.as_ref() else { return Err(kind.no_engine()) };
            let (answer, spoiled) = e.ask(function, text);
            let measure = e.measure.clone();
            if spoiled {
                engine = None;
            }
            answer.map(|a| (a, measure))
        };
        match ask {
            Ask::Tell(function, text, tx) => {
                let _ = tx.send(run(function, &text).map(|a| a.0));
            }
            Ask::Draw(request, then) => {
                let function = if kind == Kind::Design { "designDraw" } else { "recipeDraw" };
                then(run(function, &request).and_then(|(a, m)| shapes::read(&a, kind, &|t, bold| m.size(t, 100.0, bold).x)))
            }
        }
    }
}

struct Engine {
    kind: Kind,
    context: Context,
    runtime: Runtime,
    until: Rc<Cell<Instant>>,
    measure: Rc<PdfMeasure>,
}

impl Engine {
    fn new(kind: Kind) -> Result<Engine, String> {
        let no = |_| kind.no_engine();
        let runtime = Runtime::new().map_err(no)?;
        runtime.set_memory_limit(MEMORY);
        runtime.set_max_stack_size(STACK);
        let until = Rc::new(Cell::new(Instant::now() + TIME_LIMIT));
        let clock = until.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() > clock.get())));
        let context = Context::full(&runtime).map_err(no)?;
        let measure = Rc::new(PdfMeasure::new());
        let of = measure.clone();
        context.with(|c| -> Result<(), String> {
            let width = Function::new(c.clone(), move |text: String, bold: bool| -> f64 { of.size(&text, 100.0, bold).x as f64 }).map_err(no)?;
            c.globals().set("__textWidth", width).map_err(no)?;
            for part in kind.scripts() {
                c.eval::<(), _>(*part).catch(&c).map_err(|e| format!("The {} engine could not start: {e}", kind.name()))?;
            }
            Ok(())
        })?;
        Ok(Engine { kind, context, runtime, until, measure })
    }

    /// The answer of one of the engine's two functions, and whether the engine must be thrown away.
    fn ask(&self, function: &str, text: &str) -> (Result<String, String>, bool) {
        self.until.set(Instant::now() + TIME_LIMIT);
        let answer = self.context.with(|c: Ctx| -> Option<String> {
            let f: Function = c.globals().get(function).ok()?;
            f.call::<_, ()>((text,)).catch(&c).ok()?;
            // a job that fails leaves its reason in the answer
            let _ = c.drain_jobs();
            c.globals().get::<_, Option<String>>("__answer").ok().flatten()
        });
        if Instant::now() >= self.until.get() {
            return (Err(format!("The {0} took longer than {1} seconds and was stopped. Give it fewer rows, or pick a simpler {0}.", self.kind.name(), TIME_LIMIT.as_secs())), true);
        }
        match answer {
            // running out of memory reads as an error like any other; the engine is not used again after it
            Some(a) if a.contains("out of memory") => (Err(format!("The {0} needed more memory than it may take. Give it fewer rows, or pick a simpler {0}.", self.kind.name())), true),
            Some(a) => (Ok(a), self.runtime.memory_usage().memory_used_size > (MEMORY / 2) as i64),
            None => (Err(format!("The {} could not be drawn: it needed more memory than it may take, or never finished.", self.kind.name())), true),
        }
    }
}
