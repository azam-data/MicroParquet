//! Rows and cells of a printed table, from the positions of the text on a PDF page.

use crate::pdf_publications::PdfTextBox;

#[derive(Debug, Clone)]
pub struct Cell {
    pub text: String,
    pub x0: f64,
    pub x1: f64,
    pub y: f64,
}

impl Cell {
    pub fn mid(&self) -> f64 {
        (self.x0 + self.x1) / 2.0
    }
}

#[derive(Debug, Clone)]
pub struct Row {
    pub y: f64,
    pub cells: Vec<Cell>,
}

/// What a cell of numbers holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Num {
    Value(f64),
    /// A percentage in brackets under its value.
    Bracket(f64),
    /// A dash, N/A or dots: no figure.
    Blank,
}

/// Reads a whole cell as a number. `None`: it is words.
pub fn number(text: &str) -> Option<Num> {
    let t = text.trim().replace(['\u{2212}', '\u{2013}', '\u{2014}'], "-");
    // A small raised R or P printed right behind a figure.
    let t = t.trim_end_matches(['\u{1D3F}', '\u{1D3E}']).to_string();
    if t.is_empty() {
        return None;
    }
    if t.chars().all(|c| c == '-' || c == '.' || c == '\u{2026}') || matches!(t.to_uppercase().as_str(), "N/A" | "NA" | "N A" | "N.A" | "N.A.") {
        return Some(Num::Blank);
    }
    let (inner, bracket) = match t.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        Some(i) => (i, true),
        None => (t.as_str(), false),
    };
    let s: String = inner.trim().trim_end_matches('%').trim_start_matches('+').chars().filter(|c| *c != ',').collect();
    // "36.3275.": a full stop left behind the figure.
    let s = match s.strip_suffix('.') {
        Some(t) if t.contains('.') => t.to_string(),
        _ => s,
    };
    let digits = s.strip_prefix('-').unwrap_or(&s);
    if digits.is_empty() || !digits.starts_with(|c: char| c.is_ascii_digit()) || !digits.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let v: f64 = s.parse().ok()?;
    Some(if bracket { Num::Bracket(v) } else { Num::Value(v) })
}

/// The rows of a page between two heights, top first. Text within `tol` points of a row's first piece is on that row.
pub fn rows(boxes: &[PdfTextBox], page: usize, top: f64, bottom: f64, tol: f64) -> Vec<Row> {
    let mut cells: Vec<Cell> = boxes
        .iter()
        .filter(|b| b.page == page && b.y <= top && b.y >= bottom && !b.text.trim().is_empty())
        .flat_map(split_numbers)
        .collect();
    cells.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.x0.total_cmp(&b.x0)));
    let mut out: Vec<Row> = Vec::new();
    for c in cells {
        match out.last_mut() {
            Some(r) if r.y - c.y <= tol => r.cells.push(c),
            _ => out.push(Row { y: c.y, cells: vec![c] }),
        }
    }
    for r in &mut out {
        r.cells.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    }
    out
}

/// "11.50 7.50" printed as one piece of text is two cells, and so are headings that run together ("R September July-September").
fn split_numbers(b: &PdfTextBox) -> Vec<Cell> {
    let whole = || vec![Cell { text: b.text.trim().to_string(), x0: b.x, x1: b.x + b.w, y: b.y }];
    let words: Vec<&str> = b.text.split_whitespace().collect();
    if words.len() < 2 || !(words.iter().all(|w| number(w).is_some()) || words.iter().all(|w| is_month_or_mark(w))) {
        return whole();
    }
    let total = b.text.chars().count().max(1) as f64;
    let mut out = Vec::new();
    let mut at = 0usize;
    for w in words {
        let Some(byte) = b.text[at..].find(w).map(|i| i + at) else { return whole() };
        let s = b.text[..byte].chars().count() as f64;
        let n = w.chars().count() as f64;
        out.push(Cell { text: w.to_string(), x0: b.x + b.w * s / total, x1: b.x + b.w * (s + n) / total, y: b.y });
        at = byte + w.len();
    }
    out
}

fn is_month_or_mark(w: &str) -> bool {
    matches!(w, "R" | "P") || (w.len() > 2 && w.split('-').all(|m| super::period::month_number(m).is_some()))
}

/// Only the letters and digits, in lower case: how labels are compared, so spaces and quotes that change do not matter.
pub fn plain(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The page and height of the first line whose text starts with `title`, from page `from` on.
pub fn find_line(boxes: &[PdfTextBox], title: &str, from: usize, tol: f64) -> Option<(usize, f64)> {
    let want = plain(title);
    let last = boxes.iter().map(|b| b.page).max()?;
    (from..=last).find_map(|p| {
        rows(boxes, p, f64::MAX, f64::MIN, tol).into_iter().find_map(|r| {
            let text: String = r.cells.iter().map(|c| plain(&c.text)).collect();
            text.contains(&want).then_some((p, r.y))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_words() {
        assert_eq!(number("1,202,621.9"), Some(Num::Value(1202621.9)));
        assert_eq!(number("(+8.51)"), Some(Num::Bracket(8.51)));
        assert_eq!(number("(-114.04)"), Some(Num::Bracket(-114.04)));
        assert_eq!(number("---"), Some(Num::Blank));
        assert_eq!(number("36.3275."), Some(Num::Value(36.3275)));
        assert_eq!(number("N/A"), Some(Num::Blank));
        assert_eq!(number("11176.654.269"), None);
        assert_eq!(number("#VALUE!"), None);
        assert_eq!(number("FY27"), None);
        assert_eq!(number("6=3-2"), None);
    }

    #[test]
    fn two_numbers_printed_together_are_two_cells() {
        let b = PdfTextBox { page: 1, x: 475.0, y: 10.0, text: "11.50 7.50".into(), w: 46.0, size: 8.0 };
        let c = split_numbers(&b);
        assert_eq!(c.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["11.50", "7.50"]);
        assert!(c[0].mid() < 490.0 && c[1].mid() > 505.0);
    }
}
