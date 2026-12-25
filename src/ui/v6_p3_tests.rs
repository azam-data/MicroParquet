//! v6 P3: Python charts on the Visuals page. "+ Python Chart" opens the Python editor on a chart made from the table's columns,
//! with Save Chart instead of Save as Step; Run shows the picture over its numbers; Save Chart adds the visual, whose card is the
//! picture and whose inspector shows the script. The parts that run Python need a `python3` with Polars and matplotlib here (made
//! into a pack for the test); without one they say so and pass. `P3_WRITE_SHOTS=1` writes the Visuals page picture to
//! `target/v6-p3-shots/<edition>/`.

use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::python_editor::PyChart;
use crate::ui::v6::step_editor::{Kind, Pane};
use crate::ui::v6::visuals::VisAct;
use crate::ui::v6::words::pyeditor as w;
use crate::ui::v6_e2_tests::{rect_of, rig};

/// The Visuals page of the step editor's rig (a table "Loans": Branch, Balance, Rate_Pct), with "+ Python Chart" pressed.
fn chart_rig(name: &str, dark: bool) -> Rig {
    let mut r = rig(name, dark);
    let _ = std::fs::remove_dir_all(micro_parquet::python::pack_dir());
    r.app.shell6.step_editor = None;
    r.app.activate_panel6(micro_parquet::shell6::Panel6::Visuals);
    r.draw(2);
    r.app.apply_visual_act(&r.ctx.clone(), None, VisAct::NewPythonChart);
    r.draw(4);
    r
}

/// Makes the data folder's Python pack from this machine's `python3`, when it has Polars and matplotlib.
fn real_pack() -> bool {
    if cfg!(windows) {
        return false;
    }
    let Ok(out) = std::process::Command::new("python3").args(["-c", "import polars, matplotlib, sys; print(sys.executable)"]).output() else { return false };
    if !out.status.success() {
        eprintln!("no python3 with Polars and matplotlib here: the run part of this test is skipped");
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
    true
}

/// Presses the named button and draws until Python's answer is in.
fn press(r: &mut Rig, label: &str) {
    let p = rect_of(r, label).center();
    r.click(p);
    for _ in 0..600 {
        r.draw(2);
        if !matches!(r.app.shell6.step_editor.as_ref().map(|e| &e.pane), Some(Pane::Busy(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    r.draw(4);
}

/// Saves the chart the editor shows and waits for the new visual's tab.
fn save_chart(r: &mut Rig) -> u64 {
    press(r, w::SAVE_CHART);
    for _ in 0..200 {
        r.draw(2);
        if let Some(id) = r.app.chart_tabs.iter().find(|(_, i)| i.data.spec.python.is_some()).map(|(id, _)| *id) {
            return id;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("no Python chart was added: {} / {:?}", r.app.status_message, r.app.shell6.step_editor.as_ref().map(|e| e.pane.clone()));
}

#[test]
fn p3_new_python_chart_opens_the_editor_on_a_chart_of_the_table_and_runs_saves_and_shows_it() {
    let _pack = crate::ui::v6_p2_tests::pack_lock();
    // (one test: the pack sits in the data folder, which the tests share)
    let mut r = chart_rig("p3_new", false);
    let ed = r.app.shell6.step_editor.as_ref().expect("+ Python Chart opens the Python editor");
    assert_eq!((ed.kind, ed.py_chart.is_some()), (Kind::Python, true));
    assert!(matches!(ed.py_chart, Some(PyChart::New(_))));
    assert!(ed.text.contains("group_by(\"Branch\")") && ed.text.contains("pivotry.show(fig, data=totals)"), "a chart of the table's own columns: {}", ed.text);
    rect_of(&r, w::SAVE_CHART);
    assert!(!r.app.shell6.step_editor_rects.iter().any(|(n, _)| n == w::SAVE_STEP || n == w::SAVE_AS_CHART), "a chart is kept with Save Chart only");
    if !cfg!(windows) {
        // no Python: the pane says so, and Save Chart adds nothing
        assert!(matches!(r.app.shell6.step_editor.as_ref().map(|e| e.pane.clone()), Some(Pane::Message { ok: false, .. })));
        press(&mut r, w::SAVE_CHART);
        assert!(r.app.chart_tabs.is_empty(), "nothing was added");
    }
    if !real_pack() {
        return;
    }
    press(&mut r, w::RUN);
    match r.app.shell6.step_editor.as_ref().map(|e| e.pane.clone()) {
        Some(Pane::Python(p)) => {
            let ok = p.result.as_ref().unwrap_or_else(|e| panic!("{e:?}"));
            assert!(p.picture.as_ref().is_some_and(|pic| pic.w > 1000), "the picture at 2x: {:?}", p.picture);
            assert_eq!(ok.table.total_rows, 3, "the numbers behind it: one total per branch");
        }
        other => panic!("{other:?}"),
    }
    let id = save_chart(&mut r);
    let info = &r.app.chart_tabs[&id];
    assert!(info.data.picture.is_some(), "the visual is the picture");
    assert!(info.data.spec.python.as_ref().is_some_and(|p| p.last.is_some()), "its last picture is kept for the project");
    assert!(matches!(r.app.shell6.step_editor.as_ref().and_then(|e| e.py_chart), Some(PyChart::Visual(v)) if v == id), "Save Chart now changes this chart");
    assert!(r.app.project.step_log.iter().any(|l| l.change.contains("Python chart")), "{:?}", r.app.project.step_log.iter().map(|l| l.change.clone()).collect::<Vec<_>>());
    // a changed script is kept through the page's change path (Undo puts the old one back)
    let new = r.app.shell6.step_editor.as_ref().unwrap().text.replace("(top 10)", "(all)");
    r.app.shell6.step_editor.as_mut().unwrap().text = new;
    r.draw(2);
    press(&mut r, w::SAVE_CHART);
    assert!(r.app.visual_spec(id).and_then(|s| s.python).is_some_and(|p| p.script.contains("(all)")));
    r.app.shell6.step_editor = None;
    r.draw(2);
    r.app.undo_across_panels();
    r.draw(2);
    assert!(r.app.visual_spec(id).and_then(|s| s.python).is_some_and(|p| p.script.contains("(top 10)")), "Undo puts the old script back");
}

#[test]
fn p3_write_shots() {
    let _pack = crate::ui::v6_p2_tests::pack_lock();
    if std::env::var("P3_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("P3_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-p3-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        let mut r = chart_rig("p3_shot", dark);
        assert!(real_pack(), "P3_WRITE_SHOTS=1 needs python3 with Polars and matplotlib");
        press(&mut r, w::RUN);
        let id = save_chart(&mut r);
        r.app.shell6.step_editor = None;
        if let Some(i) = r.app.tabs.iter().position(|t| t.id == id) {
            r.app.active_tab = i;
        }
        r.draw(6);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("p3_{}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("Visuals-PythonChart{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}

/// The owner's rule (7 Dec): a rate column is never added up. The chart starter and the snippets total the balance; a rate is
/// averaged with the balance as weight, or a plain average (said so) when there is no balance column.
#[test]
fn p3_the_starter_never_sums_a_rate() {
    let _pack = crate::ui::v6_p2_tests::pack_lock();
    use crate::ui::v6::python_editor::{chart_starter, snippets, PyCols};
    use micro_parquet::treat_as::{script_rate, script_value, Roles};
    let of = |cols: &[(&str, bool)]| {
        let cols: Vec<(String, bool, bool)> = cols.iter().map(|(n, num)| (n.to_string(), *num, false)).collect();
        let numeric: Vec<String> = cols.iter().filter(|c| c.1).map(|c| c.0.clone()).collect();
        let roles = Roles::from_pairs([]);
        PyCols { closing: Vec::new(), value: script_value(&numeric, None, &roles), rate: script_rate(&numeric, None, &roles), cols }
    };
    // the user's table: the rate comes first, the balance later
    let pc = of(&[("Branch", false), ("Int_Rate", true), ("Account_No", true), ("Balance", true)]);
    let s = chart_starter(&pc);
    assert!(s.contains("pl.col(\"Balance\").sum()") && !s.contains("pl.col(\"Int_Rate\").sum()"), "{s}");
    let sn = snippets(&pc);
    let all: String = sn.iter().map(|(n, c)| format!("{n}\n{c}\n")).collect();
    assert!(!all.contains("pl.col(\"Int_Rate\").sum()") && !all.contains("Account_No"), "{all}");
    assert!(all.contains("((pl.col(\"Int_Rate\") * pl.col(\"Balance\")).sum() / pl.col(\"Balance\").sum())"), "the rate weighted by the balance: {all}");
    // only a rate: a plain average, and the title says why
    let s = chart_starter(&of(&[("Branch", false), ("Int_Rate", true)]));
    assert!(s.contains("pl.col(\"Int_Rate\").mean()") && s.contains("plain average: no balance column"), "{s}");
}
