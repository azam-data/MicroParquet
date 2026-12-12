//! R16b: making a recipe in the app from a box marked on a real Bangladesh Bank page. Every expected
//! number was read from `pdftotext -layout` on the same page of the same file.

use std::path::Path;

use micro_parquet::pdf_publications::{extract_pdf_text_boxes, PdfTextBox};
use micro_parquet::pdf_table_maker::*;

fn boxes(f: &str) -> Vec<PdfTextBox> {
    extract_pdf_text_boxes(&std::fs::read(Path::new(f)).unwrap()).unwrap()
}

/// Developer aid: `R16B_PDF=<pdf> R16B_AREA="page,x0,x1,y0,y1" cargo test --test r16b_table_maker aid -- --nocapture`.
#[test]
fn aid_when_asked() {
    let (Ok(f), Ok(a)) = (std::env::var("R16B_PDF"), std::env::var("R16B_AREA")) else { return };
    let v: Vec<f64> = a.split(',').map(|x| x.trim().parse().unwrap()).collect();
    let b = boxes(&f);
    let area = MarkedArea::from_corners(v[0] as usize, (v[1], v[3]), (v[2], v[4]));
    let mut r = blank_recipe();
    if let Ok(k) = std::env::var("R16B_JOIN") {
        r.rules.join_wrapped_labels = true;
        r.rules.heading_keywords = k.split(',').map(str::to_string).filter(|s| !s.is_empty()).collect();
    }
    let (h, d) = suggest(&b, &area, r.row_tolerance, &r.rules.missing_tokens);
    println!("header {h} dividers {d:?}");
    r.box_table = Some(BoxTable::new(area, h, d, TableShape::AsIs));
    match read_table(&r, &b, Mode::Make) {
        Ok((g, bt)) => {
            println!("start {:?} stop {:?}", bt.start_text, bt.stop_text);
            println!("{:?}", g.headings);
            println!("{:?}", g.kinds);
            for row in &g.rows {
                println!("{row:?}");
            }
        }
        Err(e) => println!("ERR {e:#}"),
    }
    println!("anchors {:?}", pick_anchors(&b, &area, 4.5));
    println!("year {:?}", title_year_needle(&b, &area, 4.5));
}

fn y_of(b: &[PdfTextBox], page: usize, text: &str) -> f64 {
    b.iter().find(|x| x.page == page && x.text.contains(text)).unwrap_or_else(|| panic!("{text} not on page {page}")).y
}

/// The WAIR table of August 2026 (page 1), boxed from its first heading line down to "All Banks".
fn wair_recipe(b: &[PdfTextBox]) -> micro_parquet::pdf_publications::PdfTableRecipe {
    let bottom = (y_of(b, 1, "All Banks") + y_of(b, 1, "Source:")) / 2.0;
    let area = MarkedArea::from_corners(1, (30.0, 950.0), (560.0, bottom));
    let mut r = blank_recipe();
    let (h, d) = suggest(b, &area, r.row_tolerance, &r.rules.missing_tokens);
    r.table_name = "WAIR by bank".into();
    r.publication = "Weighted Average Interest Rates".into();
    r.unit = "%".into();
    r.id = recipe_id(&r.publication, &r.table_name);
    r.anchors = pick_anchors(b, &area, r.row_tolerance).expect("anchors");
    r.box_table = Some(BoxTable::new(area, h, d, TableShape::AsIs));
    r
}

fn row<'a>(g: &'a TableGrid, name: &str) -> &'a Vec<String> {
    g.rows.iter().find(|r| r[0].contains(name) || r.get(1).is_some_and(|c| c.contains(name))).unwrap_or_else(|| panic!("no row {name}"))
}

#[test]
fn r16b_a_box_round_the_wair_table_is_suggested_and_read_as_it_is_printed() {
    let b = boxes("tests/fixtures/pdf/08.wair_Aug2026.pdf");
    let r = wair_recipe(&b);
    let bt = r.box_table.as_ref().unwrap();
    // R22: lines are found by their baselines; "Sl. Bank name" and "Overall", centred in the heading cells, are
    // one line with "Below 1 year" (before R22 the first piece of a line decided, which made five).
    assert_eq!(bt.header_lines, 4, "four heading lines, the column numbers (1) .. (7) - (3) included");
    assert_eq!(bt.dividers.len(), 8, "the name and eight columns of rates");
    let (g, made) = read_table(&r, &b, Mode::Make).expect("reads");
    assert_eq!(g.rows.len(), 66, "61 banks, 4 bank groups and All Banks");
    assert_eq!(g.headings.len(), 9);
    // R16c: a group heading ("WAIR for Deposits") heads every column under it.
    // R22: the group heading and the column's own are joined with " · ".
    assert!(g.headings[3] == "WAIR for Deposits \u{00B7} Overall (3)" && g.headings[8].starts_with("Spread"), "{:?}", g.headings);
    assert_eq!(g.kinds[0], ColumnKind::Text);
    assert!(g.kinds[1..].iter().all(|k| *k == ColumnKind::Number));
    // pdftotext -layout, page 1.
    assert_eq!(row(&g, "Agrani Bank PLC")[1..], ["8.85", "9.36", "6.20", "12.22", "12.42", "10.56", "11.12", "4.92"]);
    assert_eq!(row(&g, "All Banks")[1..], ["8.92", "9.41", "6.16", "12.04", "12.51", "11.78", "11.83", "5.67"]);
    assert_eq!(row(&g, "Agrani Bank PLC")[0], "1 Agrani Bank PLC", "the serial number is read left of the name, in order");
    assert_eq!(made.start_text, "WAIR for Deposits WAIR for Loans and Advances");
    assert_eq!(made.stop_text, "Source: Statistics Department, Bangladesh Bank");

    // As it is: blanks printed "---" stay blank, never 0.
    let df = grid_to_df(&g, &r.rules.missing_tokens).expect("df");
    assert_eq!(df.shape(), (66, 9));
    let probashi = g.rows.iter().position(|x| x[0].contains("Probashi")).unwrap();
    let below1 = df.column(&g.headings[1]).unwrap().f64().unwrap().clone();
    assert_eq!(below1.get(probashi), None);
    assert_eq!(below1.get(0), Some(8.88));
}

#[test]
fn r16b_a_saved_recipe_reads_another_issue_and_refuses_a_changed_layout() {
    let b = boxes("tests/fixtures/pdf/08.wair_Aug2026.pdf");
    let done = finalize(&wair_recipe(&b), &b).expect("the recipe reads its own page back");
    // Another issue: July 2026 is page 2 of the same file; as its own file it is page 1, set 14 points lower.
    let july: Vec<PdfTextBox> = b.iter().filter(|x| x.page == 2).map(|x| PdfTextBox { page: 1, y: x.y - 14.0, ..x.clone() }).collect();
    let res = micro_parquet::pdf_publications::run_recipe(&done, &july, "July").expect("July is read");
    let g = res.grid.as_ref().unwrap();
    assert_eq!(row(g, "Agrani Bank PLC")[1..], ["8.91", "9.43", "6.27", "11.94", "12.16", "10.45", "10.93", "4.66"]);
    assert_eq!(row(g, "All Banks")[1..], ["9.04", "9.42", "6.21", "12.05", "12.59", "11.64", "11.81", "5.60"]);
    assert_eq!(g.rows.len(), 66);

    // A column moved right: refused, never read into the wrong column.
    let x3 = done.box_table.as_ref().unwrap().dividers[2];
    let moved: Vec<PdfTextBox> = july.iter().map(|x| if x.x > x3 && x.x < x3 + 30.0 && x.y < 905.0 { PdfTextBox { x: x.x + 22.0, ..x.clone() } } else { x.clone() }).collect();
    let e = micro_parquet::pdf_publications::run_recipe(&done, &moved, "July").unwrap_err().to_string();
    assert!(e.contains("Layout changed"), "{e}");
    // The line that ends the table is gone: refused with its words.
    let no_source: Vec<PdfTextBox> = july.iter().filter(|x| !x.text.starts_with("Source")).cloned().collect();
    let e = micro_parquet::pdf_publications::run_recipe(&done, &no_source, "July").unwrap_err().to_string();
    assert!(e.contains("ends the table") && e.contains("Source"), "{e}");
    // Its first heading line renamed: refused.
    let renamed: Vec<PdfTextBox> = july.iter().map(|x| if x.text == "WAIR for Deposits" { PdfTextBox { text: "Deposit rates".into(), ..x.clone() } } else { x.clone() }).collect();
    let e = micro_parquet::pdf_publications::run_recipe(&done, &renamed, "July").unwrap_err().to_string();
    assert!(e.contains("first heading line"), "{e}");
}

/// The remittance table of 21 November: names on two lines joined, section headings kept apart,
/// long format with the totals marked.
fn remittance(b: &[PdfTextBox], shape: TableShape) -> micro_parquet::pdf_publications::PdfTableRecipe {
    remittance_at(b, shape, 915.0, 44.0)
}

fn remittance_at(b: &[PdfTextBox], shape: TableShape, top: f64, bottom: f64) -> micro_parquet::pdf_publications::PdfTableRecipe {
    let area = MarkedArea::from_corners(1, (60.0, top), (570.0, bottom));
    let mut r = blank_recipe();
    let (h, d) = suggest(b, &area, r.row_tolerance, &r.rules.missing_tokens);
    r.table_name = "Remittance by bank".into();
    r.publication = "Workers' remittance".into();
    r.unit = "Million USD".into();
    r.rules.join_wrapped_labels = true;
    r.rules.heading_keywords = vec!["Banks".into()];
    r.anchors = pick_anchors(b, &area, r.row_tolerance).expect("anchors");
    r.box_table = Some(BoxTable::new(area, h, d, shape));
    r
}

#[test]
fn r16b_names_on_two_lines_are_one_row_and_long_format_marks_the_totals() {
    let b = boxes("tests/fixtures/pdf/21Nov2026.pdf");
    let r = remittance(&b, TableShape::Long);
    assert_eq!(r.anchors[0], "In million USD", "the words nearest the table come first");
    let (g, _) = read_table(&r, &b, Mode::Make).expect("reads");
    assert_eq!(g.headings[2..], ["October, 2026", "01-07, November, 2026", "08-14, November, 2026", "15-21, November, 2026", "01-21, November, 2026"]);
    assert_eq!(row(&g, "Bangladesh Development Bank PLC")[2..], ["0.00", "0.01", "0.00", "0.00", "0.01"]);
    assert_eq!(row(&g, "Specialized Banks")[2..], ["", "", "", "", ""], "a section heading is not joined to the bank under it");
    assert_eq!(row(&g, "Grand Total")[2..], ["2873.63", "878.56", "813.51", "545.08", "2237.15"]);
    let obs = grid_observations(&r, &g, "21Nov2026").expect("long");
    let numbers: usize = g.rows.iter().map(|x| x[2..].iter().filter(|c| !c.is_empty()).count()).sum();
    assert_eq!(obs.len(), numbers, "one row per number, a blank kept as a blank row");
    let gt: Vec<_> = obs.iter().filter(|o| o.breakdown == "Grand Total").collect();
    assert_eq!(gt.len(), 5);
    assert!(gt.iter().all(|o| o.is_subtotal));
    assert_eq!(gt[4].value, Some(2237.15));
    assert_eq!(gt[4].period, "01-21, November, 2026");
}

#[test]
fn r16b_a_saved_recipe_is_found_by_the_scan_and_imports_as_it_is() {
    let b = boxes("tests/fixtures/pdf/21Nov2026.pdf");
    let dir = std::env::temp_dir().join(format!("r16b_recipes_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut r = remittance(&b, TableShape::AsIs);
    r.id = recipe_id(&r.publication, &r.table_name);
    assert_eq!(r.id, "user_workers_remittance_remittance_by_bank");
    let done = finalize(&r, &b).expect("finalize");
    let path = save_recipe(&dir, &done).expect("saved");
    assert!(save_recipe(&dir, &done).unwrap_err().to_string().contains("already exists"), "a recipe is never overwritten");
    let scan = micro_parquet::pdf_publications::scan_pdf_publication(Path::new("tests/fixtures/pdf/21Nov2026.pdf"), &[dir.clone()]).expect("scan");
    assert_eq!(scan.matched().len(), 1);
    let tables = scan.as_is_tables(&[done.id.clone()]).expect("as is");
    assert_eq!(tables[0].0, "Remittance by bank");
    let df = &tables[0].1;
    assert_eq!(df.width(), 7);
    assert!(scan.tidy_df(&[done.id.clone()]).is_err(), "an as-is table is not in the long table");
    // Another publication is not read by it.
    let other = micro_parquet::pdf_publications::scan_pdf_publication(Path::new("tests/fixtures/pdf/08.wair_Aug2026.pdf"), &[dir.clone()]).expect("scan");
    assert!(other.matched().is_empty());
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The owner's month-end issue (not committed): `R16_JUL_PDF=<path>`. A recipe made from the 21st issue
/// (5 columns) refuses the month end (7 columns); one made from the month end adds the title's year.
#[test]
fn r16b_month_end_remittance_when_given() {
    let Ok(f) = std::env::var("R16_JUL_PDF") else { return };
    let nov = boxes("tests/fixtures/pdf/21Nov2026.pdf");
    let jul = boxes(&f);
    let done = finalize(&remittance(&nov, TableShape::AsIs), &nov).expect("finalize");
    let e = micro_parquet::pdf_publications::run_recipe(&done, &jul, "31Jul2026").unwrap_err().to_string();
    println!("{e}");
    assert!(e.contains("Layout changed"), "{e}");
}

#[test]
fn r16b_month_end_year_from_title_when_given() {
    let Ok(f) = std::env::var("R16_JUL_PDF") else { return };
    let jul = boxes(&f);
    let mut r = remittance_at(&jul, TableShape::AsIs, 925.0, 26.0);
    let area = r.box_table.as_ref().unwrap().area;
    r.rules.year_from_title = title_year_needle(&jul, &area, r.row_tolerance);
    assert_eq!(r.rules.year_from_title.as_deref(), Some("Workers' Remittance during the month of"));
    let (g, _) = read_table(&r, &jul, Mode::Make).expect("reads");
    println!("{:?}", g.headings);
    assert!(g.headings.iter().any(|h| h == "01-04, July 2026"), "{:?}", g.headings);
    assert_eq!(row(&g, "Agrani Bank PLC")[3], "25.63");
    assert_eq!(row(&g, "Grand Total").last().unwrap(), "2858.68");
}

