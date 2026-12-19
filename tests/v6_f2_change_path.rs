//! v6 F2: one change path. Only `src/ui/change.rs` pushes to an undo stack or writes the step log, and the old undo types are
//! gone. The project file holds the log, and a file without it is refused.

use micro_parquet::change::LogLine;
use micro_parquet::project::Project;
use std::path::Path;

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).expect("src folder").flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn f2_only_the_change_path_pushes_undo_or_writes_the_log() {
    let mut files = Vec::new();
    rust_files(Path::new("src"), &mut files);
    let only_there = [".undo_stack.push(", ".history.push(", ".step_log.push("];
    let gone = ["record_undo(", "StepHistory", "GlobalUndoStack", "push_dashboard_undo", "push_measures_undo", ".push_undo("];
    let mut bad = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).expect("read");
        let is_path = f.ends_with("ui/change.rs");
        for pat in only_there {
            if !is_path && text.contains(pat) {
                bad.push(format!("{}: {pat}", f.display()));
            }
        }
        for pat in gone {
            if text.contains(pat) && !f.ends_with("ui/f2_tests.rs") {
                bad.push(format!("{}: {pat} (old undo code)", f.display()));
            }
        }
    }
    assert!(bad.is_empty(), "changes must go through MicroParquetApp::apply:\n{}", bad.join("\n"));
}

#[test]
fn f2_the_project_file_keeps_the_step_log() {
    let mut p = Project::default();
    p.step_log.push(LogLine { page: "Visuals".into(), at: "2026-12-19 15:00:00".into(), who: "azam".into(), change: "Add Balance to Values".into() });
    let text = p.to_json().expect("writes");
    let back = Project::from_json(&text, "x.mpproj").expect("reads");
    assert_eq!(back.step_log, p.step_log);
    // a file of this version without the log is refused, never filled in
    let mut v: serde_json::Value = serde_json::from_str(&text).expect("json");
    v.as_object_mut().expect("object").remove("step_log");
    let e = Project::from_json(&v.to_string(), "x.mpproj").err().expect("refused");
    assert!(format!("{e:#}").contains("missing field `step_log`"), "{e:#}");
}

#[test]
fn f2_an_empty_project_writes_an_empty_log() {
    let text = Project::default().to_json().expect("writes");
    assert!(text.contains("\"step_log\": []"), "every part is written");
}
