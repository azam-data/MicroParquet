//! v6 P2: runs a Python script on a table in a separate process.
//!
//! The table goes to Python as a Parquet file and comes back as one, so a crash in Python never takes the app down and
//! no Python library is linked into the app. The script sees the table as `df` (a Polars DataFrame) and through the
//! helper module (`pivotry.table()`, `pivotry.output(...)`; v6 G2: `pivotry.table("name")` for a table linked in the Model; MicroParquet also answers to `microparquet`). What it hands
//! to `output`, or `df` when it calls nothing, is the result. A run has a time limit and can be cancelled; its printed
//! output and its error come back for the editor's panel.
//!
//! A run whose script and input table are the same as an earlier good run of this app session reuses that result
//! (the step's numbers cannot differ, and the pipeline is recomputed often).

use super::pack::{self, PackStatus};
use anyhow::{bail, Context, Result};
use polars::prelude::*;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The start of the message when Python is there but will not start (v6 P3: a chart then shows its last picture).
pub const COULD_NOT_START: &str = "Python could not start";
/// How long one run may take before it is stopped.
pub const TIME_LIMIT: Duration = Duration::from_secs(120);
/// The names a script can use for the helper module.
pub const HELPER_NAMES: [&str; 2] = ["pivotry", "microparquet"];
/// Printed output kept for the panel (the end of it, when a script prints more).
const KEEP_OUTPUT: usize = 20_000;

/// The helper module the script imports. `_setup` is called by the runner before the script.
pub(super) const HELPER_PY: &str = r#""""The app's helper for Python steps: the table the step runs on, and where the result goes."""
import polars as _pl

_input = None
_output = None
_done = False
_chart = None
_numbers = None
_shown = False
_wanted_chart = False


_tables = {}


def _setup(input_path, output_path, tables, chart_path=None, numbers_path=None):
    global _input, _output, _done, _tables, _chart, _numbers, _shown
    _input, _output, _done, _tables = input_path, output_path, False, dict(tables)
    _chart, _numbers, _shown = chart_path, numbers_path, False


def table(name=None):
    """The table this step runs on (table() or table("self")), or another table by its nickname (or, when it
    is linked in the project's Model, its tab name), as a Polars DataFrame."""
    if name is None or name == "self":
        return _pl.read_parquet(_input)
    if name in _tables:
        return _pl.read_parquet(_tables[name])
    known = ", ".join('"%s"' % n for n in sorted(_tables)) or "none"
    raise ValueError('There is no table called "%s" here. Write table() for the open table, the nickname of another table, or the tab name of a table linked in the Model (read with this step: %s). Save the step again after naming or linking a table.' % (name, known))


def _named(code, space):
    """Each table the code calls by a nickname is a variable of that name, unless the code has one already."""
    import re
    for name in _tables:
        if name.isidentifier() and name not in space and re.search(r"(?<![\"'.\w])%s(?![\"'\w])" % name, code):
            space[name] = table(name)


def output(result):
    """Hands back the result: a Polars or pandas DataFrame (or a Polars LazyFrame)."""
    global _done
    if isinstance(result, _pl.LazyFrame):
        result = result.collect()
    if not isinstance(result, _pl.DataFrame):
        try:
            import pandas as _pd
        except Exception:
            _pd = None
        if _pd is not None and isinstance(result, _pd.DataFrame):
            result = _pl.from_pandas(result)
        else:
            raise TypeError("output() needs a table (a Polars or pandas DataFrame), not %s." % type(result).__name__)
    result.write_parquet(_output)
    _done = True


def _as_table(data):
    if isinstance(data, _pl.LazyFrame):
        data = data.collect()
    if isinstance(data, _pl.DataFrame):
        return data
    try:
        import pandas as _pd
    except Exception:
        _pd = None
    if _pd is not None and isinstance(data, _pd.DataFrame):
        return _pl.from_pandas(data.reset_index() if not isinstance(data.index, _pd.RangeIndex) else data)
    raise TypeError("show(data=...) needs the chart's numbers as a table (a Polars or pandas DataFrame), not %s." % type(data).__name__)


def _numbers_of(fig):
    """The numbers drawn on a matplotlib figure: every line's points and every bar's height, as Series / Category / Value."""
    series, cats, values = [], [], []
    for ax in fig.get_axes():
        ticks = [t.get_text() for t in ax.get_xticklabels()]
        for i, line in enumerate(ax.get_lines()):
            name = line.get_label()
            if name.startswith("_"):
                name = "Line %d" % (i + 1)
            for x, y in zip(line.get_xdata(), line.get_ydata()):
                series.append(name)
                cats.append(str(x))
                values.append(float(y))
        for i, bars in enumerate(getattr(ax, "containers", [])):
            patches = list(getattr(bars, "patches", []))
            name = bars.get_label() if hasattr(bars, "get_label") else ""
            if not name or name.startswith("_"):
                name = "Bars %d" % (i + 1)
            horizontal = bool(patches) and getattr(bars, "orientation", "vertical") == "horizontal"
            labels = [t.get_text() for t in (ax.get_yticklabels() if horizontal else ax.get_xticklabels())]
            for j, p in enumerate(patches):
                series.append(name)
                cats.append(labels[j] if len(labels) == len(patches) and labels[j] else str(j + 1))
                values.append(float(p.get_width() if horizontal else p.get_height()))
    return _pl.DataFrame({"Series": series, "Category": cats, "Value": values}, schema={"Series": _pl.String, "Category": _pl.String, "Value": _pl.Float64})


def show(fig=None, data=None):
    """Hands back a chart: the matplotlib (or seaborn) figure as a sharp picture (twice its size), with the numbers
    behind it. Give data=<table> to say which numbers; without it the lines and bars of the figure are read."""
    global _shown, _wanted_chart
    if _chart is None:
        # a step may hold the charts of the cells before it, as long as it hands back a table
        _wanted_chart = True
        return
    import matplotlib
    import matplotlib.pyplot as _plt
    if fig is None:
        fig = _plt.gcf()
    if hasattr(fig, "figure") and not hasattr(fig, "savefig"):
        fig = fig.figure
    if not hasattr(fig, "savefig"):
        raise TypeError("show() needs a matplotlib figure (or a seaborn plot), not %s." % type(fig).__name__)
    numbers = _numbers_of(fig) if data is None else _as_table(data)
    fig.savefig(_chart, format="png", dpi=fig.dpi * 2, facecolor="white", bbox_inches="tight")
    numbers.write_parquet(_numbers)
    _shown = True
"#;

/// The script that runs the user's script: sets up the helper, gives `df`, writes the error as JSON.
const RUN_PY: &str = r#"import sys, os, json, traceback
work = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, work)
err_path = os.path.join(work, "error.json")
def fail(line, kind, message):
    with open(err_path, "w", encoding="utf-8") as f:
        json.dump({"line": line, "kind": kind, "message": message}, f)
    sys.exit(3)
try:
    import polars as pl
    import pivotry as helper
except BaseException as e:
    fail(None, "Setup", "Python could not load polars, which the pack should have: %s" % e)
sys.modules["microparquet"] = helper
with open(os.path.join(work, "run.json"), encoding="utf-8") as f:
    cfg = json.load(f)
helper._setup(cfg["input"], cfg["output"], cfg["tables"], cfg.get("chart"), cfg.get("numbers"))
with open(cfg["script"], encoding="utf-8") as f:
    src = f.read()
ns = {"__name__": "__main__", "pl": pl, "pivotry": helper, "microparquet": helper}
# what display() shows under a cell is printed in a script
ns["display"] = lambda *values: [print(v) for v in values] and None
try:
    ns["df"] = helper.table()
    helper._named(src, ns)
    exec(compile(src, "script.py", "exec"), ns)
    if not helper._done:
        if helper._wanted_chart:
            raise RuntimeError("pivotry.show() makes a chart, and this script runs as a step. Use it in a Python chart (Visuals).")
        if "df" not in ns:
            raise NameError("the script deleted df and did not call pivotry.output(...)")
        helper.output(ns["df"])
except SystemExit as e:
    if e.code not in (None, 0):
        fail(None, "SystemExit", "the script called exit(%s)" % e.code)
    if not helper._done and "df" in ns:
        helper.output(ns["df"])
except BaseException as e:
    line = None
    if isinstance(e, SyntaxError) and e.filename == "script.py":
        line = e.lineno
    for fr in traceback.extract_tb(e.__traceback__):
        if fr.filename == "script.py":
            line = fr.lineno
    traceback.print_exc()
    fail(line, type(e).__name__, str(e))
"#;

/// A table a script reads by name; `None` is the script's own table under its nickname.
pub type NamedTable = (String, Option<DataFrame>);

/// What a good run gives back.
#[derive(Debug, Clone)]
pub struct RunResult {
    pub table: DataFrame,
    /// What the script printed (the end of it when long), with what Python wrote to its error stream.
    pub printed: String,
    pub millis: u128,
    /// True when an earlier good run with the same script and table was reused.
    pub reused: bool,
    /// v6 P3: a chart run's picture (`pivotry.show`) and the numbers behind it; `None` for a step.
    pub chart: Option<(Picture, DataFrame)>,
}

/// v6 P3: the PNG a chart script handed to `pivotry.show`, drawn at twice the figure's size.
#[derive(Clone, PartialEq)]
pub struct Picture {
    pub png: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture({}x{}, {} bytes)", self.w, self.h, self.png.len())
    }
}

/// Why a run stopped, in words a banker can act on.
#[derive(Debug, Clone, PartialEq)]
pub struct RunError {
    /// The line of the script where Python stopped, when it says.
    pub line: Option<usize>,
    pub message: String,
    /// What the script printed before it stopped (and Python's traceback).
    pub printed: String,
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for RunError {}

/// Runs `script` on `table` with the pack's Python. `cancelled` is asked while it runs; a true answer stops it.
/// `tables` are the model tables the script may read by name (v6 G2).
pub fn run_script(script: &str, table: &DataFrame, tables: &[NamedTable], cancelled: &dyn Fn() -> bool) -> std::result::Result<RunResult, RunError> {
    run_in_pack(script, table, tables, false, cancelled)
}

/// `run_script` for a step (`chart` false) or a chart (`chart` true: the script must call `pivotry.show`).
pub(crate) fn run_in_pack(script: &str, table: &DataFrame, tables: &[NamedTable], chart: bool, cancelled: &dyn Fn() -> bool) -> std::result::Result<RunResult, RunError> {
    let plain = |message: String| RunError { line: None, message, printed: String::new() };
    let exe = match pack::check() {
        PackStatus::Ready { exe, .. } => exe,
        other => return Err(plain(pack::message(&other).unwrap_or_default())),
    };
    run_mode(&exe, &work_root(), script, table, tables, TIME_LIMIT, chart, cancelled)
}

/// Where runs keep their files: one folder per script and table under the system's temporary folder.
pub fn work_root() -> PathBuf {
    std::env::temp_dir().join(format!("{}-python", crate::edition::APP_NAME.to_lowercase()))
}

/// The run itself, with the Python, folder and time limit given (tests use a made-up Python).
pub fn run_with(exe: &Path, root: &Path, script: &str, table: &DataFrame, tables: &[NamedTable], limit: Duration, cancelled: &dyn Fn() -> bool) -> std::result::Result<RunResult, RunError> {
    run_mode(exe, root, script, table, tables, limit, false, cancelled)
}

/// `run_with` for a step or (v6 P3) a chart.
#[allow(clippy::too_many_arguments)]
pub fn run_mode(exe: &Path, root: &Path, script: &str, table: &DataFrame, tables: &[NamedTable], limit: Duration, chart: bool, cancelled: &dyn Fn() -> bool) -> std::result::Result<RunResult, RunError> {
    let plain = |message: String| RunError { line: None, message, printed: String::new() };
    if script.trim().is_empty() {
        return Err(plain("Type a script first. The table is in df; hand back the result with pivotry.output(df).".to_string()));
    }
    let started = Instant::now();
    let input = parquet_bytes(table).map_err(|e| plain(format!("{e:#}")))?;
    let others: Vec<(String, Option<Vec<u8>>)> = tables.iter().map(|(n, t)| t.as_ref().map(parquet_bytes).transpose().map(|b| (n.clone(), b))).collect::<Result<_>>().map_err(|e| plain(format!("{e:#}")))?;
    let mut h = blake3::Hasher::new();
    h.update(if chart { b"chart\0" } else { b"step\0\0" });
    h.update(script.as_bytes());
    h.update(&[0]);
    h.update(&input);
    for (n, b) in &others {
        h.update(&[0]);
        h.update(n.as_bytes());
        h.update(&[0]);
        h.update(b.as_deref().unwrap_or(b"own"));
    }
    let key = h.finalize().to_hex().to_string();
    let work = root.join(&key[..24]);
    let out = work.join("out.parquet");
    let done = work.join("done");
    if done.is_file() {
        if let (Ok(t), Ok(c)) = (read_parquet(&out), read_chart(&work, chart)) {
            let printed = std::fs::read_to_string(work.join("printed.txt")).unwrap_or_default();
            return Ok(RunResult { table: t, printed, millis: started.elapsed().as_millis(), reused: true, chart: c });
        }
    }
    prepare(&work, script, &input, &others, chart).map_err(|e| plain(format!("Python could not be set up in {}: {e:#}", work.display())))?;
    let (code, printed) = spawn_and_wait(exe, &work, limit, cancelled)?;
    if code != Some(0) {
        if let Ok(text) = std::fs::read_to_string(work.join("error.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                let line = v.get("line").and_then(|l| l.as_u64()).map(|l| l as usize);
                let kind = v.get("kind").and_then(|k| k.as_str()).unwrap_or("Error");
                let msg = v.get("message").and_then(|m| m.as_str()).unwrap_or("");
                let message = match line {
                    Some(l) => format!("Python stopped at line {l} of the script: {kind}: {msg}"),
                    None => format!("Python stopped: {kind}: {msg}"),
                };
                let message = pack::with_addon_hint(message);
                return Err(RunError { line, message, printed });
            }
        }
        return Err(RunError { line: None, message: "Python stopped without saying why. Read the printed output below; if it is empty, unpack the Python pack again or ask IT.".to_string(), printed });
    }
    let t = read_parquet(&out).map_err(|e| RunError { line: None, message: format!("The script ran but its result could not be read: {e:#}"), printed: printed.clone() })?;
    let c = read_chart(&work, chart).map_err(|e| RunError { line: None, message: format!("{e:#}"), printed: printed.clone() })?;
    let _ = std::fs::write(work.join("printed.txt"), &printed);
    let _ = std::fs::write(&done, b"1");
    Ok(RunResult { table: t, printed, millis: started.elapsed().as_millis(), reused: false, chart: c })
}

/// The biggest chart picture that is kept, in bytes (a 2x figure of a normal size is well under 1 MB).
const MAX_PICTURE_BYTES: u64 = 8_000_000;

/// A chart run's picture and numbers (`None` for a step); a chart script that drew nothing says how to hand a chart back.
fn read_chart(work: &Path, chart: bool) -> Result<Option<(Picture, DataFrame)>> {
    if !chart {
        return Ok(None);
    }
    let png_path = work.join("chart.png");
    if !png_path.is_file() {
        bail!("The script ran but drew no chart. Draw it with matplotlib or seaborn and end with pivotry.show(fig).");
    }
    let picture = read_picture(&png_path)?;
    let numbers = read_parquet(&work.join("numbers.parquet")).context("The chart's numbers could not be read")?;
    Ok(Some((picture, numbers)))
}

/// A picture Python saved, when it is not too big to keep.
pub(super) fn read_picture(png_path: &Path) -> Result<Picture> {
    let size = std::fs::metadata(png_path).map(|m| m.len()).unwrap_or(0);
    if size > MAX_PICTURE_BYTES {
        bail!("The chart's picture is {:.0} MB; the biggest one that is kept is {:.0} MB. Make the figure smaller (figsize) and run it again.", size as f64 / 1e6, MAX_PICTURE_BYTES as f64 / 1e6);
    }
    let png = std::fs::read(png_path).context("The chart's picture could not be read")?;
    let (w, h) = ::image::load_from_memory_with_format(&png, ::image::ImageFormat::Png).map(|i| (i.width(), i.height())).context("The chart's picture is not a PNG the app can read")?;
    Ok(Picture { png, w, h })
}

pub(super) fn parquet_bytes(table: &DataFrame) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let mut df = table.clone();
    ParquetWriter::new(&mut buf).finish(&mut df).context("The table could not be written for Python")?;
    Ok(buf)
}

pub(super) fn read_parquet(path: &Path) -> Result<DataFrame> {
    let f = std::fs::File::open(path).with_context(|| format!("{} is missing", path.display()))?;
    ParquetReader::new(f).finish().context("The result is not a table Parquet can read")
}

fn prepare(work: &Path, script: &str, input: &[u8], others: &[(String, Option<Vec<u8>>)], chart: bool) -> Result<()> {
    if work.exists() {
        std::fs::remove_dir_all(work).context("an old run's folder could not be cleared")?;
    }
    std::fs::create_dir_all(work)?;
    std::fs::write(work.join("in.parquet"), input)?;
    std::fs::write(work.join("script.py"), script)?;
    std::fs::write(work.join("pivotry.py"), HELPER_PY)?;
    std::fs::write(work.join("run.py"), RUN_PY)?;
    let mut tables = serde_json::Map::new();
    for (i, (name, bytes)) in others.iter().enumerate() {
        let path = match bytes {
            Some(b) => {
                let path = work.join(format!("table{i}.parquet"));
                std::fs::write(&path, b)?;
                path
            }
            None => work.join("in.parquet"),
        };
        tables.insert(name.clone(), serde_json::json!(path));
    }
    let (chart_path, numbers_path) = if chart { (serde_json::json!(work.join("chart.png")), serde_json::json!(work.join("numbers.parquet"))) } else { (serde_json::Value::Null, serde_json::Value::Null) };
    let cfg = serde_json::json!({
        "chart": chart_path,
        "numbers": numbers_path,
        "tables": tables,
        "input": work.join("in.parquet"),
        "output": work.join("out.parquet"),
        "script": work.join("script.py"),
    });
    std::fs::write(work.join("run.json"), cfg.to_string())?;
    Ok(())
}

/// What to say when Python does not start.
pub(super) fn blocked(exe: &Path) -> String {
    format!("{COULD_NOT_START} (it may be blocked on this computer). Ask IT to allow {}. Everything else in the app works without it.", exe.display())
}

/// How every Python of the app is started.
pub(super) fn settings(cmd: &mut Command, work: &Path) {
    // -I: ignore the user's own Python settings and folders; -X utf8: text files and printing in UTF-8
    cmd.args(["-I", "-X", "utf8"])
        .current_dir(work)
        // v6 P3: matplotlib draws without a window, and keeps its font list beside the runs (made once, not per run)
        .env("MPLBACKEND", "Agg")
        .env("MPLCONFIGDIR", work.parent().unwrap_or(work).join("matplotlib"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // no console window flashes up
        cmd.creation_flags(0x0800_0000);
    }
}

/// Starts Python on `run.py`, reads what it prints, and stops it at the time limit or when cancelled.
fn spawn_and_wait(exe: &Path, work: &Path, limit: Duration, cancelled: &dyn Fn() -> bool) -> std::result::Result<(Option<i32>, String), RunError> {
    let plain = |message: String, printed: String| RunError { line: None, message, printed };
    let mut cmd = Command::new(exe);
    settings(&mut cmd, work);
    cmd.arg(work.join("run.py")).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|_| {
        plain(blocked(exe), String::new())
    })?;
    // each pipe is read on its own thread; after a stop the reads are not waited for long (a process Python started
    // may still hold the pipe open)
    let reader = |pipe: Option<Box<dyn Read + Send>>| {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            let mut s = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut s);
            }
            let _ = tx.send(String::from_utf8_lossy(&s).to_string());
        });
        rx
    };
    let out = reader(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let err = reader(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let started = Instant::now();
    let stop: Option<String> = loop {
        match child.try_wait() {
            Ok(Some(_)) => break None,
            Ok(None) => {}
            Err(e) => break Some(format!("Python could not be watched: {e}")),
        }
        if cancelled() {
            break Some("Cancelled. Python was stopped; nothing was changed.".to_string());
        }
        if started.elapsed() > limit {
            break Some(format!("Python was stopped after {} seconds, the time limit for a script. Make the script lighter (for example, filter rows first) and run it again.", limit.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    if stop.is_some() {
        let _ = child.kill();
    }
    let status = child.wait().ok();
    let wait = if stop.is_some() { Duration::from_millis(500) } else { Duration::from_secs(5) };
    let printed = keep_end(&format!("{}{}", out.recv_timeout(wait).unwrap_or_default(), err.recv_timeout(wait).unwrap_or_default()));
    if let Some(message) = stop {
        return Err(plain(message, printed));
    }
    Ok((status.and_then(|s| s.code()), printed))
}

fn keep_end(s: &str) -> String {
    if s.len() <= KEEP_OUTPUT {
        return s.to_string();
    }
    let mut from = s.len() - KEEP_OUTPUT;
    while !s.is_char_boundary(from) {
        from += 1;
    }
    format!("\u{2026}{}", &s[from..])
}

/// What the Python editor shows after a good run.
#[derive(Debug, Clone, PartialEq)]
pub struct PythonPreview {
    pub table: crate::sql_run::SqlPreview,
    /// v6 G2: the model tables the script read by name, as the step saves them.
    pub tables: Vec<crate::linked_tables::StepTable>,
    pub printed: String,
    pub reused: bool,
    /// v6 P3: a chart's picture (the table is then the numbers behind it).
    pub picture: Option<Picture>,
}

/// The editor's Run: makes the tab's table from its file and steps, runs `script` on it and gives the first rows. With `chart`
/// (v6 P3) the script must end with `pivotry.show(fig)`, and the preview is its picture and numbers.
pub fn preview_on_tab(source: &crate::models::TabSource, steps: &[crate::models::TransformStep], script: &str, own: Option<&str>, temp_dir: &Path, chart: bool, cancelled: &dyn Fn() -> bool) -> std::result::Result<PythonPreview, RunError> {
    let plain = |message: String| RunError { line: None, message, printed: String::new() };
    let df = crate::engine::compile_tab_lazy(source, steps, temp_dir).and_then(|lf| lf.collect().map_err(Into::into)).map_err(|e| plain(format!("The table could not be made: {}", crate::engine::friendly_step_error(&e))))?;
    let saved = crate::linked_tables::record(&crate::linked_tables::names_in_script(script, &crate::linked_tables::model_tables()), own, "Python").map_err(|e| plain(format!("{e:#}")))?;
    let others = linked(&saved).map_err(|e| plain(format!("{e:#}")))?;
    let r = run_in_pack(script, &df, &others, chart, cancelled)?;
    let (shown, picture) = match &r.chart {
        Some((p, numbers)) => (numbers, Some(p.clone())),
        None => (&r.table, None),
    };
    let table = crate::sql_run::preview_of(shown, shown.height(), r.millis).map_err(|e| plain(format!("{e:#}")))?;
    Ok(PythonPreview { table, printed: r.printed, reused: r.reused, tables: saved, picture })
}

/// The saved model tables of a Python step, read again and made (`linked_tables::resolve` refuses a gone or changed one).
pub(crate) fn linked(saved: &[crate::linked_tables::StepTable]) -> Result<Vec<NamedTable>> {
    let own = saved.iter().filter(|s| s.own).map(|s| Ok((s.name.clone(), None)));
    crate::linked_tables::resolve(saved, "Python")?
        .into_iter()
        .map(|(n, lf)| lf.collect().map(|df| (n.clone(), Some(df))).with_context(|| format!("Python: the table '{n}' could not be made")))
        .chain(own)
        .collect()
}

/// The Python step in the pipeline: runs `script` on the table so far and gives back its result. A step that cannot run
/// stops the pipeline with the plain message (it is never skipped).
pub fn run_step(lf: LazyFrame, script: &str, tables: &[crate::linked_tables::StepTable]) -> Result<LazyFrame> {
    if let Some(why) = super::gate::held_back() {
        bail!("{why}");
    }
    let df = lf.collect().context("The table before the Python step could not be made")?;
    let others = linked(tables)?;
    match run_script(script, &df, &others, &|| false) {
        Ok(r) => Ok(r.table.lazy()),
        Err(e) => bail!("{}", e.message),
    }
}

/// For the step's one-line summary: the first line of the script that is not blank or a comment.
pub fn first_line(script: &str) -> String {
    script.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or("").to_string()
}
