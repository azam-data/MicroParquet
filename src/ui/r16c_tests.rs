//! R16c: the second half of "Mark a table", driven with the pointer on the real WAIR report: the box's
//! edges dragged by their handles, the page zoomed, every page read, columns renamed, and the saved
//! recipe listed, opened in the editor again, renamed and deleted.

use std::path::PathBuf;

use crate::ui::layout_tests::Painted;
use crate::ui::pdf_maker::PdfMode;
use crate::ui::v6::pdf_import::words;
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

/// Screen position of a PDF point on the page picture, from two texts drawn on it (left-bottom anchored),
/// and the scale (pixels per point).
fn page_map(p: &Painted) -> (impl Fn(f64, f64) -> egui::Pos2, f32) {
    let at = |t: &str| p.boxes.iter().filter(|(s, _)| s == t).map(|(_, r)| *r).last().unwrap_or_else(|| panic!("'{t}' is drawn on the page"));
    let (a, b) = (at("Sl."), at("(7) - (3)")); // PDF (37.4, 929.9) and (525.0, 915.0)
    let sx = (b.left() - a.left()) / (525.0 - 37.4);
    let ox = a.left() - 37.4 * sx;
    // the text is drawn with its baseline on the PDF baseline, about 80% down its rectangle (the rest is the descent)
    let oy = a.top() + a.height() * crate::ui::theme::PDF_BASELINE_SHARE + 929.9 * sx;
    (move |x: f64, y: f64| egui::pos2(ox + x as f32 * sx, oy - y as f32 * sx), sx)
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

fn y_on(rig: &Rig, page: usize, t: &str) -> f64 {
    let scan = rig.app.pdf_wizard.scan.clone().unwrap();
    let y = scan.page_boxes(page).find(|b| b.text.starts_with(t)).map(|b| b.y).unwrap();
    y
}

/// To the Mark step on the WAIR file and a box drawn round its table with the pointer.
fn marked(name: &str) -> (Rig, Painted) {
    let mut rig = rig(name);
    rig.app.pdf_wizard.load_now(PathBuf::from(WAIR), pack());
    let p = rig.draw(2);
    assert!(rig.app.pdf_wizard.maker.is_some(), "v6 D4: a file no recipe reads opens straight into marking");
    let (map, _) = page_map(&p);
    let bottom = (y_on(&rig, 1, "All Banks") + y_on(&rig, 1, "Source:")) / 2.0;
    drag(&mut rig, map(30.0, 950.0), map(560.0, bottom));
    let p = rig.draw(2);
    (rig, p)
}

/// A click on a text the way a mouse makes one: the pointer comes to rest on it first (after a drag on the
/// page, a press that arrives with the move is taken by the dialog's scrolling), a second after the last click.
fn click_later_text(rig: &mut Rig, p: &Painted, text: &str) -> Painted {
    let b = p.boxes.iter().filter(|(t, _)| t == text).map(|(_, b)| *b).last().unwrap_or_else(|| panic!("'{text}' is on screen"));
    rig.step(vec![egui::Event::PointerMoved(b.center())]);
    rig.click_later(b.center())
}

fn rows_read(rig: &Rig) -> usize {
    match &rig.app.pdf_wizard.maker.as_ref().unwrap().preview {
        Some(Ok(g)) => g.rows.len(),
        other => panic!("the table is read: {other:?}"),
    }
}

#[test]
fn r16c_the_box_edges_move_by_their_handles_and_the_page_zooms() {
    let (mut rig, _) = marked("r16c_edges");
    assert_eq!(rows_read(&rig), 66);
    // v6 D4: the box's edges are moved in "Lines & edges" (chosen on the page's switch)
    let p = rig.draw(1);
    let p = click_text(&mut rig, &p, PdfMode::LinesEdges.label(), egui::Rect::EVERYTHING);
    assert_eq!(rig.app.pdf_wizard.maker.as_ref().unwrap().mode, PdfMode::LinesEdges);
    let (map, s1) = page_map(&p);
    let a = rig.app.pdf_wizard.maker.as_ref().unwrap().recipe.box_table.as_ref().unwrap().area;
    // The right edge's handle dragged left to between "Overall (7)" and "Spread": the Spread column is left out.
    let mid_y = (a.y_top + a.y_bottom) / 2.0;
    drag(&mut rig, map(a.x_max, mid_y), map(517.0, mid_y));
    let b = rig.app.pdf_wizard.maker.as_ref().unwrap().recipe.box_table.as_ref().unwrap().area;
    assert!((b.x_max - 517.0).abs() < 2.0, "the right edge follows the handle: {} -> {}", a.x_max, b.x_max);
    assert_eq!((b.x_min, b.y_bottom, b.y_top), (a.x_min, a.y_bottom, a.y_top), "the other edges stay");
    let g = match &rig.app.pdf_wizard.maker.as_ref().unwrap().preview { Some(Ok(g)) => g.clone(), other => panic!("{other:?}") };
    assert_eq!(g.rows.len(), 66);
    assert_eq!(g.headings.len(), 8, "{:?}", g.headings);
    assert!(g.headings[7].ends_with("Overall (7)"), "{:?}", g.headings);
    // The top edge's handle: dragged down, the box's top follows. (S1: the page's height follows the dialog, which
    // settles after the first drag, so the map is read again.)
    let (map, _) = page_map(&rig.draw(2));
    let top_to = y_on(&rig, 1, "State-owned Commercial Bank") + 8.0;
    drag(&mut rig, map((b.x_min + b.x_max) / 2.0 - 40.0, b.y_top), map((b.x_min + b.x_max) / 2.0 - 40.0, top_to));
    let c = rig.app.pdf_wizard.maker.as_ref().unwrap().recipe.box_table.as_ref().unwrap().area;
    assert!((c.y_top - top_to).abs() < 3.0, "{} -> {} want {top_to}", b.y_top, c.y_top);

    // Zoom in: the page is drawn 15 % bigger (v6 D4: the prototype's 70 % to 150 % in steps of 15).
    let p = rig.draw(1);

    let p = click_later_text(&mut rig, &p, "+");
    assert_eq!(rig.app.pdf_wizard.maker.as_ref().unwrap().zoom, 115);
    let (_, s2) = page_map(&p);
    assert!((s2 / s1 - 1.15).abs() < 0.02, "{s1} -> {s2}");
    let p = click_later_text(&mut rig, &p, "\u{2212}");
    assert_eq!(rig.app.pdf_wizard.maker.as_ref().unwrap().zoom, 100);
    let (_, s3) = page_map(&p);
    assert!((s3 - s1).abs() < 0.01, "{s1} {s2} {s3}");
}

#[test]
fn r16c_every_page_and_column_names_import_one_table() {
    let (mut rig, p) = marked("r16c_every");
    // v6 D4: the settings are below the table and its checks: the table pane is scrolled to them
    let pane = p.boxes.iter().find(|(t, _)| t == crate::ui::v6::pdf_import::words::PREVIEW_TITLE).map(|(_, r)| *r).expect("the table pane");
    let at = egui::pos2(pane.left() + 100.0, pane.bottom() + 300.0);
    rig.step(vec![egui::Event::PointerMoved(at)]);
    rig.step(vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -2000.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: egui::Modifiers::NONE }]);
    let p = rig.draw(3);
    let _p = click_text(&mut rig, &p, "Read every page like this one", egui::Rect::EVERYTHING);
    assert!(rig.app.pdf_wizard.maker.as_ref().unwrap().recipe.box_table.as_ref().unwrap().every_page);
    assert_eq!(rows_read(&rig), 13 * 66);
    let g = match &rig.app.pdf_wizard.maker.as_ref().unwrap().preview { Some(Ok(g)) => g.clone(), other => panic!("{other:?}") };
    assert_eq!((g.headings.len(), g.extra), (11, 2), "Page and Period come first");
    let mut pages = g.row_page.clone();
    pages.dedup();
    assert_eq!(pages, (1..=13).collect::<Vec<_>>());
    rig.app.pdf_wizard.maker.as_mut().unwrap().recipe.box_table.as_mut().unwrap().names = vec!["Bank".into()];
    let p = rig.draw(3);
    click_text(&mut rig, &p, words::LOAD, egui::Rect::EVERYTHING);
    rig.draw(3);
    assert!(!rig.app.pdf_wizard.open, "{:?}", rig.app.pdf_wizard.error);
    let df = tab_frame(&rig);
    assert_eq!(df.height(), 858);
    let names: Vec<String> = df.get_column_names().iter().map(|c| c.to_string()).collect();
    assert_eq!(names[..3], ["Page", "Period", "Bank"]);
    // pdftotext -layout, page 2 (July 2026): Agrani's spread 4.66.
    let bank = df.column("Bank").unwrap().str().unwrap().clone();
    let period = df.column("Period").unwrap().str().unwrap().clone();
    let i = (0..df.height()).find(|&i| period.get(i) == Some("July, 2026") && bank.get(i).is_some_and(|b| b.contains("Agrani"))).expect("July Agrani");
    assert_eq!(df.column(&names[10]).unwrap().f64().unwrap().get(i), Some(4.66));
}

#[test]
fn r16c_saved_recipes_open_in_the_editor_rename_and_delete() {
    let (mut rig, _) = marked("r16c_saved");
    {
        let m = rig.app.pdf_wizard.maker.as_mut().unwrap();
        m.recipe.table_name = "WAIR by bank".into();
        m.recipe.publication = "Weighted Average Interest Rates".into();
        m.recipe.unit = "%".into();
    }
    let p = rig.draw(2);
    click_text(&mut rig, &p, words::SAVE, egui::Rect::EVERYTHING);
    rig.draw(3);
    let dir = rig.app.paths.root_dir.join("pdf_recipes");
    let saved = dir.join("user_weighted_average_interest_rates_wair_by_bank.json");
    assert!(saved.exists());

    // The file read again: the list is one button away beside the page.
    let mut dirs = micro_parquet::pdf_publications::default_recipe_dirs(Some(&rig.app.paths.root_dir));
    dirs.retain(|d| d.starts_with(&rig.app.paths.root_dir));
    dirs.extend(pack());
    rig.app.pdf_wizard.load_now(PathBuf::from(WAIR), dirs);
    let p = rig.draw(2);
    let p = click_text(&mut rig, &p, words::EDIT_RECIPES, egui::Rect::EVERYTHING);
    assert!(rig.app.pdf_wizard.recipes_open);
    assert!(p.texts.iter().any(|(t, _, _)| t == "WAIR by bank"));
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("Weighted Average Interest Rates \u{00B7} % \u{00B7} as it is")), "what the recipe does is shown");

    // Open in the editor: the box is on the page and the table reads; saving writes the same file again.
    let p = click_text(&mut rig, &p, "Open in the editor", egui::Rect::EVERYTHING);
    assert!(!rig.app.pdf_wizard.recipes_open, "the list closes on the recipe opened");
    assert_eq!(rig.app.pdf_wizard.maker.as_ref().unwrap().editing.as_deref(), Some(saved.as_path()));
    assert_eq!(rows_read(&rig), 66);
    let _ = p;
    rig.app.pdf_wizard.maker.as_mut().unwrap().recipe.unit = "percent".into();
    let p = rig.draw(2);
    let p = click_text(&mut rig, &p, words::SAVE, egui::Rect::EVERYTHING);
    click_text(&mut rig, &p, words::LOAD, egui::Rect::EVERYTHING);
    rig.draw(3);
    assert!(!rig.app.pdf_wizard.open, "{:?}", rig.app.pdf_wizard.error);
    assert_eq!(micro_parquet::pdf_publications::load_recipe(&saved).unwrap().unit, "percent", "the recipe was saved over itself");

    // Rename, then delete, from the list (opened before a file is chosen this time).
    rig.app.open_pdf_wizard();
    let p = rig.draw(2);
    let p = click_text(&mut rig, &p, words::EDIT_RECIPES, egui::Rect::EVERYTHING);
    let _p = click_text(&mut rig, &p, "Rename", egui::Rect::EVERYTHING);
    if let Some((_, _, table)) = rig.app.pdf_wizard.renaming.as_mut() {
        *table = "WAIR monthly".into();
    }
    let p = rig.draw(2);
    let p = click_text(&mut rig, &p, "Save the name", egui::Rect::EVERYTHING);
    let renamed = dir.join("user_weighted_average_interest_rates_wair_monthly.json");
    assert!(renamed.exists() && !saved.exists(), "{:?}", rig.app.pdf_wizard.notice);
    assert!(p.texts.iter().any(|(t, _, _)| t == "WAIR monthly"));
    let p = click_text(&mut rig, &p, "Delete\u{2026}", egui::Rect::EVERYTHING);
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("This cannot be undone")), "deleting asks first");
    let p = click_text(&mut rig, &p, "Keep it", egui::Rect::EVERYTHING);
    assert!(renamed.exists());
    let p = click_text(&mut rig, &p, "Delete\u{2026}", egui::Rect::EVERYTHING);
    let p = p.boxes.iter().filter(|(t, _)| t == "Delete").map(|(_, b)| *b).last().map(|b| rig.click(b.center())).expect("the Delete button");
    assert!(!renamed.exists());
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("No saved recipes yet")));
    let _ = p;
    let mut i = rig.input.clone();
    i.events = vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];
    let _ = rig.ctx.run_ui(i, |c| rig.app.frame_ui(c));
    assert!(!rig.app.pdf_wizard.recipes_open && rig.app.pdf_wizard.open, "Esc closes the list first, then the page");
}
