//! R22: PDF tables with merged headings and numbers placed in their own cells.

use std::path::Path;

use micro_parquet::pdf_publications::{extract_pdf_text_boxes, PdfTextBox};

fn boxes(f: &str) -> Vec<PdfTextBox> {
    extract_pdf_text_boxes(&std::fs::read(Path::new(f)).unwrap()).unwrap()
}

/// Developer aid: `R22_DUMP=<pdf> R22_PAGE=1 cargo test --test r22_pdf_cells dump -- --nocapture`.
#[test]
fn dump_when_asked() {
    let (Ok(f), Ok(p)) = (std::env::var("R22_DUMP"), std::env::var("R22_PAGE")) else { return };
    let page: usize = p.parse().unwrap_or(1);
    for b in boxes(&f).iter().filter(|b| b.page == page) {
        println!("y={:7.2} x={:7.2} r={:7.2} s={:4.1} | {}", b.y, b.x, b.x + b.w, b.size, b.text);
    }
}

/// Developer aid: `R22_GRID=<pdf> R22_BOX="page,x0,y0,x1,y1" cargo test --test r22_pdf_cells grid -- --nocapture`.
#[test]
fn grid_when_asked() {
    use micro_parquet::pdf_table_maker::*;
    let (Ok(f), Ok(bx)) = (std::env::var("R22_GRID"), std::env::var("R22_BOX")) else { return };
    let v: Vec<f64> = bx.split(',').map(|s| s.trim().parse().unwrap()).collect();
    let b = boxes(&f);
    let area = MarkedArea::from_corners(v[0] as usize, (v[1], v[2]), (v[3], v[4]));
    let mut r = blank_recipe();
    r.publication = "P".into();
    r.table_name = "T".into();
    if std::env::var("R22_JOIN").is_ok() {
        r.rules.join_wrapped_labels = true;
        r.rules.heading_keywords = vec!["Banks".into()];
    }
    let rules = if std::env::var("R22_NORULES").is_ok() { Vec::new() } else { micro_parquet::pdf_publications::extract_pdf_rules(&std::fs::read(&f).unwrap()) };
    let (h, d) = with_page_rules(&rules, || suggest(&b, &area, r.row_tolerance, &r.rules.missing_tokens));
    println!("header {h} dividers {d:?}");
    r.box_table = Some(BoxTable::new(area, h, d, TableShape::AsIs));
    match with_page_rules(&rules, || read_table(&r, &b, Mode::Make)) {
        Ok((g, _)) => {
            println!("HEAD {:?}", g.headings);
            println!("KIND {:?}", g.kinds);
            for row in &g.rows {
                println!("ROW {:?}", row);
            }
            for n in &g.notes {
                println!("NOTE {n:?}");
            }
        }
        Err(e) => println!("ERR {e:#}"),
    }
}

/// Developer aid: `R22_RULES=<pdf> R22_PAGE=2 R22_Y=530 cargo test --test r22_pdf_cells rules -- --nocapture`.
#[test]
fn rules_when_asked() {
    let (Ok(f), Ok(p), Ok(y)) = (std::env::var("R22_RULES"), std::env::var("R22_PAGE"), std::env::var("R22_Y")) else { return };
    let page: usize = p.parse().unwrap();
    let y: f64 = y.parse().unwrap();
    let rules = micro_parquet::pdf_publications::extract_pdf_rules(&std::fs::read(&f).unwrap());
    let mut xs: Vec<f64> = rules.iter().filter(|r| r.page == page && r.is_vertical() && r.y0.min(r.y1) <= y && r.y0.max(r.y1) >= y).map(|r| r.x0).collect();
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("V at y={y}: {xs:?}");
}

use micro_parquet::pdf_publications::{extract_pdf_rules, scan_pdf_publication, PdfTableRecipe};
use micro_parquet::pdf_table_maker::*;

const WEEKLY: &str = "tests/fixtures/pdf/22 november 2026.pdf";

/// A table marked on a page as the editor marks it: the app's suggestion, read where it was drawn.
fn marked(f: &str, b: &[PdfTextBox], page: usize, top_left: (f64, f64), bottom_right: (f64, f64), with_lines: bool) -> (PdfTableRecipe, TableGrid) {
    let rules = if with_lines { extract_pdf_rules(&std::fs::read(f).unwrap()) } else { Vec::new() };
    let area = MarkedArea::from_corners(page, top_left, bottom_right);
    let mut r = blank_recipe();
    r.publication = "Weekly indicators".into();
    r.table_name = format!("Table at {}", top_left.1);
    r.id = recipe_id(&r.publication, &r.table_name);
    let (h, d) = with_page_rules(&rules, || suggest(b, &area, r.row_tolerance, &r.rules.missing_tokens));
    r.box_table = Some(BoxTable::new(area, h, d, TableShape::AsIs));
    r.anchors = pick_anchors(b, &area, r.row_tolerance).expect("anchors");
    let (g, _) = with_page_rules(&rules, || read_table(&r, b, Mode::Make)).expect("reads");
    (r, g)
}

fn cells(g: &TableGrid, row: usize) -> Vec<&str> {
    g.rows[row].iter().map(String::as_str).collect()
}

#[test]
fn r22_a_heading_over_two_columns_heads_both_and_a_value_across_them_goes_under_the_first() {
    let b = boxes(WEEKLY);
    // Item 1-3 of the weekly indicators: each date is printed over two columns (BPM5 and BPM6 reserves); the rows
    // below print one value in a cell across both. pdftotext -layout, 22 November 2026 page 1.
    let (_, g) = marked(WEEKLY, &b, 1, (30.0, 545.0), (685.0, 506.0), true);
    assert_eq!(
        g.headings[1..],
        [
            "19 November 2025 \u{00B7} 1",
            "19 November 2025 \u{00B7} 2",
            "30 June 2026 \u{00B7} 1",
            "30 June 2026 \u{00B7} 2",
            "29 October 2026 \u{00B7} 1",
            "29 October 2026 \u{00B7} 2",
            "19 November 2026 \u{00B7} 1",
            "19 November 2026 \u{00B7} 2"
        ]
    );
    assert_eq!(cells(&g, 0)[1..3], ["31.13", "26.42 (BPM6)"]);
    assert_eq!(cells(&g, 1)[1..], ["122.55", "", "122.85", "", "123.99", "", "124.75", ""], "the exchange rate under the first column of each date");
    assert_eq!(cells(&g, 2)[1..3], ["9.91", ""]);
    let notes = check_cells(&g);
    assert!(notes.iter().any(|n| n.row == 1 && n.col == 1 && n.why.contains("across the 2 columns")), "{notes:?}");
    assert!(notes.iter().any(|n| n.row == 0 && n.col == 2 && n.why.contains("words after it")), "{notes:?}");
    assert!(notes.iter().any(|n| n.row == 0 && n.col == 5 && n.why.contains("run together")), "the PDF's own \"36.3275.\": {notes:?}");
}

#[test]
fn r22_a_merged_heading_is_joined_with_the_heading_under_each_column() {
    let b = boxes(WEEKLY);
    // Item 13 (page 2): "Percentage change" is drawn over three columns, two of them under "July-September, FY27
    // over July-September, FY26", each with Opening or Settlement under it.
    let (_, g) = marked(WEEKLY, &b, 2, (28.0, 545.0), (685.0, 425.0), true);
    assert_eq!(g.headings[2], "July-September, FY26 \u{00B7} Opening");
    assert_eq!(g.headings[5], "July-September, FY27 \u{00B7} Settlement");
    assert_eq!(g.headings[6], "Percentage change \u{00B7} July-September, FY27 over July-September, FY26 \u{00B7} Opening");
    assert_eq!(g.headings[8], "Percentage change \u{00B7} FY26 Settlement");
    // pdftotext -layout, 22 November 2026 page 2: Consumer Goods 1.605 1.342 1.932 1.616 20.35 20.45 -6.92.
    assert_eq!(cells(&g, 0)[1..], ["a) Consumer Goods", "1.605", "1.342", "1.932", "1.616", "20.35", "20.45", "-6.92"]);
    // Without the PDF's lines the place of the text decides, and the names are the same here.
    let (_, g2) = marked(WEEKLY, &b, 2, (28.0, 545.0), (685.0, 425.0), false);
    assert_eq!(g2.headings[2], "July-September, FY26 \u{00B7} Opening");
    let (_, g3) = marked(WEEKLY, &b, 1, (30.0, 545.0), (685.0, 506.0), false);
    assert_eq!(g3.headings[1..3], ["19 November 2025 \u{00B7} 1", "19 November 2025 \u{00B7} 2"]);
}

#[test]
fn r22_rows_are_found_by_their_baselines_and_marks_stay_with_their_text() {
    let b = boxes(WEEKLY);
    // Items 11-12: the item numbers are printed between rows, and the heading cells are centred at different heights.
    let (_, g) = marked(WEEKLY, &b, 1, (28.0, 280.0), (685.0, 215.0), true);
    assert_eq!(g.rows.len(), 6, "{:?}", g.rows);
    assert_eq!(g.headings[5], "Percentage change \u{00B7} Sep'26 over Sep'25");
    assert_eq!(g.headings[8], "Percentage change \u{00B7} June'26 over June'25", "a heading printed lower than the others is still a heading");
    // pdftotext -layout: b) Credit to the Other Public Sector 47517.30 43290.00 47134.30 -0.81 8.88 -2.00 -10.72.
    let other = g.rows.iter().find(|r| r[1].contains("Other Public")).expect("row");
    assert_eq!(other[2..], ["47517.30", "43290.00", "47134.30", "-0.81", "8.88", "-2.00", "-10.72"], "the numbers stay on their row");
    assert!(check_cells(&g).is_empty(), "{:?}", check_cells(&g));
    // Item 10: a raised "P" after a heading is part of it, not a line of its own.
    let (_, g10) = marked(WEEKLY, &b, 1, (28.0, 315.0), (685.0, 280.0), true);
    assert_eq!(g10.rows.len(), 2, "{:?}", g10.rows);
    assert!(g10.headings.iter().filter(|h| h.ends_with('P')).count() >= 3, "{:?}", g10.headings);
    let glued = glue_superscripts(&b);
    assert!(glued.len() < b.len());
    assert!(!glued.iter().any(|x| x.page == 1 && x.text == "P"), "every raised P on page 1 is joined to its text");
}

#[test]
fn r22_the_check_names_the_cells_that_look_wrong() {
    let row = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let g = TableGrid {
        page: 1,
        area: MarkedArea::from_corners(1, (0.0, 0.0), (1.0, 1.0)),
        heading_y: vec![],
        headings: row(&["Item", "Jan", "Feb", "Mar"]),
        kinds: vec![ColumnKind::Text, ColumnKind::Text, ColumnKind::Text, ColumnKind::Number],
        rows: vec![
            row(&["Deposits", "1.50", "2.25", "3"]),
            row(&["Loans", "17.57 5.00", "#VALUE!", "4"]),
            row(&["Advances", "", "", ""]),
            row(&["", "2.00", "3.00", "5"]),
            row(&["Bills", "August, 2026", "-", "6"]),
        ],
        row_y: vec![],
        row_page: vec![],
        printed: vec![],
        extra: 0,
        row_bottom: vec![],
        left_out: vec![],
        notes: vec![],
        head_cells: vec![],
    };
    let n = check_cells(&g);
    let at = |r: usize, c: usize| n.iter().find(|x| x.row == r && x.col == c).map(|x| x.why.as_str()).unwrap_or("");
    assert!(at(1, 1).contains("two numbers"), "{n:?}");
    assert!(at(1, 2).contains("spreadsheet error"), "{n:?}");
    assert!(at(3, 1).contains("no row name"), "{n:?}");
    assert!(at(4, 1).contains("words in a column of numbers"), "{n:?}");
    assert_eq!(at(4, 2), "", "a dash is an empty value");
    assert_eq!(at(0, 1), "");
}

#[test]
fn r22_a_recipe_saved_before_keeps_its_rules() {
    let b = boxes("tests/fixtures/pdf/08.wair_Aug2026.pdf");
    let bottom = (b.iter().find(|x| x.page == 1 && x.text.contains("All Banks")).unwrap().y + b.iter().find(|x| x.page == 1 && x.text.contains("Source:")).unwrap().y) / 2.0;
    let area = MarkedArea::from_corners(1, (30.0, 950.0), (560.0, bottom));
    let mut r = blank_recipe();
    r.publication = "Weighted Average Interest Rates".into();
    r.table_name = "WAIR by bank".into();
    r.id = recipe_id(&r.publication, &r.table_name);
    r.box_table = Some(BoxTable::new(area, 5, vec![], TableShape::AsIs));
    // A recipe file written before R22 has no "cell_rules": it reads as it was made.
    let mut json = serde_json::to_value(&r).unwrap();
    json["box_table"].as_object_mut().unwrap().remove("cell_rules");
    let old: PdfTableRecipe = serde_json::from_value(json).unwrap();
    assert_eq!(old.box_table.as_ref().unwrap().cell_rules, 0);
    assert_eq!(r.box_table.as_ref().unwrap().cell_rules, CELL_RULES, "a new table is read with the new rules");
    let (h, d) = suggest(&b, &area, 4.5, &[]);
    let mut old = old;
    let bt = old.box_table.as_mut().unwrap();
    bt.dividers = d;
    bt.header_lines = 5;
    let (g, _) = read_table(&old, &b, Mode::Make).expect("reads");
    assert_eq!(g.headings[3], "WAIR for Deposits Overall (3)", "the names it was saved with");
    assert_eq!(h, 4);
}

#[test]
fn r22_a_row_change_is_found_by_its_words_when_the_row_moves() {
    let tb = |x: f64, y: f64, t: &str| PdfTextBox { page: 1, x, y, text: t.into(), w: t.len() as f64 * 3.0, size: 6.0 };
    let issue = |note_y: f64| {
        vec![
            tb(40.0, 700.0, "Bank name"),
            tb(200.0, 700.0, "Amount"),
            tb(40.0, 690.0, "Sonali Bank"),
            tb(200.0, 690.0, "1,234.50"),
            tb(40.0, 680.0, "Janata Bank"),
            tb(200.0, 680.0, "2,000.00"),
            tb(40.0, note_y, "Note: provisional"),
            tb(40.0, 640.0, "Agrani Bank"),
            tb(200.0, 640.0, "3,000.00"),
        ]
    };
    let b = issue(670.0);
    let area = MarkedArea::from_corners(1, (30.0, 706.0), (300.0, 636.0));
    let mut r = blank_recipe();
    r.publication = "P".into();
    r.table_name = "T".into();
    r.id = recipe_id(&r.publication, &r.table_name);
    let (h, d) = suggest(&b, &area, r.row_tolerance, &[]);
    let mut bt = BoxTable::new(area, h, d, TableShape::AsIs);
    bt.row_edits = vec![row_edit_at(&b, 1, 670.0, RowEditKind::Skip, 0)];
    r.box_table = Some(bt);
    r.anchors = vec!["Bank name".into()];
    let (g, made) = read_table(&r, &b, Mode::Make).expect("reads");
    assert_eq!(g.rows.len(), 3);
    let mut saved = r.clone();
    saved.box_table = Some(made);
    // Next issue: one more bank, so the note is printed 10 pt lower; the change still finds it by its words.
    let mut later = issue(660.0);
    later.push(tb(40.0, 670.0, "Rupali Bank"));
    later.push(tb(200.0, 670.0, "500.00"));
    let g2 = read_recipe(&saved, &later).expect("later issue");
    assert!(g2.rows.iter().all(|r| !r[0].contains("Note")), "{:?}", g2.rows);
    assert_eq!(g2.rows.len(), 4, "{:?}", g2.rows);
}

/// The owner's 25 October 2026 issue (not committed; project folder `pivotry/r21/`): `R21_OCT_PDF=<path>`. Recipes
/// made on the 22 November issue read it with its own numbers (pdftotext -layout, 25 October 2026), and one made
/// on 25 October refuses the 22 November issue where that issue prints two numbers run together.
#[test]
fn r22_recipes_made_on_one_issue_read_the_owners_25_october_issue() {
    let Ok(f) = std::env::var("R21_OCT_PDF") else { return };
    let save = |file: &str, tables: &[(usize, (f64, f64), (f64, f64))], dir: &std::path::Path| {
        let b = boxes(file);
        let rules = extract_pdf_rules(&std::fs::read(file).unwrap());
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        let mut set = Vec::new();
        for (page, tl, br) in tables {
            let (r, _) = marked(file, &b, *page, *tl, *br, true);
            set.push((with_page_rules(&rules, || finalize(&r, &b)).expect("finalize"), None));
        }
        save_recipe_set(dir, &set, &[]).expect("saved");
        set.into_iter().map(|(r, _)| r.id).collect::<Vec<_>>()
    };
    let dir = std::env::temp_dir().join(format!("r22_set_{}", std::process::id()));
    let ids = save(WEEKLY, &[(1, (28.0, 280.0), (685.0, 215.0)), (2, (28.0, 545.0), (685.0, 425.0))], &dir);
    let scan = scan_pdf_publication(std::path::Path::new(&f), &[dir.clone()]).expect("scan");
    let m = scan.matched();
    let grid = |id: &str| m.iter().find(|(r, _)| r.id == id).and_then(|(_, res)| res.grid.clone()).unwrap_or_else(|| panic!("{id} read"));
    let money = grid(&ids[0]);
    assert_eq!(money.headings[5], "Percentage change \u{00B7} August'26 over August'25", "this issue's own periods");
    let other = money.rows.iter().find(|r| r[1].contains("Other Public")).expect("row");
    assert_eq!(other[2..], ["48525.20", "43290.00", "44629.50", "-8.03", "3.09", "0.08", "-10.72"]);
    let lc = grid(&ids[1]);
    assert_eq!(lc.rows.last().unwrap()[1..], ["Total", "11.822", "11.257", "13.940", "12.466", "17.92", "10.74", "0.09"]);

    // Made on 25 October: the reserves with their merged dates, then tried on 22 November.
    let dir2 = std::env::temp_dir().join(format!("r22_set2_{}", std::process::id()));
    let ids2 = save(&f, &[(1, (30.0, 545.0), (685.0, 506.0))], &dir2);
    let own = scan_pdf_publication(std::path::Path::new(&f), &[dir2.clone()]).expect("scan");
    let fx = own.matched().iter().find(|(r, _)| r.id == ids2[0]).and_then(|(_, res)| res.grid.clone()).expect("reads its own issue");
    assert_eq!(fx.headings[1], "19 October 2025 \u{00B7} 1");
    assert_eq!(fx.rows[0][1..3], ["32.10", "26.34 (BPM6)"]);
    assert_eq!(fx.rows[1][1..3], ["121.87", ""]);
    let nov = scan_pdf_publication(std::path::Path::new(WEEKLY), &[dir2.clone()]).expect("scan");
    assert!(nov.matched().iter().all(|(r, _)| r.id != ids2[0]), "22 November prints \"36.3275.\" where a number belongs: refused, not read");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}
