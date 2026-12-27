//! OB2p — Recipe-driven PDF Publication Importer, Vintage Series Store & Cross-Checks.
//!
//! Designed around complex statistical publications (starting with Bangladesh Bank
//! monthly reports) where heuristic "auto-find tables" would silently produce wrong
//! numbers. Every table is extracted via a versioned JSON recipe (`PdfTableRecipe`):
//! - If an anchor is missing or the column layout changed, import is **refused**
//!   with `PdfImportError::LayoutChanged` (never guessed).
//! - Missing tokens (`---`, `NA`, `N A`, `..`) become `None`, never `0.0`.
//! - Output is tidy long-format (`indicator`, `breakdown`, `period`, `value`,
//!   `unit`, `status`, `publication`, `issue`, `page`), ready for charts, pivots,
//!   and the `VintageStore` (which tracks provisional `P` -> revised `R` -> `final`
//!   revisions across monthly issues) plus explicit reconciliation checks.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{bail, Context, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};

/// A single positioned text box extracted from a text-based PDF page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfTextBox {
    /// 1-based page number.
    pub page: usize,
    /// Horizontal position in points (left = 0).
    pub x: f64,
    /// Vertical position in points (PDF bottom-up coordinates; higher = closer to top).
    pub y: f64,
    /// Text content of the box.
    pub text: String,
    /// Estimated width in points (from the font size; 0 when unknown). Used to find the gaps between columns.
    #[serde(default)]
    pub w: f64,
    /// Font size in points as printed (0 when unknown). The page picture draws the text at this
    /// size, so it sits in the same space it has on the PDF.
    #[serde(default)]
    pub size: f64,
}

/// A ruled line printed on a page (a table's cell border or underline), in PDF points. The page
/// picture draws these so the table looks as it does in the PDF, and column lines snap to them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PdfRule {
    pub page: usize,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl PdfRule {
    /// A line that runs up and down the page (x0 = x1, to within half a point).
    pub fn is_vertical(&self) -> bool {
        (self.x0 - self.x1).abs() <= 0.5 && (self.y0 - self.y1).abs() > 0.5
    }
}

/// Column boundary in points (PDF x-coordinate range `[x_min, x_max)`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnBand {
    pub name: String,
    pub x_min: f64,
    pub x_max: f64,
    /// The unit of this column when it differs from the table's (a "% change" column beside
    /// amounts in crore). Empty: the recipe's unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

/// How subtotal / total rows should be handled during extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SubtotalHandling {
    /// Keep subtotal/total rows and mark `is_subtotal = true`.
    #[default]
    Tag,
    /// Drop subtotal/total rows from the tidy series output.
    Drop,
}

/// Row-level transformation rules applied by a recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RowRules {
    /// Pair a value line with an immediately following bracketed percent-change line
    /// (e.g. `(+12.4%)` or `(3.8%)`), emitting a companion `*_pct_change` observation.
    #[serde(default)]
    pub pair_percent_line: bool,
    /// Carry a fiscal-year header line (e.g. `2024-25P`, `2024-25`) down to
    /// subsequent monthly/breakdown rows until the next FY header.
    #[serde(default)]
    pub carry_fiscal_year_down: bool,
    /// Tag or drop rows whose label matches `subtotal_keywords`.
    #[serde(default)]
    pub subtotal_handling: SubtotalHandling,
    /// Case-insensitive prefixes/tokens identifying subtotal/total rows.
    #[serde(default = "default_subtotal_keywords")]
    pub subtotal_keywords: Vec<String>,
    /// Stitch a table continued onto the immediately following page (`page + 1`).
    #[serde(default)]
    pub stitch_next_page: bool,
    /// Dictionary mapping inconsistent source labels to canonical names
    /// (e.g. `"Barisal" -> "Barishal"`, `"Sept" -> "September"`).
    #[serde(default)]
    pub label_map: BTreeMap<String, String>,
    /// Split trailing `P` (Provisional) or `R` (Revised) markers off period/value
    /// strings into the `status` column (`"P"`, `"R"`, or `"final"`).
    #[serde(default = "default_true")]
    pub split_status_markers: bool,
    /// Strings treated explicitly as missing (`None`), never `0.0`.
    #[serde(default = "default_missing_tokens")]
    pub missing_tokens: Vec<String>,
    /// A name printed over two lines ("Bangladesh Development" / "Bank PLC") with its numbers on a
    /// line between them is one row: the label lines just above and below a row of numbers that
    /// has no label of its own are joined to it.
    #[serde(default)]
    pub join_wrapped_labels: bool,
    /// Drop the serial number in front of a label ("6 Bank PLC" -> "Bank PLC").
    #[serde(default)]
    pub strip_serial_numbers: bool,
    /// Whole words that mark a line with a name and no numbers as a section heading ("Private
    /// Commercial Banks"), which is never joined to the row below it. Any other such line is the
    /// first line of a wrapped name and is joined to the row of numbers right below it.
    #[serde(default)]
    pub heading_keywords: Vec<String>,
    /// Set for columns found from the headings: a number in the label column means a column's
    /// heading was not found (its numbers would be read as part of the name), so the table is refused.
    #[serde(skip)]
    pub numbers_not_in_labels: bool,
    /// Text of the title line that holds the issue's year ("during the month of"). A heading that
    /// names a month but no year ("01-04 July") gets that year. The title not being found refuses
    /// the table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year_from_title: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_subtotal_keywords() -> Vec<String> {
    vec![
        "total".into(),
        "sub-total".into(),
        "subtotal".into(),
        "grand total".into(),
    ]
}

fn default_missing_tokens() -> Vec<String> {
    vec![
        "---".into(),
        "--".into(),
        "-".into(),
        "NA".into(),
        "N A".into(),
        "N/A".into(),
        "..".into(),
        "...".into(),
        "".into(),
    ]
}

/// A saved, data-driven recipe describing how to extract one table from a publication.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfTableRecipe {
    pub id: String,
    pub publication: String,
    pub table_name: String,
    /// Unit stated on the table (e.g. `"BDT crore"`, `"million USD"`).
    pub unit: String,
    /// Required anchor substrings that MUST appear on the target page.
    /// If any anchor is missing, extraction fails loudly with `LayoutChanged`.
    pub anchors: Vec<String>,
    /// Expected column bands (first column is the row label / breakdown;
    /// remaining columns are value periods or indicators).
    pub columns: Vec<ColumnBand>,
    /// Vertical tolerance (points) used to group text boxes onto the same row.
    #[serde(default = "default_row_tolerance")]
    pub row_tolerance: f64,
    /// Optional Y-bounds `[y_min, y_max]` restricting the table region on the page.
    #[serde(default)]
    pub y_bounds: Option<(f64, f64)>,
    /// Indicator name used when columns represent periods; if empty, column names
    /// are used as indicators and the row label is used as period/breakdown.
    #[serde(default)]
    pub default_indicator: String,
    /// Minimum number of populated value columns expected on data rows.
    /// If fewer columns are populated across the entire table, layout is considered changed.
    #[serde(default = "default_min_value_cols")]
    pub min_populated_value_cols: usize,
    /// Case-insensitive substrings that mark the end of the table on a page (e.g. `"source:"`, `"note:"`).
    /// Rows from this line onward are ignored so footnotes/charts below the table are never parsed.
    #[serde(default)]
    pub stop_keywords: Vec<String>,
    /// Column-heading tokens that MUST appear in the table region; if any is missing or renamed,
    /// extraction is refused loudly with `"Layout changed"`.
    #[serde(default)]
    pub required_header_tokens: Vec<String>,
    /// Case-insensitive substrings that mark where the table starts on its page (that row and the
    /// rows below it are read): for a page that holds several tables, the counterpart of
    /// `stop_keywords`. Empty: from the top of the page. A start that is never found refuses the table.
    #[serde(default)]
    pub start_keywords: Vec<String>,
    /// Find the value columns from the headings printed on the page instead of fixed positions:
    /// for a publication whose number of columns changes from issue to issue (the remittance
    /// report has 5 columns on the 21st and 7 at the month end). `columns` is then left empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_columns: Option<AutoColumns>,
    #[serde(default)]
    pub rules: RowRules,
    /// R16b: a table marked by hand in the app (a box on the page, its heading lines and column
    /// dividers). When set, `columns` and `auto_columns` are not used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub box_table: Option<crate::pdf_table_maker::BoxTable>,    /// S3: values read from sentences of the page (when set, the recipe reads no table).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sentences: Vec<crate::pdf_sentences::SentencePick>,
}

fn default_row_tolerance() -> f64 {
    4.5
}

fn default_min_value_cols() -> usize {
    1
}

/// How a recipe finds its columns from the page's headings (see `PdfTableRecipe::auto_columns`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoColumns {
    /// The name of the label column (the breakdown).
    pub label_name: String,
    /// The fewest and the most period headings the heading row may have.
    pub min_value_cols: usize,
    pub max_value_cols: usize,
}

const MONTHS: [&str; 12] =
    ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/// "June", "Sept", "Nov." : a month name or its usual short form.
pub(crate) fn is_month_word(w: &str) -> bool {
    let w = w.trim_end_matches(['.', ',']).to_lowercase();
    w.len() >= 3 && MONTHS.iter().any(|m| *m == w || (w.len() <= 4 && m.starts_with(&w)))
}

/// "01-04", "26-31": a range of days in a month.
fn is_day_range(w: &str) -> bool {
    let w = w.trim_end_matches(',');
    let Some((a, b)) = w.split_once('-') else { return false };
    match (a.parse::<u32>(), b.parse::<u32>()) {
        (Ok(a), Ok(b)) => (1..=31).contains(&a) && (1..=31).contains(&b) && a <= b,
        _ => false,
    }
}

/// A box of a heading row that names a period: a month, or a range of days.
fn is_period_heading(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    !words.is_empty() && words.iter().any(|w| is_month_word(w) || is_day_range(w))
}

/// The columns of a recipe with `auto_columns`, read from the heading row of `page_boxes`: the
/// first row with at least `min_value_cols` period headings. Every box of that row right of the
/// first heading must be a heading too; their centres set the value columns, the label column
/// takes everything to their left.
fn columns_from_headings(recipe: &PdfTableRecipe, auto: &AutoColumns, page: usize, page_boxes: &[&PdfTextBox]) -> Result<Vec<ColumnBand>> {
    let mut sorted: Vec<&PdfTextBox> = page_boxes.to_vec();
    sorted.sort_by(|a, b| b.y.partial_cmp(&a.y).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal)));
    let mut rows: Vec<Vec<&PdfTextBox>> = Vec::new();
    for b in sorted {
        if let Some(last) = rows.last_mut() {
            if (last[0].y - b.y).abs() <= recipe.row_tolerance {
                last.push(b);
                continue;
            }
        }
        rows.push(vec![b]);
    }
    let centre = |b: &PdfTextBox| b.x + estimate_text_width(&b.text, 7.0) * 0.5;
    for row in rows {
        let mut row = row;
        row.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        let n_head = row.iter().filter(|b| is_period_heading(&b.text)).count();
        if n_head < auto.min_value_cols {
            continue;
        }
        let first = row.iter().position(|b| is_period_heading(&b.text)).unwrap_or(0);
        if let Some(odd) = row[first..].iter().find(|b| !is_period_heading(&b.text)) {
            bail!(
                "Layout changed for recipe '{}': the column heading \"{}\" on page {page} is not a month or a range of days",
                recipe.id,
                odd.text.trim()
            );
        }
        if n_head > auto.max_value_cols {
            bail!(
                "Layout changed for recipe '{}': page {page} has {n_head} dated columns, more than the {} it reads",
                recipe.id,
                auto.max_value_cols
            );
        }
        let centres: Vec<f64> = row[first..].iter().map(|b| centre(b)).collect();
        let spacing = centres.windows(2).map(|w| w[1] - w[0]).fold(f64::INFINITY, f64::min);
        let half = if spacing.is_finite() { spacing / 2.0 } else { 30.0 };
        let mut cols = vec![ColumnBand { name: auto.label_name.clone(), x_min: 0.0, x_max: centres[0] - half, unit: None }];
        for (i, c) in centres.iter().enumerate() {
            let x_min = if i == 0 { c - half } else { (centres[i - 1] + c) / 2.0 };
            let x_max = centres.get(i + 1).map_or(c + half * 4.0, |n| (c + n) / 2.0);
            cols.push(ColumnBand { name: format!("Column {}", i + 2), x_min, x_max, unit: None });
        }
        return Ok(cols);
    }
    bail!(
        "Layout changed for recipe '{}': no row of at least {} dated column headings was found on page {page}",
        recipe.id,
        auto.min_value_cols
    )
}

/// Joins the label lines above and below a row of numbers that has no label (see `join_wrapped_labels`).
pub(crate) fn join_wrapped_label_rows<'a>(rows: Vec<Vec<&'a PdfTextBox>>, cols: &[ColumnBand], gap: f64, headings: &[String]) -> Vec<Vec<&'a PdfTextBox>> {
    let in_label = |b: &PdfTextBox| b.x >= cols[0].x_min && b.x < cols[0].x_max;
    let in_value = |b: &PdfTextBox| cols[1..].iter().any(|c| b.x >= c.x_min && b.x < c.x_max);
    let label_only = |r: &[&PdfTextBox]| r.iter().any(|b| in_label(b)) && !r.iter().any(|b| in_value(b));
    let unlabelled = |r: &[&PdfTextBox]| r.iter().any(|b| in_value(b)) && !r.iter().any(|b| in_label(b));
    let mut slots: Vec<Option<Vec<&'a PdfTextBox>>> = rows.into_iter().map(Some).collect();
    for i in 0..slots.len() {
        let Some(row) = slots[i].clone() else { continue };
        if !unlabelled(&row) {
            continue;
        }
        let y = row[0].y;
        let mut merged: Vec<&'a PdfTextBox> = Vec::new();
        if i > 0 {
            if let Some(above) = &slots[i - 1] {
                if label_only(above) && above[0].y - y <= gap {
                    merged.extend(above.iter().copied());
                    slots[i - 1] = None;
                }
            }
        }
        merged.extend(row.iter().copied());
        if let Some(Some(below)) = slots.get(i + 1) {
            if label_only(below) && y - below[0].y <= gap {
                merged.extend(below.iter().copied());
                slots[i + 1] = None;
            }
        }
        slots[i] = Some(merged);
    }
    // A name line on its own right above a named row of numbers: the first line of a wrapped name
    // ("First Security Islami Bank" / "22 PLC 0.17 ..."), unless it is a section heading.
    let is_heading = |r: &[&PdfTextBox]| {
        let text: String = r.iter().map(|b| b.text.to_lowercase()).collect::<Vec<_>>().join(" ");
        headings.iter().any(|h| text.split(|c: char| !c.is_alphanumeric()).any(|w| w == h.to_lowercase()))
    };
    let mut rows: Vec<Vec<&'a PdfTextBox>> = slots.into_iter().flatten().collect();
    let mut i = 0;
    while i + 1 < rows.len() {
        let (top, next) = (&rows[i], &rows[i + 1]);
        if label_only(top) && !is_heading(top) && next.iter().any(|b| in_value(b)) && next.iter().any(|b| in_label(b)) && top[0].y - next[0].y <= gap * 1.6 {
            let mut merged = rows[i].clone();
            merged.extend(rows[i + 1].iter().copied());
            rows[i] = merged;
            rows.remove(i + 1);
        }
        i += 1;
    }
    rows
}

/// The last year (19xx or 20xx) in a piece of text.
pub(crate) fn last_year_in(text: &str) -> Option<String> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|w| w.len() == 4 && (w.starts_with("19") || w.starts_with("20")))
        .last()
        .map(str::to_string)
}

/// One tidy long-format observation extracted from a PDF publication.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TidyObservation {
    pub indicator: String,
    pub breakdown: String,
    pub period: String,
    pub value: Option<f64>,
    pub unit: String,
    /// `"P"` (provisional), `"R"` (revised), or `"final"`.
    pub status: String,
    pub publication: String,
    pub issue: String,
    pub page: usize,
    pub is_subtotal: bool,
}

/// Outcome of running a recipe on one PDF issue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeRunResult {
    pub recipe_id: String,
    pub publication: String,
    pub issue: String,
    pub matched_pages: Vec<usize>,
    pub observations: Vec<TidyObservation>,
    /// Where the rows that gave numbers sit, per page (for the import wizard's page preview).
    #[serde(default)]
    pub regions: Vec<TableRegion>,
    /// R16b: the table as the PDF prints it (rows and columns), for a hand-marked table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<crate::pdf_table_maker::TableGrid>,
}

/// The band of a page that held a table's data rows: from the top row's baseline to the bottom
/// row's (PDF points, bottom-up).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TableRegion {
    pub page: usize,
    pub y_top: f64,
    pub y_bottom: f64,
}

fn note_region(regions: &mut Vec<TableRegion>, page: usize, y: f64) {
    match regions.iter_mut().find(|r| r.page == page) {
        Some(r) => {
            r.y_top = r.y_top.max(y);
            r.y_bottom = r.y_bottom.min(y);
        }
        None => regions.push(TableRegion { page, y_top: y, y_bottom: y }),
    }
}

/// Load a `PdfTableRecipe` from a JSON file on disk.
pub fn load_recipe(path: &Path) -> Result<PdfTableRecipe> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read PDF recipe {}", path.display()))?;
    serde_json::from_str(&raw)
        .with_context(|| format!("failed to parse PDF recipe JSON {}", path.display()))
}

/// Load all `.json` recipes in a directory (sorted by filename).
pub fn load_recipe_pack(dir: &Path) -> Result<Vec<PdfTableRecipe>> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .with_context(|| format!("failed to read recipe directory {}", dir.display()))?
        .filter_map(|e| e.ok().map(|de| de.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    paths.sort();
    paths.iter().map(|p| load_recipe(p)).collect()
}

/// Pure-Rust text-layer extractor supporting real-world compressed PDFs via `lopdf`.
///
/// - Decompresses `FlateDecode`, `LZWDecode`, `ASCII85Decode`, and `ASCIIHexDecode` streams.
/// - Follows the document `/Pages` tree in 1-based page order and recurses into Form `/XObject`s.
/// - Tracks graphics-state CTM (`q`/`Q`/`cm`) and text matrices (`Tm`/`Td`/`TD`/`TL`/`T*`).
/// - Decodes literal and hex strings via each font's `/ToUnicode` CMap (`beginbfchar`/`beginbfrange`),
///   `/Encoding /Differences`, or WinAnsi/UTF-16BE fallback.
/// - Falls back to the lightweight uncompressed stream scanner only when minimal synthetic
///   fixtures omit a full PDF xref table.
/// Normalize curly quotes, typographic dashes, non-breaking spaces, and repeated whitespace.
pub fn normalize_pdf_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for ch in s.chars() {
        let mapped = match ch {
            '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{2032}' => '\'',
            '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{2033}' => '"',
            '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2212}' => '-',
            '\u{00A0}' | '\u{2007}' | '\u{202F}' | '\t' | '\r' | '\n' => ' ',
            other => other,
        };
        if mapped == ' ' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(mapped);
            prev_space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

#[derive(Debug, Clone)]
struct RawSpan {
    page: usize,
    x: f64,
    y: f64,
    font_size: f64,
    text: String,
    /// The printed width in points, from the font's own glyph widths (None when the font has none).
    w: Option<f64>,
}

pub(crate) fn estimate_text_width(s: &str, fs: f64) -> f64 {
    s.chars()
        .map(|c| match c {
            'm' | 'w' | 'M' | 'W' => fs * 0.78,
            '0'..='9' => fs * 0.55,
            _ => fs * 0.48,
        })
        .sum::<f64>()
        .max(fs * 0.3)
}

/// Merge adjacent text fragments on the same horizontal line into words and cells using
/// x-gaps relative to font size, then normalize quotes/dashes/whitespace.
fn merge_raw_spans(mut spans: Vec<RawSpan>) -> Vec<PdfTextBox> {
    if spans.is_empty() {
        return Vec::new();
    }
    // Group by page, then cluster by y within 2.0 pt, then sort left-to-right by x.
    spans.sort_by(|a, b| {
        a.page
            .cmp(&b.page)
            .then_with(|| b.y.partial_cmp(&a.y).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });

    let mut lines: Vec<Vec<RawSpan>> = Vec::new();
    for sp in spans {
        if let Some(last) = lines.last_mut() {
            if last[0].page == sp.page && (last[0].y - sp.y).abs() <= 2.0 {
                last.push(sp);
                continue;
            }
        }
        lines.push(vec![sp]);
    }

    let mut out = Vec::new();
    let push = |out: &mut Vec<PdfTextBox>, pg: usize, sx: f64, sy: f64, ex: f64, fs: f64, txt: &str| {
        let norm = normalize_pdf_text(txt);
        if !norm.is_empty() {
            out.push(PdfTextBox { page: pg, x: sx, y: sy, text: norm, w: (ex - sx).max(0.0), size: fs });
        }
    };
    for mut line in lines {
        line.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        let mut cur: Option<(usize, f64, f64, f64, f64, String, f64)> = None; // (page, start_x, y, end_x, fs, text, printed size)
        for sp in line {
            let fs = sp.font_size.clamp(5.0, 36.0);
            // The true printed width when the font says it, else an estimate from the size.
            let span_w = sp.w.filter(|w| *w > 0.0).unwrap_or_else(|| estimate_text_width(&sp.text, fs));
            if sp.text.trim().is_empty() {
                // A space drawn on its own between two words: it joins them with a space when it
                // follows the text before it, and is dropped anywhere else. The text's end is not
                // moved, so a trailing space never widens a box.
                if let Some(c) = cur.as_mut() {
                    if sp.x - c.3 <= c.4.max(fs) * 0.25 && !c.5.ends_with(' ') {
                        c.5.push(' ');
                    }
                }
                continue;
            }
            if let Some((pg, sx, sy, ex, cfs, ref mut txt, psize)) = cur {
                let gap = sp.x - ex;
                let ref_fs = cfs.max(fs);
                // Join letter fragments directly when gap is tiny; join words with a space when gap is word-sized.
                if gap <= ref_fs * 0.25 {
                    txt.push_str(&sp.text);
                    if let Some(c) = cur.as_mut() {
                        c.3 = (sp.x + span_w).max(ex);
                        c.4 = ref_fs;
                    }
                    continue;
                } else if gap <= ref_fs * 0.72 {
                    if !txt.ends_with(' ') && !sp.text.starts_with(' ') {
                        txt.push(' ');
                    }
                    txt.push_str(&sp.text);
                    if let Some(c) = cur.as_mut() {
                        c.3 = (sp.x + span_w).max(ex);
                        c.4 = ref_fs;
                    }
                    continue;
                } else {
                    push(&mut out, pg, sx, sy, ex, psize, txt);
                }
            }
            cur = Some((sp.page, sp.x, sp.y, sp.x + span_w, fs, sp.text, sp.font_size));
        }
        if let Some((pg, sx, sy, ex, _, txt, psize)) = cur {
            push(&mut out, pg, sx, sy, ex, psize, &txt);
        }
    }
    out
}

pub fn extract_pdf_text_boxes(pdf_bytes: &[u8]) -> Result<Vec<PdfTextBox>> {
    if !pdf_bytes.starts_with(b"%PDF-") {
        bail!("Input does not start with %PDF- header");
    }

    if let Ok(doc) = lopdf::Document::load_mem(pdf_bytes) {
        let mut raw_spans = Vec::new();
        for (page_num, page_id) in doc.get_pages() {
            let fonts = collect_page_fonts(&doc, page_id);
            let xobjects = collect_page_xobjects(&doc, page_id);
            if let Ok(content_bytes) = doc.get_page_content(page_id) {
                extract_from_content_bytes(
                    &doc,
                    &content_bytes,
                    page_num as usize,
                    [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                    &fonts,
                    &xobjects,
                    0,
                    &mut raw_spans,
                );
            }
        }
        let boxes = merge_raw_spans(raw_spans);
        if !boxes.is_empty() {
            return Ok(boxes);
        }
    }

    extract_pdf_text_boxes_legacy(pdf_bytes)
}

/// The ruled lines of every page: cell borders and underlines, drawn either as stroked paths or
/// (as Excel does) as thin filled rectangles. Filled areas wider than a line (cell shading) are
/// left out. Used only to draw the page picture and to snap column lines; nothing is read from them.
pub fn extract_pdf_rules(pdf_bytes: &[u8]) -> Vec<PdfRule> {
    let Ok(doc) = lopdf::Document::load_mem(pdf_bytes) else { return Vec::new() };
    let mut out = Vec::new();
    for (page_num, page_id) in doc.get_pages() {
        let xobjects = collect_page_xobjects(&doc, page_id);
        if let Ok(content) = doc.get_page_content(page_id) {
            let mut page_rules = Vec::new();
            rules_from_content(&doc, &content, page_num as usize, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], &xobjects, 0, &mut page_rules);
            out.extend(page_rules);
        }
    }
    out
}

/// The most ruled lines kept for one page: a page drawn with thousands of tiny strokes (a chart, a
/// pattern) is not a table's borders, and drawing them all would slow the picture down.
const MAX_RULES_PER_PAGE: usize = 6000;
/// A filled rectangle at most this thick (points) is a line, not shading.
const RULE_MAX_THICKNESS: f64 = 2.0;

fn rules_from_content(
    doc: &lopdf::Document,
    content_bytes: &[u8],
    page: usize,
    initial_ctm: [f64; 6],
    xobjects: &std::collections::HashMap<String, lopdf::ObjectId>,
    depth: usize,
    out: &mut Vec<PdfRule>,
) {
    if depth > 6 || out.len() >= MAX_RULES_PER_PAGE {
        return;
    }
    let Ok(content) = lopdf::content::Content::decode(content_bytes) else { return };
    let mut ctm = initial_ctm;
    let mut stack: Vec<[f64; 6]> = Vec::new();
    // The path being built: line segments and rectangles, already in page space.
    let mut segs: Vec<((f64, f64), (f64, f64))> = Vec::new();
    let mut rects: Vec<[(f64, f64); 4]> = Vec::new();
    let mut cur: Option<(f64, f64)> = None;
    let mut start: Option<(f64, f64)> = None;
    let nums = |ops: &[lopdf::Object]| -> Vec<f64> { ops.iter().filter_map(obj_as_f64).collect() };
    for op in &content.operations {
        if out.len() >= MAX_RULES_PER_PAGE {
            return;
        }
        let o = op.operator.as_str();
        match o {
            "q" => stack.push(ctm),
            "Q" => {
                if let Some(m) = stack.pop() {
                    ctm = m;
                }
            }
            "cm" => {
                let v = nums(&op.operands);
                if v.len() >= 6 {
                    ctm = mul_mat([v[0], v[1], v[2], v[3], v[4], v[5]], ctm);
                }
            }
            "m" => {
                let v = nums(&op.operands);
                if v.len() >= 2 {
                    let p = apply_mat(ctm, v[0], v[1]);
                    cur = Some(p);
                    start = Some(p);
                }
            }
            "l" => {
                let v = nums(&op.operands);
                if let (Some(a), true) = (cur, v.len() >= 2) {
                    let p = apply_mat(ctm, v[0], v[1]);
                    segs.push((a, p));
                    cur = Some(p);
                }
            }
            "c" | "v" | "y" => {
                // Curves are not lines of a table: move on to their end point.
                let v = nums(&op.operands);
                if v.len() >= 2 {
                    cur = Some(apply_mat(ctm, v[v.len() - 2], v[v.len() - 1]));
                }
            }
            "h" => {
                if let (Some(a), Some(s0)) = (cur, start) {
                    segs.push((a, s0));
                    cur = Some(s0);
                }
            }
            "re" => {
                let v = nums(&op.operands);
                if v.len() >= 4 {
                    let (x, y, w, h) = (v[0], v[1], v[2], v[3]);
                    let c = [apply_mat(ctm, x, y), apply_mat(ctm, x + w, y), apply_mat(ctm, x + w, y + h), apply_mat(ctm, x, y + h)];
                    rects.push(c);
                    cur = Some(c[0]);
                    start = Some(c[0]);
                }
            }
            "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "n" => {
                let stroke = matches!(o, "S" | "s" | "B" | "B*" | "b" | "b*");
                let fill = matches!(o, "f" | "F" | "f*" | "B" | "B*" | "b" | "b*");
                if stroke {
                    for (a, b) in &segs {
                        out.push(PdfRule { page, x0: a.0, y0: a.1, x1: b.0, y1: b.1 });
                    }
                }
                for c in &rects {
                    let xs = [c[0].0, c[1].0, c[2].0, c[3].0];
                    let ys = [c[0].1, c[1].1, c[2].1, c[3].1];
                    let (x0, x1) = (xs.iter().copied().fold(f64::MAX, f64::min), xs.iter().copied().fold(f64::MIN, f64::max));
                    let (y0, y1) = (ys.iter().copied().fold(f64::MAX, f64::min), ys.iter().copied().fold(f64::MIN, f64::max));
                    let (w, h) = (x1 - x0, y1 - y0);
                    if (stroke || fill) && h <= RULE_MAX_THICKNESS && w > h {
                        // A thin rectangle lying flat: a horizontal line through its middle.
                        let ym = (y0 + y1) / 2.0;
                        out.push(PdfRule { page, x0, y0: ym, x1, y1: ym });
                    } else if (stroke || fill) && w <= RULE_MAX_THICKNESS && h >= w {
                        let xm = (x0 + x1) / 2.0;
                        out.push(PdfRule { page, x0: xm, y0, x1: xm, y1 });
                    } else if stroke {
                        // A stroked box: its four sides.
                        for (a, b) in [((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))] {
                            out.push(PdfRule { page, x0: a.0, y0: a.1, x1: b.0, y1: b.1 });
                        }
                    }
                }
                segs.clear();
                rects.clear();
                cur = None;
                start = None;
            }
            "Do" if !op.operands.is_empty() => {
                let Ok(name) = op.operands[0].as_name() else { continue };
                let Some(&xid) = xobjects.get(String::from_utf8_lossy(name).as_ref()) else { continue };
                let Ok(lopdf::Object::Stream(stream)) = doc.get_object(xid) else { continue };
                if stream.dict.get(b"Subtype").ok().and_then(|o| o.as_name().ok()) != Some(b"Form") {
                    continue;
                }
                let form_mat = match stream.dict.get(b"Matrix").ok().and_then(|o| o.as_array().ok()) {
                    Some(arr) if arr.len() >= 6 => {
                        let v: Vec<f64> = arr.iter().filter_map(obj_as_f64).collect();
                        if v.len() >= 6 {
                            [v[0], v[1], v[2], v[3], v[4], v[5]]
                        } else {
                            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
                        }
                    }
                    _ => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                };
                let bytes = stream.decompressed_content().unwrap_or_else(|_| stream.content.clone());
                let (_, form_x) = form_resources(doc, &stream.dict, &std::collections::HashMap::new(), xobjects);
                rules_from_content(doc, &bytes, page, mul_mat(form_mat, ctm), &form_x, depth + 1, out);
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Default)]
struct FontDecoder {
    /// 2-byte (or 1-byte) character code -> decoded Unicode string from `/ToUnicode`.
    cmap_2: std::collections::HashMap<u16, String>,
    cmap_1: std::collections::HashMap<u8, String>,
    /// Single-byte `/Encoding /Differences` overrides.
    differences: std::collections::HashMap<u8, char>,
    is_two_byte: bool,
    /// Glyph widths by character code, in thousandths of the font size (`/Widths` of a simple
    /// font, `/W` of a composite font's descendant). Empty: the font gives none.
    widths: std::collections::HashMap<u32, f64>,
    /// The width of a code not in `widths` (`/MissingWidth`, or `/DW` of a composite font).
    default_width: Option<f64>,
    /// A composite (Type0) font: two bytes per character code.
    composite: bool,
}

impl FontDecoder {
    /// The character codes of a string as this font reads them.
    fn codes(&self, bytes: &[u8]) -> Vec<u32> {
        if self.composite {
            bytes.chunks(2).map(|c| if c.len() == 2 { u16::from_be_bytes([c[0], c[1]]) as u32 } else { c[0] as u32 }).collect()
        } else {
            bytes.iter().map(|b| *b as u32).collect()
        }
    }

    /// How far a string moves the text cursor, in thousandths of the font size, plus the number of
    /// codes and of single-byte spaces in it (for character and word spacing). None when the font
    /// gives no widths.
    fn advance(&self, bytes: &[u8]) -> Option<(f64, usize, usize)> {
        if self.widths.is_empty() && self.default_width.is_none() {
            return None;
        }
        let codes = self.codes(bytes);
        let fallback = self.default_width.unwrap_or(0.0);
        let total = codes.iter().map(|c| self.widths.get(c).copied().unwrap_or(fallback)).sum();
        let spaces = if self.composite { 0 } else { codes.iter().filter(|c| **c == 32).count() };
        Some((total, codes.len(), spaces))
    }

    fn decode(&self, bytes: &[u8]) -> String {
        if !self.cmap_2.is_empty() || !self.cmap_1.is_empty() {
            let mut out = String::new();
            if self.is_two_byte && bytes.len() >= 2 && bytes.len() % 2 == 0 {
                for pair in bytes.chunks_exact(2) {
                    let code = u16::from_be_bytes([pair[0], pair[1]]);
                    if let Some(s) = self.cmap_2.get(&code) {
                        out.push_str(s);
                    } else if let Some(c) = char::from_u32(code as u32) {
                        if !c.is_control() {
                            out.push(c);
                        }
                    }
                }
                return out;
            }
            let mut i = 0;
            while i < bytes.len() {
                if i + 1 < bytes.len() {
                    let code2 = u16::from_be_bytes([bytes[i], bytes[i + 1]]);
                    if let Some(s) = self.cmap_2.get(&code2) {
                        out.push_str(s);
                        i += 2;
                        continue;
                    }
                }
                if let Some(s) = self.cmap_1.get(&bytes[i]) {
                    out.push_str(s);
                } else {
                    out.push(winansi_byte_to_char(bytes[i]));
                }
                i += 1;
            }
            return out;
        }
        // UTF-16BE BOM
        if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
            let units: Vec<u16> = bytes[2..]
                .chunks_exact(2)
                .map(|p| u16::from_be_bytes([p[0], p[1]]))
                .collect();
            return String::from_utf16_lossy(&units);
        }
        let mut out = String::with_capacity(bytes.len());
        for &b in bytes {
            if let Some(&ch) = self.differences.get(&b) {
                out.push(ch);
            } else {
                out.push(winansi_byte_to_char(b));
            }
        }
        out
    }
}

fn winansi_byte_to_char(b: u8) -> char {
    match b {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8A => '\u{0160}',
        0x8B => '\u{2039}',
        0x8C => '\u{0152}',
        0x8E => '\u{017D}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9C => '\u{0153}',
        0x9E => '\u{017E}',
        0x9F => '\u{0178}',
        _ => b as char,
    }
}

fn decode_hex_to_string(hex: &str) -> Option<String> {
    let clean: String = hex.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if clean.is_empty() || clean.len() % 2 != 0 {
        return None;
    }
    let bytes: Vec<u8> = (0..clean.len())
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(&clean[i..i + 2], 16).ok())
        .collect();
    if bytes.len() == 1 {
        return Some((bytes[0] as char).to_string());
    }
    if bytes.len() % 2 == 0 {
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|p| u16::from_be_bytes([p[0], p[1]]))
            .collect();
        return Some(String::from_utf16_lossy(&units));
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn extract_angle_tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(end) = s[i + 1..].find('>') {
                out.push(&s[i + 1..i + 1 + end]);
                i = i + 1 + end + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn parse_tounicode_cmap(cmap_bytes: &[u8]) -> FontDecoder {
    let text = String::from_utf8_lossy(cmap_bytes);
    let mut dec = FontDecoder::default();
    let mut mode = 0u8; // 1 = bfchar, 2 = bfrange

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.contains("beginbfchar") {
            mode = 1;
            continue;
        }
        if line.contains("endbfchar") || line.contains("endbfrange") {
            mode = 0;
            continue;
        }
        if line.contains("beginbfrange") {
            mode = 2;
            continue;
        }
        if mode == 1 {
            let toks = extract_angle_tokens(line);
            for pair in toks.chunks_exact(2) {
                let src = pair[0].trim();
                if let Some(dst) = decode_hex_to_string(pair[1]) {
                    if src.len() <= 2 {
                        if let Ok(code) = u8::from_str_radix(src, 16) {
                            dec.cmap_1.insert(code, dst);
                        }
                    } else if let Ok(code) = u16::from_str_radix(src, 16) {
                        dec.is_two_byte = true;
                        dec.cmap_2.insert(code, dst);
                    }
                }
            }
        } else if mode == 2 {
            let toks = extract_angle_tokens(line);
            if toks.len() >= 3 {
                let start_hex = toks[0].trim();
                let end_hex = toks[1].trim();
                let is_2b = start_hex.len() > 2 || end_hex.len() > 2;
                if let (Ok(start), Ok(end)) = (
                    u32::from_str_radix(start_hex, 16),
                    u32::from_str_radix(end_hex, 16),
                ) {
                    let count = end.saturating_sub(start).min(4096);
                    if line.contains('[') {
                        for (offset, dst_hex) in toks[2..].iter().enumerate() {
                            let code = start + offset as u32;
                            if code > end {
                                break;
                            }
                            if let Some(dst) = decode_hex_to_string(dst_hex) {
                                if is_2b {
                                    dec.is_two_byte = true;
                                    dec.cmap_2.insert(code as u16, dst);
                                } else {
                                    dec.cmap_1.insert(code as u8, dst);
                                }
                            }
                        }
                    } else if let Ok(mut dst_base) = u32::from_str_radix(toks[2].trim(), 16) {
                        for offset in 0..=count {
                            let code = start + offset;
                            if let Some(ch) = char::from_u32(dst_base) {
                                if is_2b {
                                    dec.is_two_byte = true;
                                    dec.cmap_2.insert(code as u16, ch.to_string());
                                } else {
                                    dec.cmap_1.insert(code as u8, ch.to_string());
                                }
                            }
                            dst_base = dst_base.saturating_add(1);
                        }
                    }
                }
            }
        }
    }
    dec
}

/// The decoder for one font dictionary (its ToUnicode map; two-byte codes only for a Type0 font).
fn font_decoder(doc: &lopdf::Document, font_dict: &lopdf::Dictionary) -> FontDecoder {
    let mut dec = FontDecoder::default();
    if let Ok(to_uni_obj) = font_dict.get(b"ToUnicode") {
        let stream_opt = match to_uni_obj {
            lopdf::Object::Reference(id) => doc.get_object(*id).ok().and_then(|o| o.as_stream().ok()),
            lopdf::Object::Stream(s) => Some(s),
            _ => None,
        };
        if let Some(stream) = stream_opt {
            let bytes = stream
                .decompressed_content()
                .unwrap_or_else(|_| stream.content.clone());
            dec = parse_tounicode_cmap(&bytes);
        }
    }
    // Only a composite (Type0) font has two-byte codes. A simple font whose ToUnicode map writes
    // its one-byte codes with four hex digits (<004A>) must still be read a byte at a time.
    let composite = font_dict.get(b"Subtype").ok().and_then(|o| o.as_name().ok()) == Some(&b"Type0"[..]);
    if !composite && dec.is_two_byte {
        for (code, dst) in std::mem::take(&mut dec.cmap_2) {
            if let Ok(c) = u8::try_from(code) {
                dec.cmap_1.entry(c).or_insert(dst);
            }
        }
        dec.is_two_byte = false;
    }
    dec.composite = composite;
    read_font_widths(doc, font_dict, composite, &mut dec);
    dec
}

/// An object, with a reference followed to what it points at.
fn resolve<'a>(doc: &'a lopdf::Document, o: &'a lopdf::Object) -> Option<&'a lopdf::Object> {
    doc.dereference(o).ok().map(|(_, o)| o)
}

/// The glyph widths of a font: `/FirstChar` + `/Widths` (+ `/MissingWidth`) for a simple font,
/// `/DW` + `/W` of the descendant font for a composite one. A font without them keeps none, and
/// its text widths are estimated from the font size as before.
fn read_font_widths(doc: &lopdf::Document, font: &lopdf::Dictionary, composite: bool, dec: &mut FontDecoder) {
    let get = |d: &'_ lopdf::Dictionary, k: &[u8]| -> Option<lopdf::Object> { d.get(k).ok().and_then(|o| resolve(doc, o)).cloned() };
    if composite {
        let Some(lopdf::Object::Array(desc)) = get(font, b"DescendantFonts") else { return };
        let Some(lopdf::Object::Dictionary(cid)) = desc.first().and_then(|o| resolve(doc, o)).cloned() else { return };
        dec.default_width = Some(get(&cid, b"DW").as_ref().and_then(obj_as_f64).unwrap_or(1000.0));
        if let Some(lopdf::Object::Array(w)) = get(&cid, b"W") {
            let mut i = 0;
            while i < w.len() {
                let Some(first) = resolve(doc, &w[i]).and_then(obj_as_f64) else { break };
                match w.get(i + 1).and_then(|o| resolve(doc, o)) {
                    Some(lopdf::Object::Array(list)) => {
                        for (k, v) in list.iter().enumerate() {
                            if let Some(v) = resolve(doc, v).and_then(obj_as_f64) {
                                dec.widths.insert(first as u32 + k as u32, v);
                            }
                        }
                        i += 2;
                    }
                    Some(last) => {
                        let (Some(last), Some(v)) = (obj_as_f64(last), w.get(i + 2).and_then(|o| resolve(doc, o)).and_then(obj_as_f64)) else { break };
                        // A range that is not plausible is not read (a broken file must not hang here).
                        if last >= first && last - first <= 65_535.0 {
                            for c in first as u32..=last as u32 {
                                dec.widths.insert(c, v);
                            }
                        }
                        i += 3;
                    }
                    None => break,
                }
            }
        }
        return;
    }
    let first = get(font, b"FirstChar").as_ref().and_then(obj_as_f64);
    if let (Some(first), Some(lopdf::Object::Array(w))) = (first, get(font, b"Widths")) {
        for (k, v) in w.iter().enumerate() {
            if let Some(v) = resolve(doc, v).and_then(obj_as_f64) {
                dec.widths.insert(first as u32 + k as u32, v);
            }
        }
        let missing = match get(font, b"FontDescriptor") {
            Some(lopdf::Object::Dictionary(fd)) => get(&fd, b"MissingWidth").as_ref().and_then(obj_as_f64),
            _ => None,
        };
        dec.default_width = Some(missing.unwrap_or(0.0));
    }
}

fn collect_page_fonts(
    doc: &lopdf::Document,
    page_id: lopdf::ObjectId,
) -> std::collections::HashMap<String, FontDecoder> {
    let mut map = std::collections::HashMap::new();
    for (font_name_bytes, font_dict) in doc.get_page_fonts(page_id) {
        let name = String::from_utf8_lossy(&font_name_bytes).into_owned();
        map.insert(name, font_decoder(doc, font_dict));
    }
    map
}

/// A dictionary entry that may be given directly or by reference.
fn dict_entry<'a>(doc: &'a lopdf::Document, d: &'a lopdf::Dictionary, key: &[u8]) -> Option<&'a lopdf::Dictionary> {
    match d.get(key).ok()? {
        lopdf::Object::Dictionary(d) => Some(d),
        lopdf::Object::Reference(id) => doc.get_dictionary(*id).ok(),
        _ => None,
    }
}

/// A form XObject's own fonts and XObjects laid over the ones it was drawn with. A form names its
/// fonts in its own /Resources: the page's /F1 can be another font than the form's /F1 (in the
/// Government Domestic Borrowing report, the table headings are a form whose fonts differ).
fn form_resources(
    doc: &lopdf::Document,
    form: &lopdf::Dictionary,
    fonts: &std::collections::HashMap<String, FontDecoder>,
    xobjects: &std::collections::HashMap<String, lopdf::ObjectId>,
) -> (std::collections::HashMap<String, FontDecoder>, std::collections::HashMap<String, lopdf::ObjectId>) {
    let mut f = fonts.clone();
    let mut x = xobjects.clone();
    if let Some(res) = dict_entry(doc, form, b"Resources") {
        if let Some(fd) = dict_entry(doc, res, b"Font") {
            for (k, v) in fd.iter() {
                let font = match v {
                    lopdf::Object::Dictionary(d) => Some(d),
                    lopdf::Object::Reference(id) => doc.get_dictionary(*id).ok(),
                    _ => None,
                };
                if let Some(font) = font {
                    f.insert(String::from_utf8_lossy(k).into_owned(), font_decoder(doc, font));
                }
            }
        }
        if let Some(xd) = dict_entry(doc, res, b"XObject") {
            for (k, v) in xd.iter() {
                if let Ok(id) = v.as_reference() {
                    x.insert(String::from_utf8_lossy(k).into_owned(), id);
                }
            }
        }
    }
    (f, x)
}

fn collect_page_xobjects(
    doc: &lopdf::Document,
    page_id: lopdf::ObjectId,
) -> std::collections::HashMap<String, lopdf::ObjectId> {
    let mut out = std::collections::HashMap::new();
    let (res_opt, res_ids) = doc.get_page_resources(page_id);
    let mut dicts: Vec<&lopdf::Dictionary> = Vec::new();
    if let Some(d) = res_opt {
        dicts.push(d);
    }
    for id in res_ids {
        if let Ok(d) = doc.get_dictionary(id) {
            dicts.push(d);
        }
    }
    for res in dicts {
        let xobj_dict = match res.get(b"XObject") {
            Ok(lopdf::Object::Dictionary(d)) => Some(d),
            Ok(lopdf::Object::Reference(id)) => doc.get_dictionary(*id).ok(),
            _ => None,
        };
        if let Some(xd) = xobj_dict {
            for (k, v) in xd.iter() {
                if let Ok(id) = v.as_reference() {
                    out.insert(String::from_utf8_lossy(k).into_owned(), id);
                }
            }
        }
    }
    out
}

fn obj_as_f64(obj: &lopdf::Object) -> Option<f64> {
    match obj {
        lopdf::Object::Real(v) => Some(*v as f64),
        lopdf::Object::Integer(v) => Some(*v as f64),
        _ => None,
    }
}

fn mul_mat(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn apply_mat(m: [f64; 6], x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

#[allow(clippy::too_many_arguments)]
fn extract_from_content_bytes(
    doc: &lopdf::Document,
    content_bytes: &[u8],
    page: usize,
    initial_ctm: [f64; 6],
    fonts: &std::collections::HashMap<String, FontDecoder>,
    xobjects: &std::collections::HashMap<String, lopdf::ObjectId>,
    depth: usize,
    out: &mut Vec<RawSpan>,
) {
    if depth > 6 {
        return;
    }
    let Ok(content) = lopdf::content::Content::decode(content_bytes) else {
        return;
    };
    let ident = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut ctm = initial_ctm;
    // q/Q save and restore the whole graphics state, the text font and leading included: a font set
    // between q and Q must not carry on past the Q (Word-made PDFs set a Type0 font inside q..Q and
    // then draw one-byte text after it with the font the Q restored).
    let mut ctm_stack: Vec<([f64; 6], Option<String>, f64, f64, (f64, f64, f64))> = Vec::new();
    let mut in_bt = false;
    let mut tm = ident;
    let mut tlm = ident;
    let mut leading = 12.0_f64;
    let mut cur_font: Option<String> = None;
    let mut cur_font_size = 9.0_f64;
    // Character spacing, word spacing and horizontal scaling (Tc, Tw, Tz): they widen the text.
    let (mut tc, mut tw, mut th) = (0.0_f64, 0.0_f64, 1.0_f64);
    let default_dec = FontDecoder::default();
    // The printed width of a string (PDF points) and how far it moves the cursor in text space.
    let measure = |dec: &FontDecoder, bytes: &[u8], kerns: f64, size: f64, tc: f64, tw: f64, th: f64, tm: &[f64; 6], ctm: &[f64; 6]| -> Option<(f64, f64)> {
        let (adv, n, spaces) = dec.advance(bytes)?;
        let tx = ((adv - kerns) / 1000.0 * size + tc * n as f64 + tw * spaces as f64) * th;
        let w = tx * tm[0].hypot(tm[1]) * ctm[0].hypot(ctm[1]);
        Some((w.max(0.0), tx))
    };

    for op in &content.operations {
        match op.operator.as_str() {
            "q" => ctm_stack.push((ctm, cur_font.clone(), cur_font_size, leading, (tc, tw, th))),
            "Q" => {
                if let Some((prev, font, size, lead, spacing)) = ctm_stack.pop() {
                    ctm = prev;
                    (tc, tw, th) = spacing;
                    cur_font = font;
                    cur_font_size = size;
                    leading = lead;
                }
            }
            "cm" if op.operands.len() >= 6 => {
                if let (Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)) = (
                    obj_as_f64(&op.operands[0]),
                    obj_as_f64(&op.operands[1]),
                    obj_as_f64(&op.operands[2]),
                    obj_as_f64(&op.operands[3]),
                    obj_as_f64(&op.operands[4]),
                    obj_as_f64(&op.operands[5]),
                ) {
                    ctm = mul_mat([a, b, c, d, e, f], ctm);
                }
            }
            "Do" if !op.operands.is_empty() => {
                if let Ok(name_bytes) = op.operands[0].as_name() {
                    let name = String::from_utf8_lossy(name_bytes);
                    if let Some(&xid) = xobjects.get(name.as_ref()) {
                        if let Ok(lopdf::Object::Stream(stream)) = doc.get_object(xid) {
                            let is_form = stream
                                .dict
                                .get(b"Subtype")
                                .ok()
                                .and_then(|o| o.as_name().ok())
                                == Some(b"Form");
                            if is_form {
                                let form_mat = stream
                                    .dict
                                    .get(b"Matrix")
                                    .ok()
                                    .and_then(|o| o.as_array().ok())
                                    .and_then(|arr| {
                                        if arr.len() >= 6 {
                                            Some([
                                                obj_as_f64(&arr[0])?,
                                                obj_as_f64(&arr[1])?,
                                                obj_as_f64(&arr[2])?,
                                                obj_as_f64(&arr[3])?,
                                                obj_as_f64(&arr[4])?,
                                                obj_as_f64(&arr[5])?,
                                            ])
                                        } else {
                                            None
                                        }
                                    })
                                    .unwrap_or(ident);
                                let bytes = stream
                                    .decompressed_content()
                                    .unwrap_or_else(|_| stream.content.clone());
                                let (form_fonts, form_xobjects) = form_resources(doc, &stream.dict, fonts, xobjects);
                                extract_from_content_bytes(
                                    doc,
                                    &bytes,
                                    page,
                                    mul_mat(form_mat, ctm),
                                    &form_fonts,
                                    &form_xobjects,
                                    depth + 1,
                                    out,
                                );
                            }
                        }
                    }
                }
            }
            "BT" => {
                in_bt = true;
                tm = ident;
                tlm = ident;
            }
            "ET" => {
                in_bt = false;
            }
            "Tf" if !op.operands.is_empty() => {
                if let Ok(name_bytes) = op.operands[0].as_name() {
                    cur_font = Some(String::from_utf8_lossy(name_bytes).into_owned());
                }
                if let Some(sz) = op.operands.get(1).and_then(obj_as_f64) {
                    if sz.abs() > 0.1 {
                        cur_font_size = sz.abs();
                    }
                }
            }
            "Tc" if !op.operands.is_empty() => tc = obj_as_f64(&op.operands[0]).unwrap_or(0.0),
            "Tw" if !op.operands.is_empty() => tw = obj_as_f64(&op.operands[0]).unwrap_or(0.0),
            "Tz" if !op.operands.is_empty() => th = obj_as_f64(&op.operands[0]).unwrap_or(100.0) / 100.0,
            "TL" if !op.operands.is_empty() => {
                if let Some(v) = obj_as_f64(&op.operands[0]) {
                    leading = v;
                }
            }
            "Tm" if in_bt && op.operands.len() >= 6 => {
                if let (Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)) = (
                    obj_as_f64(&op.operands[0]),
                    obj_as_f64(&op.operands[1]),
                    obj_as_f64(&op.operands[2]),
                    obj_as_f64(&op.operands[3]),
                    obj_as_f64(&op.operands[4]),
                    obj_as_f64(&op.operands[5]),
                ) {
                    tm = [a, b, c, d, e, f];
                    tlm = tm;
                }
            }
            "Td" | "TD" if in_bt && op.operands.len() >= 2 => {
                if let (Some(tx), Some(ty)) = (
                    obj_as_f64(&op.operands[0]),
                    obj_as_f64(&op.operands[1]),
                ) {
                    if op.operator == "TD" {
                        leading = -ty;
                    }
                    tlm = mul_mat([1.0, 0.0, 0.0, 1.0, tx, ty], tlm);
                    tm = tlm;
                }
            }
            "T*" if in_bt => {
                tlm = mul_mat([1.0, 0.0, 0.0, 1.0, 0.0, -leading], tlm);
                tm = tlm;
            }
            "Tj" | "'" | "\"" if in_bt => {
                if op.operator == "'" || op.operator == "\"" {
                    tlm = mul_mat([1.0, 0.0, 0.0, 1.0, 0.0, -leading], tlm);
                    tm = tlm;
                }
                let str_op = if op.operator == "\"" {
                    op.operands.get(2)
                } else {
                    op.operands.first()
                };
                if let Some(lopdf::Object::String(bytes, _)) = str_op {
                    let dec = cur_font
                        .as_deref()
                        .and_then(|f| fonts.get(f))
                        .unwrap_or(&default_dec);
                    let decoded = dec.decode(bytes);
                    let measured = measure(dec, bytes, 0.0, cur_font_size, tc, tw, th, &tm, &ctm);
                    // A string of spaces is kept when its width is known: it is the space between two
                    // words drawn one after the other, and the merge below needs it.
                    if !decoded.trim().is_empty() || (measured.is_some() && !decoded.is_empty()) {
                        let (x, y) = apply_mat(ctm, tm[4], tm[5]);
                        let eff_fs = cur_font_size * tm[0].hypot(tm[1]) * ctm[0].hypot(ctm[1]);
                        out.push(RawSpan {
                            page,
                            x,
                            y,
                            font_size: eff_fs,
                            text: decoded,
                            w: measured.map(|m| m.0),
                        });
                    }
                    // The cursor moves on past the string, so the next one in the same text block
                    // starts where this one ends (only known when the font gives its widths).
                    if let Some((_, tx)) = measured {
                        tm = mul_mat([1.0, 0.0, 0.0, 1.0, tx, 0.0], tm);
                    }
                }
            }
            "TJ" if in_bt && !op.operands.is_empty() => {
                if let lopdf::Object::Array(items) = &op.operands[0] {
                    let dec = cur_font
                        .as_deref()
                        .and_then(|f| fonts.get(f))
                        .unwrap_or(&default_dec);
                    let mut joined = String::new();
                    let mut all_bytes: Vec<u8> = Vec::new();
                    let mut kerns = 0.0_f64;
                    for item in items {
                        match item {
                            lopdf::Object::String(bytes, _) => {
                                joined.push_str(&dec.decode(bytes));
                                all_bytes.extend_from_slice(bytes);
                            }
                            lopdf::Object::Real(kern) => {
                                kerns += *kern as f64;
                                if (*kern as f64) < -180.0 && !joined.ends_with(' ') && !joined.is_empty() {
                                    joined.push(' ');
                                }
                            }
                            lopdf::Object::Integer(kern) => {
                                kerns += *kern as f64;
                                if (*kern as f64) < -180.0 && !joined.ends_with(' ') && !joined.is_empty() {
                                    joined.push(' ');
                                }
                            }
                            _ => {}
                        }
                    }
                    // Word spacing counts the spaces of the strings only (decoded text may hold added ones).
                    let measured = measure(dec, &all_bytes, kerns, cur_font_size, tc, tw, th, &tm, &ctm);
                    if !joined.trim().is_empty() || (measured.is_some() && !joined.is_empty()) {
                        let (x, y) = apply_mat(ctm, tm[4], tm[5]);
                        let eff_fs = cur_font_size * tm[0].hypot(tm[1]) * ctm[0].hypot(ctm[1]);
                        out.push(RawSpan {
                            page,
                            x,
                            y,
                            font_size: eff_fs,
                            text: joined,
                            w: measured.map(|m| m.0),
                        });
                    }
                    if let Some((_, tx)) = measured {
                        tm = mul_mat([1.0, 0.0, 0.0, 1.0, tx, 0.0], tm);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Lightweight fallback scanner for minimal synthetic PDF fixtures without xref tables.
fn extract_pdf_text_boxes_legacy(pdf_bytes: &[u8]) -> Result<Vec<PdfTextBox>> {
    let text = String::from_utf8_lossy(pdf_bytes);
    let mut boxes = Vec::new();
    let mut page_num = 0usize;
    let mut cursor = 0usize;

    while let Some(s_rel) = text[cursor..].find("stream") {
        let s_idx = cursor + s_rel + "stream".len();
        let after_s = &text[s_idx..];
        let body_start_rel = if after_s.starts_with("\r\n") {
            2
        } else if after_s.starts_with('\n') {
            1
        } else {
            cursor = s_idx;
            continue;
        };
        let body_start = s_idx + body_start_rel;
        let Some(e_rel) = text[body_start..].find("endstream") else {
            break;
        };
        let body = &text[body_start..body_start + e_rel];
        cursor = body_start + e_rel + "endstream".len();

        if !body.contains("BT") || !(body.contains("Tj") || body.contains("TJ")) {
            continue;
        }
        page_num += 1;
        parse_content_stream_text(body, page_num, &mut boxes);
    }

    if boxes.is_empty() {
        bail!("No text boxes found in PDF text layer (scanned or unsupported stream encoding)");
    }
    Ok(boxes)
}

fn parse_content_stream_text(stream: &str, page: usize, out: &mut Vec<PdfTextBox>) {
    let mut in_bt = false;
    let mut cur_x = 0.0_f64;
    let mut cur_y = 0.0_f64;
    let mut leading = 12.0_f64;

    for raw_line in stream.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line == "BT" || line.starts_with("BT ") {
            in_bt = true;
            cur_x = 0.0;
            cur_y = 0.0;
        }
        if !in_bt {
            continue;
        }
        if line == "ET" || line.ends_with(" ET") {
            in_bt = false;
            continue;
        }

        // Handle text matrix: a b c d e f Tm
        if let Some(prefix) = line.strip_suffix(" Tm") {
            let nums: Vec<f64> = prefix
                .split_whitespace()
                .filter_map(|t| t.parse::<f64>().ok())
                .collect();
            if nums.len() >= 6 {
                cur_x = nums[nums.len() - 2];
                cur_y = nums[nums.len() - 1];
            }
            continue;
        }
        // Handle leading: tl TL
        if let Some(prefix) = line.strip_suffix(" TL") {
            if let Some(v) = prefix.split_whitespace().last().and_then(|t| t.parse::<f64>().ok()) {
                leading = v;
            }
            continue;
        }
        // Handle relative move: tx ty Td / TD
        if let Some(prefix) = line.strip_suffix(" Td").or_else(|| line.strip_suffix(" TD")) {
            let nums: Vec<f64> = prefix
                .split_whitespace()
                .filter_map(|t| t.parse::<f64>().ok())
                .collect();
            if nums.len() >= 2 {
                cur_x += nums[nums.len() - 2];
                cur_y += nums[nums.len() - 1];
                if line.ends_with(" TD") {
                    leading = -nums[nums.len() - 1];
                }
            }
            continue;
        }
        if line == "T*" {
            cur_y -= leading;
            continue;
        }
        // Extract literal strings from Tj or TJ operators.
        if line.ends_with(" Tj") || line.ends_with(" TJ") || line.contains(") Tj") || line.contains("] TJ") {
            let extracted = extract_pdf_literal_strings(line);
            let trimmed = extracted.trim();
            if !trimmed.is_empty() {
                out.push(PdfTextBox {
                    page,
                    x: cur_x,
                    y: cur_y,
                    w: estimate_text_width(trimmed, 7.0),
                    size: 7.0,
                    text: trimmed.to_string(),
                });
            }
        }
    }
}

fn extract_pdf_literal_strings(s: &str) -> String {
    let mut out = String::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'(' {
            i += 1;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    match bytes[i] {
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        other => out.push(other as char),
                    }
                } else if bytes[i] == b'(' {
                    depth += 1;
                    out.push('(');
                } else if bytes[i] == b')' {
                    depth -= 1;
                    if depth > 0 {
                        out.push(')');
                    }
                } else {
                    out.push(bytes[i] as char);
                }
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Split a trailing `P` (Provisional) or `R` (Revised) marker from a token.
pub fn split_status_marker(raw: &str) -> (String, String) {
    let t = raw.trim();
    if t.len() >= 2 {
        let last = t.as_bytes()[t.len() - 1];
        let prev = t.as_bytes()[t.len() - 2];
        if (last == b'P' || last == b'R') && (prev.is_ascii_digit() || prev == b' ' || prev == b')') {
            let base = t[..t.len() - 1].trim().to_string();
            return (base, (last as char).to_string());
        }
    }
    (t.to_string(), "final".to_string())
}

/// Normalize a label using the recipe's dictionary (exact match or token-level).
fn normalize_label(raw: &str, map: &BTreeMap<String, String>) -> String {
    let trimmed = raw.trim();
    if let Some(mapped) = map.get(trimmed) {
        return mapped.clone();
    }
    let mut out = trimmed.to_string();
    for (k, v) in map {
        if out.contains(k.as_str()) && k != v && !out.contains(v.as_str()) {
            out = out.replace(k.as_str(), v.as_str());
        }
    }
    out
}

/// Parse a numeric cell value, returning `Ok(None)` for explicit missing tokens
/// (`---`, `NA`, `N A`, etc.) and `Err` on unreadable garbage (fail loudly!).
pub(crate) fn parse_cell_value(raw: &str, missing_tokens: &[String]) -> Result<(Option<f64>, Option<String>)> {
    let trimmed = raw.trim();
    if missing_tokens.iter().any(|m| m.eq_ignore_ascii_case(trimmed)) {
        return Ok((None, None));
    }
    let (cleaned, status) = split_status_marker(trimmed);
    let status_opt = if status == "final" { None } else { Some(status) };
    let no_commas = cleaned.replace(',', "").replace(' ', "");
    if missing_tokens.iter().any(|m| m.eq_ignore_ascii_case(&no_commas)) {
        return Ok((None, status_opt));
    }
    // Support bracketed percentages like (+12.4%) or (-3.2%) or (3.8%)
    let inner = no_commas
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(&no_commas);
    let num_str = inner.strip_suffix('%').unwrap_or(inner);
    let val = num_str
        .parse::<f64>()
        .with_context(|| format!("unreadable numeric value in PDF table cell: {:?}", raw))?;
    Ok((Some(val), status_opt))
}

fn is_bracketed_percent_row(cells: &[Option<String>]) -> bool {
    let non_empty: Vec<&str> = cells
        .iter()
        .skip(1)
        .filter_map(|c| c.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if non_empty.is_empty() {
        return false;
    }
    let paren_count = non_empty
        .iter()
        .filter(|s| s.starts_with('(') && s.ends_with(')'))
        .count();
    // Either every non-empty cell is parenthesized, or at least 2 cells are parenthesized YoY % values
    // (real Bangladesh Bank MEI tables have `(+8.51) (+19.35) (+21.12) (+21.40) 32.1 -114.0`).
    paren_count == non_empty.len() || paren_count >= 2
}

fn looks_like_fiscal_year_header(label: &str) -> bool {
    let (base, _) = split_status_marker(label);
    let parts: Vec<&str> = base.split('-').collect();
    parts.len() == 2
        && parts[0].len() == 4
        && parts[0].chars().all(|c| c.is_ascii_digit())
        && (parts[1].len() == 2 || parts[1].len() == 4)
        && parts[1].chars().all(|c| c.is_ascii_digit())
}

/// Returns true for column-numbering rows like `1  2  3  4  5  6=3-2  7=5-4`
/// so they are not merged into column headings.
fn is_column_index_row(cells: &[Option<String>]) -> bool {
    let non_empty: Vec<&str> = cells
        .iter()
        .filter_map(|c| c.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if non_empty.len() < 2 {
        return false;
    }
    non_empty.iter().all(|tok| {
        tok.split_whitespace().all(|part| {
            if let Ok(n) = part.parse::<u32>() {
                (1..=25).contains(&n)
            } else {
                part.contains('=')
                    && part
                        .chars()
                        .all(|c| c.is_ascii_digit() || matches!(c, '=' | '+' | '-' | '*'))
            }
        })
    })
}

/// Joins multi-line PDF column header fragments, strips decorative commas, and moves any
/// standalone superscript status marker (`R` or `P`) to the end so `split_status_marker`
/// extracts it cleanly (e.g. `["R", "June 2025"]` -> `"June 2025R"`).
/// "FY2", "July'FY2": a word ending in FY and one digit (a fiscal year cut after its first digit).
fn ends_with_fy_digit(w: &str) -> bool {
    let b = w.as_bytes();
    let n = b.len();
    n >= 3
        && b[n - 1].is_ascii_digit()
        && b[n - 2] == b'Y'
        && b[n - 3] == b'F'
        && (n == 3 || !b[n - 4].is_ascii_alphanumeric())
}

/// "July2025" -> ("July", "2025"): letters followed straight by a four-digit year.
fn split_glued_year(t: &str) -> Option<(&str, &str)> {
    let split = t.len().checked_sub(4)?;
    let (word, year) = (t.get(..split)?, t.get(split..)?);
    let is_year = year.chars().all(|c| c.is_ascii_digit()) && (year.starts_with("19") || year.starts_with("20"));
    (is_year && word.len() >= 3 && word.chars().all(|c| c.is_ascii_alphabetic())).then_some((word, year))
}

/// A row that holds nothing but a year ("2026" printed on a line of its own under a heading).
fn is_lone_year(cells: &[Option<String>]) -> bool {
    let vals: Vec<&str> = cells.iter().skip(1).filter_map(|c| c.as_deref()).map(str::trim).collect();
    cells.first().is_some_and(|c| c.as_deref().map_or(true, |t| t.trim().is_empty()))
        && vals.len() == 1
        && vals[0].len() == 4
        && vals[0].chars().all(|c| c.is_ascii_digit())
        && (vals[0].starts_with("19") || vals[0].starts_with("20"))
}

fn clean_pdf_header_text(parts: &[String]) -> String {
    let joined = parts
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let norm = normalize_pdf_text(&joined);
    let mut words: Vec<String> = Vec::new();
    let mut status_suffix: Option<&str> = None;
    for tok in norm.split_whitespace() {
        let t = tok.trim_end_matches(',');
        if t.is_empty() {
            continue;
        }
        if t == "R" || t == "P" {
            status_suffix = Some(t);
        } else if t.chars().all(|c| matches!(c, '@' | '#' | '*')) {
            // a footnote marker over the heading ("@", "#", "##"), not part of it
            continue;
        } else if t.len() == 1
            && t.chars().all(|c| c.is_ascii_digit())
            && words.last().is_some_and(|w| ends_with_fy_digit(w))
        {
            // "FY2 7": a fiscal year whose last digit the PDF's letter spacing set apart
            if let Some(last) = words.last_mut() {
                last.push_str(t);
            }
        } else if t == ")" && !words.is_empty() {
            // "June'26 )": a closing bracket set apart from its word
            if let Some(last) = words.last_mut() {
                last.push(')');
            }
        } else if let Some((word, year)) = split_glued_year(t) {
            // "July2025": the space before the year lost in the PDF
            words.push(word.to_string());
            words.push(year.to_string());
        } else {
            words.push(t.to_string());
        }
    }
    let mut out = words.join(" ");
    if let Some(st) = status_suffix {
        if !out.is_empty() {
            out.push_str(st);
        }
    }
    out
}

/// Reads each value column's heading (period) from the PDF text. A heading that cannot be read
/// is never replaced by a name stored in the recipe: the import is refused instead.
fn read_column_headers(recipe: &PdfTableRecipe, header_parts: &[Vec<String>], title_year: Option<&str>) -> Result<Vec<String>> {
    let mut out = Vec::with_capacity(recipe.columns.len());
    for (ci, col) in recipe.columns.iter().enumerate() {
        let joined = clean_pdf_header_text(&header_parts[ci]);
        if joined.is_empty() {
            if ci == 0 {
                out.push(col.name.clone());
                continue;
            }
            bail!(
                "Layout changed for recipe '{}': could not read the heading of column {} ({}) from the PDF. \
                 Nothing was imported; check that the report layout has not changed.",
                recipe.id,
                ci + 1,
                col.name
            );
        }
        let joined = match title_year {
            Some(y) if ci > 0 && last_year_in(&joined).is_none() && joined.split_whitespace().any(is_month_word) => format!("{joined} {y}"),
            _ => joined,
        };
        out.push(joined);
    }
    Ok(out)
}

/// "6", "6 Bank PLC" -> "", "Bank PLC": a leading serial number taken off a label.
pub(crate) fn strip_serial(text: &str) -> &str {
    let t = text.trim();
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 || digits > 3 {
        return t;
    }
    let rest = &t[digits..];
    if rest.is_empty() {
        ""
    } else if rest.starts_with(' ') {
        rest.trim_start()
    } else {
        t
    }
}

/// R16c: every page that holds all of a recipe's anchors, in page order.
pub fn anchor_pages(recipe: &PdfTableRecipe, boxes: &[PdfTextBox]) -> Vec<usize> {
    let mut by_page: BTreeMap<usize, String> = BTreeMap::new();
    for b in boxes {
        let e = by_page.entry(b.page).or_default();
        e.push_str(&b.text);
        e.push(' ');
    }
    by_page
        .into_iter()
        .filter_map(|(p, t)| {
            let t = normalize_pdf_text(&t).to_lowercase();
            (!recipe.anchors.is_empty() && recipe.anchors.iter().all(|a| t.contains(&normalize_pdf_text(a).to_lowercase()))).then_some(p)
        })
        .collect()
}

/// The first page that holds all of a recipe's anchors.
pub(crate) fn first_anchor_page(recipe: &PdfTableRecipe, boxes: &[PdfTextBox]) -> Option<usize> {
    let mut by_page: BTreeMap<usize, String> = BTreeMap::new();
    for b in boxes {
        let e = by_page.entry(b.page).or_default();
        e.push_str(&b.text);
        e.push(' ');
    }
    by_page.into_iter().find_map(|(p, t)| {
        let t = normalize_pdf_text(&t).to_lowercase();
        recipe.anchors.iter().all(|a| t.contains(&normalize_pdf_text(a).to_lowercase())).then_some(p)
    })
}

/// Run a `PdfTableRecipe` against positioned text boxes from a PDF issue.
///
/// Fails loudly with an error mentioning `"Layout changed"` if:
/// - No page contains all required `anchors`.
/// - Any `required_header_tokens` entry is missing on the matched page.
/// - Fewer than `min_populated_value_cols` value columns match the recipe's column bands.
pub fn run_recipe(
    recipe: &PdfTableRecipe,
    boxes: &[PdfTextBox],
    issue: &str,
) -> Result<RecipeRunResult> {
    if !recipe.sentences.is_empty() {
        return crate::pdf_sentences::read_sentences(recipe, boxes, issue);
    }
    if recipe.box_table.is_some() {
        return crate::pdf_table_maker::run_box_recipe(recipe, boxes, issue);
    }
    if let Some(auto) = &recipe.auto_columns {
        let page = first_anchor_page(recipe, boxes).ok_or_else(|| {
            anyhow::anyhow!("Layout changed for recipe '{}': required anchors {:?} were not found on any page", recipe.id, recipe.anchors)
        })?;
        let page_boxes: Vec<&PdfTextBox> = boxes.iter().filter(|b| b.page == page).collect();
        let mut fixed = recipe.clone();
        fixed.columns = columns_from_headings(recipe, auto, page, &page_boxes)?;
        fixed.auto_columns = None;
        fixed.rules.numbers_not_in_labels = true;
        return run_recipe(&fixed, boxes, issue);
    }
    if recipe.columns.len() < 2 {
        bail!("Recipe '{}' must define at least 2 columns (label + >=1 value column)", recipe.id);
    }

    // Group text boxes by page.
    let mut by_page: BTreeMap<usize, Vec<&PdfTextBox>> = BTreeMap::new();
    for b in boxes {
        by_page.entry(b.page).or_default().push(b);
    }

    // Find the first page matching ALL required anchors (normalized).
    let anchor_page = by_page.iter().find_map(|(&pg, page_boxes)| {
        let joined: String = page_boxes
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let norm_joined = normalize_pdf_text(&joined).to_lowercase();
        let all_found = recipe
            .anchors
            .iter()
            .all(|a| norm_joined.contains(&normalize_pdf_text(a).to_lowercase()));
        if all_found { Some(pg) } else { None }
    });

    let Some(start_page) = anchor_page else {
        bail!(
            "Layout changed for recipe '{}': required anchors {:?} were not found on any page",
            recipe.id,
            recipe.anchors
        );
    };

    // Verify required column-heading tokens on the matched page (refuse loudly if renamed/missing).
    if !recipe.required_header_tokens.is_empty() {
        let joined: String = by_page[&start_page]
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let norm_joined = normalize_pdf_text(&joined).to_lowercase();
        for tok in &recipe.required_header_tokens {
            let needle = normalize_pdf_text(tok).to_lowercase();
            if !norm_joined.contains(&needle) {
                bail!(
                    "Layout changed for recipe '{}': expected column heading '{}' not found on page {}",
                    recipe.id,
                    tok,
                    start_page
                );
            }
        }
    }

    let title_year: Option<String> = match &recipe.rules.year_from_title {
        Some(needle) => {
            let needle = normalize_pdf_text(needle).to_lowercase();
            let year = by_page[&start_page]
                .iter()
                .map(|b| normalize_pdf_text(&b.text))
                .filter(|t| t.to_lowercase().contains(&needle))
                .find_map(|t| last_year_in(&t));
            match year {
                Some(y) => Some(y),
                None => bail!(
                    "Layout changed for recipe '{}': the title with the issue's year (\"{}\") was not found on page {}",
                    recipe.id,
                    needle,
                    start_page
                ),
            }
        }
        None => None,
    };

    let mut matched_pages = vec![start_page];
    if recipe.rules.stitch_next_page && by_page.contains_key(&(start_page + 1)) {
        matched_pages.push(start_page + 1);
    }

    let mut observations = Vec::new();
    let mut populated_value_cols = vec![false; recipe.columns.len()];
    let mut current_fy: Option<(String, String)> = None;
    let mut last_row_label: Option<String> = None;
    let mut header_parts: Vec<Vec<String>> = vec![Vec::new(); recipe.columns.len()];
    let mut resolved_headers: Option<Vec<String>> = None;
    let mut regions: Vec<TableRegion> = Vec::new();
    let mut started = recipe.start_keywords.is_empty();

    for &pg in &matched_pages {
        let page_boxes = &by_page[&pg];
        // Filter by optional y_bounds.
        let mut filtered: Vec<&PdfTextBox> = page_boxes
            .iter()
            .copied()
            .filter(|b| {
                if let Some((y_min, y_max)) = recipe.y_bounds {
                    b.y >= y_min && b.y <= y_max
                } else {
                    true
                }
            })
            .collect();
        // Sort top-to-bottom (higher y first in PDF coordinates), then left-to-right.
        filtered.sort_by(|a, b| {
            b.y.partial_cmp(&a.y)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
        });

        // Cluster boxes into horizontal rows using `row_tolerance`.
        let mut rows: Vec<Vec<&PdfTextBox>> = Vec::new();
        for b in filtered {
            if let Some(last_row) = rows.last_mut() {
                if (last_row[0].y - b.y).abs() <= recipe.row_tolerance {
                    last_row.push(b);
                    continue;
                }
            }
            rows.push(vec![b]);
        }
        if recipe.rules.join_wrapped_labels {
            rows = join_wrapped_label_rows(rows, &recipe.columns, recipe.row_tolerance * 2.5, &recipe.rules.heading_keywords);
        }

        for row in rows {
            let row_y = row.first().map_or(0.0, |b| b.y);
            if !started {
                let row_joined = row.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join(" ").to_lowercase();
                if recipe.start_keywords.iter().any(|kw| row_joined.contains(&kw.to_lowercase())) {
                    started = true;
                } else {
                    continue;
                }
            }
            // Stop reading below the table footer / footnote boundary so narrative & charts are never parsed.
            if !recipe.stop_keywords.is_empty() {
                let row_joined = row
                    .iter()
                    .map(|b| b.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase();
                if recipe
                    .stop_keywords
                    .iter()
                    .any(|kw| row_joined.contains(&kw.to_lowercase()))
                {
                    break;
                }
            }

            let mut cells: Vec<Option<String>> = vec![None; recipe.columns.len()];
            for b in &row {
                for (ci, col) in recipe.columns.iter().enumerate() {
                    if b.x >= col.x_min && b.x < col.x_max {
                        let mut text = b.text.trim();
                        if ci == 0 && recipe.rules.strip_serial_numbers {
                            text = strip_serial(text);
                            if text.is_empty() {
                                break;
                            }
                        }
                        match &mut cells[ci] {
                            Some(existing) => {
                                existing.push(' ');
                                existing.push_str(text);
                            }
                            None => cells[ci] = Some(text.to_string()),
                        }
                        break;
                    }
                }
            }

            let raw_label = cells[0].as_deref().unwrap_or("").trim();
            if recipe.rules.numbers_not_in_labels {
                if let Some(num) = raw_label.split_whitespace().find(|w| {
                    let t = w.replace(',', "");
                    t.contains('.') && t.trim_start_matches('-').split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
                }) {
                    bail!(
                        "Layout changed for recipe '{}': the number {num} on page {pg} sits left of the first dated column, so a column heading is missing",
                        recipe.id
                    );
                }
            }
            let populated_val_cols = cells.iter().skip(1).filter(|c| c.is_some()).count();
            let has_values = populated_val_cols > 0;

            // Before the first data row is emitted, capture multi-line column headers from the PDF
            // itself (e.g. `October, 2027` / `01-21, November, 2027`) while skipping title/unit
            // banner rows and column-index rows (`1  2  3  4  5  6=3-2  7=5-4`).
            if observations.is_empty() && has_values {
                let all_value_cells_parse = cells
                    .iter()
                    .skip(1)
                    .filter_map(|c| c.as_deref())
                    .all(|t| parse_cell_value(t, &recipe.rules.missing_tokens).is_ok());
                let header_started = header_parts.iter().any(|p| !p.is_empty());
                if !all_value_cells_parse || (header_started && is_lone_year(&cells)) {
                    if !is_column_index_row(&cells) {
                        let header_started = header_parts.iter().any(|p| !p.is_empty());
                        if header_started || populated_val_cols >= 2 {
                            // Column headers in BB PDFs are centered over each column while data
                            // numbers are right-aligned; bin header boxes by their horizontal center.
                            let mut hdr_cells: Vec<Option<String>> = vec![None; recipe.columns.len()];
                            for b in &row {
                                let center_x = b.x + estimate_text_width(&b.text, 7.0) * 0.5;
                                let mut matched_ci = recipe
                                    .columns
                                    .iter()
                                    .position(|col| center_x >= col.x_min && center_x < col.x_max);
                                if matched_ci.is_none() {
                                    matched_ci = recipe
                                        .columns
                                        .iter()
                                        .position(|col| b.x >= col.x_min && b.x < col.x_max);
                                }
                                if let Some(mut ci) = matched_ci {
                                    if hdr_cells[ci].is_some()
                                        && ci + 1 < hdr_cells.len()
                                        && hdr_cells[ci + 1].is_none()
                                    {
                                        ci += 1;
                                    }
                                    let t = b.text.trim();
                                    if !t.is_empty() {
                                        let words: Vec<&str> = t.split_whitespace().collect();
                                        if words.len() == 2
                                            && words[0] == words[1]
                                            && hdr_cells[ci].is_none()
                                            && ci + 1 < hdr_cells.len()
                                            && hdr_cells[ci + 1].is_none()
                                        {
                                            hdr_cells[ci] = Some(words[0].to_string());
                                            hdr_cells[ci + 1] = Some(words[1].to_string());
                                        } else {
                                            match &mut hdr_cells[ci] {
                                                Some(existing) => {
                                                    existing.push(' ');
                                                    existing.push_str(t);
                                                }
                                                None => hdr_cells[ci] = Some(t.to_string()),
                                            }
                                        }
                                    }
                                }
                            }
                            for (ci, cell) in hdr_cells.into_iter().enumerate() {
                                if let Some(t) = cell {
                                    header_parts[ci].push(t);
                                }
                            }
                        }
                    }
                    continue;
                }
            }

            // Skip header / title rows that match anchors or column headers.
            if recipe.anchors.iter().any(|a| raw_label.eq_ignore_ascii_case(a))
                || recipe.columns[0].name.eq_ignore_ascii_case(raw_label)
            {
                continue;
            }

            // Fiscal-year carry-down header line (e.g. "2024-25P" with no values).
            if recipe.rules.carry_fiscal_year_down
                && !raw_label.is_empty()
                && !has_values
                && looks_like_fiscal_year_header(raw_label)
            {
                let (fy_clean, fy_status) = if recipe.rules.split_status_markers {
                    split_status_marker(raw_label)
                } else {
                    (raw_label.to_string(), "final".to_string())
                };
                let fy_norm = normalize_label(&fy_clean, &recipe.rules.label_map);
                current_fy = Some((fy_norm, fy_status));
                continue;
            }

            // Bracketed percent-change line paired with previous value row.
            if recipe.rules.pair_percent_line
                && raw_label.is_empty()
                && is_bracketed_percent_row(&cells)
            {
                if resolved_headers.is_none() {
                    resolved_headers = Some(read_column_headers(recipe, &header_parts, title_year.as_deref())?);
                }
                let col_headers: Vec<String> = resolved_headers.clone().unwrap_or_default();
                if let Some(prev_label) = &last_row_label {
                    for ci in 1..recipe.columns.len() {
                        if let Some(cell_txt) = &cells[ci] {
                            let (val, st_opt) =
                                parse_cell_value(cell_txt, &recipe.rules.missing_tokens)?;
                            populated_value_cols[ci] = true;
                            let col_name = &col_headers[ci];
                            let (period_clean, col_status) = if recipe.rules.split_status_markers {
                                split_status_marker(col_name)
                            } else {
                                (col_name.clone(), "final".to_string())
                            };
                            observations.push(TidyObservation {
                                indicator: format!("{prev_label} (% change)"),
                                breakdown: prev_label.clone(),
                                period: normalize_label(&period_clean, &recipe.rules.label_map),
                                value: val,
                                unit: "%".to_string(),
                                status: st_opt.unwrap_or(col_status),
                                publication: recipe.publication.clone(),
                                issue: issue.to_string(),
                                page: pg,
                                is_subtotal: false,
                            });
                            note_region(&mut regions, pg, row_y);
                        }
                    }
                }
                continue;
            }

            if raw_label.is_empty() && has_values && recipe.rules.join_wrapped_labels {
                bail!(
                    "Layout changed for recipe '{}': a row of numbers on page {pg} ({}) has no name beside it",
                    recipe.id,
                    cells.iter().skip(1).flatten().cloned().collect::<Vec<_>>().join(" ")
                );
            }
            if raw_label.is_empty() || !has_values {
                continue;
            }

            if resolved_headers.is_none() {
                    resolved_headers = Some(read_column_headers(recipe, &header_parts, title_year.as_deref())?);
                }
                let col_headers: Vec<String> = resolved_headers.clone().unwrap_or_default();

            let (label_clean, label_status) = if recipe.rules.split_status_markers {
                split_status_marker(raw_label)
            } else {
                (raw_label.to_string(), "final".to_string())
            };
            let norm_label = normalize_label(&label_clean, &recipe.rules.label_map);

            // a section heading that carries a number ("Specialized Banks 0.00") is tagged like a
            // subtotal, so it is never counted as one of the components
            let is_heading_row = norm_label
                .to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| recipe.rules.heading_keywords.iter().any(|h| h.to_lowercase() == w));
            let is_subtotal = is_heading_row
                || recipe
                    .rules
                    .subtotal_keywords
                    .iter()
                    .any(|kw| norm_label.to_lowercase().contains(&kw.to_lowercase()));
            if is_subtotal && recipe.rules.subtotal_handling == SubtotalHandling::Drop {
                continue;
            }

            last_row_label = Some(norm_label.clone());

            for ci in 1..recipe.columns.len() {
                let Some(cell_txt) = &cells[ci] else {
                    continue;
                };
                // Skip repeated column-header rows on stitched pages.
                if cell_txt.eq_ignore_ascii_case(&col_headers[ci])
                    || cell_txt.eq_ignore_ascii_case(&recipe.columns[ci].name)
                {
                    continue;
                }
                let (val, cell_status) =
                    parse_cell_value(cell_txt, &recipe.rules.missing_tokens)?;
                populated_value_cols[ci] = true;

                let col_name = &col_headers[ci];
                let (col_clean, col_status) = if recipe.rules.split_status_markers {
                    split_status_marker(col_name)
                } else {
                    (col_name.clone(), "final".to_string())
                };
                let col_norm = normalize_label(&col_clean, &recipe.rules.label_map);

                let (indicator, breakdown, period, base_status) =
                    if let Some((fy, fy_st)) = &current_fy {
                        let ind = if recipe.default_indicator.is_empty() {
                            col_norm.clone()
                        } else {
                            recipe.default_indicator.clone()
                        };
                        let per = format!("{fy} {norm_label}");
                        let st = if label_status != "final" {
                            label_status.clone()
                        } else {
                            fy_st.clone()
                        };
                        (ind, norm_label.clone(), per, st)
                    } else if !recipe.default_indicator.is_empty() {
                        (
                            recipe.default_indicator.clone(),
                            norm_label.clone(),
                            col_norm.clone(),
                            if label_status != "final" {
                                label_status.clone()
                            } else {
                                col_status
                            },
                        )
                    } else {
                        (
                            norm_label.clone(),
                            norm_label.clone(),
                            col_norm.clone(),
                            if label_status != "final" {
                                label_status.clone()
                            } else {
                                col_status
                            },
                        )
                    };

                observations.push(TidyObservation {
                    indicator,
                    breakdown,
                    period,
                    value: val,
                    unit: recipe.columns[ci].unit.clone().unwrap_or_else(|| recipe.unit.clone()),
                    status: cell_status.unwrap_or(base_status),
                    publication: recipe.publication.clone(),
                    issue: issue.to_string(),
                    page: pg,
                    is_subtotal,
                });
                note_region(&mut regions, pg, row_y);
            }
        }
    }

    if !started {
        bail!(
            "Layout changed for recipe '{}': the table's first line ({}) was not found on page {}",
            recipe.id,
            recipe.start_keywords.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(" or "),
            start_page
        );
    }
    let n_populated = populated_value_cols.iter().skip(1).filter(|&&v| v).count();
    if n_populated < recipe.min_populated_value_cols || observations.is_empty() {
        bail!(
            "Layout changed for recipe '{}': expected at least {} populated value columns, found {} ({} observations)",
            recipe.id,
            recipe.min_populated_value_cols,
            n_populated,
            observations.len()
        );
    }

    Ok(RecipeRunResult {
        recipe_id: recipe.id.clone(),
        publication: recipe.publication.clone(),
        issue: issue.to_string(),
        matched_pages,
        observations,
        regions,
        grid: None,
    })
}

/// S2: the date a period names, for sorting and charting by time: a day ("22 November 2026", "31/10/2026", day first)
/// is that day; a month with its year ("September, 2026", "Oct-26", "June'26") is the month's last day. Anything else
/// (no year, two months such as "Sep'26 over Sep'25", a fiscal year) names no single date: `None`, and the period stays
/// as printed.
pub fn period_date(text: &str) -> Option<chrono::NaiveDate> {
    use chrono::NaiveDate;
    let t = normalize_pdf_text(text);
    // A date written in numbers, day first.
    let numeric: Vec<NaiveDate> = t
        .split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')')
        .filter_map(|w| {
            let p: Vec<&str> = w.split(['/', '.', '-']).collect();
            if p.len() != 3 || p[2].len() != 4 || p.iter().any(|x| x.is_empty() || !x.chars().all(|c| c.is_ascii_digit())) {
                return None;
            }
            NaiveDate::from_ymd_opt(p[2].parse().ok()?, p[1].parse().ok()?, p[0].parse().ok()?)
        })
        .collect();
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let months: Vec<usize> = words.iter().enumerate().filter(|(_, w)| !w.chars().any(|c| c.is_ascii_digit()) && is_month_word(w)).map(|(i, _)| i).collect();
    if !numeric.is_empty() {
        return (numeric.len() == 1 && months.is_empty()).then(|| numeric[0]);
    }
    let [m] = months.as_slice() else { return None };
    let low = words[*m].to_lowercase();
    let month = MONTHS.iter().position(|n| *n == low || (low.len() <= 4 && n.starts_with(&low)))?;
    let month = (month % 12) as u32 + 1;
    // Years: four digits, or two digits right after the month ("Oct-26", "June'26").
    let mut years: Vec<i32> = words.iter().filter(|w| w.len() == 4 && w.chars().all(|c| c.is_ascii_digit())).filter_map(|w| w.parse().ok()).filter(|y| (1900..=2100).contains(y)).collect();
    if let Some(w) = words.get(m + 1).filter(|w| w.len() == 2 && w.chars().all(|c| c.is_ascii_digit())) {
        years.push(2000 + w.parse::<i32>().ok()?);
    }
    let [year] = years.as_slice() else { return None };
    let day = m.checked_sub(1).and_then(|i| words.get(i)).filter(|w| w.len() <= 2 && w.chars().all(|c| c.is_ascii_digit())).and_then(|w| w.parse::<u32>().ok());
    match day {
        Some(d) => NaiveDate::from_ymd_opt(*year, month, d),
        None => {
            let first = NaiveDate::from_ymd_opt(*year, month, 1)?;
            Some(crate::dates::month_end(first))
        }
    }
}

/// Convert tidy observations to a Polars `DataFrame` with the canonical columns:
/// `indicator`, `breakdown`, `period`, `period_date` (S2: the date the period names, see `period_date`), `value`,
/// `unit`, `status`, `publication`, `issue`, `page`.
pub fn observations_to_df(obs: &[TidyObservation]) -> Result<DataFrame> {
    let indicators: Vec<&str> = obs.iter().map(|o| o.indicator.as_str()).collect();
    let breakdowns: Vec<&str> = obs.iter().map(|o| o.breakdown.as_str()).collect();
    let periods: Vec<&str> = obs.iter().map(|o| o.period.as_str()).collect();
    let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).ok_or_else(|| anyhow::anyhow!("no epoch"))?;
    let period_dates: Vec<Option<i32>> = obs.iter().map(|o| period_date(&o.period).map(|d| (d - epoch).num_days() as i32)).collect();
    let values: Vec<Option<f64>> = obs.iter().map(|o| o.value).collect();
    let units: Vec<&str> = obs.iter().map(|o| o.unit.as_str()).collect();
    let statuses: Vec<&str> = obs.iter().map(|o| o.status.as_str()).collect();
    let publications: Vec<&str> = obs.iter().map(|o| o.publication.as_str()).collect();
    let issues: Vec<&str> = obs.iter().map(|o| o.issue.as_str()).collect();
    let pages: Vec<u32> = obs.iter().map(|o| o.page as u32).collect();

    Ok(DataFrame::new(vec![
        Series::new("indicator".into(), indicators),
        Series::new("breakdown".into(), breakdowns),
        Series::new("period".into(), periods),
        Series::new("period_date".into(), period_dates).cast(&DataType::Date)?,
        Series::new("value".into(), values),
        Series::new("unit".into(), units),
        Series::new("status".into(), statuses),
        Series::new("publication".into(), publications),
        Series::new("issue".into(), issues),
        Series::new("page".into(), pages),
    ])?)
}

/// One revision entry comparing an earlier issue against a later issue for the same series key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevisionEntry {
    pub indicator: String,
    pub breakdown: String,
    pub period: String,
    pub old_issue: String,
    pub old_value: Option<f64>,
    pub old_status: String,
    pub new_issue: String,
    pub new_value: Option<f64>,
    pub new_status: String,
    pub delta: Option<f64>,
}

/// Append-only series store tracking vintages across monthly publication issues.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VintageStore {
    pub entries: Vec<TidyObservation>,
}

impl VintageStore {
    /// Append observations from a new issue.
    pub fn append_issue(&mut self, obs: Vec<TidyObservation>) {
        self.entries.extend(obs);
    }

    /// Return the latest vintage for each `(indicator, breakdown, period)` key.
    /// Later appended issues supersede earlier ones while preserving history in `self.entries`.
    pub fn latest_series(&self) -> Vec<TidyObservation> {
        let mut map: BTreeMap<(String, String, String), TidyObservation> = BTreeMap::new();
        for o in &self.entries {
            let key = (o.indicator.clone(), o.breakdown.clone(), o.period.clone());
            map.insert(key, o.clone());
        }
        map.into_values().collect()
    }

    /// Return all revisions where a subsequent issue changed the value or status of an existing key.
    pub fn revisions_view(&self) -> Vec<RevisionEntry> {
        let mut prev: BTreeMap<(String, String, String), &TidyObservation> = BTreeMap::new();
        let mut revs = Vec::new();
        for o in &self.entries {
            let key = (o.indicator.clone(), o.breakdown.clone(), o.period.clone());
            if let Some(old) = prev.get(&key) {
                let val_changed = match (old.value, o.value) {
                    (Some(a), Some(b)) => (a - b).abs() > 1e-9,
                    (None, None) => false,
                    _ => true,
                };
                let status_changed = old.status != o.status;
                if val_changed || status_changed {
                    let delta = match (old.value, o.value) {
                        (Some(a), Some(b)) => Some(b - a),
                        _ => None,
                    };
                    revs.push(RevisionEntry {
                        indicator: o.indicator.clone(),
                        breakdown: o.breakdown.clone(),
                        period: o.period.clone(),
                        old_issue: old.issue.clone(),
                        old_value: old.value,
                        old_status: old.status.clone(),
                        new_issue: o.issue.clone(),
                        new_value: o.value,
                        new_status: o.status.clone(),
                        delta,
                    });
                }
            }
            prev.insert(key, o);
        }
        revs
    }
}

/// Kind of reconciliation check performed on extracted PDF observations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckKind {
    ComponentsVsTotal,
    MonthsVsFiscalYear,
    CrossTable,
}

/// A discrepancy detected by a reconciliation check (reported loudly, never silently fixed).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReconciliationDiff {
    pub kind: CheckKind,
    pub label: String,
    pub expected: f64,
    pub actual: f64,
    pub diff: f64,
    pub pages: Vec<usize>,
}

/// Check that non-subtotal component rows sum to the tagged `Total` row for each `(indicator, period)`.
pub fn check_components_vs_total(
    obs: &[TidyObservation],
    tolerance: f64,
) -> Vec<ReconciliationDiff> {
    let mut comp_sum: BTreeMap<(String, String), (f64, Vec<usize>)> = BTreeMap::new();
    let mut totals: BTreeMap<(String, String), (f64, usize)> = BTreeMap::new();

    for o in obs {
        let Some(v) = o.value else { continue };
        let key = (o.indicator.clone(), o.period.clone());
        if o.is_subtotal {
            totals.insert(key, (v, o.page));
        } else {
            let entry = comp_sum.entry(key).or_insert_with(|| (0.0, Vec::new()));
            entry.0 += v;
            if !entry.1.contains(&o.page) {
                entry.1.push(o.page);
            }
        }
    }

    let mut diffs = Vec::new();
    for (key, (total_val, total_pg)) in totals {
        if let Some((sum_val, mut pages)) = comp_sum.remove(&key) {
            let diff = sum_val - total_val;
            if diff.abs() > tolerance {
                if !pages.contains(&total_pg) {
                    pages.push(total_pg);
                }
                pages.sort_unstable();
                diffs.push(ReconciliationDiff {
                    kind: CheckKind::ComponentsVsTotal,
                    label: format!("{} [{}]", key.0, key.1),
                    expected: total_val,
                    actual: sum_val,
                    diff,
                    pages,
                });
            }
        }
    }
    diffs
}

/// Check that the same `(indicator, period)` figure matches across two tables
/// (e.g. Remittance Annex-I vs Annex-II).
pub fn check_cross_table(
    table_a: &[TidyObservation],
    table_b: &[TidyObservation],
    tolerance: f64,
) -> Vec<ReconciliationDiff> {
    let mut map_a: BTreeMap<(String, String), (f64, usize)> = BTreeMap::new();
    for o in table_a {
        if let Some(v) = o.value {
            map_a.insert((o.indicator.clone(), o.period.clone()), (v, o.page));
        }
    }
    let mut diffs = Vec::new();
    for o in table_b {
        let Some(vb) = o.value else { continue };
        let key = (o.indicator.clone(), o.period.clone());
        if let Some(&(va, pga)) = map_a.get(&key) {
            let diff = vb - va;
            if diff.abs() > tolerance {
                let mut pages = vec![pga];
                if o.page != pga {
                    pages.push(o.page);
                }
                pages.sort_unstable();
                diffs.push(ReconciliationDiff {
                    kind: CheckKind::CrossTable,
                    label: format!("{} [{}]", key.0, key.1),
                    expected: va,
                    actual: vb,
                    diff,
                    pages,
                });
            }
        }
    }
    diffs
}

/// Convert raw extracted PDF text boxes into a Polars `DataFrame` (`page`, `x`, `y`, `text`)
/// for visual inspection and recipe coordinate calibration.
pub fn text_boxes_to_df(boxes: &[PdfTextBox]) -> Result<DataFrame> {
    let pages: Vec<u32> = boxes.iter().map(|b| b.page as u32).collect();
    let xs: Vec<f64> = boxes.iter().map(|b| (b.x * 100.0).round() / 100.0).collect();
    let ys: Vec<f64> = boxes.iter().map(|b| (b.y * 100.0).round() / 100.0).collect();
    let texts: Vec<&str> = boxes.iter().map(|b| b.text.as_str()).collect();
    Ok(DataFrame::new(vec![
        Series::new("page".into(), pages),
        Series::new("x".into(), xs),
        Series::new("y".into(), ys),
        Series::new("text".into(), texts),
    ])?)
}

/// Directories searched for PDF publication recipes given an executable path and optional data dir.
/// Finds recipes both in an installed portable release (`pivotry_data/pdf_recipes`,
/// `portable_data/pdf_recipes`, `assets/pdf_recipes/bangladesh_bank`) and in a dev repo checkout.
pub fn default_recipe_dirs_from(
    exe_path: Option<&Path>,
    data_dir: Option<&Path>,
) -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    let mut push_if_dir = |p: std::path::PathBuf| {
        if p.is_dir() && !dirs.contains(&p) {
            dirs.push(p);
        }
    };
    if let Some(d) = data_dir {
        push_if_dir(d.join("pdf_recipes").join("bangladesh_bank"));
        push_if_dir(d.join("pdf_recipes"));
    }
    if let Some(exe) = exe_path {
        if let Some(parent) = exe.parent() {
            for rel in [
                "pivotry_data/pdf_recipes/bangladesh_bank",
                "pivotry_data/pdf_recipes",
                "portable_data/pdf_recipes/bangladesh_bank",
                "portable_data/pdf_recipes",
                "assets/pdf_recipes/bangladesh_bank",
                "assets/pdf_recipes",
            ] {
                push_if_dir(parent.join(rel));
            }
        }
    }
    for rel in ["assets/pdf_recipes/bangladesh_bank", "assets/pdf_recipes"] {
        push_if_dir(std::path::PathBuf::from(rel));
    }
    dirs
}

/// Standard directories searched for PDF publication recipes (exe-relative, cwd-relative, data dir).
pub fn default_recipe_dirs(data_dir: Option<&Path>) -> Vec<std::path::PathBuf> {
    let exe = std::env::current_exe().ok();
    default_recipe_dirs_from(exe.as_deref(), data_dir)
}

/// Explicit coordinate inspection for authoring or calibrating a new PDF publication recipe.
/// Returns a `(page, x, y, text)` DataFrame — never called silently on unmatched imports.
pub fn inspect_pdf_layout(pdf_path: &Path) -> Result<(DataFrame, String)> {
    let bytes = std::fs::read(pdf_path)
        .with_context(|| format!("failed to read PDF {}", pdf_path.display()))?;
    let boxes = extract_pdf_text_boxes(&bytes)?;
    let max_page = boxes.iter().map(|b| b.page).max().unwrap_or(0);
    let df = text_boxes_to_df(&boxes)?;
    let summary = format!(
        "PDF layout inspected ({} merged text boxes across {} page(s))",
        boxes.len(),
        max_page
    );
    Ok((df, summary))
}

/// Import a PDF publication file using matching saved recipes from `recipe_dirs`.
///
/// - If a recipe's anchors match a page in the PDF, executes `run_recipe` and returns
///   the canonical 9-column tidy `DataFrame` (or propagates a loud `"Layout changed"` error
///   if the anchors matched but the column geometry or headings changed).
/// - If NO saved recipe matches the PDF's anchors, **refuses loudly** with an error naming
///   every recipe that was tried (never silently guesses or opens raw coordinates).
pub fn import_pdf_publication(
    pdf_path: &Path,
    recipe_dirs: &[std::path::PathBuf],
) -> Result<(DataFrame, String)> {
    let bytes = std::fs::read(pdf_path)
        .with_context(|| format!("failed to read PDF {}", pdf_path.display()))?;
    let boxes = extract_pdf_text_boxes(&bytes)?;
    let issue = pdf_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("issue")
        .to_string();

    let mut recipes = Vec::new();
    let mut seen_ids = std::collections::BTreeSet::new();
    for dir in recipe_dirs {
        if let Ok(pack) = load_recipe_pack(dir) {
            for r in pack {
                if seen_ids.insert(r.id.clone()) {
                    recipes.push(r);
                }
            }
        }
    }

    // Group normalized text per page for anchor matching.
    let mut page_texts: BTreeMap<usize, String> = BTreeMap::new();
    for b in &boxes {
        let entry = page_texts.entry(b.page).or_default();
        entry.push_str(&b.text);
        entry.push(' ');
    }

    let mut tried_ids = Vec::with_capacity(recipes.len());
    for recipe in &recipes {
        tried_ids.push(recipe.id.clone());
        let anchors_match = page_texts.values().any(|pt| {
            let low = normalize_pdf_text(pt).to_lowercase();
            recipe
                .anchors
                .iter()
                .all(|a| low.contains(&normalize_pdf_text(a).to_lowercase()))
        });
        if anchors_match {
            let res = run_recipe(recipe, &boxes, &issue)?;
            let df = observations_to_df(&res.observations)?;
            let summary = format!(
                "PDF recipe '{}' matched ({} observations across {} page(s))",
                recipe.id,
                res.observations.len(),
                res.matched_pages.len()
            );
            return Ok((df, summary));
        }
    }

    let tried_str = if tried_ids.is_empty() {
        "none found in recipe directories".to_string()
    } else {
        tried_ids.join(", ")
    };
    bail!(
        "No PDF recipe matched '{}'. Tried recipes: [{}]. Open it with Home \u{25b8} PDF publication and use 'Inspect layout (advanced)' to see its text positions for a new recipe.",
        pdf_path.display(),
        tried_str
    )
}


// ------------------------------------------------------------------------------------------------
// R16: the PDF import wizard's scan. Every saved recipe is tried on the file and each one reports
// what happened, so the wizard can show the tables that matched (with where they sit on the page)
// and, when none did, a refusal that names every recipe and why it did not match.

/// What one recipe made of a PDF.
#[derive(Debug, Clone, PartialEq)]
pub enum RecipeOutcome {
    /// The anchors were found and the table was read.
    Matched(RecipeRunResult),
    /// Not this recipe's publication: no page holds all of its anchors. `best_page` is the page
    /// with the most of them (if any), and `missing` the anchors that page lacks.
    NotFound { best_page: Option<usize>, missing: Vec<String> },
    /// The anchors were found but the table did not read as the recipe expects (headings renamed,
    /// columns moved, a value that is not a number): nothing from it is imported.
    LayoutChanged(String),
}

/// One recipe tried on the file.
#[derive(Debug, Clone, PartialEq)]
pub struct RecipeTrial {
    pub recipe: PdfTableRecipe,
    pub outcome: RecipeOutcome,
}

/// A PDF read once, with every recipe tried on it.
#[derive(Debug, Clone)]
pub struct PdfScan {
    pub path: std::path::PathBuf,
    /// The issue label written on every row: the file's name without its extension.
    pub issue: String,
    pub pages: usize,
    /// Page width and height in points (from the page's MediaBox), for the preview.
    pub page_sizes: BTreeMap<usize, (f64, f64)>,
    pub boxes: Vec<PdfTextBox>,
    /// The ruled lines of every page (cell borders), for the page picture.
    pub rules: Vec<PdfRule>,
    pub trials: Vec<RecipeTrial>,
    /// The folders the recipes were read from (named on the refusal screen).
    pub recipe_dirs: Vec<std::path::PathBuf>,
}

impl PdfScan {
    /// The recipes that read a table, in the order they were tried.
    pub fn matched(&self) -> Vec<(&PdfTableRecipe, &RecipeRunResult)> {
        self.trials
            .iter()
            .filter_map(|t| match &t.outcome {
                RecipeOutcome::Matched(r) => Some((&t.recipe, r)),
                _ => None,
            })
            .collect()
    }

    /// The text boxes of one page.
    pub fn page_boxes(&self, page: usize) -> impl Iterator<Item = &PdfTextBox> {
        self.boxes.iter().filter(move |b| b.page == page)
    }

    /// The ruled lines of one page.
    pub fn page_rules(&self, page: usize) -> impl Iterator<Item = &PdfRule> {
        self.rules.iter().filter(move |r| r.page == page)
    }

    /// The page size in points: the MediaBox, or (when the file has none) the extent of the text.
    pub fn page_size(&self, page: usize) -> (f64, f64) {
        if let Some(sz) = self.page_sizes.get(&page) {
            return *sz;
        }
        let (mut w, mut h) = (0.0_f64, 0.0_f64);
        for b in self.page_boxes(page) {
            w = w.max(b.x + estimate_text_width(&b.text, 7.0));
            h = h.max(b.y);
        }
        (w + 36.0, h + 36.0)
    }

    /// The chosen tables (by id) that import as they are printed (R16b), each as its own table
    /// named after the recipe's table.
    pub fn as_is_tables(&self, recipe_ids: &[String]) -> Result<Vec<(String, DataFrame)>> {
        self.matched()
            .into_iter()
            .filter(|(r, _)| recipe_ids.iter().any(|id| id == &r.id) && is_as_is(r))
            .map(|(r, res)| {
                let grid = res.grid.as_ref().ok_or_else(|| anyhow::anyhow!("The table \"{}\" was not read as a table.", r.table_name))?;
                Ok((r.table_name.clone(), crate::pdf_table_maker::grid_to_df(grid, &r.rules.missing_tokens)?))
            })
            .collect()
    }

    /// The tidy table of the chosen recipes (by id), in the canonical 9 columns. Tables that
    /// import as they are printed are not in it (see `as_is_tables`).
    pub fn tidy_df(&self, recipe_ids: &[String]) -> Result<DataFrame> {
        let obs: Vec<TidyObservation> = self
            .matched()
            .into_iter()
            .filter(|(r, _)| recipe_ids.iter().any(|id| id == &r.id) && !is_as_is(r))
            .flat_map(|(_, res)| res.observations.iter().cloned())
            .collect();
        if obs.is_empty() {
            bail!("Tick at least one table to import.");
        }
        observations_to_df(&obs)
    }

    /// The refusal, in words: every recipe tried and why it did not read this file.
    pub fn refusal_lines(&self) -> Vec<String> {
        self.trials
            .iter()
            .filter_map(|t| {
                let name = format!("{} ({})", t.recipe.table_name, t.recipe.id);
                match &t.outcome {
                    RecipeOutcome::Matched(_) => None,
                    RecipeOutcome::NotFound { best_page: Some(p), missing } => Some(format!(
                        "{name}: not this publication. Page {p} comes closest but lacks {}.",
                        missing.iter().map(|m| format!("\"{m}\"")).collect::<Vec<_>>().join(", ")
                    )),
                    RecipeOutcome::NotFound { best_page: None, .. } => {
                        Some(format!("{name}: not this publication. No page has any of its anchor words."))
                    }
                    RecipeOutcome::LayoutChanged(msg) => Some(format!("{name}: {msg}")),
                }
            })
            .collect()
    }
}

/// Does this recipe import its table as it is printed (a hand-marked table, R16b)?
pub fn is_as_is(r: &PdfTableRecipe) -> bool {
    r.box_table.as_ref().is_some_and(|b| b.shape == crate::pdf_table_maker::TableShape::AsIs)
}

/// Page sizes (width, height in points) from each page's MediaBox, following inherited boxes.
pub fn pdf_page_sizes(pdf_bytes: &[u8]) -> BTreeMap<usize, (f64, f64)> {
    let mut out = BTreeMap::new();
    let Ok(doc) = lopdf::Document::load_mem(pdf_bytes) else {
        return out;
    };
    let num = |o: &lopdf::Object| -> Option<f64> {
        match o {
            lopdf::Object::Integer(i) => Some(*i as f64),
            lopdf::Object::Real(r) => Some(*r as f64),
            _ => None,
        }
    };
    for (page_num, page_id) in doc.get_pages() {
        let mut id = page_id;
        for _ in 0..16 {
            let Ok(dict) = doc.get_dictionary(id) else { break };
            if let Ok(mb) = dict.get(b"MediaBox") {
                let mb = match mb {
                    lopdf::Object::Reference(r) => doc.get_object(*r).ok(),
                    o => Some(o),
                };
                if let Some(lopdf::Object::Array(a)) = mb {
                    let v: Vec<f64> = a.iter().filter_map(num).collect();
                    if v.len() == 4 {
                        out.insert(page_num as usize, ((v[2] - v[0]).abs(), (v[3] - v[1]).abs()));
                    }
                }
                break;
            }
            match dict.get(b"Parent").and_then(|p| p.as_reference()) {
                Ok(parent) => id = parent,
                Err(_) => break,
            }
        }
    }
    out
}

/// Every recipe in `recipe_dirs` (first copy of an id wins), read from their JSON files.
/// A recipe file that does not load is an error that names it: a broken recipe is never skipped
/// quietly, as its table would then go missing without a word.
pub fn load_recipes_from(recipe_dirs: &[std::path::PathBuf]) -> Result<Vec<PdfTableRecipe>> {
    let mut recipes = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for dir in recipe_dirs {
        for r in load_recipe_pack(dir)? {
            if seen.insert(r.id.clone()) {
                recipes.push(r);
            }
        }
    }
    Ok(recipes)
}

/// Reads a PDF once and tries every recipe on it (the wizard's step 1 to 2).
pub fn scan_pdf_publication(pdf_path: &Path, recipe_dirs: &[std::path::PathBuf]) -> Result<PdfScan> {
    let bytes = std::fs::read(pdf_path).with_context(|| format!("Could not read {}", pdf_path.display()))?;
    if !bytes.starts_with(b"%PDF-") {
        bail!("{} is not a PDF file.", pdf_path.display());
    }
    let boxes = extract_pdf_text_boxes(&bytes)
        .with_context(|| format!("Could not read the text of {}", pdf_path.display()))?;
    // R22: the ruled lines tell which columns a merged heading or value spans.
    let rules = extract_pdf_rules(&bytes);
    if boxes.iter().all(|b| b.text.trim().is_empty()) {
        bail!(
            "{} has no text to read: it may be a scanned picture. Only PDFs with a text layer can be imported.",
            pdf_path.display()
        );
    }
    let page_sizes = pdf_page_sizes(&bytes);
    let pages = page_sizes.keys().copied().max().unwrap_or(0).max(boxes.iter().map(|b| b.page).max().unwrap_or(0));
    let issue = pdf_path.file_stem().and_then(|s| s.to_str()).unwrap_or("issue").to_string();
    let recipes = load_recipes_from(recipe_dirs)?;

    let mut page_texts: BTreeMap<usize, String> = BTreeMap::new();
    for b in &boxes {
        let e = page_texts.entry(b.page).or_default();
        e.push_str(&b.text);
        e.push(' ');
    }
    let page_texts: BTreeMap<usize, String> =
        page_texts.into_iter().map(|(p, t)| (p, normalize_pdf_text(&t).to_lowercase())).collect();

    let mut trials = Vec::with_capacity(recipes.len());
    for recipe in recipes {
        let needles: Vec<String> = recipe.anchors.iter().map(|a| normalize_pdf_text(a).to_lowercase()).collect();
        let mut best: Option<(usize, usize)> = None; // (page, anchors found)
        for (&p, text) in &page_texts {
            let found = needles.iter().filter(|n| text.contains(n.as_str())).count();
            if found > 0 && best.map_or(true, |(_, f)| found > f) {
                best = Some((p, found));
            }
        }
        let outcome = match best {
            Some((_, found)) if found == needles.len() => match crate::pdf_table_maker::with_page_rules(&rules, || run_recipe(&recipe, &boxes, &issue)) {
                Ok(res) => RecipeOutcome::Matched(res),
                Err(e) => RecipeOutcome::LayoutChanged(e.to_string()),
            },
            Some((p, _)) => {
                let text = &page_texts[&p];
                let missing = recipe
                    .anchors
                    .iter()
                    .zip(&needles)
                    .filter(|(_, n)| !text.contains(n.as_str()))
                    .map(|(a, _)| a.clone())
                    .collect();
                RecipeOutcome::NotFound { best_page: Some(p), missing }
            }
            None => RecipeOutcome::NotFound { best_page: None, missing: recipe.anchors.clone() },
        };
        trials.push(RecipeTrial { recipe, outcome });
    }
    Ok(PdfScan { path: pdf_path.to_path_buf(), issue, pages, page_sizes, boxes, rules, trials, recipe_dirs: recipe_dirs.to_vec() })
}
