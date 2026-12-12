//! R21: "Mark a table" on the weekly indicators (a page of many small tables): the page picture draws
//! each piece of text at the PDF's own size and inside the width it has there, with the PDF's cell
//! borders; one recipe holds several tables on two pages, saved together and read together the next time.

use std::path::PathBuf;

use crate::ui::layout_tests::Painted;
use crate::ui::pdf_wizard::WizardStep;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::{click_text, Rig};
use micro_parquet::models::TabSource;
use micro_parquet::pdf_table_maker::MarkedArea;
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

fn frame_of(path: &std::path::Path) -> DataFrame {
    LazyFrame::scan_parquet(path, Default::default()).expect("scan").collect().expect("collect")
}

/// The data of the open tab called `label`.
fn tab_named(rig: &Rig, label: &str) -> DataFrame {
    let tab = rig.app.tabs.iter().find(|t| t.title.contains(label)).unwrap_or_else(|| panic!("a tab called {label}: {:?}", rig.app.tabs.iter().map(|t| t.title.clone()).collect::<Vec<_>>()));
    let TabSource::SingleFile { path, .. } = &tab.source else { panic!("the import is a single-file tab") };
    frame_of(path)
}

fn painted(p: &Painted, t: &str) -> egui::Rect {
    p.boxes.iter().filter(|(s, _)| s == t).map(|(_, r)| *r).last().unwrap_or_else(|| panic!("'{t}' is drawn on the page"))
}

/// The two tables of the test recipe: item 4 (share price index) on page 1, the L/C table on page 2.
fn share_index() -> MarkedArea {
    MarkedArea::from_corners(1, (30.0, 506.0), (685.0, 473.0))
}
fn lc_table() -> MarkedArea {
    MarkedArea::from_corners(2, (30.0, 542.0), (685.0, 425.0))
}

fn to_mark(name: &str) -> (Rig, Painted) {
    let mut rig = rig(name);
    rig.app.pdf_wizard.load_now(PathBuf::from(WEEKLY), pack());
    let p = rig.draw(2);
    let mut p = click_text(&mut rig, &p, "Mark a table", egui::Rect::EVERYTHING);
    assert_eq!(rig.app.pdf_wizard.step, WizardStep::Mark);
    // It opens on the page of the table step 2 showed (the inflation table on page 2).
    while rig.app.pdf_wizard.maker.as_ref().unwrap().page > 1 {
        p = click_text(&mut rig, &p, "\u{2039}", egui::Rect::EVERYTHING);
    }
    (rig, p)
}

#[test]
fn r21_the_page_picture_draws_text_at_the_pdfs_size_inside_its_printed_width() {
    let (rig, p) = to_mark("r21_picture");
    let scan = rig.app.pdf_wizard.scan.clone().unwrap();
    // pdftotext -bbox, page 1: "26.42 (BPM6)" from 237.38 to 271.57 (34.19 pt), "32.91 (BPM6)" starts at 347.6.
    let (a, b) = (painted(&p, "26.42 (BPM6)"), painted(&p, "32.91 (BPM6)"));
    let sx = (b.left() - a.left()) / (347.6 - 237.38);
    assert!(sx > 0.3, "the page is drawn: {sx}");
    for t in ["26.42 (BPM6)", "Foreign Exchange Reserve (in billion US$)", "4901.38", "13641.42", "19 Nov 26 over Jun 26", "19 Nov 25 over Jun 25"] {
        let bx = scan.page_boxes(1).find(|x| x.text == t).unwrap_or_else(|| panic!("'{t}' is read"));
        let r = painted(&p, t);
        assert!(r.width() <= bx.w as f32 * sx * 1.03 + 0.5, "'{t}' stays inside its printed width: {} > {}", r.width(), bx.w as f32 * sx);
        assert!(r.height() <= bx.size as f32 * sx * 1.6 + 1.0, "'{t}' is drawn at the PDF's size ({} pt): {} px high", bx.size, r.height());
    }
    // The two headings that ran into each other on the old picture ("August'26 over August'25August'26 ...").
    let (h1, h2) = (painted(&p, "19 Nov 26 over Jun 26"), painted(&p, "19 Nov 25 over Jun 25"));
    assert!(h1.right() <= h2.left(), "headings side by side do not overlap: {h1:?} {h2:?}");
    // Rows keep their order and spacing: the baseline gap between item 1 and item 2 is the PDF's (10 pt).
    let (r1, r2) = (painted(&p, "Foreign Exchange Reserve (in billion US$)"), painted(&p, "2 Interbank Taka-USD Exchange Rate (average)"));
    let gap = (r2.bottom() - r1.bottom()) / sx;
    assert!((gap - (529.8 - 519.8) as f32).abs() < 2.0, "row spacing {gap} pt");
    // The cell borders are drawn: the page holds Excel's thin rectangles as lines.
    let verticals = scan.page_rules(1).filter(|r| r.is_vertical()).count();
    assert!(verticals >= 10, "the column borders are read: {verticals}");
}

#[test]
fn r21_one_recipe_holds_tables_on_two_pages_and_reads_them_together_next_time() {
    let (mut rig, _) = to_mark("r21_set");
    let scan = rig.app.pdf_wizard.scan.clone().unwrap();
    rig.app.pdf_wizard.maker.as_mut().unwrap().set_area(&scan, share_index());
    let p = rig.draw(3);
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("A file with several tables")), "the editor says a recipe can hold several tables");

    // "+ Add another table": the first is kept, named from its first line of words.
    let p = click_text(&mut rig, &p, "+ Add another table", egui::Rect::EVERYTHING);
    {
        let m = rig.app.pdf_wizard.maker.as_ref().unwrap();
        assert_eq!(m.table_count(), 2, "{:?}", m.message);
        assert_eq!(m.drafts()[0].recipe.table_name, "Broad/Overall Share Price Index");
        assert!(m.recipe.box_table.is_none(), "the second table starts with no box");
    }
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("Tables in this recipe (2)")));
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("Broad/Overall Share Price Index \u{00B7} page 1")), "the first table is listed");

    // The second table, on page 2.
    let p = click_text(&mut rig, &p, "\u{203A}", egui::Rect::EVERYTHING);
    assert_eq!(rig.app.pdf_wizard.maker.as_ref().unwrap().page, 2);
    let _ = p;
    {
        let m = rig.app.pdf_wizard.maker.as_mut().unwrap();
        m.set_area(&scan, lc_table());
        m.recipe.table_name = "L/C opening and settlement".into();
        m.recipe.publication = "Weekly Selected Economic Indicators".into();
        m.recipe.unit = "Billion USD".into();
    }
    let p = rig.draw(3);
    // Back to the first table and to the second again: each keeps its marking.
    let p = click_text(&mut rig, &p, "Broad/Overall Share Price Index \u{00B7} page 1", egui::Rect::EVERYTHING);
    {
        let m = rig.app.pdf_wizard.maker.as_ref().unwrap();
        assert_eq!((m.current, m.page), (0, 1));
        assert_eq!(m.recipe.box_table.as_ref().unwrap().area, share_index());
        assert_eq!(m.recipe.publication, "Weekly Selected Economic Indicators", "the publication is the recipe's, shared by its tables");
    }

    let p = click_text(&mut rig, &p, "L/C opening and settlement \u{00B7} page 2", egui::Rect::EVERYTHING);
    assert_eq!(rig.app.pdf_wizard.maker.as_ref().unwrap().current, 1);

    let p = click_text(&mut rig, &p, "Save recipe (2 tables) and import", egui::Rect::EVERYTHING);
    let _ = p;
    rig.draw(3);
    assert!(!rig.app.pdf_wizard.open, "{:?}", rig.app.pdf_wizard.error);
    let dir = rig.app.paths.root_dir.join("pdf_recipes");
    let f1 = dir.join("user_weekly_selected_economic_indicators_broad_overall_share_price_index.json");
    let f2 = dir.join("user_weekly_selected_economic_indicators_l_c_opening_and_settlement.json");
    assert!(f1.exists() && f2.exists(), "both tables are saved: {:?}", std::fs::read_dir(&dir).map(|d| d.filter_map(|e| e.ok()).map(|e| e.file_name()).collect::<Vec<_>>()));
    // pdftotext -layout, 22 November 2026: DSEX 4901.38 (page 1); L/C Total opening Jul-Sep FY26 18.432 (page 2).
    let share = tab_named(&rig, "Broad/Overall Share Price Index");
    assert_eq!(share.height(), 2);
    assert_eq!(share.column(&share.get_column_names()[2].to_string()).unwrap().f64().unwrap().get(0), Some(4901.38));
    let lc = tab_named(&rig, "L/C opening and settlement");
    // R22: ten rows, a) to ii) and Total; the item number "13." printed between rows is no longer a row of its own.
    assert_eq!(lc.height(), 10);
    assert_eq!(lc.column(&lc.get_column_names()[2].to_string()).unwrap().f64().unwrap().get(9), Some(18.432));

    // The next time the file is opened, both tables are matched and ticked: one import reads them all.
    let mut dirs = micro_parquet::pdf_publications::default_recipe_dirs(Some(&rig.app.paths.root_dir));
    dirs.retain(|d| d.starts_with(&rig.app.paths.root_dir));
    dirs.extend(pack());
    rig.app.pdf_wizard.load_now(PathBuf::from(WEEKLY), dirs);
    let w = &rig.app.pdf_wizard;
    let ids: Vec<String> = w.scan.as_ref().unwrap().matched().iter().map(|(r, _)| r.id.clone()).filter(|id| id.starts_with("user_")).collect();
    assert_eq!(ids.len(), 2, "both saved tables read the file: {ids:?}");
    assert!(ids.iter().all(|id| w.ticked.contains(id)), "and both are ticked");
    rig.app.pdf_wizard.ticked.retain(|id| id.starts_with("user_"));
    let outs = rig.app.pdf_wizard.outputs().expect("outputs");
    let names: Vec<&str> = outs.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(names, ["Broad/Overall Share Price Index", "L/C opening and settlement"], "one import opens both tables");
    assert_eq!(outs[1].1.height(), 10);
    rig.app.pdf_wizard_import().expect("import");
    assert!(rig.app.status_message.contains("from 2 table(s)"), "{}", rig.app.status_message);

    // The saved list shows them as one recipe and opens them together.
    rig.app.pdf_wizard.load_now(PathBuf::from(WEEKLY), pack());
    let p = rig.draw(2);
    let p = click_text(&mut rig, &p, "Saved recipes", egui::Rect::EVERYTHING);
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("Weekly Selected Economic Indicators \u{00B7} 2 tables, read together")), "the tables are grouped");
    let _p = click_text(&mut rig, &p, "Open in the editor", egui::Rect::EVERYTHING);
    let m = rig.app.pdf_wizard.maker.as_ref().unwrap();
    assert_eq!(m.table_count(), 2, "both tables open in the editor");
    assert!(m.drafts().iter().all(|d| d.editing.is_some()), "each knows its file");
}

#[test]
fn r21_a_set_is_saved_whole_or_not_at_all() {
    let (mut rig, _) = to_mark("r21_whole");
    let scan = rig.app.pdf_wizard.scan.clone().unwrap();
    let dir = rig.app.paths.root_dir.join("pdf_recipes");
    {
        let m = rig.app.pdf_wizard.maker.as_mut().unwrap();
        m.set_area(&scan, share_index());
        m.add_table(&scan).expect("added");
        m.page = 2;
        m.set_area(&scan, lc_table());
        m.recipe.publication = "Weekly".into();
        // The same name twice: refused, nothing written.
        m.recipe.table_name = "Broad/Overall Share Price Index".into();
        let e = m.save(&scan, &dir).expect_err("two tables with one name");
        assert!(e.contains("Two tables are called"), "{e}");
        assert!(!dir.exists() || std::fs::read_dir(&dir).unwrap().next().is_none(), "nothing was saved");
        // A table taken out is not saved.
        m.remove_current(&scan);
        assert_eq!(m.table_count(), 1);
        let saved = m.save(&scan, &dir).expect("saved");
        assert_eq!(saved.len(), 1);
    }
}

/// `R21_WRITE_SHOTS=1`: "Mark a table" on the weekly indicators with two tables marked (fit and
/// zoomed), light and dark, at 1536 × 864 at 125 %, to `target/r21-shots/<edition>/`. With
/// `R21_PDF=<pdf>` the shots are of that file's first page instead (an owner's file, never committed).
#[test]
fn r21_write_shots() {
    if std::env::var("R21_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("R21_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/r21-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("shots dir");
    let own = std::env::var("R21_PDF").ok();
    for dark in [false, true] {
        for shot in ["mark", "mark-zoom"] {
            let mut rig = rig(&format!("r21_shot_{shot}_{dark}"));
            rig.app.pdf_wizard.load_now(PathBuf::from(own.clone().unwrap_or_else(|| WEEKLY.to_string())), pack());
            let p = rig.draw(2);
            let _ = click_text(&mut rig, &p, "Mark a table", egui::Rect::EVERYTHING);
            if own.is_none() {
                let scan = rig.app.pdf_wizard.scan.clone().unwrap();
                let m = rig.app.pdf_wizard.maker.as_mut().unwrap();
                m.page = 1;
                m.set_area(&scan, MarkedArea::from_corners(1, (30.0, 543.0), (685.0, 505.5)));
                m.add_table(&scan).expect("added");
                m.set_area(&scan, share_index());
                m.recipe.table_name = "Share price index".into();
            }
            if shot == "mark-zoom" {
                let m = rig.app.pdf_wizard.maker.as_mut().unwrap();
                m.zoom = 2.25;
            }
            rig.app.dark_mode = dark;
            crate::ui::theme::apply_ui_theme(&rig.ctx, dark, 1.0);
            rig.draw(3);
            let out = rig.ctx.run(rig.input.clone(), |c| rig.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("r21_{}_{shot}_{dark}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&rig.ctx, out, &json, dark);
            let name = if own.is_some() { format!("own-{shot}") } else { shot.to_string() };
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let r = std::process::Command::new(&py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        }
    }
}
