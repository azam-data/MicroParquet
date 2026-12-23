//! OB3c: Paginated Report Studio — A4/Letter portrait & landscape paper reports,
//! flowing tables with repeated headers, live measure numbers in narrative text,
//! sections, auto-generated Table of Contents, and print-safe vector PDF export.
//!
//! R13: the running header (logo, title, as-of date) and footer (footer text, "Page n of N"), tables whose columns are
//! measured and split into parts when wider than the page, text that wraps to the page and runs onto the next one, and
//! charts drawn with the app's chart layout.

use crate::charts::data::ChartData;
use crate::charts::layout::{LayoutOpts, Measure};
use crate::charts::pdf::{add_fonts, draw_chart, ChartArea, PdfMeasure};
use crate::design::active_palette;
use crate::pdf_layout::{text_width_mm, wrap_text_mm, FontKind, PAD_MM};
use crate::report_text::{Rich, TextFont, TextFonts, TextFormat, TextItem, TextLay, TextLook, PX_PER_MM};
use anyhow::{bail, Context, Result};
use printpdf::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PaperSize {
    #[default]
    A4,
    Letter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Orientation {
    #[default]
    Portrait,
    Landscape,
}

impl PaperSize {
    /// Returns `(width_mm, height_mm)` for the given orientation.
    pub fn dims_mm(self, orientation: Orientation) -> (f32, f32) {
        let (w, h) = match self {
            PaperSize::A4 => (210.0_f32, 297.0_f32),
            PaperSize::Letter => (215.9_f32, 279.4_f32),
        };
        match orientation {
            Orientation::Portrait => (w, h),
            Orientation::Landscape => (h, w),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ReportBlock {
    SectionHeading {
        title: String,
        subtitle: Option<String>,
        /// v6 U3: the formatting of the title.
        #[serde(default)]
        format: TextFormat,
    },
    /// Paragraph supporting `{{measure_key}}` live number placeholders.
    Narrative {
        template: String,
        #[serde(default)]
        format: TextFormat,
    },
    /// Horizontal strip of KPI callouts `(label, value_template, delta_opt)`.
    KpiStrip {
        items: Vec<(String, String, Option<String>)>,
    },
    /// Flowing data table that splits across pages and repeats `headers` on every continuation page.
    FlowTable {
        title: String,
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
        /// R13: per column, whether its values are right-aligned (numbers). A column past the end is left-aligned.
        #[serde(default)]
        right: Vec<bool>,
        /// R13: the leading label columns, repeated in every part when the table is wider than the page.
        #[serde(default)]
        label_cols: usize,
        /// R13: a line under the table (the pivot's notes).
        #[serde(default)]
        note: Option<String>,
    },
    /// R13: a chart, drawn with the app's chart layout (the screen's). Never saved: its numbers come from the engine.
    #[serde(skip)]
    Chart {
        chart: Box<ChartData>,
        divisor: f64,
        decimals: usize,
        unit: String,
    },
    /// R14: an extended chart form (Combo, Funnel, Radar, Pareto, Slope), drawn with the same layout as its dashboard tile.
    /// Never saved: its numbers come from the engine.
    #[serde(skip)]
    Extended {
        data: Box<crate::charts::extended::ExtendedData>,
        title: String,
    },
    PageBreak,
    /// v6 R1: a boxed paragraph (with marks and live tokens): `accent` is the callout (tinted, a bar at the left), else a
    /// plain box (one column of a "2 columns" block).
    Callout {
        template: String,
        accent: bool,
        #[serde(default)]
        format: TextFormat,
    },
    /// v6 R1: two signature lines with the names under them.
    SignOff {
        prepared_by: String,
        approved_by: String,
        date: String,
    },
    /// Freeform layout: blocks side by side on one line, each a share of the page's width. A row with one block is a block
    /// narrower than the page (it may still run onto the next page); a row of two or more blocks stays on one page.
    Row {
        cells: Vec<RowCell>,
    },
}

/// Freeform layout: one block of a row and its share of the page's width.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RowCell {
    /// Percent of the page's content width (20 to 100).
    pub width_pct: u8,
    pub block: ReportBlock,
    /// Height of the block in mm, the room under it included. 0 (a report saved before): as tall as its content. A chart is
    /// drawn to this height; text, KPI strips and tables take at least this much room (their content is never cut).
    #[serde(default)]
    pub height_mm: f32,
    /// The block takes the height of the tallest block on its line (a chart grows to it).
    #[serde(default)]
    pub same_height: bool,
}

impl RowCell {
    /// A block of `width_pct` percent of the page with the height of its content.
    pub fn new(width_pct: u8, block: ReportBlock) -> Self {
        RowCell { width_pct, block, height_mm: 0.0, same_height: false }
    }
}

/// Freeform layout: the room between two blocks of a row, in mm.
pub const ROW_GAP_MM: f32 = 5.0;

/// Freeform layout: where each block of a row starts (mm from the left margin) and how wide it is, for blocks of
/// `widths_pct` percent of a page `content_w` mm wide. The gaps between them come out of the blocks' widths.
pub fn row_cells_mm(widths_pct: &[u8], content_w: f32, gap: f32) -> Vec<(f32, f32)> {
    let n = widths_pct.len().max(1) as f32;
    let mut x = 0.0_f32;
    widths_pct
        .iter()
        .map(|&p| {
            let w = (content_w * p.min(100) as f32 / 100.0 - gap * (n - 1.0) / n).max(1.0);
            let at = (x, w);
            x += w + gap;
            at
        })
        .collect()
}

/// How a refusal names a block ("The table 'By branch'").
fn block_name(b: &ReportBlock) -> String {
    match b {
        ReportBlock::SectionHeading { title, .. } => format!("The heading '{title}'"),
        ReportBlock::Narrative { .. } => "A text block".to_string(),
        ReportBlock::KpiStrip { .. } => "A KPI strip".to_string(),
        ReportBlock::FlowTable { title, .. } => format!("The table '{title}'"),
        ReportBlock::Chart { chart, .. } => format!("The chart '{}'", crate::charts::layout::chart_title(chart)),
        ReportBlock::Extended { title, .. } => format!("The chart '{title}'"),
        ReportBlock::PageBreak => "A page break".to_string(),
        ReportBlock::Callout { accent: true, .. } => "A callout".to_string(),
        ReportBlock::Callout { .. } => "A column of text".to_string(),
        ReportBlock::SignOff { .. } => "The sign-off".to_string(),
        ReportBlock::Row { .. } => "A row of blocks".to_string(),
    }
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReportDocument {
    pub title: String,
    pub subtitle: String,
    /// The words at the right of the running header ("As of 31 Oct 2026"); empty: none.
    pub as_of: String,
    /// The words at the left of the footer; `None` or empty: none.
    pub confidentiality: Option<String>,
    pub paper: PaperSize,
    pub orientation: Orientation,
    pub margin_mm: f32,
    pub include_toc: bool,
    pub blocks: Vec<ReportBlock>,
    /// R13: the logo at the left of the running header (PNG or JPEG bytes).
    #[serde(skip)]
    pub logo: Option<Vec<u8>>,
    /// R13: "Page n of N" at the right of the footer.
    #[serde(default = "yes")]
    pub page_numbers: bool,
    /// v6 R1: the word written large and faint across every page ("CONFIDENTIAL"); `None`: none.
    #[serde(skip)]
    pub watermark: Option<String>,
}

impl Default for ReportDocument {
    fn default() -> Self {
        Self {
            title: "Executive Report".into(),
            subtitle: String::new(),
            as_of: String::new(),
            confidentiality: None,
            paper: PaperSize::A4,
            orientation: Orientation::Portrait,
            margin_mm: 14.0,
            include_toc: true,
            blocks: Vec::new(),
            logo: None,
            page_numbers: true,
            watermark: None,
        }
    }
}

/// Resolves `{{key}}` live-measure tokens in `template` using `live_values`.
/// Returns `(resolved_text, missing_keys)`.
pub fn resolve_live_text(template: &str, live_values: &HashMap<String, String>) -> (String, Vec<String>) {
    let mut out = String::with_capacity(template.len());
    let mut missing = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find("}}") {
            let key = after[..end].trim();
            if let Some(val) = live_values.get(key) {
                out.push_str(val);
            } else {
                missing.push(key.to_string());
                out.push_str("[missing:");
                out.push_str(key);
                out.push(']');
            }
            rest = &after[end + 2..];
        } else {
            out.push_str("{{");
            rest = after;
        }
    }
    out.push_str(rest);
    (out, missing)
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlacedElement {
    Toc { entries: Vec<(String, usize)> },
    Heading { subtitle: Option<String>, part: TextPart },
    /// Text wrapped to the page's width (a long text is cut at a line and goes on in the next page's paragraph): its words as
    /// the reader sees them, and its placed lines.
    Paragraph { text: String, part: TextPart },
    KpiRow { items: Vec<(String, String, Option<String>)> },
    /// A part of a table on one page: its columns' widths (mm) and alignment, the header and the rows that fit.
    TableSlice { title: String, headers: Vec<String>, rows: Vec<Vec<String>>, is_continuation: bool, widths: Vec<f32>, right: Vec<bool> },
    /// A small line under a table.
    Note { text: String },
    Chart { chart: Box<ChartData>, divisor: f64, decimals: usize, unit: String, height_mm: f32 },
    /// R14: an extended chart form, drawn with the layout of its dashboard tile.
    Extended { data: Box<crate::charts::extended::ExtendedData>, title: String, height_mm: f32 },
    /// Freeform layout: blocks side by side, each in its own column; the row takes `height_mm` of the page.
    Row { cells: Vec<PlacedCell>, height_mm: f32 },
    /// v6 R1: a boxed paragraph, `height_mm` with its padding.
    Callout { part: TextPart, accent: bool, height_mm: f32 },
    /// v6 R1: the sign-off lines.
    SignOff { prepared_by: String, approved_by: String, date: String },
}

/// v6 U3: some lines of a formatted text, placed as the page on screen places them.
#[derive(Clone, Debug, PartialEq)]
pub struct TextPart {
    pub lay: std::sync::Arc<TextLay>,
    pub rows: std::ops::Range<usize>,
}

impl TextPart {
    fn whole(lay: TextLay) -> TextPart {
        let rows = 0..lay.rows.len();
        TextPart { lay: std::sync::Arc::new(lay), rows }
    }

    fn lines(&self) -> &[crate::report_text::TextRow] {
        self.lay.rows.get(self.rows.clone()).unwrap_or_default()
    }

    /// Where its first line starts in the whole text, and how tall its lines are (pixels).
    fn top_and_height(&self) -> (f32, f32) {
        match (self.lines().first(), self.lines().last()) {
            (Some(a), Some(b)) => (a.top, b.bottom - a.top),
            _ => (0.0, 0.0),
        }
    }

    fn height_mm(&self) -> f32 {
        self.top_and_height().1 / PX_PER_MM
    }
}

/// Freeform layout: one column of a placed row: where it starts (mm from the left margin), how wide it is, what it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedCell {
    pub left_mm: f32,
    pub width_mm: f32,
    pub elements: Vec<PlacedElement>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaginatedPage {
    pub page_number: usize,
    pub elements: Vec<PlacedElement>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaginatedReport {
    pub pages: Vec<PaginatedPage>,
    pub toc_entries: Vec<(String, usize)>,
    pub repeated_table_headers: usize,
    pub missing_live_keys: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportPdfStats {
    pub page_count: usize,
    pub repeated_table_headers: usize,
    pub toc_sections: usize,
    pub missing_live_keys: Vec<String>,
    /// R13: charts drawn in the PDF.
    pub charts: usize,
    /// R13: charts that printed their message instead of the plot (too small, no data), with why.
    pub chart_problems: Vec<String>,
}

/// The running header's height: logo, title and as-of date, and the rule under them.
pub const REPORT_HEADER_MM: f32 = 14.0;
/// Room kept above the footer line.
const FOOTER_GAP_MM: f32 = 4.0;
/// The report's page margin: where the words of a block start on the page on screen (its padding and the block's).
pub const REPORT_MARGIN_MM: f32 = (37.5 + (21.875 + 6.25) * 0.5) / PX_PER_MM;
/// The room under a block of text: the gap between two blocks on screen, with their padding.
const PARA_GAP_MM: f32 = (12.5 + 2.0 * 4.6875) / PX_PER_MM;
const TABLE_PT: f32 = 8.0;
/// v6 R1: the room inside a callout, on each side (the prototype's p-3.5), and its bar at the left (border-l-4).
const CALLOUT_PAD_MM: f32 = 10.9375 / PX_PER_MM;
const CALLOUT_BAR_MM: f32 = 4.0 / PX_PER_MM;
/// The room inside a box of the 2-column block, above and below its words and beside them (its words are as wide as on screen).
const COLUMN_PAD_MM: f32 = 10.375 / PX_PER_MM;
const COLUMN_SIDE_MM: f32 = 8.8 / PX_PER_MM;
/// v6 R1: the sign-off: the rule, the signature lines and the names under them.
pub const SIGNOFF_MM: f32 = 26.0;
/// v6 R1: the watermark across each page: its size and angle (the prototype's .rep-watermark: 86 px, -32 degrees).
const WATERMARK_PT: f32 = 64.0;
const WATERMARK_DEG: f32 = 32.0;

/// v6 R1: where the words of a callout (`accent`) or of a column box start in it, and how much width they lose to its padding.
fn box_inset_mm(accent: bool) -> (f32, f32) {
    if accent {
        (CALLOUT_BAR_MM + CALLOUT_PAD_MM, CALLOUT_BAR_MM + 2.0 * CALLOUT_PAD_MM)
    } else {
        (COLUMN_SIDE_MM, 2.0 * COLUMN_SIDE_MM)
    }
}
/// A section's subtitle, under its heading.
const SUBTITLE_MM: f32 = 5.5;
const TABLE_TITLE_MM: f32 = 6.5;
const TABLE_HEAD_MM: f32 = 6.0;
/// One table row.
pub const REPORT_ROW_MM: f32 = 5.0;
const TABLE_GAP_MM: f32 = 3.0;
const NOTE_PT: f32 = 7.5;
const NOTE_LINE_MM: f32 = 3.8;
/// A text column (a label) is at most this wide; a longer label is cut with "...". Numbers are never cut.
const TEXT_COL_MAX_MM: f32 = 70.0;
const MIN_COL_MM: f32 = 10.0;
const ELLIPSIS: &str = "...";

/// `text` cut with "..." so it is at most `max_mm` wide.
fn cut_to(text: &str, max_mm: f32, pt: f32, font: FontKind) -> String {
    if text_width_mm(text, pt, font) <= max_mm {
        return text.to_string();
    }
    let room = max_mm - text_width_mm(ELLIPSIS, pt, font);
    let mut out = String::new();
    for c in text.chars() {
        out.push(c);
        if text_width_mm(&out, pt, font) > room {
            out.pop();
            break;
        }
    }
    format!("{}{}", out.trim_end(), ELLIPSIS)
}

/// The width of each column of a table (mm, padding included) and its cells, with labels longer than
/// `TEXT_COL_MAX_MM` cut. Numbers (right-aligned columns) are never cut.
pub fn measure_table(headers: &[String], rows: &[Vec<String>], right: &[bool]) -> (Vec<f32>, Vec<String>, Vec<Vec<String>>) {
    let n = headers.len();
    let is_right = |c: usize| right.get(c).copied().unwrap_or(false);
    let cap = TEXT_COL_MAX_MM - 2.0 * PAD_MM;
    let heads: Vec<String> = headers.iter().map(|h| cut_to(h, cap, TABLE_PT, FontKind::Bold)).collect();
    let mut widths: Vec<f32> = heads.iter().map(|h| text_width_mm(h, TABLE_PT, FontKind::Bold)).collect();
    let mut cells = Vec::with_capacity(rows.len());
    for r in rows {
        let mut line = Vec::with_capacity(n);
        for (c, w) in widths.iter_mut().enumerate() {
            let s = r.get(c).cloned().unwrap_or_default();
            let s = if is_right(c) { s } else { cut_to(&s, cap, TABLE_PT, FontKind::Regular) };
            *w = w.max(text_width_mm(&s, TABLE_PT, FontKind::Regular));
            line.push(s);
        }
        cells.push(line);
    }
    let widths = widths.into_iter().map(|w| (w + 2.0 * PAD_MM).max(MIN_COL_MM)).collect();
    (widths, heads, cells)
}

/// The columns of each part of a table no wider than `room_mm`: the label columns, then as many other columns as fit.
/// A table that fits is one part.
pub fn column_parts(title: &str, widths: &[f32], label_cols: usize, room_mm: f32) -> Result<Vec<Vec<usize>>> {
    let n = widths.len();
    if widths.iter().sum::<f32>() <= room_mm || n == 0 {
        return Ok(vec![(0..n).collect()]);
    }
    let labels: Vec<usize> = (0..label_cols.min(n)).collect();
    let label_w: f32 = labels.iter().map(|&c| widths[c]).sum();
    let mut parts = Vec::new();
    let mut cur = labels.clone();
    let mut cur_w = label_w;
    for (c, &w) in widths.iter().enumerate().skip(labels.len()) {
        if cur_w + w > room_mm && cur.len() > labels.len() {
            parts.push(std::mem::replace(&mut cur, labels.clone()));
            cur_w = label_w;
        }
        if cur_w + w > room_mm {
            bail!(
                "The table '{}' is too wide for the page even one column at a time ({:.0} mm with its row labels; the page has {:.0} mm). Pick A4 Landscape, or fewer row fields.",
                title,
                cur_w + w,
                room_mm
            );
        }
        cur.push(c);
        cur_w += w;
    }
    if cur.len() > labels.len() || parts.is_empty() {
        if cur_w > room_mm {
            bail!("The table '{}' has row labels wider than the page ({:.0} mm; the page has {:.0} mm). Pick A4 Landscape, or fewer row fields.", title, cur_w, room_mm);
        }
        parts.push(cur);
    }
    Ok(parts)
}

/// The room under a chart in the PDF (mm); a block's height includes it.
const CHART_GAP_MM: f32 = 4.0;
/// The shortest a chart is drawn (mm).
const MIN_CHART_MM: f32 = 10.0;

/// The fixed height of a block of a row (mm; 0 when it is as tall as its content). Refused when a page can't hold it.
fn cell_height_mm(cell: &RowCell, body_h: f32) -> Result<f32> {
    let h = cell.height_mm.max(0.0);
    if h > body_h {
        bail!("{} is set to {:.0} mm tall, but a page has room for {:.0} mm. Make it shorter (or set its height to Auto).", block_name(&cell.block), h, body_h);
    }
    Ok(h)
}

/// The height a chart takes on a page `content_w` wide with `body_h` of room, `tall` times the usual height.
pub fn chart_height_mm(content_w: f32, body_h: f32, tall: f32) -> f32 {
    (content_w * CHART_RATIO * tall).min(body_h - 4.0).max(40.0)
}

/// A chart block's height for its width, when its height is left to the app.
pub const CHART_RATIO: f32 = 0.55;
/// The lying bars that fit well in a chart of the usual height; a chart with more is taller, up to `CHART_TALLEST` times.
const CHART_BARS: f32 = 12.0;
const CHART_TALLEST: f32 = 2.0;

/// How many times the usual height a chart is, so that many lying bars are not squeezed thin: the page and the PDF both use it.
pub fn chart_tall(chart: &ChartData) -> f32 {
    use crate::charts::visual::{type_of, VisualType};
    match type_of(&chart.spec) {
        Some(VisualType::Bar) | Some(VisualType::Bullet) => (chart.categories.len() as f32 / CHART_BARS).clamp(1.0, CHART_TALLEST),
        _ => 1.0,
    }
}

/// Lays out blocks on pages: what is on the page being filled, how much of it is used, and the pages already full.
struct Flow<'a> {
    fonts: &'a TextFonts,
    live: &'a HashMap<String, String>,
    content_w: f32,
    body_h: f32,
    toc_offset: usize,
    pages: Vec<PaginatedPage>,
    /// The room each full page used, by page.
    heights: Vec<f32>,
    cur: Vec<PlacedElement>,
    used: f32,
    toc: Vec<(String, usize)>,
    repeated: usize,
    missing: Vec<String>,
    /// Height a chart is drawn at (mm), when the block has a fixed height; else the chart's own proportion.
    chart_h: Option<f32>,
}

impl<'a> Flow<'a> {
    fn new(fonts: &'a TextFonts, live: &'a HashMap<String, String>, content_w: f32, body_h: f32, toc_offset: usize) -> Self {
        Flow { fonts, live, content_w, body_h, toc_offset, pages: Vec::new(), heights: Vec::new(), cur: Vec::new(), used: 0.0, toc: Vec::new(), repeated: 0, missing: Vec::new(), chart_h: None }
    }

    /// `text` with its marks, tokens and formatting, placed as the page on screen places it, `w_mm` wide.
    fn lay_text(&mut self, text: &str, format: &TextFormat, look: &TextLook, w_mm: f32) -> TextLay {
        let mut rich = Rich::shown(text, format, self.live);
        self.missing.append(&mut rich.missing);
        self.fonts.lay(&rich, look, w_mm.max(1.0) * PX_PER_MM)
    }

    fn page_no(&self) -> usize {
        self.pages.len() + 1 + self.toc_offset
    }

    fn flush(&mut self) {
        if !self.cur.is_empty() {
            let page_number = self.page_no();
            self.pages.push(PaginatedPage { page_number, elements: std::mem::take(&mut self.cur) });
            self.heights.push(self.used);
        }
        self.used = 0.0;
    }

    fn place(&mut self, block: &ReportBlock) -> Result<()> {
        match block {
            ReportBlock::Row { cells } if cells.len() == 1 => self.place_narrow(&cells[0])?,
            ReportBlock::Row { cells } => self.place_row(cells)?,
            ReportBlock::PageBreak => {
                self.flush();
            }
            ReportBlock::SectionHeading { title, subtitle, format } => {
                let part = TextPart::whole(self.lay_text(title, format, &TextLook::HEADING, self.content_w));
                let need = part.height_mm() + PARA_GAP_MM + if subtitle.is_some() { SUBTITLE_MM } else { 0.0 };
                if self.used + need > self.body_h {
                    self.flush();
                }
                let pno = self.page_no();
                self.toc.push((title.clone(), pno));
                self.cur.push(PlacedElement::Heading { subtitle: subtitle.clone(), part });
                self.used += need;
            }
            ReportBlock::Narrative { template, format } => {
                if template.trim().is_empty() {
                    return Ok(());
                }
                // R13: wrapped to the page's width; what does not fit goes on at the top of the next page
                let lay = std::sync::Arc::new(self.lay_text(template, format, &TextLook::BODY, self.content_w));
                let n = lay.rows.len();
                let mut i = 0usize;
                while i < n {
                    let room = (self.body_h - self.used - PARA_GAP_MM) * PX_PER_MM;
                    let top = lay.rows.get(i).map_or(0.0, |r| r.top);
                    let mut fit = lay.rows.iter().skip(i).take_while(|r| r.bottom - top <= room).count();
                    if fit == 0 {
                        if !self.cur.is_empty() {
                            self.flush();
                            continue;
                        }
                        fit = 1;
                    }
                    let part = TextPart { lay: lay.clone(), rows: i..(i + fit).min(n) };
                    self.used += part.height_mm() + PARA_GAP_MM;
                    let text = part.lines().iter().map(|r| r.words.trim_end()).collect::<Vec<_>>().join("\n");
                    self.cur.push(PlacedElement::Paragraph { text, part });
                    i += fit;
                    if i < n {
                        self.flush();
                    }
                }
            }
            ReportBlock::Callout { template, accent, format } => {
                let (look, pad) = if *accent { (TextLook::CALLOUT, CALLOUT_PAD_MM) } else { (TextLook::COLUMN, COLUMN_PAD_MM) };
                let part = TextPart::whole(self.lay_text(template, format, &look, self.content_w - box_inset_mm(*accent).1));
                let height_mm = part.height_mm() + 2.0 * pad;
                if self.used + height_mm + PARA_GAP_MM > self.body_h {
                    self.flush();
                }
                self.cur.push(PlacedElement::Callout { part, accent: *accent, height_mm });
                self.used += height_mm + PARA_GAP_MM;
            }
            ReportBlock::SignOff { prepared_by, approved_by, date } => {
                if self.used + SIGNOFF_MM > self.body_h {
                    self.flush();
                }
                self.cur.push(PlacedElement::SignOff { prepared_by: prepared_by.clone(), approved_by: approved_by.clone(), date: date.clone() });
                self.used += SIGNOFF_MM;
            }
            ReportBlock::KpiStrip { items } => {
                let need = 22.0_f32;
                if self.used + need > self.body_h {
                    self.flush();
                }
                let mut resolved_items = Vec::with_capacity(items.len());
                for (lbl, v_tpl, d_opt) in items {
                    let (rv, mut miss) = resolve_live_text(v_tpl, self.live);
                    self.missing.append(&mut miss);
                    let rd = d_opt.as_ref().map(|dt| {
                        let (r, mut m) = resolve_live_text(dt, self.live);
                        self.missing.append(&mut m);
                        r
                    });
                    resolved_items.push((lbl.clone(), rv, rd));
                }
                self.cur.push(PlacedElement::KpiRow { items: resolved_items });
                self.used += need;
            }
            ReportBlock::FlowTable { title, headers, rows, right, label_cols, note } => {
                // R13: columns measured; a table wider than the page goes in parts, each with the row labels again
                let (widths, heads, cells) = measure_table(headers, rows, right);
                let parts = column_parts(title, &widths, *label_cols, self.content_w)?;
                let n_parts = parts.len();
                for (pi, cols) in parts.iter().enumerate() {
                    let ptitle = if n_parts > 1 {
                        let first = cols.get((*label_cols).min(cols.len().saturating_sub(1))).copied().unwrap_or(0);
                        let last = cols.last().copied().unwrap_or(0);
                        format!(
                            "{} (part {} of {}: columns {} to {})",
                            title,
                            pi + 1,
                            n_parts,
                            heads.get(first).map(String::as_str).unwrap_or(""),
                            heads.get(last).map(String::as_str).unwrap_or("")
                        )
                    } else {
                        title.clone()
                    };
                    let p_widths: Vec<f32> = cols.iter().map(|&c| widths[c]).collect();
                    let p_right: Vec<bool> = cols.iter().map(|&c| right.get(c).copied().unwrap_or(false)).collect();
                    let p_heads: Vec<String> = cols.iter().map(|&c| heads[c].clone()).collect();
                    let overhead = TABLE_TITLE_MM + TABLE_HEAD_MM + TABLE_GAP_MM;
                    let mut start = 0usize;
                    let mut cont = false;
                    loop {
                        if self.used + overhead + REPORT_ROW_MM > self.body_h {
                            self.flush();
                        }
                        let fit = (((self.body_h - self.used - overhead) / REPORT_ROW_MM).floor().max(0.0) as usize).max(1);
                        let end = (start + fit).min(cells.len());
                        if cont {
                            self.repeated += 1;
                        }
                        self.cur.push(PlacedElement::TableSlice {
                            title: if cont { format!("{ptitle} (continued)") } else { ptitle.clone() },
                            headers: p_heads.clone(),
                            rows: cells[start..end].iter().map(|r| cols.iter().map(|&c| r[c].clone()).collect()).collect(),
                            is_continuation: cont,
                            widths: p_widths.clone(),
                            right: p_right.clone(),
                        });
                        self.used += overhead + (end - start) as f32 * REPORT_ROW_MM;
                        start = end;
                        if start >= cells.len() {
                            break;
                        }
                        self.flush();
                        cont = true;
                    }
                }
                if let Some(note) = note.as_ref().filter(|n| !n.trim().is_empty()) {
                    let lines = wrap_text_mm(note, self.content_w, NOTE_PT, FontKind::Regular).len().max(1);
                    let need = lines as f32 * NOTE_LINE_MM + 2.0;
                    if self.used + need > self.body_h {
                        self.flush();
                    }
                    self.cur.push(PlacedElement::Note { text: note.clone() });
                    self.used += need;
                }
            }
            ReportBlock::Chart { chart, divisor, decimals, unit } => {
                let h = self.chart_h.map(|h| h.min(self.body_h - 4.0)).unwrap_or_else(|| chart_height_mm(self.content_w, self.body_h, chart_tall(chart)));
                let need = h + 4.0;
                if self.used + need > self.body_h {
                    self.flush();
                }
                self.cur.push(PlacedElement::Chart { chart: chart.clone(), divisor: *divisor, decimals: *decimals, unit: unit.clone(), height_mm: h });
                self.used += need;
            }
            ReportBlock::Extended { data, title } => {
                let h = self.chart_h.map(|h| h.min(self.body_h - 4.0)).unwrap_or_else(|| chart_height_mm(self.content_w, self.body_h, 1.0));
                let need = h + 4.0;
                if self.used + need > self.body_h {
                    self.flush();
                }
                self.cur.push(PlacedElement::Extended { data: data.clone(), title: title.clone(), height_mm: h });
                self.used += need;
            }
        }
        Ok(())
    }

    /// Freeform layout: one block narrower than the page, at the left. It flows as a full-width block does (a long table
    /// or text runs onto the next page), in its own width; each page's part of it is a one-column row.
    fn place_narrow(&mut self, cell: &RowCell) -> Result<()> {
        let w = row_cells_mm(&[cell.width_pct], self.content_w, ROW_GAP_MM).first().map(|c| c.1).unwrap_or(self.content_w);
        let want_h = cell_height_mm(cell, self.body_h)?;
        if want_h > 0.0 && self.used + want_h > self.body_h {
            self.flush();
        }
        let (start_page, start_idx, start_used) = (self.pages.len(), self.cur.len(), self.used);
        let full_w = self.content_w;
        self.content_w = w;
        self.chart_h = (want_h > 0.0).then(|| (want_h - CHART_GAP_MM).max(MIN_CHART_MM));
        let placed = self.place(&cell.block);
        self.content_w = full_w;
        self.chart_h = None;
        placed.map_err(|e| anyhow::anyhow!("{e} (It is in a block {}% of the page wide: make the block wider.)", cell.width_pct))?;
        if want_h > 0.0 && self.pages.len() == start_page {
            // a fixed height is the room the block takes, at least
            self.used = self.used.max(start_used + want_h);
        }
        let wrap = |elements: Vec<PlacedElement>, height_mm: f32| PlacedElement::Row { cells: vec![PlacedCell { left_mm: 0.0, width_mm: w, elements }], height_mm };
        for k in start_page..self.pages.len() {
            let from = if k == start_page { start_idx } else { 0 };
            let h = self.heights.get(k).copied().unwrap_or(0.0) - if k == start_page { start_used } else { 0.0 };
            let page = &mut self.pages[k];
            let part: Vec<PlacedElement> = page.elements.drain(from.min(page.elements.len())..).collect();
            if !part.is_empty() {
                page.elements.push(wrap(part, h.max(0.0)));
            }
        }
        let from = if self.pages.len() == start_page { start_idx } else { 0 };
        let h = self.used - if self.pages.len() == start_page { start_used } else { 0.0 };
        let part: Vec<PlacedElement> = self.cur.drain(from.min(self.cur.len())..).collect();
        if !part.is_empty() {
            self.cur.push(wrap(part, h.max(0.0)));
        }
        Ok(())
    }

    /// Freeform layout: one block of a row laid out on a page of its own, `w` mm wide. `height` (mm, 0: none) is the room it
    /// takes at least; a chart is drawn to it.
    fn lay_cell(fonts: &'a TextFonts, live: &'a HashMap<String, String>, body_h: f32, cell: &RowCell, w: f32, height: f32) -> Result<Flow<'a>> {
        let mut sub = Flow::new(fonts, live, w, body_h, 0);
        sub.chart_h = (height > 0.0).then(|| (height - CHART_GAP_MM).max(MIN_CHART_MM));
        sub.place(&cell.block).map_err(|e| anyhow::anyhow!("{e} (It is in a block {}% of the page wide, beside another block: make the block wider.)", cell.width_pct))?;
        sub.flush();
        if sub.pages.len() > 1 {
            bail!(
                "{} is too long for one page at {}% of the page's width, and a block beside another block can't run onto the next page. Give it a line of its own (it may then run onto the next page), or make it shorter.",
                block_name(&cell.block),
                cell.width_pct
            );
        }
        if let Some(h) = sub.heights.first_mut() {
            *h = h.max(height);
        }
        Ok(sub)
    }

    /// Freeform layout: blocks side by side. Each is laid out in its own width; the row is as tall as its tallest block and
    /// stays on one page (it starts a new page when it does not fit on this one).
    fn place_row(&mut self, cells: &[RowCell]) -> Result<()> {
        let pcts: Vec<u8> = cells.iter().map(|c| c.width_pct).collect();
        let geo = row_cells_mm(&pcts, self.content_w, ROW_GAP_MM);
        let mut subs = Vec::with_capacity(cells.len());
        for (cell, (_, w)) in cells.iter().zip(&geo) {
            subs.push(Self::lay_cell(self.fonts, self.live, self.body_h, cell, *w, cell_height_mm(cell, self.body_h)?)?);
        }
        let own_h = |sub: &Flow| sub.heights.first().copied().unwrap_or(0.0);
        let mut row_h = subs.iter().map(own_h).fold(0.0_f32, f32::max);
        // "same height": a block lays itself out again at the height of the tallest block of the line (a chart grows to it)
        for (k, cell) in cells.iter().enumerate() {
            if cell.same_height && row_h > own_h(&subs[k]) + 0.01 {
                let mut again = Self::lay_cell(self.fonts, self.live, self.body_h, cell, geo[k].1, row_h)?;
                again.toc = std::mem::take(&mut subs[k].toc);
                again.missing = std::mem::take(&mut subs[k].missing);
                subs[k] = again;
            }
        }
        row_h = subs.iter().map(own_h).fold(0.0_f32, f32::max);
        let mut placed = Vec::with_capacity(cells.len());
        let mut titles = Vec::new();
        for (sub, (left, w)) in subs.into_iter().zip(geo) {
            titles.extend(sub.toc.into_iter().map(|(t, _)| t));
            let mut missing = sub.missing;
            self.missing.append(&mut missing);
            placed.push(PlacedCell { left_mm: left, width_mm: w, elements: sub.pages.into_iter().next().map(|p| p.elements).unwrap_or_default() });
        }
        if self.used + row_h > self.body_h {
            self.flush();
        }
        let pno = self.page_no();
        self.toc.extend(titles.into_iter().map(|t| (t, pno)));
        self.cur.push(PlacedElement::Row { cells: placed, height_mm: row_h });
        self.used += row_h;
        Ok(())
    }
}

/// Lays out `doc` into concrete paginated pages with flowing tables (repeating headers on
/// continuation pages), resolved live numbers, and exact Table of Contents page numbers.
pub fn paginate_report(doc: &ReportDocument, live_values: &HashMap<String, String>) -> Result<PaginatedReport> {
    if doc.blocks.is_empty() {
        bail!("Report document has no content blocks.");
    }
    let (w_mm, h_mm) = doc.paper.dims_mm(doc.orientation);
    let content_w = w_mm - 2.0 * doc.margin_mm;
    let body_h_mm = (h_mm - 2.0 * doc.margin_mm - REPORT_HEADER_MM - FOOTER_GAP_MM).max(60.0);
    // Reserve page 1 for Table of Contents when enabled.
    let toc_offset = if doc.include_toc { 1usize } else { 0usize };
    let fonts = TextFonts::new();
    let mut flow = Flow::new(&fonts, live_values, content_w, body_h_mm, toc_offset);
    for block in &doc.blocks {
        flow.place(block)?;
    }
    flow.flush();
    let Flow { mut pages, toc: toc_entries, repeated: repeated_table_headers, missing: missing_live_keys, .. } = flow;

    if doc.include_toc {
        let toc_page = PaginatedPage {
            page_number: 1,
            elements: vec![PlacedElement::Toc {
                entries: toc_entries.clone(),
            }],
        };
        pages.insert(0, toc_page);
    }

    Ok(PaginatedReport {
        pages,
        toc_entries,
        repeated_table_headers,
        missing_live_keys,
    })
}

/// `c` laid on white paper at `alpha` (the prototype's tinted fills, such as bg-teal-50).
fn mix_on_white(c: crate::design::Rgb, alpha: f32) -> crate::design::Rgb {
    let m = |v: u8| (v as f32 * alpha + 255.0 * (1.0 - alpha)).round().clamp(0.0, 255.0) as u8;
    crate::design::Rgb { r: m(c.r), g: m(c.g), b: m(c.b) }
}

fn pdf_rgb(c: crate::design::Rgb) -> Color {
    Color::Rgb(printpdf::Rgb::new(
        c.r as f32 / 255.0,
        c.g as f32 / 255.0,
        c.b as f32 / 255.0,
        None,
    ))
}

fn pdf_ink(c: egui::Color32) -> Color {
    pdf_rgb(crate::design::Rgb { r: c.r(), g: c.g(), b: c.b() })
}

/// The logo as a JPEG for the PDF (a see-through PNG is laid on white paper), and its size in pixels.
fn logo_jpeg(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32)> {
    let img = ::image::load_from_memory(bytes).context("The report's logo could not be read. Pick the logo again in the report's header settings.")?.to_rgba8();
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 {
        bail!("The report's logo is an empty picture. Pick another logo.");
    }
    let mut rgb = ::image::RgbImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        let a = p[3] as f32 / 255.0;
        let on_white = |v: u8| (v as f32 * a + 255.0 * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
        rgb.put_pixel(x, y, ::image::Rgb([on_white(p[0]), on_white(p[1]), on_white(p[2])]));
    }
    let mut jpg = Vec::new();
    ::image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 92).encode_image(&rgb).context("The report's logo could not be prepared for the PDF.")?;
    Ok((jpg, w, h))
}

/// The logo's size on the page (mm): 9 mm high, at most 40 mm wide.
pub fn logo_size_mm(w_px: u32, h_px: u32) -> (f32, f32) {
    let ratio = w_px as f32 / h_px.max(1) as f32;
    let h = 9.0_f32;
    let w = (h * ratio).min(40.0);
    (w, w / ratio.max(f32::EPSILON))
}

/// Draws placed elements on one PDF page; counts the charts drawn and the ones that printed a message instead.
struct PdfDraw<'a> {
    pdf: &'a PdfDocumentReference,
    layer: PdfLayerReference,
    text_fonts: &'a mut HashMap<(TextFont, bool), IndirectFontRef>,
    fonts: &'a crate::charts::pdf::ChartPdfFonts,
    measure: &'a PdfMeasure,
    pal: crate::design::Palette,
    h_mm: f32,
    charts: usize,
    chart_problems: Vec<String>,
    page_number: usize,
}

impl PdfDraw<'_> {
    fn from_top(&self, top_mm: f32) -> Mm {
        Mm(self.h_mm - top_mm)
    }

    /// The width of words in the embedded font, in mm (right-aligned numbers end on the column's edge).
    fn text_w(&self, s: &str, pt: f32, bold: bool) -> f32 {
        self.measure.size(s, pt, bold).x * 25.4 / 72.0
    }

    fn hline(&self, x1: f32, x2: f32, top: f32, colour: crate::design::Rgb, pt: f32) {
        self.layer.set_outline_color(pdf_rgb(colour));
        self.layer.set_outline_thickness(pt);
        self.layer.add_line(Line { points: vec![(Point::new(Mm(x1), self.from_top(top)), false), (Point::new(Mm(x2), self.from_top(top)), false)], is_closed: false });
    }

    /// The PDF's own copy of a text font, embedded when it is first used.
    fn text_font(&mut self, font: TextFont, bold: bool) -> Result<IndirectFontRef> {
        if let Some(f) = self.text_fonts.get(&(font, bold)) {
            return Ok(f.clone());
        }
        let f = self.pdf.add_external_font(std::io::Cursor::new(font.bytes(bold))).with_context(|| format!("Could not embed the font {}", font.label()))?;
        self.text_fonts.insert((font, bold), f.clone());
        Ok(f)
    }

    /// v6 U3: lines of formatted text with their top left at `x`, `y`: each word where the page on screen has it.
    fn text_part(&mut self, part: &TextPart, x: f32, y: f32) -> Result<()> {
        let (top, _) = part.top_and_height();
        let mm = |px: f32| px / PX_PER_MM;
        for item in part.lines().iter().flat_map(|r| &r.items) {
            match item {
                TextItem::Fill { x0, x1, y0, y1, colour } => {
                    self.layer.set_fill_color(pdf_ink(*colour));
                    let r = printpdf::Rect::new(Mm(x + mm(*x0)), self.from_top(y + mm(y1 - top)), Mm(x + mm(*x1)), self.from_top(y + mm(y0 - top)));
                    self.layer.add_rect(r.with_mode(printpdf::path::PaintMode::Fill));
                }
                TextItem::Word { x: wx, baseline, text, font, bold, italic, size, tracking, colour } => {
                    let f = self.text_font(*font, *bold)?;
                    let pt = |px: f32| px / crate::report_text::PX_PER_PT;
                    let base = self.from_top(y + mm(baseline - top));
                    let slant = if *italic { crate::report_text::ITALIC_SLANT } else { 0.0 };
                    self.layer.set_fill_color(pdf_ink(*colour));
                    self.layer.begin_text_section();
                    self.layer.set_font(&f, pt(*size));
                    self.layer.set_character_spacing(pt(*tracking));
                    self.layer.set_text_matrix(TextMatrix::Raw([1.0, 0.0, slant, 1.0, (x + mm(*wx)) * 72.0 / 25.4, base.0 * 72.0 / 25.4]));
                    self.layer.write_text(text.as_str(), &f);
                    self.layer.set_character_spacing(0.0);
                    self.layer.end_text_section();
                }
            }
        }
        Ok(())
    }

    /// Draws `elem` in the column that starts `x` mm from the page's left edge and is `cw` mm wide, from `y` mm below the
    /// page's top; moves `y` below it.
    fn element(&mut self, elem: &PlacedElement, x: f32, cw: f32, y: &mut f32) -> Result<()> {
        match elem {
            PlacedElement::Toc { entries } => {
                self.layer.set_fill_color(pdf_rgb(self.pal.brand.brand));
                self.layer.use_text("Contents", 14.0, Mm(x), self.from_top(*y + 4.0), &self.fonts.semibold);
                *y += 12.0;
                for (sec, pno) in entries {
                    self.layer.set_fill_color(pdf_rgb(self.pal.text.primary));
                    self.layer.use_text(sec, 10.0, Mm(x + 2.0), self.from_top(*y + 3.0), &self.fonts.regular);
                    self.layer.set_fill_color(pdf_rgb(self.pal.text.secondary));
                    self.layer.use_text(
                        format!("Page {pno}"),
                        9.5,
                        Mm(x + cw - 18.0),
                        self.from_top(*y + 3.0),
                        &self.fonts.regular,
                    );
                    *y += 6.5;
                }
            }
            PlacedElement::Heading { subtitle, part } => {
                self.text_part(part, x, *y)?;
                *y += part.height_mm();
                if let Some(sub) = subtitle {
                    self.layer.set_fill_color(pdf_rgb(self.pal.text.secondary));
                    self.layer.use_text(sub, 9.0, Mm(x), self.from_top(*y + 3.0), &self.fonts.regular);
                    *y += SUBTITLE_MM;
                }
                *y += PARA_GAP_MM;
            }
            PlacedElement::Paragraph { part, .. } => {
                self.text_part(part, x, *y)?;
                *y += part.height_mm() + PARA_GAP_MM;
            }
            PlacedElement::Callout { part, accent, height_mm } => {
                let (fill, edge) = if *accent { (mix_on_white(self.pal.brand.brand, 0.06), self.pal.brand.brand) } else { (self.pal.surfaces.surface_sunken, self.pal.lines.border_subtle) };
                let rect = printpdf::Rect::new(Mm(x), self.from_top(*y + height_mm), Mm(x + cw), self.from_top(*y));
                self.layer.set_fill_color(pdf_rgb(fill));
                self.layer.add_rect(rect.with_mode(printpdf::path::PaintMode::Fill));
                if *accent {
                    self.layer.set_fill_color(pdf_rgb(edge));
                    self.layer.add_rect(printpdf::Rect::new(Mm(x), self.from_top(*y + height_mm), Mm(x + CALLOUT_BAR_MM), self.from_top(*y)).with_mode(printpdf::path::PaintMode::Fill));
                } else {
                    self.layer.set_outline_color(pdf_rgb(edge));
                    self.layer.set_outline_thickness(0.5);
                    self.layer.add_rect(printpdf::Rect::new(Mm(x), self.from_top(*y + height_mm), Mm(x + cw), self.from_top(*y)).with_mode(printpdf::path::PaintMode::Stroke));
                }
                self.text_part(part, x + box_inset_mm(*accent).0, *y + if *accent { CALLOUT_PAD_MM } else { COLUMN_PAD_MM })?;
                *y += height_mm + PARA_GAP_MM;
            }
            PlacedElement::SignOff { prepared_by, approved_by, date } => {
                let top = *y + 2.0;
                self.hline(x, x + cw, top, self.pal.lines.border_subtle, 0.5);
                let half = (cw - 8.0) / 2.0;
                for (k, (name, under)) in [(prepared_by, if date.trim().is_empty() { "Prepared".to_string() } else { format!("Prepared \u{b7} {}", date.trim()) }), (approved_by, "Approved".to_string())].into_iter().enumerate() {
                    let cx = x + k as f32 * (half + 8.0);
                    self.hline(cx, cx + half, top + 14.0, self.pal.text.tertiary, 0.5);
                    self.layer.set_fill_color(pdf_rgb(self.pal.text.primary));
                    self.layer.use_text(name.as_str(), 8.5, Mm(cx), self.from_top(top + 18.5), &self.fonts.semibold);
                    self.layer.set_fill_color(pdf_rgb(self.pal.text.secondary));
                    self.layer.use_text(under, 8.5, Mm(cx), self.from_top(top + 22.5), &self.fonts.regular);
                }
                *y += SIGNOFF_MM;
            }
            PlacedElement::KpiRow { items } => {
                let n = items.len().max(1);
                let cw = cw / n as f32;
                for (i, (lbl, val, delta)) in items.iter().enumerate() {
                    let x = x + i as f32 * cw;
                    self.layer.set_fill_color(pdf_rgb(self.pal.text.secondary));
                    self.layer.use_text(lbl, 8.5, Mm(x), self.from_top(*y + 3.0), &self.fonts.regular);
                    self.layer.set_fill_color(pdf_rgb(self.pal.text.primary));
                    self.layer.use_text(val, 14.0, Mm(x), self.from_top(*y + 10.0), &self.fonts.semibold);
                    if let Some(d) = delta {
                        self.layer.set_fill_color(pdf_rgb(self.pal.status.good.fg));
                        self.layer.use_text(d, 8.0, Mm(x), self.from_top(*y + 15.0), &self.fonts.regular);
                    }
                }
                *y += 22.0;
            }
            PlacedElement::TableSlice { title, headers, rows, widths, right, .. } => {
                self.layer.set_fill_color(pdf_rgb(self.pal.text.primary));
                self.layer.use_text(title, 9.5, Mm(x), self.from_top(*y + 4.0), &self.fonts.semibold);
                *y += TABLE_TITLE_MM;
                let table_w: f32 = widths.iter().sum();
                // where each column starts, and where a cell's text goes in it
                let lefts: Vec<f32> = widths.iter().scan(x, |x, w| {
                    let l = *x;
                    *x += w;
                    Some(l)
                }).collect();
                let at = |c: usize, s: &str, bold: bool| -> f32 {
                    if right.get(c).copied().unwrap_or(false) {
                        lefts[c] + widths[c] - PAD_MM - self.text_w(s, TABLE_PT, bold)
                    } else {
                        lefts[c] + PAD_MM
                    }
                };
                self.layer.set_fill_color(pdf_rgb(self.pal.surfaces.surface_sunken));
                self.layer.add_rect(printpdf::Rect::new(Mm(x), self.from_top(*y + TABLE_HEAD_MM), Mm(x + table_w), self.from_top(*y)).with_mode(printpdf::path::PaintMode::Fill));
                self.layer.set_fill_color(pdf_rgb(self.pal.text.primary));
                for (ci, h) in headers.iter().enumerate() {
                    self.layer.use_text(h, TABLE_PT, Mm(at(ci, h, true)), self.from_top(*y + 4.1), &self.fonts.semibold);
                }
                *y += TABLE_HEAD_MM;
                self.hline(x, x + table_w, *y, self.pal.lines.border_strong, 0.5);
                self.layer.set_fill_color(pdf_rgb(self.pal.text.primary));
                for row in rows {
                    for (ci, cell) in row.iter().enumerate().take(widths.len()) {
                        if !cell.is_empty() {
                            self.layer.use_text(cell, TABLE_PT, Mm(at(ci, cell, false)), self.from_top(*y + 3.6), &self.fonts.regular);
                        }
                    }
                    *y += REPORT_ROW_MM;
                }
                self.hline(x, x + table_w, *y + 0.6, self.pal.lines.border_subtle, 0.3);
                *y += TABLE_GAP_MM;
            }
            PlacedElement::Note { text } => {
                self.layer.set_fill_color(pdf_rgb(self.pal.text.secondary));
                for line in wrap_text_mm(text, cw, NOTE_PT, FontKind::Regular) {
                    self.layer.use_text(line, NOTE_PT, Mm(x), self.from_top(*y + 2.8), &self.fonts.regular);
                    *y += NOTE_LINE_MM;
                }
                *y += 2.0;
            }
            PlacedElement::Chart { chart, divisor, decimals, unit, height_mm } => {
                let opts = LayoutOpts { dark: false, divisor: *divisor, decimals: *decimals, unit: unit.clone(), bare: false, colours: None };
                let area = ChartArea { left_mm: x, top_mm: self.h_mm - *y, width_mm: cw, height_mm: *height_mm };
                let drawn = draw_chart(&self.layer, self.fonts, chart, &opts, area).context("A chart of the report could not be drawn on the PDF page")?;
                self.charts += 1;
                if let Some(msg) = drawn.message {
                    self.chart_problems.push(format!("page {}: {}", self.page_number, msg));
                }
                *y += height_mm + 4.0;
            }
            PlacedElement::Extended { data, title, height_mm } => {
                // the tile's layout, in points and always light, drawn over the same area a chart block takes
                let area = ChartArea { left_mm: x, top_mm: self.h_mm - *y, width_mm: cw, height_mm: *height_mm };
                let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(area.width_mm / (25.4 / 72.0), area.height_mm / (25.4 / 72.0)));
                let layout = crate::charts::extended::extended_layout(data, title, rect, false).map_err(anyhow::Error::msg).with_context(|| format!("The chart '{title}' could not be drawn on the PDF page"))?;
                crate::charts::pdf::draw_layout(&self.layer, self.fonts, &layout, area);
                self.charts += 1;
                *y += height_mm + 4.0;
            }
            PlacedElement::Row { cells, height_mm } => {
                for cell in cells {
                    let mut cy = *y;
                    for e in &cell.elements {
                        self.element(e, x + cell.left_mm, cell.width_mm, &mut cy)?;
                    }
                }
                *y += height_mm;
            }
        }
        Ok(())
    }
}

/// Exports `doc` to a print-safe vector PDF with embedded Source Sans 3 fonts, DS1 brand tokens,
/// running headers/footers (`Page n of N` + confidentiality), repeated table headers, and TOC.
pub fn export_report_pdf(
    doc: &ReportDocument,
    live_values: &HashMap<String, String>,
    out: &Path,
) -> Result<ReportPdfStats> {
    let paginated = paginate_report(doc, live_values)?;
    let (w_mm, h_mm) = doc.paper.dims_mm(doc.orientation);
    let m = doc.margin_mm;
    let pal = active_palette(false); // Print/PDF is always light mode

    let (pdf, p0, l0) = PdfDocument::new(doc.title.as_str(), Mm(w_mm), Mm(h_mm), "Layer 1");
    let fonts = add_fonts(&pdf)?;
    let mut text_fonts: HashMap<(TextFont, bool), IndirectFontRef> = HashMap::new();
    let measure = PdfMeasure::new();
    // the width of words in the embedded font, in mm (right-aligned numbers end on the column's edge)
    let text_w = |s: &str, pt: f32, bold: bool| -> f32 { measure.size(s, pt, bold).x * 25.4 / 72.0 };
    let logo = doc.logo.as_deref().map(logo_jpeg).transpose()?;
    let total_pages = paginated.pages.len();
    let content_w = w_mm - 2.0 * m;
    let mut charts = 0usize;
    let mut chart_problems = Vec::new();

    let from_top = |top_mm: f32| -> Mm { Mm(h_mm - top_mm) };
    let hline = |layer: &PdfLayerReference, x1: f32, x2: f32, top: f32, colour: crate::design::Rgb, pt: f32| {
        layer.set_outline_color(pdf_rgb(colour));
        layer.set_outline_thickness(pt);
        layer.add_line(Line { points: vec![(Point::new(Mm(x1), from_top(top)), false), (Point::new(Mm(x2), from_top(top)), false)], is_closed: false });
    };

    for (pi, page) in paginated.pages.iter().enumerate() {
        let (pg, ly) = if pi == 0 {
            (p0, l0)
        } else {
            pdf.add_page(Mm(w_mm), Mm(h_mm), "Layer 1")
        };
        let layer = pdf.get_page(pg).get_layer(ly);

        // Running header: logo, title, as-of date at the right, a brand rule under them
        let mut title_x = m;
        if let Some((jpg, pw, ph)) = &logo {
            let (lw, lh) = logo_size_mm(*pw, *ph);
            let x = ImageXObject { width: Px(*pw as usize), height: Px(*ph as usize), color_space: ColorSpace::Rgb, bits_per_component: ColorBits::Bit8, interpolate: true, image_data: jpg.clone(), image_filter: Some(ImageFilter::DCT), clipping_bbox: None, smask: None };
            let dpi = 300.0f32;
            let natural_w = *pw as f32 / dpi * 25.4;
            let natural_h = *ph as f32 / dpi * 25.4;
            let top = m + (9.0 - lh) / 2.0;
            Image::from(x).add_to_layer(layer.clone(), ImageTransform { translate_x: Some(Mm(m)), translate_y: Some(from_top(top + lh)), scale_x: Some(lw / natural_w), scale_y: Some(lh / natural_h), dpi: Some(dpi), ..Default::default() });
            title_x = m + lw + 3.0;
        }
        layer.set_fill_color(pdf_rgb(pal.text.primary));
        layer.use_text(&doc.title, 10.5, Mm(title_x), from_top(m + 6.0), &fonts.semibold);
        if !doc.as_of.is_empty() {
            layer.set_fill_color(pdf_rgb(pal.text.secondary));
            layer.use_text(&doc.as_of, 8.5, Mm(w_mm - m - text_w(&doc.as_of, 8.5, false)), from_top(m + 6.0), &fonts.regular);
        }
        hline(&layer, m, w_mm - m, m + REPORT_HEADER_MM - 3.5, pal.brand.brand, 0.8);
        if let Some(word) = doc.watermark.as_ref().filter(|w| !w.trim().is_empty()) {
            // v6 R1: the word across the middle of the page, faint, turned up from the left
            let pt = |mm: f32| mm * 72.0 / 25.4;
            let ww = text_w(word, WATERMARK_PT, true);
            let (cos, sin) = (WATERMARK_DEG.to_radians().cos(), WATERMARK_DEG.to_radians().sin());
            let (cx, cy) = (w_mm / 2.0 - ww / 2.0 * cos, h_mm / 2.0 - ww / 2.0 * sin);
            layer.set_fill_color(pdf_rgb(mix_on_white(pal.text.primary, 0.055)));
            layer.begin_text_section();
            layer.set_font(&fonts.semibold, WATERMARK_PT);
            layer.set_text_matrix(TextMatrix::TranslateRotate(Pt(pt(cx)), Pt(pt(cy)), WATERMARK_DEG));
            layer.write_text(word.as_str(), &fonts.semibold);
            layer.end_text_section();
        }

        let mut draw = PdfDraw { pdf: &pdf, text_fonts: &mut text_fonts, layer: layer.clone(), fonts: &fonts, measure: &measure, pal, h_mm, charts, chart_problems: std::mem::take(&mut chart_problems), page_number: page.page_number };
        let mut y = m + REPORT_HEADER_MM;
        for elem in &page.elements {
            draw.element(elem, m, content_w, &mut y)?;
        }
        charts = draw.charts;
        chart_problems = draw.chart_problems;

        // Running footer: footer text at the left, Page n of N at the right
        layer.set_fill_color(pdf_rgb(pal.text.secondary));
        if let Some(conf) = doc.confidentiality.as_ref().filter(|c| !c.trim().is_empty()) {
            layer.use_text(conf.trim(), 8.0, Mm(m), Mm(m - 4.0), &fonts.regular);
        }
        if doc.page_numbers {
            let pn = format!("Page {} of {}", page.page_number, total_pages);
            layer.use_text(&pn, 8.0, Mm(w_mm - m - text_w(&pn, 8.0, false)), Mm(m - 4.0), &fonts.regular);
        }
    }

    let tmp = out.with_extension("pdf.part");
    let f = std::fs::File::create(&tmp).with_context(|| format!("Cannot create {}", tmp.display()))?;
    pdf.save(&mut std::io::BufWriter::new(f)).context("Failed to write report PDF")?;
    std::fs::rename(&tmp, out).with_context(|| format!("Cannot rename {}", out.display()))?;

    Ok(ReportPdfStats {
        page_count: total_pages,
        repeated_table_headers: paginated.repeated_table_headers,
        toc_sections: paginated.toc_entries.len(),
        missing_live_keys: paginated.missing_live_keys,
        charts,
        chart_problems,
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// R12: the Report studio designer. A report is a list of blocks on A4 pages; a page break block ends a page. The design is
// saved in the project (`Project::report_design`). Text and KPI strips read live tokens (`{{Measure}}`), worked out by the
// data engine; tables and charts name a pivot tab or a chart tab of the project, whose numbers the engine works out.
// ---------------------------------------------------------------------------------------------------------------------

/// What a block of the report holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DesignBlockKind {
    Heading { text: String },
    /// Text with live tokens: `{{Measure}}`, `{{Measure band}}`, `{{row_count}}`, `{{col_count}}`.
    Text { template: String },
    /// One callout per measure, by name.
    KpiStrip { measures: Vec<String> },
    /// A pivot tab of the project, by project key.
    Table { tab: String },
    /// A chart tab of the project, by project key.
    Chart { tab: String },
    /// R14: an extended chart form sent from the Visuals library (it names its own table and columns).
    Extended { chart: crate::project::SavedExtendedChart },
    PageBreak,
    /// v6 R1: a tinted box of text (marks and live tokens as in a text block).
    Callout { text: String },
    /// v6 R1: two boxes of text side by side, always the page's full width.
    Columns { left: String, right: String },
    /// v6 R1: the signature lines at the end of a pack.
    SignOff { prepared_by: String, approved_by: String, date: String },
}

impl Default for DesignBlockKind {
    fn default() -> Self {
        DesignBlockKind::Text { template: String::new() }
    }
}

impl DesignBlockKind {
    /// The block's name in the designer ("Heading", "KPI strip", …).
    pub fn label(&self) -> &'static str {
        match self {
            DesignBlockKind::Heading { .. } => "Heading",
            DesignBlockKind::Text { .. } => "Text",
            DesignBlockKind::KpiStrip { .. } => "KPI strip",
            DesignBlockKind::Table { .. } => "Table",
            DesignBlockKind::Chart { .. } => "Chart",
            DesignBlockKind::Extended { .. } => "Chart",
            DesignBlockKind::PageBreak => "Page break",
            DesignBlockKind::Callout { .. } => "Callout",
            DesignBlockKind::Columns { .. } => "2 Columns",
            DesignBlockKind::SignOff { .. } => "Sign-Off",
        }
    }

    /// v6 R1: the block's slash command, as the insert menu shows it ("/h1").
    pub fn command(&self) -> &'static str {
        match self {
            DesignBlockKind::Heading { .. } => "/h1",
            DesignBlockKind::Text { .. } => "/text",
            DesignBlockKind::Callout { .. } => "/callout",
            DesignBlockKind::KpiStrip { .. } => "/kpi",
            DesignBlockKind::Columns { .. } => "/columns",
            DesignBlockKind::Table { .. } => "/table",
            DesignBlockKind::SignOff { .. } => "/signoff",
            DesignBlockKind::PageBreak => "/pagebreak",
            DesignBlockKind::Chart { .. } | DesignBlockKind::Extended { .. } => "/chart",
        }
    }

    /// v6 R1: a block that always takes the page's whole width on a line of its own.
    pub fn full_width_only(&self) -> bool {
        matches!(self, DesignBlockKind::PageBreak | DesignBlockKind::Columns { .. })
    }

    /// A new, empty block of each kind, in the order the insert menu offers them (the prototype's slash commands, then Chart).
    pub fn starters() -> [DesignBlockKind; 9] {
        [
            DesignBlockKind::Heading { text: String::new() },
            DesignBlockKind::Text { template: String::new() },
            DesignBlockKind::Callout { text: String::new() },
            DesignBlockKind::KpiStrip { measures: Vec::new() },
            DesignBlockKind::Columns { left: String::new(), right: String::new() },
            DesignBlockKind::Table { tab: String::new() },
            DesignBlockKind::SignOff { prepared_by: String::new(), approved_by: String::new(), date: String::new() },
            DesignBlockKind::PageBreak,
            DesignBlockKind::Chart { tab: String::new() },
        ]
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesignBlock {
    /// Stable within the report ("b1", "b2", …): the designer selects and the engine caches a block by it.
    pub id: String,
    pub kind: DesignBlockKind,
    /// Freeform layout: percent of the page's width (20 to 100, in steps of 5). 0 (a report saved before): the full width.
    pub width: u8,
    /// Freeform layout: the block sits to the right of the block before it, on the same line, while their widths add up to
    /// 100% at most.
    pub beside: bool,
    /// Height of the block in mm of the printed page. 0 (Auto, and a report saved before): as tall as its content. A chart is
    /// drawn to this height; text, KPI strips and tables take at least this much room.
    pub height_mm: u16,
    /// The block takes the height of the tallest block on its line (a chart grows to it).
    pub same_height: bool,
    /// v6 R1: the unit a table block shows its amounts in; `None`: the app's unit (the status bar's Units).
    pub unit: Option<crate::dashboard::ItemUnit>,
    /// v6 U3: the formatting of the block's text (a heading, text or callout; the left box of 2 Columns).
    pub format: TextFormat,
    /// v6 U3: the formatting of the right box of 2 Columns.
    pub format_right: TextFormat,
}

/// Freeform layout: the shortest a fixed block height can be, in mm.
pub const MIN_BLOCK_MM: u16 = 20;
/// Freeform layout: block heights snap to this step (mm).
pub const BLOCK_MM_STEP: u16 = 5;

/// Freeform layout: the narrowest a block can be, in percent of the page's width.
pub const MIN_BLOCK_PCT: u8 = 20;
/// Freeform layout: widths snap to this step (percent).
pub const BLOCK_PCT_STEP: u8 = 5;

impl DesignBlock {
    /// The block's share of the page's width, in percent. A page break is always the full width.
    pub fn width_pct(&self) -> u8 {
        if self.kind.full_width_only() || self.width == 0 || self.width >= 100 {
            100
        } else {
            self.width.max(MIN_BLOCK_PCT)
        }
    }
}

/// Freeform layout: where a dragged block is dropped, next to the block under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropSide {
    /// A line of its own above the target's line.
    Above,
    /// A line of its own below the target's line.
    Below,
    /// Beside the target, on its left.
    Left,
    /// Beside the target, on its right.
    Right,
}

/// `pct` snapped to the width step, and kept between the narrowest width and the full width.
pub fn snap_pct(pct: f32) -> u8 {
    let step = BLOCK_PCT_STEP as f32;
    ((pct / step).round() * step).clamp(MIN_BLOCK_PCT as f32, 100.0) as u8
}

/// `n` blocks sharing a line equally, in width steps (the first ones take what the steps leave over): 3 is 35, 35, 30.
fn equal_shares(n: usize) -> Vec<u8> {
    let n = n.max(1) as u32;
    let step = BLOCK_PCT_STEP as u32;
    let base = (100 / n / step) * step;
    let mut extra = 100 - base * n;
    (0..n)
        .map(|_| {
            let e = extra.min(step);
            extra -= e;
            (base + e) as u8
        })
        .collect()
}

/// A report as the designer builds it and the project saves it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportDesign {
    /// Empty: the designer shows "<App> report".
    pub title: String,
    pub paper: PaperSize,
    pub orientation: Orientation,
    /// The table the report's measures are worked out on, by project key. Empty: the table that is open.
    pub data_tab: String,
    pub blocks: Vec<DesignBlock>,
    /// The number of the next block id.
    pub next_id: u64,
    /// R13: the logo at the left of the running header (kept inside the project, as a dashboard picture is).
    pub logo: Option<crate::dashboard::ImageSpec>,
    /// R13: the words at the left of the footer ("Confidential: management only"). Empty: none.
    pub footer: String,
    /// R13: leave the as-of date out of the running header.
    pub hide_as_of: bool,
    /// R13: leave "Page n of N" out of the footer.
    pub hide_page_numbers: bool,
    /// v6 R1: the word written faint across every page.
    pub watermark: Watermark,
    /// v6 R1: the token values fixed when the report was frozen; `None`: live (worked out from the data each time).
    pub frozen: Option<FrozenValues>,
}

/// v6 R1: the word written large and faint across every page of the report.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Watermark {
    #[default]
    None,
    Draft,
    Confidential,
}

impl Watermark {
    pub const ALL: [Watermark; 3] = [Watermark::None, Watermark::Draft, Watermark::Confidential];

    /// The word on the page; `None` for no watermark.
    pub fn word(self) -> Option<&'static str> {
        match self {
            Watermark::None => None,
            Watermark::Draft => Some("DRAFT"),
            Watermark::Confidential => Some("CONFIDENTIAL"),
        }
    }

    /// How the watermark list names it ("NONE").
    pub fn label(self) -> &'static str {
        self.word().unwrap_or("NONE")
    }
}

/// v6 R1: a frozen report: the value of every token when it was frozen, and when that was.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FrozenValues {
    /// When the values were fixed, as the header shows it ("21 Dec 2026 06:40").
    pub at: String,
    pub values: std::collections::BTreeMap<String, String>,
}

impl ReportDesign {
    /// Whether the report is still as a new project has it (then the project saves nothing for it).
    pub fn is_blank(&self) -> bool {
        *self == ReportDesign::default()
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.blocks.iter().position(|b| b.id == id)
    }

    /// Adds a block after the block `after` (by id; `None` or an id that is gone: at the end), on a line of its own after
    /// `after`'s line. Returns the new block's id.
    pub fn add(&mut self, kind: DesignBlockKind, after: Option<&str>) -> String {
        let mut n = self.next_id.max(1);
        while self.blocks.iter().any(|b| b.id == format!("b{n}")) {
            n += 1;
        }
        let id = format!("b{n}");
        self.next_id = n + 1;
        // freeform layout: after the whole line the block `after` is on, on a line of its own
        let at = after.and_then(|a| self.index_of(a)).map(|i| self.row_with(i).last().copied().unwrap_or(i) + 1).unwrap_or(self.blocks.len());
        self.blocks.insert(at, DesignBlock { id: id.clone(), kind, ..Default::default() });
        self.settle();
        id
    }

    /// Moves a block one place up (`up`) or down: it swaps places with the block before (after) it. The lines stay as they
    /// were: each block takes the other's place and width on its line.
    pub fn shift(&mut self, id: &str, up: bool) -> bool {
        let Some(i) = self.index_of(id) else { return false };
        let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < self.blocks.len()) };
        match j {
            Some(j) => {
                let (si, sj) = ((self.blocks[i].beside, self.blocks[i].width), (self.blocks[j].beside, self.blocks[j].width));
                self.blocks.swap(i, j);
                (self.blocks[i].beside, self.blocks[i].width) = si;
                (self.blocks[j].beside, self.blocks[j].width) = sj;
                self.settle();
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, id: &str) -> bool {
        match self.index_of(id) {
            Some(i) => {
                self.take(i);
                self.settle();
                true
            }
            None => false,
        }
    }

    /// Takes block `i` out. The blocks of its line stay on their line: when it started the line, the next block starts it.
    fn take(&mut self, i: usize) -> DesignBlock {
        let b = self.blocks.remove(i);
        if !b.beside {
            if let Some(next) = self.blocks.get_mut(i) {
                next.beside = false;
            }
        }
        b
    }

    /// Freeform layout: makes every block that starts a line say so (a block that no longer fits beside the one before it,
    /// or that follows a page break, starts its own line), so the lines stay as they are drawn.
    pub(crate) fn settle(&mut self) {
        let starts: Vec<usize> = self.rows().iter().filter_map(|r| r.first().copied()).collect();
        for i in starts {
            if let Some(b) = self.blocks.get_mut(i) {
                b.beside = false;
            }
        }
    }

    /// Freeform layout: the blocks of each line of the report, by index, in order. A block beside the block before it
    /// joins that block's line while their widths add up to 100% at most; a page break is a line of its own.
    pub fn rows(&self) -> Vec<Vec<usize>> {
        let mut rows: Vec<Vec<usize>> = Vec::new();
        let mut sum = 0u32;
        for (i, b) in self.blocks.iter().enumerate() {
            let w = b.width_pct() as u32;
            let prev_is_break = i > 0 && self.blocks[i - 1].kind.full_width_only();
            let join = b.beside && !b.kind.full_width_only() && i > 0 && !prev_is_break && sum + w <= 100;
            match rows.last_mut() {
                Some(r) if join => {
                    r.push(i);
                    sum += w;
                }
                _ => {
                    rows.push(vec![i]);
                    sum = w;
                }
            }
        }
        rows
    }

    /// Freeform layout: the lines of each page (indices of blocks, as `rows`). A page break ends its page, as in `pages`.
    pub fn page_rows(&self) -> Vec<Vec<Vec<usize>>> {
        let mut pages = vec![Vec::new()];
        for row in self.rows() {
            let breaks = row.iter().any(|&i| self.blocks[i].kind == DesignBlockKind::PageBreak);
            if let Some(last) = pages.last_mut() {
                last.push(row);
            }
            if breaks {
                pages.push(Vec::new());
            }
        }
        pages
    }

    /// The line a block is on (indices of its blocks).
    fn row_with(&self, i: usize) -> Vec<usize> {
        self.rows().into_iter().find(|r| r.contains(&i)).unwrap_or_else(|| vec![i])
    }

    /// Freeform layout: moves block `id` next to block `target` (drag and drop). Above or below: a line of its own, above or
    /// below the target's whole line. Left or right: beside the target on its line; when the line's widths would add up to
    /// more than 100%, its blocks share it equally. Refused (false) when the block is the target, either is gone, either is a
    /// page break beside another block, or the line already holds five blocks.
    pub fn place(&mut self, id: &str, target: &str, side: DropSide) -> bool {
        let (Some(i), Some(t)) = (self.index_of(id), self.index_of(target)) else { return false };
        if i == t {
            return false;
        }
        let beside = matches!(side, DropSide::Left | DropSide::Right);
        if beside {
            let line = self.row_with(t);
            let max = (100 / MIN_BLOCK_PCT) as usize;
            if self.blocks[i].kind.full_width_only() || self.blocks[t].kind.full_width_only() || (line.len() >= max && !line.contains(&i)) {
                return false;
            }
        }
        let mut b = self.take(i);
        let Some(t) = self.index_of(target) else {
            self.blocks.insert(i.min(self.blocks.len()), b);
            return false;
        };
        let line: Vec<usize> = self.row_with(t);
        let line_ids: Vec<String> = line.iter().map(|&k| self.blocks[k].id.clone()).collect();
        let moved = b.id.clone();
        match side {
            DropSide::Left => {
                b.beside = self.blocks[t].beside;
                self.blocks[t].beside = true;
                self.blocks.insert(t, b);
            }
            DropSide::Right => {
                b.beside = true;
                self.blocks.insert(t + 1, b);
            }
            DropSide::Above => {
                b.beside = false;
                let at = line.first().copied().unwrap_or(t);
                self.blocks.insert(at, b);
            }
            DropSide::Below => {
                b.beside = false;
                let at = line.last().copied().unwrap_or(t) + 1;
                // the block after the line started the next line; it still does
                if let Some(next) = self.blocks.get_mut(at) {
                    next.beside = false;
                }
                self.blocks.insert(at.min(self.blocks.len()), b);
            }
        }
        if beside {
            let mut ids = line_ids;
            ids.push(moved);
            let sum: u32 = ids.iter().filter_map(|id| self.index_of(id)).map(|k| self.blocks[k].width_pct() as u32).sum();
            if sum > 100 {
                // in the order they are on the line
                let mut order: Vec<usize> = ids.iter().filter_map(|id| self.index_of(id)).collect();
                order.sort_unstable();
                for (k, w) in order.into_iter().zip(equal_shares(ids.len())) {
                    self.blocks[k].width = if w >= 100 { 0 } else { w };
                }
            }
        }
        self.settle();
        true
    }

    /// Freeform layout: sets a block's width (percent, snapped to steps of 5). A block with a block to its right on its line
    /// trades width with it (the line keeps its width, as a divider between them moves); the last block of a line takes at
    /// most what the line has left. Returns the width it took.
    pub fn set_width(&mut self, id: &str, pct: f32) -> Option<u8> {
        let i = self.index_of(id)?;
        if self.blocks[i].kind.full_width_only() {
            return Some(100);
        }
        let line = self.row_with(i);
        let pos = line.iter().position(|&k| k == i)?;
        let mut want = snap_pct(pct);
        match line.get(pos + 1) {
            Some(&next) => {
                let pair = self.blocks[i].width_pct() + self.blocks[next].width_pct();
                want = want.min(pair.saturating_sub(MIN_BLOCK_PCT)).max(MIN_BLOCK_PCT);
                let rest = pair - want;
                self.blocks[next].width = if rest >= 100 { 0 } else { rest };
            }
            None => {
                let others: u32 = line.iter().filter(|&&k| k != i).map(|&k| self.blocks[k].width_pct() as u32).sum();
                want = want.min(100u32.saturating_sub(others).max(MIN_BLOCK_PCT as u32) as u8);
            }
        }
        self.blocks[i].width = if want >= 100 { 0 } else { want };
        self.settle();
        Some(want)
    }

    /// The tallest a block can be: what a page has room for under its header (mm, in steps of 5).
    pub fn max_block_height_mm(&self) -> u16 {
        let (_, h_mm) = self.paper.dims_mm(self.orientation);
        let body = (h_mm - 2.0 * crate::pdf_layout::LEFT_MM - REPORT_HEADER_MM - FOOTER_GAP_MM).max(60.0);
        ((body / BLOCK_MM_STEP as f32).floor() as u16 * BLOCK_MM_STEP).max(MIN_BLOCK_MM)
    }

    /// Freeform layout: sets a block's height in mm (snapped to steps of 5, between 20 and what a page holds); `None` is Auto
    /// (as tall as its content). Returns the height it took (0 for Auto), or `None` for a block that is gone or a page break.
    pub fn set_height(&mut self, id: &str, mm: Option<f32>) -> Option<u16> {
        let i = self.index_of(id)?;
        if self.blocks[i].kind == DesignBlockKind::PageBreak {
            return None;
        }
        let max = self.max_block_height_mm();
        let step = BLOCK_MM_STEP as f32;
        let took = mm.map(|m| (((m / step).round() * step).clamp(MIN_BLOCK_MM as f32, max as f32)) as u16).unwrap_or(0);
        self.blocks[i].height_mm = took;
        Some(took)
    }

    /// Freeform layout: the block takes the height of the tallest block on its line (`true`), or its own. Returns whether
    /// anything changed.
    pub fn set_same_height(&mut self, id: &str, same: bool) -> bool {
        match self.index_of(id) {
            Some(i) if self.blocks[i].kind != DesignBlockKind::PageBreak && self.blocks[i].same_height != same => {
                self.blocks[i].same_height = same;
                true
            }
            _ => false,
        }
    }

    /// Freeform layout: puts a block beside the block before it (`true`; their line's blocks share it equally when they
    /// would not fit), or on a line of its own (`false`). Returns whether anything changed.
    pub fn set_beside(&mut self, id: &str, beside: bool) -> bool {
        let Some(i) = self.index_of(id) else { return false };
        if beside {
            match i.checked_sub(1).and_then(|p| self.blocks.get(p)).map(|b| b.id.clone()) {
                Some(prev) if !self.blocks[i].beside || !self.row_with(i).contains(&(i - 1)) => self.place(id, &prev, DropSide::Right),
                _ => false,
            }
        } else if self.blocks[i].beside {
            self.blocks[i].beside = false;
            self.settle();
            true
        } else {
            false
        }
    }

    /// v6 R1: the words at the right of the running header: the as-of date ("As of 31 Oct 2026", unless it is left out) and,
    /// while the report is frozen, when it was frozen.
    pub fn header_right(&self, as_of: Option<&str>) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(d) = as_of.filter(|d| !self.hide_as_of && !d.trim().is_empty()) {
            parts.push(format!("As of {}", d.trim()));
        }
        if let Some(f) = &self.frozen {
            parts.push(format!("Frozen snapshot \u{b7} {}", f.at));
        }
        parts.join(" \u{b7} ")
    }

    /// v6 R1: a copy of block `id` right after it, on a line of its own (the hover toolbar's ⧉). Returns the copy's id.
    pub fn duplicate(&mut self, id: &str) -> Option<String> {
        let i = self.index_of(id)?;
        let mut copy = self.blocks[i].clone();
        let n = self.next_id.max(1);
        let mut k = n;
        while self.blocks.iter().any(|b| b.id == format!("b{k}")) {
            k += 1;
        }
        self.next_id = k + 1;
        copy.id = format!("b{k}");
        copy.beside = false;
        let new_id = copy.id.clone();
        let at = self.row_with(i).last().copied().unwrap_or(i) + 1;
        self.blocks.insert(at.min(self.blocks.len()), copy);
        self.settle();
        Some(new_id)
    }

    /// v6 R1: the values tokens read: the frozen values while the report is frozen, else `live`.
    pub fn token_values(&self, live: HashMap<String, String>) -> HashMap<String, String> {
        match &self.frozen {
            Some(f) => f.values.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            None => live,
        }
    }

    /// The blocks of each page, by index. A page break ends its page; a report always has at least one (maybe empty) page,
    /// and a page break at the end opens an empty last page, as it prints.
    pub fn pages(&self) -> Vec<Vec<usize>> {
        let mut pages = vec![Vec::new()];
        for (i, b) in self.blocks.iter().enumerate() {
            if let Some(last) = pages.last_mut() {
                last.push(i);
            }
            if b.kind == DesignBlockKind::PageBreak {
                pages.push(Vec::new());
            }
        }
        pages
    }

    /// "Send to ▸ Report text": the words go at the end of the selected text block, else the last text block, else a new text
    /// block at the end. Returns the id of the block that took them.
    pub fn append_text(&mut self, words: &str, selected: Option<&str>) -> String {
        let pick = selected
            .and_then(|s| self.index_of(s))
            .filter(|&i| matches!(self.blocks[i].kind, DesignBlockKind::Text { .. }))
            .or_else(|| self.blocks.iter().rposition(|b| matches!(b.kind, DesignBlockKind::Text { .. })));
        match pick {
            Some(i) => {
                if let DesignBlockKind::Text { template } = &mut self.blocks[i].kind {
                    let t = template.trim_end().to_string();
                    *template = if t.is_empty() { words.to_string() } else { format!("{t} {words}") };
                }
                self.blocks[i].id.clone()
            }
            None => self.add(DesignBlockKind::Text { template: words.to_string() }, None),
        }
    }

    /// The live tokens the report reads (text tokens and KPI strip measures), each once, in order.
    pub fn tokens(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut push = |k: &str| {
            if !k.is_empty() && !out.iter().any(|x| x == k) {
                out.push(k.to_string());
            }
        };
        for b in &self.blocks {
            let texts: Vec<&str> = match &b.kind {
                DesignBlockKind::Text { template } => vec![template.as_str()],
                DesignBlockKind::Callout { text } => vec![text.as_str()],
                DesignBlockKind::Columns { left, right } => vec![left.as_str(), right.as_str()],
                _ => Vec::new(),
            };
            for template in texts {
                let mut rest = template;
                while let Some(s) = rest.find("{{") {
                    let after = &rest[s + 2..];
                    let Some(e) = after.find("}}") else { break };
                    push(after[..e].trim());
                    rest = &after[e + 2..];
                }
            }
            if let DesignBlockKind::KpiStrip { measures } = &b.kind {
                measures.iter().for_each(|m| push(m));
            }
        }
        out
    }

    /// The paper document for the PDF. `data` gives a table or chart block's numbers from the engine (or why it can't);
    /// `as_of` is the as-of date read from the data ("31 Oct 2026"), when there is one.
    pub fn to_document(&self, fallback_title: &str, as_of: Option<&str>, mut data: impl FnMut(&DesignBlock) -> Result<ReportBlock>) -> Result<ReportDocument> {
        let mut one = |b: &DesignBlock| -> Result<ReportBlock> {
            Ok(match &b.kind {
                DesignBlockKind::Heading { text } => ReportBlock::SectionHeading { title: text.clone(), subtitle: None, format: b.format.clone() },
                DesignBlockKind::Text { template } => ReportBlock::Narrative { template: template.clone(), format: b.format.clone() },
                DesignBlockKind::KpiStrip { measures } => ReportBlock::KpiStrip { items: measures.iter().map(|m| (m.clone(), format!("{{{{{m}}}}}"), None)).collect() },
                DesignBlockKind::Table { tab } => {
                    if tab.is_empty() {
                        bail!("A table block has no table. Pick a pivot tab or a data tab for it, or delete the block.");
                    }
                    data(b)?
                }
                DesignBlockKind::Chart { tab } => {
                    if tab.is_empty() {
                        bail!("A chart block has no chart. Pick a chart tab for it, or delete the block.");
                    }
                    data(b)?
                }
                DesignBlockKind::Extended { chart } => {
                    if chart.tab.is_empty() || chart.cat_col.is_empty() || chart.val_col.is_empty() {
                        bail!("The chart '{}' has no table or columns. Send it to the report again from the Visuals library, or delete the block.", chart.title);
                    }
                    data(b)?
                }
                DesignBlockKind::PageBreak => ReportBlock::PageBreak,
                DesignBlockKind::Callout { text } => ReportBlock::Callout { template: text.clone(), accent: true, format: b.format.clone() },
                DesignBlockKind::Columns { left, right } => ReportBlock::Row {
                    cells: vec![RowCell::new(50, ReportBlock::Callout { template: left.clone(), accent: false, format: b.format.clone() }), RowCell::new(50, ReportBlock::Callout { template: right.clone(), accent: false, format: b.format_right.clone() })],
                },
                DesignBlockKind::SignOff { prepared_by, approved_by, date } => ReportBlock::SignOff { prepared_by: prepared_by.clone(), approved_by: approved_by.clone(), date: date.clone() },
            })
        };
        // freeform layout: a full-width block on a line of its own prints as before; a narrower block, or blocks side by
        // side, print as a row
        let mut blocks = Vec::new();
        for row in self.rows() {
            let full = row.len() == 1 && ((self.blocks[row[0]].width_pct() >= 100 && self.blocks[row[0]].height_mm == 0) || matches!(self.blocks[row[0]].kind, DesignBlockKind::Columns { .. }));
            if full {
                blocks.push(one(&self.blocks[row[0]])?);
            } else {
                let mut cells = Vec::with_capacity(row.len());
                for &i in &row {
                    let b = &self.blocks[i];
                    let paper_break = b.kind == DesignBlockKind::PageBreak;
                    cells.push(RowCell { width_pct: b.width_pct(), block: one(b)?, height_mm: if paper_break { 0.0 } else { b.height_mm as f32 }, same_height: b.same_height && row.len() > 1 });
                }
                blocks.push(ReportBlock::Row { cells });
            }
        }
        let title = if self.title.trim().is_empty() { fallback_title.to_string() } else { self.title.trim().to_string() };
        let logo = self.logo.as_ref().map(|l| l.png()).transpose().context("The report's logo could not be read. Pick it again in the header settings.")?;
        Ok(ReportDocument {
            title,
            subtitle: String::new(),
            as_of: self.header_right(as_of),
            confidentiality: Some(self.footer.trim().to_string()).filter(|f| !f.is_empty()),
            paper: self.paper,
            orientation: self.orientation,
            margin_mm: REPORT_MARGIN_MM,
            include_toc: false,
            blocks,
            logo,
            page_numbers: !self.hide_page_numbers,
            watermark: self.watermark.word().map(str::to_string),
        })
    }
}

/// v6 R1: the unit a report table follows when its block names none: the app's unit (the status bar's Units). Plain and comma
/// numbers are whole amounts.
pub fn item_unit_of(fmt: crate::models::NumberDisplayFormat) -> crate::dashboard::ItemUnit {
    use crate::dashboard::ItemUnit;
    use crate::models::NumberDisplayFormat as F;
    match fmt {
        F::BdtCrore => ItemUnit::Crore,
        F::BdtLakh => ItemUnit::Lakh,
        F::BdtMillion => ItemUnit::Million,
        F::BdtBillion => ItemUnit::Billion,
        F::BdtThousand => ItemUnit::Thousand,
        F::Raw | F::StandardCommas => ItemUnit::Absolute,
    }
}

/// A table of the report as the page and the PDF show it: the headers (money columns with their unit, "Balance (Cr)"), the cells
/// and which columns hold numbers (right-aligned).
#[derive(Clone, Debug, PartialEq)]
pub struct TableText {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub right: Vec<bool>,
}

/// v6 R1: a pivot's table in `unit`: money columns divided by the unit (2 decimals) and their headers marked with it, counts whole,
/// shares and plain numbers as they are. The engine's numbers; the screen only lays this out.
pub fn pivot_table_text(t: &crate::dashboard::TableData, unit: crate::dashboard::ItemUnit) -> TableText {
    use crate::dashboard::{cell_scale, heading_with_unit};
    use polars::prelude::AnyValue;
    let cols = t.df.get_columns();
    let value_k = |ci: usize| ci.checked_sub(t.label_columns);
    let headers = cols.iter().enumerate().map(|(ci, c)| match value_k(ci) {
        Some(k) => heading_with_unit(c.name(), t.kind_of(k), unit),
        None => c.name().to_string(),
    }).collect();
    let rows = (0..t.df.height())
        .map(|i| {
            cols.iter()
                .enumerate()
                .map(|(ci, c)| {
                    let (div, dec) = value_k(ci).map(|k| cell_scale(t.kind_of(k), unit)).unwrap_or((1.0, 2));
                    match c.get(i) {
                        Ok(AnyValue::Null) | Err(_) => String::new(),
                        Ok(AnyValue::Float64(v)) => crate::models::format_with_commas(v / div, dec),
                        Ok(AnyValue::Float32(v)) => crate::models::format_with_commas(v as f64 / div, dec),
                        Ok(AnyValue::String(v)) => v.to_string(),
                        Ok(AnyValue::StringOwned(v)) => v.to_string(),
                        Ok(v) => format!("{v}"),
                    }
                })
                .collect()
        })
        .collect();
    TableText { headers, rows, right: (0..cols.len()).map(|c| c >= t.label_columns).collect() }
}

#[cfg(test)]
mod design_tests {
    use super::*;

    #[test]
    fn add_move_delete_and_pages() {
        let mut d = ReportDesign::default();
        let h = d.add(DesignBlockKind::Heading { text: "One".into() }, None);
        let br = d.add(DesignBlockKind::PageBreak, None);
        let t = d.add(DesignBlockKind::Text { template: "x".into() }, Some(&h));
        assert_eq!(d.blocks.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), vec![h.as_str(), t.as_str(), br.as_str()]);
        assert_eq!(d.pages(), vec![vec![0, 1, 2], vec![]]);
        assert!(d.shift(&br, true));
        assert_eq!(d.pages(), vec![vec![0, 1], vec![2]]);
        assert!(!d.shift(&h, true));
        assert!(d.remove(&br));
        assert_eq!(d.pages(), vec![vec![0, 1]]);
        // ids are never reused after a delete
        let n = d.add(DesignBlockKind::PageBreak, None);
        assert_ne!(n, br);
    }

    #[test]
    fn send_to_text_and_tokens() {
        let mut d = ReportDesign::default();
        let id = d.append_text("[A]: {{A}}.", None);
        assert_eq!(d.blocks.len(), 1);
        let h = d.add(DesignBlockKind::Heading { text: "H".into() }, None);
        assert_eq!(d.append_text("[B]: {{B}}, {{B band}}.", Some(&h)), id, "a heading takes no text: the last text block does");
        d.add(DesignBlockKind::KpiStrip { measures: vec!["C".into(), "A".into()] }, None);
        assert_eq!(d.tokens(), vec!["A", "B", "B band", "C"]);
    }

    fn doc(orientation: Orientation, blocks: Vec<ReportBlock>) -> ReportDocument {
        ReportDocument { title: "T".into(), orientation, margin_mm: crate::pdf_layout::LEFT_MM, include_toc: false, blocks, ..Default::default() }
    }

    #[test]
    fn r13_a_table_wider_than_the_page_goes_in_parts_with_the_row_labels_again() {
        let headers: Vec<String> = std::iter::once("Branch".to_string()).chain((1..=14).map(|m| format!("Month {m:02} balance"))).collect();
        let rows: Vec<Vec<String>> = (0..30).map(|r| std::iter::once(format!("Branch {r}")).chain((1..=14).map(|m| format!("{:.2}", (r * 1_000 + m) as f64 * 12_345.678))).collect()).collect();
        let right: Vec<bool> = (0..15).map(|c| c > 0).collect();
        let table = ReportBlock::FlowTable { title: "Balances".into(), headers: headers.clone(), rows: rows.clone(), right, label_cols: 1, note: Some("Closing balances.".into()) };
        let p = paginate_report(&doc(Orientation::Portrait, vec![table.clone()]), &HashMap::new()).expect("paginated");
        let slices: Vec<(&String, &Vec<String>, &Vec<Vec<String>>, &Vec<f32>)> = p.pages.iter().flat_map(|pg| &pg.elements).filter_map(|e| match e {
            PlacedElement::TableSlice { title, headers, rows, widths, .. } => Some((title, headers, rows, widths)),
            _ => None,
        }).collect();
        assert!(slices.len() >= 2, "portrait splits 15 columns");
        let content = 210.0 - 2.0 * crate::pdf_layout::LEFT_MM;
        let mut seen: Vec<String> = Vec::new();
        let mut parts = 0usize;
        for (title, h, _, w) in &slices {
            assert_eq!(h[0], "Branch", "the row labels again in {title}");
            assert!(w.iter().sum::<f32>() <= content + 0.01, "{title} fits the page");
            assert!(title.contains("part"), "{title}");
            if !title.ends_with("(continued)") {
                parts += 1;
                seen.extend(h.iter().skip(1).cloned());
            }
        }
        assert!(parts >= 2, "portrait splits 15 columns");
        assert_eq!(seen, headers[1..].to_vec(), "every column once, in order");
        // each part prints every row once, in order, every number whole (never cut)
        let mut at = 0usize;
        let mut part_rows: Vec<Vec<String>> = Vec::new();
        for (k, (title, h, r, _)) in slices.iter().enumerate() {
            if !title.ends_with("(continued)") {
                at = 0;
            }
            for line in r.iter() {
                for (ci, name) in h.iter().enumerate() {
                    let src = headers.iter().position(|x| x == name).expect("a column");
                    assert_eq!(line[ci], rows[at][src], "slice {k}");
                }
                part_rows.push(line.clone());
                at += 1;
            }
        }
        assert_eq!(part_rows.len(), 30 * parts);
        assert!(p.pages.iter().flat_map(|pg| &pg.elements).any(|e| matches!(e, PlacedElement::Note { text } if text == "Closing balances.")));
        // landscape: one part
        let l = paginate_report(&doc(Orientation::Landscape, vec![table]), &HashMap::new()).expect("paginated");
        let parts = l.pages.iter().flat_map(|pg| &pg.elements).filter(|e| matches!(e, PlacedElement::TableSlice { .. })).count();
        assert!(parts < slices.len());
    }

    #[test]
    fn r13_a_long_text_wraps_to_the_page_and_runs_onto_the_next_page() {
        let long = (0..900).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" ");
        let p = paginate_report(&doc(Orientation::Portrait, vec![ReportBlock::Narrative { template: long.clone(), format: Default::default() }]), &HashMap::new()).expect("paginated");
        assert!(p.pages.len() >= 2, "900 words run past one page");
        let content = (210.0 - 2.0 * REPORT_MARGIN_MM) * crate::report_text::PX_PER_MM;
        let mut words = Vec::new();
        for e in p.pages.iter().flat_map(|pg| &pg.elements) {
            let PlacedElement::Paragraph { part, .. } = e else { continue };
            for row in &part.lay.rows[part.rows.clone()] {
                for item in &row.items {
                    let crate::report_text::TextItem::Word { x, text, .. } = item else { continue };
                    assert!(*x < content, "{text} starts at {x} px of {content}");
                }
                words.extend(row.words.split_whitespace().map(str::to_string));
            }
        }
        assert_eq!(words.join(" "), long, "every word once, in order");
    }

    #[test]
    fn r13_a_table_too_wide_even_one_column_at_a_time_is_refused_with_what_to_do() {
        let e = column_parts("Wide", &[150.0, 60.0], 1, 186.0).expect_err("refused");
        assert!(format!("{e}").contains("A4 Landscape"), "{e}");
        assert_eq!(column_parts("Fits", &[50.0, 60.0], 1, 186.0).expect("fits"), vec![vec![0, 1]]);
    }

    fn ids(d: &ReportDesign) -> Vec<Vec<String>> {
        d.rows().iter().map(|r| r.iter().map(|&i| d.blocks[i].id.clone()).collect()).collect()
    }

    fn widths(d: &ReportDesign) -> Vec<u8> {
        d.blocks.iter().map(|b| b.width_pct()).collect()
    }

    fn table(title: &str, n: usize) -> ReportBlock {
        ReportBlock::FlowTable {
            title: title.into(),
            headers: vec!["Branch".into(), "Balance".into()],
            rows: (0..n).map(|r| vec![format!("Branch {r}"), format!("{:.2}", r as f64 * 1_000.5)]).collect(),
            right: vec![false, true],
            label_cols: 1,
            note: None,
        }
    }

    #[test]
    fn freeform_a_report_saved_before_has_every_block_full_width_on_its_own_line_and_prints_as_before() {
        let saved = r#"{"title":"Old","blocks":[{"id":"b1","kind":{"Heading":{"text":"H"}}},{"id":"b2","kind":{"Text":{"template":"x"}}}],"next_id":3}"#;
        let d: ReportDesign = serde_json::from_str(saved).expect("an old report loads");
        assert_eq!(widths(&d), vec![100, 100]);
        assert_eq!(ids(&d), vec![vec!["b1"], vec!["b2"]]);
        let doc = d.to_document("R", None, |_| bail!("no data blocks")).expect("doc");
        assert_eq!(doc.blocks, vec![ReportBlock::SectionHeading { title: "H".into(), subtitle: None, format: Default::default() }, ReportBlock::Narrative { template: "x".into(), format: Default::default() }], "no rows: the same document as before");
    }

    #[test]
    fn freeform_dropping_a_block_beside_another_shares_the_line_and_widths_trade_at_the_divider() {
        let mut d = ReportDesign::default();
        let chart = d.add(DesignBlockKind::Heading { text: "chart".into() }, None);
        let text = d.add(DesignBlockKind::Text { template: "words".into() }, None);
        let tail = d.add(DesignBlockKind::Text { template: "tail".into() }, None);
        assert!(d.place(&text, &chart, DropSide::Right));
        assert_eq!(ids(&d), vec![vec![chart.clone(), text.clone()], vec![tail.clone()]]);
        assert_eq!(widths(&d), vec![50, 50, 100], "two full-width blocks share the line equally");
        // the divider between them moves: the chart narrower, the text wider; the line stays 100%
        assert_eq!(d.set_width(&chart, 61.0), Some(60));
        assert_eq!(widths(&d), vec![60, 40, 100]);
        assert_eq!(d.set_width(&chart, 95.0), Some(80), "the text keeps the narrowest width");
        assert_eq!(widths(&d), vec![80, 20, 100]);
        // the last block of a line takes at most what is left
        assert_eq!(d.set_width(&text, 70.0), Some(20));
        // a third block on the left: three share the line 35/35/30
        assert!(d.place(&tail, &chart, DropSide::Left));
        assert_eq!(ids(&d), vec![vec![tail.clone(), chart.clone(), text.clone()]]);
        assert_eq!(widths(&d), vec![35, 35, 30]);
        // dragged below: a line of its own under the whole line, keeping its width
        assert!(d.place(&chart, &text, DropSide::Below));
        assert_eq!(ids(&d), vec![vec![tail.clone(), text.clone()], vec![chart.clone()]]);
        assert_eq!(d.blocks[2].width_pct(), 35);
        // dropped above: its own line above
        assert!(d.place(&chart, &text, DropSide::Above));
        assert_eq!(ids(&d), vec![vec![chart.clone()], vec![tail.clone(), text.clone()]]);
        // on itself, or beside a page break: refused
        assert!(!d.place(&chart, &chart, DropSide::Right));
        let br = d.add(DesignBlockKind::PageBreak, None);
        assert!(!d.place(&chart, &br, DropSide::Left));
        assert!(!d.set_beside(&br, true));
    }

    #[test]
    fn freeform_deleting_or_moving_the_first_block_of_a_line_keeps_the_others_on_their_line() {
        let mut d = ReportDesign::default();
        let a = d.add(DesignBlockKind::Heading { text: "a".into() }, None);
        let b = d.add(DesignBlockKind::Text { template: "b".into() }, None);
        let c = d.add(DesignBlockKind::Text { template: "c".into() }, None);
        assert!(d.set_beside(&c, true));
        assert_eq!(ids(&d), vec![vec![a.clone()], vec![b.clone(), c.clone()]]);
        // the arrows swap places; the lines stay as they were
        assert!(d.shift(&b, true));
        assert_eq!(ids(&d), vec![vec![b.clone()], vec![a.clone(), c.clone()]]);
        assert!(d.remove(&a));
        assert_eq!(ids(&d), vec![vec![b.clone()], vec![c.clone()]], "c starts its line; it does not jump beside b");
        // a new block goes after the selected block's whole line
        assert!(d.set_beside(&c, true));
        let n = d.add(DesignBlockKind::Text { template: "n".into() }, Some(&b));
        assert_eq!(ids(&d), vec![vec![b.clone(), c.clone()], vec![n]]);
        assert!(d.set_beside(&c, false));
        assert_eq!(d.rows().len(), 3);
    }

    #[test]
    fn freeform_blocks_side_by_side_print_in_their_columns_on_one_page() {
        let mut d = ReportDesign::default();
        let t = d.add(DesignBlockKind::Table { tab: "pivot".into() }, None);
        let x = d.add(DesignBlockKind::Text { template: "Deposits grew {{Growth}} in the month.".into() }, None);
        assert!(d.place(&x, &t, DropSide::Right));
        assert_eq!(d.set_width(&t, 60.0), Some(60));
        let doc = d.to_document("R", None, |_| Ok(table("By branch", 12))).expect("doc");
        let [ReportBlock::Row { cells }] = doc.blocks.as_slice() else { panic!("one row: {:?}", doc.blocks) };
        assert_eq!(cells.iter().map(|c| c.width_pct).collect::<Vec<_>>(), vec![60, 40]);
        let live: HashMap<String, String> = [("Growth".to_string(), "4.2%".to_string())].into();
        let p = paginate_report(&doc, &live).expect("paginated");
        assert_eq!(p.pages.len(), 1);
        let [PlacedElement::Row { cells, height_mm }] = p.pages[0].elements.as_slice() else { panic!("{:?}", p.pages[0].elements) };
        let content = 210.0 - 2.0 * REPORT_MARGIN_MM;
        assert!((cells[0].left_mm).abs() < 0.01);
        assert!((cells[1].left_mm + cells[1].width_mm - content).abs() < 0.01, "the right block ends at the right margin");
        assert!((cells[1].left_mm - cells[0].width_mm - ROW_GAP_MM).abs() < 0.01, "a gap between them");
        assert!(matches!(&cells[0].elements[0], PlacedElement::TableSlice { rows, .. } if rows.len() == 12));
        assert!(matches!(&cells[1].elements[0], PlacedElement::Paragraph { text, .. } if text.contains("4.2%")));
        assert!(*height_mm >= TABLE_TITLE_MM + TABLE_HEAD_MM + 12.0 * REPORT_ROW_MM, "the row is as tall as the table");
        // text in the narrow column wraps to the column, not the page
        let long = (0..60).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" ");
        let doc2 = ReportDocument { blocks: vec![ReportBlock::Row { cells: vec![RowCell::new(40, ReportBlock::Narrative { template: long, format: Default::default() })] }], ..doc.clone() };
        let p2 = paginate_report(&doc2, &live).expect("paginated");
        let PlacedElement::Row { cells: c2, .. } = &p2.pages[0].elements[0] else { panic!() };
        assert!(c2[0].width_mm < content * 0.41);
        // and the PDF prints
        let out = std::env::temp_dir().join("freeform_side_by_side.pdf");
        let stats = export_report_pdf(&doc, &live, &out).expect("the PDF prints");
        assert_eq!(stats.page_count, 1);
        let _ = std::fs::remove_file(out);
    }

    fn chart() -> ReportBlock {
        ReportBlock::Chart { chart: Box::default(), divisor: 1.0, decimals: 2, unit: String::new() }
    }

    fn chart_heights(p: &PaginatedReport) -> Vec<f32> {
        let mut out = Vec::new();
        for e in p.pages.iter().flat_map(|pg| &pg.elements) {
            match e {
                PlacedElement::Chart { height_mm, .. } => out.push(*height_mm),
                PlacedElement::Row { cells, .. } => out.extend(cells.iter().flat_map(|c| &c.elements).filter_map(|e| if let PlacedElement::Chart { height_mm, .. } = e { Some(*height_mm) } else { None })),
                _ => {}
            }
        }
        out
    }

    #[test]
    fn height_a_report_saved_before_has_auto_height_and_prints_as_before() {
        let saved = r#"{"blocks":[{"id":"b1","kind":{"Text":{"template":"x"}},"width":50}],"next_id":2}"#;
        let d: ReportDesign = serde_json::from_str(saved).expect("loads");
        assert_eq!((d.blocks[0].height_mm, d.blocks[0].same_height), (0, false));
        // an old saved row (no height fields on its cells) loads too
        let row = r#"{"Row":{"cells":[{"width_pct":50,"block":"PageBreak"}]}}"#;
        let r: ReportBlock = serde_json::from_str(row).expect("old row loads");
        assert!(matches!(&r, ReportBlock::Row { cells } if cells[0].height_mm == 0.0 && !cells[0].same_height));
        // a full-width block with no height is still not a row
        let doc = d.to_document("R", None, |_| bail!("none")).expect("doc");
        assert!(matches!(doc.blocks[0], ReportBlock::Row { .. }), "50% wide: a row, as before");
    }

    #[test]
    fn height_is_snapped_clamped_and_auto_clears_it() {
        let mut d = ReportDesign::default();
        let c = d.add(DesignBlockKind::Chart { tab: "c".into() }, None);
        let br = d.add(DesignBlockKind::PageBreak, None);
        assert_eq!(d.set_height(&c, Some(87.0)), Some(85));
        assert_eq!(d.set_height(&c, Some(3.0)), Some(MIN_BLOCK_MM));
        let max = d.max_block_height_mm();
        assert_eq!(d.set_height(&c, Some(5000.0)), Some(max), "no taller than a page holds");
        assert!(max <= 255 && max >= 150, "A4 portrait page: {max}");
        assert_eq!(d.set_height(&c, None), Some(0));
        assert_eq!(d.set_height(&br, Some(50.0)), None, "a page break has no height");
        assert_eq!(d.set_height("gone", Some(50.0)), None);
        assert!(d.set_same_height(&c, true));
        assert!(!d.set_same_height(&c, true), "nothing changed");
        assert!(!d.set_same_height(&br, true));
    }

    #[test]
    fn height_a_fixed_chart_prints_at_its_height_alone_and_beside_another_block() {
        let mut d = ReportDesign::default();
        let c = d.add(DesignBlockKind::Chart { tab: "c".into() }, None);
        let t = d.add(DesignBlockKind::Text { template: "x".into() }, None);
        // alone, full width: 90 mm of room (the chart is 86 mm and 4 mm under it)
        assert_eq!(d.set_height(&c, Some(90.0)), Some(90));
        let doc = d.to_document("R", None, |_| Ok(chart())).expect("doc");
        let p = paginate_report(&doc, &HashMap::new()).expect("paginated");
        assert_eq!(chart_heights(&p), vec![86.0]);
        // auto: the proportion of the page, as before
        d.set_height(&c, None);
        let doc = d.to_document("R", None, |_| Ok(chart())).expect("doc");
        assert!(matches!(doc.blocks[0], ReportBlock::Chart { .. }), "no height, full width: the block as before");
        let p = paginate_report(&doc, &HashMap::new()).expect("paginated");
        let auto = chart_heights(&p)[0];
        assert!((auto - chart_height_mm(210.0 - 2.0 * REPORT_MARGIN_MM, 297.0 - 2.0 * crate::pdf_layout::LEFT_MM - REPORT_HEADER_MM - 4.0, 1.0)).abs() < 0.01);
        // beside a text: the row is as tall as the chart's room
        assert!(d.place(&t, &c, DropSide::Right));
        d.set_height(&c, Some(120.0));
        let doc = d.to_document("R", None, |b| Ok(if b.id == c { chart() } else { ReportBlock::Narrative { template: "short".into(), format: Default::default() } })).expect("doc");
        let p = paginate_report(&doc, &HashMap::new()).expect("paginated");
        assert_eq!(chart_heights(&p), vec![116.0]);
        let [PlacedElement::Row { height_mm, .. }] = p.pages[0].elements.as_slice() else { panic!("{:?}", p.pages[0].elements) };
        assert!((height_mm - 120.0).abs() < 0.01, "{height_mm}");
    }

    #[test]
    fn height_a_text_block_takes_at_least_its_height_and_never_loses_words() {
        let mut d = ReportDesign::default();
        let a = d.add(DesignBlockKind::Text { template: "short".into() }, None);
        let b = d.add(DesignBlockKind::Text { template: "after".into() }, None);
        d.set_height(&a, Some(100.0));
        let doc = d.to_document("R", None, |_| bail!("none")).expect("doc");
        let p = paginate_report(&doc, &HashMap::new()).expect("paginated");
        let [PlacedElement::Row { height_mm, .. }, PlacedElement::Paragraph { .. }] = p.pages[0].elements.as_slice() else { panic!("{:?}", p.pages[0].elements) };
        assert!((height_mm - 100.0).abs() < 0.01, "{height_mm}");
        // a long text in a short block is not cut: it takes the room its words need
        let long = "word ".repeat(400);
        d.blocks[0].kind = DesignBlockKind::Text { template: long.clone() };
        d.set_height(&a, Some(20.0));
        let doc = d.to_document("R", None, |_| bail!("none")).expect("doc");
        let p = paginate_report(&doc, &HashMap::new()).expect("paginated");
        let words: usize = p.pages.iter().flat_map(|pg| &pg.elements).map(|e| match e {
            PlacedElement::Row { cells, .. } => cells.iter().flat_map(|c| &c.elements).map(|e| if let PlacedElement::Paragraph { text, .. } = e { text.split_whitespace().count() } else { 0 }).sum(),
            _ => 0,
        }).sum();
        assert_eq!(words, 400, "every word printed");
        let _ = b;
        // taller than a page can hold: refused with the block named
        d.blocks[0].height_mm = 250;
        d.blocks[0].kind = DesignBlockKind::Text { template: "x".into() };
        d.paper = PaperSize::A4;
        d.orientation = Orientation::Landscape;
        let doc = d.to_document("R", None, |_| bail!("none")).expect("doc");
        let e = paginate_report(&doc, &HashMap::new()).expect_err("too tall for the page").to_string();
        assert!(e.contains("A text block") && e.contains("250 mm") && e.contains("Auto"), "{e}");
    }

    #[test]
    fn height_same_height_makes_a_chart_as_tall_as_the_tallest_block_of_its_line() {
        let mut d = ReportDesign::default();
        let c = d.add(DesignBlockKind::Chart { tab: "c".into() }, None);
        let t = d.add(DesignBlockKind::Table { tab: "t".into() }, None);
        assert!(d.place(&t, &c, DropSide::Right));
        let make = |d: &ReportDesign| {
            let doc = d.to_document("R", None, |b| Ok(if b.id == c { chart() } else { table("Rows", 25) })).expect("doc");
            paginate_report(&doc, &HashMap::new()).expect("paginated")
        };
        let before = chart_heights(&make(&d))[0];
        assert!(d.set_same_height(&c, true));
        let p = make(&d);
        let [PlacedElement::Row { height_mm, cells }] = p.pages[0].elements.as_slice() else { panic!("{:?}", p.pages[0].elements) };
        let grown = chart_heights(&p)[0];
        assert!(grown > before + 1.0, "the chart grew from {before} to {grown}");
        assert!((grown + 4.0 - height_mm).abs() < 0.01, "chart {grown} + gap = the line {height_mm}");
        assert_eq!(cells.len(), 2);
        // alone on its line there is nothing to match: the flag prints nothing different
        d.set_beside(&t, false);
        d.set_width(&c, 100.0);
        let doc = d.to_document("R", None, |_| Ok(chart())).expect("doc");
        assert!(matches!(doc.blocks[0], ReportBlock::Chart { .. }));
    }

    #[test]
    fn freeform_a_long_table_beside_another_block_is_refused_but_alone_and_narrow_it_runs_onto_the_next_page() {
        let side = ReportBlock::Row { cells: vec![RowCell::new(50, table("Long", 120)), RowCell::new(50, ReportBlock::Narrative { template: "x".into(), format: Default::default() })] };
        let doc = ReportDocument { title: "T".into(), margin_mm: crate::pdf_layout::LEFT_MM, include_toc: false, blocks: vec![side], ..Default::default() };
        let e = paginate_report(&doc, &HashMap::new()).expect_err("refused");
        let msg = format!("{e}");
        assert!(msg.contains("The table 'Long'") && msg.contains("line of its own"), "{msg}");
        // alone at 60%: every row once, over pages, each page's part in the narrow column
        let alone = ReportBlock::Row { cells: vec![RowCell::new(60, table("Long", 120))] };
        let doc = ReportDocument { blocks: vec![ReportBlock::Narrative { template: "Intro".into(), format: Default::default() }, alone], ..doc };
        let p = paginate_report(&doc, &HashMap::new()).expect("flows");
        assert!(p.pages.len() >= 2);
        let content = 210.0 - 2.0 * crate::pdf_layout::LEFT_MM;
        let mut rows = 0;
        for e in p.pages.iter().flat_map(|pg| &pg.elements) {
            if let PlacedElement::Row { cells, .. } = e {
                assert_eq!(cells.len(), 1);
                assert!(cells[0].width_mm <= content * 0.6 + 0.01);
                for el in &cells[0].elements {
                    if let PlacedElement::TableSlice { rows: r, .. } = el {
                        rows += r.len();
                    }
                }
            }
        }
        assert_eq!(rows, 120, "every row once");
        assert!(matches!(&p.pages[0].elements[0], PlacedElement::Paragraph { .. }), "the text before it stays full width");
    }

    #[test]
    fn freeform_snap_and_shares() {
        assert_eq!(snap_pct(3.0), MIN_BLOCK_PCT);
        assert_eq!(snap_pct(47.4), 45);
        assert_eq!(snap_pct(120.0), 100);
        assert_eq!(equal_shares(2), vec![50, 50]);
        assert_eq!(equal_shares(3), vec![35, 35, 30]);
        assert_eq!(equal_shares(5), vec![20; 5]);
    }

    #[test]
    fn old_project_without_report_loads_and_blank_is_blank() {
        let d: ReportDesign = serde_json::from_str("{}").unwrap();
        assert!(d.is_blank());
        let b: DesignBlock = serde_json::from_str(r#"{"id":"b1"}"#).unwrap();
        assert_eq!(b.kind, DesignBlockKind::Text { template: String::new() });
    }
}
