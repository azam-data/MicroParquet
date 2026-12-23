//! v6 G4: suggestions in the SQL and Python editors, with the box under the word being typed.

use crate::ui::prelude::*;
use crate::ui::v6_e2_tests::rect_of;
use crate::ui::v6_e4_tests::sql_rig;

fn key(k: egui::Key) -> Vec<egui::Event> {
    vec![egui::Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]
}

/// The SQL editor with `text` in it, the cursor at its end, focused.
fn typing(name: &str, text: &str) -> crate::ui::render_tests_p4::Rig {
    let mut r = sql_rig(name, false);
    r.app.shell6.step_editor.as_mut().expect("open").text = text.to_string();
    let p = rect_of(&r, "editor").center();
    r.click(p);
    let id = egui::Id::unique("slog_text");
    let mut st = egui::TextEdit::load_state(&r.ctx, id).unwrap_or_default();
    st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(text.chars().count()))));
    st.store(&r.ctx, id);
    r.draw(3);
    r
}

fn box_top(r: &crate::ui::render_tests_p4::Rig) -> f32 {
    r.ctx.memory(|m| m.area_rect(egui::Id::unique("slog_ac"))).expect("the suggestions box is showing").top()
}

#[test]
fn g4_sql_editor_offers_columns_and_tab_puts_one_in() {
    let mut r = typing("g4_sql", "SELECT * FROM self WHERE Ba");
    r.step(vec![egui::Event::Text("l".into())]);
    r.draw(3);
    let ac = r.app.shell6.step_editor.as_ref().expect("open").ac.clone().expect("suggestions are showing");
    assert_eq!(ac.items[0], "Balance", "{:?}", ac.items);
    r.step(key(egui::Key::Tab));
    r.draw(3);
    assert_eq!(r.app.shell6.step_editor.as_ref().expect("open").text, "SELECT * FROM self WHERE Balance");
}

#[test]
fn g4_the_box_opens_under_the_word_being_typed() {
    let mut a = typing("g4_a", "SELECT Ba");
    a.step(vec![egui::Event::Text("l".into())]);
    a.draw(3);
    let first = box_top(&a);
    let mut b = typing("g4_b", "SELECT 1;\nSELECT 2;\nSELECT 3;\nSELECT Ba");
    b.step(vec![egui::Event::Text("l".into())]);
    b.draw(3);
    assert!(box_top(&b) > first + 20.0, "the box follows the cursor line down: {first} then {}", box_top(&b));
}

#[test]
fn g4_write_shots() {
    if std::env::var("G4_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("G4_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-g4-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    let mut r = typing("g4_shot", "SELECT \"Branch\", SUM(Ba");
    r.step(vec![egui::Event::Text("l".into())]);
    r.draw(4);
    let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
    let json = std::env::temp_dir().join(format!("g4_{}.json", std::process::id()));
    crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, false);
    let png = out_dir.join("Autocomplete-SQL.png");
    let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
    let _ = std::fs::remove_file(&json);
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
}
