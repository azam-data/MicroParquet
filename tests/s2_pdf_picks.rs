//! S2: single values picked from a marked PDF table: the number in one cell, named by a row name and a column name
//! printed elsewhere in the table. On the weekly indicators (22 November 2026), table 11-12 on page 1: "c) Credit to
//! the Private Sector" in the second column, its growth "Sep'26 over Sep'25" (4.09) in the sixth, under the heading
//! "Percentage change", and its amount in "September, 2026" (1827941.70).

use std::path::Path;

use chrono::NaiveDate;
use micro_parquet::pdf_publications::{extract_pdf_rules, extract_pdf_text_boxes, observations_to_df, period_date, run_recipe, PdfRule, PdfTableRecipe, PdfTextBox};
use micro_parquet::pdf_table_maker::*;
use polars::prelude::*;

const WEEKLY: &str = "tests/fixtures/pdf/22 november 2026.pdf";

fn file() -> (Vec<PdfTextBox>, Vec<PdfRule>) {
    let bytes = std::fs::read(Path::new(WEEKLY)).unwrap();
    (extract_pdf_text_boxes(&bytes).unwrap(), extract_pdf_rules(&bytes))
}

/// Table 11-12 of page 1 (reserve money to credit to the private sector), headings included.
fn area() -> MarkedArea {
    MarkedArea::from_corners(1, (30.0, 284.0), (685.0, 208.0))
}

fn recipe(boxes: &[PdfTextBox], rules: &[PdfRule]) -> PdfTableRecipe {
    let mut r = blank_recipe();
    r.publication = "Weekly Selected Economic Indicators".into();
    r.table_name = "Money and credit".into();
    r.unit = "Percent".into();
    let (h, d) = with_page_rules(rules, || suggest(boxes, &area(), r.row_tolerance, &r.rules.missing_tokens));
    r.box_table = Some(BoxTable::new(area(), h, d, TableShape::Picks));
    r.anchors = pick_anchors(boxes, &area(), r.row_tolerance).unwrap();
    r
}

fn grid(r: &PdfTableRecipe, boxes: &[PdfTextBox], rules: &[PdfRule]) -> TableGrid {
    with_page_rules(rules, || preview(r, boxes)).unwrap()
}

fn col(g: &TableGrid, heading: &str) -> usize {
    g.printed.iter().position(|h| h == heading).unwrap_or_else(|| panic!("a column headed {heading}: {:?}", g.printed))
}

fn row(g: &TableGrid, name: &str) -> usize {
    g.rows.iter().position(|r| r.iter().any(|c| c == name)).unwrap_or_else(|| panic!("a row {name}"))
}

/// The heading line over column `c` that reads `t`.
fn line(g: &TableGrid, c: usize, t: &str) -> usize {
    g.head_cells.iter().position(|l| l[c] == t).unwrap_or_else(|| panic!("heading line with {t} over column {c}: {:?}", g.head_cells))
}

/// The two picks: the growth (column name from the second heading line, under the merged "Percentage change") and the
/// amount (column name "September, 2026"), both named by the row name two columns to the left.
fn picked() -> (Vec<PdfTextBox>, Vec<PdfRule>, PdfTableRecipe) {
    let (boxes, rules) = file();
    let mut r = recipe(&boxes, &rules);
    let g = grid(&r, &boxes, &rules);
    let (pr, name) = (row(&g, "c) Credit to the Private Sector"), 1);
    let growth = col(&g, "Percentage change \u{00B7} Sep'26 over Sep'25");
    let amount = col(&g, "September, 2026");
    let bt = r.box_table.clone().unwrap();
    let mut a = make_pick(&bt, &g, pr, growth, name, line(&g, growth, "Sep'26 over Sep'25"), growth).unwrap();
    a.name = "Private sector credit growth".into();
    let b = make_pick(&bt, &g, pr, amount, name, line(&g, amount, "September, 2026"), amount).unwrap();
    r.box_table.as_mut().unwrap().picks = vec![a, b];
    let fin = with_page_rules(&rules, || finalize(&r, &boxes)).unwrap();
    (boxes, rules, fin)
}

fn values(r: &PdfTableRecipe, boxes: &[PdfTextBox], rules: &[PdfRule]) -> anyhow::Result<Vec<(String, String, Option<f64>)>> {
    let res = with_page_rules(rules, || run_recipe(r, boxes, "22 November 2026"))?;
    Ok(res.observations.into_iter().map(|o| (o.indicator, o.period, o.value)).collect())
}

#[test]
fn s2_picked_values_read_with_their_row_and_column_names() {
    let (boxes, rules, r) = picked();
    let v = values(&r, &boxes, &rules).unwrap();
    assert_eq!(
        v,
        vec![
            ("Private sector credit growth".to_string(), "Sep'26 over Sep'25".to_string(), Some(4.09)),
            ("Credit to the Private Sector".to_string(), "September, 2026".to_string(), Some(1827941.70)),
        ]
    );
    // The saved recipe reads the same after a round trip through its file.
    let back: PdfTableRecipe = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    assert_eq!(values(&back, &boxes, &rules).unwrap(), v);
    // The tidy table: period as printed, and the date it names (none for "Sep'26 over Sep'25", which names two months).
    let res = with_page_rules(&rules, || run_recipe(&r, &boxes, "22 November 2026")).unwrap();
    let df = observations_to_df(&res.observations).unwrap();
    let dates = df.column("period_date").unwrap();
    assert_eq!(dates.dtype(), &DataType::Date);
    assert_eq!(dates.null_count(), 1);
    assert_eq!(dates.get(1).unwrap().to_string(), "2026-09-30");
}

#[test]
fn s2_a_later_issue_reads_its_own_column_name() {
    let (mut boxes, rules, r) = picked();
    // The next issue: the column printed "September, 2026" now reads "October, 2026".
    let b = boxes.iter_mut().find(|b| b.page == 1 && b.text == "September, 2026" && b.y < 284.0 && b.x > 400.0).unwrap();
    b.text = "October, 2026".into();
    let v = values(&r, &boxes, &rules).unwrap();
    assert_eq!(v[1], ("Credit to the Private Sector".to_string(), "October, 2026".to_string(), Some(1827941.70)));
}

#[test]
fn s2_a_row_name_printed_twice_refuses_the_table() {
    let (mut boxes, rules, r) = picked();
    let b = boxes.iter_mut().find(|b| b.page == 1 && b.text == "b) Credit to the Other Public Sector").unwrap();
    b.text = "c) Credit to the Private Sector".into();
    let e = format!("{:#}", values(&r, &boxes, &rules).unwrap_err());
    assert!(e.contains("Credit to the Private Sector") && e.contains("2 time(s)"), "{e}");
}

#[test]
fn s2_an_empty_value_refuses_the_table() {
    let (mut boxes, rules, r) = picked();
    boxes.retain(|b| !(b.page == 1 && b.text == "4.09"));
    let e = format!("{:#}", values(&r, &boxes, &rules).unwrap_err());
    assert!(e.contains("nothing is printed for \"Private sector credit growth\""), "{e}");
}

#[test]
fn s2_picks_that_could_not_be_found_again_are_refused() {
    let (boxes, rules) = file();
    let r = recipe(&boxes, &rules);
    let g = grid(&r, &boxes, &rules);
    let bt = r.box_table.clone().unwrap();
    let pr = row(&g, "c) Credit to the Private Sector");
    let amount = col(&g, "September, 2026");
    // A row name is a cell with words in it.
    let e = make_pick(&bt, &g, 0, amount, 0, 0, amount).unwrap_err().to_string();
    assert!(e.contains("too few words"), "{e}");
    // A value is a number.
    assert!(make_pick(&bt, &g, pr, 1, 1, 0, amount).unwrap_err().to_string().contains("Pick a number"));
    // The row name is in the value's row.
    assert!(make_pick(&bt, &g, pr, amount, 1, 0, amount).is_ok());
    let other = row(&g, "a) Net Credit to the Govt. Sector");
    let mut p = make_pick(&bt, &g, other, amount, 1, 0, amount).unwrap();
    p.row_nth = 3;
    let mut r2 = r.clone();
    r2.box_table.as_mut().unwrap().picks = vec![p];
    assert!(with_page_rules(&rules, || finalize(&r2, &boxes)).is_err(), "a pick that names a row that is not there is refused");
    // A table with picks but none picked is not saved.
    let e = format!("{:#}", with_page_rules(&rules, || finalize(&r, &boxes)).unwrap_err());
    assert!(e.contains("no picked values"), "{e}");
}

#[test]
fn s2_two_picks_with_one_name_and_period_are_refused() {
    let (boxes, rules, mut r) = picked();
    let bt = r.box_table.as_mut().unwrap();
    bt.picks[1].name = "Private sector credit growth".into();
    bt.picks[1].head_line = bt.picks[0].head_line;
    bt.picks[1].head_col = bt.picks[0].head_col;
    let e = format!("{:#}", values(&r, &boxes, &rules).unwrap_err());
    assert!(e.contains("both called"), "{e}");
}

#[test]
fn s2_period_dates() {
    let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day);
    assert_eq!(period_date("September, 2026"), d(2026, 9, 30));
    assert_eq!(period_date("October 2026"), d(2026, 10, 31));
    assert_eq!(period_date("Feb-28"), d(2028, 2, 29));
    assert_eq!(period_date("June'26"), d(2026, 6, 30));
    assert_eq!(period_date("Sept 2026 (P)"), d(2026, 9, 30));
    assert_eq!(period_date("22 November 2026"), d(2026, 11, 22));
    assert_eq!(period_date("31/10/2026"), d(2026, 10, 31));
    assert_eq!(period_date("05.11.2026"), d(2026, 11, 5));
    // No single date: two months, no year, a fiscal year, a range, an impossible day.
    for t in ["Sep'26 over Sep'25", "October", "FY26", "July-September, FY27", "31 June 2026", "Percentage change", ""] {
        assert_eq!(period_date(t), None, "{t}");
    }
}

#[test]
fn s2_old_recipes_have_no_picks_and_save_none() {
    let (boxes, rules) = file();
    let mut r = recipe(&boxes, &rules);
    r.box_table.as_mut().unwrap().shape = TableShape::Long;
    let json = serde_json::to_string(&r).unwrap();
    assert!(!json.contains("\"picks\""), "a table without picks saves no picks");
    let back: PdfTableRecipe = serde_json::from_str(&json).unwrap();
    assert!(back.box_table.unwrap().picks.is_empty());
}
