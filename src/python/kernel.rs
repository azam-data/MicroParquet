//! The notebook's Python: one process that stays open, so a cell uses what the cells before it made. The table goes in once,
//! when it starts; Restart starts a clean one. It runs only what the person runs in the notebook. A step or a chart never uses
//! it: those run the whole script from the top in a new process (`runner`), so their result cannot depend on the order cells
//! were run in.
//!
//! Nothing here holds up the window: a thread makes the table, starts Python and passes the cells on; the screen polls `Kernel::poll`.

use super::runner::{self, Picture};
use crate::models::{TabSource, TransformStep};
use crate::sql_run::SqlPreview;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const KERNEL_PY: &str = include_str!("kernel.py");
/// How long Stop waits for the cell to end before Python itself is closed.
const STOP_WAIT: Duration = Duration::from_secs(4);
/// Printed text kept for one cell.
pub const KEEP_TEXT: usize = 200_000;

/// What to start: the pack's Python, and the table the notebook reads as `df`.
pub struct Start {
    pub exe: PathBuf,
    pub root: PathBuf,
    pub source: TabSource,
    pub steps: Vec<TransformStep>,
    /// The table's nickname: a cell can call it that besides `df`.
    pub own: Option<String>,
    pub temp_dir: PathBuf,
}

/// The project as the screen's thread knows it (its tables, links and measures). The notebook's thread reads tables with it:
/// a thread of its own knows none.
struct Scopes {
    model: Option<Arc<crate::model::ModelContext>>,
    measures: Option<Arc<Vec<crate::model::SavedFormulaMeasure>>>,
    titles: crate::formula_measures::TableTitles,
}

impl Scopes {
    fn now() -> Self {
        Scopes { model: crate::model::scope(), measures: crate::formula_measures::measures_scope(), titles: crate::formula_measures::table_titles_scope() }
    }
    fn with<R>(self, f: impl FnOnce() -> R) -> R {
        crate::model::with_scope(self.model, || crate::formula_measures::with_measures_scope(self.measures, || crate::formula_measures::with_table_titles_scope(self.titles, f)))
    }
}

/// What a cell gave: shown under it, in order. `keep` is the cell's code up to that result, written so that a script which
/// ends with it hands the table or chart back; `None` when the result was made inside a loop or a function.
#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    Text(String),
    Table { table: SqlPreview, keep: Option<String> },
    Picture { picture: Picture, keep: Option<String> },
    /// Why the cell stopped, its line in the cell, and Python's own trace when the fault is in code the cell called.
    Error { line: Option<usize>, message: String, trace: String },
}

/// What happened since the last look.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Python is open and has the table.
    Ready { rows: usize },
    /// The cell `run` started.
    Began(u64),
    Output(u64, Output),
    /// The cell ended; `ok` is false when it stopped with an error.
    Done { run: u64, ok: bool, millis: u64 },
    /// It was waiting and will not run (Stop, or a cell before it failed).
    Skipped(u64),
    /// Python is closed; why, in plain words. Its variables are gone.
    Closed(String),
}

enum Cmd {
    Run(u64, String, Scopes),
    Stop,
    Quit,
}

/// The running Python. Dropping it closes Python.
pub struct Kernel {
    tx: Sender<Cmd>,
    rx: Receiver<Event>,
}

impl std::fmt::Debug for Kernel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Kernel")
    }
}

impl Kernel {
    /// Starts Python on its own thread. `wake` is called when there is something new to `poll`.
    pub fn start(s: Start, wake: Arc<dyn Fn() + Send + Sync>) -> Kernel {
        let (tx, commands) = channel();
        let (events, rx) = channel();
        let scopes = Scopes::now();
        std::thread::spawn(move || {
            let say = Teller { events, wake };
            if let Err(e) = serve(s, scopes, &commands, &say) {
                say.tell(Event::Closed(format!("{e:#}")));
            }
        });
        Kernel { tx, rx }
    }

    /// Runs a cell after the ones that wait. `run` names it in the events.
    pub fn run(&self, run: u64, code: &str) {
        let _ = self.tx.send(Cmd::Run(run, code.to_string(), Scopes::now()));
    }

    /// Stops the running cell and forgets the waiting ones. The variables stay, unless Python does not answer.
    pub fn stop(&self) {
        let _ = self.tx.send(Cmd::Stop);
    }

    pub fn poll(&self) -> Vec<Event> {
        self.rx.try_iter().collect()
    }
}

impl Drop for Kernel {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
    }
}

#[derive(Clone)]
struct Teller {
    events: Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Teller {
    fn tell(&self, e: Event) {
        let _ = self.events.send(e);
        (self.wake)();
    }
}

/// The folder a notebook's Python works in; emptied when it closes.
struct Work(PathBuf);

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Folders left by an app that was closed by force (they hold a copy of the table).
fn clear_old(root: &Path) {
    let Ok(dir) = std::fs::read_dir(root) else { return };
    for e in dir.flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d > Duration::from_secs(24 * 3600));
        if old && e.file_name().to_string_lossy().starts_with("notebook-") {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

fn serve(s: Start, scopes: Scopes, commands: &Receiver<Cmd>, say: &Teller) -> anyhow::Result<()> {
    use anyhow::Context;
    static NEXT: AtomicU64 = AtomicU64::new(1);
    clear_old(&s.root);
    let work = Work(s.root.join(format!("notebook-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))));
    let df = scopes
        .with(|| crate::engine::compile_tab_lazy(&s.source, &s.steps, &s.temp_dir).and_then(|lf| lf.collect().map_err(Into::into)))
        .map_err(|e| anyhow::anyhow!("The table could not be made: {}", crate::engine::friendly_step_error(&e)))?;
    let set_up = || -> anyhow::Result<()> {
        std::fs::create_dir_all(&work.0)?;
        std::fs::write(work.0.join("in.parquet"), runner::parquet_bytes(&df)?)?;
        std::fs::write(work.0.join("pivotry.py"), runner::HELPER_PY)?;
        std::fs::write(work.0.join("kernel.py"), KERNEL_PY)?;
        Ok(())
    };
    set_up().with_context(|| format!("Python could not be set up in {}", work.0.display()))?;
    drop(df);
    let mut cmd = Command::new(&s.exe);
    runner::settings(&mut cmd, &work.0);
    cmd.arg(work.0.join("kernel.py")).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|_| anyhow::anyhow!("{}", runner::blocked(&s.exe)))?;
    let r = talk(&mut child, &work.0, s.own.as_deref(), commands, say);
    let _ = child.kill();
    let _ = child.wait();
    r
}

/// Passes the cells on until the notebook closes or Python ends.
fn talk(child: &mut Child, work: &Path, own: Option<&str>, commands: &Receiver<Cmd>, say: &Teller) -> anyhow::Result<()> {
    let (Some(mut to), Some(from), Some(mut errs)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
        anyhow::bail!("Python started but the app could not talk to it. Press Restart.");
    };
    let waiting = Arc::new(AtomicUsize::new(0));
    let ended = Arc::new(AtomicBool::new(false));
    // set when this side closes Python, so its end is not told twice
    let closing = Arc::new(AtomicBool::new(false));
    // the end of what Python's libraries wrote by themselves: it explains a crash
    let last_words = Arc::new(Mutex::new(Vec::<u8>::new()));
    let words = last_words.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = errs.read(&mut buf) {
            if n == 0 {
                break;
            }
            if let (Ok(mut w), Some(new)) = (words.lock(), buf.get(..n)) {
                w.extend_from_slice(new);
                let extra = w.len().saturating_sub(4000);
                w.drain(..extra);
            }
        }
    });
    {
        let (say, waiting, ended, closing) = (say.clone(), waiting.clone(), ended.clone(), closing.clone());
        std::thread::spawn(move || {
            let mut told = false;
            for line in BufReader::new(from).lines() {
                let Ok(line) = line else { break };
                let Some(e) = event_of(&line) else { continue };
                if matches!(e, Event::Done { .. } | Event::Skipped(_)) {
                    waiting.fetch_sub(1, Ordering::SeqCst);
                }
                told |= matches!(e, Event::Closed(_));
                say.tell(e);
            }
            ended.store(true, Ordering::SeqCst);
            if !told && !closing.load(Ordering::SeqCst) {
                let why = last_words.lock().map(|w| String::from_utf8_lossy(&w).trim().to_string()).unwrap_or_default();
                let why = if why.is_empty() { String::new() } else { format!(" It said: {why}") };
                say.tell(Event::Closed(format!("Python closed by itself (often because the computer ran out of memory). Press Restart to start it again.{why}")));
            }
        });
    }
    let mut give_up: Option<Instant> = None;
    loop {
        if ended.load(Ordering::SeqCst) {
            return Ok(());
        }
        let busy = waiting.load(Ordering::SeqCst) > 0;
        if !busy {
            give_up = None;
        }
        if give_up.is_some_and(|t| Instant::now() > t) {
            closing.store(true, Ordering::SeqCst);
            anyhow::bail!("The cell did not stop, so Python was closed. Its variables are gone; press Restart to start it again.");
        }
        let sent = match commands.recv_timeout(Duration::from_millis(100)) {
            Err(RecvTimeoutError::Timeout) => Ok(()),
            Err(RecvTimeoutError::Disconnected) | Ok(Cmd::Quit) => {
                closing.store(true, Ordering::SeqCst);
                return Ok(());
            }
            Ok(Cmd::Stop) => {
                if busy {
                    give_up = give_up.or(Some(Instant::now() + STOP_WAIT));
                }
                writeln!(to, "{}", serde_json::json!({"op": "stop"}))
            }
            Ok(Cmd::Run(run, code, scopes)) => match scopes.with(|| tables_for(&code, own, run, work)) {
                Ok(tables) => {
                    waiting.fetch_add(1, Ordering::SeqCst);
                    writeln!(to, "{}", serde_json::json!({"op": "run", "id": run, "code": code, "tables": tables}))
                }
                Err(e) => {
                    say.tell(Event::Began(run));
                    say.tell(Event::Output(run, Output::Error { line: None, message: format!("{e:#}"), trace: String::new() }));
                    say.tell(Event::Done { run, ok: false, millis: 0 });
                    Ok(())
                }
            },
        };
        // a write that fails means Python has ended: the reader says so
        if sent.and_then(|_| to.flush()).is_err() {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// The other tables a cell names, written for it to read.
fn tables_for(code: &str, own: Option<&str>, run: u64, work: &Path) -> anyhow::Result<serde_json::Value> {
    let saved = crate::linked_tables::record(&crate::linked_tables::names_in_script(code, &crate::linked_tables::model_tables()), own, "Python")?;
    let mut out = serde_json::Map::new();
    for (i, (name, df)) in runner::linked(&saved)?.iter().enumerate() {
        let path = match df {
            Some(df) => {
                let path = work.join(format!("table{run}_{i}.parquet"));
                std::fs::write(&path, runner::parquet_bytes(df)?)?;
                path
            }
            None => work.join("in.parquet"),
        };
        out.insert(name.clone(), serde_json::json!(path));
    }
    Ok(serde_json::Value::Object(out))
}

/// One line Python sent, as an event; `None` for one that is not ours.
fn event_of(line: &str) -> Option<Event> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    let text = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    let num = |k: &str| v.get(k).and_then(|x| x.as_u64());
    let run = num("id").unwrap_or_default();
    let keep = || v.get("keep").and_then(|x| x.as_str()).map(str::to_string);
    let lost = |e: anyhow::Error| Output::Error { line: None, message: format!("The result could not be read: {e:#}"), trace: String::new() };
    Some(match v.get("kind")?.as_str()? {
        "ready" => Event::Ready { rows: num("rows")? as usize },
        "failed" => Event::Closed(text("message")),
        "begin" => Event::Began(run),
        "text" => Event::Output(run, Output::Text(text("text"))),
        "table" => {
            let path = PathBuf::from(text("path"));
            let t = runner::read_parquet(&path).and_then(|df| crate::sql_run::preview_of(&df, num("rows").unwrap_or_default() as usize, 0));
            let _ = std::fs::remove_file(path);
            Event::Output(run, t.map_or_else(lost, |table| Output::Table { table, keep: keep() }))
        }
        "picture" => {
            let path = PathBuf::from(text("path"));
            let p = runner::read_picture(&path);
            let _ = std::fs::remove_file(path);
            Event::Output(run, p.map_or_else(lost, |picture| Output::Picture { picture, keep: keep() }))
        }
        "error" => Event::Output(run, Output::Error { line: num("line").map(|l| l as usize), message: super::pack::with_addon_hint(text("message")), trace: text("trace") }),
        "done" => Event::Done { run, ok: v.get("ok")?.as_bool()?, millis: num("ms").unwrap_or_default() },
        "skipped" => Event::Skipped(run),
        _ => return None,
    })
}

/// Adds an output to a cell's list: printed text joins the text before it, and only the end of a long one is kept.
pub fn add_output(list: &mut Vec<Output>, o: Output) {
    match (list.last_mut(), o) {
        (Some(Output::Text(t)), Output::Text(more)) => {
            t.push_str(&more);
            if t.len() > KEEP_TEXT {
                let mut from = t.len() - KEEP_TEXT;
                while !t.is_char_boundary(from) {
                    from += 1;
                }
                *t = t.split_off(from);
            }
        }
        (_, o) => list.push(o),
    }
}
