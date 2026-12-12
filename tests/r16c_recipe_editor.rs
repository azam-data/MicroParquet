//! R16c: the second half of the PDF recipe editor, checked on real Bangladesh Bank pages. Every
//! expected number was read from `pdftotext -layout` on the same page of the same file.

use std::path::Path;

use micro_parquet::pdf_publications::{extract_pdf_text_boxes, run_recipe, PdfTableRecipe, PdfTextBox};
use micro_parquet::pdf_table_maker::*;

const WAIR: &str = "tests/fixtures/pdf/08.wair_Aug2026.pdf";
const NOV: &str = "tests/fixtures/pdf/21Nov2026.pdf";

fn boxes(f: &str) -> Vec<PdfTextBox> {
    extract_pdf_text_boxes(&std::fs::read(Path::new(f)).unwrap()).unwrap()
}

fn y_of(b: &[PdfTextBox], page: usize, text: &str) -> f64 {
    b.iter().find(|x| x.page == page && x.text.contains(text)).unwrap_or_else(|| panic!("{text} not on page {page}")).y
}

fn row<'a>(g: &'a TableGrid, name: &str) -> &'a Vec<String> {
    g.rows.iter().find(|r| r.iter().any(|c| c.contains(name))).unwrap_or_else(|| panic!("no row {name}"))
}

/// The WAIR table on `page`, boxed from its first heading line down to "All Banks".
fn wair_on(b: &[PdfTextBox], page: usize, every: bool) -> PdfTableRecipe {
    let bottom = (y_of(b, page, "All Banks") + y_of(b, page, "Source:")) / 2.0;
    let area = MarkedArea::from_corners(page, (30.0, 950.0), (560.0, bottom));
    let mut r = blank_recipe();
    let (h, d) = suggest(b, &area, r.row_tolerance, &r.rules.missing_tokens);
    r.table_name = "WAIR by bank".into();
    r.publication = "Weighted Average Interest Rates".into();
    r.unit = "%".into();
    r.id = recipe_id(&r.publication, &r.table_name);
    r.anchors = pick_anchors_for(b, &area, r.row_tolerance, every).expect("anchors");
    let mut bt = BoxTable::new(area, h, d, TableShape::AsIs);
    bt.every_page = every;
    r.box_table = Some(bt);
    r
}

/// The remittance table (names on two lines joined, sections kept apart).
fn remittance(b: &[PdfTextBox], top: f64, bottom: f64, follow: bool) -> PdfTableRecipe {
    let area = MarkedArea::from_corners(1, (60.0, top), (570.0, bottom));
    let mut r = blank_recipe();
    let (h, d) = suggest(b, &area, r.row_tolerance, &r.rules.missing_tokens);
    r.table_name = "Remittance by bank".into();
    r.publication = "Workers' remittance".into();
    r.unit = "Million USD".into();
    r.id = recipe_id(&r.publication, &r.table_name);
    r.rules.join_wrapped_labels = true;
    r.rules.heading_keywords = vec!["Banks".into()];
    r.anchors = pick_anchors(b, &area, r.row_tolerance).expect("anchors");
    let mut bt = BoxTable::new(area, h, d, TableShape::AsIs);
    bt.follow_headings = follow;
    r.box_table = Some(bt);
    r
}

#[test]
fn r16c_a_group_heading_heads_every_column_under_it_and_columns_can_be_renamed() {
    let b = boxes(WAIR);
    let mut r = wair_on(&b, 1, false);
    let (g, _) = read_table(&r, &b, Mode::Make).expect("reads");
    // R22: a group heading and the column's own heading are joined with " · ".
    assert_eq!(g.headings[3], "WAIR for Deposits \u{00B7} Overall (3)");
    assert_eq!(g.headings[4], "WAIR for Loans and Advances \u{00B7} Large Industry (4)");
    assert_eq!(g.headings[7], "WAIR for Loans and Advances \u{00B7} Overall (7)");
    assert_eq!(g.headings[8], "Spread (7) - (3)", "Spread is not under the loans heading");
    assert_eq!(g.headings[0], "Sl. Bank name", "the name column has no group heading");

    // Names of the user's own; the printed headings are kept for the editor.
    let bt = r.box_table.as_mut().unwrap();
    bt.names = vec!["Bank".into(), String::new(), String::new(), "Deposit rate".into(), String::new(), String::new(), String::new(), "Lending rate".into(), "Spread".into()];
    let done = finalize(&r, &b).expect("finalize");
    let (g, _) = read_table(&done, &b, Mode::Make).expect("reads");
    assert_eq!(g.headings[0], "Bank");
    assert_eq!(g.headings[3], "Deposit rate");
    assert_eq!(g.headings[8], "Spread");
    assert_eq!(g.printed[3], "WAIR for Deposits \u{00B7} Overall (3)");
    // A later issue (July is page 2) takes the names too: pdftotext -layout, page 2, Agrani 6.27 and 10.93.
    let july: Vec<PdfTextBox> = b.iter().filter(|x| x.page == 2).map(|x| PdfTextBox { page: 1, ..x.clone() }).collect();
    let res = run_recipe(&done, &july, "July").expect("July");
    let df = grid_to_df(res.grid.as_ref().unwrap(), &done.rules.missing_tokens).expect("df");
    let bank = df.column("Bank").unwrap().str().unwrap().clone();
    let at = (0..df.height()).find(|&i| bank.get(i).is_some_and(|s| s.contains("Agrani"))).unwrap();
    assert_eq!(df.column("Deposit rate").unwrap().f64().unwrap().get(at), Some(6.27));
    assert_eq!(df.column("Lending rate").unwrap().f64().unwrap().get(at), Some(10.93));
}

/// The remittance of 21 November with one week's column taken out: a recipe whose columns follow
/// the headings reads it with one column fewer; a fixed recipe refuses it.
#[test]
fn r16c_columns_that_follow_the_headings_read_an_issue_with_fewer_columns() {
    let nov = boxes(NOV);
    let fixed = finalize(&remittance(&nov, 915.0, 44.0, false), &nov).expect("fixed");
    let follow = finalize(&remittance(&nov, 915.0, 44.0, true), &nov).expect("follow");
    let (g, _) = read_table(&follow, &nov, Mode::Make).expect("reads");
    assert_eq!(g.headings[2..], ["October, 2026", "01-07, November, 2026", "08-14, November, 2026", "15-21, November, 2026", "01-21, November, 2026"]);

    // Take out the column headed "08-14," (its heading and every number in it).
    let bt = follow.box_table.as_ref().unwrap();
    let band = bands(&bt.area, &bt.dividers)[4];
    let fewer: Vec<PdfTextBox> = nov.iter().filter(|x| !(x.page == 1 && x.y < 915.0 && x.y > 44.0 && x.x + x.w * 0.5 > band.0 && x.x + x.w * 0.5 < band.1)).cloned().collect();
    let res = run_recipe(&follow, &fewer, "fewer").expect("the follow recipe reads it");
    let g = res.grid.as_ref().unwrap();
    assert_eq!(g.headings[2..], ["October, 2026", "01-07, November, 2026", "15-21, November, 2026", "01-21, November, 2026"]);
    assert_eq!(row(g, "Agrani Bank PLC")[2..], ["209.27", "95.77", "34.78", "185.81"]);
    assert_eq!(row(g, "Grand Total")[2..], ["2873.63", "878.56", "545.08", "2237.15"]);
    let e = run_recipe(&fixed, &fewer, "fewer").unwrap_err().to_string();
    assert!(e.contains("Layout changed"), "a fixed recipe refuses it: {e}");

    // The text columns must stay as they were: a renamed name column is refused.
    let renamed: Vec<PdfTextBox> = nov.iter().map(|x| if x.text.contains("State Owned Commercial") { PdfTextBox { text: x.text.replace("State Owned Commercial", "State Commercial"), ..x.clone() } } else { x.clone() }).collect();
    let e = run_recipe(&follow, &renamed, "renamed").unwrap_err().to_string();
    assert!(e.contains("Layout changed"), "{e}");
}

/// The owner's month-end issue (not committed): `R16_JUL_PDF=<path>`. A recipe made from the 21st
/// (5 columns) reads the month end (7 columns), and one made from the month end reads the 21st.
#[test]
fn r16c_month_end_and_the_21st_read_by_one_recipe_when_given() {
    let Ok(f) = std::env::var("R16_JUL_PDF") else { return };
    let nov = boxes(NOV);
    let jul = boxes(&f);
    let from_nov = finalize(&remittance(&nov, 915.0, 44.0, true), &nov).expect("follow from the 21st");
    let res = run_recipe(&from_nov, &jul, "31Jul2026").expect("the month end is read");
    let g = res.grid.as_ref().unwrap();
    println!("{:?}", g.headings);
    assert_eq!(g.headings.len(), 9, "{:?}", g.headings);
    assert_eq!(g.headings[2..], ["June, 2026", "01-04, July", "05-11, July", "12-18, July", "19-25, July", "26-31, July", "01-31, July"]);
    // pdftotext -layout, 31 July 2026.
    assert_eq!(row(g, "Agrani Bank PLC")[2..], ["325.80", "25.63", "79.96", "41.35", "22.37", "76.46", "245.76"]);
    assert_eq!(row(g, "Grand Total")[2..], ["2819.03", "348.74", "805.34", "648.51", "496.85", "559.23", "2858.68"]);

    let from_jul = finalize(&remittance(&jul, 925.0, 26.0, true), &jul).expect("follow from the month end");
    let res = run_recipe(&from_jul, &nov, "21Nov2026").expect("the 21st is read");
    let g = res.grid.as_ref().unwrap();
    assert_eq!(g.headings.len(), 7, "{:?}", g.headings);
    assert_eq!(row(g, "Agrani Bank PLC")[2..], ["209.27", "95.77", "55.27", "34.78", "185.81"]);
    assert_eq!(row(g, "Grand Total")[2..], ["2873.63", "878.56", "813.51", "545.08", "2237.15"]);
}

#[test]
fn r16c_every_page_reads_each_month_of_the_wair_file_with_its_period() {
    let b = boxes(WAIR);
    // Made from page 3 (June 2026): its words are on pages 1 and 2 too, which "every page" allows.
    let r = wair_on(&b, 3, true);
    assert!(r.anchors[0].contains("Weighted Average Interest Rates (WAIR)"), "{:?}", r.anchors);
    let done = finalize(&r, &b).expect("finalize");
    assert_eq!(done.box_table.as_ref().unwrap().title_text, "Weighted Average Interest Rates (WAIR) -");
    let res = run_recipe(&done, &b, "08.wair_Aug2026").expect("every page");
    let g = res.grid.as_ref().unwrap();
    assert_eq!(res.matched_pages, (1..=13).collect::<Vec<_>>(), "13 monthly pages; the series page 14 is not one of them");
    assert_eq!(g.rows.len(), 13 * 66);
    assert_eq!(g.headings[..3], ["Page", "Period", "Sl. Bank name"]);
    let at = |period: &str, bank: &str| g.rows.iter().find(|r| r[1] == period && r[2].contains(bank)).unwrap_or_else(|| panic!("{period} {bank}")).clone();
    // pdftotext -layout, pages 1 and 2.
    assert_eq!(at("August, 2026", "Agrani Bank PLC")[3..], ["8.85", "9.36", "6.20", "12.22", "12.42", "10.56", "11.12", "4.92"]);
    assert_eq!(at("July, 2026", "All Banks")[3..], ["9.04", "9.42", "6.21", "12.05", "12.59", "11.64", "11.81", "5.60"]);
    assert_eq!(at("July, 2026", "Agrani Bank PLC")[0], "2");
    assert!(g.rows.iter().any(|r| r[1] == "August, 2025"), "the last month is read too");

    // Long format: the period is the title's, the column heading goes with the indicator.
    let mut long = done.clone();
    long.box_table.as_mut().unwrap().shape = TableShape::Long;
    let obs = grid_observations(&long, g, "08.wair_Aug2026").expect("long");
    let o = obs.iter().find(|o| o.period == "July, 2026" && o.breakdown.contains("Agrani") && o.indicator.ends_with("Spread (7) - (3)")).expect("July spread");
    assert_eq!(o.value, Some(4.66));
    assert_eq!(o.page, 2);
    assert!(!obs.iter().any(|o| o.breakdown.contains("July, 2026")), "the period is not part of the breakdown");

    // A page that has the words but not the table refuses the whole table, naming the page.
    let broken: Vec<PdfTextBox> = b.iter().filter(|x| !(x.page == 5 && x.text.starts_with("Source"))).cloned().collect();
    let e = run_recipe(&done, &broken, "x").unwrap_err().to_string();
    assert!(e.contains("Page 5") && e.contains("Layout changed"), "{e}");
}

/// The WAIR table of August split over two pages after the row `cut` (the headings printed again on
/// the second page, with "Source:" under its end).
fn split(b: &[PdfTextBox], cut_after: &str) -> Vec<PdfTextBox> {
    let cut = y_of(b, 1, cut_after) - 2.0;
    let first_row = y_of(b, 1, "State-owned Commercial Bank");
    let moved_top = b.iter().filter(|x| x.page == 1 && x.y < cut && !x.text.starts_with("Source")).map(|x| x.y).fold(f64::MIN, f64::max);
    let dy = first_row - moved_top;
    let mut out = Vec::new();
    for x in b.iter().filter(|x| x.page == 1) {
        let heading = x.y > first_row + 5.0 && x.y < 950.0;
        if x.y >= cut && !x.text.starts_with("Source") {
            out.push(x.clone());
        }
        if heading {
            out.push(PdfTextBox { page: 2, ..x.clone() });
        }
        if x.y < cut {
            out.push(PdfTextBox { page: 2, y: x.y + dy, ..x.clone() });
        }
    }
    out
}

#[test]
fn r16c_a_table_over_two_pages_reads_as_one() {
    let b = boxes(WAIR);
    let whole = read_table(&wair_on(&b, 1, false), &b, Mode::Make).expect("one page").0;
    let two = split(&b, "Mutual Trust Bank");
    let mut r = wair_on(&b, 1, false);
    {
        let bt = r.box_table.as_mut().unwrap();
        bt.area.y_bottom = 30.0;
        let src = y_of(&two, 2, "Source:");
        bt.next_area = Some(MarkedArea::from_corners(2, (30.0, 950.0), (560.0, src + 6.0)));
    }
    let done = finalize(&r, &two).expect("finalize over two pages");
    assert_eq!(done.box_table.as_ref().unwrap().stop_text, "Source: Statistics Department, Bangladesh Bank");
    let res = run_recipe(&done, &two, "two").expect("read");
    let g = res.grid.as_ref().unwrap();
    assert_eq!(g.rows, whole.rows, "the same 66 rows as the one-page table; the headings printed again are not rows");
    assert_eq!(res.matched_pages, vec![1, 2]);
    assert_eq!(g.row_page.iter().filter(|p| **p == 2).count(), g.rows.iter().skip_while(|r| !r[0].contains("Mutual Trust")).count() - 1);

    // Another issue breaks the page earlier: still the same rows.
    let earlier = split(&b, "Eastern Bank");
    assert_eq!(run_recipe(&done, &earlier, "earlier").expect("earlier break").grid.unwrap().rows, whole.rows);
    // The line that ends the table is on neither page: refused.
    let no_end: Vec<PdfTextBox> = two.iter().filter(|x| !x.text.starts_with("Source")).cloned().collect();
    let e = run_recipe(&done, &no_end, "x").unwrap_err().to_string();
    assert!(e.contains("ends the table") && e.contains("page 2"), "{e}");
}

#[test]
fn r16c_saved_recipes_are_listed_renamed_edited_and_deleted() {
    let b = boxes(NOV);
    let dir = std::env::temp_dir().join(format!("r16c_recipes_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let done = finalize(&remittance(&b, 915.0, 44.0, false), &b).expect("finalize");
    let path = save_recipe(&dir, &done).expect("saved");
    std::fs::write(dir.join("user_broken.json"), "{ not json").unwrap();
    std::fs::write(dir.join("govt_borrowing.json"), "{}").unwrap();

    let list = list_saved_recipes(&dir);
    assert_eq!(list.len(), 2, "only the user's own recipes are listed");
    assert!(list[0].recipe.is_err(), "a broken recipe is listed with its reason, so it can be deleted");
    assert_eq!(list[1].recipe.as_ref().unwrap().table_name, "Remittance by bank");

    // Rename: a new id and file; the old file goes.
    let renamed = rename_saved_recipe(&path, "Workers' remittance", "Remittance by bank weekly").expect("renamed");
    assert!(!path.exists() && renamed.exists());
    assert!(renamed.ends_with("user_workers_remittance_remittance_by_bank_weekly.json"));
    let r = micro_parquet::pdf_publications::load_recipe(&renamed).unwrap();
    assert_eq!(r.id, "user_workers_remittance_remittance_by_bank_weekly");
    // A name already taken is refused.
    save_recipe(&dir, &done).expect("the first name is free again");
    let e = rename_saved_recipe(&renamed, "Workers' remittance", "Remittance by bank").unwrap_err().to_string();
    assert!(e.contains("already exists"), "{e}");

    // Edit: saving over the file it was opened from is allowed.
    let mut edited = r.clone();
    edited.unit = "USD million".into();
    let again = save_recipe_over(&dir, &edited, Some(&renamed)).expect("saved over itself");
    assert_eq!(again, renamed);
    assert_eq!(micro_parquet::pdf_publications::load_recipe(&renamed).unwrap().unit, "USD million");

    // Delete: only the user's own.
    delete_saved_recipe(&renamed).expect("deleted");
    assert!(!renamed.exists());
    assert!(delete_saved_recipe(&dir.join("govt_borrowing.json")).is_err());
    assert!(dir.join("govt_borrowing.json").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Recipes saved by R16b (without the R16c fields) still load and read.
#[test]
fn r16c_an_r16b_recipe_still_loads() {
    let b = boxes(NOV);
    let done = finalize(&remittance(&b, 915.0, 44.0, false), &b).expect("finalize");
    let mut v: serde_json::Value = serde_json::to_value(&done).unwrap();
    let bt = v["box_table"].as_object_mut().unwrap();
    for k in ["names", "follow_headings", "next_area", "every_page", "title_text"] {
        bt.remove(k);
    }
    let old: PdfTableRecipe = serde_json::from_value(v).expect("an R16b recipe loads");
    assert_eq!(run_recipe(&old, &b, "21Nov2026").unwrap().grid.unwrap().rows.len(), run_recipe(&done, &b, "21Nov2026").unwrap().grid.unwrap().rows.len());
}
