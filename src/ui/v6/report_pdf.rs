//! v6 R2: the Report page's Preflight Check dialog (the prototype's `openReportPreflight`) and the Burst PDF dialog (the prototype's
//! Burst PDF only prints the page; the app asks for the column and the folder first, then writes one PDF per value).

use crate::ui::prelude::*;
use crate::ui::v6::model::{button, button_size, field_box, galley, line_h, select_popup, Look, Mc};
use micro_parquet::report_burst::{self, PreflightInput, PreflightLine};
use std::path::PathBuf;

/// The dialog open on the Report page.
#[derive(Clone, Debug, PartialEq)]
pub enum ReportDialog {
    Preflight,
    Burst { column: String, folder: Option<PathBuf>, error: String },
}

pub mod words {
    pub const PREFLIGHT_TITLE: &str = "Preflight Audit Check";
    pub const CLOSE: &str = "Close";
    pub const PROCEED: &str = "Proceed to Burst PDF";
    pub const BURST_TITLE: &str = "Burst PDF";
    pub const COLUMN: &str = "Make one PDF for each value of";
    pub const FOLDER: &str = "Save the PDFs in";
    pub const CHOOSE: &str = "Choose\u{2026}";
    pub const NO_FOLDER: &str = "No folder chosen";
    pub const NOTE: &str = "The measures and tables are worked out again on each value's rows. A file already in the folder is never replaced.";
    pub const MAKE: &str = "Make PDFs";
    pub const CANCEL: &str = "Cancel";
    pub const PICK_FIRST: &str = "Pick a folder first";
    pub const BUSY: &str = "A Burst PDF is already being made.";
    pub const NO_COLUMNS: &str = "The report's table has no columns yet. Open its data first.";
}

impl MicroParquetApp {
    /// The checks of the Preflight dialog, read from the engine's results and the report as it stands.
    pub(crate) fn preflight_lines(&mut self) -> Vec<PreflightLine> {
        let layout = match self.report_document() {
            Ok((doc, live, _)) => micro_parquet::report_studio::paginate_report(&doc, &live).map(|p| p.missing_live_keys).map_err(|e| format!("{e:#}")),
            Err(e) => Err(format!("{e:#}")),
        };
        let control = self.report_data_tab_index().and_then(|i| self.tabs.get(i)).and_then(|t| t.control_col.as_ref().map(|c| report_burst::ControlCheck { column: c.clone(), delta: t.control_sum.zip(t.baseline_control_sum).map(|(s, b)| s - b), filtered: t.has_active_filter() }));
        report_burst::preflight(&PreflightInput { design: &self.shell6.report, measure_errors: self.shell6.report_errors.len(), layout, still_loading: self.shell6.report_live_loading, control })
    }

    /// The columns the report can be split by: those of the table its measures are worked out on.
    pub(crate) fn burst_columns(&self) -> Vec<String> {
        self.report_data_tab_index().and_then(|i| self.tabs.get(i)).map(|t| t.available_columns()).unwrap_or_default()
    }

    /// Opens the Burst dialog, or says why the report can't be burst.
    pub(crate) fn open_burst_dialog(&mut self) {
        if self.shell6.report_burst_busy {
            self.shell6.report_status = Some(words::BUSY.to_string());
            return;
        }
        let tables = self.report_data_table_ids();
        if let Some(why) = report_burst::burst_refusal(&self.shell6.report, &tables) {
            self.shell6.report_status = Some(why);
            return;
        }
        let Some(first) = self.burst_columns().into_iter().next() else {
            self.shell6.report_status = Some(words::NO_COLUMNS.to_string());
            return;
        };
        self.shell6.report_dialog = Some(ReportDialog::Burst { column: first, folder: None, error: String::new() });
    }

    fn report_data_table_ids(&self) -> Vec<String> {
        use micro_parquet::report_studio::DesignBlockKind;
        self.shell6.report.blocks.iter().filter(|b| matches!(&b.kind, DesignBlockKind::Table { tab } if self.report_data_table_index(tab).is_some())).map(|b| b.id.clone()).collect()
    }

    /// Starts the burst job. Everything it needs is copied, so the report can be edited while it runs.
    pub(crate) fn start_burst(&mut self, column: String, folder: PathBuf) -> Result<(), String> {
        use micro_parquet::report_studio::DesignBlockKind;
        let table_ids = self.report_data_table_ids();
        if let Some(why) = report_burst::burst_refusal(&self.shell6.report, &table_ids) {
            return Err(why);
        }
        let as_of = self.report_ctx().as_of.ok();
        let tab_i = self.report_data_tab_index().ok_or("No open table has the columns the report's measures read.")?;
        let tab = &self.tabs[tab_i];
        let n = tab.exec_steps.min(tab.steps.len());
        let mut tables = Vec::new();
        for b in &self.shell6.report.blocks {
            let DesignBlockKind::Table { tab: key } = &b.kind else { continue };
            let Some(i) = self.report_data_table_index(key) else { continue };
            let t = &self.tabs[i];
            if !t.available_columns().iter().any(|c| c == &column) {
                return Err(format!("The table '{}' in the report has no column '{column}', so it can't be split by it. Pick another column, or remove that table block.", t.title));
            }
            let k = t.exec_steps.min(t.steps.len());
            tables.push(micro_parquet::tab_jobs::ReportTableRequest { block_id: b.id.clone(), sig: String::new(), title: t.title.clone(), source: t.source.clone(), steps: t.steps[..k].to_vec(), temp_dir: self.paths.temp_dir.clone(), col_formats: t.col_formats.clone(), num_format: self.num_format, decimals: self.global_decimals });
        }
        let req = report_burst::BurstRequest {
            design: self.shell6.report.clone(),
            fallback_title: format!("{} Executive Report", micro_parquet::edition::APP_NAME),
            as_of,
            column,
            folder,
            tab_key: self.project.keys.get(&tab.id).cloned().unwrap_or_default(),
            source: tab.source.clone(),
            steps: tab.steps[..n].to_vec(),
            temp_dir: self.paths.temp_dir.clone(),
            model: self.project.model.clone(),
            tables,
        };
        self.shell6.report_burst_busy = true;
        self.jobs.submit(micro_parquet::jobs::JobKey::unique(micro_parquet::jobs::JobKind::ReportBurst), "Burst PDF", true, move |ctx| report_burst::burst_job(req, ctx).map(|r| micro_parquet::tab_jobs::JobOutput::ReportBurst(Box::new(r))));
        Ok(())
    }

    /// The open dialog, if any.
    pub(crate) fn report_pdf_dialogs(&mut self, ctx: &egui::Context, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) {
        let Some(d) = self.shell6.report_dialog.clone() else { return };
        match d {
            ReportDialog::Preflight => {
                let lines = self.preflight_lines();
                let (close, proceed) = preflight_dialog(ctx, m, &lines, rects);
                if proceed {
                    self.shell6.report_dialog = None;
                    self.open_burst_dialog();
                } else if close {
                    self.shell6.report_dialog = None;
                }
            }
            ReportDialog::Burst { mut column, mut folder, mut error } => {
                let cols = self.burst_columns();
                let (close, go) = burst_dialog(ctx, m, &cols, &mut column, &mut folder, &mut error, rects);
                self.shell6.report_dialog = Some(ReportDialog::Burst { column: column.clone(), folder: folder.clone(), error: error.clone() });
                if go {
                    match folder.clone() {
                        Some(f) => match self.start_burst(column.clone(), f) {
                            Ok(()) => self.shell6.report_dialog = None,
                            Err(e) => self.shell6.report_dialog = Some(ReportDialog::Burst { column, folder, error: e }),
                        },
                        None => {}
                    }
                } else if close {
                    self.shell6.report_dialog = None;
                }
            }
        }
    }
}

/// The scrim and the frame of a small dialog (`#small-dialog`: max 540 px wide, rounded-xl, shadow-lg). `body` lays out what is
/// between the header and the footer; it returns the buttons' clicks. Returns (closed by ✕, scrim or Escape, what the body returned).
fn dialog<R>(ctx: &egui::Context, m: &Mc, id: &'static str, title: &str, rects: &mut Vec<(String, egui::Rect)>, body: impl FnOnce(&mut egui::Ui, f32, &mut Vec<(String, egui::Rect)>) -> R) -> (bool, Option<R>) {
    let c = &m.c;
    let screen = ctx.content_rect();
    let width = theme::framed_inner_w(theme::LINK_DLG_W.min(screen.width() - 2.0 * theme::LINK_DLG_SCREEN_PAD), 0.0);
    let mut close = false;
    egui::Area::new(egui::Id::unique((id, "scrim"))).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
        let (r, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
        ui.painter().rect_filled(r, 0.0, theme::search_scrim(m.dark));
        close |= resp.clicked();
    });
    let head_h = line_h(theme::LINK_DLG_TITLE) + 2.0 * theme::LINK_DLG_HEAD_PAD.y + 1.0;
    let frame = egui::Frame::NONE.fill(c.surface).stroke(egui::Stroke::new(1.0_f32, c.border)).corner_radius(egui::epaint::CornerRadiusF32::same(theme::PROTO_DIALOG_RADIUS)).shadow(m.shadow_lg);
    let mut out = None;
    let win = egui::Window::new(id).id(egui::Id::unique(id)).title_bar(false).collapsible(false).resizable(false).order(egui::Order::Foreground).pivot(egui::Align2::CENTER_CENTER).fixed_pos(screen.center()).min_width(width + 2.0 * theme::LINE_W).max_width(width + 2.0 * theme::LINE_W).frame(frame).show(ctx, |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ui.set_width(width);
        let (hr, _) = ui.allocate_exact_size(egui::vec2(width, head_h), egui::Sense::hover());
        let g = galley(ui, title, theme::LINK_DLG_TITLE, theme::family_semibold(), c.text, None);
        ui.painter().galley(egui::pos2(hr.left() + 1.0 + theme::LINK_DLG_HEAD_PAD.x, hr.center().y - g.size().y * 0.5), g, c.text);
        let x = egui::Rect::from_center_size(egui::pos2(hr.right() - 1.0 - theme::LINK_DLG_HEAD_PAD.x - theme::PROTO_CLOSE.x * 0.5, hr.center().y), theme::PROTO_CLOSE);
        let xr = ui.interact(x, ui.scope_id().with("r2_dlg_x"), egui::Sense::click());
        if xr.hovered() {
            ui.painter().rect_filled(x, theme::XS_BTN_RADIUS, c.hover);
        }
        ui.painter().text(x.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::XS_BTN_TEXT), if xr.hovered() { c.text } else { c.text2 });
        close |= xr.clicked();
        rects.push(("Dialog close".into(), x));
        ui.painter().hline(hr.x_range(), hr.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
        out = Some(body(ui, width, rects));
    });
    if let Some(r) = win.map(|w| w.response.rect) {
        rects.push(("Dialog".into(), r));
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ctx) {
        close = true;
    }
    (close, out)
}

/// The footer: a rule and the buttons right-aligned, in the order given (the last is the right-most). Returns the index clicked.
fn footer(ui: &mut egui::Ui, width: f32, m: &Mc, buttons: &[(&str, Look, Option<&str>)], rects: &mut Vec<(String, egui::Rect)>) -> Option<usize> {
    let h = button_size(ui, "X", false).y;
    let (fr, _) = ui.allocate_exact_size(egui::vec2(width, h + 2.0 * theme::LINK_DLG_HEAD_PAD.y + 1.0), egui::Sense::hover());
    ui.painter().hline(fr.x_range(), fr.top() + 0.5, egui::Stroke::new(1.0_f32, m.c.border));
    let cy = fr.center().y + 0.5;
    let mut right = fr.right() - 1.0 - theme::LINK_DLG_HEAD_PAD.x;
    let mut clicked = None;
    for (i, (label, look, off)) in buttons.iter().enumerate().rev() {
        let s = button_size(ui, label, false);
        let r = egui::Rect::from_min_size(egui::pos2(right - s.x, cy - s.y * 0.5), s);
        right = r.left() - theme::MODEL_BTN_GAP;
        rects.push((label.to_string(), r));
        if button(ui, r, label, *look, false, *off, m).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// Returns (closed, "Proceed to Burst PDF" pressed).
fn preflight_dialog(ctx: &egui::Context, m: &Mc, lines: &[PreflightLine], rects: &mut Vec<(String, egui::Rect)>) -> (bool, bool) {
    let c = &m.c;
    let (mut close, out) = dialog(ctx, m, "r2_preflight", words::PREFLIGHT_TITLE, rects, |ui, width, rects| {
        let pad = theme::LINK_DLG_BODY_PAD;
        ui.add_space(pad);
        for (i, l) in lines.iter().enumerate() {
            let soft = i == 0 && l.pass;
            let rg = galley(ui, &l.result, theme::MODEL_BOX_TEXT, if l.judged { theme::family_bold() } else { egui::FontFamily::Monospace }, if !l.judged { c.text } else if l.pass { c.accent } else { c.warn }, None);
            let lg = galley(ui, &l.label, theme::MODEL_BOX_TEXT, egui::FontFamily::Proportional, if soft { c.accent } else { c.text }, Some((width - 2.0 - 2.0 * pad - 2.0 * theme::LINK_DLG_CHECK_PAD - rg.size().x - theme::LINK_DLG_COL_GAP).max(40.0)));
            let h = lg.size().y.max(rg.size().y) + 2.0 * theme::LINK_DLG_CHECK_PAD + 2.0;
            let (row, _) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::hover());
            let r = egui::Rect::from_min_size(egui::pos2(row.left() + 1.0 + pad, row.top()), egui::vec2(width - 2.0 - 2.0 * pad, h));
            // the first line is the accent-soft one, the others the elevated, bordered ones
            let (fill, stroke) = if soft { (c.accent_soft, egui::Stroke::NONE) } else { (c.elevated, egui::Stroke::new(1.0_f32, c.border)) };
            ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::MODEL_RADIUS_LG), fill, stroke, egui::StrokeKind::Middle);
            let inner = r.shrink(theme::LINK_DLG_CHECK_PAD + 1.0);
            ui.painter().galley(inner.min, lg, if soft { c.accent } else { c.text });
            let ink = if !l.judged { c.text } else if l.pass { c.accent } else { c.warn };
            ui.painter().galley(egui::pos2(inner.right() - rg.size().x, inner.top()), rg, ink);
            rects.push((format!("Check {}", i + 1), r));
            ui.add_space(theme::LINK_DLG_CHECK_PAD);
        }
        ui.add_space(pad - theme::LINK_DLG_CHECK_PAD);
        footer(ui, width, m, &[(words::CLOSE, Look::Plain, None), (words::PROCEED, Look::Primary, None)], rects)
    });
    let pick = out.flatten();
    close |= pick == Some(0);
    (close, pick == Some(1))
}

/// Returns (closed, "Make PDFs" pressed).
fn burst_dialog(ctx: &egui::Context, m: &Mc, cols: &[String], column: &mut String, folder: &mut Option<PathBuf>, error: &mut String, rects: &mut Vec<(String, egui::Rect)>) -> (bool, bool) {
    let c = &m.c;
    let (mut close, out) = dialog(ctx, m, "r2_burst", words::BURST_TITLE, rects, |ui, width, rects| {
        let pad = theme::LINK_DLG_BODY_PAD;
        let inner_w = width - 2.0 - 2.0 * pad;
        let label_h = line_h(theme::MODEL_FIELD_LABEL);
        let select_h = line_h(theme::MODEL_FIELD_TEXT) + 2.0 * theme::LINK_DLG_SELECT_PAD.y + 2.0;
        let row = |ui: &mut egui::Ui, h: f32| -> egui::Rect {
            let (r, _) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::hover());
            egui::Rect::from_min_size(egui::pos2(r.left() + 1.0 + pad, r.top()), egui::vec2(inner_w, h))
        };
        let label = |ui: &egui::Ui, r: egui::Rect, s: &str| {
            let g = galley(ui, s, theme::MODEL_FIELD_LABEL, theme::family_semibold(), c.muted, None);
            ui.painter().galley(r.min, g, c.muted);
            egui::Rect::from_min_size(egui::pos2(r.left(), r.top() + label_h + theme::MODEL_FIELD_LABEL_GAP), egui::vec2(r.width(), select_h))
        };
        ui.add_space(pad);
        // the column
        let cr = row(ui, label_h + theme::MODEL_FIELD_LABEL_GAP + select_h);
        let sel = label(ui, cr, words::COLUMN);
        let id = ui.scope_id().with("r2_burst_col");
        let open = egui::Popup::is_id_open(ui, id);
        field_box(ui, sel, column, egui::FontFamily::Proportional, true, open, true, m);
        let resp = ui.interact(sel, id.with("box"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        rects.push((words::COLUMN.to_string(), sel));
        let items: Vec<(String, String)> = cols.iter().map(|x| (x.clone(), x.clone())).collect();
        if let Some(v) = select_popup(ui, &resp, id, &items, &*column) {
            *column = v;
            error.clear();
        }
        // the folder
        ui.add_space(theme::LINK_DLG_ROW_GAP);
        let fr = row(ui, label_h + theme::MODEL_FIELD_LABEL_GAP + select_h);
        let sel = label(ui, fr, words::FOLDER);
        let bs = button_size(ui, words::CHOOSE, false);
        let box_r = egui::Rect::from_min_max(sel.min, egui::pos2(sel.right() - bs.x - theme::MODEL_BTN_GAP, sel.bottom()));
        let shown = folder.as_ref().map(|f| f.display().to_string()).unwrap_or_else(|| words::NO_FOLDER.to_string());
        field_box(ui, box_r, &shown, egui::FontFamily::Proportional, false, false, folder.is_some(), m);
        let br = egui::Rect::from_min_size(egui::pos2(sel.right() - bs.x, sel.center().y - bs.y * 0.5), bs);
        rects.push((words::CHOOSE.to_string(), br));
        if button(ui, br, words::CHOOSE, Look::Plain, false, None, m).clicked() {
            #[cfg(not(test))]
            if let Some(f) = rfd::FileDialog::new().pick_folder() {
                *folder = Some(f);
                error.clear();
            }
        }
        // the note, or what is wrong
        ui.add_space(theme::LINK_DLG_ROW_GAP);
        let (text, ink) = if error.is_empty() { (words::NOTE.to_string(), c.muted) } else { (error.clone(), c.warn) };
        let g = galley(ui, &text, theme::MODEL_BOX_TEXT, egui::FontFamily::Proportional, ink, Some(inner_w));
        let nr = row(ui, g.size().y);
        ui.painter().galley(nr.min, g, ink);
        ui.add_space(pad);
        let off = if folder.is_none() { Some(words::PICK_FIRST) } else { None };
        footer(ui, width, m, &[(words::CANCEL, Look::Plain, None), (words::MAKE, Look::Primary, off)], rects)
    });
    let pick = out.flatten();
    close |= pick == Some(0);
    (close, pick == Some(1))
}
