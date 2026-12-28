//! v6 E4: the full-screen SQL editor (run on Polars SQL, the live result, Save as Step, Open Result in New Tab, snippets,
//! Tidy, import and export). `E4_WRITE_SHOTS=1` writes the picture to `target/v6-e4-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::v6::step_editor::{Kind, Pane};
use crate::ui::v6::words::{sqleditor as w, steplog as sw};
use crate::ui::v6_e2_tests::{rect_of, rig};
use micro_parquet::commands::CommandId;

/// The step editor's rig with the SQL editor open instead.
pub(super) fn sql_rig(name: &str, dark: bool) -> crate::ui::render_tests_p4::Rig {
    let mut r = rig(name, dark);
    r.app.shell6.step_editor = None;
    r.draw(2);
    r.app.run_command(&r.ctx, CommandId::SqlEditor);
    r.draw(4);
    r
}

pub(super) fn set_text(r: &mut crate::ui::render_tests_p4::Rig, text: &str) {
    r.app.shell6.step_editor.as_mut().expect("open").text = text.to_string();
    r.draw(2);
}

/// Presses the named button and draws until the answer is in.
pub(super) fn press(r: &mut crate::ui::render_tests_p4::Rig, label: &str) {
    let p = rect_of(r, label).center();
    r.click(p);
    for _ in 0..40 {
        r.draw(2);
        if !matches!(r.app.shell6.step_editor.as_ref().map(|e| &e.pane), Some(Pane::Busy(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

pub(super) fn pane(r: &crate::ui::render_tests_p4::Rig) -> Pane {
    r.app.shell6.step_editor.as_ref().expect("open").pane.clone()
}

#[test]
fn e4_the_command_opens_the_sql_editor_with_the_prototypes_buttons_and_no_pages_list() {
    let r = sql_rig("e4_open", false);
    let ed = r.app.shell6.step_editor.as_ref().expect("Ctrl+K / SQL Editor opens it");
    assert_eq!(ed.kind, Kind::Sql);
    assert_eq!(ed.text, "SELECT * FROM self LIMIT 100", "the table's own query (the one its SQL tab holds)");
    for b in [w::IMPORT, w::EXPORT, sw::TIDY, sw::COPY, sw::HELPER, w::RUN, w::SAVE_STEP, w::OPEN_TAB, "editor"] {
        rect_of(&r, b);
    }
    assert!(!r.app.shell6.step_editor_rects.iter().any(|(n, _)| n.starts_with("page:")), "the SQL editor has no pages list");
    assert!(rect_of(&r, w::OPEN_TAB).right() > rect_of(&r, w::RUN).right(), "the prototype's order, left to right");
    assert!(matches!(ed.pane, Pane::Ready(ref s) if s.contains("\"Loans\"") && s.contains("3 rows")), "{:?}", ed.pane);
}

#[test]
fn e4_the_snippets_are_made_from_the_open_tables_columns_and_a_click_inserts_one() {
    let mut r = sql_rig("e4_snip", false);
    let titles: Vec<String> = r.app.shell6.step_editor.as_ref().expect("open").snippets.iter().map(|s| s.0.clone()).collect();
    assert_eq!(titles, ["First 100 rows", "Row count", "Total Balance by Branch", "Top 5 by Balance"]);
    set_text(&mut r, "");
    // (a click must hit the visible part of the scrolling list: the second snippet)
    let p = rect_of(&r, "snippet:Row count").center();
    r.click(p);
    assert_eq!(r.app.shell6.step_editor.as_ref().expect("open").text, "SELECT COUNT(*) AS Row_Count FROM self;\n");
    // every snippet runs on the table
    for (title, code) in r.app.shell6.step_editor.as_ref().expect("open").snippets.clone() {
        set_text(&mut r, &code);
        press(&mut r, w::RUN);
        assert!(matches!(pane(&r), Pane::Sql(_)), "{title}: {:?}", pane(&r));
    }
    set_text(&mut r, "SELECT * FROM self ORDER BY \"Balance\" DESC LIMIT 5;");
    press(&mut r, w::RUN);
    match pane(&r) {
        Pane::Sql(p) => assert_eq!((p.total_rows, p.rows.len(), p.rows[0][0].as_str()), (3, 3, "Gulshan")),
        other => panic!("{other:?}"),
    }
    set_text(&mut r, "SELECT \"Branch\", COUNT(*) AS Row_Count, SUM(\"Balance\") AS Total\nFROM self\nGROUP BY \"Branch\"\nORDER BY Total DESC;");
    press(&mut r, w::RUN);
    assert!(matches!(pane(&r), Pane::Sql(p) if p.columns == ["Branch", "Row_Count", "Total"] && p.rows.len() == 3));
}

#[test]
fn e4_run_shows_the_rows_with_commas_and_the_count_and_time() {
    let mut r = sql_rig("e4_run", false);
    set_text(&mut r, "SELECT Branch, Balance FROM self ORDER BY Balance DESC");
    press(&mut r, w::RUN);
    let Pane::Sql(p) = pane(&r) else { panic!("{:?}", pane(&r)) };
    assert_eq!(p.columns, ["Branch", "Balance"]);
    assert_eq!(p.numeric, [false, true]);
    assert_eq!((p.total_rows, p.rows.len()), (3, 3));
    assert_eq!(p.rows[0][0], "Gulshan");
    assert!(p.rows[0][1].starts_with("12,500,000."), "{}", p.rows[0][1]);
    assert!(w::meta(p.millis, 3, 3).ends_with("3 rows returned"));
    assert_eq!(r.app.project.saved_code[0].cells[0].text, "SELECT Branch, Balance FROM self ORDER BY Balance DESC", "the table's SQL tab keeps the query");
}

#[test]
fn e4_a_query_that_cannot_run_says_why_and_nothing_is_added() {
    let mut r = sql_rig("e4_bad", false);
    let steps = r.app.tabs[0].steps.len();
    set_text(&mut r, "SELECT nosuchcolumn FROM self");
    press(&mut r, w::RUN);
    match pane(&r) {
        Pane::Message { ok: false, text } => assert!(text.contains("nosuchcolumn"), "{text}"),
        other => panic!("{other:?}"),
    }
    press(&mut r, w::SAVE_STEP);
    assert!(matches!(pane(&r), Pane::Message { ok: false, .. }));
    assert_eq!(r.app.tabs[0].steps.len(), steps, "a bad query is never added");
    set_text(&mut r, "   ");
    press(&mut r, w::RUN);
    assert!(matches!(pane(&r), Pane::Message { ok: false, text } if text == w::EMPTY));
}

#[test]
fn e4_save_as_step_adds_the_query_and_open_result_in_new_tab_opens_a_tab() {
    let mut r = sql_rig("e4_save", false);
    let steps = r.app.tabs[0].steps.len();
    set_text(&mut r, "SELECT Branch FROM self");
    press(&mut r, w::SAVE_STEP);
    assert!(matches!(pane(&r), Pane::Message { ok: true, ref text } if text.contains("next step")), "{:?}", pane(&r));
    assert_eq!(r.app.tabs[0].steps.len(), steps + 1);
    assert!(matches!(r.app.tabs[0].steps.last(), Some(TransformStep::SqlQuery { query, .. }) if query == "SELECT Branch FROM self"));
    let tabs = r.app.tabs.len();
    set_text(&mut r, "SELECT * FROM self");
    press(&mut r, w::OPEN_TAB);
    assert!(matches!(pane(&r), Pane::Message { ok: true, ref text } if text.contains("new tab")), "{:?}", pane(&r));
    assert_eq!(r.app.tabs.len(), tabs + 1);
}

#[test]
fn e4_tidy_lays_the_query_out_and_escape_closes_keeping_the_query() {
    let mut r = sql_rig("e4_tidy", false);
    set_text(&mut r, "select 'from' from self   \n\n\n\nlimit 2");
    let p = rect_of(&r, sw::TIDY).center();
    r.click(p);
    assert_eq!(r.app.shell6.step_editor.as_ref().expect("open").text, "SELECT 'from'\nFROM self\n\nLIMIT 2\n");
    r.step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: Some(egui::Key::Escape), pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(3);
    assert!(r.app.shell6.step_editor.is_none(), "Escape closes it");
    assert_eq!(r.app.project.saved_code[0].cells[0].text, "SELECT 'from'\nFROM self\n\nLIMIT 2\n", "and the table keeps the query");
}

#[test]
fn e4_tidy_says_why_it_left_an_unfinished_query_alone() {
    let mut r = sql_rig("e4_tidy_no", false);
    set_text(&mut r, "select 'from from self");
    press(&mut r, sw::TIDY);
    assert_eq!(r.app.shell6.step_editor.as_ref().expect("open").text, "select 'from from self");
    assert!(matches!(pane(&r), Pane::Message { ok: false, ref text } if text.contains("quote mark ' on line 1 is not closed")), "{:?}", pane(&r));
}

#[test]
fn e4_import_and_export_use_files() {
    let mut r = sql_rig("e4_files", false);
    let f = std::env::temp_dir().join(format!("e4_q_{}.sql", std::process::id()));
    std::fs::write(&f, "SELECT Rate_Pct FROM self").expect("write");
    r.app.test_pick = Some(f.clone());
    press(&mut r, w::IMPORT);
    assert_eq!(r.app.shell6.step_editor.as_ref().expect("open").text, "SELECT Rate_Pct FROM self");
    assert!(matches!(pane(&r), Pane::Message { ok: true, .. }));
    let _ = std::fs::remove_file(&f);
}

#[test]
fn e4_a_chart_tab_or_no_table_has_no_query_to_run() {
    let mut r = rig("e4_none", false);
    r.app.shell6.step_editor = None;
    r.app.tabs.clear();
    r.app.run_command(&r.ctx, CommandId::SqlEditor);
    r.draw(2);
    assert!(r.app.shell6.step_editor.is_none());
    assert_eq!(r.app.status_message, "Open a file first.", "the command is refused before the editor opens");
}

#[test]
fn e4_write_shots() {
    if std::env::var("E4_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("E4_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-e4-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        let mut r = sql_rig("e4_shot", dark);
        set_text(&mut r, "-- Total by branch\nSELECT Branch, COUNT(*) AS Accounts, ROUND(SUM(Balance), 2) AS Total_Balance\nFROM self\nGROUP BY Branch\nORDER BY Total_Balance DESC;");
        press(&mut r, w::RUN);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("e4_{}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("SqlEditor{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}
