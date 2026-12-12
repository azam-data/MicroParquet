//! R21: the PDF engine's text widths and sizes come from the fonts themselves, the page's ruled lines are
//! read, and a recipe made of several marked tables is saved together and reads a later issue table by
//! table. Expected positions are from `pdftotext -bbox` and values from `pdftotext -layout` on the same file.

use std::path::{Path, PathBuf};

use micro_parquet::pdf_publications::{extract_pdf_rules, extract_pdf_text_boxes, scan_pdf_publication, PdfTextBox};
use micro_parquet::pdf_table_maker::*;

const WEEKLY: &str = "tests/fixtures/pdf/22 november 2026.pdf";

fn boxes(f: &str) -> Vec<PdfTextBox> {
    extract_pdf_text_boxes(&std::fs::read(Path::new(f)).unwrap()).unwrap()
}

fn find<'a>(b: &'a [PdfTextBox], page: usize, t: &str) -> &'a PdfTextBox {
    b.iter().find(|x| x.page == page && x.text == t).unwrap_or_else(|| panic!("'{t}' on page {page}"))
}

#[test]
fn r21_widths_and_sizes_are_the_fonts_own() {
    let b = boxes(WEEKLY);
    // pdftotext -bbox -f 1 -l 1: (xMin, xMax) of each piece; Excel draws the numbers at 5.88 pt.
    for (t, x0, x1) in [
        ("26.42 (BPM6)", 237.38, 271.572),
        ("4901.38", 224.90, 244.245),
        ("13641.42", 223.34, 245.678),
        ("Foreign Exchange Reserve (in billion US$)", 43.08, 145.363),
    ] {
        let bx = find(&b, 1, t);
        assert!((bx.x - x0).abs() < 0.3, "'{t}' starts at {x0}: {}", bx.x);
        assert!((bx.x + bx.w - x1).abs() < 0.6, "'{t}' ends at {x1}: {}", bx.x + bx.w);
    }
    assert!((find(&b, 1, "4901.38").size - 5.88).abs() < 0.01, "the printed size is kept");
    // A word drawn after a separate space is joined with that space ("BDT in Crore", R16's borrowing report).
    let jul = boxes("tests/fixtures/pdf/7.Jul26.pdf");
    assert!(jul.iter().any(|x| x.page == 4 && x.text == "(BDT in Crore)"), "spaces between words drawn one by one are kept");
}

#[test]
fn r21_the_ruled_lines_of_a_page_are_read() {
    let rules = extract_pdf_rules(&std::fs::read(WEEKLY).unwrap());
    let p1: Vec<_> = rules.iter().filter(|r| r.page == 1).collect();
    assert!(p1.iter().filter(|r| r.is_vertical()).count() >= 10, "column borders");
    assert!(p1.iter().filter(|r| (r.y0 - r.y1).abs() < 0.01).count() >= 20, "row borders");
    // Excel draws each border as a filled rectangle 0.48 pt wide: the line runs through its middle.
    assert!(p1.iter().any(|r| r.is_vertical() && (r.x0 - 185.9).abs() < 0.05), "the border right of the item names, x = 185.9");
    // Shading (wide filled rectangles) is not a line.
    assert!(p1.iter().all(|r| (r.x0 - r.x1).abs() < 0.01 || (r.y0 - r.y1).abs() < 0.01), "only straight lines");
}

#[test]
fn r21_a_new_table_is_named_from_its_first_words() {
    let b = boxes(WEEKLY);
    assert_eq!(suggest_table_name(&b, &MarkedArea::from_corners(1, (30.0, 506.0), (685.0, 473.0)), 4.5), "Broad/Overall Share Price Index");
    // "1." and "a)" in front of a name are dropped.
    assert_eq!(suggest_table_name(&b, &MarkedArea::from_corners(1, (30.0, 536.0), (685.0, 525.0)), 4.5), "Foreign Exchange Reserve (in billion US$)");
}

fn table(b: &[PdfTextBox], publication: &str, name: &str, area: MarkedArea) -> PdfTableRecipe {
    let mut r = blank_recipe();
    r.publication = publication.into();
    r.table_name = name.into();
    let (h, d) = suggest(b, &area, r.row_tolerance, &r.rules.missing_tokens);
    r.box_table = Some(BoxTable::new(area, h, d, TableShape::AsIs));
    r.anchors = pick_anchors(b, &area, r.row_tolerance).expect("anchors");
    r.id = recipe_id(&r.publication, &r.table_name);
    finalize(&r, b).expect("reads")
}

use micro_parquet::pdf_publications::PdfTableRecipe;

#[test]
fn r21_a_recipe_of_several_tables_is_saved_together_and_read_table_by_table() {
    let b = boxes(WEEKLY);
    let dir = std::env::temp_dir().join(format!("r21_set_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let share = table(&b, "Weekly indicators", "Share price index", MarkedArea::from_corners(1, (30.0, 506.0), (685.0, 473.0)));
    let lc = table(&b, "Weekly indicators", "LC", MarkedArea::from_corners(2, (30.0, 542.0), (685.0, 425.0)));

    // A name another recipe already has refuses the whole set: nothing is written.
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{}.json", lc.id)), "{}").unwrap();
    let e = save_recipe_set(&dir, &[(share.clone(), None), (lc.clone(), None)], &[]).expect_err("taken");
    assert!(format!("{e:#}").contains("already exists"), "{e:#}");
    assert!(!dir.join(format!("{}.json", share.id)).exists(), "the set is saved whole or not at all");
    std::fs::remove_file(dir.join(format!("{}.json", lc.id))).unwrap();

    let saved = save_recipe_set(&dir, &[(share.clone(), None), (lc.clone(), None)], &[]).expect("saved");
    assert_eq!(saved.len(), 2);
    let listed = list_saved_recipes(&dir);
    assert_eq!(listed.len(), 2);

    // The same issue read with the saved recipes: both tables, with pdftotext's numbers.
    let scan = scan_pdf_publication(Path::new(WEEKLY), &[dir.clone()]).expect("scan");
    let m = scan.matched();
    assert_eq!(m.len(), 2, "both tables read");
    let g1 = m.iter().find(|(r, _)| r.id == share.id).and_then(|(_, res)| res.grid.clone()).expect("share grid");
    assert_eq!(g1.rows[0][2], "4901.38");
    let g2 = m.iter().find(|(r, _)| r.id == lc.id).and_then(|(_, res)| res.grid.clone()).expect("lc grid");
    assert_eq!(g2.rows.last().unwrap()[1], "Total");
    assert_eq!(g2.rows.last().unwrap()[2], "18.432");

    // Another issue (the owner's 25 October 2026 file, not committed): every table is read from its
    // own numbers, or refused on its own and named; never read with this issue's numbers.
    if let Ok(f) = std::env::var("R21_OCT_PDF") {
        let scan = scan_pdf_publication(&PathBuf::from(f), &[dir.clone()]).expect("scan");
        let m = scan.matched();
        let g1 = m.iter().find(|(r, _)| r.id == share.id).and_then(|(_, res)| res.grid.clone()).expect("share index read on 25 October");
        // pdftotext -layout, 25 October 2026 page 1: DSEX 5044.34, 5762.83, 5450.63, -5.42, 4.26.
        assert_eq!(g1.rows[0][2..], ["5044.34", "5762.83", "5450.63", "-5.42", "4.26"]);
        let g2 = m.iter().find(|(r, _)| r.id == lc.id).and_then(|(_, res)| res.grid.clone()).expect("L/C read on 25 October");
        // Page 2: L/C Total 11.822 11.257 13.940 12.466 17.92 10.74 0.09.
        assert_eq!(g2.rows.last().unwrap()[1..], ["Total", "11.822", "11.257", "13.940", "12.466", "17.92", "10.74", "0.09"]);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
