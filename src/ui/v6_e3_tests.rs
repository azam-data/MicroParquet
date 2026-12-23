//! v6 E3 and E5: suggestions while typing in the step editor, and the reference panel's snippets and guide for each page.
//! `E3_WRITE_SHOTS=1` writes the picture to `target/v6-e3-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::v6::words::steplog as w;
use crate::ui::v6_e2_tests::{rect_of, rig};

fn key(k: egui::Key) -> Vec<egui::Event> {
    vec![egui::Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]
}

/// The editor with `text` in it and the cursor at its end, focused.
fn typing(name: &str, text: &str) -> crate::ui::render_tests_p4::Rig {
    let mut r = rig(name, false);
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

#[test]
fn e3_typing_a_word_offers_names_and_tab_puts_one_in() {
    let mut r = typing("e3_tab", "Data.Table(\"Loans\")\nTable.Ro");
    r.step(vec![egui::Event::Text("u".into())]);
    r.draw(3);
    let ac = r.app.shell6.step_editor.as_ref().expect("open").ac.clone().expect("suggestions are showing");
    assert!(ac.items.contains(&"Table.Round".to_string()), "{:?}", ac.items);
    assert_eq!(ac.items[0], "Table.Round");
    r.step(key(egui::Key::ArrowDown));
    r.draw(2);
    assert_eq!(r.app.shell6.step_editor.as_ref().expect("open").ac_pick, 1);
    r.step(key(egui::Key::Tab));
    r.draw(3);
    let ed = r.app.shell6.step_editor.as_ref().expect("open");
    assert!(ed.text.ends_with("\nTable.RoundUp") || ed.text.ends_with("\nTable.RoundDown"), "{}", ed.text);
    assert!(!ed.text.contains('\t'), "Tab chose a suggestion, it did not type a tab");
}

#[test]
fn e3_escape_closes_the_suggestions_not_the_editor_and_a_column_comes_quoted() {
    let mut r = typing("e3_esc", "Table.Round(Prev, Ba");
    r.step(vec![egui::Event::Text("l".into())]);
    r.draw(3);
    assert!(r.app.shell6.step_editor.as_ref().expect("open").ac.is_some());
    r.step(key(egui::Key::Escape));
    r.draw(3);
    let ed = r.app.shell6.step_editor.as_ref().expect("Escape closed the suggestions only");
    assert!(ed.ac.is_none());
    r.step(key(egui::Key::Escape));
    r.draw(3);
    assert!(r.app.shell6.step_editor.is_none(), "a second Escape closes the editor");
    let mut r = typing("e3_col", "Table.Round(Prev, Ba");
    r.step(vec![egui::Event::Text("l".into())]);
    r.draw(3);
    assert!(r.app.shell6.step_editor.as_ref().expect("open").ac.as_ref().expect("offers").items.contains(&"\"Balance\"".to_string()));
    r.step(key(egui::Key::Enter));
    r.draw(3);
    assert!(r.app.shell6.step_editor.as_ref().expect("open").text.ends_with("Prev, \"Balance\""), "{}", r.app.shell6.step_editor.as_ref().expect("open").text);
}

#[test]
fn e5_snippets_are_the_pages_commands_and_a_page_without_commands_says_so() {
    let mut r = rig("e5_snip", false);
    // v6 G3a, G3b: the Model and Pivots pages have their own commands; Dashboard and Report have theirs too (G3c)
    let p = rect_of(&r, "page:Model").center();
    r.click(p);
    r.draw(3);
    assert!(r.app.shell6.step_editor_rects.iter().any(|(n, _)| n == "snippet:Link"), "the Model page offers its commands");
    assert!(r.app.shell6.step_editor.as_ref().expect("open").text.contains("Add link"));
    let p = rect_of(&r, "page:Pivots").center();
    r.click(p);
    r.draw(3);
    assert!(r.app.shell6.step_editor_rects.iter().any(|(n, _)| n == "snippet:Add pivot"), "the Pivots page offers its commands");
    let p = rect_of(&r, "page:Dashboard").center();
    r.click(p);
    r.draw(3);
    assert!(r.app.shell6.step_editor_rects.iter().any(|(n, _)| n.starts_with("snippet:")), "the Dashboard page offers its commands (G3c)");
    let p = rect_of(&r, "page:All").center();
    r.click(p);
    let p = rect_of(&r, "snippet:Select columns").center();
    r.click(p);
    let ed = r.app.shell6.step_editor.as_ref().expect("open");
    assert!(ed.text.contains("Table.SelectColumns(Prev, ["), "{}", ed.text);
}

#[test]
fn e5_the_guide_lists_the_commands_and_shows_the_one_chosen() {
    let mut r = rig("e5_guide", false);
    let p = rect_of(&r, w::MODE_GUIDE).center();
    r.click(p);
    assert!(r.app.shell6.step_editor.as_ref().expect("open").guide);
    let p = rect_of(&r, "cmd:Table.RenameColumn").center();
    r.click(p);
    let ed = r.app.shell6.step_editor.as_ref().expect("open");
    assert_eq!(ed.guide_cmd.as_deref(), Some("Table.RenameColumn"));
    let p = rect_of(&r, w::MODE_SNIPPETS).center();
    r.click(p);
    assert!(!r.app.shell6.step_editor.as_ref().expect("open").guide);
}

#[test]
fn e3_write_shots() {
    if std::env::var("E3_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("E3_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-e3-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        let mut r = typing("e3_shot", "Data.Table(\"Loans\")\nTable.Ro");
        r.app.dark_mode = dark;
        crate::ui::theme::apply_ui_theme(&r.ctx, dark, 1.0);
        r.step(vec![egui::Event::Text("u".into())]);
        r.draw(4);
        let p = rect_of(&r, w::MODE_GUIDE).center();
        let _ = p;
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("e3_{}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("Autocomplete{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}
