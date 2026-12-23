//! R20: fixes from the owner's app check (10 Dec 2026), at the office laptop's size (1366 × 768 at 125%): column lists have a
//! search box and the PDF table editor shows and changes the rows. (The shelf and library checks went with the old Visuals
//! page, v6 V1.)

use crate::ui::pdf_maker::{MakerTool, RowHit, TableMaker};
use crate::ui::prelude::*;
use micro_parquet::pdf_publications::{PdfScan, PdfTextBox};
use micro_parquet::pdf_table_maker::MarkedArea;

#[test]
fn r20_the_search_combo_stays_open_while_typing_and_filters() {
    let ctx = egui::Context::default();
    let cols: Vec<String> = ["Branch", "Zone", "Product Name", "Balance", "Rate", "Process Date", "Segment"].iter().map(|s| s.to_string()).collect();
    let mut value = String::new();
    let mut shown: Vec<String> = Vec::new();
    let frame = |events: Vec<egui::Event>, value: &mut String, shown: &mut Vec<String>| {
        let mut input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };
        input.events = events;
        let _ = ctx.run_ui(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                shown.clear();
                crate::ui::colpick::SearchCombo::from_id_salt("r20_combo").width(theme::CF_COMBO_W).selected_text(value.clone()).show_ui(ui, cols.len(), |ui, q| {
                    for c in cols.iter().filter(|c| crate::ui::colpick::hit(q, c)) {
                        shown.push(c.clone());
                        ui.selectable_value(value, c.clone(), c.as_str());
                    }
                });
            });
        });
    };
    frame(Vec::new(), &mut value, &mut shown);
    let button = egui::pos2(theme::CF_COMBO_W / 2.0 + 8.0, 18.0);
    let press = |pos| vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }];
    let release = |pos| vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }];
    frame(press(button), &mut value, &mut shown);
    frame(release(button), &mut value, &mut shown);
    frame(Vec::new(), &mut value, &mut shown);
    assert_eq!(shown.len(), cols.len(), "open, every column is listed");
    frame(vec![egui::Event::Text("da".into())], &mut value, &mut shown);
    frame(Vec::new(), &mut value, &mut shown);
    assert_eq!(shown, vec!["Process Date".to_string()], "typing filters the list (case does not matter)");
    assert!(value.is_empty(), "nothing is chosen by typing");
}

fn tb(x: f64, y: f64, text: &str) -> PdfTextBox {
    PdfTextBox { page: 1, x, y, text: text.to_string(), w: text.len() as f64 * 4.0, size: 7.0 }
}

fn scan() -> PdfScan {
    let boxes = vec![
        tb(40.0, 700.0, "Bank"),
        tb(200.0, 700.0, "Deposit"),
        tb(40.0, 680.0, "Sonali Bank"),
        tb(200.0, 680.0, "1,234.50"),
        tb(40.0, 668.0, "Bangladesh Development"),
        tb(40.0, 658.0, "Bank Limited"),
        tb(200.0, 658.0, "300.00"),
        tb(40.0, 640.0, "Note: provisional"),
    ];
    PdfScan {
        path: std::path::PathBuf::from("r20.pdf"),
        issue: "r20".into(),
        pages: 1,
        page_sizes: [(1, (612.0, 792.0))].into_iter().collect(),
        boxes,
        rules: Vec::new(),
        trials: Vec::new(),
        recipe_dirs: Vec::new(),
    }
}

#[test]
fn r20_the_pdf_table_editor_shows_the_rows_and_joins_splits_and_leaves_them_out() {
    let s = scan();
    let mut m = TableMaker::new(&s, 1);
    m.set_area(&s, MarkedArea::from_corners(1, (30.0, 710.0), (300.0, 635.0)));
    m.refresh(&s);
    assert_eq!(m.row_bands().len(), 4, "Sonali, the two lines of one name, the note: {:?}", m.row_bands());
    m.tool = MakerTool::Rows;
    // a click on the line between "Bangladesh Development" and "Bank Limited" joins them
    let between = (668.0 - theme::PDF_ROW_BELOW_PT + 658.0 + theme::PDF_ROW_ABOVE_PT) / 2.0;
    let hit = m.row_hit(&s, between, 2.0, false).expect("a hit");
    assert_eq!(hit, RowHit::Between(658.0));
    m.row_click(&s, hit, false);
    m.refresh(&s);
    let g = m.preview.clone().expect("read").expect("a table");
    assert_eq!(g.rows.len(), 3, "{:?}", g.rows);
    assert!(g.rows.iter().any(|r| r[0] == "Bangladesh Development Bank Limited" && r[1] == "300.00"), "{:?}", g.rows);
    // a click between the two lines of the joined row splits it again (the join is taken back)
    let hit = m.row_hit(&s, 663.0, 2.0, false).expect("inside");
    assert_eq!(hit, RowHit::Inside(658.0));
    m.row_click(&s, hit, false);
    assert!(m.recipe.box_table.as_ref().expect("box").row_edits.is_empty(), "the join is taken back, not split on top");
    // a right-click leaves the note out, and again puts it back
    let note = m.row_hit(&s, 641.0, 2.0, true).expect("the note");
    m.row_click(&s, note, true);
    m.refresh(&s);
    let g = m.preview.clone().expect("read").expect("a table");
    assert!(!g.rows.iter().any(|r| r[0].starts_with("Note")), "left out: {:?}", g.rows);
    assert_eq!(m.row_bands().iter().filter(|b| b.left_out).count(), 1, "the page picture shows it left out");
    let back = m.row_hit(&s, 641.0, 2.0, true).expect("the note again");
    m.row_click(&s, back, true);
    m.refresh(&s);
    assert!(m.preview.clone().expect("read").expect("a table").rows.iter().any(|r| r[0].starts_with("Note")), "put back");
}
