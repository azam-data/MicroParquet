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
    },
    /// Paragraph supporting `{{measure_key}}` live number placeholders.
    Narrative {
        template: String,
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
    Heading { title: String, subtitle: Option<String> },
    /// Text wrapped to the page's width (a long text is cut at a line and goes on in the next page's paragraph).
    Paragraph { text: String },
    KpiRow { items: Vec<(String, String, Option<String>)> },
    /// A part of a table on one page: its columns' widths (mm) and alignment, the header and the rows that fit.
    TableSlice { title: String, headers: Vec<String>, rows: Vec<Vec<String>>, is_continuation: bool, widths: Vec<f32>, right: Vec<bool> },
    /// A small line under a table.
    Note { text: String },
    Chart { chart: Box<ChartData>, divisor: f64, decimals: usize, unit: String, height_mm: f32 },
    /// R14: an extended chart form, drawn with the layout of its dashboard tile.
    Extended { data: Box<crate::charts::extended::ExtendedData>, title: String, height_mm: f32 },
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
const BODY_PT: f32 = 9.5;
const BODY_LINE_MM: f32 = 4.6;
const PARA_GAP_MM: f32 = 2.5;
const TABLE_PT: f32 = 8.0;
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

/// The height a chart takes on a page `content_w` wide with `body_h` of room.
pub fn chart_height_mm(content_w: f32, body_h: f32) -> f32 {
    (content_w * 0.55).min(body_h - 4.0).max(40.0)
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

    let mut pages: Vec<PaginatedPage> = Vec::new();
    let mut toc_entries: Vec<(String, usize)> = Vec::new();
    let mut repeated_table_headers = 0usize;
    let mut missing_live_keys = Vec::new();

    // Reserve page 1 for Table of Contents when enabled.
    let toc_offset = if doc.include_toc { 1usize } else { 0usize };
    let mut cur_elems: Vec<PlacedElement> = Vec::new();
    let mut used_h = 0.0_f32;

    let flush_page = |pages: &mut Vec<PaginatedPage>, cur: &mut Vec<PlacedElement>, used: &mut f32| {
        if !cur.is_empty() {
            let pno = pages.len() + 1 + toc_offset;
            pages.push(PaginatedPage {
                page_number: pno,
                elements: std::mem::take(cur),
            });
        }
        *used = 0.0;
    };

    for block in &doc.blocks {
        match block {
            ReportBlock::PageBreak => {
                flush_page(&mut pages, &mut cur_elems, &mut used_h);
            }
            ReportBlock::SectionHeading { title, subtitle } => {
                let need = if subtitle.is_some() { 16.0 } else { 11.0 };
                if used_h + need > body_h_mm {
                    flush_page(&mut pages, &mut cur_elems, &mut used_h);
                }
                let pno = pages.len() + 1 + toc_offset;
                toc_entries.push((title.clone(), pno));
                cur_elems.push(PlacedElement::Heading {
                    title: title.clone(),
                    subtitle: subtitle.clone(),
                });
                used_h += need;
            }
            ReportBlock::Narrative { template } => {
                let (resolved, mut miss) = resolve_live_text(template, live_values);
                missing_live_keys.append(&mut miss);
                // R13: wrapped to the page's width; what does not fit goes on at the top of the next page
                let lines = wrap_text_mm(&resolved, content_w, BODY_PT, FontKind::Regular);
                let mut i = 0usize;
                while i < lines.len() {
                    let mut fit = ((body_h_mm - used_h - PARA_GAP_MM) / BODY_LINE_MM).floor().max(0.0) as usize;
                    if fit == 0 {
                        if !cur_elems.is_empty() {
                            flush_page(&mut pages, &mut cur_elems, &mut used_h);
                            continue;
                        }
                        fit = 1;
                    }
                    let end = (i + fit).min(lines.len());
                    let text = if i == 0 && end == lines.len() { resolved.clone() } else { lines[i..end].join("\n") };
                    cur_elems.push(PlacedElement::Paragraph { text });
                    used_h += (end - i) as f32 * BODY_LINE_MM + PARA_GAP_MM;
                    i = end;
                    if i < lines.len() {
                        flush_page(&mut pages, &mut cur_elems, &mut used_h);
                    }
                }
            }
            ReportBlock::KpiStrip { items } => {
                let need = 22.0_f32;
                if used_h + need > body_h_mm {
                    flush_page(&mut pages, &mut cur_elems, &mut used_h);
                }
                let mut resolved_items = Vec::with_capacity(items.len());
                for (lbl, v_tpl, d_opt) in items {
                    let (rv, mut miss) = resolve_live_text(v_tpl, live_values);
                    missing_live_keys.append(&mut miss);
                    let rd = d_opt.as_ref().map(|dt| {
                        let (r, mut m) = resolve_live_text(dt, live_values);
                        missing_live_keys.append(&mut m);
                        r
                    });
                    resolved_items.push((lbl.clone(), rv, rd));
                }
                cur_elems.push(PlacedElement::KpiRow { items: resolved_items });
                used_h += need;
            }
            ReportBlock::FlowTable { title, headers, rows, right, label_cols, note } => {
                // R13: columns measured; a table wider than the page goes in parts, each with the row labels again
                let (widths, heads, cells) = measure_table(headers, rows, right);
                let parts = column_parts(title, &widths, *label_cols, content_w)?;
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
                        if used_h + overhead + REPORT_ROW_MM > body_h_mm {
                            flush_page(&mut pages, &mut cur_elems, &mut used_h);
                        }
                        let fit = (((body_h_mm - used_h - overhead) / REPORT_ROW_MM).floor().max(0.0) as usize).max(1);
                        let end = (start + fit).min(cells.len());
                        if cont {
                            repeated_table_headers += 1;
                        }
                        cur_elems.push(PlacedElement::TableSlice {
                            title: if cont { format!("{ptitle} (continued)") } else { ptitle.clone() },
                            headers: p_heads.clone(),
                            rows: cells[start..end].iter().map(|r| cols.iter().map(|&c| r[c].clone()).collect()).collect(),
                            is_continuation: cont,
                            widths: p_widths.clone(),
                            right: p_right.clone(),
                        });
                        used_h += overhead + (end - start) as f32 * REPORT_ROW_MM;
                        start = end;
                        if start >= cells.len() {
                            break;
                        }
                        flush_page(&mut pages, &mut cur_elems, &mut used_h);
                        cont = true;
                    }
                }
                if let Some(note) = note.as_ref().filter(|n| !n.trim().is_empty()) {
                    let lines = wrap_text_mm(note, content_w, NOTE_PT, FontKind::Regular).len().max(1);
                    let need = lines as f32 * NOTE_LINE_MM + 2.0;
                    if used_h + need > body_h_mm {
                        flush_page(&mut pages, &mut cur_elems, &mut used_h);
                    }
                    cur_elems.push(PlacedElement::Note { text: note.clone() });
                    used_h += need;
                }
            }
            ReportBlock::Chart { chart, divisor, decimals, unit } => {
                let h = chart_height_mm(content_w, body_h_mm);
                let need = h + 4.0;
                if used_h + need > body_h_mm {
                    flush_page(&mut pages, &mut cur_elems, &mut used_h);
                }
                cur_elems.push(PlacedElement::Chart { chart: chart.clone(), divisor: *divisor, decimals: *decimals, unit: unit.clone(), height_mm: h });
                used_h += need;
            }
            ReportBlock::Extended { data, title } => {
                let h = chart_height_mm(content_w, body_h_mm);
                let need = h + 4.0;
                if used_h + need > body_h_mm {
                    flush_page(&mut pages, &mut cur_elems, &mut used_h);
                }
                cur_elems.push(PlacedElement::Extended { data: data.clone(), title: title.clone(), height_mm: h });
                used_h += need;
            }
        }
    }
    flush_page(&mut pages, &mut cur_elems, &mut used_h);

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

fn pdf_rgb(c: crate::design::Rgb) -> Color {
    Color::Rgb(printpdf::Rgb::new(
        c.r as f32 / 255.0,
        c.g as f32 / 255.0,
        c.b as f32 / 255.0,
        None,
    ))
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

        let mut y = m + REPORT_HEADER_MM;
        for elem in &page.elements {
            match elem {
                PlacedElement::Toc { entries } => {
                    layer.set_fill_color(pdf_rgb(pal.brand.brand));
                    layer.use_text("Contents", 14.0, Mm(m), from_top(y + 4.0), &fonts.semibold);
                    y += 12.0;
                    for (sec, pno) in entries {
                        layer.set_fill_color(pdf_rgb(pal.text.primary));
                        layer.use_text(sec, 10.0, Mm(m + 2.0), from_top(y + 3.0), &fonts.regular);
                        layer.set_fill_color(pdf_rgb(pal.text.secondary));
                        layer.use_text(
                            format!("Page {pno}"),
                            9.5,
                            Mm(w_mm - m - 18.0),
                            from_top(y + 3.0),
                            &fonts.regular,
                        );
                        y += 6.5;
                    }
                }
                PlacedElement::Heading { title, subtitle } => {
                    layer.set_fill_color(pdf_rgb(pal.brand.brand));
                    layer.use_text(title, 12.5, Mm(m), from_top(y + 4.0), &fonts.semibold);
                    y += 7.0;
                    if let Some(sub) = subtitle {
                        layer.set_fill_color(pdf_rgb(pal.text.secondary));
                        layer.use_text(sub, 9.0, Mm(m), from_top(y + 3.0), &fonts.regular);
                        y += 5.5;
                    }
                    y += 2.0;
                }
                PlacedElement::Paragraph { text } => {
                    layer.set_fill_color(pdf_rgb(pal.text.primary));
                    for line in wrap_text_mm(text, content_w, BODY_PT, FontKind::Regular) {
                        layer.use_text(line, BODY_PT, Mm(m), from_top(y + 3.4), &fonts.regular);
                        y += BODY_LINE_MM;
                    }
                    y += PARA_GAP_MM;
                }
                PlacedElement::KpiRow { items } => {
                    let n = items.len().max(1);
                    let cw = content_w / n as f32;
                    for (i, (lbl, val, delta)) in items.iter().enumerate() {
                        let x = m + i as f32 * cw;
                        layer.set_fill_color(pdf_rgb(pal.text.secondary));
                        layer.use_text(lbl, 8.5, Mm(x), from_top(y + 3.0), &fonts.regular);
                        layer.set_fill_color(pdf_rgb(pal.text.primary));
                        layer.use_text(val, 14.0, Mm(x), from_top(y + 10.0), &fonts.semibold);
                        if let Some(d) = delta {
                            layer.set_fill_color(pdf_rgb(pal.status.good.fg));
                            layer.use_text(d, 8.0, Mm(x), from_top(y + 15.0), &fonts.regular);
                        }
                    }
                    y += 22.0;
                }
                PlacedElement::TableSlice { title, headers, rows, widths, right, .. } => {
                    layer.set_fill_color(pdf_rgb(pal.text.primary));
                    layer.use_text(title, 9.5, Mm(m), from_top(y + 4.0), &fonts.semibold);
                    y += TABLE_TITLE_MM;
                    let table_w: f32 = widths.iter().sum();
                    // where each column starts, and where a cell's text goes in it
                    let lefts: Vec<f32> = widths.iter().scan(m, |x, w| {
                        let l = *x;
                        *x += w;
                        Some(l)
                    }).collect();
                    let at = |c: usize, s: &str, bold: bool| -> f32 {
                        if right.get(c).copied().unwrap_or(false) {
                            lefts[c] + widths[c] - PAD_MM - text_w(s, TABLE_PT, bold)
                        } else {
                            lefts[c] + PAD_MM
                        }
                    };
                    layer.set_fill_color(pdf_rgb(pal.surfaces.surface_sunken));
                    layer.add_rect(printpdf::Rect::new(Mm(m), from_top(y + TABLE_HEAD_MM), Mm(m + table_w), from_top(y)).with_mode(printpdf::path::PaintMode::Fill));
                    layer.set_fill_color(pdf_rgb(pal.text.primary));
                    for (ci, h) in headers.iter().enumerate() {
                        layer.use_text(h, TABLE_PT, Mm(at(ci, h, true)), from_top(y + 4.1), &fonts.semibold);
                    }
                    y += TABLE_HEAD_MM;
                    hline(&layer, m, m + table_w, y, pal.lines.border_strong, 0.5);
                    layer.set_fill_color(pdf_rgb(pal.text.primary));
                    for row in rows {
                        for (ci, cell) in row.iter().enumerate().take(widths.len()) {
                            if !cell.is_empty() {
                                layer.use_text(cell, TABLE_PT, Mm(at(ci, cell, false)), from_top(y + 3.6), &fonts.regular);
                            }
                        }
                        y += REPORT_ROW_MM;
                    }
                    hline(&layer, m, m + table_w, y + 0.6, pal.lines.border_subtle, 0.3);
                    y += TABLE_GAP_MM;
                }
                PlacedElement::Note { text } => {
                    layer.set_fill_color(pdf_rgb(pal.text.secondary));
                    for line in wrap_text_mm(text, content_w, NOTE_PT, FontKind::Regular) {
                        layer.use_text(line, NOTE_PT, Mm(m), from_top(y + 2.8), &fonts.regular);
                        y += NOTE_LINE_MM;
                    }
                    y += 2.0;
                }
                PlacedElement::Chart { chart, divisor, decimals, unit, height_mm } => {
                    let opts = LayoutOpts { dark: false, divisor: *divisor, decimals: *decimals, unit: unit.clone(), bare: false, colours: None };
                    let area = ChartArea { left_mm: m, top_mm: h_mm - y, width_mm: content_w, height_mm: *height_mm };
                    let drawn = draw_chart(&layer, &fonts, chart, &opts, area).context("A chart of the report could not be drawn on the PDF page")?;
                    charts += 1;
                    if let Some(msg) = drawn.message {
                        chart_problems.push(format!("page {}: {}", page.page_number, msg));
                    }
                    y += height_mm + 4.0;
                }
                PlacedElement::Extended { data, title, height_mm } => {
                    // the tile's layout, in points and always light, drawn over the same area a chart block takes
                    let area = ChartArea { left_mm: m, top_mm: h_mm - y, width_mm: content_w, height_mm: *height_mm };
                    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(area.width_mm / (25.4 / 72.0), area.height_mm / (25.4 / 72.0)));
                    let layout = crate::charts::extended::extended_layout(data, title, rect, false).map_err(anyhow::Error::msg).with_context(|| format!("The chart '{title}' could not be drawn on the PDF page"))?;
                    crate::charts::pdf::draw_layout(&layer, &fonts, &layout, area);
                    charts += 1;
                    y += height_mm + 4.0;
                }
            }
        }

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
        }
    }

    /// A new, empty block of each kind, in the order the designer offers them.
    pub fn starters() -> [DesignBlockKind; 6] {
        [
            DesignBlockKind::Heading { text: String::new() },
            DesignBlockKind::Text { template: String::new() },
            DesignBlockKind::KpiStrip { measures: Vec::new() },
            DesignBlockKind::Table { tab: String::new() },
            DesignBlockKind::Chart { tab: String::new() },
            DesignBlockKind::PageBreak,
        ]
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesignBlock {
    /// Stable within the report ("b1", "b2", …): the designer selects and the engine caches a block by it.
    pub id: String,
    pub kind: DesignBlockKind,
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
}

impl ReportDesign {
    /// Whether the report is still as a new project has it (then the project saves nothing for it).
    pub fn is_blank(&self) -> bool {
        *self == ReportDesign::default()
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.blocks.iter().position(|b| b.id == id)
    }

    /// Adds a block after the block `after` (by id; `None` or an id that is gone: at the end). Returns the new block's id.
    pub fn add(&mut self, kind: DesignBlockKind, after: Option<&str>) -> String {
        let mut n = self.next_id.max(1);
        while self.blocks.iter().any(|b| b.id == format!("b{n}")) {
            n += 1;
        }
        let id = format!("b{n}");
        self.next_id = n + 1;
        let at = after.and_then(|a| self.index_of(a)).map(|i| i + 1).unwrap_or(self.blocks.len());
        self.blocks.insert(at, DesignBlock { id: id.clone(), kind });
        id
    }

    /// Moves a block one place up (`up`) or down. Returns whether it moved.
    pub fn shift(&mut self, id: &str, up: bool) -> bool {
        let Some(i) = self.index_of(id) else { return false };
        let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < self.blocks.len()) };
        match j {
            Some(j) => {
                self.blocks.swap(i, j);
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, id: &str) -> bool {
        match self.index_of(id) {
            Some(i) => {
                self.blocks.remove(i);
                true
            }
            None => false,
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
            match &b.kind {
                DesignBlockKind::Text { template } => {
                    let mut rest = template.as_str();
                    while let Some(s) = rest.find("{{") {
                        let after = &rest[s + 2..];
                        let Some(e) = after.find("}}") else { break };
                        push(after[..e].trim());
                        rest = &after[e + 2..];
                    }
                }
                DesignBlockKind::KpiStrip { measures } => measures.iter().for_each(|m| push(m)),
                _ => {}
            }
        }
        out
    }

    /// The paper document for the PDF. `data` gives a table or chart block's numbers from the engine (or why it can't);
    /// `as_of` is the as-of date read from the data ("31 Oct 2026"), when there is one.
    pub fn to_document(&self, fallback_title: &str, as_of: Option<&str>, mut data: impl FnMut(&DesignBlock) -> Result<ReportBlock>) -> Result<ReportDocument> {
        let mut blocks = Vec::new();
        for b in &self.blocks {
            match &b.kind {
                DesignBlockKind::Heading { text } => blocks.push(ReportBlock::SectionHeading { title: text.clone(), subtitle: None }),
                DesignBlockKind::Text { template } => blocks.push(ReportBlock::Narrative { template: template.clone() }),
                DesignBlockKind::KpiStrip { measures } => blocks.push(ReportBlock::KpiStrip {
                    items: measures.iter().map(|m| (m.clone(), format!("{{{{{m}}}}}"), None)).collect(),
                }),
                DesignBlockKind::Table { tab } => {
                    if tab.is_empty() {
                        bail!("A table block has no table. Pick a pivot tab or a data tab for it, or delete the block.");
                    }
                    blocks.push(data(b)?);
                }
                DesignBlockKind::Chart { tab } => {
                    if tab.is_empty() {
                        bail!("A chart block has no chart. Pick a chart tab for it, or delete the block.");
                    }
                    blocks.push(data(b)?);
                }
                DesignBlockKind::Extended { chart } => {
                    if chart.tab.is_empty() || chart.cat_col.is_empty() || chart.val_col.is_empty() {
                        bail!("The chart '{}' has no table or columns. Send it to the report again from the Visuals library, or delete the block.", chart.title);
                    }
                    blocks.push(data(b)?);
                }
                DesignBlockKind::PageBreak => blocks.push(ReportBlock::PageBreak),
            }
        }
        let title = if self.title.trim().is_empty() { fallback_title.to_string() } else { self.title.trim().to_string() };
        let logo = self.logo.as_ref().map(|l| l.png()).transpose().context("The report's logo could not be read. Pick it again in the header settings.")?;
        Ok(ReportDocument {
            title,
            subtitle: String::new(),
            as_of: match as_of {
                Some(d) if !self.hide_as_of && !d.trim().is_empty() => format!("As of {}", d.trim()),
                _ => String::new(),
            },
            confidentiality: Some(self.footer.trim().to_string()).filter(|f| !f.is_empty()),
            paper: self.paper,
            orientation: self.orientation,
            margin_mm: crate::pdf_layout::LEFT_MM,
            include_toc: false,
            blocks,
            logo,
            page_numbers: !self.hide_page_numbers,
        })
    }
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
        let p = paginate_report(&doc(Orientation::Portrait, vec![ReportBlock::Narrative { template: long.clone() }]), &HashMap::new()).expect("paginated");
        assert!(p.pages.len() >= 2, "900 words run past one page");
        let content = 210.0 - 2.0 * crate::pdf_layout::LEFT_MM;
        let mut words = Vec::new();
        for e in p.pages.iter().flat_map(|pg| &pg.elements) {
            let PlacedElement::Paragraph { text } = e else { continue };
            for line in crate::pdf_layout::wrap_text_mm(text, content, BODY_PT, FontKind::Regular) {
                assert!(text_width_mm(&line, BODY_PT, FontKind::Regular) <= content + 0.01);
                words.extend(line.split_whitespace().map(str::to_string));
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

    #[test]
    fn old_project_without_report_loads_and_blank_is_blank() {
        let d: ReportDesign = serde_json::from_str("{}").unwrap();
        assert!(d.is_blank());
        let b: DesignBlock = serde_json::from_str(r#"{"id":"b1"}"#).unwrap();
        assert_eq!(b.kind, DesignBlockKind::Text { template: String::new() });
    }
}
