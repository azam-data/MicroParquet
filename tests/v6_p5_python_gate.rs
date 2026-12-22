//! v6 P5: Python in a project from someone else is asked about first. The gate (src/python/gate.rs) finds the scripts of a
//! project, remembers allowed ones on this PC only, and holds back Python steps and charts while Python is off.
use micro_parquet::python::gate;
use polars::prelude::*;
use std::sync::Mutex;

// the gate is one switch for the app, so these tests take turns
static TURN: Mutex<()> = Mutex::new(());

fn data_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("p5-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    micro_parquet::paths::set_data_dir_override(Some(d.clone()));
    d
}

fn project_json(step: &str, chart: &str) -> serde_json::Value {
    serde_json::json!({"tabs": [{"steps": [{"PythonScript": {"script": step, "tables": []}}, {"SortBy": {"col": "script"}}]}],
        "dashboard": {"tiles": [{"python": {"script": chart, "tables": []}}]}})
}

#[test]
fn scripts_are_found_in_steps_and_charts_and_a_changed_script_changes_the_fingerprint() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let p = project_json("print(1)", "pivotry.show(fig)");
    let scripts = gate::scripts_in(&p);
    assert_eq!(scripts.len(), 2);
    assert_eq!(gate::fingerprint(&scripts), gate::fingerprint(&[scripts[1].clone(), scripts[0].clone()]), "order does not matter");
    let changed = gate::scripts_in(&project_json("print(2)", "pivotry.show(fig)"));
    assert_ne!(gate::fingerprint(&scripts), gate::fingerprint(&changed));
    assert!(gate::scripts_in(&serde_json::json!({"tabs": [{"steps": [{"SortBy": {"col": "x"}}]}]})).is_empty());
}

#[test]
fn a_project_with_no_python_is_not_asked_about_and_an_allowed_one_is_asked_once() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let dir = data_dir("ask");
    assert!(gate::needs_asking(&serde_json::json!({"tabs": []})).is_none());
    let p = project_json("print(1)", "pivotry.show(fig)");
    let (count, fp) = gate::needs_asking(&p).expect("asks the first time");
    assert_eq!(count, 2);
    gate::remember(&fp);
    assert!(gate::needs_asking(&p).is_none(), "allowed before: not asked again");
    assert!(gate::needs_asking(&project_json("print(2)", "pivotry.show(fig)")).is_some(), "a changed script asks again");
    let kept = std::fs::read_to_string(dir.join("python_trusted.txt")).unwrap();
    assert!(kept.contains(&fp) && !kept.contains("print"), "only the fingerprint is kept, not the script");
    micro_parquet::paths::set_data_dir_override(None);
}

#[test]
fn while_python_is_off_a_step_stops_with_the_plain_message_and_a_chart_is_unavailable() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    gate::set_off(true);
    let lf = df!("a" => [1, 2]).unwrap().lazy();
    let Err(err) = micro_parquet::python::run_step(lf, "pivotry.output(df)", &[]) else { panic!("a step ran while Python was off") };
    assert_eq!(format!("{err:#}"), gate::OFF_MESSAGE);
    let df = df!("a" => [1, 2]).unwrap();
    match micro_parquet::python::run_chart(&df, "pivotry.show(fig)", &[], &|| false) {
        Err(micro_parquet::python::ChartError::Unavailable(m)) => assert_eq!(m, gate::OFF_MESSAGE),
        other => panic!("expected Unavailable, got {other:?}"),
    }
    gate::set_off(false);
    assert!(gate::held_back().is_none());
}
