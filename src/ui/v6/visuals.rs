//! v6 V1: the Visuals page, as the prototype draws it (`renderVisualsStudio`): the 40 px toolbar (drill buttons, level, Sort, Top N,
//! Show Data Table; Pop out, Export, Copy JSON, Send to Dashboard, Send to Report), the chart in a card on the canvas with the data
//! table drawer under it, the tab bar of visuals with "+ New Visual", and (Author mode) the inspector (`visuals_inspector`).
//!
//! A visual is a chart tab: its numbers are worked out from its source tab by the engine (`charts::calc`), and the page's rules on a
//! chart (type, X hierarchy, values, sort, analytics) are `charts::visual`. Every change goes through `visual_edit`, the one change
//! path with Undo and the step log.

use super::model::{button, button_size, colours, galley, line_h, Look, Mc};
use crate::ui::chart_render::ChartAction;
use super::side_width::SidePage;
use crate::ui::prelude::*;
use micro_parquet::charts::spec::ChartSpec;
use micro_parquet::charts::visual as vis;
use micro_parquet::commands::CommandId;

/// The wording of the page, in one place (the prototype's words).
pub mod words {
    pub const LEVEL: &str = "Level: ";
    pub const BACK_TO_VISUAL: &str = "\u{2190} Back to the visual";
    pub const SORT_DOWN: &str = "Sort \u{25bc}";
    pub const SORT_UP: &str = "Sort \u{25b2}";
    pub const SHOW_TABLE: &str = "Show Data Table";
    /// "⧉ Pop out": the prototype's ⧉ is drawn with the icon font's two squares, as on the PDF import page (the text font has no ⧉).
    pub const POP_OUT: &str = "\u{E1CA} Pop out";
    pub const EXPORT: &str = "Export \u{25be}";
    pub const COPY_JSON: &str = "Copy JSON";
    pub const TO_DASHBOARD: &str = "Send to Dashboard";
    pub const TO_REPORT: &str = "Send to Report";
    pub const NEW_VISUAL: &str = "+ New Visual";
    pub const DRILL_UP: &str = "\u{2191} Drill Up";
    pub const DRILL_MODE: &str = "\u{2193} Turn on Click-to-Drill Down";
    pub const NEXT_LEVEL: &str = "\u{21ca} Go to Next Level in Hierarchy";
    pub const EXPAND: &str = "\u{2442} Expand All Down One Level";
    pub const DRILL_HINT: &str = "Click any bar to drill down \u{2193}";
    pub const NEED_TABLE: &str = "Open a table first: a visual is drawn from one.";
    pub const NO_VISUALS: &str = "No visuals yet. Press + New Visual to chart the open table.";
    /// U2: a visual that waits for its fields.
    pub const BLANK_HEAD: &str = "Blank chart";
    pub const BLANK: &str = "Drag a field from the list on the right onto the X axis and a number onto the Left Y axis, or point at a field and press X or Y1.";
    pub const WAIT_X: &str = "Add a field to the X axis to draw the chart.";
    pub const WAIT_LEFT: &str = "Add a number to the Left Y axis to draw the chart.";
    pub const WAIT_RIGHT: &str = "Add a number to the Right Y axis to draw the combo chart, or pick another chart type.";
    pub const BLANK_VIEWER: &str = "This chart has no fields yet.";
    pub const BLANK_OFF: &str = "This chart is not finished. Add its fields first.";
    pub const DRAWING: &str = "Working out the chart\u{2026}";
    pub const READ_ONLY: &str = "Viewer mode is read-only. Switch to Author mode to change a visual.";
    pub const POPPED: &str = "This visual is in its own window. Close that window to bring it back.";
    pub const CANT_POP: &str = "This screen cannot open another window.";
    pub const REOPEN: &str = "Reopen";
    pub const REOPEN_TIP: &str = "Opens the table again on the Data page, so this visual follows it";
    pub fn source_closed(table: &str) -> String {
        format!("The source tab '{table}' is closed. Reopen it to change or refresh this visual.")
    }
    pub const COPIED: &str = "Copied the visual's settings as JSON.";
    pub const EXPORTS: [(Export, &str); 5] = [
        (Export::Html, "HTML (interactive)"),
        (Export::Xlsx, "Excel with a native chart"),
        (Export::Pptx, "PowerPoint (.pptx)"),
        (Export::Png, "PNG picture"),
        (Export::Book, "Chart book (all charts, one HTML)"),
    ];
    pub const PNG_LATER: &str = "A PNG picture of a chart is not in the app yet: use HTML (it saves pictures) or PowerPoint.";
    pub const PY_PICTURE_ONLY: &str = "A Python chart is a picture: export it as a PNG picture or to PowerPoint.";
    pub const PY_NO_PICTURE: &str = "This Python chart has no picture yet. Open Edit Python Script, run it, then Save Chart.";

    /// Whether an Export line can be used, and why not: a Python chart is a picture (PNG and PowerPoint); a drawn chart has
    /// everything but PNG.
    pub fn export_allowed(w: Export, python: bool) -> (bool, Option<&'static str>) {
        match (w, python) {
            (Export::Pptx, _) | (Export::Png, true) => (true, None),
            (Export::Png, false) => (false, Some(PNG_LATER)),
            (_, true) => (false, Some(PY_PICTURE_ONLY)),
            (_, false) => (true, None),
        }
    }
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Export {
        Html,
        Xlsx,
        Pptx,
        Png,
        Book,
    }
}

/// One visual the page lists: its tab and title.
#[derive(Clone, Debug, PartialEq)]
pub struct VisualEntry {
    pub tab_idx: usize,
    pub id: u64,
    pub title: String,
}

/// What the page's buttons ask for, applied after drawing.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum VisAct {
    SelectTab(usize),
    CloseTab(usize),
    NewVisual,
    DrillUp,
    ToggleClickDrill,
    /// v6 T6: every value of the level below, and this level with the one below.
    NextLevel,
    Expand,
    Sort,
    Top(usize),
    ToggleTable,
    PopOut,
    Export(words::Export),
    CopyJson,
    ToDashboard,
    ToReport,
    ToSlides,
    Chart(ChartAction),
    Inspector(crate::ui::v6::visuals_inspector::InsAct),
    /// v6 P3: "+ Python Chart", and Edit Python Script in a Python chart's inspector.
    NewPythonChart,
    EditPython,
    /// v6 Q3: rename the visual (its tab id) in place.
    Rename(u64),
    /// Opens the closed table a visual (its tab id) is drawn from again.
    Reopen(u64),
}

impl MicroParquetApp {
    /// The chart tabs, in tab order.
    pub(crate) fn visual_entries(&self) -> Vec<VisualEntry> {
        self.tabs.iter().enumerate().filter(|(_, t)| self.chart_tabs.contains_key(&t.id)).map(|(i, t)| VisualEntry { tab_idx: i, id: t.id, title: t.title.clone() }).collect()
    }

    /// The chart a visual draws from now on (a change waiting for its numbers comes first).
    pub(crate) fn visual_spec(&self, id: u64) -> Option<ChartSpec> {
        self.chart_tabs.get(&id).map(|i| i.next_spec.clone().unwrap_or_else(|| i.data.spec.clone()))
    }

    /// Every visual's chart, for the state before a change.
    pub(crate) fn visual_specs(&self) -> Vec<(u64, ChartSpec)> {
        let mut v: Vec<(u64, ChartSpec)> = self.chart_tabs.keys().filter_map(|id| self.visual_spec(*id).map(|s| (*id, s))).collect();
        v.sort_by_key(|(id, _)| *id);
        v
    }

    /// Undo and Redo: the visuals' charts as they were.
    pub(crate) fn restore_visual_specs(&mut self, specs: Vec<(u64, ChartSpec)>) {
        for (id, spec) in specs {
            if self.visual_spec(id).is_some_and(|s| s != spec) {
                self.visual_put_spec(id, spec);
            }
        }
    }

    /// Puts `spec` on visual `id`: a change of look is drawn at once; a change of the numbers is worked out again from the source.
    pub(crate) fn visual_put_spec(&mut self, id: u64, mut spec: ChartSpec) {
        // v6 P3: the step text does not carry a Python chart's last picture: the one the visual has is kept
        if let (Some(p), Some(old)) = (spec.python.as_mut(), self.visual_spec(id).and_then(|s| s.python)) {
            if p.last.is_none() {
                p.last = old.last;
            }
        }
        let src = self.chart_tabs.get(&id).and_then(|i| i.source_tab).and_then(|s| self.tabs.iter().find(|t| t.id == s));
        let scale = self.chart_scale_of(&spec, src);
        let Some(info) = self.chart_tabs.get_mut(&id) else { return };
        let current = info.next_spec.clone().unwrap_or_else(|| info.data.spec.clone());
        self.project.dirty = true;
        if current.calc_key() == spec.calc_key() && info.next_spec.is_none() {
            info.divisor = scale.map(|s| s.divisor).unwrap_or(1.0);
            info.unit = scale.as_ref().map(crate::ui::chart::scale_word).unwrap_or_default();
            info.data.spec = spec;
        } else {
            self.chart_tab_set_spec(id, spec);
            // worked out on the next frame, not after the link timer
            self.chart_tab_checked_at = f64::NEG_INFINITY;
        }
    }

    /// The one change path of the Visuals page: `edit` changes a copy of the visual's chart and says whether anything changed, or
    /// why it can't. A change is kept for Undo, written to the step log and put on the visual.
    pub(crate) fn visual_edit(&mut self, id: u64, label: impl Into<String>, edit: impl FnOnce(&mut ChartSpec) -> Result<bool, String>) {
        if self.shell6.mode.is_read_only() {
            self.status_message = words::READ_ONLY.to_string();
            return;
        }
        let Some(before) = self.visual_spec(id) else { return };
        let mut spec = before.clone();
        match edit(&mut spec) {
            Err(e) => self.status_message = e,
            Ok(false) => {}
            Ok(true) if spec == before => {}
            Ok(true) => {
                let mut snap = self.shell6.capture_undo_snapshot();
                snap.visuals = Some(self.visual_specs());
                self.apply(crate::ui::change::Change::pages(micro_parquet::shell6::Panel6::Visuals, label, snap));
                self.visual_put_spec(id, spec);
            }
        }
    }

    /// The page: the active tab is a visual (the first one when it is not).
    pub(crate) fn render_visuals_page6(&mut self, ui: &mut egui::Ui) {
        let m = colours(self.dark_mode);
        let entries = self.visual_entries();
        if let Some(first) = entries.first() {
            if !entries.iter().any(|e| e.tab_idx == self.active_tab) {
                self.active_tab = first.tab_idx;
                self.selected_column = None;
            }
        }
        let mg = theme::MARGIN_CENTRAL;
        let full = egui::Rect::from_min_max(ui.max_rect().min - egui::vec2(mg.left, mg.top), ui.max_rect().max + egui::vec2(mg.right, mg.bottom));
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::top_down(egui::Align::Min)));
        page.set_clip_rect(full.intersect(ui.clip_rect().expand2(egui::vec2(mg.left, mg.top))));
        let ui = &mut page;
        ui.painter().rect_filled(full, 0.0, m.canvas);
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let mut acts: Vec<VisAct> = Vec::new();
        let read_only = self.shell6.mode.is_read_only();
        let active = entries.iter().find(|e| e.tab_idx == self.active_tab).cloned();
        let spec = active.as_ref().and_then(|e| self.visual_spec(e.id));

        let bar = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), theme::VIS_TOOLBAR_H));
        // a design in place of a visual; with no visual to show, the first design
        if entries.is_empty() && self.design_shown().is_none() && !self.shell6.charts_abc.open {
            self.shell6.visuals_page.design = self.design_entries().first().map(|d| d.0.clone());
        }
        if self.design_shown().is_some() && !self.shell6.charts_abc.open {
            let side_w = if read_only { 0.0 } else { self.side_width(ui.ctx(), SidePage::Visuals, theme::DG_SIDE_W, full.width()) };
            let main = egui::Rect::from_min_max(egui::pos2(full.left(), bar.bottom()), egui::pos2(full.right() - side_w, full.bottom() - theme::PIV_TABS_H));
            let side = (side_w > 0.0).then(|| egui::Rect::from_min_max(egui::pos2(main.right(), main.top()), full.max));
            self.design_page(ui, bar, main, side, &m, &mut rects);
            if let Some(side) = side {
                self.side_edge(ui, SidePage::Visuals, side, full.width(), &m, &mut rects);
            }
            let tabs_bar = egui::Rect::from_min_max(egui::pos2(main.left(), main.bottom()), egui::pos2(main.right(), full.bottom()));
            self.visual_tab_bar(ui, tabs_bar, &m, &entries, read_only, &mut acts, &mut rects);
            self.ws.hint_rects = rects;
            for a in acts {
                self.apply_visual_act(ui.ctx(), None, a);
            }
            return;
        }
        self.visual_toolbar(ui, bar, &m, spec.as_ref(), read_only, &mut acts, &mut rects);

        let body = egui::Rect::from_min_max(egui::pos2(full.left(), bar.bottom()), full.max);
        let show_inspector = !read_only && active.is_some();
        let inspector_w = if show_inspector { self.side_width(ui.ctx(), SidePage::Visuals, theme::VIS_INSPECTOR_W, body.width()) } else { 0.0 };
        let main = egui::Rect::from_min_max(body.min, egui::pos2(body.right() - inspector_w, body.bottom()));
        let tabs_bar = egui::Rect::from_min_max(egui::pos2(main.left(), main.bottom() - theme::PIV_TABS_H), main.max);
        let canvas = egui::Rect::from_min_max(main.min, egui::pos2(main.right(), tabs_bar.top()));
        if self.shell6.charts_abc.open {
            let mut more = ui.new_child(egui::UiBuilder::new().max_rect(canvas.shrink(theme::VIS_CANVAS_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
            self.render_more_charts(&mut more);
        } else {
            self.visual_canvas(ui, canvas, &m, active.as_ref(), &mut acts, &mut rects);
        }
        self.visual_tab_bar(ui, tabs_bar, &m, &entries, read_only, &mut acts, &mut rects);
        if let (true, Some(e), Some(s)) = (show_inspector, active.as_ref(), spec.as_ref()) {
            let side = egui::Rect::from_min_max(egui::pos2(body.right() - inspector_w, body.top()), body.max);
            self.visual_inspector(ui, side, &m, e.id, s, &mut acts, &mut rects);
            self.side_edge(ui, SidePage::Visuals, side, body.width(), &m, &mut rects);
            self.visual_filter_box(ui, side, &m, e.id, s, &mut rects);
        } else {
            self.shell6.visuals_page.filter = None;
        }
        self.ws.hint_rects = rects;
        for a in acts {
            self.apply_visual_act(ui.ctx(), active.as_ref().map(|e| e.id), a);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn visual_toolbar(&mut self, ui: &mut egui::Ui, bar: egui::Rect, m: &Mc, spec: Option<&ChartSpec>, read_only: bool, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        ui.painter().rect_filled(bar, 0.0, c.surface);
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, theme::line(c.border));
        let cy = bar.center().y;
        let none = if spec.is_none() { Some(words::NEED_TABLE) } else if spec.is_some_and(|s| s.python.is_some()) { Some(crate::ui::v6::visuals_python::words::NOT_HERE) } else { None };
        let edit_off = none.or(if read_only { Some(words::READ_ONLY) } else { None });
        let mut x = bar.left() + theme::VIS_TOOLBAR_PAD_X;

        // the four drill buttons in their elevated group
        let drill_mode = self.shell6.visuals_page.click_drill;
        let at_top = spec.is_none_or(|s| s.depth() == 0);
        let expanded = spec.is_some_and(|s| s.expand_child().is_some());
        let icons: [(&str, &str, bool, bool, Option<VisAct>); 4] = [
            (theme::ph::ARROW_UP, words::DRILL_UP, false, at_top, Some(VisAct::DrillUp)),
            (theme::ph::ARROW_DOWN, words::DRILL_MODE, drill_mode, false, Some(VisAct::ToggleClickDrill)),
            (theme::ph::CARET_DOUBLE_DOWN, words::NEXT_LEVEL, false, false, Some(VisAct::NextLevel)),
            (theme::ph::GIT_FORK, words::EXPAND, expanded, false, Some(VisAct::Expand)),
        ];
        let bh = line_h(theme::XS_BTN_TEXT) + 2.0 * theme::XS_BTN_PAD.y;
        let bw = theme::VIS_DRILL_ICON + 2.0 * theme::XS_BTN_PAD.x;
        let gw = 4.0 * bw + 3.0 * theme::VIS_DRILL_GAP + 2.0 * theme::VIS_DRILL_PAD + 2.0;
        let gh = bh + 2.0 * theme::VIS_DRILL_PAD + 2.0;
        let group = egui::Rect::from_min_size(egui::pos2(x, cy - gh * 0.5), egui::vec2(gw, gh));
        ui.painter().rect(group, egui::epaint::CornerRadiusF32::same(theme::VIS_DRILL_RADIUS), c.elevated, theme::line(c.border), egui::StrokeKind::Middle);
        rects.push(("Drill buttons".to_string(), group));
        let mut bx = group.left() + 1.0 + theme::VIS_DRILL_PAD;
        for (i, (icon, tip, on, dim, act)) in icons.into_iter().enumerate() {
            let r = egui::Rect::from_min_size(egui::pos2(bx, group.top() + 1.0 + theme::VIS_DRILL_PAD), egui::vec2(bw, bh));
            bx = r.right() + theme::VIS_DRILL_GAP;
            let usable = edit_off.is_none() || (i == 0 && none.is_none());
            let resp = ui.interact(r, ui.scope_id().with(("vis_drill", i)), egui::Sense::click()).on_hover_text(tip);
            if on {
                ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::PIV_CHIP_RADIUS), c.accent);
            } else if resp.hovered() && !dim {
                ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::XS_BTN_RADIUS), c.hover);
            }
            let ink = if on { m.on_brand } else { c.text };
            let ink = if dim || !usable { ink.gamma_multiply(0.4) } else { ink };
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, icon, egui::FontId::new(theme::VIS_DRILL_ICON, theme::family_semibold()), ink);
            rects.push((tip.to_string(), r));
            if resp.clicked() && !dim && usable {
                if let Some(a) = act {
                    acts.push(a);
                }
            }
        }
        x = group.right() + theme::VIS_TOOLBAR_GAP;
        // "Level: Region"
        let level = spec.map(vis::level_text).unwrap_or_default();
        let mut job = egui::text::LayoutJob::default();
        let fmt = |family: egui::FontFamily, col: egui::Color32| egui::TextFormat { font_id: egui::FontId::new(theme::VIS_LEVEL_TEXT, family), color: col, line_height: Some(line_h(theme::VIS_LEVEL_TEXT)), ..Default::default() };
        job.append(words::LEVEL, 0.0, fmt(egui::FontFamily::Proportional, c.muted));
        job.append(&level, 0.0, fmt(theme::family_bold(), c.text));
        let g = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter().galley(egui::pos2(x, cy - g.size().y * 0.5), g.clone(), c.text);
        x += g.size().x + theme::VIS_TOOLBAR_GAP;
        ui.painter().vline(x, egui::Rangef::new(cy - theme::VIS_DIVIDER_H * 0.5, cy + theme::VIS_DIVIDER_H * 0.5), theme::line(c.border));
        x += 1.0 + theme::VIS_TOOLBAR_GAP;
        // Sort, Top N, Show Data Table
        let sort = if spec.is_some_and(vis::sorted_ascending) { words::SORT_UP } else { words::SORT_DOWN };
        let size = button_size(ui, sort, true);
        let r = egui::Rect::from_min_size(egui::pos2(x, cy - size.y * 0.5), size);
        if button(ui, r, sort, Look::Plain, true, edit_off, m).on_hover_text("Sort the bars by their value. For other orders and your sort lists, click the field on the X axis (Build).").clicked() {
            acts.push(VisAct::Sort);
        }
        rects.push(("Sort".to_string(), r));
        x = r.right() + theme::VIS_TOOLBAR_GAP;
        let top = spec.map(vis::top_choice).unwrap_or(0);
        let label = vis::TOP_CHOICES.iter().find(|(n, _)| *n == top).map(|(_, l)| *l).unwrap_or_default();
        let widest = vis::TOP_CHOICES.iter().map(|(_, l)| galley(ui, l, theme::VIS_SELECT_TEXT, egui::FontFamily::Proportional, c.text, None).size().x).fold(0.0, f32::max);
        let sw = widest + 2.0 * theme::VIS_SELECT_PAD.x + theme::VIS_SELECT_ARROW_W + 2.0;
        let sh = line_h(theme::VIS_SELECT_TEXT) + 2.0 * theme::VIS_SELECT_PAD.y + 2.0;
        let sr = egui::Rect::from_min_size(egui::pos2(x, cy - sh * 0.5), egui::vec2(sw, sh));
        let items: Vec<(usize, String)> = vis::TOP_CHOICES.iter().map(|(n, l)| (*n, l.to_string())).collect();
        if let Some(n) = select(ui, "vis_top", sr, label, &items, &top, theme::VIS_SELECT_TEXT, theme::VIS_SELECT_PAD, edit_off, m) {
            acts.push(VisAct::Top(n));
        }
        rects.push(("Top N".to_string(), sr));
        x = sr.right() + theme::VIS_TOOLBAR_GAP;
        let table_on = self.tabs.get(self.active_tab).and_then(|t| self.chart_tabs.get(&t.id)).is_some_and(|i| i.show_table);
        let size = button_size(ui, words::SHOW_TABLE, true);
        let r = egui::Rect::from_min_size(egui::pos2(x, cy - size.y * 0.5), size);
        if toggle_button(ui, r, words::SHOW_TABLE, table_on, none, m).clicked() {
            acts.push(VisAct::ToggleTable);
        }
        rects.push((words::SHOW_TABLE.to_string(), r));

        // the right group, from the right edge
        let can_pop = !ui.ctx().embed_viewports();
        let popped = self.tabs.get(self.active_tab).is_some_and(|t| self.shell6.visuals_page.popped.contains(&t.id));
        let other_off = |act: &VisAct| -> Option<&'static str> {
            match act {
                VisAct::ToDashboard | VisAct::ToReport | VisAct::ToSlides if read_only => Some(words::READ_ONLY),
                VisAct::PopOut if !can_pop => Some(words::CANT_POP),
                VisAct::PopOut if popped => Some(words::POPPED),
                _ if spec.is_some_and(|s| vis::missing(s).is_some()) && !matches!(act, VisAct::CopyJson) => Some(words::BLANK_OFF),
                // a Python chart is drawn by its script, but it pops out, exports, copies and is sent like any visual
                _ => spec.is_none().then_some(words::NEED_TABLE),
            }
        };
        let python = spec.is_some_and(|s| s.python.is_some());
        let mut rx = bar.right() - theme::VIS_TOOLBAR_PAD_X;
        let items: [(&str, Look, VisAct); 6] = [
            (super::slides::words::SEND, Look::Plain, VisAct::ToSlides),
            (words::TO_REPORT, Look::Plain, VisAct::ToReport),
            (words::TO_DASHBOARD, Look::Primary, VisAct::ToDashboard),
            (words::COPY_JSON, Look::Plain, VisAct::CopyJson),
            (words::EXPORT, Look::Plain, VisAct::Export(words::Export::Html)),
            (words::POP_OUT, Look::Plain, VisAct::PopOut),
        ];
        for (label, look, act) in items {
            let size = button_size(ui, label, true);
            let r = egui::Rect::from_min_size(egui::pos2(rx - size.x, cy - size.y * 0.5), size);
            rx = r.left() - theme::VIS_RIGHT_GAP;
            let resp = button(ui, r, label, look, true, other_off(&act), m);
            rects.push((label.to_string(), r));
            if label == words::EXPORT {
                let id = ui.scope_id().with("vis_export_menu");
                if resp.clicked() {
                    egui::Popup::toggle_id(ui, id);
                }
                crate::ui::kit::overlays::popup_beside(id, &resp, false, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                    ui.set_min_width(theme::VIS_EXPORT_MENU_W);
                    for (i, (w, text)) in words::EXPORTS.iter().enumerate() {
                        if i == 4 {
                            ui.separator();
                        }
                        let (on, why) = words::export_allowed(*w, python);
                        let b = ui.add_enabled(on, egui::Button::new(*text).frame(false));
                        let b = match why {
                            Some(why) => b.on_disabled_hover_text(why),
                            None => b,
                        };
                        if b.clicked() {
                            acts.push(VisAct::Export(*w));
                        }
                    }
                });
            } else if resp.clicked() {
                acts.push(act);
            }
        }
    }

    fn visual_canvas(&mut self, ui: &mut egui::Ui, canvas: egui::Rect, m: &Mc, active: Option<&VisualEntry>, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        ui.painter().rect_filled(canvas, 0.0, m.canvas);
        let inner = canvas.shrink(theme::VIS_CANVAS_PAD);
        let Some(entry) = active else {
            let text = if self.first_plain_table().is_some() { words::NO_VISUALS } else { words::NEED_TABLE };
            let g = galley(ui, text, theme::PIV_CARD_NAME, theme::family_medium(), c.muted, None);
            ui.painter().galley(inner.min, g, c.muted);
            return;
        };
        let Some(info) = self.chart_tabs.get(&entry.id) else { return };
        // a chart that waits for a field has no numbers to list
        let show_table = info.show_table && vis::missing(&info.data.spec).is_none();
        let closed_title = info.closed.as_ref().map(|cl| cl.title.clone());
        let error = info.error.clone();
        let card_bottom = if show_table { inner.bottom() - theme::VIS_TABLE_H - theme::VIS_TABLE_TOP } else { inner.bottom() };
        let card = egui::Rect::from_min_max(inner.min, egui::pos2(inner.right(), card_bottom));
        ui.painter().add(egui::epaint::Shadow { offset: [0, 1], blur: 2, spread: 0, color: c.shadow }.as_shape(card, theme::VIS_CARD_RADIUS));
        ui.painter().rect(card, egui::epaint::CornerRadiusF32::same(theme::VIS_CARD_RADIUS), c.surface, theme::line(c.border), egui::StrokeKind::Middle);
        rects.push(("Visual card".to_string(), card));
        let body = card.shrink(theme::VIS_CARD_PAD + 1.0);
        let spec = self.visual_spec(entry.id).unwrap_or_default();
        let title = galley(ui, &entry.title, theme::VIS_TITLE, theme::family_semibold(), c.text, Some(body.width()));
        let ty = body.top();
        // v6 Q3: a click on the title renames the visual in place (the tab is renamed with it)
        let title_r = egui::Rect::from_min_size(egui::pos2(body.left(), ty), title.size());
        if self.renaming_tab(entry.id) {
            let w = title.size().x.max(theme::PIV_TAB_RENAME_W * 2.0).min(body.width());
            let tr = egui::Rect::from_min_size(title_r.min, egui::vec2(w, title.size().y));
            self.tab_rename_box(ui, tr, entry.id, egui::FontId::new(theme::VIS_TITLE, theme::family_semibold()), c.text);
        } else {
            ui.painter().galley(title_r.min, title.clone(), c.text);
            if !self.shell6.mode.is_read_only() {
                let resp = ui.interact(title_r, ui.scope_id().with(("vis_title", entry.id)), egui::Sense::click()).on_hover_text("Click to rename").on_hover_cursor(egui::CursorIcon::Text);
                if resp.clicked() {
                    acts.push(VisAct::Rename(entry.id));
                }
            }
        }
        rects.push(("Visual title".to_string(), title_r));
        let sub = self.visual_subtitle(&spec);
        let sg = galley(ui, &sub, theme::VIS_SUBTITLE, egui::FontFamily::Proportional, c.muted, Some(body.width()));
        let sy = ty + title.size().y;
        ui.painter().galley(egui::pos2(body.left(), sy), sg.clone(), c.muted);
        let mut extra_y = sy + sg.size().y;
        // the notes of a visual that is not up to date
        let note = if let Some(cl) = &closed_title {
            Some((words::source_closed(cl), c.text2))
        } else {
            error.as_ref().map(|e| (format!("The visual could not be updated from its source tab, so it shows the last numbers: {e}"), m.bad))
        };
        if let Some((text, col)) = note {
            let ng = galley(ui, &text, theme::VIS_SUBTITLE, theme::family_medium(), col, Some(body.width()));
            ui.painter().galley(egui::pos2(body.left(), extra_y), ng.clone(), col);
            extra_y += ng.size().y;
            // the closed table of an open project comes back from here
            let can_reopen = self.chart_tabs.get(&entry.id).and_then(|i| i.closed.as_ref()).is_some_and(|cl| self.chart_tab_can_reopen(cl));
            if can_reopen && !self.shell6.mode.is_read_only() {
                let row = egui::Rect::from_min_max(egui::pos2(body.left(), extra_y + theme::VIS_HEAD_GAP), body.max);
                let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::top_down(egui::Align::Min)));
                let r = super::settings::pv_button_xs(&mut sub, words::REOPEN, c).on_hover_text(words::REOPEN_TIP);
                if r.clicked() {
                    acts.push(VisAct::Reopen(entry.id));
                }
                extra_y = r.rect.bottom();
                rects.push((words::REOPEN.to_string(), r.rect));
            }
        }
        let chart_rect = egui::Rect::from_min_max(egui::pos2(body.left(), extra_y + theme::VIS_HEAD_GAP), body.max);
        let popped = self.shell6.visuals_page.popped.contains(&entry.id);
        if popped {
            let g = galley(ui, words::POPPED, theme::PIV_CARD_NAME, theme::family_medium(), c.muted, Some(chart_rect.width()));
            ui.painter().galley(chart_rect.center() - g.size() * 0.5, g, c.muted);
        } else if chart_rect.height() > theme::VIS_CHART_MIN_H {
            if let Some(a) = self.draw_visual_chart(ui, chart_rect, entry.id) {
                acts.push(VisAct::Chart(a));
            }
        }
        rects.push(("Visual chart".to_string(), chart_rect));
        if show_table {
            let t = egui::Rect::from_min_max(egui::pos2(inner.left(), card.bottom() + theme::VIS_TABLE_TOP), inner.max);
            ui.painter().rect(t, egui::epaint::CornerRadiusF32::same(theme::VIS_CARD_RADIUS), c.surface, theme::line(c.border), egui::StrokeKind::Middle);
            rects.push(("Data table".to_string(), t));
            let Some(info) = self.chart_tabs.get(&entry.id) else { return };
            let opts = micro_parquet::charts::layout::LayoutOpts { dark: self.dark_mode, divisor: info.divisor, decimals: info.decimals, unit: info.unit.clone(), bare: true, colours: None };
            let data = info.data.clone();
            let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(t.shrink(theme::VIS_TABLE_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
            sub.set_clip_rect(t.shrink(1.0).intersect(ui.clip_rect()));
            egui::ScrollArea::vertical().id_salt("vis_table").auto_shrink([false, false]).show(&mut sub, |ui| {
                ui.style_mut().override_font_id = Some(egui::FontId::proportional(theme::VIS_TABLE_TEXT));
                crate::ui::chart_render::show_table(ui, &data, &opts);
            });
        }
    }

    /// "Combo · X: Region · Left Y: Balance · Right Y: Rate (WAVG)", and the drill hint while a click drills.
    fn visual_subtitle(&self, spec: &ChartSpec) -> String {
        if spec.python.is_some() {
            return crate::ui::v6::visuals_python::words::SUBTITLE.to_string();
        }
        if vis::missing(spec) == Some(vis::Missing::All) {
            return vis::type_word(spec).to_string();
        }
        let mut s = format!("{} \u{b7} X: {}", vis::type_word(spec), vis::level_text(spec));
        let left = vis::value_of(spec, 0).map(|m| vis::value_word(spec, &m)).unwrap_or_default();
        s.push_str(&format!(" \u{b7} Left Y: {left}"));
        if let Some(r) = vis::value_of(spec, 1) {
            let what = if vis::is_bullet(spec) { "Target" } else { "Right Y" };
            s.push_str(&format!(" \u{b7} {what}: {} ({})", vis::value_word(spec, &r), vis::agg_word(r.agg)));
        }
        // the rows the numbers leave out are always named: the level above says only the last value picked
        if !spec.filters.is_empty() || spec.drill_path.iter().filter(|(_, v)| v.is_some()).count() > 1 {
            s.push_str(&format!(" \u{b7} {}", spec.filtered_text()));
        }
        if self.shell6.visuals_page.click_drill {
            s.push_str(&format!(" \u{b7} {}", words::DRILL_HINT));
        }
        s
    }

    /// The visual's chart in `rect`, with its right-click menu (Drill down, Show rows, Keep only this, Exclude this).
    pub(crate) fn draw_visual_chart(&mut self, ui: &mut egui::Ui, rect: egui::Rect, id: u64) -> Option<ChartAction> {
        // U2: a chart that waits for a field says which one, on the page and in its own window
        let waiting = |spec: &ChartSpec| vis::missing(spec);
        if let Some(why) = self.visual_spec(id).as_ref().and_then(waiting) {
            let m = colours(self.dark_mode);
            let (head, text) = match why {
                _ if self.shell6.mode.is_read_only() => (words::BLANK_VIEWER, ""),
                vis::Missing::All => (words::BLANK_HEAD, words::BLANK),
                vis::Missing::X => (words::WAIT_X, ""),
                vis::Missing::LeftY => (words::WAIT_LEFT, ""),
                vis::Missing::RightY => (words::WAIT_RIGHT, ""),
            };
            super::pivots::blank_note(ui, &m, rect, head, text);
            return None;
        }
        if self.chart_tabs.get(&id).is_some_and(|i| waiting(&i.data.spec).is_some()) {
            // its fields are in; the numbers are on their way (or the reason they are not, over the chart)
            if self.chart_tabs.get(&id).is_some_and(|i| i.error.is_none()) {
                super::pivots::blank_note(ui, &colours(self.dark_mode), rect, words::DRAWING, "");
            }
            return None;
        }
        let mut drill = self.chart_tab_drill_ctx(id);
        drill.click_off = !self.shell6.visuals_page.click_drill;
        let info = self.chart_tabs.get(&id)?;
        let opts = micro_parquet::charts::layout::LayoutOpts { dark: self.dark_mode, divisor: info.divisor, decimals: info.decimals, unit: info.unit.clone(), bare: true, colours: None };
        let data = info.data.clone();
        let dimmed = info.closed.is_some();
        let rect = self.visual_notes(ui, rect, &data);
        let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
        sub.set_clip_rect(rect.intersect(ui.clip_rect()));
        if dimmed {
            sub.set_opacity(theme::CHART_TAB_DIMMED_OPACITY);
        }
        // v6 V2: the chart's text grows with the card, as the prototype's 780-wide drawing does
        micro_parquet::charts::tokens::with_view_box(theme::VIS_CHART_VIEW_BOX_W, || crate::ui::chart_render::show_chart_with(&mut sub, egui::Id::unique(("visual", id)), &data, &opts, Some(rect.height()), Some(&drill)).action)
    }

    /// v6 T4: what the calculation says about the chart (the forecast's back-test error, a stock added over dates, blanks left out), as
    /// muted lines under it, the whole text on hover. The callout is written on the chart itself. Returns the room left for the chart.
    fn visual_notes(&mut self, ui: &mut egui::Ui, rect: egui::Rect, data: &micro_parquet::charts::data::ChartData) -> egui::Rect {
        let drawn = micro_parquet::charts::calc::annotation_lines(data);
        let notes: Vec<&str> = data.notes.iter().filter(|n| !(n.starts_with('[') && drawn.contains(n))).map(String::as_str).collect();
        if notes.is_empty() {
            return rect;
        }
        let ink = colours(self.dark_mode).c.muted;
        let mut job = egui::text::LayoutJob::simple(notes.join(" \u{b7} "), egui::FontId::proportional(theme::VIS_SUBTITLE), ink, rect.width());
        job.wrap.max_rows = theme::VIS_NOTE_ROWS;
        let g = ui.painter().layout_job(job);
        let r = egui::Rect::from_min_size(egui::pos2(rect.left(), rect.bottom() - g.size().y), egui::vec2(rect.width(), g.size().y));
        ui.painter().galley(r.min, g, ink);
        ui.interact(r, ui.scope_id().with("vis_notes"), egui::Sense::hover()).on_hover_text(notes.join("\n"));
        self.shell6.visuals_page.notes = notes.join("\n");
        egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), r.top() - theme::VIS_HEAD_GAP))
    }

    #[allow(clippy::too_many_arguments)]
    fn visual_tab_bar(&mut self, ui: &mut egui::Ui, bar: egui::Rect, m: &Mc, entries: &[VisualEntry], read_only: bool, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        ui.painter().rect_filled(bar, 0.0, c.surface);
        ui.painter().hline(bar.x_range(), bar.top() + 0.5, theme::line(c.border));
        let cy = bar.center().y;
        let mut x = bar.left() + theme::PIV_TABS_PAD_X;
        let many = entries.len() > 1;
        for e in entries {
            let on = e.tab_idx == self.active_tab && self.shell6.visuals_page.design.is_none();
            let family = if on { theme::family_semibold() } else { theme::family_medium() };
            let ink = if on { c.accent } else { c.text2 };
            let renaming = self.renaming_tab(e.id);
            let g = galley(ui, &e.title, theme::PIV_TAB_TEXT, family.clone(), ink, Some(theme::PIV_TAB_MAX_TEXT_W));
            let text_w = if renaming { g.size().x.max(theme::PIV_TAB_RENAME_W) } else { g.size().x };
            let close_w = if many && !read_only && !renaming { theme::PIV_TAB_GAP + theme::PIV_TAB_CLOSE } else { 0.0 };
            let w = text_w + 2.0 * theme::PIV_TAB_PAD_X + close_w + 2.0;
            let r = egui::Rect::from_min_size(egui::pos2(x, cy - theme::PIV_TAB_H * 0.5), egui::vec2(w, theme::PIV_TAB_H));
            x = r.right() + theme::PIV_TABS_GAP;
            if x > bar.right() {
                break;
            }
            let resp = ui.interact(r, ui.scope_id().with(("vis_tab", e.id)), egui::Sense::click());
            if on {
                let border = egui::Color32::from_rgba_unmultiplied(c.accent.r(), c.accent.g(), c.accent.b(), (theme::PIV_TAB_ACTIVE_BORDER_ALPHA * 255.0) as u8);
                ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::PIV_TAB_RADIUS), c.accent_soft, theme::line(border), egui::StrokeKind::Middle);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::PIV_TAB_RADIUS), c.hover);
            }
            rects.push((format!("Visual {}", e.title), r));
            // v6 Q3: renamed in place, as a pivot (double-click, or right-click > Rename)
            if renaming {
                let tr = egui::Rect::from_min_size(egui::pos2(r.left() + theme::PIV_TAB_PAD_X + 1.0, cy - g.size().y * 0.5), egui::vec2(text_w, g.size().y));
                self.tab_rename_box(ui, tr, e.id, egui::FontId::new(theme::PIV_TAB_TEXT, family), ink);
                continue;
            }
            ui.painter().galley(egui::pos2(r.left() + theme::PIV_TAB_PAD_X + 1.0, cy - g.size().y * 0.5), g, ink);
            if close_w > 0.0 {
                let cr = egui::Rect::from_center_size(egui::pos2(r.right() - theme::PIV_TAB_PAD_X - theme::PIV_TAB_CLOSE * 0.5 - 1.0, cy), egui::Vec2::splat(theme::PIV_TAB_CLOSE + 4.0));
                let cresp = ui.interact(cr, ui.scope_id().with(("vis_tab_x", e.id)), egui::Sense::click());
                let alpha = if cresp.hovered() { 1.0 } else { 0.6 };
                ui.painter().text(cr.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::PIV_TAB_CLOSE), ink.gamma_multiply(alpha));
                if cresp.clicked() {
                    acts.push(VisAct::CloseTab(e.tab_idx));
                    continue;
                }
            }
            let resp = resp.on_hover_text(format!("{}\n{}", e.title, super::page_tabs::words::TIP));
            match super::page_tabs::tab_menu(&resp, !read_only, &[]) {
                Some(super::page_tabs::TabMenuPick::Rename) => acts.push(VisAct::Rename(e.id)),
                Some(super::page_tabs::TabMenuPick::Delete) => acts.push(VisAct::CloseTab(e.tab_idx)),
                Some(super::page_tabs::TabMenuPick::More(_)) | None => {}
            }
            if resp.double_clicked() && !read_only {
                acts.push(VisAct::Rename(e.id));
            } else if resp.clicked() && !on {
                acts.push(VisAct::SelectTab(e.tab_idx));
            }
        }
        x = self.design_tabs(ui, bar, x, m, read_only, rects);
        let new_size = button_size(ui, words::NEW_VISUAL, true);
        let nr = egui::Rect::from_min_size(egui::pos2(x, cy - new_size.y * 0.5), new_size);
        let off = if read_only {
            Some(words::READ_ONLY)
        } else if self.first_plain_table().is_none() {
            Some(words::NEED_TABLE)
        } else {
            None
        };
        let resp = ui.interact(nr, ui.scope_id().with("vis_new"), if off.is_none() { egui::Sense::click() } else { egui::Sense::hover() });
        if off.is_none() && resp.hovered() {
            ui.painter().rect_filled(nr, egui::epaint::CornerRadiusF32::same(theme::XS_BTN_RADIUS), c.hover);
        }
        let ink = if off.is_none() { c.accent } else { c.muted };
        let g = galley(ui, words::NEW_VISUAL, theme::XS_BTN_TEXT, theme::family_semibold(), ink, None);
        ui.painter().galley(nr.center() - g.size() * 0.5, g, ink);
        rects.push((words::NEW_VISUAL.to_string(), nr));
        let resp = match off {
            Some(why) => resp.on_hover_text(why),
            None => resp.on_hover_text("Pick a design or a chart from the gallery"),
        };
        if resp.clicked() && off.is_none() {
            acts.push(VisAct::NewVisual);
        }
        self.visual_python_link(ui, nr.right() + theme::PIV_TABS_GAP, cy, off, m, acts, rects);
    }

    pub(crate) fn apply_visual_act(&mut self, ctx: &egui::Context, active: Option<u64>, act: VisAct) {
        use words::Export as E;
        match act {
            VisAct::SelectTab(i) => {
                if i < self.tabs.len() {
                    self.active_tab = i;
                    self.selected_column = None;
                    self.shell6.visuals_page.design = None;
                }
            }
            VisAct::CloseTab(i) => self.close_tab_by_user(i),
            VisAct::Rename(id) => {
                if let Some(i) = self.tab_position(id) {
                    self.active_tab = i;
                }
                self.start_tab_rename(id);
            }
            VisAct::Reopen(id) => self.chart_tab_reopen(id),
            VisAct::NewVisual => self.new_visual(),
            VisAct::NewPythonChart => self.open_python_chart_editor(None),
            VisAct::EditPython => {
                if active.is_some_and(|id| self.visual_spec(id).is_some_and(|s| s.python.is_some())) {
                    self.open_python_chart_editor(active);
                }
            }
            VisAct::ToggleClickDrill => self.shell6.visuals_page.click_drill = !self.shell6.visuals_page.click_drill,
            VisAct::PopOut => {
                if let Some(id) = active.filter(|id| !self.shell6.visuals_page.popped.contains(id)) {
                    self.shell6.visuals_page.popped.push(id);
                }
            }
            VisAct::ToggleTable => {
                if let Some(info) = active.and_then(|id| self.chart_tabs.get_mut(&id)) {
                    info.show_table = !info.show_table;
                }
            }
            VisAct::Inspector(a) => {
                if let Some(id) = active {
                    self.apply_visual_inspector_act(ctx, id, a);
                }
            }
            act => {
                let Some(id) = active else { return };
                match act {
                    VisAct::DrillUp => self.visual_edit(id, "Drill up", |s| Ok(vis::drill_up(s))),
                    VisAct::NextLevel => self.visual_edit(id, "Next level", vis::next_level),
                    VisAct::Expand => self.visual_edit(id, "Expand all", vis::toggle_expand),
                    VisAct::Sort => self.visual_edit(id, "Sort the bars", |s| {
                        vis::toggle_sort(s);
                        Ok(true)
                    }),
                    VisAct::Top(n) => self.visual_edit(id, format!("Show {}", vis::TOP_CHOICES.iter().find(|(k, _)| *k == n).map(|(_, l)| *l).unwrap_or("All Items")), |s| {
                        vis::set_top(s, n);
                        Ok(true)
                    }),
                    VisAct::Chart(a) => self.chart_tab_chart_action(id, a),
                    VisAct::CopyJson => match self.visual_spec(id).map(|s| serde_json::to_string_pretty(&s)) {
                        Some(Ok(text)) => {
                            ctx.copy_text(text);
                            self.status_message = words::COPIED.to_string();
                        }
                        Some(Err(e)) => self.status_message = format!("The visual could not be written as JSON: {e}"),
                        None => {}
                    },
                    VisAct::ToDashboard | VisAct::ToReport => self.send_tab(id, act == VisAct::ToDashboard),
                    VisAct::ToSlides => self.send_tab_to_slides(id),
                    VisAct::Export(E::Book) => self.run_command(ctx, CommandId::ChartBook),
                    VisAct::Export(E::Pptx) => self.run_command(ctx, CommandId::ExportTabPptx),
                    VisAct::Export(E::Png) => self.visual_export_png(id),
                    VisAct::Export(e) => {
                        if self.visual_into_studio(id) {
                            if e == E::Html {
                                self.chart_export_html();
                            } else {
                                self.chart_export_xlsx();
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// The studio's chart becomes the visual's (its numbers and settings), so the studio's exports write the visual.
    fn visual_into_studio(&mut self, id: u64) -> bool {
        let Some(info) = self.chart_tabs.get(&id) else { return false };
        if info.next_spec.is_some() || info.pending_sig.is_some() {
            self.status_message = "The visual is still being worked out. Wait for it to finish, then try again.".to_string();
            return false;
        }
        let data = info.data.clone();
        let source = info.source_tab;
        self.chart.spec = data.spec.clone();
        self.chart.data = Some(data);
        // the studio's exports first attach the active tab: the visual's own tab, so its chart is kept (v6 Q3: Export > HTML
        // used to find a chart of the data tab and refuse)
        self.chart.tab_id = self.tabs.get(self.active_tab).map(|t| t.id).or(source);
        self.chart.busy = false;
        self.chart.error = None;
        true
    }

    /// Every chart tab's unit after the app's Units changed (v6 Q3: charts kept the unit they were worked out with).
    pub(crate) fn refresh_chart_scales(&mut self) {
        let ids: Vec<u64> = self.chart_tabs.keys().copied().collect();
        for id in ids {
            let Some(info) = self.chart_tabs.get(&id) else { continue };
            let src = info.source_tab.and_then(|s| self.tabs.iter().find(|t| t.id == s));
            let scale = self.chart_scale_of(&info.data.spec, src);
            if let Some(info) = self.chart_tabs.get_mut(&id) {
                info.divisor = scale.map(|s| s.divisor).unwrap_or(1.0);
                info.unit = scale.as_ref().map(crate::ui::chart::scale_word).unwrap_or_default();
            }
        }
    }

    /// "+ New Visual": a blank column chart of the open table, as a chart tab linked to that table.
    pub(crate) fn new_visual(&mut self) {
        if self.shell6.mode.is_read_only() {
            self.status_message = words::READ_ONLY.to_string();
            return;
        }
        let Some(idx) = self.table_to_start_from() else {
            self.status_message = words::NEED_TABLE.to_string();
            return;
        };
        // blank (U2, the owner's choice): the fields go in from the inspector. Its data labels are on for every bar and point (the
        // prototype's `dataLabels: true`); the ones with no room are left out and counted
        let mut spec = ChartSpec { by_value: true, ..Default::default() };
        spec.labels.mode = micro_parquet::charts::spec::LabelMode::All;
        let title = format!("Visual {}", self.chart_tabs.len() + 1);
        match self.visual_create(idx, title.clone(), spec) {
            Ok(_) => {
                self.shell6.visuals_page.design = None;
                self.apply(crate::ui::change::Change::no_undo(micro_parquet::shell6::Panel6::Visuals, format!("New visual '{title}'")));
                self.status_message = format!("Added '{title}': drag fields onto its axes on the right.");
            }
            Err(e) => self.status_message = e,
        }
    }

    /// Makes the chart tab `title` that draws `spec` from table tab `src_idx` (the chart is worked out, then the tab opens).
    /// Used by "+ New Visual" and by the step log editor's `Visual.Add`.
    pub(crate) fn visual_create(&mut self, src_idx: usize, title: String, mut spec: ChartSpec) -> Result<u64, String> {
        // v6 Q3: every visual is drawn as the prototype draws it (Executive Clean until another preset is picked)
        if spec.style.is_none() && spec.python.is_none() {
            spec.style = Some(micro_parquet::charts::spec::StylePreset::default());
        }
        let Some(tab) = self.tabs.get(src_idx) else { return Err("The visual's table is not open.".to_string()) };
        let exec = tab.exec_steps.min(tab.steps.len());
        let (source, steps, src_id) = (tab.source.clone(), tab.steps[..exec].to_vec(), tab.id);
        let sig = micro_parquet::tab_jobs::source_signature(&source, &steps);
        let (data, chart_src) = micro_parquet::project::chart_tab_source(&source, &steps, &spec, &self.paths.temp_dir).map_err(|e| format!("The visual could not be drawn: {e:#}"))?;
        let scale = self.chart_scale(&data.spec);
        let info = crate::ui::chart::ChartTabInfo::linked(data.clone(), scale.map(|s| s.divisor).unwrap_or(1.0), self.global_decimals, scale.as_ref().map(crate::ui::chart::scale_word).unwrap_or_default(), Some(src_id), sig);
        let formats = self.chart_data_formats(&data);
        let id = self.create_tab_from_source_with(title, chart_src, Vec::new(), formats, None);
        self.chart_tabs.insert(id, info);
        self.project.dirty = true;
        Ok(id)
    }

    /// The pop-out windows of the visuals (native windows, one for each; closing one brings its visual back to the page).
    pub(crate) fn render_visual_popout(&mut self, ctx: &egui::Context) {
        for id in self.visual_popout_ids() {
            self.visual_popout_window(ctx, id);
        }
    }

    /// The visuals in windows of their own; a deleted one goes out of the list.
    pub(crate) fn visual_popout_ids(&mut self) -> Vec<u64> {
        self.shell6.visuals_page.popped.retain(|id| self.chart_tabs.contains_key(id));
        self.shell6.visuals_page.popped.clone()
    }

    fn visual_popout_window(&mut self, ctx: &egui::Context, id: u64) {
        let title = self.tabs.iter().find(|t| t.id == id).map(|t| t.title.clone()).unwrap_or_default();
        let builder = egui::ViewportBuilder::default()
            .with_title(format!("{} \u{2014} {}", micro_parquet::edition::APP_NAME, title))
            .with_inner_size(theme::VIS_POPOUT_SIZE)
            .with_min_inner_size(theme::VIS_POPOUT_MIN)
            .with_resizable(true);
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(("visual_popout", id)), builder, |ui, class| {
            if class == egui::ViewportClass::EmbeddedWindow || ui.input(|i| i.viewport().close_requested()) {
                self.shell6.visuals_page.popped.retain(|x| *x != id);
                return;
            }
            self.visual_popout_ui(ui, id);
        });
    }

    /// What fills the visual's own window (tests draw it in a window of its size).
    pub(crate) fn visual_popout_ui(&mut self, ui: &mut egui::Ui, id: u64) {
        let m = colours(self.dark_mode);
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(m.c.surface).inner_margin(theme::VIS_CARD_PAD)).show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            if let Some(a) = self.draw_visual_chart(ui, rect, id) {
                self.chart_tab_chart_action(id, a);
            }
        });
    }
}

/// A `pv-btn-xs` that is on (accent-soft fill and an accent border) or off.
fn toggle_button(ui: &mut egui::Ui, rect: egui::Rect, label: &str, on: bool, off: Option<&str>, m: &Mc) -> egui::Response {
    if !on || off.is_some() {
        return button(ui, rect, label, Look::Plain, true, off, m);
    }
    let c = &m.c;
    let resp = ui.interact(rect, ui.scope_id().with(("vis_toggle", label)), egui::Sense::click());
    ui.painter().rect(rect, egui::epaint::CornerRadiusF32::same(theme::XS_BTN_RADIUS), c.accent_soft, theme::line(c.accent), egui::StrokeKind::Middle);
    let g = galley(ui, label, theme::XS_BTN_TEXT, theme::family_medium(), c.text, None);
    ui.painter().galley(rect.center() - g.size() * 0.5, g, c.text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A native-looking `select`: the box with its text and arrow, and the list under it. Returns the value picked this frame.
#[allow(clippy::too_many_arguments)]
pub(crate) fn select<T: Clone + PartialEq>(ui: &mut egui::Ui, id: &str, rect: egui::Rect, shown: &str, items: &[(T, String)], current: &T, size: f32, pad: egui::Vec2, off: Option<&str>, m: &Mc) -> Option<T> {
    let c = &m.c;
    let resp = ui.interact(rect, ui.scope_id().with(("vis_select", id)), if off.is_none() { egui::Sense::click() } else { egui::Sense::hover() });
    let open = egui::Popup::is_id_open(ui, ui.scope_id().with(("vis_select_list", id)));
    ui.painter().rect(rect, egui::epaint::CornerRadiusF32::same(theme::VIS_SELECT_RADIUS), c.surface, theme::line(if open { c.accent } else { c.border }), egui::StrokeKind::Middle);
    let ink = if off.is_none() { c.text } else { c.muted };
    let g = galley(ui, shown, size, egui::FontFamily::Proportional, ink, Some(rect.width() - 2.0 * pad.x - theme::VIS_SELECT_ARROW_W));
    ui.painter().galley(egui::pos2(rect.left() + pad.x + 1.0, rect.center().y - g.size().y * 0.5), g, ink);
    ui.painter().text(egui::pos2(rect.right() - pad.x, rect.center().y), egui::Align2::RIGHT_CENTER, theme::ph::CARET_DOWN, egui::FontId::proportional(size), ink);
    if let Some(why) = off {
        resp.on_hover_text(why);
        return None;
    }
    let list = ui.scope_id().with(("vis_select_list", id));
    super::model::select_popup(ui, &resp, list, items, current)
}
