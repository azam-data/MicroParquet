//! v6 E2: the step log editor (prototype `openIdeEditor('steps')`). `E2_WRITE_SHOTS=1` writes the pictures to
//! `target/v6-e2-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use crate::ui::v6::step_editor::Pane;
use micro_parquet::round::RoundMode;
use polars::prelude::{NamedFrom, Series};

/// Every panel round the editors' text open (they start closed): most tests press what is on them.
pub(super) fn all_panels(app: &mut MicroParquetApp) {
    let open = micro_parquet::settings::EditorPanels { list: true, helper: true, result: true, help: false };
    (app.settings.editors.steps, app.settings.editors.sql, app.settings.editors.python) = (open, open, open);
}

pub(super) fn rig(name: &str, dark: bool) -> Rig {
    let mut app = test_app(name);
    all_panels(&mut app);
    app.dark_mode = dark;
    let df = DataFrame::new(vec![
        Series::new("Branch".into(), &["Gulshan", "Motijheel", "Agrabad"]).into(),
        Series::new("Balance".into(), &[12_500_000.255f64, 8_400_000.5, 3_100_000.125]).into(),
        Series::new("Rate_Pct".into(), &[6.255f64, 9.5, 4.125]).into(),
    ])
    .expect("frame");
    let src = parquet_source(&app.paths.root_dir.clone(), "deposits", df);
    open_tab(&mut app, src, vec![TransformStep::RoundColumn { column: "Balance".into(), mode: RoundMode::Nearest, places: 2 }]);
    app.tabs[0].control_col = Some("Balance".into());
    app.apply(crate::ui::change::Change::no_undo(micro_parquet::shell6::Panel6::Data, "Add step: Round (table 'Loans')"));
    app.apply(crate::ui::change::Change::no_undo(micro_parquet::shell6::Panel6::Model, "Add link"));
    app.activate_panel6(micro_parquet::shell6::Panel6::Data);
    let (ctx, input) = screen(1.0, 1536.0, 864.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig { app, ctx, input, what: name.into() };
    r.draw(4);
    r.app.run_command(&r.ctx, micro_parquet::commands::CommandId::StepEditor);
    r.draw(4);
    r
}

pub(super) fn rect_of(r: &Rig, name: &str) -> egui::Rect {
    r.app.shell6.step_editor_rects.iter().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap_or_else(|| panic!("{name} is drawn: {:?}", r.app.shell6.step_editor_rects.iter().map(|(n, _)| n).collect::<Vec<_>>()))
}

#[test]
fn e2_the_editor_shows_each_tables_steps_then_every_change() {
    let r = rig("e2_open", false);
    let ed = r.app.shell6.step_editor.as_ref().expect("Ctrl+K / Advanced Step Editor opens the editor");
    assert!(ed.text.contains("Data.Table(\"Loans\")\nTable.Round(Prev, \"Balance\", 2)\n"), "{}", ed.text);
    assert!(ed.text.contains("// #2 · Model · ") && ed.text.contains("\n// Add link\n"), "{}", ed.text);
    for b in [crate::ui::v6::words::steplog::CHECK, "Export log", "Import log", "Audit CSV", "Replay on another file\u{2026}", "Apply changes", "page:All", "page:Model", "editor"] {
        rect_of(&r, b);
    }
    assert!(rect_of(&r, "Apply changes").right() > rect_of(&r, "Audit CSV").right(), "the prototype's order, left to right");
}

#[test]
fn e2_a_page_shows_only_its_changes_and_check_runs_every_step() {
    let mut r = rig("e2_page", false);
    let p = rect_of(&r, "page:Model").center();
    r.click(p);
    let ed = r.app.shell6.step_editor.as_ref().expect("open");
    assert_eq!(ed.page, "Model");
    assert!(!ed.text.contains("Data.Table") && ed.text.contains("Add link") && !ed.text.contains("Add step"), "{}", ed.text);
    let p = rect_of(&r, crate::ui::v6::words::steplog::CHECK).center();
    r.click(p);
    r.draw(4);
    match &r.app.shell6.step_editor.as_ref().expect("open").pane {
        // v6 G3a: the Model page's lines are its commands, read back and checked
        crate::ui::v6::step_editor::Pane::Message { ok: true, text } => assert!(text.contains("Model: 0 link(s)"), "{text}"),
        other => panic!("on the Model page its own commands are checked: {other:?}"),
    }
    let p = rect_of(&r, "page:All").center();
    r.click(p);
    let p = rect_of(&r, crate::ui::v6::words::steplog::CHECK).center();
    r.click(p);
    r.draw(4);
    match &r.app.shell6.step_editor.as_ref().expect("open").pane {
        Pane::Check(v) => {
            assert_eq!(v.len(), 1);
            assert!(v[0].stop.is_none(), "{v:?}");
            let (b, a) = (v[0].before.as_ref().expect("file totals"), v[0].after.as_ref().expect("step totals"));
            assert_eq!((b.rows, a.rows), (3, 3));
            assert!((a.sum.expect("sum") - 24_000_000.89).abs() < 1e-6, "{a:?}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn e2_apply_changes_goes_through_the_change_path_and_a_bad_step_is_named() {
    let mut r = rig("e2_apply", false);
    let log_before = r.app.project.step_log.len();
    // a step that cannot run: Check names it with its line and command
    if let Some(e) = r.app.shell6.step_editor.as_mut() {
        e.text = "Data.Table(\"Loans\")\nTable.Round(Prev, \"Balance\", 2)\nTable.RenameColumn(Prev, \"Nope\", \"X\")\n".into();
    }
    let p = rect_of(&r, crate::ui::v6::words::steplog::CHECK).center();
    r.click(p);
    r.draw(4);
    match &r.app.shell6.step_editor.as_ref().expect("open").pane {
        Pane::Check(v) => {
            let s = v[0].stop.as_ref().expect("stops");
            assert_eq!((s.step, s.line, s.command.as_str()), (2, 3, "Table.RenameColumn"));
            assert!(s.text().contains("Nope"), "{}", s.text());
        }
        other => panic!("{other:?}"),
    }
    // Apply: one change, undoable, logged
    if let Some(e) = r.app.shell6.step_editor.as_mut() {
        e.text = "Data.Table(\"Loans\")\nTable.Round(Prev, \"Balance\", 0)\nTable.RenameColumn(Prev, \"Rate_Pct\", \"Rate\")\n// a note\n".into();
    }
    let p = rect_of(&r, "Apply changes").center();
    r.click(p);
    assert!(r.app.shell6.step_editor.is_none(), "Apply closes the editor");
    assert_eq!(r.app.tabs[0].steps.len(), 2);
    assert_eq!(r.app.project.step_log.len(), log_before + 1, "one log line");
    assert!(r.app.project.step_log.last().is_some_and(|l| l.page == "Data" && l.change.contains("step log editor")));
    assert!(r.app.tabs[0].history.can_undo(), "Undo takes it back");
}

#[test]
fn e2_write_shots() {
    if std::env::var("E2_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("E2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-e2-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        let mut r = rig("e2_shot", dark);
        let p = rect_of(&r, crate::ui::v6::words::steplog::CHECK).center();
        r.click(p);
        r.draw(6);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("e2_{}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("StepLog{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}
