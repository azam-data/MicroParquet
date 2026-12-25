//! The saved code of the SQL and Python editors and the Python notebook, pressed as a person does. The parts that run Python need
//! a `python3` with Polars and matplotlib (made into a pack, as in `v6_p2_tests`); without one they say so and pass.

use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::notebook::Python;
use crate::ui::v6::step_editor::Kind;
use crate::ui::v6::words::{notebook as nw, pyeditor as pw, savedcode as cw, sqleditor as qw, steplog as sw};
use crate::ui::v6_e2_tests::{rect_of, rig};
use crate::ui::v6_p2_tests::{pack_lock, py_rig, with_real_python};
use micro_parquet::commands::CommandId;
use micro_parquet::python::kernel::Output;
use micro_parquet::saved_code::{CellKind, CodeCell, CodeKind};

fn sql_rig(name: &str) -> Rig {
    let mut r = rig(name, false);
    r.app.shell6.step_editor = None;
    r.draw(2);
    r.app.run_command(&r.ctx, CommandId::SqlEditor);
    r.draw(3);
    r
}

fn text(r: &Rig) -> String {
    r.app.shell6.step_editor.as_ref().expect("open").text.clone()
}

fn note(r: &Rig) -> Option<String> {
    r.app.shell6.step_editor.as_ref().expect("open").note.clone()
}

fn type_all(r: &mut Rig, s: &str) {
    r.app.shell6.step_editor.as_mut().expect("open").text = s.to_string();
    r.draw(2);
}

fn press(r: &mut Rig, label: &str) {
    let p = rect_of(r, label).center();
    r.click(p);
    r.draw(3);
}

fn key(r: &mut Rig, key: egui::Key, modifiers: egui::Modifiers) {
    r.step(vec![egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers }]);
    r.draw(2);
}

fn names(r: &Rig, k: CodeKind) -> Vec<String> {
    r.app.project.saved_code.iter().filter(|c| c.kind == k).map(|c| c.name.clone()).collect()
}

/// Opens the menu of the row `name` and picks `item`.
fn menu(r: &mut Rig, name: &str, item: &str) {
    press(r, &format!("more:{name}"));
    let p = r.draw(2);
    let at = p.boxes.iter().rev().find(|(t, _)| t == item).map(|(_, b)| b.center()).unwrap_or_else(|| panic!("{item} is in the menu"));
    r.click(at);
    r.draw(3);
}

#[test]
fn nb_queries_are_kept_by_name_and_opened_renamed_copied_and_deleted() {
    let mut r = sql_rig("nb_sql");
    let table = r.app.tabs[0].title.clone();
    let first = format!("{table} query");
    // nothing typed: nothing kept
    assert_eq!((text(&r).as_str(), note(&r)), (qw::STARTER, None));
    key(&mut r, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(r.app.shell6.step_editor.is_none() && r.app.project.saved_code.is_empty());
    r.app.project.active = true;
    r.app.project.saved_fp = r.app.project_fingerprint();
    // typed and closed: kept under the table's name, and the editor opens on it again
    r.app.run_command(&r.ctx, CommandId::SqlEditor);
    r.draw(3);
    type_all(&mut r, "SELECT Branch FROM self");
    key(&mut r, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(names(&r, CodeKind::Sql), [first.clone()]);
    assert!(r.app.project_unsaved(), "the project asks to be saved");
    assert!(r.app.project.step_log.iter().any(|l| l.change.contains(&first)));
    r.app.run_command(&r.ctx, CommandId::SqlEditor);
    r.draw(3);
    assert_eq!((text(&r).as_str(), note(&r)), ("SELECT Branch FROM self", Some(first.clone())));
    // a second one beside it; going back to the first keeps both
    press(&mut r, cw::NEW);
    assert_eq!((text(&r).as_str(), note(&r)), (qw::STARTER, None));
    type_all(&mut r, "SELECT Balance FROM self");
    press(&mut r, &format!("code:{first}"));
    assert_eq!(text(&r), "SELECT Branch FROM self");
    let second = format!("{first} 2");
    assert_eq!(names(&r, CodeKind::Sql), [first.clone(), second.clone()]);
    // rename: a name that is taken is refused, a free one is kept with Enter
    for (new, ok) in [(second.as_str(), false), ("Branches", true)] {
        menu(&mut r, &first, cw::RENAME);
        r.step(vec![egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }, egui::Event::Text(new.to_string())]);
        key(&mut r, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(note(&r).as_deref() == Some(new), ok, "{new}: {:?}", names(&r, CodeKind::Sql));
    }
    // duplicate opens the copy
    menu(&mut r, "Branches", cw::DUPLICATE);
    assert_eq!((text(&r).as_str(), note(&r).as_deref()), ("SELECT Branch FROM self", Some("Branches copy")));
    // delete asks first
    menu(&mut r, "Branches copy", cw::DELETE);
    assert_eq!(names(&r, CodeKind::Sql).len(), 3, "nothing is deleted yet");
    press(&mut r, &format!("{}:Branches copy", cw::DELETE_NOW));
    assert_eq!(names(&r, CodeKind::Sql), ["Branches".to_string(), second]);
    assert_eq!(note(&r), None);
    // the project file holds them, and the Python editor lists its own kind only
    let p = micro_parquet::project::Project { saved_code: r.app.project.saved_code.clone(), ..Default::default() };
    let back = micro_parquet::project::Project::from_json(&p.to_json().expect("text"), "x").expect("reads");
    assert_eq!(back.saved_code, r.app.project.saved_code);
    r.app.run_command(&r.ctx, CommandId::PythonEditor);
    r.draw(3);
    assert!(!r.app.shell6.step_editor_rects.iter().any(|(n, _)| n.starts_with("code:")));
}

#[test]
fn nb_the_code_of_steps_is_listed_and_opens_as_a_copy() {
    let mut r = sql_rig("nb_used");
    let table = r.app.tabs[0].title.clone();
    r.app.tabs[0].steps.push(TransformStep::SqlQuery { query: "SELECT Rate_Pct FROM self".into(), tables: vec![] });
    let n = r.app.tabs[0].steps.len();
    r.draw(2);
    press(&mut r, &format!("used:{}", cw::step(&table, n)));
    assert_eq!((text(&r).as_str(), note(&r)), ("SELECT Rate_Pct FROM self", None));
    press(&mut r, cw::NEW);
    assert!(r.app.project.saved_code.is_empty(), "a copy that was only looked at is not kept");
    press(&mut r, &format!("used:{}", cw::step(&table, n)));
    type_all(&mut r, "SELECT Rate_Pct, Branch FROM self");
    press(&mut r, cw::NEW);
    assert_eq!(names(&r, CodeKind::Sql), [cw::step(&table, n)]);
    assert!(matches!(&r.app.tabs[0].steps[n - 1], TransformStep::SqlQuery { query, .. } if query == "SELECT Rate_Pct FROM self"), "the step is as it was");
}

fn cells(r: &Rig) -> &[crate::ui::v6::notebook::Cell] {
    &r.app.shell6.notebook.as_ref().expect("a notebook").cells
}

/// Presses a button of cell `i`, which shows on the chosen cell.
fn tool(r: &mut Rig, label: &str, i: usize) {
    let at = rect_of(r, &format!("cell:{i}")).center();
    r.click(at);
    r.draw(2);
    press(r, &format!("{label}:{i}"));
}

/// Draws until no cell runs.
fn settle(r: &mut Rig) {
    for _ in 0..600 {
        r.draw(1);
        if r.app.shell6.notebook.as_ref().is_some_and(|n| !n.busy() && n.python != Python::Starting) {
            r.draw(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("a cell never ended: {:?}", r.app.shell6.notebook);
}

#[test]
fn nb_cells_run_like_jupyter_and_come_in_and_go_out_as_a_jupyter_file() {
    // (one test: the Python pack sits in the data folder, which the tests share)
    let _pack = pack_lock();
    let mut r = py_rig("nb_cells", false);
    if !cfg!(windows) {
        press(&mut r, nw::RUN_CELL);
        let nb = r.app.shell6.notebook.as_ref().expect("a notebook");
        assert!(matches!(&nb.python, Python::Closed(why) if why.contains("Everything else in the app works without it")), "{:?}", nb.python);
    }
    // cells are added, written as one script, and kept in the project as cells
    type_all(&mut r, "# %% [markdown]\n# # Balances\n\n# %%\nx = 2\nprint('hi')\n\n# %%\ndf.head(x)\n");
    assert_eq!(cells(&r).iter().map(|c| c.cell.kind).collect::<Vec<_>>(), [CellKind::Text, CellKind::Code, CellKind::Code]);
    tool(&mut r, nw::UP, 2);
    assert_eq!(cells(&r)[1].cell.text, "df.head(x)");
    tool(&mut r, nw::DELETE, 1);
    assert_eq!(cells(&r).len(), 2);
    press(&mut r, nw::UNDO_DELETE);
    tool(&mut r, nw::DOWN, 1);
    assert_eq!(text(&r), "# %% [markdown]\n# # Balances\n\n# %%\nx = 2\nprint('hi')\n\n# %%\ndf.head(x)\n");
    key(&mut r, egui::Key::Escape, egui::Modifiers::NONE);
    if !with_real_python(&mut r) {
        return;
    }
    assert_eq!(cells(&r).len(), 3, "opened again on the same notebook");
    // run them all: each result is under its own cell
    press(&mut r, nw::RUN_ALL);
    settle(&mut r);
    assert_eq!(cells(&r)[1].outputs, [Output::Text("hi\n".into())]);
    assert!(matches!(&cells(&r)[2].outputs[..], [Output::Table(t)] if t.total_rows == 2 && t.columns[0] == "Branch"), "{:?}", cells(&r)[2]);
    assert_eq!(cells(&r).iter().map(|c| c.ran).collect::<Vec<_>>(), [None, Some(1), Some(2)]);
    rect_of(&r, "out:2:0");
    let saved = &r.app.project.saved_code[0];
    assert_eq!(saved.cells, [CodeCell::note("# Balances"), CodeCell::code("x = 2\nprint('hi')"), CodeCell::code("df.head(x)")]);
    // typed in the last cell with the keys: Shift+Enter runs it and makes the next, which still knows x
    let at = rect_of(&r, "cell:2").center();
    r.click(at);
    key(&mut r, egui::Key::Enter, egui::Modifiers::SHIFT);
    settle(&mut r);
    assert_eq!((cells(&r).len(), cells(&r)[2].ran), (4, Some(3)));
    r.step(vec![egui::Event::Text("x + 40\nnope".into())]);
    key(&mut r, egui::Key::Enter, egui::Modifiers::COMMAND);
    settle(&mut r);
    assert!(matches!(&cells(&r)[3].outputs[..], [Output::Error { line: Some(2), message, .. }] if message.starts_with("NameError")), "{:?}", cells(&r)[3]);
    assert!(cells(&r)[3].cell.text.ends_with("nope"), "the key is not typed");
    // closed and opened again: the results and the variables are still there
    key(&mut r, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(r.app.shell6.step_editor.is_none());
    r.app.run_command(&r.ctx, CommandId::PythonEditor);
    r.draw(3);
    assert_eq!(cells(&r)[2].ran, Some(3));
    // Restart forgets the variables: the cell alone fails, after Run all it does not
    press(&mut r, nw::RESTART);
    settle(&mut r);
    assert!(cells(&r).iter().all(|c| c.ran.is_none()));
    tool(&mut r, nw::RUN_CELL, 2);
    settle(&mut r);
    assert!(matches!(&cells(&r)[2].outputs[..], [Output::Error { message, .. }] if message.contains("'x'")), "{:?}", cells(&r)[2]);
    // out to Jupyter and back
    let file = std::env::temp_dir().join(format!("nb_{}_{}.ipynb", micro_parquet::edition::EDITION_ID, std::process::id()));
    let to = file.clone();
    crate::ui::save_dialog::set_save_hook(Some(Box::new(move |_| Some(to.clone()))));
    press(&mut r, pw::EXPORT_JUPYTER);
    crate::ui::save_dialog::set_save_hook(None);
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("written")).expect("JSON");
    assert_eq!(v["cells"].as_array().map(Vec::len), Some(5), "the set-up cell and the four");
    r.app.test_pick = Some(file.clone());
    press(&mut r, pw::IMPORT);
    let _ = std::fs::remove_file(&file);
    let all = &r.app.project.saved_code;
    assert_eq!((all.len(), &all[0].cells), (2, &all[1].cells), "it comes in as a notebook of its own");
    assert_eq!(note(&r).as_deref(), file.file_stem().and_then(|s| s.to_str()));
    // the whole notebook runs clean, from the top, when it is kept: the fault is named by its cell
    press(&mut r, pw::SAVE_STEP);
    for _ in 0..400 {
        r.draw(1);
        if r.app.shell6.step_editor.as_ref().is_some_and(|e| e.job.is_none()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let p = r.draw(2);
    assert!(p.texts.iter().any(|t| t.0.contains("cell 4 from the top, its line 2")), "{:?}", r.app.shell6.step_editor.as_ref().map(|e| e.pane.clone()));
}

#[test]
fn nb_a_snippet_goes_into_the_chosen_cell() {
    let _pack = pack_lock();
    let mut r = py_rig("nb_snippet", false);
    assert_eq!(r.app.shell6.step_editor.as_ref().map(|e| e.kind), Some(Kind::Python));
    type_all(&mut r, "# %% [markdown]\n# Note\n\n# %%\na = 1\n");
    if !r.app.shell6.step_editor_rects.iter().any(|(n, _)| n == sw::HIDE) && !r.app.shell6.step_editor.as_ref().is_some_and(|e| e.helper) {
        press(&mut r, sw::HELPER);
    }
    let at = rect_of(&r, "cell:1").center();
    r.click(at);
    press(&mut r, "snippet:New column from Balance");
    assert!(cells(&r)[1].cell.text.contains("with_columns") && cells(&r)[0].cell.text == "Note", "{}", text(&r));
}

/// `NB_WRITE_SHOTS=1` writes the notebook and the SQL editor's list, light and dark, to `target/v6-nb-shots/<edition>/`.
#[test]
fn nb_write_shots() {
    if std::env::var("NB_WRITE_SHOTS").is_err() {
        return;
    }
    let _pack = pack_lock();
    let py = crate::ui::ds0_harness::python_bin().expect("NB_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-nb-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&dir).expect("the folder");
    let shot = |r: &mut Rig, name: &str, dark: bool| {
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = dir.join("mesh.json");
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    };
    for dark in [false, true] {
        let mut r = py_rig("nb_shot", dark);
        assert!(with_real_python(&mut r), "the pictures need Python");
        type_all(&mut r, "# %% [markdown]\n# # Balances by branch\n# Read on the **last date**. The rate is weighted by `Balance`.\n# - Top branches first\n\n# %%\ntop = df.sort(\"Balance\", descending=True)\nprint(\"Branches:\", top.height)\ntop\n\n# %%\nimport matplotlib.pyplot as plt\nfig, ax = plt.subplots(figsize=(6, 2.6))\nax.bar(top[\"Branch\"].to_list(), top[\"Balance\"].to_list(), color=\"#0f766e\")\nax.set_title(\"Balance by branch\")\n\n# %%\ntop[\"Balence\"].sum()\n");
        press(&mut r, nw::RUN_ALL);
        settle(&mut r);
        let at = rect_of(&r, "cell:1").center();
        r.click(at);
        r.draw(3);
        shot(&mut r, "Notebook", dark);
        r.app.shell6.step_editor.as_mut().expect("open").helper = false;
        r.draw(3);
        shot(&mut r, "Notebook-tall", dark);
        key(&mut r, egui::Key::Escape, egui::Modifiers::NONE);
        r.app.run_command(&r.ctx, CommandId::SqlEditor);
        r.draw(3);
        type_all(&mut r, "SELECT Branch, SUM(Balance) AS Total\nFROM self\nGROUP BY Branch");
        press(&mut r, qw::SAVE_STEP);
        for _ in 0..40 {
            r.draw(1);
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let name = note(&r).expect("saved");
        press(&mut r, &format!("more:{name}"));
        shot(&mut r, "SqlSavedCode", dark);
    }
}
