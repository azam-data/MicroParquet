//! v6 P2: the full-screen Python editor (prototype `openIdeEditor('python')`): the toolbar, the plain message when Python
//! cannot be used, Run Script with the live result and printed output, Save as Step through the change path, and Escape
//! keeping the script. The parts that run Python need a `python3` with Polars on this machine (made into a pack for the
//! test); without one they say so and pass. `P2_WRITE_SHOTS=1` writes the picture to `target/v6-p2-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::step_editor::{Kind, Pane};
use crate::ui::v6::words::{pyeditor as w, steplog as sw};
use crate::ui::v6_e2_tests::{rect_of, rig};
use micro_parquet::commands::CommandId;

/// Held by every test that makes or removes the Python pack: it sits in the data folder, which the tests share.
pub(crate) fn pack_lock() -> std::sync::MutexGuard<'static, ()> {
    static PACK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    PACK.lock().unwrap_or_else(|e| e.into_inner())
}

/// The step editor's rig with the Python editor open instead.
pub(crate) fn py_rig(name: &str, dark: bool) -> Rig {
    let mut r = rig(name, dark);
    // no pack left from an earlier run of the tests (the test data folder is kept)
    let _ = std::fs::remove_dir_all(micro_parquet::python::pack_dir());
    r.app.shell6.step_editor = None;
    r.draw(2);
    r.app.run_command(&r.ctx, CommandId::PythonEditor);
    r.draw(4);
    r
}

/// Makes the data folder's Python pack from this machine's `python3`, when it has Polars. Then opens the editor again,
/// so it sees the pack.
pub(crate) fn with_real_python(r: &mut Rig) -> bool {
    let Ok(out) = std::process::Command::new("python3").args(["-c", "import polars, sys; print(sys.executable)"]).output() else { return false };
    if !out.status.success() || cfg!(windows) {
        eprintln!("no python3 with Polars here: the run part of this test is skipped");
        return false;
    }
    let exe = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let dir = micro_parquet::python::pack_dir();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    let libs: Vec<String> = micro_parquet::python::pack::REQUIRED_LIBRARIES.iter().map(|l| format!("\"{l}\": \"1\"")).collect();
    std::fs::write(dir.join("pack.json"), format!("{{\"format\": 1, \"python\": \"3.12.0\", \"platform\": \"test\", \"libraries\": {{{}}}}}", libs.join(", "))).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(exe, dir.join("bin").join("python3")).unwrap();
    r.app.shell6.step_editor = None;
    r.draw(2);
    r.app.run_command(&r.ctx, CommandId::PythonEditor);
    r.draw(4);
    true
}

/// The Script side of the switch: one text and its live result.
pub(crate) fn script_style(r: &mut Rig) {
    r.app.code_style(false);
    r.draw(4);
}

fn set_text(r: &mut Rig, text: &str) {
    r.app.shell6.step_editor.as_mut().expect("open").text = text.to_string();
    r.draw(2);
}

/// Presses the named button and draws until Python's answer is in.
fn press(r: &mut Rig, label: &str) {
    let p = rect_of(r, label).center();
    r.click(p);
    for _ in 0..400 {
        r.draw(2);
        if !matches!(r.app.shell6.step_editor.as_ref().map(|e| &e.pane), Some(Pane::Busy(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    r.draw(4);
}

fn pane(r: &Rig) -> Pane {
    r.app.shell6.step_editor.as_ref().expect("open").pane.clone()
}

#[test]
fn p2_the_command_and_the_ribbon_open_the_python_editor_with_the_prototypes_buttons() {
    let _pack = pack_lock();
    let mut r = py_rig("p2_open", false);
    script_style(&mut r);
    let ed = r.app.shell6.step_editor.as_ref().expect("Ctrl+K / Python Editor opens it");
    assert_eq!(ed.kind, Kind::Python);
    assert_eq!(ed.text, micro_parquet::python::syntax::STARTER);
    for b in [w::IMPORT, w::EXPORT, sw::TIDY, sw::COPY, sw::HELPER, w::RUN, w::SAVE_STEP, "editor"] {
        rect_of(&r, b);
    }
    assert!(!r.app.shell6.step_editor_rects.iter().any(|(n, _)| n.starts_with("page:") || n == crate::ui::v6::words::sqleditor::OPEN_TAB), "no pages list, no Open Result in New Tab");
    assert!(rect_of(&r, w::SAVE_STEP).right() > rect_of(&r, w::RUN).right(), "the prototype's order");
    let titles: Vec<String> = ed.snippets.iter().map(|s| s.0.clone()).collect();
    assert_eq!(titles, [w::CHART_SNIPPET, "New column from Balance", "Total Balance by Branch", "Average Rate_Pct (weighted by Balance) by Branch", "Top-5 share of Balance", "Work in pandas"]);
    // the ribbon's Python Editor is live (it was dimmed until P2), and the old SQL panel button is gone
    let items = micro_parquet::ribbon::items(micro_parquet::ribbon::RibbonTab::View);
    assert!(items.iter().any(|i| matches!(i, micro_parquet::ribbon::Item::Button { label: "Python Editor", act: micro_parquet::ribbon::Act::Cmd(CommandId::PythonEditor), .. })), "{items:?}");
    assert!(!format!("{items:?}").contains("SQL panel"));
}

#[test]
fn p2_without_python_it_says_what_failed_then_with_python_run_and_save_as_step_work() {
    // (one test: the pack sits in the data folder, which the tests share)
    let _pack = pack_lock();
    let mut r = py_rig("p2_run", false);
    script_style(&mut r);
    if !cfg!(windows) {
        match pane(&r) {
            Pane::Message { ok: false, text } => assert!(text.contains("Python") && text.ends_with("Everything else in the app works without it."), "{text}"),
            other => panic!("{other:?}"),
        }
        press(&mut r, w::RUN);
        assert!(matches!(pane(&r), Pane::Python(p) if p.result.as_ref().is_err_and(|e| e.message.contains("Everything else in the app works without it"))), "{:?}", pane(&r));
        // Escape closes it and keeps the script; nothing was added
        set_text(&mut r, "df = df.head(2)\n");
        r.step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: Some(egui::Key::Escape), pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
        r.draw(2);
        assert!(r.app.shell6.step_editor.is_none());
        assert_eq!(r.app.project.saved_code[0].cells[0].text, "df = df.head(2)\n");
        assert_eq!(r.app.tabs[0].steps.len(), 1, "nothing was added");
        r.app.run_command(&r.ctx, CommandId::PythonEditor);
        r.draw(4);
    }
    if !with_real_python(&mut r) {
        return;
    }
    assert!(matches!(pane(&r), Pane::Ready(ref s) if s.contains("\"Loans\"") && s.contains("3 rows")), "{:?}", pane(&r));
    set_text(&mut r, "import polars as pl\nprint('hello from python')\ndf = df.filter(pl.col('Balance') > 5_000_000)\npivotry.output(df)\n");
    press(&mut r, w::RUN);
    match pane(&r) {
        Pane::Python(p) => {
            let ok = p.result.as_ref().unwrap_or_else(|e| panic!("{e:?}"));
            assert_eq!((ok.table.total_rows, ok.table.rows[0][0].as_str(), ok.table.rows[0][1].as_str()), (2, "Gulshan", "12,500,000.26"));
            assert!(ok.printed.contains("hello from python"));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(r.app.tabs[0].steps.len(), 1, "Run adds nothing");
    press(&mut r, w::SAVE_STEP);
    for _ in 0..100 {
        r.draw(2);
        if r.app.tabs[0].cached_slice.height() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(matches!(r.app.tabs[0].steps.last(), Some(TransformStep::PythonScript { script, .. }) if script.contains("hello from python")));
    assert_eq!(r.app.tabs[0].cached_slice.height(), 2, "the step ran in the pipeline: {}", r.app.status_message);
    assert!(r.app.project.step_log.iter().any(|l| l.change.contains("Python")), "the step log has the line: {:?}", r.app.project.step_log.iter().map(|l| l.change.clone()).collect::<Vec<_>>());
    // an error names the line, and nothing is added
    set_text(&mut r, "x = 1\ny = nope\n");
    press(&mut r, w::SAVE_STEP);
    assert!(matches!(pane(&r), Pane::Python(p) if p.result.as_ref().is_err_and(|e| e.line == Some(2))), "{:?}", pane(&r));
    assert_eq!(r.app.tabs[0].steps.len(), 2);
}

#[test]
fn p2_write_shots() {
    if std::env::var("P2_WRITE_SHOTS").is_err() {
        return;
    }
    let _pack = pack_lock();
    let py = crate::ui::ds0_harness::python_bin().expect("P2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-p2-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        let mut r = py_rig("p2_shot", dark);
        if with_real_python(&mut r) {
            set_text(&mut r, "# Total balance by branch, weighted rate\nimport polars as pl\n\nsummary = (\n    df.group_by(\"Branch\")\n    .agg(\n        pl.col(\"Balance\").sum().round(2).alias(\"Total_Balance\"),\n        ((pl.col(\"Balance\") * pl.col(\"Rate_Pct\")).sum() / pl.col(\"Balance\").sum()).round(2).alias(\"WAVG_Rate\"),\n    )\n    .sort(\"Total_Balance\", descending=True)\n)\nprint(summary)\npivotry.output(summary)\n");
            press(&mut r, w::RUN);
        }
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("p2_{}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("PythonEditor{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}

#[test]
fn p2_tidy_lays_the_script_out_and_names_a_wrongly_indented_line() {
    let _pack = pack_lock();
    let mut r = py_rig("p2_tidy", false);
    script_style(&mut r);
    set_text(&mut r, "x=1\nif x:\n  y=x\n");
    press(&mut r, sw::TIDY);
    assert_eq!(r.app.shell6.step_editor.as_ref().expect("open").text, "x = 1\nif x:\n    y = x\n");
    set_text(&mut r, "x=1\n    y=2\n");
    press(&mut r, sw::TIDY);
    assert_eq!(r.app.shell6.step_editor.as_ref().expect("open").text, "x=1\n    y=2\n", "nothing is moved");
    assert!(matches!(pane(&r), Pane::Message { ok: false, ref text } if text.contains("Line 2: it is indented more")), "{:?}", pane(&r));
    // in a notebook the message names the cell and its own line
    r.app.code_style(true);
    r.draw(4);
    set_text(&mut r, "# %%\na=1\n\n# %%\nb=2\n    c=3\n");
    press(&mut r, sw::TIDY);
    assert!(matches!(pane(&r), Pane::Message { ok: false, ref text } if text.contains("Cell 2 from the top, its line 2")), "{:?}", pane(&r));
}
