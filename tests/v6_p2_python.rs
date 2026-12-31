//! v6 P2: the Python runner (separate process, Parquet in and out, time limit, cancel, plain errors), the Python step in
//! the pipeline, its written form, and the editor's colours and Tidy.
//!
//! The tests that need a real Python with Polars run only where one is found (`python3` here; the office laptop uses the
//! pack's own). With no such Python they say so and pass, as the rule "the suite passes with Python absent" asks.

use micro_parquet::models::*;
use micro_parquet::python::runner::{run_with, TIME_LIMIT};
use micro_parquet::python::syntax::{tokens, Tok};
use micro_parquet::python::tidy::tidy;
use polars::prelude::*;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_p2_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn table() -> DataFrame {
    df!("Branch" => ["DHK", "SYL", "CTG", "DHK"], "Balance" => [100.0, 250.5, 75.25, 50.0]).unwrap()
}

/// A Python 3 with Polars, if this machine has one.
fn real_python() -> Option<PathBuf> {
    for exe in ["python3", "python"] {
        let ok = std::process::Command::new(exe).args(["-c", "import polars, sys; print(sys.version_info[0])"]).output().map(|o| o.status.success()).unwrap_or(false);
        if ok {
            return Some(PathBuf::from(exe));
        }
    }
    eprintln!("no Python with Polars here: the real-Python part of this test is skipped");
    None
}

fn never() -> bool {
    false
}

#[test]
fn p2_a_script_changes_the_table_and_hands_it_back() {
    let Some(py) = real_python() else { return };
    let root = tmp("good");
    let script = "import polars as pl\nprint('rows in:', df.height)\ndf = df.filter(pl.col('Branch') == 'DHK').with_columns((pl.col('Balance') * 2).alias('Double'))\npivotry.output(df)\n";
    let r = run_with(&py, &root, script, &table(), &[], TIME_LIMIT, &never).unwrap();
    assert_eq!(r.table.height(), 2);
    assert_eq!(r.table.get_column_names().iter().map(|c| c.as_str()).collect::<Vec<_>>(), ["Branch", "Balance", "Double"]);
    let total: f64 = r.table.column("Double").unwrap().f64().unwrap().sum().unwrap();
    assert!((total - 300.0).abs() < 1e-9, "{total}");
    assert!(r.printed.contains("rows in: 4"), "what the script printed comes back: {:?}", r.printed);
    assert!(!r.reused);
    // the same script on the same table again reuses the result (the pipeline is recomputed often)
    let again = run_with(&py, &root, script, &table(), &[], TIME_LIMIT, &never).unwrap();
    assert!(again.reused && again.table.equals(&r.table));
    // with no output() call, df is the result; pandas results and microparquet.output are taken too
    let r = run_with(&py, &root, "df = df.head(1)", &table(), &[], TIME_LIMIT, &never).unwrap();
    assert_eq!(r.table.height(), 1);
    let pandas_ok = std::process::Command::new(&py).args(["-c", "import pandas, pyarrow"]).output().map(|o| o.status.success()).unwrap_or(false);
    if pandas_ok {
        let r = run_with(&py, &root, "pdf = df.to_pandas()\npdf['N'] = 1\nmicroparquet.output(pdf)", &table(), &[], TIME_LIMIT, &never).unwrap();
        assert_eq!((r.table.height(), r.table.width()), (4, 3));
    }
}

#[test]
fn p2_an_error_names_the_line_and_what_was_printed_before_it() {
    let Some(py) = real_python() else { return };
    let root = tmp("bad");
    let e = run_with(&py, &root, "print('before')\nx = 1\ny = no_such_name + 1\n", &table(), &[], TIME_LIMIT, &never).unwrap_err();
    assert_eq!(e.line, Some(3), "{e:?}");
    assert!(e.message.starts_with("Python stopped at line 3 of the script: NameError:"), "{}", e.message);
    assert!(e.printed.contains("before"), "{:?}", e.printed);
    let e = run_with(&py, &root, "df = (\n", &table(), &[], TIME_LIMIT, &never).unwrap_err();
    assert!(e.message.contains("SyntaxError"), "{}", e.message);
    // only the table the step runs on can be read, and the result must be a table
    let e = run_with(&py, &root, "t = pivotry.table('alco_deposits')", &table(), &[], TIME_LIMIT, &never).unwrap_err();
    assert!(e.message.contains("There is no table called \"alco_deposits\" here"), "{}", e.message);
    let e = run_with(&py, &root, "pivotry.output(42)", &table(), &[], TIME_LIMIT, &never).unwrap_err();
    assert!(e.message.contains("output() needs a table"), "{}", e.message);
    assert!(run_with(&py, &root, "   ", &table(), &[], TIME_LIMIT, &never).unwrap_err().message.starts_with("Type a script first"));
}

#[cfg(unix)]
fn fake_python(dir: &Path, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let p = dir.join("fakepython");
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

#[cfg(unix)]
#[test]
fn p2_a_run_is_stopped_at_the_time_limit_or_on_cancel_and_says_so() {
    let root = tmp("slow");
    let exe = fake_python(&root, "echo started; sleep 30");
    let t = std::time::Instant::now();
    let e = run_with(&exe, &root.join("w"), "x = 1", &table(), &[], Duration::from_millis(400), &never).unwrap_err();
    assert!(t.elapsed() < Duration::from_secs(10), "stopped, not waited out");
    assert!(e.message.starts_with("Python was stopped after 0 seconds, the time limit"), "{}", e.message);
    let t = std::time::Instant::now();
    let start = std::time::Instant::now();
    let cancel = move || start.elapsed() > Duration::from_millis(300);
    let e = run_with(&exe, &root.join("w2"), "x = 2", &table(), &[], TIME_LIMIT, &cancel).unwrap_err();
    assert!(t.elapsed() < Duration::from_secs(10));
    assert_eq!(e.message, "Cancelled. Python was stopped; nothing was changed.");
}

#[cfg(unix)]
#[test]
fn p2_a_python_that_cannot_start_or_dies_says_what_to_do() {
    let root = tmp("dead");
    let e = run_with(Path::new("/no/such/python"), &root, "x = 1", &table(), &[], TIME_LIMIT, &never).unwrap_err();
    assert!(e.message.contains("Python could not start") && e.message.contains("Ask IT"), "{}", e.message);
    let exe = fake_python(&root, "echo boom >&2; exit 9");
    let e = run_with(&exe, &root.join("w"), "x = 1", &table(), &[], TIME_LIMIT, &never).unwrap_err();
    assert!(e.message.starts_with("Python stopped without saying why"), "{}", e.message);
    assert!(e.printed.contains("boom"), "{:?}", e.printed);
}

#[test]
fn p2_the_python_step_stops_the_pipeline_with_a_plain_message_when_python_is_missing() {
    let d = tmp("nopack");
    micro_parquet::paths::set_data_dir_override(Some(d.clone()));
    let lf = table().lazy();
    let r = micro_parquet::engine::apply_steps_to(lf, &[TransformStep::PythonScript { script: "df = df.head(1)".into(), tables: vec![] }]);
    micro_parquet::paths::set_data_dir_override(None);
    let e = format!("{:#}", r.err().expect("the step stops, it is never skipped"));
    assert!(e.contains("Python") && e.contains("Everything else in the app works without it"), "{e}");
}

#[test]
fn p2_the_step_is_written_and_read_back_exactly_and_exported_to_python() {
    let script = "import polars as pl\n# a \"quoted\" comment\ndf = df.filter(pl.col('Balance') > 0)\nprint(f\"{df.height} rows\")\n".to_string();
    let step = TransformStep::PythonScript { script: script.clone(), tables: vec![] };
    let text = micro_parquet::steps_lang::write_steps(std::slice::from_ref(&step));
    assert!(text.contains("Table.Python("), "{text}");
    let back = micro_parquet::steps_lang::read_steps(&text).unwrap();
    assert!(matches!(back.as_slice(), [TransformStep::PythonScript { script: s, tables }] if *s == script && tables.is_empty()), "read back exactly");
    assert_eq!(step.short_label(), "Python script: import polars as pl");
    let code = micro_parquet::macros::generate_python_polars_code(Path::new("a.csv"), false, &IngestionConfig::default(), &[step], None).unwrap();
    assert!(code.contains("pivotry = _PythonStep(df)") && code.contains("df = df.filter(pl.col('Balance') > 0)") && code.contains("lf = pivotry.result(df).lazy()"), "{code}");
}

#[test]
fn p2_the_editor_colours_python_and_tidy_cleans_spaces() {
    let text = "import polars as pl  # note\ndf = pl.col(\"A\") * 100\n";
    let toks = tokens(text);
    let kind_of = |w: &str| toks.iter().find(|(a, b, _)| &text[*a..*b] == w).map(|t| t.2);
    assert_eq!(kind_of("import"), Some(Tok::Keyword));
    assert_eq!(kind_of("# note"), Some(Tok::Comment));
    assert_eq!(kind_of("\"A\""), Some(Tok::Text));
    assert_eq!(kind_of("100"), Some(Tok::Number));
    assert_eq!(kind_of("col"), Some(Tok::Function));
    assert_eq!(toks.first().map(|t| t.0), Some(0));
    assert_eq!(toks.last().map(|t| t.1), Some(text.len()), "the pieces cover the text");
    assert_eq!(tidy("a = 1   \n\n\n\nif a:\n\tb = 2\n").as_deref(), Ok("a = 1\n\nif a:\n    b = 2\n"));
}
