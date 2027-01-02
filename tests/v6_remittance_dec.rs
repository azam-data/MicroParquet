//! Bangladesh Bank's bank-wise remittance as printed since December 2026: headings on three heights, and figures of a long name on
//! three heights too. The ready-made recipe reads every bank, and its totals add up to the printed ones.

use micro_parquet::pdf_publications::*;
use std::path::Path;

fn recipe() -> PdfTableRecipe {
    load_recipe(Path::new("assets/pdf_recipes/bangladesh_bank/bb_provisional_remittances_banks.json")).expect("recipe")
}

fn december() -> Vec<PdfTextBox> {
    extract_pdf_text_boxes(&std::fs::read("tests/fixtures/pdf/26Dec2026.pdf").expect("pdf")).expect("text")
}

#[test]
fn the_recipe_reads_the_december_layout_and_every_total_adds_up() {
    let got = run_recipe(&recipe(), &december(), "2026-12-26").expect("the December layout");
    let mut periods: Vec<&str> = Vec::new();
    for o in &got.observations {
        if !periods.contains(&o.period.as_str()) {
            periods.push(&o.period);
        }
    }
    assert_eq!(periods, ["November 2026", "01-05 December 2026", "06-12 December 2026", "13-19 December 2026", "20-26 December 2026", "01-26 December 2026"]);
    let of = |bank: &str, period: &str| got.observations.iter().find(|o| o.breakdown == bank && o.period == period).unwrap_or_else(|| panic!("{bank} {period}")).value;
    assert_eq!(of("Agrani Bank PLC", "November 2026"), Some(205.54));
    assert_eq!(of("Janata Bank PLC", "01-26 December 2026"), Some(34.18));
    assert_eq!(of("Bangladesh Development Bank PLC", "November 2026"), Some(0.01));
    assert_eq!(of("Islami Bank Bangladesh PLC", "20-26 December 2026"), Some(46.58));
    assert_eq!(of("Community Bank Bangladesh PLC", "01-26 December 2026"), Some(0.61));
    for p in &periods {
        let sum = |sub: bool| got.observations.iter().filter(|o| o.period == *p && o.is_subtotal == sub && o.breakdown != "Grand Total").filter_map(|o| o.value).sum::<f64>();
        let all = of("Grand Total", p).expect("grand total");
        assert!((sum(false) - all).abs() <= 0.35, "{p}: banks {} against {all}", sum(false));
        assert!((sum(true) - all).abs() <= 0.05, "{p}: sub totals {} against {all}", sum(true));
    }
}

#[test]
fn a_heading_that_is_no_date_is_still_refused() {
    let mut boxes = december();
    let b = boxes.iter_mut().find(|b| b.page == 1 && b.text == "13-19,").expect("heading");
    b.text = "Third week".into();
    let e = run_recipe(&recipe(), &boxes, "2026-12-26").expect_err("refused").to_string();
    assert!(e.contains("Layout changed"), "{e}");
}
