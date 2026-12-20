//! R16: the PDF import wizard, clicked through on the real Bangladesh Bank files: pick, matched recipe with the page
//! picture, preview, import. The imported tab's numbers are read back through Polars from the tab's own file.

use std::path::PathBuf;

use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::{click_text, Rig};
use micro_parquet::models::TabSource;
use polars::prelude::*;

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

/// The imported tab's whole table, read from its own Parquet file.
fn tab_frame(rig: &Rig) -> DataFrame {
    let tab = rig.app.tabs.last().expect("a tab was opened");
    let TabSource::SingleFile { path, .. } = &tab.source else { panic!("the import is a single-file tab") };
    LazyFrame::scan_parquet(path, Default::default()).expect("scan").collect().expect("collect")
}

#[test]
fn r16_the_borrowing_report_goes_through_the_four_steps_and_imports_the_numbers_of_the_pdf() {
    let mut rig = rig("r16_borrowing");
    let tabs_before = rig.app.tabs.len();
    rig.app.pdf_wizard.load_now(PathBuf::from("tests/fixtures/pdf/7.Jul26.pdf"), pack());
    assert!(rig.app.pdf_wizard.maker.is_none(), "a file a recipe reads is shown as read, not marked");
    assert_eq!(rig.app.pdf_wizard.ticked, vec!["bb_govt_domestic_borrowing_sources".to_string()]);
    assert_eq!(rig.app.pdf_wizard.page, 4, "the page opens on the table's page");

    // v6 D4: the matched table is listed beside the page, the page shows its own text, and the table read is on the
    // right with the PDF's own headings as periods
    let p = rig.draw(3);
    for text in ["Table 1: Source-wise", "18 rows", "Inspect layout", "695597.6", "Page 4 of", "July'FY27", "The first 12 of 18 rows are shown", "Non-banking sources"] {
        assert!(p.texts.iter().any(|(t, _, _)| t.contains(text)), "'{text}' is on screen");
    }
    click_text(&mut rig, &p, crate::ui::v6::pdf_import::words::LOAD, egui::Rect::EVERYTHING);
    rig.draw(2);

    assert!(!rig.app.pdf_wizard.open, "the wizard closes after the import");
    assert_eq!(rig.app.tabs.len(), tabs_before + 1);
    let df = tab_frame(&rig);
    assert_eq!(df.height(), 18);
    // the components add up to the Total row, worked out by Polars on the imported tab
    let sums = df
        .lazy()
        .filter(col("period").eq(lit("July'FY27")))
        .with_column(col("breakdown").eq(lit("Total")).alias("is_total"))
        .group_by([col("is_total")])
        .agg([col("value").sum()])
        .sort(["is_total"], Default::default())
        .collect()
        .expect("sums");
    let v = sums.column("value").expect("value").f64().expect("f64").clone();
    let (parts, total) = (v.get(0).expect("parts"), v.get(1).expect("total"));
    assert!((parts - 19_667.3).abs() < 1e-6 && (total - 19_667.3).abs() < 1e-6, "Banks 15,574.9 + non-banks 4,092.4 = Total 19,667.3 (got {parts} and {total})");
}

#[test]
fn r16_a_file_no_recipe_reads_is_refused_with_every_recipe_named_and_inspect_layout_is_offered() {
    let mut rig = rig("r16_refused");
    let tabs_before = rig.app.tabs.len();
    rig.app.pdf_wizard.load_now(PathBuf::from("tests/fixtures/pdf/08.wair_Aug2026.pdf"), pack());
    assert!(rig.app.pdf_wizard.ticked.is_empty());
    assert!(rig.app.pdf_wizard.maker.is_some(), "v6 D4: a file no recipe reads opens straight into marking");
    let p = rig.draw(3);
    let n_recipes = rig.app.pdf_wizard.scan.as_ref().map_or(0, |s| s.trials.len());
    assert!(n_recipes >= 5);
    assert!(p.texts.iter().any(|(t, _, _)| t.contains(&format!("No saved recipe read this file: {n_recipes} tried"))), "the refusal is said first in the checks");
    for id in ["bb_mei_money_credit", "bb_provisional_remittances_banks", "bb_govt_domestic_borrowing_sources", "bb_weekly_inflation"] {
        // v6 D4: the reasons are shown when the refusal line is pointed at
        let tip = rig.app.pdf_wizard.preview.checks().iter().map(|c| c.tip.clone()).collect::<String>();
        assert!(tip.lines().any(|t| t.contains(id) && t.contains("not this publication")), "{id} is named with its reason");
    }
    // the advanced option opens the positioned text as a table; nothing is imported
    click_text(&mut rig, &p, crate::ui::v6::pdf_import::words::INSPECT, egui::Rect::EVERYTHING);
    rig.draw(2);
    assert_eq!(rig.app.tabs.len(), tabs_before + 1);
    let df = tab_frame(&rig);
    assert_eq!(df.get_column_names().iter().map(|c| c.as_str()).collect::<Vec<_>>(), ["page", "x", "y", "text"]);
    assert!(df.height() > 1000, "every text box of the 14 pages");
}

#[test]
fn r16_a_dropped_pdf_opens_the_wizard_and_home_no_longer_has_inspect_layout() {
    let mut rig = rig("r16_drop");
    rig.app.open_data_file(PathBuf::from("tests/fixtures/pdf/22 november 2026.pdf"), false);
    assert!(rig.app.pdf_wizard.open && rig.app.pdf_wizard.busy(), "the file is read in the background");
    for _ in 0..200 {
        rig.draw(1);
        if !rig.app.pdf_wizard.busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(rig.app.pdf_wizard.maker.is_none());
    assert_eq!(rig.app.pdf_wizard.ticked, vec!["bb_weekly_inflation".to_string(), "bb_weekly_inflation_year_ago".to_string()]);
    // untick one: only the other is imported
    rig.app.pdf_wizard.ticked.retain(|id| id == "bb_weekly_inflation");
    let df = rig.app.pdf_wizard.tidy().expect("tidy");
    assert_eq!(df.height(), 20);

    let src = std::fs::read_to_string("src/ui/shell6.rs").expect("shell6");
    assert!(!src.contains("\"Inspect PDF layout\""), "Inspect layout is an advanced option of the wizard, not a Home button");
}
