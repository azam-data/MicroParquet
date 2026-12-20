//! R16b: "Mark a table" in the PDF import wizard, driven with the pointer on the real WAIR report (which no
//! recipe reads): draw a box, add a column line, import the table once; then save a recipe and let the
//! wizard read the file by it. Numbers are read back through Polars from the imported tab's own file.

use std::path::PathBuf;

use crate::ui::layout_tests::Painted;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::{click_text, Rig};
use micro_parquet::models::TabSource;
use polars::prelude::*;

const WAIR: &str = "tests/fixtures/pdf/08.wair_Aug2026.pdf";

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

fn tab_frame(rig: &Rig) -> DataFrame {
    let tab = rig.app.tabs.last().expect("a tab was opened");
    let TabSource::SingleFile { path, .. } = &tab.source else { panic!("the import is a single-file tab") };
    LazyFrame::scan_parquet(path, Default::default()).expect("scan").collect().expect("collect")
}

/// Screen position of a PDF point on the page picture, from two texts drawn on it (left-bottom anchored).
fn page_map(p: &Painted) -> impl Fn(f64, f64) -> egui::Pos2 {
    let at = |t: &str| p.boxes.iter().filter(|(s, _)| s == t).map(|(_, r)| *r).last().unwrap_or_else(|| panic!("'{t}' is drawn on the page"));
    let (a, b) = (at("Sl."), at("(7) - (3)")); // PDF (37.4, 929.9) and (525.0, 915.0)
    let sx = (b.left() - a.left()) / (525.0 - 37.4);
    let ox = a.left() - 37.4 * sx;
    // the text is drawn with its baseline on the PDF baseline, about 80% down its rectangle (the rest is the descent)
    let oy = a.top() + a.height() * crate::ui::theme::PDF_BASELINE_SHARE + 929.9 * sx;
    move |x: f64, y: f64| egui::pos2(ox + x as f32 * sx, oy - y as f32 * sx)
}

fn drag(rig: &mut Rig, from: egui::Pos2, to: egui::Pos2) {
    rig.step(vec![egui::Event::PointerMoved(from), egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }]);
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        rig.step(vec![egui::Event::PointerMoved(from + (to - from) * t)]);
    }
    rig.step(vec![egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
    rig.draw(2);
}

/// To the Mark step on the WAIR file and a box drawn round its table with the pointer.
fn marked(name: &str) -> (Rig, Painted) {
    let mut rig = rig(name);
    rig.app.pdf_wizard.load_now(PathBuf::from(WAIR), pack());
    let p = rig.draw(2);
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("Mark the table yourself")), "the refusal points to marking the table");
    assert!(rig.app.pdf_wizard.maker.is_some(), "v6 D4: the file opens straight into marking");
    let map = page_map(&p);
    // From above the first heading line to just under "All Banks" (Source: stays outside).
    let scan = rig.app.pdf_wizard.scan.clone().unwrap();
    let y = |t: &str| scan.page_boxes(1).find(|b| b.text.starts_with(t)).map(|b| b.y).unwrap();
    let bottom = (y("All Banks") + y("Source:")) / 2.0;
    drag(&mut rig, map(30.0, 950.0), map(560.0, bottom));
    let p = rig.draw(2);
    (rig, p)
}

#[test]
fn r16b_a_box_drawn_on_the_page_imports_the_table_as_it_is_once() {
    let (mut rig, p) = marked("r16b_once");
    let m = rig.app.pdf_wizard.maker.as_ref().expect("the editor");
    let bt = m.recipe.box_table.as_ref().expect("a box was drawn");
    // R22: lines found by their baselines make the heading 4 lines (it was 5).
    assert_eq!((bt.header_lines, bt.dividers.len()), (4, 8), "the app suggests 4 heading lines and 8 column lines");
    let g = match &m.preview { Some(Ok(g)) => g.clone(), other => panic!("the table is read: {other:?}") };
    assert_eq!(g.rows.len(), 66);
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("66 rows \u{00B7} 9 cols")), "the preview says what was read");

    // A click between the serial numbers and the names adds a column line there.
    let map = page_map(&p);
    let p = rig.click_later(map(47.5, 600.0));
    let bt = rig.app.pdf_wizard.maker.as_ref().unwrap().recipe.box_table.clone().unwrap();
    assert_eq!(bt.dividers.len(), 9, "{:?}", bt.dividers);
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("66 rows \u{00B7} 10 cols")));

    let tabs_before = rig.app.tabs.len();
    click_text(&mut rig, &p, crate::ui::v6::pdf_import::words::LOAD, egui::Rect::EVERYTHING);
    rig.draw(3);
    assert!(!rig.app.pdf_wizard.open, "the wizard closes");
    assert_eq!(rig.app.tabs.len(), tabs_before + 1);
    assert!(!rig.app.paths.root_dir.join("pdf_recipes").exists(), "no recipe is saved by a one-off import");
    let df = tab_frame(&rig);
    let names: Vec<String> = df.get_column_names().iter().map(|c| c.to_string()).collect();
    assert_eq!(names[0], "Sl.");
    assert_eq!(names[1], "Bank name");
    assert_eq!(df.height(), 66);
    // pdftotext -layout, page 1: Agrani Bank PLC 8.85 ... 4.92; Probashi Kallyan Bank "---" stays blank.
    let bank = df.column("Bank name").unwrap().str().unwrap().clone();
    let at = |name: &str| (0..df.height()).find(|&i| bank.get(i) == Some(name)).unwrap_or_else(|| panic!("{name}"));
    let spread = df.column(&names[9]).unwrap().f64().unwrap().clone();
    assert_eq!(spread.get(at("Agrani Bank PLC")), Some(4.92));
    let below1 = df.column(&names[2]).unwrap().f64().unwrap().clone();
    assert_eq!(below1.get(at("Probashi Kallyan Bank")), None);
    assert_eq!(df.column("Sl.").unwrap().str().unwrap().get(at("Agrani Bank PLC")), Some("1"));
}

#[test]
fn r16b_a_saved_recipe_reads_the_file_next_time_without_marking() {
    let (mut rig, p) = marked("r16b_save");
    {
        let m = rig.app.pdf_wizard.maker.as_mut().unwrap();
        m.recipe.table_name = "WAIR by bank".into();
        m.recipe.publication = "Weighted Average Interest Rates".into();
        m.recipe.unit = "%".into();
        assert!(m.anchors_text.contains("Weighted Average Interest Rates (WAIR)"), "anchor words are picked from the page: {}", m.anchors_text);
    }
    let _ = p;
    let p = rig.draw(2);
    let p = click_text(&mut rig, &p, crate::ui::v6::pdf_import::words::SAVE, egui::Rect::EVERYTHING);
    assert!(rig.app.pdf_wizard.open, "v6 D4: saving keeps the page open: {:?}", rig.app.pdf_wizard.error);
    let saved = rig.app.paths.root_dir.join("pdf_recipes").join("user_weighted_average_interest_rates_wair_by_bank.json");
    assert!(saved.exists(), "the recipe is saved in the data folder's pdf_recipes");
    let said = rig.app.status_message.clone();
    assert!(said.contains("Later issues of this publication are read by it"), "{said}");
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("Weighted Average Interest Rates")), "the recipe joins the list beside the page");
    click_text(&mut rig, &p, crate::ui::v6::pdf_import::words::LOAD, egui::Rect::EVERYTHING);
    rig.draw(3);
    assert!(!rig.app.pdf_wizard.open, "{:?}", rig.app.pdf_wizard.error);

    // The next time the file is opened, the wizard reads it by the saved recipe.
    let mut dirs = micro_parquet::pdf_publications::default_recipe_dirs(Some(&rig.app.paths.root_dir));
    dirs.retain(|d| d.starts_with(&rig.app.paths.root_dir));
    dirs.extend(pack());
    rig.app.pdf_wizard.load_now(PathBuf::from(WAIR), dirs);
    assert_eq!(rig.app.pdf_wizard.ticked, vec!["user_weighted_average_interest_rates_wair_by_bank".to_string()]);
    let p = rig.draw(2);
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("66 rows \u{00B7} 9 cols")), "the table pane shows the table as printed");
    let tabs_before = rig.app.tabs.len();
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("Table 1: WAIR by bank (66 rows)")));
    rig.app.pdf_wizard_import().expect("import");
    rig.draw(3);
    assert_eq!(rig.app.tabs.len(), tabs_before + 1);
    let df = tab_frame(&rig);
    assert_eq!(df.shape(), (66, 9));
    assert!(rig.app.tabs.last().unwrap().title.starts_with("WAIR by bank"), "the tab is named after the table");
}
