//! A table whose headings and rows are printed on several heights (Bangladesh Bank's bank-wise remittance since December 2026: "01-05," /
//! "December," / "2026", and a long bank name that pushes its figures up and down). The pieces are put on one line each, so that the
//! recipe reads them as it reads the older layout. Nothing is guessed: when a piece does not fit, the page is left as it is, and the
//! recipe refuses it with its own message.

use crate::pdf_publications::{columns_from_headings, estimate_text_width, is_day_range, is_month_word, strip_serial, AutoColumns, ColumnBand, PdfTableRecipe, PdfTextBox};

/// Figures of a column end within this many points of each other.
const SAME_EDGE: f64 = 4.0;
/// The figures of one row, and the lines of its name, are within this many points.
const ROW_SPREAD: f64 = 13.0;
const NAME_REACH: f64 = 6.7;
/// How far above the first figures the headings start.
const HEADINGS: f64 = 40.0;

fn figure(b: &PdfTextBox) -> bool {
    b.text.contains('.') && b.text.trim().replace(',', "").parse::<f64>().is_ok()
}

fn heading_word(w: &str) -> bool {
    let w = w.trim_end_matches(',');
    is_month_word(w) || is_day_range(w) || (w.len() == 4 && w.starts_with("20") && w.chars().all(|c| c.is_ascii_digit()))
}

/// The recipe's columns on `page`, and the boxes to read them from when they had to be put straight first: when the headings are on
/// several lines, the first line alone does not name every column.
pub(crate) fn columns(recipe: &PdfTableRecipe, auto: &AutoColumns, page: usize, boxes: &[PdfTextBox]) -> anyhow::Result<(Vec<ColumnBand>, Option<Vec<PdfTextBox>>)> {
    let of = |boxes: &[PdfTextBox]| columns_from_headings(recipe, auto, page, &boxes.iter().filter(|b| b.page == page).collect::<Vec<_>>());
    let as_printed = of(boxes);
    if let Some((flat, n)) = straighten(recipe, auto, page, boxes).filter(|(_, n)| as_printed.as_ref().map_or(true, |c| c.len() <= *n)) {
        let better = of(&flat)?;
        if better.len() == n + 1 {
            return Ok((better, Some(flat)));
        }
    }
    Ok((as_printed?, None))
}

/// The boxes of `page` with each heading in one piece and each row on one height, and how many columns of figures
/// there are; `None` when the page is not such a table.
pub(crate) fn straighten(recipe: &PdfTableRecipe, auto: &AutoColumns, page: usize, boxes: &[PdfTextBox]) -> Option<(Vec<PdfTextBox>, usize)> {
    let stops = |b: &PdfTextBox| recipe.stop_keywords.iter().any(|k| b.text.to_lowercase().contains(&k.to_lowercase()));
    let end = boxes.iter().filter(|b| b.page == page && stops(b)).map(|b| b.y).fold(f64::MIN, f64::max);
    let (on, mut out): (Vec<PdfTextBox>, Vec<PdfTextBox>) = boxes.iter().cloned().partition(|b| b.page == page && b.y > end);
    let (figures, words): (Vec<PdfTextBox>, Vec<PdfTextBox>) = on.into_iter().partition(figure);
    let first = figures.iter().map(|b| b.y).fold(f64::MIN, f64::max);
    let left = figures.iter().map(|b| b.x).fold(f64::MAX, f64::min) - SAME_EDGE;

    // the columns of figures, by where they end
    let mut cols: Vec<(f64, Vec<PdfTextBox>)> = Vec::new();
    for b in figures {
        let edge = b.x + b.w;
        match cols.iter_mut().find(|(e, _)| (*e - edge).abs() <= SAME_EDGE) {
            Some((_, v)) => v.push(b),
            None => cols.push((edge, vec![b])),
        }
    }
    cols.sort_by(|a, b| a.0.total_cmp(&b.0));
    cols.iter_mut().for_each(|(_, v)| v.sort_by(|a, b| b.y.total_cmp(&a.y)));
    let rows = cols.first()?.1.len();
    if !(auto.min_value_cols..=auto.max_value_cols).contains(&cols.len()) || cols.iter().any(|(_, v)| v.len() != rows) {
        return None;
    }

    // the headings: the pieces over each column, top first
    let (mut over, mut rest): (Vec<PdfTextBox>, Vec<PdfTextBox>) =
        words.into_iter().partition(|b| b.y > first + SAME_EDGE && b.y < first + HEADINGS && b.x >= left - 30.0);
    if !over.iter().all(|b| b.text.split_whitespace().all(heading_word)) {
        return None;
    }
    over.sort_by(|a, b| b.y.total_cmp(&a.y));
    let mut taken = 0;
    for (edge, v) in &cols {
        let pieces: Vec<&PdfTextBox> = over.iter().filter(|b| *edge >= b.x && *edge <= b.x + b.w + 30.0).collect();
        let text = pieces.iter().map(|b| b.text.trim()).collect::<Vec<_>>().join(" ");
        if !text.split_whitespace().any(|w| is_month_word(w)) {
            return None;
        }
        taken += pieces.len();
        let widest = v.iter().map(|b| b.w).fold(0.0, f64::max);
        out.push(PdfTextBox { x: edge - (widest + estimate_text_width(&text, 7.0)) / 2.0, y: first + HEADINGS / 2.0, w: 0.0, text, ..(*pieces.first()?).clone() });
    }
    // (a piece over two columns, or over none, is not understood)
    if taken != over.len() {
        return None;
    }

    // the rows: figures and name on one height
    for i in 0..rows {
        let row: Vec<&PdfTextBox> = cols.iter().filter_map(|(_, v)| v.get(i)).collect();
        let hi = row.iter().map(|b| b.y).fold(f64::MIN, f64::max);
        let lo = row.iter().map(|b| b.y).fold(f64::MAX, f64::min);
        if hi - lo > ROW_SPREAD {
            return None;
        }
        let (mut name, others): (Vec<PdfTextBox>, Vec<PdfTextBox>) = rest.into_iter().partition(|b| b.x < left && b.y <= hi + NAME_REACH && b.y >= lo - NAME_REACH);
        rest = others;
        name.retain(|b| !strip_serial(&b.text).is_empty());
        name.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.x.total_cmp(&b.x)));
        let y = (hi + lo) / 2.0;
        let text = name.iter().map(|b| b.text.trim()).collect::<Vec<_>>().join(" ");
        out.push(PdfTextBox { y, text, ..name.first()?.clone() });
        out.extend(row.into_iter().map(|b| PdfTextBox { y, ..b.clone() }));
    }
    out.extend(rest);
    Some((out, cols.len()))
}
