//! v6 M3: the Pivots page, as the prototype draws it (`renderPivotStudio`): the 40 px toolbar (layout switch, totals, sort lists, send,
//! copy, export), the matrix in a card on the canvas, the tab bar of pivots with "+ New Pivot", and (Author mode) the inspector with the
//! fields and the Rows, Columns, Values and Filters wells (`pivots_inspector`).
//!
//! The numbers and the grid are the pivot tab's own (the engine's table, or its Nested view); this file only lays out and asks.

use super::model::{button, button_size, colours, galley, Look, Mc};
use super::top_bar::{seg, seg_height, seg_width};
use crate::ui::prelude::*;
use micro_parquet::commands::CommandId;
use micro_parquet::models::PivotLayout;

/// The wording of the page, in one place (the prototype's words).
pub mod words {
    pub const COMPACT: &str = "Compact (Nested)";
    pub const TABULAR: &str = "Tabular (Side by side)";
    pub const TOTALS_ON: &str = "Totals: On";
    pub const TOTALS_OFF: &str = "Totals: Off";
    pub const TOTALS_TIP: &str = "Show or hide the Grand total row and the Total column";
    pub const PROMOTE: &str = "Promote to Chart";
    pub const TO_DASHBOARD: &str = "Send to Dashboard";
    pub const TO_REPORT: &str = "Send to Report";
    pub const COPY: &str = "Copy Table";
    pub const SORT_LISTS: &str = "Sort lists\u{2026}";
    pub const SORT_LISTS_TIP: &str = "Custom sort lists: e.g. 0-30D, 31-90D, 91-180D \u{2026} instead of A\u{2013}Z";
    pub const EXPORT: &str = "Export \u{25be}";
    pub const NEW_PIVOT: &str = "+ New Pivot";
    pub const HINT: &str = "Double-click any cell for Underlying Source Rows";
    pub const NEED_TABLE: &str = "Open a table first: a pivot is built from one.";
    pub const NO_PIVOTS: &str = "No pivots yet. Press + New Pivot to build one from the open table.";
    /// U2: a blank pivot (a new one, or one with every field taken out).
    pub const BLANK_HEAD: &str = "Blank pivot";
    pub const BLANK: &str = "Drag a field from the list on the right into Rows, Columns or Values, or point at it and press R, C or V.";
    pub const BLANK_VIEWER: &str = "This pivot has no fields yet.";
    pub const BLANK_OFF: &str = "This pivot is blank. Add a field to it first.";
    pub const READ_ONLY: &str = "Viewer mode is read-only. Switch to Author mode to change a pivot.";
    pub const EXPORTS: [(CommandIdWord, &str); 5] = [
        (CommandIdWord::Xlsx, "Excel workbook (.xlsx)\u{2026}"),
        (CommandIdWord::Csv, "CSV (.csv)\u{2026}"),
        (CommandIdWord::Parquet, "Parquet (.parquet)\u{2026}"),
        (CommandIdWord::Pdf, "PDF report (.pdf)\u{2026}"),
        (CommandIdWord::Pptx, "PowerPoint slide (.pptx)\u{2026}"),
    ];
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum CommandIdWord {
        Xlsx,
        Csv,
        Parquet,
        Pdf,
        Pptx,
    }
}

/// One pivot the page lists: its tab and title.
#[derive(Clone, Debug, PartialEq)]
pub struct PivotEntry {
    pub tab_idx: usize,
    pub title: String,
}

/// What the page's buttons ask for, applied after drawing.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PivotAct {
    Layout(PivotLayout),
    Totals,
    SortLists,
    Promote,
    ToDashboard,
    ToReport,
    Copy,
    Export(words::CommandIdWord),
    NewPivot,
    SelectTab(usize),
    CloseTab(usize),
    /// Rename the tab with this id in place.
    Rename(u64),
    Inspector(crate::ui::v6::pivots_inspector::InspectorAct),
}

impl MicroParquetApp {
    /// The pivot tabs, in tab order.
    pub(crate) fn pivot_entries(&self) -> Vec<PivotEntry> {
        (0..self.tabs.len())
            .filter(|i| self.tab_is_pivot(*i))
            .filter_map(|i| self.tabs.get(i).map(|t| PivotEntry { tab_idx: i, title: t.title.clone() }))
            .collect()
    }

    /// The first tab that is a table (not a pivot, not a chart).
    pub(crate) fn first_plain_table(&self) -> Option<usize> {
        self.tabs.iter().enumerate().position(|(i, t)| !self.tab_is_pivot(i) && !self.chart_tabs.contains_key(&t.id))
    }

    /// The page: the active tab is a pivot (the first one when it is not).
    pub(crate) fn render_pivots_page(&mut self, ui: &mut egui::Ui) {
        let m = colours(self.dark_mode);
        // a double-clicked cell's rows open as a table: once the worker has made it, the Data page shows it
        if let Some((id, count)) = self.shell6.pivots_page.rows_pending {
            let opened = self.tabs.len() > count;
            if opened || !(self.jobs.is_busy(JobKey::tab(JobKind::ShowRows, id)) || self.jobs.kind_busy(JobKind::Load)) {
                self.shell6.pivots_page.rows_pending = None;
                if opened && self.tabs.get(self.active_tab).is_some_and(|t| !self.tab_is_pivot(self.active_tab) && !self.chart_tabs.contains_key(&t.id)) {
                    self.activate_panel6(micro_parquet::shell6::Panel6::Data);
                    ui.ctx().request_repaint();
                    return;
                }
            }
        }
        let entries = self.pivot_entries();
        if let Some(first) = entries.first() {
            if !entries.iter().any(|e| e.tab_idx == self.active_tab) {
                self.active_tab = first.tab_idx;
                self.selected_column = None;
                self.init_tool_defaults_from_active_tab();
            }
        }
        let mg = theme::MARGIN_CENTRAL;
        let full = egui::Rect::from_min_max(ui.max_rect().min - egui::vec2(mg.left, mg.top), ui.max_rect().max + egui::vec2(mg.right, mg.bottom));
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::top_down(egui::Align::Min)));
        page.set_clip_rect(full.intersect(ui.clip_rect().expand2(egui::vec2(mg.left, mg.top))));
        let ui = &mut page;
        ui.painter().rect_filled(full, 0.0, m.canvas);
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let mut acts: Vec<PivotAct> = Vec::new();
        let read_only = self.shell6.mode.is_read_only();
        let active = entries.iter().find(|e| e.tab_idx == self.active_tab).cloned();
        let spec = self.active_pivot().map(|(_, s)| s);

        // toolbar
        let bar = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), theme::PIV_TOOLBAR_H));
        self.pivot_toolbar(ui, bar, &m, spec.as_ref(), read_only, &mut acts, &mut rects);

        // body: the matrix column and the inspector
        let body = egui::Rect::from_min_max(egui::pos2(full.left(), bar.bottom()), full.max);
        let show_inspector = !read_only && active.is_some();
        let inspector_w = if show_inspector { theme::PIV_INSPECTOR_W.min(body.width() * 0.5) } else { 0.0 };
        let main = egui::Rect::from_min_max(body.min, egui::pos2(body.right() - inspector_w, body.bottom()));
        let tabs_bar = egui::Rect::from_min_max(egui::pos2(main.left(), main.bottom() - theme::PIV_TABS_H), main.max);
        let canvas = egui::Rect::from_min_max(main.min, egui::pos2(main.right(), tabs_bar.top()));
        self.pivot_canvas(ui, canvas, &m, active.as_ref(), has_table(self), &mut rects);
        self.pivot_tab_bar(ui, tabs_bar, &m, &entries, read_only, &mut acts, &mut rects);
        self.ws.hint_rects = rects;
        if show_inspector {
            let side = egui::Rect::from_min_max(egui::pos2(body.right() - inspector_w, body.top()), body.max);
            self.pivot_inspector(ui, side, &m, spec.as_ref(), &mut acts);
            self.render_pivot_popover(ui.ctx(), &m);
        } else {
            self.close_pivot_popover();
        }
        let drawn = super::pivots_inspector::take_drawn(ui.ctx());
        self.ws.hint_rects.extend(drawn);
        for a in acts {
            self.apply_pivot_act(ui.ctx(), a);
        }
    }

    fn pivot_toolbar(&mut self, ui: &mut egui::Ui, bar: egui::Rect, m: &Mc, spec: Option<&PivotSpec>, read_only: bool, acts: &mut Vec<PivotAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        ui.painter().rect_filled(bar, 0.0, c.surface);
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, theme::line(c.border));
        let cy = bar.center().y;
        let has_spec = spec.is_some();
        // sending, charting, copying and exporting need something in the pivot
        let empty_why = if !has_spec { Some(words::NEED_TABLE) } else if spec.is_some_and(|s| s.is_blank()) { Some(words::BLANK_OFF) } else { None };
        let off = if !has_spec { Some(words::NEED_TABLE) } else if read_only { Some(words::READ_ONLY) } else { None };
        let mut x = bar.left() + theme::PIV_TOOLBAR_PAD_X;
        // the layout switch: Compact is the Nested layout, Tabular the Side by side one
        let labels = [words::COMPACT, words::TABULAR];
        let sw = seg_width(ui, &labels);
        let sh = seg_height();
        let seg_rect = egui::Rect::from_min_size(egui::pos2(x, cy - sh * 0.5), egui::vec2(sw, sh));
        let nested = spec.is_some_and(|s| matches!(s.layout, PivotLayout::Nested { .. }));
        rects.push(("Compact".to_string(), seg_rect));
        if let Some(i) = seg(ui, "piv_layout", seg_rect, &[(labels[0], nested), (labels[1], has_spec && !nested)], "How the pivot's rows are shown", c) {
            if off.is_none() {
                acts.push(PivotAct::Layout(if i == 0 { PivotLayout::Nested { blank_line_after_group: false } } else { PivotLayout::SideBySide }));
            }
        }
        x = seg_rect.right() + theme::PIV_TOOLBAR_GAP;
        let totals_on = spec.is_some_and(|s| s.row_totals && s.column_totals);
        let totals = if totals_on { words::TOTALS_ON } else { words::TOTALS_OFF };
        let size = button_size(ui, totals, true);
        let r = egui::Rect::from_min_size(egui::pos2(x, cy - size.y * 0.5), size);
        if button(ui, r, totals, Look::Plain, true, off, m).on_hover_text(words::TOTALS_TIP).clicked() {
            acts.push(PivotAct::Totals);
        }
        rects.push(("Totals".to_string(), r));

        // the right group, from the right edge
        let mut rx = bar.right() - theme::PIV_TOOLBAR_PAD_X;
        let items: [(&str, Look, PivotAct, Option<&str>); 6] = [
            (words::EXPORT, Look::Plain, PivotAct::Export(words::CommandIdWord::Xlsx), empty_why),
            (words::SORT_LISTS, Look::Plain, PivotAct::SortLists, None),
            (words::COPY, Look::Plain, PivotAct::Copy, empty_why),
            (words::TO_REPORT, Look::Plain, PivotAct::ToReport, empty_why),
            (words::TO_DASHBOARD, Look::Plain, PivotAct::ToDashboard, empty_why),
            (words::PROMOTE, Look::Primary, PivotAct::Promote, empty_why),
        ];
        for (label, look, act, why) in items {
            let size = button_size(ui, label, true);
            let r = egui::Rect::from_min_size(egui::pos2(rx - size.x, cy - size.y * 0.5), size);
            rx = r.left() - theme::PIV_RIGHT_GAP;
            // the changes of other pages need Author mode too
            let why = why.or(if read_only && matches!(act, PivotAct::ToDashboard | PivotAct::ToReport | PivotAct::Promote) { Some(words::READ_ONLY) } else { None });
            let resp = button(ui, r, label, look, true, why, m);
            rects.push((label.to_string(), r));
            if label == words::SORT_LISTS {
                resp.clone().on_hover_text(words::SORT_LISTS_TIP);
            }
            if label == words::EXPORT {
                let id = ui.scope_id().with("piv_export_menu");
                if resp.clicked() {
                    egui::Popup::toggle_id(ui, id);
                }
                crate::ui::kit::overlays::popup_beside(id, &resp, false, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                    ui.set_min_width(size.x.max(theme::PIV_EXPORT_MENU_W));
                    for (word, text) in words::EXPORTS {
                        if ui.button(text).clicked() {
                            acts.push(PivotAct::Export(word));
                        }
                    }
                });
            } else if resp.clicked() {
                acts.push(act);
            }
        }
    }

    fn pivot_canvas(&mut self, ui: &mut egui::Ui, canvas: egui::Rect, m: &Mc, active: Option<&PivotEntry>, has_table: bool, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        ui.painter().rect_filled(canvas, 0.0, m.canvas);
        let inner = canvas.shrink(theme::PIV_CANVAS_PAD);
        let Some(entry) = active else {
            let text = if has_table { words::NO_PIVOTS } else { words::NEED_TABLE };
            let g = galley(ui, text, theme::PIV_CARD_NAME, theme::family_medium(), c.muted, None);
            ui.painter().galley(egui::pos2(inner.left(), inner.top()), g, c.muted);
            return;
        };
        let card = inner;
        ui.painter().add(m.shadow_md.as_shape(card, theme::PIV_CARD_RADIUS));
        ui.painter().rect(card, egui::epaint::CornerRadiusF32::same(theme::PIV_CARD_RADIUS), c.surface, theme::line(c.border), egui::StrokeKind::Middle);
        let head_h = theme::PIV_CARD_HEAD_PAD.y * 2.0 + super::model::line_h(theme::PIV_CARD_NAME) + 1.0;
        let head = egui::Rect::from_min_size(card.min, egui::vec2(card.width(), head_h));
        ui.painter().hline(head.x_range(), head.bottom(), theme::line(c.border));
        let name = galley(ui, &entry.title, theme::PIV_CARD_NAME, theme::family_semibold(), c.text, Some(card.width() * 0.5));
        let ny = head.center().y - name.size().y * 0.5;
        let nw = name.size().x;
        ui.painter().galley(egui::pos2(head.left() + theme::PIV_CARD_HEAD_PAD.x, ny), name, c.text);
        let hint_w = card.width() - nw - 3.0 * theme::PIV_CARD_HEAD_PAD.x;
        // a blank pivot has no cell to double-click
        if hint_w > 40.0 && !self.active_pivot().is_some_and(|(_, s)| s.is_blank()) {
            let hint = galley(ui, words::HINT, theme::PIV_CARD_HINT, theme::family_medium(), c.muted, Some(hint_w));
            ui.painter().galley(egui::pos2(head.right() - theme::PIV_CARD_HEAD_PAD.x - hint.size().x, head.center().y - hint.size().y * 0.5), hint, c.muted);
        }
        rects.push(("Pivot matrix".to_string(), card));
        // the matrix: the tab's own grid, under the head
        let body = egui::Rect::from_min_max(egui::pos2(card.left() + 1.0, head.bottom() + 1.0), card.max - egui::vec2(1.0, 1.0));
        if self.active_pivot().is_some_and(|(_, s)| s.is_blank()) {
            let (head, text) = if self.shell6.mode.is_read_only() { (words::BLANK_VIEWER, "") } else { (words::BLANK_HEAD, words::BLANK) };
            blank_note(ui, m, body, head, text);
            rects.push((words::BLANK_HEAD.to_string(), body));
            return;
        }
        let mut grid = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        grid.set_clip_rect(body.intersect(ui.clip_rect()));
        // the summary row's controls belong to a data table: a pivot's totals are its own rows
        let summary = std::mem::replace(&mut self.show_summary_row, false);
        self.render_table_area(&mut grid);
        self.show_summary_row = summary;
    }

    fn pivot_tab_bar(&mut self, ui: &mut egui::Ui, bar: egui::Rect, m: &Mc, entries: &[PivotEntry], read_only: bool, acts: &mut Vec<PivotAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        ui.painter().rect_filled(bar, 0.0, c.surface);
        ui.painter().hline(bar.x_range(), bar.top() + 0.5, theme::line(c.border));
        let cy = bar.center().y;
        let mut x = bar.left() + theme::PIV_TABS_PAD_X;
        for e in entries {
            let on = e.tab_idx == self.active_tab;
            let family = if on { theme::family_semibold() } else { theme::family_medium() };
            let ink = if on { c.accent } else { c.text2 };
            let Some(id) = self.tabs.get(e.tab_idx).map(|t| t.id) else { continue };
            let renaming = self.renaming_tab(id);
            let g = galley(ui, &e.title, theme::PIV_TAB_TEXT, family.clone(), ink, Some(theme::PIV_TAB_MAX_TEXT_W));
            let text_w = if renaming { g.size().x.max(theme::PIV_TAB_RENAME_W) } else { g.size().x };
            // the prototype hides the cross of the only pivot; here a pivot is deleted only from this bar, so every tab has one
            let close_w = if !read_only && !renaming { theme::PIV_TAB_GAP + theme::PIV_TAB_CLOSE } else { 0.0 };
            let w = text_w + 2.0 * theme::PIV_TAB_PAD_X + close_w + 2.0;
            let r = egui::Rect::from_min_size(egui::pos2(x, cy - theme::PIV_TAB_H * 0.5), egui::vec2(w, theme::PIV_TAB_H));
            x = r.right() + theme::PIV_TABS_GAP;
            if x > bar.right() {
                break;
            }
            let resp = ui.interact(r, ui.scope_id().with(("piv_tab", e.tab_idx)), egui::Sense::click());
            if on {
                let border = egui::Color32::from_rgba_unmultiplied(c.accent.r(), c.accent.g(), c.accent.b(), (theme::PIV_TAB_ACTIVE_BORDER_ALPHA * 255.0) as u8);
                ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::PIV_TAB_RADIUS), c.accent_soft, theme::line(border), egui::StrokeKind::Middle);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::PIV_TAB_RADIUS), c.hover);
            }
            rects.push((format!("Pivot {}", e.title), r));
            if renaming {
                let tr = egui::Rect::from_min_size(egui::pos2(r.left() + theme::PIV_TAB_PAD_X + 1.0, cy - g.size().y * 0.5), egui::vec2(text_w, g.size().y));
                self.tab_rename_box(ui, tr, id, egui::FontId::new(theme::PIV_TAB_TEXT, family), ink);
                continue;
            }
            ui.painter().galley(egui::pos2(r.left() + theme::PIV_TAB_PAD_X + 1.0, cy - g.size().y * 0.5), g, ink);
            if close_w > 0.0 {
                let cr = egui::Rect::from_center_size(egui::pos2(r.right() - theme::PIV_TAB_PAD_X - theme::PIV_TAB_CLOSE * 0.5 - 1.0, cy), egui::Vec2::splat(theme::PIV_TAB_CLOSE + 4.0));
                let cresp = ui.interact(cr, ui.scope_id().with(("piv_tab_x", e.tab_idx)), egui::Sense::click());
                let alpha = if cresp.hovered() { 1.0 } else { 0.6 };
                ui.painter().text(cr.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::PIV_TAB_CLOSE), ink.gamma_multiply(alpha));
                rects.push((format!("Close {}", e.title), cr));
                if cresp.on_hover_text("Delete this pivot").clicked() {
                    acts.push(PivotAct::CloseTab(e.tab_idx));
                    continue;
                }
            }
            let resp = resp.on_hover_text(format!("{}\n{}", e.title, super::page_tabs::words::TIP));
            match super::page_tabs::tab_menu(&resp, !read_only) {
                Some(super::page_tabs::TabMenuPick::Rename) => acts.push(PivotAct::Rename(id)),
                Some(super::page_tabs::TabMenuPick::Delete) => acts.push(PivotAct::CloseTab(e.tab_idx)),
                None => {}
            }
            if resp.double_clicked() && !read_only {
                acts.push(PivotAct::Rename(id));
            } else if resp.clicked() && !on {
                acts.push(PivotAct::SelectTab(e.tab_idx));
            }
        }
        let new_size = button_size(ui, words::NEW_PIVOT, true);
        let nr = egui::Rect::from_min_size(egui::pos2(x, cy - new_size.y * 0.5), new_size);
        let off = if read_only {
            Some(words::READ_ONLY)
        } else if self.first_plain_table().is_none() {
            Some(words::NEED_TABLE)
        } else {
            None
        };
        // `pv-btn pv-btn-ghost pv-btn-xs pv-accent font-semibold`: no frame, the accent colour
        let resp = ui.interact(nr, ui.scope_id().with("piv_new"), if off.is_none() { egui::Sense::click() } else { egui::Sense::hover() });
        if off.is_none() && resp.hovered() {
            ui.painter().rect_filled(nr, egui::epaint::CornerRadiusF32::same(theme::XS_BTN_RADIUS), c.hover);
        }
        let ink = if off.is_none() { c.accent } else { c.muted };
        let g = galley(ui, words::NEW_PIVOT, theme::XS_BTN_TEXT, theme::family_semibold(), ink, None);
        ui.painter().galley(nr.center() - g.size() * 0.5, g, ink);
        rects.push((words::NEW_PIVOT.to_string(), nr));
        let resp = match off {
            Some(why) => resp.on_hover_text(why),
            None => resp.on_hover_text("Build a pivot from the table that is open"),
        };
        if resp.clicked() && off.is_none() {
            acts.push(PivotAct::NewPivot);
        }
    }

    fn apply_pivot_act(&mut self, ctx: &egui::Context, act: PivotAct) {
        use words::CommandIdWord as W;
        match act {
            PivotAct::Layout(l) => self.set_pivot_layout(l),
            PivotAct::Totals => self.toggle_pivot_totals(),
            PivotAct::SortLists => self.run_command(ctx, CommandId::SortLists),
            PivotAct::Promote => self.promote_active_pivot(),
            PivotAct::ToDashboard => self.send_active_pivot(true),
            PivotAct::ToReport => self.send_active_pivot(false),
            // Q3b: copy in place (run_command took the window to the Data page, the command's home there)
            PivotAct::Copy => match self.command_unavailable(CommandId::CopyTable) {
                Some(why) => self.status_message = why,
                None => self.copy_table_to_clipboard(ctx),
            },
            PivotAct::Export(w) => self.run_command(
                ctx,
                match w {
                    W::Xlsx => CommandId::ExportXlsx,
                    W::Csv => CommandId::ExportCsv,
                    W::Parquet => CommandId::ExportParquet,
                    W::Pdf => CommandId::ExportPdf,
                    W::Pptx => CommandId::ExportTabPptx,
                },
            ),
            PivotAct::NewPivot => {
                self.new_pivot();
            }
            PivotAct::SelectTab(i) => {
                self.close_pivot_popover();
                if i < self.tabs.len() {
                    self.active_tab = i;
                    self.selected_column = None;
                    self.init_tool_defaults_from_active_tab();
                }
            }
            PivotAct::CloseTab(i) => self.close_tab_by_user(i),
            PivotAct::Rename(id) => {
                if let Some(i) = self.tab_position(id) {
                    self.active_tab = i;
                }
                self.start_tab_rename(id);
            }
            PivotAct::Inspector(a) => self.apply_inspector_act(a),
        }
    }

    /// "Totals: On / Off": the Grand total row and the Total column, together (the prototype has one switch).
    fn toggle_pivot_totals(&mut self) {
        let Some((i, mut spec)) = self.active_pivot() else { return };
        let on = !(spec.row_totals && spec.column_totals);
        spec.row_totals = on;
        spec.column_totals = on;
        let status = if on { "Pivot totals on." } else { "Pivot totals off." };
        self.replace_step_in_active_tab(i, TransformStep::from_pivot_spec(spec), status);
    }

    /// "Send to Dashboard" / "Send to Report": the pivot tab itself goes there, so the tile has the numbers the tab has.
    fn send_active_pivot(&mut self, dashboard: bool) {
        let Some(id) = self.tabs.get(self.active_tab).map(|t| t.id) else { return };
        self.send_tab(id, dashboard);
    }
}

/// The words in the middle of a blank pivot's or visual's card.
pub(crate) fn blank_note(ui: &egui::Ui, m: &Mc, area: egui::Rect, head: &str, text: &str) {
    let h = galley(ui, head, theme::PIV_CARD_NAME, theme::family_semibold(), m.c.text2, None);
    let mut job = egui::text::LayoutJob::simple(text.to_string(), egui::FontId::new(theme::PIV_CARD_HINT, theme::family_medium()), m.c.muted, theme::BLANK_WRAP.min(area.width() - 2.0 * theme::BLANK_GAP).max(1.0));
    job.halign = egui::Align::Center;
    let t = ui.fonts_mut(|f| f.layout_job(job));
    let top = area.center().y - (h.size().y + theme::BLANK_GAP + t.size().y) * 0.5;
    ui.painter().galley(egui::pos2(area.center().x - h.size().x * 0.5, top), h.clone(), m.c.text2);
    if !text.is_empty() {
        ui.painter().galley(egui::pos2(area.center().x, top + h.size().y + theme::BLANK_GAP), t, m.c.muted);
    }
}

fn has_table(app: &MicroParquetApp) -> bool {
    app.first_plain_table().is_some()
}
