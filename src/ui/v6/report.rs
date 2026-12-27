//! v6 R1: the Report page, as the prototype draws it (`renderReportStudio`): the 42 px toolbar (A4 or Letter, Portrait or
//! Landscape, Logo…, Live or Frozen, Watermark, + / Insert Block, Preflight Check, Export PDF, Burst PDF), the white pages on the
//! canvas (running header, blocks, running footer, the watermark across the page) and, in Author mode, the 280 px inspector
//! (`report_inspector`).
//!
//! A block is selected by a click; its words are then typed in place (marks and live tokens as typed). A block is moved by its
//! grip, copied or deleted from its hover toolbar, and a new block goes in from the insert menu. Every number comes from the
//! engine (measure tokens, pivot tables, data tables, charts); this file only lays out and asks. Every edit is one undo step
//! through `settle_report_edit`.

use super::model::{button, button_size, colours, galley, line_h, Look, Mc};
use super::top_bar::{seg, seg_height, seg_width};
use crate::ui::emoji;
use crate::ui::prelude::*;
use micro_parquet::report_studio::{DesignBlock, DesignBlockKind, DropSide, FrozenValues, Orientation, PaperSize, TableText, Watermark};
use std::collections::HashMap;

/// The wording of the page, in one place (the prototype's words).
pub mod words {
    pub const A4: &str = "A4";
    pub const LETTER: &str = "Letter";
    pub const PORTRAIT: &str = "Portrait";
    pub const LANDSCAPE: &str = "Landscape";
    pub const LOGO: &str = "Logo\u{2026}";
    pub const LOGO_TIP: &str = "Pick a picture: it is shown at the top of every page";
    pub const LIVE: &str = "\u{25cf} Live";
    pub const FROZEN: &str = "\u{2744} Frozen";
    pub const LIVE_TIP: &str = "Switch Live Data vs Frozen Audit Snapshot";
    pub const WATERMARK: &str = "Watermark: ";
    pub const WATERMARK_TIP: &str = "Page Watermark";
    pub const INSERT: &str = "+ / Insert Block";
    pub const PREFLIGHT: &str = "\u{2713} Preflight Check";
    pub const EXPORT_PDF: &str = "Export PDF";
    pub const BURST: &str = "Burst PDF";
    pub const BURST_TIP: &str = "One PDF per value of a column, e.g. per branch";
    pub const READ_ONLY: &str = "Viewer mode is read-only. Switch to Author mode to edit the report.";
    pub const LIVE_HEAD: &str = "Live data";
    pub const MENU_TITLE: &str = "Insert Block (/)";
    pub const EMPTY: &str = "This report has no blocks yet. Press + / Insert Block, or pick a slash command at the right.";
    pub const EMPTY_VIEWER: &str = "This report has no blocks.";
    pub const PAGE_BREAK: &str = "Page break";
    pub const HEADING_HINT: &str = "Heading";
    pub const TEXT_HINT: &str = "Type here. **bold**, _italic_, {{Measure}} for a live number, / for a new block.";
    pub const CALLOUT_HINT: &str = "Callout text";
    pub const LEFT_HINT: &str = "Left column";
    pub const RIGHT_HINT: &str = "Right column";
    pub const KPI_EMPTY: &str = "No measures on this strip yet: add them in the inspector at the right.";
    pub const TABLE_EMPTY: &str = "No table picked yet: pick a pivot or a data tab in the inspector at the right.";
    pub const CHART_EMPTY: &str = "No chart picked yet: pick a chart tab in the inspector at the right.";
    pub const SUMMARY_TABLE: &str = "Summary Table";
    pub const WORKING: &str = "Calculating\u{2026}";
    pub const READING: &str = "Reading every row\u{2026}";
    pub const PREPARED: &str = "Prepared";
    pub const APPROVED: &str = "Approved";
    pub const SIGN_PREPARED_HINT: &str = "Prepared by";
    pub const SIGN_APPROVED_HINT: &str = "Approved by";
    pub const NOT_WORKED_OUT: &str = "not a measure of this project, or could not be worked out";
    pub const BEING_WORKED_OUT: &str = "being worked out";
    pub const GRIP_TIP: &str = "Drag to reorder block \u{b7} Click for options";
    pub const INSERT_TIP: &str = "Insert block below";
    pub const DUPLICATE_TIP: &str = "Duplicate";
    pub const DELETE_TIP: &str = "Delete";
    pub const WIDTH_TIP: &str = "Drag to make this block wider or narrower";
    pub const HEIGHT_TIP: &str = "Drag to set this block's height";
    pub const KEEP_ONE: &str = "Keep at least one block on the page";
    pub const FROZE: &str = "Frozen audit snapshot locked";
    pub const BACK_LIVE: &str = "Switched back to Live measure tokens";
    pub const FREEZE_WAIT: &str = "The report's measures are still being worked out. Freeze again in a moment.";
}

/// The room under a chart on the printed page (mm); a block's height includes it.
const CHART_GAP_MM: f32 = 4.0;
/// The shortest a chart is drawn (mm of the printed page).
const CHART_MIN_MM: f32 = 10.0;

/// What the page asks for after it was drawn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RepAct {
    Paper(PaperSize),
    Orientation(Orientation),
    PickLogo,
    Freeze(bool),
    Watermark(Watermark),
    /// Open the insert menu at `at`, to put a block after `after` (the end of the report when `None`).
    OpenMenu { after: Option<String>, at: egui::Pos2 },
    Insert { kind: DesignBlockKind, after: Option<String> },
    Select(String),
    Duplicate(String),
    Delete(String),
    Shift(String, bool),
    Place(String, String, DropSide),
    Width(String, f32),
    Beside(String, bool),
    Height(String, Option<f32>),
    SameHeight(String, bool),
    ExportPdf,
    Preflight,
    Burst,
    CopyToken(String),
    /// v6 U3: one change of the format bar.
    Format(micro_parquet::report_text::FormatEdit),
}

/// The paper's inks (the page is white in the dark theme too) and the brand colour on it.
#[derive(Clone, Copy)]
pub(crate) struct Ink {
    pub accent: egui::Color32,
    pub callout: egui::Color32,
    pub bad: egui::Color32,
}

fn ink() -> Ink {
    let p = micro_parquet::design::active_palette(false);
    let accent = theme::rgb(p.brand.brand);
    let t = theme::REP_CALLOUT_TINT;
    let mix = |v: u8| (v as f32 * t + 255.0 * (1.0 - t)).round() as u8;
    Ink { accent, callout: egui::Color32::from_rgb(mix(accent.r()), mix(accent.g()), mix(accent.b())), bad: theme::rgb(p.status.bad.fg) }
}

/// A text format at `size` with the prototype's line box (`leading` × size).
fn fmt(size: f32, family: egui::FontFamily, colour: egui::Color32, leading: f32) -> egui::TextFormat {
    egui::TextFormat { font_id: egui::FontId::new(size, family), color: colour, line_height: Some(size * leading), ..Default::default() }
}

/// The running footer: text with its marks as the page shows it: **bold** in the bold face, _italic_ slanted, links in the brand colour and
/// underlined (`report_marks` reads them, as the PDF does).
pub(crate) fn marked_job(text: &str, size: f32, colour: egui::Color32, leading: f32, width: f32, accent: egui::Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for run in micro_parquet::report_marks::parse(text) {
        let family = if run.bold { theme::family_bold() } else { egui::FontFamily::Proportional };
        let mut f = fmt(size, family, if run.link.is_some() { accent } else { colour }, leading);
        f.italics = run.italic;
        if run.link.is_some() {
            f.underline = egui::Stroke::new(1.0_f32, accent);
        }
        job.append(&run.text, 0.0, f);
    }
    job.wrap.max_width = width.max(1.0);
    job
}

/// Upper-case words with the given letter spacing (`tracking` in em).
fn caps_job(s: &str, size: f32, family: egui::FontFamily, colour: egui::Color32, tracking: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mut f = fmt(size, family, colour, theme::SHELL_LINE);
    f.extra_letter_spacing = size * tracking;
    job.append(&s.to_uppercase(), 0.0, f);
    job
}

/// The page's size on screen, in points: the paper in mm at 96 pixels an inch (794 × 1123 for A4 portrait).
pub(crate) fn page_size(paper: PaperSize, orientation: Orientation) -> egui::Vec2 {
    let (w, h) = paper.dims_mm(orientation);
    egui::vec2((w * theme::REP_PX_PER_MM).round(), (h * theme::REP_PX_PER_MM).round())
}

/// What the blocks read while they are drawn.
pub(crate) struct BlockCtx<'a> {
    pub vals: &'a HashMap<String, String>,
    pub loading: bool,
    pub items: &'a HashMap<String, crate::ui::dashboard::ItemView>,
    pub tables: &'a HashMap<String, crate::app::ReportTableView>,
    pub data_ids: &'a std::collections::HashSet<String>,
    pub titles: &'a HashMap<String, String>,
    pub unit: micro_parquet::dashboard::ItemUnit,
    pub ink: Ink,
    /// The header's words while the report has none ("Pivotry Executive Report").
    pub fallback_title: String,
}

impl MicroParquetApp {
    /// The Report page (the rail's "Report").
    pub(crate) fn render_report_page6(&mut self, ui: &mut egui::Ui) {
        self.report_tick();
        self.report_pick_logo();
        let rc = self.report_ctx();
        let m = colours(self.dark_mode);
        let mg = theme::MARGIN_CENTRAL;
        let full = egui::Rect::from_min_max(ui.max_rect().min - egui::vec2(mg.left, mg.top), ui.max_rect().max + egui::vec2(mg.right, mg.bottom));
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::top_down(egui::Align::Min)));
        page.set_clip_rect(full.intersect(ui.clip_rect().expand2(egui::vec2(mg.left, mg.top))));
        let ui = &mut page;
        ui.painter().rect_filled(full, 0.0, m.canvas);
        let read_only = self.shell6.mode.is_read_only();
        let pre = self.shell6.capture_undo_snapshot();
        let mut acts: Vec<RepAct> = Vec::new();
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();

        let mut bar = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), theme::REP_BAR_H));
        let (from, to) = self.report_toolbar(ui, bar, &m, read_only, &mut acts, &mut rects);
        if !read_only {
            // the format bar: between the two groups of the toolbar, or on a row of its own under it
            let need = super::report_format::bar_width();
            let at = if to - from >= need + theme::REP_BAR_GAP {
                egui::pos2(from + theme::REP_BAR_GAP, bar.center().y)
            } else {
                let row = egui::Rect::from_min_size(bar.left_bottom(), egui::vec2(bar.width(), theme::REP_FMT_ROW_H));
                ui.painter().rect_filled(row, 0.0, m.c.surface);
                ui.painter().hline(row.x_range(), row.bottom() - 0.5, theme::line(m.c.border));
                bar.max.y = row.bottom();
                egui::pos2(row.left() + theme::REP_BAR_PAD_X, row.center().y)
            };
            self.report_format_bar(ui, at, &m, read_only, &mut acts, &mut rects);
        }
        let body = egui::Rect::from_min_max(egui::pos2(full.left(), bar.bottom()), full.max);
        let insp_w = if read_only { 0.0 } else { theme::REP_INSP_W.min(body.width() * 0.5) };
        let canvas = egui::Rect::from_min_max(body.min, egui::pos2(body.right() - insp_w, body.bottom()));
        self.report_canvas(ui, canvas, &rc, read_only, &mut acts, &mut rects);
        if !read_only {
            let side = egui::Rect::from_min_max(egui::pos2(canvas.right(), body.top()), body.max);
            self.report_inspector(ui, side, &m, &rc, &mut acts, &mut rects);
        }
        self.report_menu(ui, &m, &mut acts);
        self.report_pdf_dialogs(ui.ctx(), &m, &mut rects);
        self.ws.hint_rects = rects;
        let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
        for a in acts {
            self.apply_report_act(a, &rc);
        }
        self.shell6.settle_report_edit(pre, busy);
        if let Some(msg) = self.shell6.report_status.take() {
            self.status_message = msg;
        }
    }

    /// The toolbar; returns the room left between its two groups (from, to).
    fn report_toolbar(&mut self, ui: &mut egui::Ui, bar: egui::Rect, m: &Mc, read_only: bool, acts: &mut Vec<RepAct>, rects: &mut Vec<(String, egui::Rect)>) -> (f32, f32) {
        let c = &m.c;
        ui.painter().rect_filled(bar, 0.0, c.surface);
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, theme::line(c.border));
        let cy = bar.center().y;
        let edit_off = if read_only { Some(words::READ_ONLY) } else { None };
        let rep = &self.shell6.report;
        let mut x = bar.left() + theme::REP_BAR_PAD_X;
        let sh = seg_height();
        let seg_at = |ui: &mut egui::Ui, x: &mut f32, id: &str, items: &[(&str, bool)], tip: &str| -> (Option<usize>, egui::Rect) {
            let labels: Vec<&str> = items.iter().map(|(l, _)| *l).collect();
            let r = egui::Rect::from_min_size(egui::pos2(*x, cy - sh * 0.5), egui::vec2(seg_width(ui, &labels), sh));
            *x = r.right() + theme::REP_BAR_GAP;
            (seg(ui, id, r, items, tip, c), r)
        };
        let (p, r) = seg_at(ui, &mut x, "rep_paper", &[(words::A4, rep.paper == PaperSize::A4), (words::LETTER, rep.paper == PaperSize::Letter)], "");
        rects.push(("Paper".into(), r));
        if let (Some(i), None) = (p, edit_off) {
            acts.push(RepAct::Paper(if i == 0 { PaperSize::A4 } else { PaperSize::Letter }));
        }
        let (p, r) = seg_at(ui, &mut x, "rep_orient", &[(words::PORTRAIT, rep.orientation == Orientation::Portrait), (words::LANDSCAPE, rep.orientation == Orientation::Landscape)], "");
        rects.push(("Orientation".into(), r));
        if let (Some(i), None) = (p, edit_off) {
            acts.push(RepAct::Orientation(if i == 0 { Orientation::Portrait } else { Orientation::Landscape }));
        }
        let xs = |ui: &egui::Ui, x: f32, label: &str| -> egui::Rect {
            let s = button_size(ui, label, true);
            egui::Rect::from_min_size(egui::pos2(x, cy - s.y * 0.5), s)
        };
        let r = xs(ui, x, words::LOGO);
        x = r.right() + theme::REP_BAR_GAP;
        rects.push(("Logo".into(), r));
        if button(ui, r, words::LOGO, Look::Plain, true, edit_off, m).on_hover_text(words::LOGO_TIP).clicked() {
            acts.push(RepAct::PickLogo);
        }
        let frozen = rep.frozen.is_some();
        let (p, r) = seg_at(ui, &mut x, "rep_live", &[(words::LIVE, !frozen), (words::FROZEN, frozen)], words::LIVE_TIP);
        rects.push(("Live or Frozen".into(), r));
        if let (Some(i), None) = (p, edit_off) {
            acts.push(RepAct::Freeze(i == 1));
        }
        let shown = format!("{}{}", words::WATERMARK, rep.watermark.label());
        let items: Vec<(Watermark, String)> = Watermark::ALL.iter().map(|w| (*w, format!("{}{}", words::WATERMARK, w.label()))).collect();
        let g = galley(ui, &shown, theme::REP_SELECT_TEXT, egui::FontFamily::Proportional, c.text, None);
        let sw = g.size().x + 2.0 * theme::REP_SELECT_PAD.x + theme::VIS_SELECT_ARROW_W + 2.0;
        let sh2 = line_h(theme::REP_SELECT_TEXT) + 2.0 * theme::REP_SELECT_PAD.y + 2.0;
        let r = egui::Rect::from_min_size(egui::pos2(x, cy - sh2 * 0.5), egui::vec2(sw, sh2));
        x = r.right() + theme::REP_BAR_GAP;
        rects.push(("Watermark".into(), r));
        ui.interact(r, egui::Id::unique("rep_watermark_tip"), egui::Sense::hover()).on_hover_text(words::WATERMARK_TIP);
        if let Some(w) = super::visuals::select(ui, "rep_watermark", r, &shown, &items, &rep.watermark, theme::REP_SELECT_TEXT, theme::REP_SELECT_PAD, edit_off, m) {
            acts.push(RepAct::Watermark(w));
        }
        let r = xs(ui, x, words::INSERT);
        rects.push(("Insert Block".into(), r));
        if button(ui, r, words::INSERT, Look::Plain, true, edit_off, m).clicked() {
            acts.push(RepAct::OpenMenu { after: self.shell6.report.blocks.last().map(|b| b.id.clone()), at: egui::pos2(r.left(), r.bottom()) });
        }
        let from = r.right() + theme::REP_BAR_GAP;
        // the right group: Preflight Check, Export PDF, Burst PDF
        let burst = format!("{} {}", emoji::PRINTER, words::BURST);
        let mut rx = bar.right() - theme::REP_BAR_PAD_X;
        let mut right = |ui: &egui::Ui, label: &str| -> egui::Rect {
            let s = button_size(ui, label, true);
            let r = egui::Rect::from_min_size(egui::pos2(rx - s.x, cy - s.y * 0.5), s);
            rx = r.left() - theme::REP_BAR_RIGHT_GAP;
            r
        };
        let rb = right(ui, &burst);
        let re = right(ui, words::EXPORT_PDF);
        let rp = right(ui, words::PREFLIGHT);
        rects.push(("Burst PDF".into(), rb));
        rects.push(("Export PDF".into(), re));
        rects.push(("Preflight Check".into(), rp));
        if button(ui, rb, &burst, Look::Primary, true, None, m).on_hover_text(words::BURST_TIP).clicked() {
            acts.push(RepAct::Burst);
        }
        if button(ui, re, words::EXPORT_PDF, Look::Plain, true, None, m).clicked() {
            acts.push(RepAct::ExportPdf);
        }
        if button(ui, rp, words::PREFLIGHT, Look::Plain, true, None, m).clicked() {
            acts.push(RepAct::Preflight);
        }
        (from, rp.left())
    }

    /// The pages on the canvas.
    fn report_canvas(&mut self, ui: &mut egui::Ui, canvas: egui::Rect, rc: &crate::ui::shell6::ReportCtx, read_only: bool, acts: &mut Vec<RepAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let ink = ink();
        let live = self.shell6.report_live_with(rc.active_info.as_ref().map(|(_, r, c)| (*r, *c)));
        let vals = self.shell6.report.token_values(live);
        let data_ids: std::collections::HashSet<String> = self
            .shell6
            .report
            .blocks
            .iter()
            .filter(|b| matches!(&b.kind, DesignBlockKind::Table { tab } if self.report_data_table_index(tab).is_some()))
            .map(|b| b.id.clone())
            .collect();
        let titles: HashMap<String, String> = rc.pivot_tabs.iter().chain(rc.chart_tabs.iter()).chain(rc.data_tabs.iter()).cloned().collect();
        let unit = micro_parquet::report_studio::item_unit_of(self.num_format);
        let logo = crate::ui::shell6::report_logo_texture(ui.ctx(), &mut self.shell6);
        let bx = BlockCtx { vals: &vals, loading: self.shell6.report_live_loading, items: &self.dashboard_ui.items, tables: &self.report_tables, data_ids: &data_ids, titles: &titles, unit, ink, fallback_title: format!("{} Executive Report", micro_parquet::edition::APP_NAME) };
        let state = &mut self.shell6;
        let size = page_size(state.report.paper, state.report.orientation);
        let pages = state.report.page_rows();
        let n_pages = pages.len();
        let header_right = state.report.header_right(rc.as_of.as_ref().ok().map(String::as_str)).to_uppercase();
        let header_right = if state.report.frozen.is_some() || !header_right.is_empty() { header_right } else { words::LIVE_HEAD.to_uppercase() };
        let header_right = if state.report.frozen.is_none() && !header_right.contains(&words::LIVE_HEAD.to_uppercase()) {
            format!("{} \u{b7} {}", words::LIVE_HEAD.to_uppercase(), header_right)
        } else {
            header_right
        };
        let mut block_rects: Vec<(String, egui::Rect)> = Vec::new();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(canvas).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(canvas.intersect(ui.clip_rect()));
        egui::ScrollArea::both().id_salt("rep_canvas").auto_shrink([false, false]).show(&mut child, |ui| {
            let pad = theme::REP_CANVAS_PAD;
            let total_w = ui.available_width().max(size.x + 2.0 * pad);
            ui.set_min_width(total_w);
            let left = ui.max_rect().left() + ((total_w - size.x) * 0.5).max(pad);
            let mut y = ui.max_rect().top() + pad;
            for (pi, rows) in pages.iter().enumerate() {
                let r = egui::Rect::from_min_size(egui::pos2(left, y), egui::vec2(size.x, size.y));
                let h = draw_page(ui, state, r, pi, n_pages, rows, &header_right, logo.as_ref().map(|(_, t)| t), &bx, read_only, acts, &mut block_rects);
                rects.push((format!("Page {}", pi + 1), egui::Rect::from_min_size(r.min, egui::vec2(size.x, h))));
                y += h + theme::REP_PAGE_GAP;
            }
            let used = egui::Rect::from_min_max(ui.max_rect().min, egui::pos2(ui.max_rect().left() + total_w, y - theme::REP_PAGE_GAP + pad));
            ui.allocate_rect(used, egui::Sense::hover());
        });
        // a dragged block shows where it would go; let go to put it there, Escape to leave it
        if let Some(drag_id) = state.report_drag.clone().filter(|_| !read_only) {
            drag_feedback(ui, state, &drag_id, &block_rects, ink.accent, acts);
        }
        rects.extend(block_rects.iter().map(|(id, r)| (format!("Block {id}"), *r)));
        state.report_block_rects = block_rects;
    }

    /// Tests: one page action through the same path a click takes (one undo step, Viewer refusal), then the frame's change applied.
    #[cfg(test)]
    pub(crate) fn report_act_for_test(&mut self, a: RepAct) {
        let rc = self.report_ctx();
        let pre = self.shell6.capture_undo_snapshot();
        self.apply_report_act(a, &rc);
        self.shell6.settle_report_edit(pre, false);
        self.apply_pending_changes();
        if let Some(msg) = self.shell6.report_status.take() {
            self.status_message = msg;
        }
    }

    fn apply_report_act(&mut self, a: RepAct, rc: &crate::ui::shell6::ReportCtx) {
        let read_only = self.shell6.mode.is_read_only();
        let s = &mut self.shell6;
        match a {
            RepAct::ExportPdf => self.report_export_pdf(),
            RepAct::Preflight => self.shell6.report_dialog = Some(super::report_pdf::ReportDialog::Preflight),
            RepAct::Burst => self.open_burst_dialog(),
            RepAct::CopyToken(t) => self.status_message = format!("Copied {{{{{t}}}}}"),
            _ if read_only => s.report_status = Some(words::READ_ONLY.to_string()),
            RepAct::Paper(p) => s.report.paper = p,
            RepAct::Orientation(o) => s.report.orientation = o,
            RepAct::PickLogo => s.report_pick_logo = true,
            RepAct::Watermark(w) => s.report.watermark = w,
            RepAct::Format(e) => self.apply_report_format(e),
            RepAct::Freeze(false) => {
                s.report.frozen = None;
                s.report_status = Some(words::BACK_LIVE.to_string());
            }
            RepAct::Freeze(true) => {
                if s.report_live_loading {
                    s.report_status = Some(words::FREEZE_WAIT.to_string());
                } else {
                    let live = s.report_live_with(rc.active_info.as_ref().map(|(_, r, c)| (*r, *c)));
                    let at = chrono::Local::now().format("%d %b %Y %H:%M").to_string();
                    s.report.frozen = Some(FrozenValues { at, values: live.into_iter().collect() });
                    s.report_status = Some(words::FROZE.to_string());
                }
            }
            RepAct::OpenMenu { after, at } => s.report_menu = Some((after, at)),
            RepAct::Insert { kind, after } => {
                let kind = starter_with_defaults(kind, rc);
                let id = s.report.add(kind, after.as_deref());
                s.report_selected = Some(id.clone());
                s.report_focus = Some(id);
                s.report_menu = None;
            }
            RepAct::Select(id) => {
                if s.report_selected.as_deref() != Some(id.as_str()) {
                    s.report_focus = Some(id.clone());
                }
                s.report_selected = Some(id);
            }
            RepAct::Duplicate(id) => {
                if let Some(n) = s.report.duplicate(&id) {
                    s.report_selected = Some(n);
                }
            }
            RepAct::Delete(id) => {
                if s.report.blocks.len() <= 1 {
                    s.report_status = Some(words::KEEP_ONE.to_string());
                } else {
                    s.report.remove(&id);
                    if s.report_selected.as_deref() == Some(id.as_str()) {
                        s.report_selected = None;
                    }
                }
            }
            RepAct::Shift(id, up) => {
                s.report.shift(&id, up);
            }
            RepAct::Place(id, target, side) => {
                if s.report.place(&id, &target, side) {
                    s.report_selected = Some(id);
                }
            }
            RepAct::Width(id, pct) => {
                s.report.set_width(&id, pct);
            }
            RepAct::Beside(id, b) => {
                s.report.set_beside(&id, b);
            }
            RepAct::Height(id, mm) => {
                s.report.set_height(&id, mm);
            }
            RepAct::SameHeight(id, same) => {
                s.report.set_same_height(&id, same);
            }
        }
    }

    /// The insert menu (`openSlashCommandMenu`): the blocks with their slash commands, under the pointer.
    fn report_menu(&mut self, ui: &mut egui::Ui, m: &Mc, acts: &mut Vec<RepAct>) {
        let Some((after, at)) = self.shell6.report_menu.clone() else { return };
        let c = &m.c;
        let screen = ui.ctx().content_rect();
        let pos = egui::pos2(at.x.min(screen.right() - theme::REP_MENU_KEEP.x), (at.y + theme::REP_MENU_DROP).min(screen.bottom() - theme::REP_MENU_KEEP.y));
        let area = egui::Area::new(egui::Id::unique("rep_insert_menu")).order(egui::Order::Foreground).fixed_pos(pos).fade_in(false).show(ui.ctx(), |ui| {
            egui::Frame::NONE
                .fill(c.surface)
                .stroke(theme::line(c.border))
                .corner_radius(egui::epaint::CornerRadiusF32::same(theme::REP_MENU_RADIUS))
                .shadow(m.shadow_lg)
                .inner_margin(egui::epaint::MarginF32::same(theme::REP_MENU_PAD))
                .show(ui, |ui| {
                    let w = theme::REP_MENU_W - 2.0 * theme::REP_MENU_PAD - 2.0;
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                    let tg = ui.fonts_mut(|f| f.layout_job(caps_job(words::MENU_TITLE, theme::REP_MENU_TITLE, theme::family_semibold(), c.muted, 0.0)));
                    let th = tg.size().y + 2.0 * theme::REP_MENU_TITLE_PAD.y;
                    let (tr, _) = ui.allocate_exact_size(egui::vec2(w, th + 1.0 + theme::REP_CHIP_GAP), egui::Sense::hover());
                    ui.painter().galley(egui::pos2(tr.left() + theme::REP_MENU_TITLE_PAD.x, tr.top() + theme::REP_MENU_TITLE_PAD.y), tg, c.muted);
                    ui.painter().hline(tr.x_range(), tr.top() + th + 0.5, theme::line(c.border));
                    for kind in DesignBlockKind::starters() {
                        let lg = galley(ui, menu_label(&kind), theme::REP_MENU_TEXT, theme::family_medium(), c.text, None);
                        let cg = galley(ui, kind.command(), theme::REP_SLASH_CMD, egui::FontFamily::Monospace, c.accent, None);
                        let h = line_h(theme::REP_MENU_TEXT) + 2.0 * theme::REP_MENU_ITEM_PAD.y;
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::REP_TOOLS_RADIUS), c.hover);
                        }
                        ui.painter().galley(egui::pos2(r.left() + theme::REP_MENU_ITEM_PAD.x, r.center().y - lg.size().y * 0.5), lg, c.text);
                        ui.painter().galley(egui::pos2(r.right() - theme::REP_MENU_ITEM_PAD.x - cg.size().x, r.center().y - cg.size().y * 0.5), cg, c.accent);
                        if resp.clicked() {
                            acts.push(RepAct::Insert { kind, after: after.clone() });
                        }
                    }
                });
        });
        let outside = ui.input(|i| i.pointer.any_pressed()) && !ui.ctx().is_pointer_over_egui() || ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p)));
        if (outside && !acts.iter().any(|a| matches!(a, RepAct::Insert { .. } | RepAct::OpenMenu { .. }))) || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.shell6.report_menu = None;
        }
    }

    /// Export PDF: the report as a PDF, every number from the engine.
    fn report_export_pdf(&mut self) {
        #[cfg(not(test))]
        if let Some(dest) = rfd::FileDialog::new().add_filter("PDF Document", &["pdf"]).set_file_name("report.pdf").save_file() {
            let msg = match self.export_report_design(&dest) {
                Ok(m) => m,
                Err(e) => format!("PDF export failed: {e:#}"),
            };
            self.status_message = msg;
        }
    }
}

/// The insert menu's words for a block (`openSlashCommandMenu`).
fn menu_label(kind: &DesignBlockKind) -> &'static str {
    match kind {
        DesignBlockKind::Heading { .. } => "Heading 1",
        DesignBlockKind::Text { .. } => "Paragraph",
        DesignBlockKind::Callout { .. } => "Callout",
        DesignBlockKind::KpiStrip { .. } => "4-KPI Strip",
        DesignBlockKind::Columns { .. } => "2-Column Layout",
        DesignBlockKind::Table { .. } => "Live Table",
        DesignBlockKind::SignOff { .. } => "Approval Sign-Off",
        DesignBlockKind::PageBreak => "Page Break",
        DesignBlockKind::Chart { .. } | DesignBlockKind::Extended { .. } => "Chart",
    }
}

/// The inspector's words for a block (`Slash Commands` cards).
pub(crate) fn card_label(kind: &DesignBlockKind) -> &'static str {
    match kind {
        DesignBlockKind::Heading { .. } => "Heading 1",
        DesignBlockKind::Text { .. } => "Paragraph",
        DesignBlockKind::KpiStrip { .. } => "KPI Strip",
        DesignBlockKind::Columns { .. } => "2 Columns",
        DesignBlockKind::Table { .. } => "Live Table",
        DesignBlockKind::SignOff { .. } => "Sign-Off",
        DesignBlockKind::PageBreak => "Page Break",
        k => menu_label(k),
    }
}

/// A new block of `kind` as the prototype starts it: a KPI strip with the project's first four measures, a sign-off dated on
/// the report's as-of date; the rest empty, to be typed.
fn starter_with_defaults(kind: DesignBlockKind, rc: &crate::ui::shell6::ReportCtx) -> DesignBlockKind {
    match kind {
        DesignBlockKind::KpiStrip { measures } if measures.is_empty() => DesignBlockKind::KpiStrip { measures: rc.measures.iter().take(theme::REP_KPI_COLS).cloned().collect() },
        DesignBlockKind::SignOff { prepared_by, approved_by, date } if date.is_empty() => DesignBlockKind::SignOff { prepared_by, approved_by, date: rc.as_of.clone().unwrap_or_default() },
        k => k,
    }
}

/// One page: its paper, watermark, running header, the lines of blocks and the running footer. Returns its height.
#[allow(clippy::too_many_arguments)]
fn draw_page(
    ui: &mut egui::Ui,
    state: &mut crate::ui::shell6::Shell6Ui,
    r: egui::Rect,
    pi: usize,
    n_pages: usize,
    rows: &[Vec<usize>],
    header_right: &str,
    logo: Option<&egui::TextureHandle>,
    bx: &BlockCtx,
    read_only: bool,
    acts: &mut Vec<RepAct>,
    block_rects: &mut Vec<(String, egui::Rect)>,
) -> f32 {
    let bg = ui.painter().add(egui::Shape::Noop);
    let mark = ui.painter().add(egui::Shape::Noop);
    let inner_l = r.left() + theme::REP_PAGE_PAD.x;
    let inner_w = r.width() - 2.0 * theme::REP_PAGE_PAD.x;
    let mut y = r.top() + theme::REP_PAGE_PAD.y;
    // the running header: the logo and the header words at the left, live or frozen at the right
    let head_job = |s: &str| caps_job(s, theme::REP_HEAD_TEXT, egui::FontFamily::Proportional, theme::REP_SLATE_400, theme::REP_TRACKING_WIDER);
    let lg = ui.fonts_mut(|f| f.layout_job(head_job(state.report_title_or(&bx.fallback_title))));
    let rg = ui.fonts_mut(|f| f.layout_job(head_job(header_right)));
    let lh = line_h(theme::REP_HEAD_TEXT);
    let mut lx = inner_l;
    if let Some(tex) = logo {
        let [tw, th] = tex.resolution();
        let h = theme::REP_LOGO_H;
        let w = (h * tw as f32 / th.max(1) as f32).min(theme::REP_LOGO_MAX_W);
        let h = w * th as f32 / tw.max(1) as f32;
        let lr = egui::Rect::from_min_size(egui::pos2(lx, y + (lh - h) * 0.5), egui::vec2(w, h));
        ui.painter().image(tex.id(), lr, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        lx = lr.right() + theme::REP_LOGO_GAP;
    }
    ui.painter().galley(egui::pos2(lx, y), lg, theme::REP_SLATE_400);
    ui.painter().galley(egui::pos2(inner_l + inner_w - rg.size().x, y), rg, theme::REP_SLATE_400);
    let head_h = lh.max(if logo.is_some() { theme::REP_LOGO_H } else { 0.0 });
    y += head_h + theme::REP_HEAD_PAD;
    ui.painter().hline(inner_l..=inner_l + inner_w, y - 0.5, egui::Stroke::new(1.0_f32, theme::REP_SLATE_200));
    y += theme::REP_HEAD_GAP;

    // the blocks, line by line
    let page_blocks: Vec<usize> = rows.iter().flatten().copied().collect();
    let only_break = page_blocks.iter().all(|&i| state.report.blocks.get(i).is_some_and(|b| b.kind == DesignBlockKind::PageBreak));
    if pi == 0 && (page_blocks.is_empty() || (only_break && n_pages == 1)) {
        let g = ui.fonts_mut(|f| f.layout_job(marked_job(if read_only { words::EMPTY_VIEWER } else { words::EMPTY }, theme::REP_TEXT_TEXT, theme::REP_SLATE_400, theme::SHELL_LINE, inner_w, bx.ink.accent)));
        ui.painter().galley(egui::pos2(inner_l, y), g.clone(), theme::REP_SLATE_400);
        y += g.size().y + theme::REP_BLOCK_GAP;
    }
    let mm_px = theme::REP_PX_PER_MM;
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("rep_inner_w"), inner_w));
    let mut first_line = true;
    for row in rows {
        if read_only && row.iter().all(|&i| state.report.blocks.get(i).is_some_and(|b| b.kind == DesignBlockKind::PageBreak)) {
            continue;
        }
        if !first_line {
            y += theme::REP_BLOCK_GAP;
        }
        first_line = false;
        let pcts: Vec<u8> = row.iter().filter_map(|&i| state.report.blocks.get(i)).map(|b| b.width_pct()).collect();
        let geo = micro_parquet::report_studio::row_cells_mm(&pcts, inner_w, theme::REP_ROW_GAP);
        let line_ids: Vec<(String, bool)> = row.iter().filter_map(|&i| state.report.blocks.get(i)).map(|b| (b.id.clone(), b.same_height)).collect();
        let mut line_h_max = 0.0_f32;
        for (k, &bi) in row.iter().enumerate() {
            let Some(&(left, w)) = geo.get(k) else { continue };
            let n_blocks = state.report.blocks.len();
            let Some(block) = state.report.blocks.get_mut(bi) else { continue };
            // the room the block takes at least: its own height, or the tallest other block of its line (the frame before)
            let is_break = block.kind == DesignBlockKind::PageBreak;
            let fixed = if is_break { 0.0 } else { block.height_mm as f32 * mm_px };
            let matched = if block.same_height && row.len() > 1 && !is_break {
                line_ids.iter().filter(|(i, same)| *i != block.id && !*same).filter_map(|(i, _)| ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique(("rep_content_h", i.as_str()))))).fold(0.0_f32, f32::max)
            } else {
                0.0
            };
            let min_h = fixed.max(matched);
            let chart_id = egui::Id::unique(("rep_chart_h", block.id.as_str()));
            ui.ctx().data_mut(|d| {
                if min_h > 0.0 {
                    d.insert_temp(chart_id, (min_h - CHART_GAP_MM * mm_px).max(CHART_MIN_MM * mm_px));
                } else {
                    d.remove::<f32>(chart_id);
                }
            });
            let at = egui::pos2(inner_l + left, y);
            let h = draw_block(ui, SelCtx { selected: &mut state.report_selected, focus: &mut state.report_focus, drag: &mut state.report_drag, menu: &mut state.report_menu, text: &mut state.report_text }, block, at, w, min_h, bi, n_blocks, bx, read_only, acts);
            block_rects.push((block.id.clone(), egui::Rect::from_min_size(at, egui::vec2(w, h))));
            line_h_max = line_h_max.max(h);
        }
        y += line_h_max;
    }

    // the running footer, at the bottom of the paper (or under the blocks when they run past it)
    let fg = ui.fonts_mut(|f| f.layout_job(marked_job(&state.report.footer, theme::REP_HEAD_TEXT, theme::REP_SLATE_400, theme::SHELL_LINE, inner_w * 0.7, bx.ink.accent)));
    let pn = format!("Page {} of {}", pi + 1, n_pages);
    let pg = galley(ui, &pn, theme::REP_HEAD_TEXT, theme::family_semibold(), theme::REP_SLATE_500, None);
    let foot_h = theme::REP_HEAD_GAP + theme::REP_HEAD_PAD + lh.max(fg.size().y);
    let min_bottom = r.bottom() - theme::REP_PAGE_PAD.y;
    let fy = (y + theme::REP_HEAD_GAP).max(min_bottom - (foot_h - theme::REP_HEAD_GAP));
    ui.painter().hline(inner_l..=inner_l + inner_w, fy + 0.5, egui::Stroke::new(1.0_f32, theme::REP_SLATE_200));
    let ty = fy + theme::REP_HEAD_PAD;
    if !state.report.footer.trim().is_empty() {
        ui.painter().galley(egui::pos2(inner_l, ty), fg.clone(), theme::REP_SLATE_400);
    }
    if !state.report.hide_page_numbers {
        ui.painter().galley(egui::pos2(inner_l + inner_w - pg.size().x, ty), pg, theme::REP_SLATE_500);
    }
    let bottom = (ty + lh.max(fg.size().y) + theme::REP_PAGE_PAD.y).max(r.bottom());
    let paper = egui::Rect::from_min_max(r.min, egui::pos2(r.right(), bottom));

    // the paper under everything: its shadow, white, the hairline border; the watermark just above it
    let shadow = egui::epaint::Shadow { offset: [0, (theme::REP_PAGE_SHADOW_Y) as i8], blur: (theme::REP_PAGE_SHADOW_BLUR) as u8, spread: 0, color: egui::Color32::from_rgba_unmultiplied(15, 23, 42, theme::REP_PAGE_SHADOW_ALPHA) };
    ui.painter().set(
        bg,
        egui::Shape::Vec(vec![
            shadow.as_shape(paper, egui::epaint::CornerRadiusF32::same(theme::REP_PAGE_RADIUS)).into(),
            egui::Shape::rect_filled(paper, egui::epaint::CornerRadiusF32::same(theme::REP_PAGE_RADIUS), theme::REP_PAPER),
            egui::Shape::rect_stroke(paper, egui::epaint::CornerRadiusF32::same(theme::REP_PAGE_RADIUS), egui::Stroke::new(1.0_f32, theme::REP_SLATE_200), egui::StrokeKind::Middle),
        ]),
    );
    if let Some(word) = state.report.watermark.word() {
        let mut job = egui::text::LayoutJob::default();
        let ink = egui::Color32::from_rgba_unmultiplied(15, 23, 42, (theme::REP_WATERMARK_ALPHA * 255.0).round() as u8);
        let mut f = fmt(theme::REP_WATERMARK_TEXT, theme::family_bold(), ink, 1.0);
        f.extra_letter_spacing = theme::REP_WATERMARK_TEXT * theme::REP_WATERMARK_TRACKING;
        job.append(word, 0.0, f);
        let g = ui.fonts_mut(|f| f.layout_job(job));
        let angle = theme::REP_WATERMARK_DEG.to_radians();
        // turned about its middle, which sits on the paper's middle
        let half = g.size() * 0.5;
        let (s, cs) = angle.sin_cos();
        let off = egui::vec2(half.x * cs - half.y * s, half.x * s + half.y * cs);
        let pos = paper.center() - off;
        let clip = ui.clip_rect().intersect(paper);
        ui.painter().with_clip_rect(clip).set(mark, egui::epaint::TextShape::new(pos, g, ink).with_angle(angle));
    }
    paper.height()
}

/// The selection and drag state a block reads and writes (split out of `Shell6Ui` so the block itself can be borrowed).
pub(crate) struct SelCtx<'a> {
    pub selected: &'a mut Option<String>,
    pub focus: &'a mut Option<String>,
    pub drag: &'a mut Option<String>,
    pub menu: &'a mut Option<(Option<String>, egui::Pos2)>,
    pub text: &'a mut super::report_format::ReportTextState,
}

/// One block at `at`, `w` wide and at least `min_h` tall: its hover and selected look, its grip and hover toolbar, its content
/// (typed in place while it is selected), the edges that set its width and height. Returns its height.
#[allow(clippy::too_many_arguments)]
fn draw_block(ui: &mut egui::Ui, sel: SelCtx, block: &mut DesignBlock, at: egui::Pos2, w: f32, min_h: f32, bi: usize, n_blocks: usize, bx: &BlockCtx, read_only: bool, acts: &mut Vec<RepAct>) -> f32 {
    let id = block.id.clone();
    let selected = !read_only && sel.selected.as_deref() == Some(id.as_str());
    let prev = ui.ctx().data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("rep_block_rect", id.as_str()))));
    // the click that selects the block is under its content (a box being typed in keeps its clicks)
    let hit = prev.map(|r| ui.interact(r, egui::Id::unique(("rep_block", id.as_str())), if read_only { egui::Sense::hover() } else { egui::Sense::click() }));
    let bg = ui.painter().add(egui::Shape::Noop);
    // Viewer mode keeps the width of the words (its lines break as in Author mode and in the PDF)
    let (pad_l, pad_r, pad_y) = if read_only { ((theme::REP_BLOCK_PAD_L + theme::REP_BLOCK_PAD_R) * 0.5, (theme::REP_BLOCK_PAD_L + theme::REP_BLOCK_PAD_R) * 0.5, theme::REP_BLOCK_PAD_Y) } else { (theme::REP_BLOCK_PAD_L, theme::REP_BLOCK_PAD_R, theme::REP_BLOCK_PAD_Y) };
    let content = egui::Rect::from_min_size(at + egui::vec2(pad_l, pad_y), egui::vec2((w - pad_l - pad_r).max(1.0), f32::INFINITY));
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(content).layout(egui::Layout::top_down(egui::Align::Min)).id_salt(("rep_content", id.as_str())));
    cui.visuals_mut().override_text_color = None;
    *cui.visuals_mut() = egui::Visuals::light();
    let focus_now = selected && sel.focus.as_deref() == Some(id.as_str());
    let typed_slash = block_content(&mut cui, sel.text, block, selected, focus_now, content.width(), bx);
    if focus_now {
        *sel.focus = None;
    }
    let used = cui.min_rect().height().max(0.0);
    if !block.same_height {
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("rep_content_h", id.as_str())), used));
    }
    let h = used.max(min_h) + 2.0 * pad_y;
    let rect = egui::Rect::from_min_size(at, egui::vec2(w, h));
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("rep_block_rect", id.as_str())), rect));
    if typed_slash {
        *sel.menu = Some((Some(id.clone()), rect.left_bottom()));
    }
    if read_only {
        return h;
    }
    let hovered = ui.rect_contains_pointer(rect) && sel.drag.is_none();
    let accent = bx.ink.accent;
    let mut shapes = Vec::new();
    if hovered {
        shapes.push(egui::Shape::rect_filled(rect, egui::epaint::CornerRadiusF32::same(theme::REP_BLOCK_RADIUS), accent.gamma_multiply(theme::REP_BLOCK_HOVER_ALPHA)));
    }
    if selected {
        shapes.push(egui::Shape::rect_stroke(rect, egui::epaint::CornerRadiusF32::same(theme::REP_BLOCK_RADIUS), egui::Stroke::new(1.0_f32, accent.gamma_multiply(theme::REP_BLOCK_RING_ALPHA)), egui::StrokeKind::Middle));
    }
    ui.painter().set(bg, egui::Shape::Vec(shapes));
    if hit.as_ref().is_some_and(|r| r.clicked()) {
        acts.push(RepAct::Select(id.clone()));
    }
    // a grip being pulled keeps its widget while the pointer leaves the block, so the drag starts
    let grip_id = egui::Id::unique(("rep_grip", id.as_str()));
    if hovered || selected || ui.ctx().is_being_dragged(grip_id) {
        // the grip at the left: drag to move, click to select
        let gr = egui::Rect::from_min_size(rect.min + egui::vec2(theme::REP_GRIP_X, theme::REP_GRIP_Y - (line_h(theme::REP_GRIP_TEXT) - theme::REP_GRIP_TEXT) * 0.5), egui::vec2(theme::REP_GRIP_W, line_h(theme::REP_GRIP_TEXT)));
        let g = ui.interact(gr, grip_id, egui::Sense::click_and_drag()).on_hover_text(words::GRIP_TIP);
        let ink = if g.hovered() || g.dragged() { accent } else { theme::REP_SLATE_400 };
        ui.painter().text(gr.left_center(), egui::Align2::LEFT_CENTER, theme::ph::DOTS_SIX_VERTICAL, egui::FontId::new(theme::REP_GRIP_TEXT, theme::family_bold()), ink);
        if g.hovered() || g.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
            if g.drag_started() {
            *sel.drag = Some(id.clone());
        }
        if g.clicked() {
            acts.push(RepAct::Select(id.clone()));
        }
        // the hover toolbar at the top right: insert below, duplicate, delete
        let tools: [(&str, &str, bool); 3] = [("/", words::INSERT_TIP, false), (theme::ph::COPY, words::DUPLICATE_TIP, false), (theme::ph::X, words::DELETE_TIP, true)];
        let bw: Vec<f32> = tools.iter().map(|(t, _, _)| galley(ui, t, theme::REP_TOOLS_TEXT, egui::FontFamily::Proportional, egui::Color32::BLACK, None).size().x + 2.0 * theme::REP_TOOLS_BTN_PAD).collect();
        let th = line_h(theme::REP_TOOLS_TEXT);
        let tw = bw.iter().sum::<f32>() + theme::REP_TOOLS_GAP * 2.0 + 2.0 * theme::REP_TOOLS_PAD.x + 2.0;
        let tr = egui::Rect::from_min_size(egui::pos2(rect.right() - theme::REP_TOOLS_INSET - tw, rect.top() + theme::REP_TOOLS_INSET), egui::vec2(tw, th + 2.0 * theme::REP_TOOLS_PAD.y + 2.0));
        let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("rep_tools")));
        let p = p.with_clip_rect(ui.clip_rect());
        p.add(egui::epaint::Shadow { offset: [0, 1], blur: 2, spread: 0, color: egui::Color32::from_rgba_unmultiplied(15, 23, 42, 13) }.as_shape(tr, theme::REP_TOOLS_RADIUS));
        p.rect(tr, theme::REP_TOOLS_RADIUS, egui::Color32::from_white_alpha(242), egui::Stroke::new(1.0_f32, theme::REP_SLATE_200), egui::StrokeKind::Middle);
        let mut x = tr.left() + 1.0 + theme::REP_TOOLS_PAD.x;
        for (k, (label, tip, danger)) in tools.iter().enumerate() {
            let br = egui::Rect::from_min_size(egui::pos2(x, tr.top() + 1.0 + theme::REP_TOOLS_PAD.y), egui::vec2(bw[k], th));
            x = br.right() + theme::REP_TOOLS_GAP;
            let resp = ui.interact(br, egui::Id::unique(("rep_tool", id.as_str(), k)), egui::Sense::click()).on_hover_text(*tip);
            let ink = if resp.hovered() { if *danger { theme::REP_RED_600 } else { accent } } else { theme::REP_SLATE_900 };
            p.text(br.center(), egui::Align2::CENTER_CENTER, *label, egui::FontId::new(theme::REP_TOOLS_TEXT, egui::FontFamily::Proportional), ink);
            if resp.clicked() {
                acts.push(match k {
                    0 => RepAct::OpenMenu { after: Some(id.clone()), at: br.left_bottom() },
                    1 => RepAct::Duplicate(id.clone()),
                    _ => RepAct::Delete(id.clone()),
                });
            }
        }
    }
    // the U4/U5 freeform layout: the right edge sets the width, the bottom edge the height
    if !block.kind.full_width_only() {
        let strip = egui::Rect::from_min_max(egui::pos2(rect.right() - theme::REP_EDGE_GRAB * 0.5, rect.top() + th_tools()), egui::pos2(rect.right() + theme::REP_EDGE_GRAB * 0.5, rect.bottom()));
        let e = ui.interact(strip, egui::Id::unique(("rep_width", id.as_str())), egui::Sense::drag()).on_hover_text(words::WIDTH_TIP);
        if e.hovered() || e.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if let (true, Some(p)) = (e.dragged(), e.interact_pointer_pos()) {
            let line_w = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique("rep_inner_w"))).unwrap_or(w);
            acts.push(RepAct::Width(id.clone(), (p.x - at.x + theme::REP_ROW_GAP * 0.5) / line_w.max(1.0) * 100.0));
        }
        let strip = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - theme::REP_EDGE_GRAB * 0.5), egui::pos2(rect.right() - theme::REP_EDGE_GRAB * 0.5, rect.bottom() + theme::REP_EDGE_GRAB * 0.5));
        let e = ui.interact(strip, egui::Id::unique(("rep_height", id.as_str())), egui::Sense::drag()).on_hover_text(words::HEIGHT_TIP);
        if e.hovered() || e.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        if let (true, Some(p)) = (e.dragged(), e.interact_pointer_pos()) {
            acts.push(RepAct::Height(id.clone(), Some((p.y - pad_y - at.y - pad_y) / theme::REP_PX_PER_MM)));
        }
    }
    let _ = (bi, n_blocks);
    h
}

/// The hover toolbar's height, which the width strip leaves free at the block's top right.
fn th_tools() -> f32 {
    line_h(theme::REP_TOOLS_TEXT) + 2.0 * theme::REP_TOOLS_PAD.y + 2.0 + theme::REP_TOOLS_INSET
}

/// What a block shows: its words styled (or typed in place while selected), a KPI strip, a table, a chart, the sign-off.
/// Returns whether a lone "/" was typed.
fn block_content(ui: &mut egui::Ui, st: &mut super::report_format::ReportTextState, block: &mut DesignBlock, selected: bool, focus: bool, w: f32, bx: &BlockCtx) -> bool {
    use super::report_format::{edit_text, show_text};
    use micro_parquet::report_text::{Rich, TextFormat, TextLook};
    let accent = bx.ink.accent;
    let unit = block.unit.unwrap_or(bx.unit);
    let id = block.id.clone();
    let mut slash = false;
    // a message in place of an empty block's content
    let say = |ui: &mut egui::Ui, s: &str| {
        ui.add(egui::Label::new(egui::RichText::new(s).size(theme::REP_TEXT_TEXT).color(theme::REP_SLATE_400)).selectable(false).wrap());
    };
    // a text box: typed in place while the block is selected, else as the reader sees it
    let mut words_of = |ui: &mut egui::Ui, part: u8, text: &mut String, format: &mut TextFormat, look: TextLook, hint: &str, w: f32| {
        if selected {
            slash |= edit_text(ui, st, &id, part, text, format, &look, w, hint, focus && part == 0, look != TextLook::HEADING);
        } else if text.trim().is_empty() {
            let look = TextLook { colour: micro_parquet::report_text::Ink([theme::REP_SLATE_400.r(), theme::REP_SLATE_400.g(), theme::REP_SLATE_400.b()]), ..look };
            show_text(ui, &Rich::typed(hint, &TextFormat::default()), &look, w);
        } else {
            let rich = Rich::shown(text, format, bx.vals);
            show_text(ui, &rich, &look, w);
            missing_note(ui, &rich.missing, bx);
        }
    };
    match &mut block.kind {
        DesignBlockKind::Heading { text } => words_of(ui, 0, text, &mut block.format, TextLook::HEADING, words::HEADING_HINT, w),
        DesignBlockKind::Text { template } => words_of(ui, 0, template, &mut block.format, TextLook::BODY, words::TEXT_HINT, w),
        DesignBlockKind::Callout { text } => {
            let tw = w - 2.0 * theme::REP_CALLOUT_PAD - theme::REP_CALLOUT_BAR;
            let bg = ui.painter().add(egui::Shape::Noop);
            let top = ui.cursor().top();
            ui.add_space(theme::REP_CALLOUT_PAD);
            ui.horizontal_top(|ui| {
                ui.add_space(theme::REP_CALLOUT_BAR + theme::REP_CALLOUT_PAD);
                ui.vertical(|ui| {
                    ui.set_width(tw);
                    words_of(ui, 0, text, &mut block.format, TextLook::CALLOUT, words::CALLOUT_HINT, tw);
                });
            });
            ui.add_space(theme::REP_CALLOUT_PAD);
            let r = egui::Rect::from_min_max(egui::pos2(ui.max_rect().left(), top), egui::pos2(ui.max_rect().left() + w, ui.cursor().top()));
            let rd = egui::epaint::CornerRadiusF32::same(theme::REP_ROUNDED_LG);
            let bar = egui::Rect::from_min_max(r.min, egui::pos2(r.left() + theme::REP_CALLOUT_BAR, r.bottom()));
            ui.painter().set(
                bg,
                egui::Shape::Vec(vec![egui::Shape::rect_filled(r, rd, bx.ink.callout), egui::Shape::rect_filled(bar, egui::epaint::CornerRadiusF32 { nw: rd.nw, sw: rd.sw, ne: 0.0, se: 0.0 }, accent)]),
            );
        }
        DesignBlockKind::Columns { left, right } => {
            let cw = (w - theme::REP_COLS_GAP) * 0.5;
            let top = ui.cursor().top();
            let x0 = ui.max_rect().left();
            let bg = ui.painter().add(egui::Shape::Noop);
            let mut hs = [0.0_f32; 2];
            for (k, (text, format, hint)) in [(left, &mut block.format, words::LEFT_HINT), (right, &mut block.format_right, words::RIGHT_HINT)].into_iter().enumerate() {
                let box_l = x0 + k as f32 * (cw + theme::REP_COLS_GAP);
                let inner = egui::Rect::from_min_size(egui::pos2(box_l + theme::REP_COLS_PAD + 1.0, top + theme::REP_COLS_PAD + 1.0), egui::vec2(cw - 2.0 * theme::REP_COLS_PAD - 2.0, f32::INFINITY));
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)).id_salt(("rep_col", k)));
                let tw = inner.width();
                words_of(&mut c, k as u8, text, format, TextLook::COLUMN, hint, tw);
                hs[k] = c.min_rect().height() + 2.0 * theme::REP_COLS_PAD + 2.0;
            }
            let h = hs[0].max(hs[1]);
            let rd = egui::epaint::CornerRadiusF32::same(theme::REP_ROUNDED_LG);
            let shapes = (0..2)
                .flat_map(|k| {
                    let r = egui::Rect::from_min_size(egui::pos2(x0 + k as f32 * (cw + theme::REP_COLS_GAP), top), egui::vec2(cw, h));
                    [egui::Shape::rect_filled(r, rd, theme::REP_SLATE_50), egui::Shape::rect_stroke(r.shrink(0.5), rd, egui::Stroke::new(1.0_f32, theme::REP_SLATE_200), egui::StrokeKind::Middle)]
                })
                .collect();
            ui.painter().set(bg, egui::Shape::Vec(shapes));
            ui.allocate_rect(egui::Rect::from_min_size(egui::pos2(x0, top), egui::vec2(w, h)), egui::Sense::hover());
        }
        DesignBlockKind::KpiStrip { measures } => kpi_strip(ui, measures, w, bx),
        DesignBlockKind::Table { tab } => {
            if tab.is_empty() {
                say(ui, words::TABLE_EMPTY);
            } else {
                let title = bx.titles.get(tab.as_str()).cloned().unwrap_or_else(|| words::SUMMARY_TABLE.to_string());
                table_block(ui, &id, &title, w, unit, bx);
            }
        }
        DesignBlockKind::Chart { tab } if tab.is_empty() => {
            say(ui, words::CHART_EMPTY);
        }
        DesignBlockKind::Chart { .. } | DesignBlockKind::Extended { .. } => chart_block(ui, &id, w, bx),
        DesignBlockKind::SignOff { prepared_by, approved_by, date } => sign_off(ui, prepared_by, approved_by, date, w),
        DesignBlockKind::PageBreak => {
            let g = galley(ui, words::PAGE_BREAK, theme::REP_HEAD_TEXT, egui::FontFamily::Proportional, theme::REP_SLATE_400, None);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, g.size().y), egui::Sense::hover());
            let gap = g.size().x * 0.5 + theme::REP_LOGO_GAP;
            let dash = egui::Stroke::new(1.0_f32, theme::REP_SLATE_200);
            ui.painter().extend(egui::Shape::dashed_line(&[r.left_center(), egui::pos2(r.center().x - gap, r.center().y)], dash, 4.0, 3.0));
            ui.painter().extend(egui::Shape::dashed_line(&[egui::pos2(r.center().x + gap, r.center().y), r.right_center()], dash, 4.0, 3.0));
            ui.painter().galley(r.center() - g.size() * 0.5, g, theme::REP_SLATE_400);
        }
    }
    slash
}

/// The tokens a text names that have no value: still being worked out (grey), or not a measure (red).
fn missing_note(ui: &mut egui::Ui, missing: &[String], bx: &BlockCtx) {
    if missing.is_empty() {
        return;
    }
    let (why, ink) = if bx.loading { (words::BEING_WORKED_OUT, theme::REP_SLATE_400) } else { (words::NOT_WORKED_OUT, bx.ink.bad) };
    ui.add(egui::Label::new(egui::RichText::new(format!("{}: {}", missing.join(", "), why)).size(theme::REP_HEAD_TEXT).color(ink)).wrap());
}

/// The KPI strip: four cards to a line, each the measure's name over its value from the engine.
fn kpi_strip(ui: &mut egui::Ui, measures: &[String], w: f32, bx: &BlockCtx) {
    if measures.is_empty() {
        ui.label(egui::RichText::new(words::KPI_EMPTY).size(theme::REP_TEXT_TEXT).color(theme::REP_SLATE_400));
        return;
    }
    let cols = theme::REP_KPI_COLS;
    let cw = (w - theme::REP_KPI_GAP * (cols - 1) as f32) / cols as f32;
    let top = ui.cursor().top();
    let x0 = ui.max_rect().left();
    let label_h = line_h(theme::REP_KPI_LABEL);
    let value_h = line_h(theme::REP_KPI_VALUE);
    let card_h = 2.0 * theme::REP_KPI_PAD + 2.0 + label_h + theme::REP_KPI_VALUE_TOP + value_h;
    let rd = egui::epaint::CornerRadiusF32::same(theme::REP_ROUNDED_LG);
    let mut missing = Vec::new();
    for (k, m) in measures.iter().enumerate() {
        let (row, col) = (k / cols, k % cols);
        let r = egui::Rect::from_min_size(egui::pos2(x0 + col as f32 * (cw + theme::REP_KPI_GAP), top + row as f32 * (card_h + theme::REP_KPI_GAP)), egui::vec2(cw, card_h));
        ui.painter().rect(r.shrink(0.5), rd, theme::REP_SLATE_50, egui::Stroke::new(1.0_f32, theme::REP_SLATE_200), egui::StrokeKind::Middle);
        let lg = ui.fonts_mut(|f| f.layout_job(caps_job(&m.replace('_', " "), theme::REP_KPI_LABEL, theme::family_semibold(), theme::REP_SLATE_500, theme::REP_TRACKING_WIDER)));
        let inner_w = cw - 2.0 * theme::REP_KPI_PAD - 2.0;
        let lp = egui::pos2(r.left() + 1.0 + theme::REP_KPI_PAD, r.top() + 1.0 + theme::REP_KPI_PAD);
        ui.painter().with_clip_rect(r.shrink(1.0)).galley(lp, lg, theme::REP_SLATE_500);
        let value = match bx.vals.get(m) {
            Some(v) => v.clone(),
            None => {
                missing.push(m.clone());
                "\u{2014}".to_string()
            }
        };
        let vg = galley(ui, &value, theme::REP_KPI_VALUE, theme::family_mono_bold(), bx.ink.accent, Some(inner_w));
        ui.painter().galley(lp + egui::vec2(0.0, label_h + theme::REP_KPI_VALUE_TOP), vg, bx.ink.accent);
    }
    let rows = measures.len().div_ceil(cols);
    ui.allocate_rect(egui::Rect::from_min_size(egui::pos2(x0, top), egui::vec2(w, rows as f32 * card_h + (rows.saturating_sub(1)) as f32 * theme::REP_KPI_GAP)), egui::Sense::hover());
    missing_note(ui, &missing, bx);
}

/// A table block: its title and the table as the PDF prints it (a pivot in the chosen unit; a data tab in its grid's number
/// format), with the first rows of a long table and how many the PDF prints.
fn table_block(ui: &mut egui::Ui, id: &str, title: &str, w: f32, unit: micro_parquet::dashboard::ItemUnit, bx: &BlockCtx) {
    use micro_parquet::dashboard::ItemData;
    let tg = galley(ui, title, theme::REP_TABLE_TITLE, theme::family_semibold(), theme::REP_SLATE_800, Some(w));
    let (tr, _) = ui.allocate_exact_size(egui::vec2(w, tg.size().y + theme::REP_TABLE_TITLE_GAP), egui::Sense::hover());
    ui.painter().galley(tr.min, tg, theme::REP_SLATE_800);
    let message = |ui: &mut egui::Ui, s: &str, ink: egui::Color32| {
        ui.add(egui::Label::new(egui::RichText::new(s).size(theme::REP_TABLE_TEXT).color(ink)).wrap());
    };
    let (text, limit): (TableText, usize) = if bx.data_ids.contains(id) {
        match bx.tables.get(id).and_then(|v| v.table.as_ref()) {
            None => return message(ui, words::READING, theme::REP_SLATE_400),
            Some(Err(e)) => return message(ui, &format!("Can't be printed: {e}"), bx.ink.bad),
            Some(Ok(t)) => (TableText { headers: t.headers.clone(), rows: t.rows.clone(), right: t.right.clone() }, theme::REP_TABLE_PREVIEW_ROWS),
        }
    } else {
        match bx.items.get(&crate::app::report_item_id(id)) {
            Some(v) if v.error.is_some() => return message(ui, &format!("Could not be calculated: {}", v.error.clone().unwrap_or_default()), bx.ink.bad),
            Some(crate::ui::dashboard::ItemView { data: Some(ItemData::Table(t)), .. }) => (micro_parquet::report_studio::pivot_table_text(t, unit), theme::REP_PIVOT_PREVIEW_ROWS),
            Some(crate::ui::dashboard::ItemView { data: Some(ItemData::Problem(p)), .. }) => return message(ui, p, bx.ink.bad),
            Some(crate::ui::dashboard::ItemView { data: Some(_), .. }) => return message(ui, "This block shows pivot tabs and data tabs only.", bx.ink.bad),
            _ => return message(ui, words::WORKING, theme::REP_SLATE_400),
        }
    };
    draw_table(ui, &text, w, limit, bx.ink.accent);
}

/// The columns of each part a table wider than the page is drawn in, as the PDF prints it: the label columns (the ones before the
/// first number) again in every part, then as many of the others as fit. One part when it fits.
fn table_parts(widths: &[f32], right: &[bool], room: f32) -> Vec<Vec<usize>> {
    let n = widths.len();
    if widths.iter().sum::<f32>() <= room {
        return vec![(0..n).collect()];
    }
    let labels = right.iter().take_while(|r| !**r).count().min(n.saturating_sub(1));
    let start: f32 = widths[..labels].iter().sum();
    let mut parts: Vec<Vec<usize>> = Vec::new();
    let (mut now, mut used): (Vec<usize>, f32) = ((0..labels).collect(), start);
    for (c, w) in widths.iter().enumerate().skip(labels) {
        if now.len() > labels && used + w > room {
            parts.push(std::mem::replace(&mut now, (0..labels).collect()));
            used = start;
        }
        now.push(c);
        used += w;
    }
    parts.push(now);
    parts
}

/// The table: a slate header row, a hairline under each row, numbers in mono at the right, the first column medium.
fn draw_table(ui: &mut egui::Ui, t: &TableText, w: f32, limit: usize, _accent: egui::Color32) {
    let pad = theme::REP_TABLE_CELL_PAD;
    let size = theme::REP_TABLE_TEXT;
    let right = |c: usize| t.right.get(c).copied().unwrap_or(false);
    let family = |c: usize, head: bool| if head { theme::family_semibold() } else if right(c) { egui::FontFamily::Monospace } else if c == 0 { theme::family_medium() } else { egui::FontFamily::Proportional };
    let rows: Vec<&Vec<String>> = t.rows.iter().take(limit).collect();
    let n = t.headers.len().max(1);
    // each column as wide as its widest cell; the room left over shared out by those widths (an HTML table at w-full)
    let widths: Vec<f32> = (0..n)
        .map(|c| {
            let head = t.headers.get(c).map(|h| galley(ui, h, size, family(c, true), egui::Color32::BLACK, None).size().x).unwrap_or(0.0);
            rows.iter().filter_map(|r| r.get(c)).map(|v| galley(ui, v, size, family(c, false), egui::Color32::BLACK, None).size().x).fold(head, f32::max) + 2.0 * pad
        })
        .collect();
    let room = w - 2.0;
    let right_all: Vec<bool> = (0..n).map(right).collect();
    let parts = table_parts(&widths, &right_all, room);
    let row_h = line_h(size) + 2.0 * pad;
    for (at, cols) in parts.iter().enumerate() {
        if parts.len() > 1 {
            ui.label(egui::RichText::new(format!("Part {} of {}", at + 1, parts.len())).size(theme::REP_HEAD_TEXT).color(theme::REP_SLATE_500));
        }
        let natural: f32 = cols.iter().map(|c| widths[*c]).sum();
        let k = if natural > 0.0 { (room / natural).max(1.0) } else { 1.0 };
        let top = ui.cursor().top();
        let x0 = ui.max_rect().left();
        let table_w = (natural * k).min(room) + 2.0;
        let h = row_h * (rows.len() + 1) as f32 + (rows.len() + 1) as f32 + 2.0;
        let outer = egui::Rect::from_min_size(egui::pos2(x0, top), egui::vec2(table_w, h));
        let clip = ui.painter().with_clip_rect(outer.intersect(ui.clip_rect()));
        clip.rect_filled(egui::Rect::from_min_size(outer.min + egui::vec2(1.0, 1.0), egui::vec2(table_w - 2.0, row_h)), 0.0, theme::REP_SLATE_100);
        let mut y = top + 1.0;
        let draw_row = |y: f32, cells: &[String], head: bool| {
            let mut x = x0 + 1.0;
            for &c in cols {
                let cw = widths[c] * k;
                let v = cells.get(c).map(String::as_str).unwrap_or("");
                let ink = if head { theme::REP_SLATE_700 } else if c == 0 && !right(c) { theme::REP_SLATE_800 } else { theme::REP_SLATE_900 };
                let g = galley(ui, v, size, family(c, head), ink, None);
                let gx = if right(c) { x + cw - pad - g.size().x } else { x + pad };
                clip.with_clip_rect(egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(cw, row_h)).intersect(clip.clip_rect())).galley(egui::pos2(gx, y + pad), g, ink);
                x += cw;
            }
        };
        draw_row(y, &t.headers, true);
        y += row_h;
        clip.hline(outer.x_range(), y + 0.5, egui::Stroke::new(1.0_f32, theme::REP_SLATE_200));
        y += 1.0;
        for r in &rows {
            draw_row(y, r, false);
            y += row_h;
            clip.hline(outer.x_range(), y + 0.5, egui::Stroke::new(1.0_f32, theme::REP_SLATE_200));
            y += 1.0;
        }
        clip.rect_stroke(outer.shrink(0.5), 0.0, egui::Stroke::new(1.0_f32, theme::REP_SLATE_200), egui::StrokeKind::Middle);
        ui.allocate_rect(outer, egui::Sense::hover());
    }
    let total = t.rows.len();
    if total > rows.len() {
        let more = format!("The first {} of {} rows. The PDF prints all of them, with the header on every page.", rows.len(), micro_parquet::models::format_with_commas(total as f64, 0));
        ui.label(egui::RichText::new(more).size(theme::REP_HEAD_TEXT).color(theme::REP_SLATE_500));
    }
}

/// A chart block: the whole chart (title, unit, legend, footnote) as the PDF prints it, from the engine's numbers.
fn chart_block(ui: &mut egui::Ui, id: &str, w: f32, bx: &BlockCtx) {
    use micro_parquet::dashboard::ItemData;
    let say = |ui: &mut egui::Ui, s: &str, ink: egui::Color32| {
        ui.add(egui::Label::new(egui::RichText::new(s).size(theme::REP_TABLE_TEXT).color(ink)).wrap());
    };
    let Some(view) = bx.items.get(&crate::app::report_item_id(id)) else {
        return say(ui, words::WORKING, theme::REP_SLATE_400);
    };
    let h = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique(("rep_chart_h", id)))).unwrap_or_else(|| {
        let tall = match &view.data {
            Some(ItemData::Chart(data)) => micro_parquet::report_studio::chart_tall(data),
            _ => 1.0,
        };
        (w * micro_parquet::report_studio::CHART_RATIO).clamp(theme::REP_CHART_MIN_H, theme::REP_CHART_MAX_H) * tall
    });
    match (&view.data, &view.error) {
        (_, Some(e)) => say(ui, &format!("Could not be calculated: {e}"), bx.ink.bad),
        (None, None) => say(ui, words::WORKING, theme::REP_SLATE_400),
        (Some(ItemData::Problem(p)), _) => say(ui, p, bx.ink.bad),
        (Some(ItemData::Chart(data)), _) => {
            let (divisor, decimals, unit) = view.scale.clone().unwrap_or((1.0, 2, String::new()));
            let opts = micro_parquet::charts::layout::LayoutOpts { dark: false, divisor, decimals, unit, bare: false, colours: None };
            ui.allocate_ui(egui::vec2(w, h), |ui| {
                let _ = crate::ui::chart_render::show_chart_with(ui, egui::Id::unique(("rep_chart", id)), data, &opts, Some(h), None);
            });
        }
        (Some(ItemData::Extended(e)), _) => {
            let rect = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover()).0;
            match micro_parquet::recipes::draw::on_screen(ui.ctx(), || micro_parquet::charts::extended::extended_layout(e, &e.chart.title, egui::Rect::from_min_size(egui::Pos2::ZERO, rect.size()), false)) {
                Ok(layout) => crate::ui::chart_render::paint_layout(&ui.painter_at(rect), &crate::ui::chart_render::layout_moved(layout, rect.min.to_vec2())),
                Err(m) => say(ui, &m, bx.ink.bad),
            }
        }
        (Some(_), _) => say(ui, "This block shows chart tabs only.", bx.ink.bad),
    }
}

/// The sign-off: a rule, then two signature lines with the names and "Prepared · date" / "Approved" under them.
fn sign_off(ui: &mut egui::Ui, prepared_by: &str, approved_by: &str, date: &str, w: f32) {
    let top = ui.cursor().top() + theme::REP_SIGN_TOP;
    let x0 = ui.max_rect().left();
    ui.painter().hline(x0..=x0 + w, top + 0.5, egui::Stroke::new(1.0_f32, theme::REP_SLATE_200));
    let cw = (w - theme::REP_SIGN_GAP) * 0.5;
    let lh = line_h(theme::REP_SIGN_TEXT);
    let line_y = top + 1.0 + theme::REP_SIGN_PAD_TOP + theme::REP_SIGN_LINE_H;
    let prepared = if date.trim().is_empty() { words::PREPARED.to_string() } else { format!("{} \u{b7} {}", words::PREPARED, date.trim()) };
    for (k, (name, under, hint)) in [(prepared_by, prepared, words::SIGN_PREPARED_HINT), (approved_by, words::APPROVED.to_string(), words::SIGN_APPROVED_HINT)].into_iter().enumerate() {
        let x = x0 + k as f32 * (cw + theme::REP_SIGN_GAP);
        ui.painter().hline(x..=x + cw, line_y - 0.5, egui::Stroke::new(1.0_f32, theme::REP_SLATE_400));
        let ny = line_y + theme::REP_SIGN_LINE_GAP;
        let (n, ink) = if name.trim().is_empty() { (hint, theme::REP_SLATE_400) } else { (name, theme::REP_SLATE_800) };
        ui.painter().galley(egui::pos2(x, ny), galley(ui, n, theme::REP_SIGN_TEXT, theme::family_semibold(), ink, Some(cw)), ink);
        ui.painter().galley(egui::pos2(x, ny + lh), galley(ui, &under, theme::REP_SIGN_TEXT, egui::FontFamily::Proportional, theme::REP_SLATE_600, Some(cw)), theme::REP_SLATE_600);
    }
    let h = theme::REP_SIGN_TOP + 1.0 + theme::REP_SIGN_PAD_TOP + theme::REP_SIGN_LINE_H + theme::REP_SIGN_LINE_GAP + 2.0 * lh;
    ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
}

/// While a block is dragged: the drop line where it would go (above or below a block, or beside it), the words of where, and the
/// drop when the button is let go (Escape leaves it).
fn drag_feedback(ui: &mut egui::Ui, state: &mut crate::ui::shell6::Shell6Ui, drag_id: &str, block_rects: &[(String, egui::Rect)], accent: egui::Color32, acts: &mut Vec<RepAct>) {
    let pos = ui.input(|i| i.pointer.latest_pos());
    let down = ui.input(|i| i.pointer.primary_down());
    let target = pos.and_then(|p| block_rects.iter().find(|(id, r)| id != drag_id && r.contains(p)).map(|(id, r)| (id.clone(), *r, crate::ui::shell6::report_drop_side(*r, p))));
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("rep_drop")));
    if let Some((_, r, side)) = &target {
        let t = theme::REP_DROP_LINE;
        let mark = match side {
            DropSide::Left => egui::Rect::from_min_max(egui::pos2(r.left() - t, r.top()), egui::pos2(r.left(), r.bottom())),
            DropSide::Right => egui::Rect::from_min_max(egui::pos2(r.right(), r.top()), egui::pos2(r.right() + t, r.bottom())),
            DropSide::Above => egui::Rect::from_min_max(egui::pos2(r.left(), r.top() - t), egui::pos2(r.right(), r.top())),
            DropSide::Below => egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom()), egui::pos2(r.right(), r.bottom() + t)),
        };
        painter.rect_filled(mark, egui::epaint::CornerRadiusF32::same(2.0), accent);
    }
    if pos.is_some() {
        let label = state.report.index_of(drag_id).and_then(|i| state.report.blocks.get(i)).map(|b| b.kind.label()).unwrap_or("Block");
        let w = match &target {
            Some((_, _, DropSide::Left)) => format!("{label}: beside, on the left"),
            Some((_, _, DropSide::Right)) => format!("{label}: beside, on the right"),
            Some((_, _, DropSide::Above)) => format!("{label}: a line of its own above"),
            Some((_, _, DropSide::Below)) => format!("{label}: a line of its own below"),
            None => format!("Moving {label}"),
        };
        egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), egui::Id::unique("rep_drag_tip"), egui::PopupAnchor::Pointer).show(|ui| {
            ui.label(w);
        });
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.report_drag = None;
    } else if !down {
        if let Some((target, _, side)) = target {
            acts.push(RepAct::Place(drag_id.to_string(), target, side));
        }
        state.report_drag = None;
    }
}

#[cfg(test)]
mod part_tests {
    use super::table_parts;

    #[test]
    fn a_table_wider_than_the_page_is_drawn_in_parts_with_its_labels_again() {
        let right = [false, false, true, true, true, true];
        assert_eq!(table_parts(&[50.0; 6], &right, 300.0), vec![vec![0, 1, 2, 3, 4, 5]], "it fits");
        assert_eq!(table_parts(&[50.0; 6], &right, 210.0), vec![vec![0, 1, 2, 3], vec![0, 1, 4, 5]]);
        // a number column wider than the page still gets a part of its own, so no column is ever left out
        assert_eq!(table_parts(&[50.0, 50.0, 400.0, 50.0], &right[..4], 210.0), vec![vec![0, 1, 2], vec![0, 1, 3]]);
    }
}
