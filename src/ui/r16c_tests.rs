//! R16c: the second half of "Mark a table", driven with the pointer on the real WAIR report: the box's
//! edges dragged by their handles, the page zoomed, every page read, columns renamed, and the saved
//! recipe listed, opened in the editor again, renamed and deleted.

use std::path::PathBuf;

use crate::ui::layout_tests::Painted;
use crate::ui::pdf_wizard::WizardStep;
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
    let p = click_text(&mut rig, &p, "Mark a table", egui::Rect::EVERYTHING);
    assert_eq!(rig.app.pdf_wizard.step, WizardStep::Mark);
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
    let (mut rig, p) = marked("r16c_edges");
    assert_eq!(rows_read(&rig), 66);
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

    // Zoom in: the page is drawn half as big again.
    let p = rig.draw(1);

    let p = click_later_text(&mut rig, &p, "+");
    assert_eq!(rig.app.pdf_wizard.maker.as_ref().unwrap().zoom, crate::ui::theme::PDF_ZOOM_STEP);
    let (_, s2) = page_map(&p);
    assert!((s2 / s1 - crate::ui::theme::PDF_ZOOM_STEP).abs() < 0.02, "{s1} -> {s2}");
    let p = click_later_text(&mut rig, &p, "Fit page");
    assert_eq!(rig.app.pdf_wizard.maker.as_ref().unwrap().zoom, 1.0, "{:?}", p.boxes.iter().filter(|(t, _)| t.contains("Fit") || t == "+").collect::<Vec<_>>());
    let (_, s3) = page_map(&p);
    assert!((s3 - s1).abs() < 0.01, "{s1} {s2} {s3}");
}

#[test]
fn r16c_every_page_and_column_names_import_one_table() {
    let (mut rig, p) = marked("r16c_every");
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
    click_text(&mut rig, &p, "Import this table once", egui::Rect::EVERYTHING);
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
    click_text(&mut rig, &p, "Save recipe and import", egui::Rect::EVERYTHING);
    rig.draw(3);
    let dir = rig.app.paths.root_dir.join("pdf_recipes");
    let saved = dir.join("user_weighted_average_interest_rates_wair_by_bank.json");
    assert!(saved.exists());

    // The file read again: the list is one button away on step 2.
    let mut dirs = micro_parquet::pdf_publications::default_recipe_dirs(Some(&rig.app.paths.root_dir));
    dirs.retain(|d| d.starts_with(&rig.app.paths.root_dir));
    dirs.extend(pack());
    rig.app.pdf_wizard.load_now(PathBuf::from(WAIR), dirs);
    let p = rig.draw(2);
    let p = click_text(&mut rig, &p, "Saved recipes", egui::Rect::EVERYTHING);
    assert_eq!(rig.app.pdf_wizard.step, WizardStep::Recipes);
    assert!(p.texts.iter().any(|(t, _, _)| t == "WAIR by bank"));
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("Weighted Average Interest Rates \u{00B7} % \u{00B7} as it is")), "what the recipe does is shown");

    // Open in the editor: the box is on the page and the table reads; saving writes the same file again.
    let p = click_text(&mut rig, &p, "Open in the editor", egui::Rect::EVERYTHING);
    assert_eq!(rig.app.pdf_wizard.step, WizardStep::Mark);
    assert_eq!(rig.app.pdf_wizard.maker.as_ref().unwrap().editing.as_deref(), Some(saved.as_path()));
    assert_eq!(rows_read(&rig), 66);
    let _ = p;
    rig.app.pdf_wizard.maker.as_mut().unwrap().recipe.unit = "percent".into();
    let p = rig.draw(2);
    click_text(&mut rig, &p, "Save recipe and import", egui::Rect::EVERYTHING);
    rig.draw(3);
    assert!(!rig.app.pdf_wizard.open, "{:?}", rig.app.pdf_wizard.error);
    assert_eq!(micro_parquet::pdf_publications::load_recipe(&saved).unwrap().unit, "percent", "the recipe was saved over itself");

    // Rename, then delete, from the list (opened from step 1 this time).
    rig.app.open_pdf_wizard();
    let p = rig.draw(2);
    let p = click_text(&mut rig, &p, "Saved recipes", egui::Rect::EVERYTHING);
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
    let p = click_text(&mut rig, &p, "Back", egui::Rect::EVERYTHING);
    let _ = p;
    assert_eq!(rig.app.pdf_wizard.step, WizardStep::Pick);
}

/// `R16C_WRITE_SHOTS=1`: the Mark step zoomed in with the edge handles, and the saved-recipe list, light and
/// dark, at 1536 × 864 at 125 %, to `target/r16c-shots/<edition>/`.
#[test]
fn r16c_write_shots() {
    if std::env::var("R16C_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("R16C_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/r16c-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("shots dir");
    for dark in [false, true] {
        for shot in ["mark", "mark-zoom", "recipes"] {
            let (mut rig, p) = marked(&format!("r16c_shot_{shot}_{dark}"));
            if shot == "mark" {
                let _ = p;
            } else if shot == "mark-zoom" {
                click_later_text(&mut rig, &p, "+");
            } else {
                {
                    let m = rig.app.pdf_wizard.maker.as_mut().unwrap();
                    m.recipe.table_name = "WAIR by bank".into();
                    m.recipe.publication = "Weighted Average Interest Rates".into();
                    m.recipe.unit = "%".into();
                    m.recipe.box_table.as_mut().unwrap().every_page = true;
                }
                let scan = rig.app.pdf_wizard.scan.clone().unwrap();
                let _ = rig.app.pdf_wizard.maker.as_mut().unwrap().save(&scan, &rig.app.paths.root_dir.join("pdf_recipes")).expect("saved");
                rig.app.pdf_wizard.open_recipes(&rig.app.paths.root_dir.join("pdf_recipes"));
            }
            rig.app.dark_mode = dark;
            crate::ui::theme::apply_ui_theme(&rig.ctx, dark, 1.0);
            rig.draw(3);
            let out = rig.ctx.run(rig.input.clone(), |c| rig.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("r16c_{}_{shot}_{dark}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&rig.ctx, out, &json, dark);
            let png = out_dir.join(format!("{shot}{}.png", if dark { "-dark" } else { "" }));
            let r = std::process::Command::new(&py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        }
    }
}
