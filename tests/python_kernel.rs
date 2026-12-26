//! The notebook's lasting Python (`python::kernel`): variables stay between cells, each kind of output comes back in order, an
//! error names its line and stops the waiting cells, Stop keeps the variables, and closing takes the folder away. Without a
//! `python3` with Polars and matplotlib here the tests say so and pass ("the suite passes with Python absent").

use micro_parquet::models::TabSource;
use micro_parquet::python::kernel::{Event, Kernel, Output, Start};
use polars::prelude::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn python() -> Option<PathBuf> {
    let ok = std::process::Command::new("python3").args(["-c", "import polars, matplotlib"]).output().is_ok_and(|o| o.status.success());
    if !ok {
        eprintln!("no python3 with Polars and matplotlib here: this test is skipped");
    }
    ok.then(|| PathBuf::from("python3"))
}

fn start(exe: PathBuf, name: &str) -> (Kernel, PathBuf) {
    let root = std::env::temp_dir().join(format!("mp_kernel_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("loans.parquet");
    let mut df = df!("Branch" => ["DHK", "SYL", "CTG"], "Balance" => [100.0, 250.5, 75.25]).unwrap();
    ParquetWriter::new(std::fs::File::create(&file).unwrap()).finish(&mut df).unwrap();
    let k = Kernel::start(Start { exe, root: root.clone(), source: TabSource::SingleFile { path: file, is_parquet: true, config: Default::default() }, own: Some("accounts".into()), steps: Vec::new(), temp_dir: root.clone() }, Arc::new(|| {}));
    (k, root)
}

/// Everything up to (and with) the event `last` picks.
fn until(k: &Kernel, last: impl Fn(&Event) -> bool) -> Vec<Event> {
    let (t, mut all) = (Instant::now(), Vec::new());
    while t.elapsed() < Duration::from_secs(60) {
        for e in k.poll() {
            let end = last(&e);
            all.push(e);
            if end {
                return all;
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never came: {all:?}");
}

fn run(k: &Kernel, id: u64, code: &str) -> (Vec<Output>, bool) {
    k.run(id, code);
    let all = until(k, |e| matches!(e, Event::Done { run, .. } if *run == id) || matches!(e, Event::Closed(_)));
    let ok = matches!(all.last(), Some(Event::Done { ok: true, .. }));
    (all.into_iter().filter_map(|e| if let Event::Output(i, o) = e { (i == id).then_some(o) } else { None }).collect(), ok)
}

#[test]
fn cells_share_their_variables_and_show_every_kind_of_result() {
    let Some(exe) = python() else { return };
    let (k, root) = start(exe, "share");
    assert_eq!(until(&k, |e| matches!(e, Event::Ready { .. } | Event::Closed(_))), [Event::Ready { rows: 3 }]);
    assert_eq!(run(&k, 1, "x = 2\nprint('hi')\nx * 21"), (vec![Output::Text("hi\n".into()), Output::Text("42\n".into())], true));
    // the table made in one cell is there in the next; the last line is shown, unless it ends with ;
    let (out, ok) = run(&k, 2, "top = df.sort('Balance', descending=True).head(x)\ntop");
    assert!(ok && matches!(&out[..], [Output::Table { table: t, .. }] if t.total_rows == 2 && t.rows[0] == ["SYL", "250.50"]), "{out:?}");
    assert_eq!(run(&k, 3, "top;"), (vec![], true));
    // a chart shows by itself, once, and not the text of its parts
    let (out, _) = run(&k, 4, "import matplotlib.pyplot as plt\nplt.bar(['a'], [1])");
    assert!(matches!(&out[..], [Output::Picture { picture: p, .. }] if p.w > 400), "{out:?}");
    let (out, _) = run(&k, 5, "fig, ax = plt.subplots()\nax.plot([1, 2])\nplt.show()\npivotry.show(fig, data=top)");
    assert!(matches!(&out[..], [Output::Picture { .. }, Output::Table { .. }]), "{out:?}");
    // an error names its line; one in a function of another cell shows the way there
    let (out, ok) = run(&k, 6, "y = 1\ny / 0");
    assert_eq!((out, ok), (vec![Output::Error { line: Some(2), message: "ZeroDivisionError: division by zero".into(), trace: String::new() }], false));
    run(&k, 7, "def f():\n    return nope");
    let (out, _) = run(&k, 8, "f()");
    assert!(matches!(&out[..], [Output::Error { line: Some(1), trace, .. }] if trace.contains("cell 7")), "{out:?}");
    let (out, _) = run(&k, 9, "%matplotlib inline");
    assert!(matches!(&out[..], [Output::Error { line: Some(1), message, .. }] if message.contains("command of Jupyter")), "{out:?}");
    // what a library prints straight to the pipe does not break the talk
    assert_eq!(run(&k, 10, "import os\nos.system('echo noise');\nx"), (vec![Output::Text("2\n".into())], true));
    // the table answers to its nickname too, and a cell may give the name to something else
    let me = micro_parquet::model::ModelTab { key: "#1".into(), title: "loans.parquet".into(), nickname: Some("accounts".into()), source: TabSource::SingleFile { path: root.join("loans.parquet"), is_parquet: true, config: Default::default() }, steps: vec![] };
    micro_parquet::model::set_scope(Some(Arc::new(micro_parquet::model::ModelContext { temp_dir: root.clone(), tables: vec![me], ..Default::default() })));
    assert_eq!(run(&k, 11, "accounts.height"), (vec![Output::Text("3\n".into())], true));
    run(&k, 12, "accounts = accounts.head(1)");
    assert_eq!(run(&k, 13, "accounts.height"), (vec![Output::Text("1\n".into())], true));
    drop(k);
    let t = Instant::now();
    while std::fs::read_dir(&root).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("notebook-")) {
        assert!(t.elapsed() < Duration::from_secs(10), "closing takes the copy of the table away");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn stop_and_errors_skip_the_waiting_cells_and_a_crash_is_told() {
    let Some(exe) = python() else { return };
    let (k, _) = start(exe, "stop");
    run(&k, 1, "x = 5");
    k.run(2, "import time\nwhile True:\n    time.sleep(0.05)");
    k.run(3, "x = 6");
    until(&k, |e| *e == Event::Began(2));
    std::thread::sleep(Duration::from_millis(300));
    k.stop();
    let all = until(&k, |e| matches!(e, Event::Done { run: 2, .. }));
    assert!(all.contains(&Event::Skipped(3)) && all.iter().any(|e| matches!(e, Event::Output(2, Output::Error { message, .. }) if message.starts_with("Stopped."))), "{all:?}");
    assert_eq!(run(&k, 4, "x"), (vec![Output::Text("5\n".into())], true), "the variables stay");
    // a cell that ignores Stop: Python is closed, and says so
    k.run(5, "while True:\n    try:\n        time.sleep(0.05)\n    except KeyboardInterrupt:\n        pass");
    until(&k, |e| *e == Event::Began(5));
    std::thread::sleep(Duration::from_millis(200));
    k.stop();
    let all = until(&k, |e| matches!(e, Event::Closed(_)));
    assert!(matches!(all.last(), Some(Event::Closed(m)) if m.contains("did not stop")), "{all:?}");
    // a crash
    let (k, _) = start("python3".into(), "crash");
    run(&k, 1, "x = 5");
    k.run(2, "import os\nos._exit(9)");
    let all = until(&k, |e| matches!(e, Event::Closed(_)));
    assert!(matches!(all.last(), Some(Event::Closed(m)) if m.contains("closed by itself")), "{all:?}");
}

#[test]
fn a_python_that_cannot_start_says_what_to_ask_it() {
    let (k, _) = start("no-such-python".into(), "none");
    let all = until(&k, |e| matches!(e, Event::Closed(_)));
    assert!(matches!(all.last(), Some(Event::Closed(m)) if m.contains("Ask IT")), "{all:?}");
}

/// The code that makes one result again, for "Send to".
#[test]
fn each_result_knows_the_code_that_makes_it() {
    let Some(exe) = python() else { return };
    let (k, _) = start(exe, "keep");
    let keeps = |out: Vec<Output>| -> Vec<Option<String>> {
        out.into_iter()
            .filter_map(|o| match o {
                Output::Table { keep, .. } | Output::Picture { keep, .. } => Some(keep),
                _ => None,
            })
            .collect()
    };
    let some = |s: &str| Some(s.to_string());
    assert_eq!(keeps(run(&k, 1, "x = 2\ndf.head(\n    x)").0), [some("x = 2\npivotry.output(df.head(\n    x))")]);
    assert_eq!(keeps(run(&k, 2, "display(df, df.head(1)); y = 1\ndf.tail(1)").0), [some("pivotry.output(df)"), some("pivotry.output(df.head(1))"), some("display(df, df.head(1)); y = 1\npivotry.output(df.tail(1))")]);
    assert_eq!(keeps(run(&k, 3, "for i in [1, 2]:\n    display(df)").0), [None, None]);
    let plot = "import matplotlib.pyplot as plt\nfig, ax = plt.subplots()\nax.plot([1, 2]);";
    assert_eq!(keeps(run(&k, 4, plot).0), [Some(format!("{plot}\npivotry.show(plt.gcf())"))]);
    assert_eq!(keeps(run(&k, 5, "fig, ax = plt.subplots()\npivotry.show(fig, data=df)").0), [some("fig, ax = plt.subplots()\npivotry.show(fig, data=df)"), some("fig, ax = plt.subplots()\npivotry.output(df)")]);
}
