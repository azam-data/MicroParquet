//! R16b: making a PDF recipe in the app. The user marks a table on a page (a box round it), the app
//! suggests its heading lines and column dividers, the user corrects them, and the table is read
//! "as it is" (the PDF's own rows and columns) or in long format (one row per number). Saved as a
//! recipe (`PdfTableRecipe::box_table`), the same marking reads later issues: the page is found by
//! anchor words picked from the page, the box moves up or down with its first heading line, and
//! anything that does not read the way it did when the recipe was made refuses the table.

use std::collections::BTreeMap;

use anyhow::{bail, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};

use crate::pdf_publications::{
    anchor_pages, estimate_text_width, first_anchor_page, is_month_word, join_wrapped_label_rows, last_year_in, normalize_pdf_text,
    parse_cell_value, strip_serial, ColumnBand, PdfTableRecipe, PdfTextBox, RecipeRunResult, SubtotalHandling, TableRegion,
    TidyObservation,
};

/// A box on a page, in PDF points (bottom-up y).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MarkedArea {
    pub page: usize,
    pub x_min: f64,
    pub x_max: f64,
    pub y_bottom: f64,
    pub y_top: f64,
}

/// Height above the baseline taken as the middle of a line of text (points).
const MID_LINE_PT: f64 = 3.0;
/// The smallest gap between columns that the suggestion turns into a divider (points).
const MIN_GAP_PT: f64 = 2.0;
/// R20: the words of one printed line share its baseline to within this (points); a row change names one line.
const EDIT_LINE_PT: f64 = 1.0;
/// How far a number may run over a divider before the table is refused (points; widths are estimates).
const STRADDLE_SLACK_PT: f64 = 2.5;

impl MarkedArea {
    /// A box from two corners in any order.
    pub fn from_corners(page: usize, a: (f64, f64), b: (f64, f64)) -> Self {
        MarkedArea { page, x_min: a.0.min(b.0), x_max: a.0.max(b.0), y_bottom: a.1.min(b.1), y_top: a.1.max(b.1) }
    }

    /// Does the box hold this text (its middle)?
    pub fn holds(&self, b: &PdfTextBox) -> bool {
        let cx = b.x + b.w * 0.5;
        let cy = b.y + MID_LINE_PT;
        b.page == self.page && cx >= self.x_min && cx <= self.x_max && cy >= self.y_bottom && cy <= self.y_top
    }

    fn shifted(&self, page: usize, dy: f64) -> Self {
        MarkedArea { page, y_bottom: self.y_bottom + dy, y_top: self.y_top + dy, ..*self }
    }
}

/// How the table lands in the data tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TableShape {
    /// The PDF's rows and columns, its headings as column names.
    #[default]
    AsIs,
    /// One row per number: indicator, breakdown, period, value, unit, status, publication, issue, page.
    Long,
    /// S2: only the values picked from the table (`BoxTable::picks`), one row each, in the long format's columns.
    Picks,
}

/// S2: one value picked from a marked table: the number in one cell, named by a row name and a column name printed
/// elsewhere in the table (the row name in the first column, the column name in the third heading line, the value in
/// the fifth column). Each issue finds the row again by its name and reads the column name afresh, so the period follows
/// the issue ("September, 2026" becomes "October, 2026").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CellPick {
    /// The name the value is imported under (empty: the row name as printed).
    #[serde(default)]
    pub name: String,
    /// The column that holds the row name.
    pub row_col: usize,
    /// The row name's words that stay the same from issue to issue: the row is found by them.
    pub row_text: String,
    /// Which of the rows with these words holds the value (0: the first), and how many there were when the pick was made.
    /// A later issue with a different number of them is refused.
    #[serde(default)]
    pub row_nth: usize,
    #[serde(default = "one")]
    pub row_count: usize,
    /// The column that holds the value.
    pub value_col: usize,
    /// R16c "Columns follow the headings": the words of the value column's heading that stay the same, by which the
    /// column is found in each issue (its place is used otherwise).
    #[serde(default)]
    pub value_heading: String,
    /// Where the column name is printed: its heading line (0: the top one) and column.
    pub head_line: usize,
    pub head_col: usize,
    /// The row name and column name when the pick was made (shown in the editor).
    #[serde(default)]
    pub row_printed: String,
    #[serde(default)]
    pub head_printed: String,
}

fn one() -> usize {
    1
}

/// What a column holds (found when the recipe is made; a later issue must read the same way).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColumnKind {
    Text,
    Number,
}

/// R20: what a change to the rows does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowEditKind {
    /// The printed line starts a row of its own (it had been read with the line above).
    Split,
    /// The row that starts on the printed line belongs to the row above it.
    Join,
    /// The row that starts on the printed line is left out of the table (a note, a repeated heading).
    Skip,
}

/// R20: a change the user made to the rows the app read, at one printed line. The line is found again by its place in the box
/// (it moves with the box on a later issue) and must read the same words, or the table is refused.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RowEdit {
    pub kind: RowEditKind,
    /// The line's baseline on the page the recipe was made from (points, bottom-up).
    pub y: f64,
    /// 0: the box on the first page; 1: the rest of the table on the next page.
    #[serde(default)]
    pub part: usize,
    /// The line's words that do not change from issue to issue (empty: a line of numbers only).
    #[serde(default)]
    pub text: String,
}

/// A table marked by hand (saved in the recipe).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoxTable {
    /// The box as marked on the page the recipe was made from.
    pub area: MarkedArea,
    /// How many lines at the top of the box are headings.
    pub header_lines: usize,
    /// Column dividers, left to right (x in points, inside the box).
    pub dividers: Vec<f64>,
    #[serde(default)]
    pub shape: TableShape,
    /// The words of the top heading line that do not change from issue to issue (no numbers or
    /// months). A later issue finds the table by this line: the box moves up or down with it.
    #[serde(default)]
    pub start_text: String,
    /// The distance from the box's top down to its start line, when the recipe was made (points).
    #[serde(default)]
    pub start_gap: f64,
    /// The same for the first line below the box ("Source: ..."): a later issue's table ends there.
    /// Empty: the box keeps its height, and a row of numbers right below it refuses the table.
    #[serde(default)]
    pub stop_text: String,
    /// What each column held when the recipe was made.
    #[serde(default)]
    pub kinds: Vec<ColumnKind>,
    /// The headings when the recipe was made (shown in the editor; each issue reads its own).
    #[serde(default)]
    pub headings: Vec<String>,
    /// R16c: the user's own column names, by column (empty: the printed heading). With
    /// `follow_headings` only the text columns on the left can be renamed.
    #[serde(default)]
    pub names: Vec<String>,
    /// R16c: the columns of numbers follow the headings: each issue's heading lines and column
    /// lines are found afresh (a report with 5 week columns on the 21st and 7 at the month end).
    /// The text columns on the left must read as they did; anything else refuses the table.
    #[serde(default)]
    pub follow_headings: bool,
    /// R16c: the table goes on to the next page; this is the box round its rest there.
    #[serde(default)]
    pub next_area: Option<MarkedArea>,
    /// R16c: read every page that holds the anchor words (one month per page), as one table with a
    /// Page column (and a Period column from the title when it names one).
    #[serde(default)]
    pub every_page: bool,
    /// R16c: the stable words of the title line above the box that names the period (every page).
    #[serde(default)]
    pub title_text: String,
    /// R20: the user's changes to the rows (split, joined or left out), in the order they were made.
    #[serde(default)]
    pub row_edits: Vec<RowEdit>,
    /// R22: the rules the table is read with. 0 (recipes saved before R22): as they were made. 1: superscripts stay
    /// with their text, rows are found by their baselines, numbers go to the column of their right edge, and a heading
    /// printed over several columns names each of them.
    #[serde(default)]
    pub cell_rules: u32,
    /// S2: the values picked from the table (with `TableShape::Picks`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<CellPick>,
}

impl BoxTable {
    /// A box with the app's suggestion and nothing else set.
    pub fn new(area: MarkedArea, header_lines: usize, dividers: Vec<f64>, shape: TableShape) -> Self {
        BoxTable {
            area,
            header_lines,
            dividers,
            shape,
            start_text: String::new(),
            start_gap: 0.0,
            stop_text: String::new(),
            kinds: Vec::new(),
            headings: Vec::new(),
            names: Vec::new(),
            follow_headings: false,
            next_area: None,
            every_page: false,
            title_text: String::new(),
            row_edits: Vec::new(),
            cell_rules: CELL_RULES,
            picks: Vec::new(),
        }
    }
}

/// A table read from the page: its headings and rows of text, as printed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableGrid {
    pub page: usize,
    /// The box the table was read from on this issue.
    pub area: MarkedArea,
    /// The y of each heading line (for the page picture).
    pub heading_y: Vec<f64>,
    pub headings: Vec<String>,
    pub kinds: Vec<ColumnKind>,
    pub rows: Vec<Vec<String>>,
    pub row_y: Vec<f64>,
    /// R16c: the page of each row (a table over two pages, or every page).
    #[serde(default)]
    pub row_page: Vec<usize>,
    /// R16c: the headings as printed, before the user's names (the editor shows them).
    #[serde(default)]
    pub printed: Vec<String>,
    /// R16c: how many columns on the left were added by the app (Page, Period) for every page.
    #[serde(default)]
    pub extra: usize,
    /// R20: the y of the lowest line of each row (the page picture draws each row's band from `row_y` down to it).
    #[serde(default)]
    pub row_bottom: Vec<f64>,
    /// R20: the rows the user left out: (page, top line y, lowest line y).
    #[serde(default)]
    pub left_out: Vec<(usize, f64, f64)>,
    /// R22: what reading the table noticed about single cells (a value printed across merged columns).
    #[serde(default)]
    pub notes: Vec<CellNote>,
    /// S2: the heading lines one by one: the text each line prints over each column (`[line][column]`; a heading printed
    /// over several columns is in each of them). Picked values take their column name from here.
    #[serde(default)]
    pub head_cells: Vec<Vec<String>>,
}

/// R22: the rules a new table is read with (see `BoxTable::cell_rules`).
pub const CELL_RULES: u32 = 1;

/// R22: a cell the check after reading points at: row and column of `TableGrid::rows`, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CellNote {
    pub row: usize,
    pub col: usize,
    pub why: String,
}

fn sort_rows(mut v: Vec<&PdfTextBox>, tol: f64) -> Vec<Vec<&PdfTextBox>> {
    v.sort_by(|a, b| b.y.partial_cmp(&a.y).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal)));
    let mut rows: Vec<Vec<&PdfTextBox>> = Vec::new();
    for b in v {
        if let Some(last) = rows.last_mut() {
            if (last[0].y - b.y).abs() <= tol {
                last.push(b);
                continue;
            }
        }
        rows.push(vec![b]);
    }
    for r in rows.iter_mut() {
        r.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    }
    rows
}

/// The lines of text inside a box, top to bottom.
pub fn lines_in<'a>(boxes: &'a [PdfTextBox], area: &MarkedArea, tol: f64) -> Vec<Vec<&'a PdfTextBox>> {
    sort_rows(boxes.iter().filter(|b| area.holds(b) && !b.text.trim().is_empty()).collect(), tol)
}

/// R22: lines this close (points, baseline to baseline) are always one line, whatever is printed in them.
const SAME_BASELINE_PT: f64 = 1.2;
/// R22: a superscript is printed at most this share of the size of the text it marks.
const SUPERSCRIPT_SIZE: f64 = 0.8;
/// R22: how far after the end of the text it marks a superscript may start (points).
const SUPERSCRIPT_GAP_PT: f64 = 2.0;

/// R22: a mark printed small and raised ("P", "R", "#", "*"): at most two characters, no digits.
fn is_mark(b: &PdfTextBox, size_ref: f64) -> bool {
    let t = b.text.trim();
    !t.is_empty() && t.chars().count() <= 2 && !t.chars().any(|c| c.is_ascii_digit()) && b.size > 0.0 && b.size < size_ref * SUPERSCRIPT_SIZE
}

/// R22: superscripts joined to the text they mark ("August, 2026" and a raised "P" read "August, 2026P"), so a
/// mark printed a little above its line is not read as a line (or a row) of its own. A mark is joined to the
/// larger text whose end it follows on the same page, raised above that text's baseline but below its top.
pub fn glue_superscripts(boxes: &[PdfTextBox]) -> Vec<PdfTextBox> {
    let mut out: Vec<PdfTextBox> = boxes.to_vec();
    let mut gone = vec![false; out.len()];
    for i in 0..boxes.len() {
        let m = &boxes[i];
        let host = (0..boxes.len())
            .filter(|&j| j != i && !gone[j])
            .filter(|&j| {
                let h = &boxes[j];
                let end = h.x + h.w;
                h.page == m.page
                    && h.w > 0.0
                    && is_mark(m, h.size)
                    && m.y > h.y + 0.3
                    && m.y < h.y + h.size.max(1.0) * 0.9
                    && m.x >= end - 1.0
                    && m.x <= end + SUPERSCRIPT_GAP_PT
            })
            .min_by(|&a, &b| {
                let da = (m.x - (boxes[a].x + boxes[a].w)).abs() + (m.y - boxes[a].y).abs();
                let db = (m.x - (boxes[b].x + boxes[b].w)).abs() + (m.y - boxes[b].y).abs();
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            });
        if let Some(j) = host {
            let mark = m.text.trim().to_string();
            let h = &mut out[j];
            h.text = format!("{}{}", h.text.trim_end(), mark);
            h.w = (m.x + m.w - h.x).max(h.w);
            gone[i] = true;
        }
    }
    out.into_iter().zip(gone).filter(|(_, g)| !g).map(|(b, _)| b).collect()
}

/// R22: an item number printed in a column of its own: "11.", "4", "12)", "iv.".
fn is_item_number(t: &str) -> bool {
    let t = t.trim().trim_end_matches(['.', ')']);
    !t.is_empty() && t.len() <= 4 && (t.chars().all(|c| c.is_ascii_digit()) || t.chars().all(|c| matches!(c, 'i' | 'v' | 'x')))
}

fn overlaps_x(a: &[&PdfTextBox], b: &[&PdfTextBox]) -> bool {
    a.iter().any(|p| b.iter().any(|q| p.x < q.x + text_w(q) - 0.5 && q.x < p.x + text_w(p) - 0.5))
}

/// R22: the lines of text, top to bottom, found by their baselines. Text on (nearly) one baseline is one line.
/// Lines whose baselines are within `tol` are one line too, unless they hold text above text (two rows of one
/// column). A label printed alone between two rows (an item number centred on its rows) goes with the row
/// below it, and a small mark goes with the line nearest it.
fn group_lines(v: Vec<&PdfTextBox>, tol: f64) -> Vec<Vec<&PdfTextBox>> {
    let mut sizes: Vec<f64> = v.iter().map(|b| b.size).filter(|s| *s > 0.0).collect();
    sizes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let size_ref = sizes.get(sizes.len() / 2).copied().unwrap_or(0.0);
    let (marks, mut main): (Vec<&PdfTextBox>, Vec<&PdfTextBox>) = v.into_iter().partition(|b| size_ref > 0.0 && is_mark(b, size_ref));
    main.sort_by(|a, b| b.y.partial_cmp(&a.y).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal)));
    // Text on one baseline.
    let mut runs: Vec<Vec<&PdfTextBox>> = Vec::new();
    for b in main {
        match runs.last_mut() {
            Some(r) if r.last().is_some_and(|l| l.y - b.y <= SAME_BASELINE_PT) => r.push(b),
            _ => runs.push(vec![b]),
        }
    }
    let low = |r: &[&PdfTextBox]| r.iter().map(|b| b.y).fold(f64::MAX, f64::min);
    let high = |r: &[&PdfTextBox]| r.iter().map(|b| b.y).fold(f64::MIN, f64::max);
    let mut lines: Vec<Vec<&PdfTextBox>> = Vec::new();
    let mut joins_next = false;
    for (i, run) in runs.iter().enumerate() {
        let run = run.clone();
        // An item number alone ("11.", "4") goes with the line below it when that one is near and beside it. (A
        // name wrapped round its numbers is left to the rule that joins wrapped names.)
        let goes_below = run.len() == 1
            && is_item_number(&run[0].text)
            && runs.get(i + 1).is_some_and(|nx| high(&run) - high(nx) <= tol * 2.0 && !overlaps_x(&run, nx))
            && lines.last().map_or(true, |l| low(l) - high(&run) > tol * 0.5 || overlaps_x(l, &run));
        let near = |l: &Vec<&PdfTextBox>| (joins_next || low(l) - high(&run) <= tol) && !overlaps_x(l, &run);
        match lines.last_mut() {
            Some(l) if (joins_next || !goes_below) && near(l) => l.extend(run),
            _ => lines.push(run),
        }
        joins_next = goes_below;
    }
    for m in marks {
        // The line just below a raised mark, else the nearest.
        let k = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| m.y >= low(l) - 0.5 && m.y - high(l) <= tol)
            .min_by(|a, b| (m.y - high(a.1)).abs().partial_cmp(&(m.y - high(b.1)).abs()).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(k, _)| k)
            .or_else(|| {
                lines
                    .iter()
                    .enumerate()
                    .min_by(|a, b| (m.y - high(a.1)).abs().partial_cmp(&(m.y - high(b.1)).abs()).unwrap_or(std::cmp::Ordering::Equal))
                    .map(|(k, _)| k)
            });
        match k {
            Some(k) => lines[k].push(m),
            None => lines.push(vec![m]),
        }
    }
    for l in lines.iter_mut() {
        l.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    }
    lines
}

/// The lines of some text: by the rules of R22 (`cells`) or as before.
fn rows_of(v: Vec<&PdfTextBox>, tol: f64, cells: bool) -> Vec<Vec<&PdfTextBox>> {
    if cells {
        group_lines(v, tol)
    } else {
        sort_rows(v, tol)
    }
}

/// The lines of text inside a box, top to bottom, by the rules the table is read with (`BoxTable::cell_rules`).
pub fn lines_in_with<'a>(boxes: &'a [PdfTextBox], area: &MarkedArea, tol: f64, cell_rules: u32) -> Vec<Vec<&'a PdfTextBox>> {
    rows_of(boxes.iter().filter(|b| area.holds(b) && !b.text.trim().is_empty()).collect(), tol, cell_rules >= 1)
}

fn page_lines_with(boxes: &[PdfTextBox], page: usize, tol: f64, cells: bool) -> Vec<Vec<&PdfTextBox>> {
    rows_of(boxes.iter().filter(|b| b.page == page && !b.text.trim().is_empty()).collect(), tol, cells)
}

/// A number as a table prints one ("1,234.5", "-0.25", "(3.1)"); not a bare small integer or a year.
fn is_data_number(text: &str) -> bool {
    let t = text.trim();
    let digits = t.chars().filter(|c| c.is_ascii_digit()).count();
    if digits == 0 || parse_cell_value(t, &[]).is_err() {
        return false;
    }
    let is_year = digits == 4 && t.len() == 4 && (t.starts_with("19") || t.starts_with("20"));
    (t.contains('.') || t.contains(',') || digits >= 3) && !is_year
}

/// R22: a number, or a number with words after it ("26.34 (BPM6)").
fn leads_with_number(text: &str) -> bool {
    is_data_number(text) || text.split_whitespace().next().is_some_and(is_data_number)
}

fn is_missing(text: &str, missing: &[String]) -> bool {
    let t = text.trim();
    !t.is_empty() && missing.iter().any(|m| !m.is_empty() && m.eq_ignore_ascii_case(t))
}

/// How many lines at the top of a box are headings: the lines before the first line of numbers.
fn header_count(lines: &[Vec<&PdfTextBox>], missing: &[String], r22: bool) -> usize {
    lines
        .iter()
        .position(|l| {
            // R22: a number with a note after it ("26.34 (BPM6)") is data too.
            let data = l.iter().filter(|b| is_data_number(&b.text) || is_missing(&b.text, missing) || (r22 && leads_with_number(&b.text))).count();
            data >= 1 && data * 2 >= l.len().saturating_sub(1).max(1)
        })
        .unwrap_or(lines.len().min(1))
}

fn text_w(b: &PdfTextBox) -> f64 {
    if b.w > 0.0 {
        b.w
    } else {
        estimate_text_width(&b.text, 7.0)
    }
}

/// Column lines: the middle of each vertical gap that no line of the body crosses (5 % may). A
/// line that would leave a column with nothing in it is left out.
fn gap_dividers(body: &[Vec<&PdfTextBox>], x_min: f64, x_max: f64) -> Vec<f64> {
    if body.is_empty() || x_max - x_min < 2.0 {
        return Vec::new();
    }
    let x0 = x_min.floor();
    let bins = ((x_max - x0).ceil() as usize).max(1);
    let mut cover = vec![0usize; bins];
    for l in body {
        let mut seen = vec![false; bins];
        for b in l {
            let w = text_w(b);
            let a = ((b.x - 0.5 - x0).max(0.0)) as usize;
            let z = (((b.x + w + 0.5) - x0).max(0.0).ceil() as usize).min(bins);
            for s in seen.iter_mut().take(z).skip(a) {
                *s = true;
            }
        }
        for (c, s) in cover.iter_mut().zip(seen) {
            *c += usize::from(s);
        }
    }
    let allowed = body.len() / 20;
    let free: Vec<bool> = cover.iter().map(|&c| c <= allowed).collect();
    let mut dividers = Vec::new();
    let first_covered = free.iter().position(|f| !f).unwrap_or(bins);
    let last_covered = free.iter().rposition(|f| !f).unwrap_or(0);
    let mut i = first_covered;
    while i < last_covered {
        if free[i] {
            let start = i;
            while i < last_covered && free[i] {
                i += 1;
            }
            if (i - start) as f64 >= MIN_GAP_PT {
                dividers.push(x0 + (start + i) as f64 / 2.0);
            }
        } else {
            i += 1;
        }
    }
    // R16c: a line that leaves a column empty (a gap split in two by a few crossing lines) is dropped.
    let area = MarkedArea { page: 0, x_min, x_max, y_bottom: 0.0, y_top: 0.0 };
    loop {
        let bs = bands(&area, &dividers);
        let mut filled = vec![false; bs.len()];
        for b in body.iter().flatten() {
            filled[column_of(b, &bs)] = true;
        }
        match filled.iter().position(|f| !f) {
            Some(empty) if !dividers.is_empty() => {
                // The line on the empty column's right, or (for the last column) its left.
                let k = empty.min(dividers.len() - 1);
                dividers.remove(k);
            }
            _ => break,
        }
    }
    dividers
}

/// The app's first guess for a box: how many heading lines it starts with, and where the columns
/// are split (the middle of each vertical gap that no line of the table's body crosses).
pub fn suggest(boxes: &[PdfTextBox], area: &MarkedArea, tol: f64, missing: &[String]) -> (usize, Vec<f64>) {
    // R22: a new table is read with the rules of R22.
    let glued = glue_superscripts(boxes);
    let lines = lines_in_with(&glued, area, tol, CELL_RULES);
    let header = header_count(&lines, missing, true);
    let body = &lines[header.min(lines.len())..];
    (header, gap_dividers(body, area.x_min, area.x_max))
}

/// The column bands of a box split by its dividers.
pub fn bands(area: &MarkedArea, dividers: &[f64]) -> Vec<(f64, f64)> {
    let mut edges = vec![area.x_min];
    let mut d: Vec<f64> = dividers.iter().copied().filter(|x| *x > area.x_min && *x < area.x_max).collect();
    d.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    edges.extend(d);
    edges.push(area.x_max);
    edges.windows(2).map(|w| (w[0], w[1])).collect()
}

thread_local! {
    /// R22: the ruled lines of the file being read (see `with_page_rules`).
    static PAGE_RULES: std::cell::RefCell<Vec<crate::pdf_publications::PdfRule>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// R22: reads tables inside `f` with the file's ruled lines: a heading or a number printed in a cell that the PDF
/// draws across several columns heads (or belongs to) each of them. Without lines the text's own positions decide.
pub fn with_page_rules<R>(rules: &[crate::pdf_publications::PdfRule], f: impl FnOnce() -> R) -> R {
    let before = PAGE_RULES.with(|r| std::mem::replace(&mut *r.borrow_mut(), rules.to_vec()));
    let out = f();
    PAGE_RULES.with(|r| *r.borrow_mut() = before);
    out
}

/// R22: the vertical lines of the pages a table is read from.
fn vertical_rules(pages: &[usize]) -> Vec<crate::pdf_publications::PdfRule> {
    PAGE_RULES.with(|r| r.borrow().iter().filter(|x| x.is_vertical() && pages.contains(&x.page)).copied().collect())
}

/// R22: the cell the PDF draws round a piece of text: the nearest vertical lines left and right of it that cross
/// its line. None when the page draws no such lines.
fn ruled_cell(verts: &[crate::pdf_publications::PdfRule], b: &PdfTextBox) -> Option<(f64, f64)> {
    let y = b.y + b.size.max(4.0) * 0.35;
    let crossing = verts.iter().filter(|r| r.page == b.page && r.y0.min(r.y1) <= y && r.y0.max(r.y1) >= y).map(|r| r.x0);
    let (x0, x1) = (b.x, b.x + text_w(b));
    let left = crossing.clone().filter(|x| *x <= x0 + 1.0).fold(f64::MIN, f64::max);
    let right = crossing.filter(|x| *x >= x1 - 1.0).fold(f64::MAX, f64::min);
    (left > f64::MIN && right < f64::MAX && right > left).then_some((left, right))
}

/// R22: the columns whose printed numbers (or, when empty, whose band) sit inside a ruled cell.
fn columns_in_cell(cell: (f64, f64), bands: &[(f64, f64)], extent: &[Option<(f64, f64)>]) -> Vec<usize> {
    (0..bands.len())
        .filter(|&c| {
            // A column with nothing printed in it is not counted.
            extent.get(c).copied().flatten().is_some_and(|(a, z)| {
                let mid = (a + z) * 0.5;
                mid > cell.0 && mid < cell.1 && c < bands.len()
            })
        })
        .collect()
}

/// R22: the column a point lies in.
fn column_at(x: f64, bands: &[(f64, f64)]) -> usize {
    bands.iter().position(|(_, z)| x < *z).unwrap_or(bands.len().saturating_sub(1))
}

/// R22: right edges this close line up (points); a number centred this close (twice) under a merged heading is
/// printed across its columns.
const MERGED_EDGE_PT: f64 = 1.0;

fn column_of(b: &PdfTextBox, bands: &[(f64, f64)]) -> usize {
    let cx = b.x + b.w * 0.5;
    bands.iter().position(|(a, z)| cx < *z || (cx - *a).abs() < f64::EPSILON).unwrap_or(bands.len().saturating_sub(1))
}

/// The words of a line that stay the same from issue to issue: the longest run with no digits and
/// no month names (nor ranges of months).
pub fn stable_words(text: &str) -> String {
    let norm = normalize_pdf_text(text);
    let mut best: Vec<&str> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    for w in norm.split_whitespace() {
        // R21: a range of months ("July-October,", "Jul/Sep") changes from issue to issue too.
        let period = is_month_word(w) || w.split(['-', '/', '\u{2013}']).any(|p| is_month_word(p.trim_matches(|c: char| !c.is_alphanumeric())));
        if w.chars().any(|c| c.is_ascii_digit()) || period {
            if cur.len() > best.len() {
                best = std::mem::take(&mut cur);
            }
            cur.clear();
        } else {
            cur.push(w);
        }
    }
    if cur.len() > best.len() {
        best = cur;
    }
    best.join(" ")
}

/// R21: fixed words a line can be found by: at least three letters ("P", "a)" are found everywhere).
fn distinctive(words: &str) -> bool {
    words.chars().filter(|c| c.is_alphabetic()).count() >= 3
}

fn line_text(l: &[&PdfTextBox]) -> String {
    l.iter().map(|b| b.text.trim()).collect::<Vec<_>>().join(" ")
}

/// The height of a line: its first piece's baseline; R22: its highest baseline (a line found by baselines has
/// pieces at slightly different heights, and the leftmost need not be the highest).
fn line_y(l: &[&PdfTextBox], r22: bool) -> f64 {
    if r22 {
        l.iter().map(|b| b.y).fold(f64::MIN, f64::max)
    } else {
        l[0].y
    }
}

/// The text of the line on `page` that holds `needle` (case and spacing ignored), nearest `near_y`.
fn find_line_y(page_lines: &[Vec<&PdfTextBox>], needle: &str, near_y: f64, below: Option<f64>, r22: bool) -> Option<f64> {
    let needle = normalize_pdf_text(needle).to_lowercase();
    page_lines
        .iter()
        .filter(|l| below.map_or(true, |y| line_y(l, r22) < y))
        .filter(|l| normalize_pdf_text(&line_text(l)).to_lowercase().contains(&needle))
        .map(|l| line_y(l, r22))
        .min_by(|a, b| (a - near_y).abs().partial_cmp(&(b - near_y).abs()).unwrap_or(std::cmp::Ordering::Equal))
}

/// Anchor words that pick out `page`: stable words from the lines above the box (titles first),
/// then from its headings, added until the first page holding all of them is this page.
pub fn pick_anchors(boxes: &[PdfTextBox], area: &MarkedArea, tol: f64) -> Result<Vec<String>> {
    pick_anchors_for(boxes, area, tol, false)
}

/// `pick_anchors`; with `every` (the table is on every page that has them) the words need not
/// pick out this page alone: the nearest title words this page has are enough.
pub fn pick_anchors_for(boxes: &[PdfTextBox], area: &MarkedArea, tol: f64, every: bool) -> Result<Vec<String>> {
    let page_lines = sort_rows(boxes.iter().filter(|b| b.page == area.page).collect(), tol);
    let mut cands: Vec<String> = Vec::new();
    // Nearest the table first: its own title before the page's letterhead.
    let above = page_lines.iter().rev().filter(|l| l[0].y + MID_LINE_PT > area.y_top);
    let inside = page_lines.iter().filter(|l| l[0].y + MID_LINE_PT <= area.y_top && l[0].y + MID_LINE_PT >= area.y_bottom).take(4);
    for l in above.chain(inside) {
        for b in l.iter() {
            let s = stable_words(&b.text);
            if s.split_whitespace().count() >= 2 && s.len() >= 8 && !cands.iter().any(|c| c.eq_ignore_ascii_case(&s)) {
                cands.push(s);
            }
        }
    }
    if cands.is_empty() {
        bail!("No title or heading words were found on page {} to recognise it by. Type anchor words that appear on this page in every issue.", area.page);
    }
    if every {
        let probe = PdfTableRecipe { anchors: vec![cands[0].clone()], ..blank_recipe() };
        if anchor_pages(&probe, boxes).contains(&area.page) {
            return Ok(probe.anchors);
        }
    }
    let mut chosen: Vec<String> = Vec::new();
    for c in cands {
        chosen.push(c);
        let probe = PdfTableRecipe { anchors: chosen.clone(), ..blank_recipe() };
        if chosen.len() >= 2 && first_anchor_page(&probe, boxes) == Some(area.page) {
            return Ok(chosen);
        }
        if chosen.len() == 1 && first_anchor_page(&probe, boxes) == Some(area.page) && chosen[0].split_whitespace().count() >= 4 {
            return Ok(chosen);
        }
    }
    let probe = PdfTableRecipe { anchors: chosen.clone(), ..blank_recipe() };
    if first_anchor_page(&probe, boxes) == Some(area.page) {
        return Ok(chosen);
    }
    bail!(
        "The title and heading words of page {} also appear on an earlier page, so a recipe could not tell them apart. Type anchor words that only this page has.",
        area.page
    )
}

/// The title words that hold the issue's year: the nearest line above the box with a year in it.
pub fn title_year_needle(boxes: &[PdfTextBox], area: &MarkedArea, tol: f64) -> Option<String> {
    let page_lines = sort_rows(boxes.iter().filter(|b| b.page == area.page).collect(), tol);
    page_lines
        .iter()
        .rev()
        .filter(|l| l[0].y + MID_LINE_PT > area.y_top)
        .flat_map(|l| l.iter())
        .filter(|b| last_year_in(&b.text).is_some())
        .map(|b| stable_words(&b.text))
        .find(|s| s.split_whitespace().count() >= 2)
}

/// A recipe with nothing in it (for building one in the editor).
pub fn blank_recipe() -> PdfTableRecipe {
    PdfTableRecipe {
        id: String::new(),
        publication: String::new(),
        table_name: String::new(),
        unit: String::new(),
        anchors: Vec::new(),
        columns: Vec::new(),
        row_tolerance: 4.5,
        y_bounds: None,
        default_indicator: String::new(),
        min_populated_value_cols: 1,
        stop_keywords: Vec::new(),
        required_header_tokens: Vec::new(),
        start_keywords: Vec::new(),
        auto_columns: None,
        rules: serde_json::from_str("{}").unwrap_or_default(),
        box_table: None,
        sentences: Vec::new(),
    }
}

/// Is this a recipe being made (the box is read where it was drawn) or one tried on an issue?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Make,
    Match,
}

fn dedupe(mut names: Vec<String>) -> Vec<String> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for n in names.iter_mut() {
        let k = n.to_lowercase();
        let c = seen.entry(k).or_insert(0);
        *c += 1;
        if *c > 1 {
            *n = format!("{n} ({c})");
        }
    }
    names
}

fn is_plain_number(raw: &str, missing: &[String]) -> bool {
    matches!(parse_cell_value(raw, missing), Ok((_, None)))
}

/// The lines of one page, top to bottom.
fn page_lines_of(boxes: &[PdfTextBox], page: usize, tol: f64) -> Vec<Vec<&PdfTextBox>> {
    sort_rows(boxes.iter().filter(|b| b.page == page && !b.text.trim().is_empty()).collect(), tol)
}

/// Refuses the table when a row of numbers sits right below the box (the table grew).
fn refuse_rows_below(page_lines: &[Vec<&PdfTextBox>], area: &MarkedArea, tol: f64, name: &str) -> Result<()> {
    if let Some(next) = page_lines.iter().find(|l| l[0].y + MID_LINE_PT < area.y_bottom) {
        let inside_x = |b: &&&PdfTextBox| {
            let cx = b.x + b.w * 0.5;
            cx >= area.x_min && cx <= area.x_max
        };
        if next.iter().filter(inside_x).any(|b| is_data_number(&b.text)) && area.y_bottom - (next[0].y + MID_LINE_PT) < tol * 4.0 {
            bail!(
                "Layout changed for \"{name}\": a row of numbers (\"{}\") sits right below the table on page {}, so the table is longer than when the recipe was made",
                line_text(next),
                area.page
            );
        }
    }
    Ok(())
}

/// Group headings: a heading printed over several columns ("WAIR for Deposits" over three) heads
/// each of them. The columns are the run whose printed width is centred under the heading, as wide
/// as it at least, each with a heading of its own lower down and none on the heading's own line,
/// and all of one sort (all columns of numbers, or none).
fn group_columns(
    b: &PdfTextBox,
    line: usize,
    header: &[Vec<&PdfTextBox>],
    bands: &[(f64, f64)],
    extent: &[Option<(f64, f64)>],
    has_numbers: &[bool],
    r22: bool,
) -> Option<Vec<usize>> {
    // R22: a merged heading on the last heading line (nothing printed under it) still heads its columns.
    if line + 1 >= header.len() && !r22 {
        return None;
    }
    let ncol = bands.len();
    let own = column_of(b, bands);
    let mid = b.x + text_w(b) * 0.5;
    let w = text_w(b);
    let same_line: Vec<usize> = header[line].iter().filter(|o| !std::ptr::eq(**o, b)).map(|o| column_of(o, bands)).collect();
    let mut below = vec![false; ncol];
    for l in &header[line + 1..] {
        for o in l {
            below[column_of(o, bands)] = true;
        }
    }
    let mut best: Option<(f64, usize, usize)> = None;
    for i in 0..=own {
        for j in own..ncol {
            if j == i {
                continue;
            }
            // A group is over columns of one sort: a name column and columns of numbers are not grouped.
            if (i..=j).any(|c| (!r22 && !below[c]) || same_line.contains(&c) || extent[c].is_none() || has_numbers[c] != has_numbers[own]) {
                continue;
            }
            // R22: all of the columns have a heading of their own lower down, or none has (columns of numbers only,
            // which are then numbered).
            if r22 && !(i..=j).all(|c| below[c]) && ((i..=j).any(|c| below[c]) || !has_numbers[own]) {
                continue;
            }
            let lo = (i..=j).filter_map(|c| extent[c].map(|e| e.0)).fold(f64::MAX, f64::min);
            let hi = (i..=j).filter_map(|c| extent[c].map(|e| e.1)).fold(f64::MIN, f64::max);
            let width = hi - lo;
            let diff = ((lo + hi) * 0.5 - mid).abs();
            // R22: a merged cell's text is centred in the cell, which the column lines show better than the
            // numbers (they sit on the right of their cells); a short heading over two columns is allowed.
            let band_diff = ((bands[i].0 + bands[j].1) * 0.5 - mid).abs();
            let (least, centred) = if r22 { (0.3, diff.min(band_diff)) } else { (0.4, diff) };
            if width < w * 0.9 || w < width * least || centred > width * 0.15 {
                continue;
            }
            let score = diff + 0.1 * (width - w);
            if best.map_or(true, |(s, _, _)| score < s) {
                best = Some((score, i, j));
            }
        }
    }
    best.map(|(_, i, j)| (i..=j).collect())
}

/// Reads a marked table. In `Make` the box is read where it was drawn and the column kinds, start
/// and stop lines are found; in `Match` the page is found by the anchors, the box follows its start
/// line, and every difference from the recipe refuses the table.
pub fn read_table(recipe: &PdfTableRecipe, boxes: &[PdfTextBox], mode: Mode) -> Result<(TableGrid, BoxTable)> {
    read_table_on(recipe, boxes, mode, None)
}

/// `read_table` on a given page (`Match` only; `None` is the first page with the anchor words).
pub fn read_table_on(recipe: &PdfTableRecipe, boxes: &[PdfTextBox], mode: Mode, on_page: Option<usize>) -> Result<(TableGrid, BoxTable)> {
    let Some(bt) = &recipe.box_table else { bail!("Recipe '{}' has no marked table.", recipe.id) };
    let tol = recipe.row_tolerance;
    let rules = &recipe.rules;
    let name = if recipe.table_name.is_empty() { recipe.id.clone() } else { recipe.table_name.clone() };
    let mut out_bt = bt.clone();
    // R22: superscripts joined to their text, rows found by their baselines (recipes saved before keep their rules).
    let r22 = bt.cell_rules >= 1;
    let glued;
    let boxes: &[PdfTextBox] = if r22 {
        glued = glue_superscripts(boxes);
        &glued
    } else {
        boxes
    };
    if bt.every_page && bt.next_area.is_some() {
        bail!("\"{name}\" is marked both as going on to the next page and as repeated on every page. Choose one.");
    }

    let page = match (mode, on_page) {
        (Mode::Make, _) => bt.area.page,
        (Mode::Match, Some(p)) => p,
        (Mode::Match, None) => first_anchor_page(recipe, boxes).ok_or_else(|| {
            anyhow::anyhow!("Layout changed for \"{name}\": no page has all of its anchor words {:?}", recipe.anchors)
        })?,
    };
    let page_lines = page_lines_with(boxes, page, tol, r22);
    let verts = if r22 { vertical_rules(&[page, page + 1]) } else { Vec::new() };
    if page_lines.is_empty() {
        bail!("Page {page} has no text to read.");
    }
    let follow = bt.follow_headings && mode == Mode::Match;

    // Where the box (and the rest of the table on the next page) sits on this issue.
    let mut area = bt.area.shifted(page, 0.0);
    let mut next: Option<MarkedArea> = bt.next_area.map(|n| MarkedArea { page: page + 1, ..n });
    if mode == Mode::Make {
        if bt.area.x_max - bt.area.x_min < 4.0 || bt.area.y_top - bt.area.y_bottom < 4.0 {
            bail!("Draw a box round the table on the page.");
        }
        let lines0 = lines_in_with(boxes, &area, tol, bt.cell_rules);
        // The first line with words that stay the same from issue to issue ("June, 01-04, ..." has none).
        let start = lines0.iter().find(|l| distinctive(&stable_words(&line_text(l))));
        out_bt.start_text = start.map(|l| stable_words(&line_text(l))).unwrap_or_default();
        out_bt.start_gap = start.map_or(0.0, |l| bt.area.y_top - line_y(l, r22));
        let (stop_lines, stop_area) = match &next {
            Some(n) => (page_lines_with(boxes, n.page, tol, r22), *n),
            None => (page_lines.clone(), area),
        };
        // R21: the very next line, and only when its fixed words can be told apart from others (a
        // superscript "P" or "a)" would match lines inside the table). Without one the table keeps
        // the box's height, and a row of numbers just below it refuses the table.
        out_bt.stop_text = stop_lines
            .iter()
            .find(|l| line_y(l, r22) + MID_LINE_PT < stop_area.y_bottom)
            .map(|l| stable_words(&line_text(l)))
            .filter(|s| distinctive(s))
            .unwrap_or_default();
        out_bt.title_text = if bt.every_page { title_year_needle(boxes, &area, tol).unwrap_or_default() } else { String::new() };
        if let Some(n) = &next {
            if page_lines_with(boxes, n.page, tol, r22).is_empty() {
                bail!("Page {} has no text: draw the rest of the table on the page after the one it starts on.", n.page);
            }
        }
    } else {
        if !bt.start_text.is_empty() {
            let made_y = bt.area.y_top - bt.start_gap;
            let y = find_line_y(&page_lines, &bt.start_text, made_y, None, r22).ok_or_else(|| {
                anyhow::anyhow!("Layout changed for \"{name}\": its first heading line (\"{}\") was not found on page {page}", bt.start_text)
            })?;
            area = bt.area.shifted(page, y - made_y);
        }
        let stop_here = if bt.stop_text.is_empty() { None } else { find_line_y(&page_lines, &bt.stop_text, area.y_bottom, Some(area.y_top), r22) };
        match (next, stop_here) {
            (None, Some(stop_y)) | (Some(_), Some(stop_y)) => {
                // The table ends on this page (with a rest on the next page marked, it was short this time).
                area.y_bottom = stop_y + MID_LINE_PT + tol.min(MID_LINE_PT);
                next = None;
            }
            (None, None) if !bt.stop_text.is_empty() => bail!(
                "Layout changed for \"{name}\": the line that ends the table (\"{}\") was not found below it on page {page}",
                bt.stop_text
            ),
            (None, None) => refuse_rows_below(&page_lines, &area, tol, &name)?,
            (Some(mut n), None) => {
                refuse_rows_below(&page_lines, &area, tol, &name)?;
                let next_lines = page_lines_with(boxes, n.page, tol, r22);
                if next_lines.is_empty() {
                    bail!("Layout changed for \"{name}\": the table goes on to page {}, but that page has no text", n.page);
                }
                if bt.stop_text.is_empty() {
                    refuse_rows_below(&next_lines, &n, tol, &name)?;
                } else {
                    let stop_y = find_line_y(&next_lines, &bt.stop_text, n.y_bottom, Some(n.y_top), r22).ok_or_else(|| {
                        anyhow::anyhow!(
                            "Layout changed for \"{name}\": the line that ends the table (\"{}\") was not found on page {page} or page {}",
                            bt.stop_text,
                            n.page
                        )
                    })?;
                    n.y_bottom = stop_y + MID_LINE_PT + tol.min(MID_LINE_PT);
                }
                next = Some(n);
            }
        }
    }

    let lines1 = lines_in_with(boxes, &area, tol, bt.cell_rules);
    if lines1.is_empty() {
        bail!("The box on page {page} holds no text.");
    }
    let mut header_n = bt.header_lines.min(lines1.len());
    if follow {
        header_n = header_count(&lines1, &rules.missing_tokens, r22).min(lines1.len());
    }
    // The rest on the next page: its headings, when printed again, are not rows.
    let mut lines2 = next.as_ref().map(|n| lines_in_with(boxes, n, tol, bt.cell_rules)).unwrap_or_default();
    let st = if bt.start_text.is_empty() { out_bt.start_text.clone() } else { bt.start_text.clone() };
    if !st.is_empty() && !lines2.is_empty() {
        let needle = normalize_pdf_text(&st).to_lowercase();
        let holds = |l: &Vec<&PdfTextBox>| normalize_pdf_text(&line_text(l)).to_lowercase().contains(&needle);
        // The start line's place among the headings, and the headings below it.
        let s1 = lines1[..header_n].iter().position(|l| holds(l)).unwrap_or(0);
        if let Some(i) = lines2.iter().take(header_n + 1).position(|l| holds(l)) {
            let cut = (i + header_n.saturating_sub(s1)).min(lines2.len());
            lines2.drain(..cut);
        }
    }
    let mut body: Vec<Vec<&PdfTextBox>> = lines1[header_n..].to_vec();
    body.extend(lines2);
    let dividers = if follow { gap_dividers(&body, area.x_min, area.x_max) } else { bt.dividers.clone() };
    if follow {
        out_bt.header_lines = header_n;
        out_bt.dividers = dividers.clone();
    }
    let bands = bands(&area, &dividers);
    let ncol = bands.len();
    let header = &lines1[..header_n];

    // How wide each column is printed in the body (for group headings).
    let mut extent: Vec<Option<(f64, f64)>> = vec![None; ncol];
    for b in body.iter().flatten() {
        let c = column_of(b, &bands);
        let (lo, hi) = (b.x, b.x + text_w(b));
        extent[c] = Some(extent[c].map_or((lo, hi), |(a, z)| (a.min(lo), z.max(hi))));
    }

    let mut has_numbers = vec![false; ncol];
    for b in body.iter().flatten() {
        if is_data_number(&b.text) {
            has_numbers[column_of(b, &bands)] = true;
        }
    }

    // Headings: each line's text into its column; a box spanning several columns heads each of them.
    let mut head_parts: Vec<Vec<String>> = vec![Vec::new(); ncol];
    // R22: the part of each column's heading printed over several columns, and those groups (columns, middle, text).
    let mut group_parts: Vec<Vec<String>> = vec![Vec::new(); ncol];
    let mut groups: Vec<(Vec<usize>, f64, String)> = Vec::new();
    // R22: each column's heading parts top to bottom: (line, printed over several columns, text).
    let mut levels: Vec<Vec<(usize, bool, String)>> = vec![Vec::new(); ncol];
    for (li, l) in header.iter().enumerate() {
        for b in l.iter() {
            let (bx0, bx1) = (b.x, b.x + b.w);
            let spans: Vec<usize> = bands
                .iter()
                .enumerate()
                .filter(|(_, (a, z))| {
                    let ov = bx1.min(*z) - bx0.max(*a);
                    ov > 0.0 && ov >= 0.5 * (z - a).min(b.w.max(1.0))
                })
                .map(|(i, _)| i)
                .collect();
            // R22: the cell the PDF draws round the heading says which columns it heads.
            let ruled = ruled_cell(&verts, b).map(|cell| columns_in_cell(cell, &bands, &extent)).filter(|c| !c.is_empty());
            let targets = match ruled {
                Some(t) => t,
                None => match group_columns(b, li, header, &bands, &extent, &has_numbers, r22) {
                    Some(g) => g,
                    None if spans.len() >= 2 => spans,
                    None => vec![column_of(b, &bands)],
                },
            };
            let text = b.text.trim().to_string();
            let group = r22 && targets.len() >= 2;
            for t in &targets {
                if levels[*t].last().is_some_and(|(line, g, _)| *line == li && *g == group) {
                    if let Some(last) = levels[*t].last_mut() {
                        last.2 = format!("{} {text}", last.2);
                    }
                } else {
                    levels[*t].push((li, group, text.clone()));
                }
            }
            if group {
                let lo = targets.iter().filter_map(|c| extent[*c].map(|e| e.0)).fold(f64::MAX, f64::min);
                let hi = targets.iter().filter_map(|c| extent[*c].map(|e| e.1)).fold(f64::MIN, f64::max);
                let mid = if lo <= hi { (lo + hi) * 0.5 } else { b.x + text_w(b) * 0.5 };
                groups.push((targets.clone(), mid, normalize_pdf_text(&text)));
                for t in targets {
                    group_parts[t].push(text.clone());
                }
            } else {
                for t in targets {
                    head_parts[t].push(text.clone());
                }
            }
        }
    }
    let title_year = match &rules.year_from_title {
        Some(needle) => {
            let needle_l = normalize_pdf_text(needle).to_lowercase();
            let y = page_lines
                .iter()
                .flat_map(|l| l.iter())
                .map(|b| normalize_pdf_text(&b.text))
                .filter(|t| t.to_lowercase().contains(&needle_l))
                .find_map(|t| last_year_in(&t));
            match y {
                Some(y) => Some(y),
                None => bail!("Layout changed for \"{name}\": the title with the issue's year (\"{needle}\") was not found on page {page}"),
            }
        }
        None => None,
    };
    // S2: each heading line over each column, for a picked value's column name.
    let head_cells: Vec<Vec<String>> = (0..header.len())
        .map(|li| {
            (0..ncol)
                .map(|c| {
                    let parts: Vec<&str> = levels[c].iter().filter(|(l, _, _)| *l == li).map(|(_, _, t)| t.as_str()).collect();
                    let mut t = normalize_pdf_text(&parts.join(" "));
                    if let Some(y) = &title_year {
                        if t.split_whitespace().any(is_month_word) && last_year_in(&t).is_none() {
                            t = format!("{t} {y}");
                        }
                    }
                    t
                })
                .collect()
        })
        .collect();
    let printed: Vec<String> = head_parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            // R22: a heading over several columns, then the column's own: "Percentage change · Oct 26 over Jun 26".
            let mut h = if r22 {
                // A part printed over several columns is followed by " · ": "Percentage change · Oct 26 over Jun 26".
                let mut h = String::new();
                let mut after_group = false;
                for (_, group, text) in &levels[i] {
                    if !h.is_empty() {
                        h.push_str(if after_group { " \u{00B7} " } else { " " });
                    }
                    h.push_str(text);
                    after_group = *group;
                }
                normalize_pdf_text(&h)
            } else {
                normalize_pdf_text(&p.join(" "))
            };
            if let Some(y) = &title_year {
                if h.split_whitespace().any(is_month_word) && last_year_in(&h).is_none() {
                    h = format!("{h} {y}");
                }
            }
            if h.is_empty() {
                format!("Column {}", i + 1)
            } else {
                h
            }
        })
        .collect();
    // R22: columns under one merged heading with no heading of their own are numbered: "19 October 2025 · 1", "· 2".
    let mut printed = printed;
    if r22 {
        let mut c = 0;
        while c < ncol {
            let mut z = c + 1;
            while z < ncol && head_parts[z].is_empty() && !group_parts[z].is_empty() && printed[z].eq_ignore_ascii_case(&printed[c]) {
                z += 1;
            }
            if z - c >= 2 && head_parts[c].is_empty() && !group_parts[c].is_empty() {
                for (k, p) in printed[c..z].iter_mut().enumerate() {
                    *p = format!("{p} \u{00B7} {}", k + 1);
                }
            }
            c = z;
        }
    }
    if mode == Mode::Match && !follow {
        for (i, (h, made)) in head_parts.iter().zip(&bt.headings).enumerate() {
            let was_named = !made.starts_with("Column ");
            if was_named && h.is_empty() && group_parts[i].is_empty() {
                bail!("Layout changed for \"{name}\": column {} (\"{made}\") has no heading on page {page}", i + 1);
            }
        }
    }

    // Body rows.
    if rules.join_wrapped_labels && ncol >= 2 {
        // The name is everything left of the first column that holds numbers (a serial number
        // column goes with it).
        let first_value = (1..ncol)
            .find(|&c| body.iter().flatten().any(|b| column_of(b, &bands) == c && is_data_number(&b.text)))
            .unwrap_or(1);
        let mut cols = vec![ColumnBand { name: String::new(), x_min: f64::MIN, x_max: bands[first_value].0, unit: None }];
        cols.extend(bands[first_value..].iter().map(|(a, z)| ColumnBand { name: String::new(), x_min: *a, x_max: *z, unit: None }));
        body = join_wrapped_label_rows(body, &cols, tol * 2.5, &rules.heading_keywords);
    }
    // R20: the user's changes to the rows (split, joined, left out).
    let mut left_out: Vec<(usize, f64, f64)> = Vec::new();
    if !bt.row_edits.is_empty() {
        let dy = area.y_top - bt.area.y_top;
        let next_page = next.map(|n| n.page);
        body = apply_row_edits(body, &bt.row_edits, dy, page, next_page, &name, &mut left_out)?;
    }
    // Each row's pieces of text and the column each goes to.
    let mut placed: Vec<Vec<(usize, &PdfTextBox)>> = Vec::with_capacity(body.len());
    for l in &body {
        let mut items: Vec<(usize, &PdfTextBox)> = Vec::new();
        // A row joined from wrapped lines: each line left to right, top line first.
        let ordered: Vec<&PdfTextBox> = rows_of(l.clone(), tol, r22).into_iter().flatten().collect();
        for b in ordered {
            let number = is_data_number(&b.text);
            if number {
                if let Some(d) = bands.iter().skip(1).map(|(a, _)| *a).find(|d| b.x < d - STRADDLE_SLACK_PT && b.x + b.w > d + STRADDLE_SLACK_PT) {
                    bail!(
                        "Layout changed for \"{name}\": the number {} on page {} crosses the column divider at {:.0} pt, so the columns have moved",
                        b.text.trim(),
                        b.page,
                        d
                    );
                }
            }
            // R22: numbers line up on their right edge, so that is where a number belongs.
            let c = if r22 && number { column_at(b.x + text_w(b) - 0.5, &bands) } else { column_of(b, &bands) };
            items.push((c, b));
        }
        placed.push(items);
    }
    // R22: a number printed across the columns under a merged heading (one value where other rows have one per
    // column) goes under the first of them, and the check after reading points at it.
    let mut notes: Vec<CellNote> = Vec::new();
    let mut merged_at: Vec<(usize, usize, String)> = Vec::new(); // (body row, column, why)
    if r22 && !verts.is_empty() {
        // The PDF's lines say it: a number in a cell drawn across several columns.
        for (r, items) in placed.iter_mut().enumerate() {
            for item in items.iter_mut() {
                if !leads_with_number(&item.1.text) {
                    continue;
                }
                let Some(cell) = ruled_cell(&verts, item.1) else { continue };
                let cols = columns_in_cell(cell, &bands, &extent);
                if cols.len() >= 2 && cols.contains(&item.0) {
                    let title = groups.iter().find(|(g, _, _)| *g == cols).map(|(_, _, t)| format!("under \"{t}\"")).unwrap_or_else(|| "beside each other".to_string());
                    item.0 = cols[0];
                    merged_at.retain(|(mr, mc, _)| !(*mr == r && *mc == cols[0]));
                    merged_at.push((r, cols[0], format!("printed in one cell across the {} columns {title}; put under the first", cols.len())));
                }
            }
        }
    } else if r22 {
        for (cols, mid, title) in &groups {
            // The right edges the group's columns print their numbers at, from rows with a number in each.
            let mut edges: Vec<Vec<f64>> = vec![Vec::new(); cols.len()];
            for items in &placed {
                let inside: Vec<&(usize, &PdfTextBox)> = items.iter().filter(|(c, b)| cols.contains(c) && leads_with_number(&b.text)).collect();
                if inside.len() >= 2 {
                    for (c, b) in inside {
                        if let Some(k) = cols.iter().position(|x| x == c) {
                            edges[k].push(b.x + text_w(b));
                        }
                    }
                }
            }
            for (r, items) in placed.iter_mut().enumerate() {
                let inside: Vec<usize> = items.iter().enumerate().filter(|(_, (c, b))| cols.contains(c) && leads_with_number(&b.text)).map(|(i, _)| i).collect();
                let [i] = inside[..] else { continue };
                let (c, b) = items[i];
                let centre = b.x + text_w(b) * 0.5;
                let right = b.x + text_w(b);
                let lined_up = edges.iter().any(|e| e.iter().any(|x| (x - right).abs() <= MERGED_EDGE_PT));
                if (centre - mid).abs() <= MERGED_EDGE_PT * 2.0 && !lined_up && edges.iter().any(|e| !e.is_empty()) {
                    let first = cols[0];
                    items[i].0 = first;
                    let _ = c;
                    merged_at.push((r, first, format!("printed in one cell across the {} columns under \"{title}\"; put under the first", cols.len())));
                }
            }
        }
    }
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row_y: Vec<f64> = Vec::new();
    let mut row_bottom: Vec<f64> = Vec::new();
    let mut row_page: Vec<usize> = Vec::new();
    for (r, (l, items)) in body.iter().zip(&placed).enumerate() {
        let mut cells: Vec<Vec<&str>> = vec![Vec::new(); ncol];
        for (c, b) in items {
            let mut t = b.text.trim();
            if *c == 0 && rules.strip_serial_numbers {
                t = strip_serial(t);
            }
            if !t.is_empty() {
                cells[*c].push(t);
            }
        }
        let cells: Vec<String> = cells.into_iter().map(|v| v.join(" ")).collect();
        if cells.iter().all(|c| c.is_empty()) {
            continue;
        }
        for (_, c, why) in merged_at.iter().filter(|(mr, _, _)| *mr == r) {
            notes.push(CellNote { row: rows.len(), col: *c, why: why.clone() });
        }
        let (top, low) = row_span(l);
        row_y.push(top);
        row_bottom.push(low);
        row_page.push(l[0].page);
        rows.push(cells);
    }
    if rows.is_empty() {
        bail!("The box on page {page} has headings but no rows under them. Make the box taller or use fewer heading lines.");
    }

    // Column kinds. A column of whole numbers left of the names is a serial number (text).
    let numeric: Vec<bool> = (0..ncol)
        .map(|c| {
            let vals: Vec<&str> = rows.iter().map(|r| r[c].as_str()).filter(|s| !s.is_empty()).collect();
            let any_num = vals.iter().any(|v| !is_missing(v, &rules.missing_tokens) && is_plain_number(v, &rules.missing_tokens));
            any_num && vals.iter().all(|v| is_plain_number(v, &rules.missing_tokens))
        })
        .collect();
    let first_text = numeric.iter().position(|n| !n).unwrap_or(ncol);
    let kinds: Vec<ColumnKind> = (0..ncol)
        .map(|c| {
            let serial = c < first_text && rows.iter().all(|r| r[c].chars().all(|ch| ch.is_ascii_digit()));
            if numeric[c] && !serial {
                ColumnKind::Number
            } else {
                ColumnKind::Text
            }
        })
        .collect();
    match mode {
        Mode::Make => {
            out_bt.kinds = kinds.clone();
            out_bt.headings = printed.clone();
            if bt.follow_headings {
                check_follow_shape(&kinds, &printed, &name, page)?;
            }
        }
        Mode::Match if follow => {
            // The text columns on the left read as they did; every other column is a headed column of numbers.
            let k = bt.kinds.iter().position(|k| *k == ColumnKind::Number).unwrap_or(bt.kinds.len());
            let k_now = kinds.iter().position(|k| *k == ColumnKind::Number).unwrap_or(kinds.len());
            if k_now != k {
                bail!(
                    "Layout changed for \"{name}\": page {page} has {k_now} column(s) of text before the numbers; the recipe has {k} ({})",
                    bt.headings.iter().take(k).cloned().collect::<Vec<_>>().join(", ")
                );
            }
            for c in 0..k {
                let made = bt.headings.get(c).map(String::as_str).unwrap_or("");
                if !made.starts_with("Column ") && normalize_pdf_text(made).to_lowercase() != printed[c].to_lowercase() {
                    bail!("Layout changed for \"{name}\": text column {} is headed \"{}\" on page {page}; the recipe has \"{made}\"", c + 1, printed[c]);
                }
            }
            check_follow_shape(&kinds, &printed, &name, page)?;
            // A column of numbers outside the box would be left out without a word.
            for l in &body {
                let y = l[0].y;
                let pg = l[0].page;
                let a = if pg == area.page { area } else { next.unwrap_or(area) };
                if let Some(b) = boxes.iter().find(|b| {
                    let cx = b.x + text_w(b) * 0.5;
                    b.page == pg && (b.y - y).abs() <= tol && (cx < a.x_min || cx > a.x_max) && is_data_number(&b.text)
                }) {
                    bail!("Layout changed for \"{name}\": the number {} on page {pg} lies outside the marked box, so the table is wider than when the recipe was made", b.text.trim());
                }
            }
        }
        Mode::Match => {
            if bt.kinds.len() != ncol {
                bail!("Recipe \"{name}\" is damaged: it lists {} column kinds for {ncol} columns. Make it again.", bt.kinds.len());
            }
            for (r, row) in rows.iter().enumerate() {
                for (c, cell) in row.iter().enumerate() {
                    if cell.is_empty() {
                        continue;
                    }
                    match bt.kinds[c] {
                        ColumnKind::Number if !is_plain_number(cell, &rules.missing_tokens) => bail!(
                            "Layout changed for \"{name}\": \"{cell}\" in column \"{}\" (row {}) on page {page} is not a number",
                            printed[c],
                            r + 1
                        ),
                        ColumnKind::Text if is_data_number(cell) && c > 0 && rows.len() > 1 && is_plain_number(cell, &rules.missing_tokens) && bt.kinds.iter().filter(|k| **k == ColumnKind::Number).count() > 0 && cell.contains('.') => bail!(
                            "Layout changed for \"{name}\": the number {cell} on page {page} is in the text column \"{}\", so the columns have moved",
                            printed[c]
                        ),
                        _ => {}
                    }
                }
            }
        }
    }
    // The user's names. With columns that follow the headings only the text columns on the left
    // keep a name (the columns of numbers change from issue to issue).
    let k_text = kinds.iter().position(|k| *k == ColumnKind::Number).unwrap_or(ncol);
    let headings: Vec<String> = printed
        .iter()
        .enumerate()
        .map(|(i, h)| match bt.names.get(i).map(|n| n.trim()) {
            Some(n) if !n.is_empty() && (!bt.follow_headings || i < k_text) => n.to_string(),
            _ => h.clone(),
        })
        .collect();
    let headings = dedupe(headings);
    let heading_y = header.iter().map(|l| l[0].y).collect();
    Ok((TableGrid { page, area, heading_y, headings, kinds, rows, row_y, row_page, printed, extra: 0, row_bottom, left_out, notes, head_cells }, out_bt))
}

/// R22: a cell that holds no value but is fine: empty, dashes, or "n.a.".
fn blank_like(t: &str) -> bool {
    let t = t.trim();
    !t.chars().any(|c| c.is_alphanumeric()) || ["n.a.", "n.a", "na", "n/a", "nil"].iter().any(|m| t.eq_ignore_ascii_case(m))
}

/// R22: a spreadsheet error printed in the PDF ("#VALUE!", "#REF!", "#N/A", "#DIV/0!").
fn spreadsheet_error(t: &str) -> Option<&str> {
    t.split_whitespace().find(|w| w.starts_with('#') && w.len() >= 3 && (w.ends_with('!') || w.eq_ignore_ascii_case("#N/A")))
}

fn value_of(t: &str) -> bool {
    matches!(parse_cell_value(t, &[]), Ok((Some(_), _)))
}

/// R22: the check after reading. Cells that look wrong, with why: a value printed in one cell across several
/// columns (put under the first), a spreadsheet error, two numbers in one cell, words in a column of numbers, and a
/// row whose numbers came apart from its name. It changes nothing; the preview points at these cells, so the
/// marking (column lines, heading lines, rows) can be fixed instead of the cell.
pub fn check_cells(grid: &TableGrid) -> Vec<CellNote> {
    let mut out: Vec<CellNote> = grid.notes.clone();
    let ncol = grid.headings.len();
    // A column of numbers: read as one, or (kept as text) mostly numbers right of the names.
    let numeric: Vec<bool> = (0..ncol)
        .map(|c| {
            if grid.kinds.get(c) == Some(&ColumnKind::Number) {
                return true;
            }
            let vals: Vec<&str> = grid.rows.iter().filter_map(|r| r.get(c)).map(|v| v.trim()).filter(|v| !blank_like(v)).collect();
            let n = vals.iter().filter(|v| value_of(v) || leads_with_number(v)).count();
            c > grid.extra && n >= 1 && n * 2 >= vals.len()
        })
        .collect();
    for (r, row) in grid.rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            let t = cell.trim();
            if t.is_empty() {
                continue;
            }
            let why = if let Some(e) = spreadsheet_error(t) {
                Some(format!("the PDF prints a spreadsheet error here ({e})"))
            } else if t.split_whitespace().filter(|w| value_of(w)).count() >= 2 {
                Some(format!("two numbers in one cell (\"{t}\"): a column line is missing between them"))
            } else if t.split_whitespace().any(|w| w.chars().filter(|ch| *ch == '.').count() >= 2 && w.chars().any(|ch| ch.is_ascii_digit())) {
                Some(format!("numbers run together (\"{t}\")"))
            } else if numeric.get(c) == Some(&true) && !value_of(t) && !blank_like(t) {
                if leads_with_number(t) {
                    Some(format!("a number with words after it (\"{t}\"), so the column is kept as text"))
                } else {
                    Some(format!("words in a column of numbers (\"{t}\"): a heading line read as a row?"))
                }
            } else {
                None
            };
            if let Some(why) = why {
                out.push(CellNote { row: r, col: c, why });
            }
        }
    }
    // A row with a name and no numbers, then a row with numbers and no name: one row read as two.
    let first_num = numeric.iter().position(|n| *n).unwrap_or(ncol);
    if first_num > grid.extra && first_num < ncol {
        let has = |r: &Vec<String>, want: bool| (grid.extra..ncol).any(|c| numeric[c] == want && r.get(c).is_some_and(|v| !v.trim().is_empty()));
        for r in 1..grid.rows.len() {
            let (above, row) = (&grid.rows[r - 1], &grid.rows[r]);
            if has(above, false) && !has(above, true) && !has(row, false) && has(row, true) {
                out.push(CellNote {
                    row: r,
                    col: first_num,
                    why: "these numbers have no row name and the row above has no numbers: one row read as two? Raise \"Lines this close are one row\" or join them with the Rows tool".to_string(),
                });
            }
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|n| seen.insert((n.row, n.col)));
    out.sort_by_key(|n| (n.row, n.col));
    out
}

/// The top and lowest baselines of a row, on the page its first line is on.
fn row_span(row: &[&PdfTextBox]) -> (f64, f64) {
    let pg = row.first().map_or(0, |b| b.page);
    let ys = row.iter().filter(|b| b.page == pg).map(|b| b.y);
    let top = ys.clone().fold(f64::MIN, f64::max);
    let low = ys.fold(f64::MAX, f64::min);
    if top == f64::MIN {
        (0.0, 0.0)
    } else {
        (top, low)
    }
}

/// R20: the change at a printed line, as the editor makes it: the line's words that stay the same from issue to issue.
pub fn row_edit_at(boxes: &[PdfTextBox], page: usize, y: f64, kind: RowEditKind, part: usize) -> RowEdit {
    let line: Vec<&PdfTextBox> = boxes.iter().filter(|b| b.page == page && (b.y - y).abs() <= EDIT_LINE_PT && !b.text.trim().is_empty()).collect();
    let mut line = line;
    line.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    RowEdit { kind, y, part, text: stable_words(&line_text(&line)) }
}

/// R20: applies the user's row changes to the rows read from the box(es). Each change finds its printed line again (moved with
/// the box on a later issue) and checks its words; a line that is gone or reads differently refuses the table.
fn apply_row_edits<'a>(
    mut rows: Vec<Vec<&'a PdfTextBox>>,
    edits: &[RowEdit],
    dy: f64,
    page: usize,
    next_page: Option<usize>,
    name: &str,
    left_out: &mut Vec<(usize, f64, f64)>,
) -> Result<Vec<Vec<&'a PdfTextBox>>> {
    let near = EDIT_LINE_PT;
    for e in edits {
        let (pg, y) = match e.part {
            0 => (page, e.y + dy),
            _ => match next_page {
                Some(p) => (p, e.y),
                None => continue, // the table ended on its first page this time: nothing of it on the next one
            },
        };
        // R22: a line with words is found by its words (nearest where it was), so a row that moved up or down on a
        // later issue is still found; a line of numbers only is found by its place.
        let y = if e.text.is_empty() {
            y
        } else {
            let mut ys: Vec<f64> = rows.iter().flatten().filter(|b| b.page == pg).map(|b| b.y).collect();
            ys.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
            ys.dedup_by(|a, b| (*a - *b).abs() <= near);
            ys.into_iter()
                .filter(|ly| {
                    let mut line: Vec<&PdfTextBox> = rows.iter().flatten().filter(|b| b.page == pg && (b.y - ly).abs() <= near).copied().collect();
                    line.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
                    stable_words(&line_text(&line)) == e.text
                })
                .min_by(|a, b| (a - y).abs().partial_cmp(&(b - y).abs()).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap_or(y)
        };
        let at = |b: &&PdfTextBox| b.page == pg && (b.y - y).abs() <= near;
        let Some(r) = rows.iter().position(|row| row.iter().any(at)) else {
            let what = if e.text.is_empty() { format!("the line of numbers at {:.0} pt", y) } else { format!("\"{}\"", e.text) };
            bail!("Layout changed for \"{name}\": a row you changed ({what}) was not found on page {pg}. Take that row change back in the editor, or mark the table again.");
        };
        let mut line: Vec<&PdfTextBox> = rows[r].iter().filter(|b| at(b)).copied().collect();
        line.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        let now = stable_words(&line_text(&line));
        if !e.text.is_empty() && now != e.text {
            bail!("Layout changed for \"{name}\": the row you changed reads \"{now}\" on page {pg}; the recipe has \"{}\"", e.text);
        }
        let (top, low) = row_span(&rows[r]);
        let starts_row = rows[r].first().is_some_and(|b| b.page == pg) && (top - y).abs() <= near;
        match e.kind {
            RowEditKind::Split => {
                if !starts_row {
                    let (above, rest): (Vec<&PdfTextBox>, Vec<&PdfTextBox>) = rows[r].iter().partition(|b| b.page == pg && b.y > y + near);
                    rows[r] = above;
                    rows.insert(r + 1, rest);
                }
            }
            RowEditKind::Join => {
                if starts_row && r > 0 {
                    let moved = rows.remove(r);
                    rows[r - 1].extend(moved);
                }
            }
            RowEditKind::Skip => {
                if starts_row {
                    rows.remove(r);
                    left_out.push((pg, top, low));
                }
            }
        }
    }
    rows.retain(|r| !r.is_empty());
    Ok(rows)
}

/// Columns that follow the headings: text columns on the left, then headed columns of numbers with
/// headings that differ (two columns both headed "July" mean a heading line was cut off).
fn check_follow_shape(kinds: &[ColumnKind], printed: &[String], name: &str, page: usize) -> Result<()> {
    let k = kinds.iter().position(|k| *k == ColumnKind::Number).unwrap_or(kinds.len());
    if k == kinds.len() {
        bail!("\"{name}\" on page {page} has no column of numbers, so its columns cannot follow the headings.");
    }
    for c in k..kinds.len() {
        if kinds[c] != ColumnKind::Number {
            bail!("Layout changed for \"{name}\": column {} (\"{}\") on page {page} is not a column of numbers, though it comes after the first one", c + 1, printed[c]);
        }
        if printed[c].starts_with("Column ") {
            bail!("Layout changed for \"{name}\": column {} of numbers on page {page} has no heading", c + 1);
        }
        if printed[k..c].iter().any(|h| h.eq_ignore_ascii_case(&printed[c])) {
            bail!("Layout changed for \"{name}\": two columns on page {page} are both headed \"{}\", so a heading line was not read", printed[c]);
        }
    }
    Ok(())
}

/// Reads a saved recipe's table from an issue: on its page, or (every page) on each page that has
/// the anchor words, as one table with a Page column (and a Period column from the title).
pub fn read_recipe(recipe: &PdfTableRecipe, boxes: &[PdfTextBox]) -> Result<TableGrid> {
    let Some(bt) = &recipe.box_table else { bail!("Recipe '{}' has no marked table.", recipe.id) };
    if !bt.every_page {
        return read_table_on(recipe, boxes, Mode::Match, None).map(|(g, _)| g);
    }
    let name = if recipe.table_name.is_empty() { recipe.id.clone() } else { recipe.table_name.clone() };
    let pages = anchor_pages(recipe, boxes);
    if pages.is_empty() {
        bail!("Layout changed for \"{name}\": no page has all of its anchor words {:?}", recipe.anchors);
    }
    let mut grids = Vec::with_capacity(pages.len());
    for p in pages {
        let (g, _) = read_table_on(recipe, boxes, Mode::Match, Some(p)).map_err(|e| anyhow::anyhow!("Page {p}: {e:#}"))?;
        grids.push(g);
    }
    combine_pages(recipe, grids, boxes)
}

/// The period a page's title names: the title line (found by its stable words) without them.
fn title_period(boxes: &[PdfTextBox], page: usize, needle: &str, below_y: f64, tol: f64) -> Option<String> {
    let needle_l = normalize_pdf_text(needle).to_lowercase();
    page_lines_of(boxes, page, tol)
        .iter()
        .rev()
        .filter(|l| l[0].y > below_y)
        .map(|l| normalize_pdf_text(&line_text(l)))
        .find(|t| t.to_lowercase().contains(&needle_l))
        .map(|t| {
            let lo = t.to_lowercase();
            let at = lo.find(&needle_l).unwrap_or(0);
            let rest = format!("{} {}", &t[..at], &t[(at + needle_l.len()).min(t.len())..]);
            rest.trim().trim_matches(|c: char| c == '-' || c == ':' || c == ',' || c == '\u{2013}' || c.is_whitespace()).to_string()
        })
        .filter(|s| !s.is_empty())
}

fn combine_pages(recipe: &PdfTableRecipe, grids: Vec<TableGrid>, boxes: &[PdfTextBox]) -> Result<TableGrid> {
    let name = if recipe.table_name.is_empty() { recipe.id.clone() } else { recipe.table_name.clone() };
    let bt = recipe.box_table.as_ref().ok_or_else(|| anyhow::anyhow!("Recipe '{}' has no marked table.", recipe.id))?;
    let Some(first) = grids.first().cloned() else { bail!("\"{name}\": no page was read.") };
    let mut periods = Vec::with_capacity(grids.len());
    for g in &grids {
        if g.headings != first.headings {
            bail!(
                "Layout changed for \"{name}\": the headings on page {} differ from page {} ({} against {})",
                g.page,
                first.page,
                g.headings.join(" | "),
                first.headings.join(" | ")
            );
        }
        if bt.title_text.is_empty() {
            periods.push(None);
        } else {
            let p = title_period(boxes, g.page, &bt.title_text, g.area.y_top - MID_LINE_PT, recipe.row_tolerance).ok_or_else(|| {
                anyhow::anyhow!("Layout changed for \"{name}\": the title naming the period (\"{}\") was not found above the table on page {}", bt.title_text, g.page)
            })?;
            periods.push(Some(p));
        }
    }
    let with_period = !bt.title_text.is_empty();
    let mut headings = vec!["Page".to_string()];
    if with_period {
        headings.push("Period".to_string());
    }
    let extra = headings.len();
    headings.extend(first.headings.iter().cloned());
    let headings = dedupe(headings);
    let mut printed = headings[..extra].to_vec();
    printed.extend(first.printed.iter().cloned());
    let mut kinds = vec![ColumnKind::Text; extra];
    kinds.extend(first.kinds.iter().copied());
    let head_cells = first.head_cells.iter().map(|l| std::iter::repeat(String::new()).take(extra).chain(l.iter().cloned()).collect()).collect();
    let mut out = TableGrid { headings, kinds, printed, extra, head_cells, rows: Vec::new(), row_y: Vec::new(), row_page: Vec::new(), row_bottom: Vec::new(), left_out: Vec::new(), notes: Vec::new(), ..first };
    for (g, period) in grids.into_iter().zip(periods) {
        if g.kinds != out.kinds[extra..] {
            bail!("Layout changed for \"{name}\": the columns on page {} hold different kinds of values from the first page", g.page);
        }
        let base = out.rows.len();
        out.notes.extend(g.notes.iter().map(|n| CellNote { row: base + n.row, col: n.col + extra, why: n.why.clone() }));
        for (r, row) in g.rows.into_iter().enumerate() {
            let mut cells = vec![g.page.to_string()];
            if let Some(p) = &period {
                cells.push(p.clone());
            }
            cells.extend(row);
            out.rows.push(cells);
            out.row_y.push(g.row_y.get(r).copied().unwrap_or(0.0));
            out.row_page.push(g.row_page.get(r).copied().unwrap_or(g.page));
            out.row_bottom.push(g.row_bottom.get(r).copied().unwrap_or(0.0));
        }
        out.left_out.extend(g.left_out.iter().copied());
    }
    Ok(out)
}

/// The table as it would read with the marking being made: the box read where it was drawn, or
/// (every page) the marking applied to every page with the anchor words.
pub fn preview(recipe: &PdfTableRecipe, boxes: &[PdfTextBox]) -> Result<TableGrid> {
    let (grid, bt) = read_table(recipe, boxes, Mode::Make)?;
    if !bt.every_page {
        return Ok(grid);
    }
    if recipe.anchors.is_empty() {
        bail!("Type the anchor words that every page of this table has, so the other pages can be found.");
    }
    let mut r = recipe.clone();
    r.box_table = Some(bt);
    read_recipe(&r, boxes)
}

/// Makes the recipe ready to save: column kinds, start and stop lines and headings filled in from
/// the page, the box's top set a fixed distance above its first line, and a check that the
/// finished recipe reads the same table back from the same file.
pub fn finalize(recipe: &PdfTableRecipe, boxes: &[PdfTextBox]) -> Result<PdfTableRecipe> {
    let (grid, bt) = read_table(recipe, boxes, Mode::Make)?;
    let follow = bt.follow_headings;
    let every = bt.every_page;
    let drawn = bt.area.page;
    let mut out = recipe.clone();
    out.box_table = Some(bt);
    if out.anchors.is_empty() {
        bail!("The recipe has no anchor words, so it could not find its page in a later issue.");
    }
    let on = if every {
        if !anchor_pages(&out, boxes).contains(&drawn) {
            bail!("Page {drawn} does not have all of the anchor words, so the recipe would not read it. Check the anchor words.");
        }
        Some(drawn)
    } else {
        None
    };
    let (back, _) = read_table_on(&out, boxes, Mode::Match, on)?;
    if back.rows != grid.rows || back.headings != grid.headings {
        if follow {
            bail!(
                "With \"Columns follow the headings\" the app finds the heading lines and column lines itself in every issue, and on this file it finds them differently from your marking ({} columns, {} rows; your marking has {} and {}). Press \"Suggest again\", or untick \"Columns follow the headings\".",
                back.headings.len(),
                back.rows.len(),
                grid.headings.len(),
                grid.rows.len()
            );
        }
        bail!(
            "The recipe does not read the same table back from this file (it finds page {} with {} rows; the box has {}). Check the anchor words.",
            back.page,
            back.rows.len(),
            grid.rows.len()
        );
    }
    if every {
        read_recipe(&out, boxes)?;
    }
    if let Some(bt) = out.box_table.as_ref().filter(|b| b.shape == TableShape::Picks) {
        read_picks(&out, bt, &back, "")?;
    }
    Ok(out)
}

fn is_subtotal(label: &str, rules: &crate::pdf_publications::RowRules) -> bool {
    let l = label.trim().to_lowercase();
    rules.subtotal_keywords.iter().any(|k| {
        let k = k.to_lowercase();
        l == k || l.starts_with(&format!("{k} ")) || l.ends_with(&format!(" {k}"))
    })
}

/// The long rows of a grid: one per number (S2: one per picked value, with `TableShape::Picks`).
pub fn grid_observations(recipe: &PdfTableRecipe, grid: &TableGrid, issue: &str) -> Result<Vec<TidyObservation>> {
    if let Some(bt) = recipe.box_table.as_ref().filter(|b| b.shape == TableShape::Picks) {
        return read_picks(recipe, bt, grid, issue);
    }
    let indicator = if !recipe.default_indicator.is_empty() {
        recipe.default_indicator.clone()
    } else if !recipe.table_name.is_empty() {
        recipe.table_name.clone()
    } else {
        recipe.id.clone()
    };
    // Every page: the Page and Period columns are not part of the breakdown; the period is the
    // title's, and the column heading goes with the indicator.
    let period_col = (grid.extra >= 2).then_some(1);
    let text_cols: Vec<usize> = grid.kinds.iter().enumerate().filter(|(i, k)| **k == ColumnKind::Text && *i >= grid.extra).map(|(i, _)| i).collect();
    let mut obs = Vec::new();
    for (r, row) in grid.rows.iter().enumerate() {
        let breakdown = text_cols.iter().map(|&c| row[c].as_str()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" \u{00B7} ");
        let sub = is_subtotal(&breakdown, &recipe.rules);
        if sub && recipe.rules.subtotal_handling == SubtotalHandling::Drop {
            continue;
        }
        for (c, k) in grid.kinds.iter().enumerate() {
            // Nothing printed: no row (a section heading, a gap). A blank printed as "---" or "NA" is a row with no value.
            if *k != ColumnKind::Number || row[c].trim().is_empty() {
                continue;
            }
            let (value, status) = parse_cell_value(&row[c], &recipe.rules.missing_tokens)
                .map_err(|e| anyhow::anyhow!("\"{}\" in column \"{}\": {e}", row[c], grid.headings[c]))?;
            let (ind, period) = match period_col {
                Some(p) => (format!("{indicator} \u{00B7} {}", grid.headings[c]), row[p].clone()),
                None => (indicator.clone(), grid.headings[c].clone()),
            };
            obs.push(TidyObservation {
                indicator: ind,
                breakdown: breakdown.clone(),
                period,
                value,
                unit: recipe.unit.clone(),
                status: status.unwrap_or_else(|| "final".into()),
                publication: recipe.publication.clone(),
                issue: issue.to_string(),
                page: grid.row_page.get(r).copied().unwrap_or(grid.page),
                is_subtotal: sub,
            });
        }
    }
    Ok(obs)
}

fn table_label(recipe: &PdfTableRecipe) -> String {
    if recipe.table_name.is_empty() {
        recipe.id.clone()
    } else {
        recipe.table_name.clone()
    }
}

/// S2: the rows of `grid` whose name in column `col` has these fixed words (case and spacing ignored).
fn rows_named(grid: &TableGrid, col: usize, words: &str) -> Vec<usize> {
    let want = normalize_pdf_text(words).to_lowercase();
    grid.rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.get(col).is_some_and(|t| stable_words(t).to_lowercase() == want))
        .map(|(i, _)| i)
        .collect()
}

/// S2: a value picked in the editor: the number at `row`, `value_col` of the grid, the row name in column `row_col` of
/// the same row, the column name in heading line `head_line` over column `head_col`. Refused when the cell is not a
/// number, or the row name or column name could not be found again in a later issue.
pub fn make_pick(bt: &BoxTable, grid: &TableGrid, row: usize, value_col: usize, row_col: usize, head_line: usize, head_col: usize) -> Result<CellPick> {
    if bt.every_page || grid.extra > 0 {
        bail!("Values can't be picked from a table read on every page. Untick \"Read every page like this one\".");
    }
    let Some(cells) = grid.rows.get(row) else { bail!("Row {} is not in the table.", row + 1) };
    let value = cells.get(value_col).map(|v| v.trim()).unwrap_or("");
    if grid.kinds.get(value_col) != Some(&ColumnKind::Number) || value.is_empty() {
        bail!("Pick a number: \"{value}\" in row {} is not in a column of numbers.", row + 1);
    }
    let row_printed = normalize_pdf_text(cells.get(row_col).map(String::as_str).unwrap_or(""));
    let row_text = stable_words(&row_printed);
    if !distinctive(&row_text) {
        bail!(
            "The row name \"{row_printed}\" has too few words that stay the same from issue to issue, so the row could not be found again. Click the cell that holds the row's name."
        );
    }
    let named = rows_named(grid, row_col, &row_text);
    let Some(row_nth) = named.iter().position(|r| *r == row) else {
        bail!("The row name must be in the same row as the value.");
    };
    let head_printed = grid.head_cells.get(head_line).and_then(|l| l.get(head_col)).cloned().unwrap_or_default();
    if head_printed.is_empty() {
        bail!("Heading line {} has nothing over column {}. Click the heading that names the value's column.", head_line + 1, head_col + 1);
    }
    let value_heading = if bt.follow_headings {
        if head_col != value_col {
            bail!("With \"Columns follow the headings\", the column name must be printed over the value's own column.");
        }
        let h = stable_words(grid.printed.get(value_col).map(String::as_str).unwrap_or(""));
        let same = grid.printed.iter().filter(|p| stable_words(p).eq_ignore_ascii_case(&h)).count();
        if !distinctive(&h) || same != 1 {
            bail!(
                "With \"Columns follow the headings\", a picked value's column is found by its heading, and \"{}\" has no words of its own that stay the same. Untick \"Columns follow the headings\" to find it by its place.",
                grid.printed.get(value_col).map(String::as_str).unwrap_or("")
            );
        }
        h
    } else {
        String::new()
    };
    Ok(CellPick { name: String::new(), row_col, row_text, row_nth, row_count: named.len(), value_col, value_heading, head_line, head_col, row_printed, head_printed })
}

/// S2: where a pick's value is in `grid` (row, column), when it reads there by its place (the editor marks it).
pub fn pick_position(grid: &TableGrid, p: &CellPick) -> Option<(usize, usize)> {
    let rows = rows_named(grid, p.row_col, &p.row_text);
    (rows.len() == p.row_count).then(|| rows.get(p.row_nth).map(|r| (*r, p.value_col))).flatten()
}

/// S2: the row name a pick was made with, without a serial number or item letter in front.
pub fn pick_row_name(p: &CellPick) -> String {
    strip_item_mark(&p.row_printed).to_string()
}

/// S2: the name a pick is imported under: the user's own, or the row name.
pub fn pick_name(p: &CellPick) -> String {
    let n = p.name.trim();
    if n.is_empty() {
        pick_row_name(p)
    } else {
        n.to_string()
    }
}

/// S2: the picked values of a table, one row each. Anything that does not read the way it did when the pick was made
/// refuses the table: the row name printed a different number of times, an empty cell, a column name that is gone.
pub fn read_picks(recipe: &PdfTableRecipe, bt: &BoxTable, grid: &TableGrid, issue: &str) -> Result<Vec<TidyObservation>> {
    let name = table_label(recipe);
    if bt.picks.is_empty() {
        bail!("\"{name}\" has no picked values. Click a number in the table to pick it.");
    }
    if grid.extra > 0 || bt.every_page {
        bail!("Values can't be picked from a table read on every page (\"{name}\").");
    }
    let mut out = Vec::with_capacity(bt.picks.len());
    for p in &bt.picks {
        let what = pick_name(p);
        let rows = rows_named(grid, p.row_col, &p.row_text);
        if rows.len() != p.row_count {
            bail!(
                "Layout changed for \"{name}\": the row \"{}\" is printed {} time(s) in the table on page {}; when \"{what}\" was picked it was printed {} time(s)",
                p.row_text,
                rows.len(),
                grid.page,
                p.row_count
            );
        }
        let Some(&row) = rows.get(p.row_nth) else { bail!("Recipe \"{name}\" is damaged: the pick \"{what}\" names a row that is not there. Pick it again.") };
        let (vcol, hcol) = if p.value_heading.is_empty() {
            (p.value_col, p.head_col)
        } else {
            let found: Vec<usize> = grid.printed.iter().enumerate().filter(|(_, h)| stable_words(h).eq_ignore_ascii_case(&p.value_heading)).map(|(i, _)| i).collect();
            match found.as_slice() {
                [c] => (*c, *c),
                [] => bail!("Layout changed for \"{name}\": no column is headed \"{}\" on page {}, so \"{what}\" can't be read", p.value_heading, grid.page),
                _ => bail!("Layout changed for \"{name}\": {} columns are headed \"{}\" on page {}, so \"{what}\" can't be read", found.len(), p.value_heading, grid.page),
            }
        };
        let raw = grid.rows[row].get(vcol).map(|v| v.trim()).unwrap_or("");
        if grid.kinds.get(vcol) != Some(&ColumnKind::Number) {
            bail!("Layout changed for \"{name}\": the column of \"{what}\" holds text on page {}, not numbers", grid.page);
        }
        if raw.is_empty() {
            bail!("Layout changed for \"{name}\": nothing is printed for \"{what}\" on page {}", grid.page);
        }
        let (value, status) = parse_cell_value(raw, &recipe.rules.missing_tokens).map_err(|e| anyhow::anyhow!("\"{raw}\" for \"{what}\": {e}"))?;
        let period = grid.head_cells.get(p.head_line).and_then(|l| l.get(hcol)).cloned().unwrap_or_default();
        if period.is_empty() {
            bail!(
                "Layout changed for \"{name}\": the column name of \"{what}\" (heading line {}, \"{}\" when it was picked) is not printed on page {}",
                p.head_line + 1,
                p.head_printed,
                grid.page
            );
        }
        out.push(TidyObservation {
            indicator: what,
            breakdown: String::new(),
            period,
            value,
            unit: recipe.unit.clone(),
            status: status.unwrap_or_else(|| "final".into()),
            publication: recipe.publication.clone(),
            issue: issue.to_string(),
            page: grid.row_page.get(row).copied().unwrap_or(grid.page),
            is_subtotal: false,
        });
    }
    let mut seen = std::collections::BTreeSet::new();
    for o in &out {
        if !seen.insert((o.indicator.to_lowercase(), o.period.to_lowercase())) {
            bail!("Two picked values of \"{name}\" are both called \"{}\" for \"{}\". Give one of them another name.", o.indicator, o.period);
        }
    }
    Ok(out)
}

/// The table as the PDF prints it: its headings as column names; a number column as numbers (a
/// blank printed as "---" or "NA" stays blank, never 0), any other column as text.
pub fn grid_to_df(grid: &TableGrid, missing: &[String]) -> Result<DataFrame> {
    let mut cols: Vec<Series> = Vec::with_capacity(grid.headings.len());
    for (c, h) in grid.headings.iter().enumerate() {
        match grid.kinds.get(c).copied().unwrap_or(ColumnKind::Text) {
            ColumnKind::Number => {
                let mut v: Vec<Option<f64>> = Vec::with_capacity(grid.rows.len());
                for (r, row) in grid.rows.iter().enumerate() {
                    let (x, _) = parse_cell_value(&row[c], missing)
                        .map_err(|_| anyhow::anyhow!("\"{}\" in column \"{h}\" (row {}) is not a number", row[c], r + 1))?;
                    v.push(x);
                }
                cols.push(Series::new(h.as_str().into(), v));
            }
            ColumnKind::Text => {
                let v: Vec<Option<&str>> = grid.rows.iter().map(|row| Some(row[c].as_str()).filter(|s| !s.is_empty())).collect();
                cols.push(Series::new(h.as_str().into(), v));
            }
        }
    }
    Ok(DataFrame::new(cols)?)
}

/// `run_recipe` for a hand-marked table.
pub fn run_box_recipe(recipe: &PdfTableRecipe, boxes: &[PdfTextBox], issue: &str) -> Result<RecipeRunResult> {
    let grid = read_recipe(recipe, boxes)?;
    result_of(recipe, grid, issue)
}

/// The run result of a grid (the editor's preview uses it too).
pub fn result_of(recipe: &PdfTableRecipe, grid: TableGrid, issue: &str) -> Result<RecipeRunResult> {
    let observations = grid_observations(recipe, &grid, issue)?;
    let mut pages: Vec<usize> = if grid.row_page.is_empty() { vec![grid.page] } else { grid.row_page.clone() };
    pages.dedup();
    pages.sort_unstable();
    pages.dedup();
    let regions = pages
        .iter()
        .map(|&p| {
            let ys: Vec<f64> = grid.row_y.iter().zip(&grid.row_page).filter(|(_, rp)| **rp == p).map(|(y, _)| *y).collect();
            TableRegion {
                page: p,
                y_top: ys.iter().copied().fold(f64::MIN, f64::max).max(if ys.is_empty() { grid.area.y_top } else { f64::MIN }),
                y_bottom: ys.iter().copied().fold(f64::MAX, f64::min).min(if ys.is_empty() { grid.area.y_bottom } else { f64::MAX }),
            }
        })
        .collect();
    Ok(RecipeRunResult {
        recipe_id: recipe.id.clone(),
        publication: recipe.publication.clone(),
        issue: issue.to_string(),
        matched_pages: pages,
        observations,
        regions,
        grid: Some(grid),
    })
}

/// A recipe id from its names: lower case letters and digits joined by "_", starting "user_".
pub fn recipe_id(publication: &str, table: &str) -> String {
    let raw = format!("{publication} {table}");
    let mut id = String::from("user");
    let mut gap = true;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            if gap {
                id.push('_');
            }
            id.push(ch.to_ascii_lowercase());
            gap = false;
        } else {
            gap = true;
        }
    }
    id
}

/// Writes a finished recipe as `<id>.json` in `dir`. An existing recipe of that name is not
/// overwritten: the user is asked for another name.
pub fn save_recipe(dir: &std::path::Path, recipe: &PdfTableRecipe) -> Result<std::path::PathBuf> {
    save_recipe_over(dir, recipe, None)
}

/// R16c: `save_recipe` for a recipe being edited: `replaces` is the file it was opened from. The
/// recipe may keep that file's name (the file is written again); a new name must be free, and the
/// old file is removed once the new one is written.
pub fn save_recipe_over(dir: &std::path::Path, recipe: &PdfTableRecipe, replaces: Option<&std::path::Path>) -> Result<std::path::PathBuf> {
    std::fs::create_dir_all(dir).map_err(|e| anyhow::anyhow!("Could not create the recipe folder {}: {e}", dir.display()))?;
    let path = dir.join(format!("{}.json", recipe.id));
    let same = replaces.is_some_and(|r| r == path);
    if path.exists() && !same {
        bail!("A recipe called \"{}\" already exists in {}. Give the table another name.", recipe.id, dir.display());
    }
    let json = serde_json::to_string_pretty(recipe)?;
    crate::whole_file::save(&path, json).map_err(|e| anyhow::anyhow!("Could not write {}: {e}", path.display()))?;
    if let Some(old) = replaces.filter(|_| !same) {
        std::fs::remove_file(old).map_err(|e| anyhow::anyhow!("Saved {}, but could not remove the old recipe {}: {e}", path.display(), old.display()))?;
    }
    Ok(path)
}

/// R16c: a recipe saved by the user, as the "Saved recipes" list shows it.
#[derive(Debug, Clone)]
pub struct SavedRecipe {
    pub path: std::path::PathBuf,
    /// The recipe, or why its file does not load (shown, so it can be deleted).
    pub recipe: std::result::Result<PdfTableRecipe, String>,
}

/// The user's own recipes (`user_*.json`) in `dir`, by file name.
pub fn list_saved_recipes(dir: &std::path::Path) -> Vec<SavedRecipe> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<std::path::PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json") && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("user_")))
        .collect();
    paths.sort();
    let mut out = paths
        .into_iter()
        .map(|path| {
            let recipe = crate::pdf_publications::load_recipe(&path).map_err(|e| format!("{e:#}"));
            SavedRecipe { path, recipe }
        })
        .collect::<Vec<_>>();
    // R21: the tables of one publication together (a recipe with several tables), by file name within it.
    let publication = |s: &SavedRecipe| s.recipe.as_ref().map(|r| r.publication.to_lowercase()).unwrap_or_default();
    out.sort_by(|a, b| publication(a).cmp(&publication(b)).then_with(|| a.path.cmp(&b.path)));
    out
}

/// R16c: renames a saved recipe (its table name, and so its id and file name).
pub fn rename_saved_recipe(path: &std::path::Path, publication: &str, table: &str) -> Result<std::path::PathBuf> {
    let mut r = crate::pdf_publications::load_recipe(path)?;
    if table.trim().is_empty() || publication.trim().is_empty() {
        bail!("A recipe needs a table name and a publication.");
    }
    r.table_name = table.trim().to_string();
    r.publication = publication.trim().to_string();
    r.id = recipe_id(&r.publication, &r.table_name);
    let dir = path.parent().ok_or_else(|| anyhow::anyhow!("{} is not in a folder.", path.display()))?;
    save_recipe_over(dir, &r, Some(path))
}

/// R16c: deletes a saved recipe's file. Only the user's own recipes (`user_*.json`) can be deleted.
pub fn delete_saved_recipe(path: &std::path::Path) -> Result<()> {
    if !path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("user_") && n.ends_with(".json")) {
        bail!("{} is not a recipe you saved, so it is not deleted.", path.display());
    }
    std::fs::remove_file(path).map_err(|e| anyhow::anyhow!("Could not delete {}: {e}", path.display()))
}

/// R21: a name for a newly marked table, from its first line of words: the first text in the box
/// (top to bottom, left to right) with at least three letters and no digits, without a serial
/// number or item letter in front ("1.", "a)"). Empty when the box has none. The user can change it.
pub fn suggest_table_name(boxes: &[PdfTextBox], area: &MarkedArea, tol: f64) -> String {
    for line in lines_in(boxes, area, tol) {
        for b in line {
            let t = strip_item_mark(&b.text);
            if t.chars().filter(|c| c.is_alphabetic()).count() >= 3 && !t.chars().any(|c| c.is_ascii_digit()) {
                return t.chars().take(SUGGESTED_NAME_MAX).collect::<String>().trim().to_string();
            }
        }
    }
    String::new()
}

/// A name without the serial number or item letter printed in front of it ("1.", "a)", "12. c)").
pub fn strip_item_mark(text: &str) -> &str {
    let mut t = text.trim();
    loop {
        let before = t;
        t = t.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(['.', ')']).trim_start();
        let mut cs = t.chars();
        if let (Some(c), Some(')')) = (cs.next(), cs.next()) {
            if c.is_ascii_lowercase() {
                t = t[2..].trim_start();
            }
        }
        if t == before {
            break;
        }
    }
    t
}

/// The longest table name the app suggests (characters).
const SUGGESTED_NAME_MAX: usize = 60;

/// R21: saves the tables of one recipe together (each table is its own `<id>.json`, so every table
/// is matched, read and refused on its own and old recipe files stay as they are). Nothing is
/// written unless every table can be: two tables with the same name, or a name another recipe has,
/// refuse the save. `tables` pairs each finished table with the file it was opened from (when
/// editing); `dropped` are files of tables taken out of the recipe, removed once the rest is saved.
pub fn save_recipe_set(dir: &std::path::Path, tables: &[(PdfTableRecipe, Option<std::path::PathBuf>)], dropped: &[std::path::PathBuf]) -> Result<Vec<std::path::PathBuf>> {
    if tables.is_empty() {
        bail!("Mark a table first.");
    }
    let mut seen = std::collections::BTreeSet::new();
    for (r, _) in tables {
        if !seen.insert(r.id.clone()) {
            bail!("Two tables are called \"{}\". Give each table its own name.", r.table_name);
        }
    }
    let own: Vec<std::path::PathBuf> = tables.iter().filter_map(|(_, p)| p.clone()).chain(dropped.iter().cloned()).collect();
    for (r, _) in tables {
        let path = dir.join(format!("{}.json", r.id));
        if path.exists() && !own.contains(&path) {
            bail!("A recipe called \"{}\" already exists in {}. Give the table \"{}\" another name.", r.id, dir.display(), r.table_name);
        }
    }
    let mut written = Vec::new();
    for (r, from) in tables {
        // A file this recipe opened that another of its tables now writes is not removed.
        let replaces = from.as_deref().filter(|p| !tables.iter().any(|(o, _)| dir.join(format!("{}.json", o.id)) == *p) || dir.join(format!("{}.json", r.id)) == *p);
        written.push(save_recipe_over(dir, r, replaces)?);
    }
    for p in dropped {
        if !written.contains(p) && p.exists() {
            delete_saved_recipe(p)?;
        }
    }
    Ok(written)
}
