//! S2: "Picked values" in "Mark a table": a click on a number in the table picks it, the app suggests its row name and
//! column name (a click on another cell of the row, or on a heading line, changes them), and the picks are imported
//! and saved as a recipe that reads them again next time. On the weekly indicators (22 November 2026), table 11-12.

use std::path::PathBuf;

use crate::ui::layout_tests::Painted;
use crate::ui::pdf_maker::PdfMode;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::{click_text, Rig};
use micro_parquet::models::TabSource;
use micro_parquet::pdf_table_maker::{MarkedArea, TableShape};
use polars::prelude::*;

const WEEKLY: &str = "tests/fixtures/pdf/22 november 2026.pdf";

fn pack() -> Vec<PathBuf> {
    vec![PathBuf::from("assets/pdf_recipes/bangladesh_bank")]
}

fn rig(name: &str) -> Rig {
    let mut app = crate::ui::tests::test_app(name);
    app.use_shell6_rail = true;
    let (ctx, input) = screen(1.25, 1536.0, 864.0);
    let mut rig = Rig { app, ctx, input, what: name.to_string() };
    rig.draw(2);
    rig
}

/// Table 11-12 of page 1, headings included.
fn money() -> MarkedArea {
    MarkedArea::from_corners(1, (30.0, 284.0), (685.0, 208.0))
}

/// "Mark a table" with the box round table 11-12 and "Picked values" chosen.
fn picking(name: &str) -> (Rig, Painted) {
    let mut rig = rig(name);
    rig.app.pdf_wizard.load_now(PathBuf::from(WEEKLY), pack());
    let p = rig.draw(2);
    let _ = click_text(&mut rig, &p, PdfMode::ColumnGuides.label(), egui::Rect::EVERYTHING);
    assert!(rig.app.pdf_wizard.maker.is_some());
    let scan = rig.app.pdf_wizard.scan.clone().unwrap();
    {
        let m = rig.app.pdf_wizard.maker.as_mut().unwrap();
        m.page = 1;
        m.set_area(&scan, money());
        m.recipe.table_name = "Money and credit".into();
        m.recipe.publication = "Weekly Selected Economic Indicators".into();
    }
    rig.draw(3);
    // v6 D4: "Picked values" is chosen on the page's switch (it sets the shape and shows the table to pick from).
    let p = rig.draw(1);
    let _ = click_text(&mut rig, &p, PdfMode::PickedValues.label(), egui::Rect::EVERYTHING);
    {
        let m = rig.app.pdf_wizard.maker.as_ref().unwrap();
        assert_eq!(m.recipe.box_table.as_ref().unwrap().shape, TableShape::Picks);
        assert!(m.pick_view);
    }
    let p = rig.draw(3);
    (rig, p)
}

/// Where the picking table starts on screen (below its instruction), so clicks land there and not on the page picture.
fn table_top(p: &Painted) -> egui::Rect {
    p.boxes.iter().find(|(t, _)| t.starts_with("Click a number to pick it")).map(|(_, r)| *r).expect("the picking table is shown")
}

/// v6 D4: a click on a text of the picking table (the live preview on the right shows the same numbers).
fn click_in(rig: &mut Rig, p: &Painted, text: &str) -> Painted {
    let top = table_top(p).top();
    let right = p.boxes.iter().find(|(t, _)| t == crate::ui::v6::pdf_import::words::PREVIEW_TITLE).map_or(f32::INFINITY, |(_, r)| r.left());
    let b = p.boxes.iter().filter(|(t, r)| t.contains(text) && r.top() >= top - 1.0 && r.right() < right).map(|(_, b)| *b).last().unwrap_or_else(|| panic!("'{text}' is in the picking table"));
    rig.click(b.center())
}

#[test]
fn s2_picked_values_are_clicked_in_the_table_imported_and_read_again_next_time() {
    let (mut rig, p) = picking("s2_pick");
    // The heading lines are shown one by one, so a column name can be taken from any of them.
    assert!(p.texts.iter().any(|(t, _, _)| t == "H2"), "heading lines are shown one by one");

    // The growth: a click on 4.09 picks it; the app suggests the row name and the lowest heading over the column.
    let _ = click_in(&mut rig, &p, "4.09");
    let p = rig.draw(2);
    {
        let m = rig.app.pdf_wizard.maker.as_ref().unwrap();
        let d = m.pick.expect("a value is being picked");
        let g = match &m.preview {
            Some(Ok(g)) => g,
            _ => panic!("the table reads"),
        };
        assert_eq!(g.rows[d.row][d.value_col], "4.09");
        assert_eq!(g.rows[d.row][d.row_col], "c) Credit to the Private Sector", "the row name is suggested");
        assert_eq!(g.head_cells[d.head_line][d.head_col], "Sep'26 over Sep'25", "the column name is suggested");
    }
    assert!(p.texts.iter().any(|(t, _, _)| t == "Row name: c) Credit to the Private Sector"));
    let _ = click_text(&mut rig, &p, "Add this value", egui::Rect::EVERYTHING);
    rig.app.pdf_wizard.maker.as_mut().unwrap().recipe.box_table.as_mut().unwrap().picks[0].name = "Private sector credit growth".into();
    let p = rig.draw(2);
    assert_eq!(rig.app.pdf_wizard.maker.as_ref().unwrap().recipe.box_table.as_ref().unwrap().picks.len(), 1);

    // The amount: its column name is clicked in the heading line that prints "September, 2026".
    let _ = click_in(&mut rig, &p, "1827941.70");
    // (each click is followed by a frame: the picking panel above the table moves it)
    let p = rig.draw(2);
    let _ = click_in(&mut rig, &p, "June, 2026");
    let p = rig.draw(2);
    assert!(p.texts.iter().any(|(t, _, _)| t.starts_with("Column name: June, 2026")), "a heading click changes the column name");
    let _ = click_in(&mut rig, &p, "September, 2026");
    let p = rig.draw(2);
    assert!(p.texts.iter().any(|(t, _, _)| t.starts_with("Column name: September, 2026")));
    let _ = click_text(&mut rig, &p, "Add this value", egui::Rect::EVERYTHING);
    let p = rig.draw(2);
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("\u{2713} 4.09")), "picked values are marked in the table");

    // Saved and imported: one row per pick, the period as printed and the date it names.
    let p = rig.draw(2);
    let p = click_text(&mut rig, &p, crate::ui::v6::pdf_import::words::SAVE, egui::Rect::EVERYTHING);
    let _ = click_text(&mut rig, &p, crate::ui::v6::pdf_import::words::LOAD, egui::Rect::EVERYTHING);
    rig.draw(3);
    assert!(!rig.app.pdf_wizard.open, "{:?} {:?}", rig.app.pdf_wizard.error, rig.app.pdf_wizard.maker.as_ref().map(|m| m.message.clone()));
    let tab = rig.app.tabs.iter().find(|t| t.title.contains("Money and credit")).expect("a tab for the picks");
    let TabSource::SingleFile { path, .. } = &tab.source else { panic!("a single-file tab") };
    let df = LazyFrame::scan_parquet(path, Default::default()).unwrap().collect().unwrap();
    assert_eq!(df.height(), 2);
    let s = |c: &str, i: usize| df.column(c).unwrap().get(i).unwrap().to_string().trim_matches('"').to_string();
    assert_eq!((s("indicator", 0), s("period", 0), s("value", 0)), ("Private sector credit growth".into(), "Sep'26 over Sep'25".into(), "4.09".into()));
    assert_eq!((s("indicator", 1), s("period", 1), s("period_date", 1)), ("Credit to the Private Sector".into(), "September, 2026".into(), "2026-09-30".into()));
    assert_eq!(df.column("value").unwrap().f64().unwrap().get(1), Some(1827941.70));

    // Next time the file is opened, the saved picks match and are ticked.
    let mut dirs = micro_parquet::pdf_publications::default_recipe_dirs(Some(&rig.app.paths.root_dir));
    dirs.retain(|d| d.starts_with(&rig.app.paths.root_dir));
    dirs.extend(pack());
    rig.app.pdf_wizard.load_now(PathBuf::from(WEEKLY), dirs);
    let w = &rig.app.pdf_wizard;
    let id = "user_weekly_selected_economic_indicators_money_and_credit";
    let res = w.scan.as_ref().unwrap().matched().into_iter().find(|(r, _)| r.id == id).map(|(_, res)| res.clone()).expect("the saved picks read the file");
    assert!(w.ticked.iter().any(|t| t == id));
    assert_eq!(res.observations.iter().map(|o| o.value).collect::<Vec<_>>(), vec![Some(4.09), Some(1827941.70)]);
}

#[test]
fn s2_a_click_on_a_row_name_in_another_row_is_refused_in_words() {
    let (mut rig, p) = picking("s2_other_row");
    let _ = click_in(&mut rig, &p, "4.09");
    let p = rig.draw(2);
    let _ = click_in(&mut rig, &p, "a) Net Credit to the Govt. Sector");
    let m = rig.app.pdf_wizard.maker.as_ref().unwrap();
    assert_eq!(m.message.as_deref(), Some("The row name must be in the same row as the value."));
}

/// `S2_WRITE_SHOTS=1`: picking values on the weekly indicators, light and dark, at 1536 × 864 at 125 %, to
/// `target/s2-shots/<edition>/`.
#[test]
fn s2_write_shots() {
    if std::env::var("S2_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("S2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/s2-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("shots dir");
    for dark in [false, true] {
        let (mut rig, p) = picking(&format!("s2_shot_{dark}"));
        let _ = click_in(&mut rig, &p, "4.09");
        let p = rig.draw(2);
        let _ = click_text(&mut rig, &p, "Add this value", egui::Rect::EVERYTHING);
        let p = rig.draw(2);
        let _ = click_in(&mut rig, &p, "1827941.70");
        rig.app.dark_mode = dark;
        crate::ui::theme::apply_ui_theme(&rig.ctx, dark, 1.0);
        rig.draw(3);
        let out = rig.ctx.run_ui(rig.input.clone(), |c| rig.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("s2_{}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&rig.ctx, out, &json, dark);
        let png = out_dir.join(format!("picks{}.png", if dark { "-dark" } else { "" }));
        let r = std::process::Command::new(&py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }
}
