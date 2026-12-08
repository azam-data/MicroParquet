//! OB3c: Paginated Report Studio — A4/Letter portrait & landscape paper reports,
//! flowing tables with repeated headers, live measure numbers in narrative text,
//! sections, auto-generated Table of Contents, and print-safe vector PDF export.

use crate::charts::pdf::add_fonts;
use crate::design::active_palette;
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
    },
    PageBreak,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReportDocument {
    pub title: String,
    pub subtitle: String,
    pub as_of: String,
    pub confidentiality: Option<String>,
    pub paper: PaperSize,
    pub orientation: Orientation,
    pub margin_mm: f32,
    pub include_toc: bool,
    pub blocks: Vec<ReportBlock>,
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
    Paragraph { text: String },
    KpiRow { items: Vec<(String, String, Option<String>)> },
    TableSlice { title: String, headers: Vec<String>, rows: Vec<Vec<String>>, is_continuation: bool },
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
}

/// Lays out `doc` into concrete paginated pages with flowing tables (repeating headers on
/// continuation pages), resolved live numbers, and exact Table of Contents page numbers.
pub fn paginate_report(doc: &ReportDocument, live_values: &HashMap<String, String>) -> Result<PaginatedReport> {
    if doc.blocks.is_empty() {
        bail!("Report document has no content blocks.");
    }
    let (_w_mm, h_mm) = doc.paper.dims_mm(doc.orientation);
    let header_mm = 12.0_f32;
    let footer_mm = 10.0_f32;
    let body_h_mm = (h_mm - 2.0 * doc.margin_mm - header_mm - footer_mm).max(60.0);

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
            *used = 0.0;
        }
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
                let est_lines = ((resolved.chars().count() as f32 / 90.0).ceil().max(1.0)) as usize;
                let need = est_lines as f32 * 4.8 + 4.0;
                if used_h + need > body_h_mm {
                    flush_page(&mut pages, &mut cur_elems, &mut used_h);
                }
                cur_elems.push(PlacedElement::Paragraph { text: resolved });
                used_h += need;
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
            ReportBlock::FlowTable { title, headers, rows } => {
                let title_h = 7.0_f32;
                let hdr_h = 6.5_f32;
                let row_h = 5.5_f32;

                let mut row_idx = 0usize;
                let mut is_cont = false;
                while row_idx < rows.len() || (rows.is_empty() && !is_cont) {
                    let overhead = title_h + hdr_h + 4.0;
                    if used_h + overhead + row_h > body_h_mm {
                        flush_page(&mut pages, &mut cur_elems, &mut used_h);
                    }
                    let avail = (body_h_mm - used_h - overhead).max(row_h);
                    let fit = ((avail / row_h).floor() as usize).max(1);
                    let end = (row_idx + fit).min(rows.len());
                    if is_cont {
                        repeated_table_headers += 1;
                    }
                    cur_elems.push(PlacedElement::TableSlice {
                        title: if is_cont {
                            format!("{title} (continued)")
                        } else {
                            title.clone()
                        },
                        headers: headers.clone(),
                        rows: rows[row_idx..end].to_vec(),
                        is_continuation: is_cont,
                    });
                    used_h += overhead + (end - row_idx) as f32 * row_h;
                    row_idx = end;
                    is_cont = true;
                    if row_idx < rows.len() {
                        flush_page(&mut pages, &mut cur_elems, &mut used_h);
                    } else if rows.is_empty() {
                        break;
                    }
                }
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
    let total_pages = paginated.pages.len();
    let content_w = w_mm - 2.0 * m;

    let from_top = |top_mm: f32| -> Mm { Mm(h_mm - top_mm) };

    for (pi, page) in paginated.pages.iter().enumerate() {
        let (pg, ly) = if pi == 0 {
            (p0, l0)
        } else {
            pdf.add_page(Mm(w_mm), Mm(h_mm), "Layer 1")
        };
        let layer = pdf.get_page(pg).get_layer(ly);

        // Running header
        layer.set_fill_color(pdf_rgb(pal.text.primary));
        layer.use_text(&doc.title, 10.0, Mm(m), from_top(m + 3.0), &fonts.semibold);
        if !doc.as_of.is_empty() {
            layer.set_fill_color(pdf_rgb(pal.text.secondary));
            layer.use_text(&doc.as_of, 8.5, Mm(w_mm - m - 36.0), from_top(m + 3.0), &fonts.regular);
        }

        let mut y = m + 12.0;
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
                    // Simple word-wrap at ~90 chars per line
                    let mut line = String::new();
                    for word in text.split_whitespace() {
                        if !line.is_empty() && line.len() + 1 + word.len() > 92 {
                            layer.use_text(&line, 9.5, Mm(m), from_top(y + 3.2), &fonts.regular);
                            y += 4.6;
                            line.clear();
                        }
                        if !line.is_empty() {
                            line.push(' ');
                        }
                        line.push_str(word);
                    }
                    if !line.is_empty() {
                        layer.use_text(&line, 9.5, Mm(m), from_top(y + 3.2), &fonts.regular);
                        y += 5.5;
                    }
                    y += 2.0;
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
                    y += 20.0;
                }
                PlacedElement::TableSlice { title, headers, rows, .. } => {
                    layer.set_fill_color(pdf_rgb(pal.text.primary));
                    layer.use_text(title, 10.0, Mm(m), from_top(y + 3.5), &fonts.semibold);
                    y += 6.5;
                    let ncols = headers.len().max(1);
                    let col_w = content_w / ncols as f32;
                    layer.set_fill_color(pdf_rgb(pal.text.primary));
                    for (ci, h) in headers.iter().enumerate() {
                        layer.use_text(h, 8.5, Mm(m + ci as f32 * col_w), from_top(y + 3.0), &fonts.semibold);
                    }
                    y += 6.0;
                    layer.set_fill_color(pdf_rgb(pal.text.primary));
                    for row in rows {
                        for (ci, cell) in row.iter().take(ncols).enumerate() {
                            layer.use_text(cell, 8.5, Mm(m + ci as f32 * col_w), from_top(y + 3.0), &fonts.regular);
                        }
                        y += 5.2;
                    }
                    y += 3.0;
                }
            }
        }

        // Running footer: confidentiality + Page n of N
        let mut foot = Vec::new();
        if let Some(conf) = &doc.confidentiality {
            if !conf.is_empty() {
                foot.push(conf.clone());
            }
        }
        foot.push(format!("Page {} of {}", page.page_number, total_pages));
        layer.set_fill_color(pdf_rgb(pal.text.secondary));
        layer.use_text(foot.join("   \u{b7}   "), 8.0, Mm(m), Mm(m - 3.0), &fonts.regular);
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

    /// The paper document for the PDF. `table` gives a table block's headers and rows from the engine (or why it can't);
    /// chart blocks are listed in the second value: the PDF does not draw charts yet (R13).
    pub fn to_document(
        &self,
        fallback_title: &str,
        margin_mm: f32,
        mut table: impl FnMut(&str) -> Result<(String, Vec<String>, Vec<Vec<String>>)>,
    ) -> Result<(ReportDocument, Vec<String>)> {
        let mut blocks = Vec::new();
        let mut charts = Vec::new();
        for b in &self.blocks {
            match &b.kind {
                DesignBlockKind::Heading { text } => blocks.push(ReportBlock::SectionHeading { title: text.clone(), subtitle: None }),
                DesignBlockKind::Text { template } => blocks.push(ReportBlock::Narrative { template: template.clone() }),
                DesignBlockKind::KpiStrip { measures } => blocks.push(ReportBlock::KpiStrip {
                    items: measures.iter().map(|m| (m.clone(), format!("{{{{{m}}}}}"), None)).collect(),
                }),
                DesignBlockKind::Table { tab } => {
                    if tab.is_empty() {
                        bail!("A table block has no table. Pick a pivot tab for it, or delete the block.");
                    }
                    let (title, headers, rows) = table(tab)?;
                    blocks.push(ReportBlock::FlowTable { title, headers, rows });
                }
                DesignBlockKind::Chart { tab } => charts.push(tab.clone()),
                DesignBlockKind::PageBreak => blocks.push(ReportBlock::PageBreak),
            }
        }
        let title = if self.title.trim().is_empty() { fallback_title.to_string() } else { self.title.trim().to_string() };
        let doc = ReportDocument {
            title,
            subtitle: String::new(),
            as_of: String::new(),
            confidentiality: None,
            paper: self.paper,
            orientation: self.orientation,
            margin_mm,
            include_toc: false,
            blocks,
        };
        Ok((doc, charts))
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

    #[test]
    fn old_project_without_report_loads_and_blank_is_blank() {
        let d: ReportDesign = serde_json::from_str("{}").unwrap();
        assert!(d.is_blank());
        let b: DesignBlock = serde_json::from_str(r#"{"id":"b1"}"#).unwrap();
        assert_eq!(b.kind, DesignBlockKind::Text { template: String::new() });
    }
}
