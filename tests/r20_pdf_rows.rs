//! R20: the rows of a marked PDF table can be changed like its columns: a row read as two is joined, two read as one are split,
//! a note line inside the box is left out. The changes are saved with the recipe, follow the box on a later issue, and refuse
//! the table when the line they were made on is gone or reads differently.

use micro_parquet::pdf_publications::PdfTextBox;
use micro_parquet::pdf_table_maker::*;

fn tb(page: usize, x: f64, y: f64, text: &str) -> PdfTextBox {
    PdfTextBox { page, x, y, text: text.to_string(), w: text.len() as f64 * 4.0, size: 7.0 }
}

/// A small table: a heading line, then Sonali / Janata / a name over two lines with its numbers on the second / a note.
/// `dy` moves the whole table down the page (a later issue).
fn page(dy: f64, note: &str) -> Vec<PdfTextBox> {
    let y = |v: f64| v - dy;
    vec![
        tb(1, 40.0, y(700.0), "Bank"),
        tb(1, 200.0, y(700.0), "Deposit"),
        tb(1, 300.0, y(700.0), "Advance"),
        tb(1, 40.0, y(680.0), "Sonali Bank"),
        tb(1, 200.0, y(680.0), "1,234.50"),
        tb(1, 300.0, y(680.0), "987.25"),
        tb(1, 40.0, y(668.0), "Janata Bank"),
        tb(1, 200.0, y(668.0), "2,000.00"),
        tb(1, 300.0, y(668.0), "1,500.00"),
        tb(1, 40.0, y(656.0), "Bangladesh Development"),
        tb(1, 40.0, y(646.0), "Bank Limited"),
        tb(1, 200.0, y(646.0), "300.00"),
        tb(1, 300.0, y(646.0), "250.00"),
        tb(1, 40.0, y(630.0), note),
    ]
}

fn recipe(b: &[PdfTextBox]) -> micro_parquet::pdf_publications::PdfTableRecipe {
    let area = MarkedArea::from_corners(1, (30.0, 710.0), (400.0, 625.0));
    let mut r = blank_recipe();
    let (h, d) = suggest(b, &area, r.row_tolerance, &r.rules.missing_tokens);
    r.table_name = "Deposits by bank".into();
    r.publication = "Test publication".into();
    r.anchors = vec!["Deposit".into(), "Advance".into()];
    r.id = recipe_id(&r.publication, &r.table_name);
    r.box_table = Some(BoxTable::new(area, h, d, TableShape::AsIs));
    r
}

fn with_edits(mut r: micro_parquet::pdf_publications::PdfTableRecipe, b: &[PdfTextBox], edits: &[(RowEditKind, f64)]) -> micro_parquet::pdf_publications::PdfTableRecipe {
    if let Some(bt) = r.box_table.as_mut() {
        for (k, y) in edits {
            bt.row_edits.push(row_edit_at(b, 1, *y, *k, 0));
        }
    }
    r
}

#[test]
fn r20_rows_are_read_numbered_and_a_wrapped_name_is_two_rows_until_joined() {
    let b = page(0.0, "Note: provisional");
    let r = recipe(&b);
    let (g, _) = read_table(&r, &b, Mode::Make).expect("reads");
    // the name over two lines is two rows, and the note is a row of its own
    assert_eq!(g.rows.len(), 5, "{:?}", g.rows);
    assert_eq!(g.row_bottom.len(), g.rows.len(), "each row has its lowest line, for the page picture");
    // joining "Bank Limited" to the row above gives one bank with its numbers; leaving the note out drops it
    let r2 = with_edits(r, &b, &[(RowEditKind::Join, 646.0), (RowEditKind::Skip, 630.0)]);
    let (g2, _) = read_table(&r2, &b, Mode::Make).expect("reads");
    assert_eq!(g2.rows.len(), 3, "{:?}", g2.rows);
    assert_eq!(g2.rows[2][0], "Bangladesh Development Bank Limited");
    assert_eq!(g2.rows[2][1], "300.00");
    assert_eq!(g2.left_out, vec![(1, 630.0, 630.0)], "the note is shown as left out");
    let df = grid_to_df(&g2, &[]).expect("data tab");
    assert_eq!(df.height(), 3);
}

#[test]
fn r20_two_lines_read_as_one_row_are_split_and_the_split_can_be_joined_back() {
    let b = page(0.0, "Note: provisional");
    // a coarse row gap reads Sonali and Janata (12 pt apart) as one row
    let mut r = recipe(&b);
    r.row_tolerance = 13.0;
    // R22: lines of one column (a name above a name) are never read as one row any more; a recipe saved before R22
    // still can be, and its Split change still works.
    if let Some(bt) = r.box_table.as_mut() {
        bt.cell_rules = 0;
    }
    let (g, _) = read_table(&r, &b, Mode::Make).expect("reads");
    assert!(g.rows.iter().any(|row| row[0].contains("Sonali") && row[0].contains("Janata")), "{:?}", g.rows);
    let r2 = with_edits(r.clone(), &b, &[(RowEditKind::Split, 668.0)]);
    let (g2, _) = read_table(&r2, &b, Mode::Make).expect("reads");
    let sonali = g2.rows.iter().find(|row| row[0].contains("Sonali")).expect("Sonali");
    assert!(!sonali[0].contains("Janata"), "{:?}", g2.rows);
    assert_eq!(sonali[1], "1,234.50");
}

#[test]
fn r20_row_changes_are_saved_follow_the_box_and_refuse_a_changed_line() {
    let b = page(0.0, "Note: provisional");
    let r = with_edits(recipe(&b), &b, &[(RowEditKind::Join, 646.0), (RowEditKind::Skip, 630.0)]);
    let saved = finalize(&r, &b).expect("finalizes");
    // the recipe written to disk and read back keeps the changes
    let json = serde_json::to_string(&saved).expect("json");
    let back: micro_parquet::pdf_publications::PdfTableRecipe = serde_json::from_str(&json).expect("reads back");
    assert_eq!(back.box_table.as_ref().map(|b| b.row_edits.len()), Some(2));
    // a later issue, 40 pt lower on the page: the changes move with the box
    let later = page(40.0, "Note: provisional");
    let g = read_recipe(&back, &later).expect("later issue");
    assert_eq!(g.rows.len(), 3, "{:?}", g.rows);
    assert_eq!(g.rows[2][0], "Bangladesh Development Bank Limited");
    // the line that was left out now says something else: refused, never silently dropped
    let changed = page(40.0, "Revised figures");
    let e = read_recipe(&back, &changed).expect_err("refused").to_string();
    assert!(e.contains("Layout changed") && e.contains("Revised figures"), "{e}");
}

#[test]
fn r20_an_old_recipe_without_row_changes_still_loads() {
    let b = page(0.0, "Note: provisional");
    let r = recipe(&b);
    let mut v = serde_json::to_value(&r).expect("json");
    v["box_table"].as_object_mut().expect("box").remove("row_edits");
    let back: micro_parquet::pdf_publications::PdfTableRecipe = serde_json::from_value(v).expect("an R16 recipe loads");
    assert!(back.box_table.expect("box").row_edits.is_empty());
}
