//! v6 V3: the KPIs page, as the prototype draws it (`renderKpiStudio`): the 42 px toolbar ("KPI cards", the count, "+ KPI from a column…",
//! "+ New KPI card", Send to Dashboard, Send to Report), the grid of cards (title, band dot, number, change, sparkline) on the canvas, and
//! (Author mode) the 300 px inspector (`kpis_inspector`).
//!
//! A card is a KPI item of the project's dashboard, so it is the same card on the Dashboard page and in exports. Its number, change,
//! sparkline and band are worked out by the engine (`kpi::compute_kpi` on the worker, `kpi::view` for the words); this file only lays
//! out and asks. Every edit goes through the dashboard's one change path (`settle_dashboard_edit`).

use super::kpis_inspector::{self as insp, EditCtx, KpiEdit};
use super::kpis_quick::QuickKpiDialog;
use super::model::{button, button_size, colours, galley, Look, Mc};
use crate::ui::dashboard::scope_of;
use crate::ui::prelude::*;
use micro_parquet::dashboard::{DashItem, DashItemKind, DashPage, ItemData, ItemRequest};
#[cfg(test)]
use micro_parquet::dashboard::Dashboard;
use micro_parquet::kpi::*;
use micro_parquet::shell6::Panel6;
use micro_parquet::tab_jobs::{dash_item_job, source_signature};

/// The wording of the page, in one place (the prototype's words).
pub mod words {
    pub const TITLE: &str = "KPI cards";
    pub const FROM_COLUMN: &str = "+ KPI from a column\u{2026}";
    pub const NEW_CARD: &str = "+ New KPI card";
    pub const TO_DASHBOARD: &str = "Send to Dashboard";
    pub const TO_REPORT: &str = "Send to Report";
    pub const ON_DASHBOARD: &str = "The KPI cards are on the dashboard.";
    pub const COUNT_TAIL: &str = "every value worked out on all rows by the data engine";
    pub const VS_LAST_MONTH: &str = "vs last month";
    pub const VS_LAST_YEAR: &str = "vs same period last year";
    pub const NO_CARDS: &str = "No KPI cards yet. Press + KPI from a column\u{2026} to make one from any open table, or + New KPI card to make one from a measure.";
    pub const NEW_TITLE: &str = "New KPI card";
    /// The titles a card has before its owner gives it one (here and from the dashboard's "+ KPI Metric Card").
    pub const NEW_TITLES: [&str; 2] = [NEW_TITLE, crate::ui::v6::dashboard::words::NEW_KPI];
    pub const READ_ONLY: &str = "Viewer mode is read-only. Switch to Author mode to change a card.";
    pub const NEED_TABLE: &str = "Open a table first: a card is worked out on one.";
    pub const WORKING: &str = "\u{2026}";
    pub const STRIP_NAMES: &str = "These cards are not on a named measure, so the report's KPI strip can't hold them:";
    pub const STRIP_NONE: &str = "None of the cards is a named measure, so there is nothing to put in a KPI strip. Make a measure on the Measures page first.";
}

/// One KPI card the page lists.
#[derive(Clone, Debug, PartialEq)]
pub struct KpiEntry {
    pub page: usize,
    pub page_title: String,
    pub item_id: String,
    pub title: String,
}

/// The KPI cards of `dash`, page by page (the tests' view of the dashboard's cards).
#[cfg(test)]
pub fn kpi_entries(dash: &Dashboard) -> Vec<KpiEntry> {
    let mut v = Vec::new();
    for (pi, page) in dash.pages.iter().enumerate() {
        for item in &page.items {
            if let DashItemKind::Kpi(spec) = &item.kind {
                v.push(KpiEntry { page: pi, page_title: page.title.clone(), item_id: item.id.clone(), title: card_title(item, spec) });
            }
        }
    }
    v
}

fn card_title(item: &DashItem, spec: &KpiSpec) -> String {
    item.title_override.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| spec.title.clone())
}

/// A card as the page draws it: its settings and what the engine made of its number.
#[derive(Clone, Debug)]
pub struct KpiCard {
    pub id: String,
    pub page: usize,
    pub title: String,
    pub spec: KpiSpec,
    pub value: Option<KpiValue>,
    pub kv: KpiView,
    /// "vs last month", "vs same period last year" or "".
    pub compare_words: &'static str,
    /// The band colour of the dot and the change line; none for a card without a target or limits.
    pub band: Option<ThresholdColour>,
    /// The name of the measure the card shows, when it shows one.
    pub measure_name: Option<String>,
    /// What a card made from a column shows ("Sum of Balance").
    pub source_text: String,
    pub band_text: String,
}

/// What the page's buttons ask for, applied after drawing.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum KpiAct {
    Select(String),
    Edit(String, KpiEdit),
    PickMeasure(String, String),
    NewCard,
    FromColumn,
    ToDashboard,
    ToReport,
    ToSlides,
}

/// What the page keeps between frames.
#[derive(Debug, Default)]
pub struct KpisPageUi {
    pub selected: Option<String>,
    pub rects: Vec<(String, egui::Rect)>,
    pub inspector: insp::KpisInspectorUi,
    pub quick: Option<QuickKpiDialog>,
    /// What the last tick read (so an idle frame asks nothing).
    pub last_fp: Option<u64>,
    /// Why the last button could not do its work.
    pub notice: String,
}

pub fn band_colour(c: ThresholdColour) -> egui::Color32 {
    match c {
        ThresholdColour::Green => theme::KPIS_GREEN,
        ThresholdColour::Amber => theme::KPIS_AMBER,
        ThresholdColour::Red => theme::KPIS_RED,
    }
}

/// The sparkline's points in a box of the prototype's 100 : 30 shape (x 0..100, y 3..27, a high number high up); a period with no number
/// breaks the line. Returns the runs of points.
pub fn spark_runs(values: &[Option<f64>]) -> Vec<Vec<(f32, f32)>> {
    let present: Vec<f64> = values.iter().flatten().copied().collect();
    let (lo, hi) = present.iter().fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
    let (top, bottom) = (theme::KPIS_SPARK_TOP, theme::KPIS_SPARK_BOTTOM);
    let n = values.len().max(2) - 1;
    let mut runs: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut cur: Vec<(f32, f32)> = Vec::new();
    for (i, v) in values.iter().enumerate() {
        match v {
            Some(v) => {
                let t = if hi > lo { ((v - lo) / (hi - lo)) as f32 } else { 0.5 };
                cur.push((theme::KPIS_SPARK_VIEW.x * i as f32 / n as f32, bottom - (bottom - top) * t));
            }
            None => runs.push(std::mem::take(&mut cur)),
        }
    }
    runs.push(cur);
    runs.retain(|r| !r.is_empty());
    runs
}

impl MicroParquetApp {
    /// Opens the Dashboard page; with `card`, on that card's page with the card selected.
    pub(crate) fn open_kpi_on_dashboard(&mut self, card: Option<&KpiEntry>) {
        self.activate_panel6(Panel6::DashboardStudio);
        if let Some(c) = card {
            self.dashboard_ui.page = c.page;
            self.dashboard_ui.selected = Some(c.item_id.clone());
        }
    }

    /// Asks the worker for the number of every KPI card of every page (the Dashboard page does it for the page it shows), when what a
    /// card reads has changed.
    fn kpi_tick(&mut self) {
        use std::hash::{Hash, Hasher};
        let Some(dash) = self.project.dashboard.clone() else { return };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for p in &dash.pages {
            format!("{:?}{:?}{:?}", p.items, p.filters, p.state).hash(&mut h);
        }
        format!("{:?}{:?}{:?}", self.project.model.measures, self.project.model.formula_measures, self.project.model.as_of).hash(&mut h);
        format!("{:?}", self.project.model.what_if.scope()).hash(&mut h);
        self.project.keys.len().hash(&mut h);
        for t in &self.tabs {
            t.id.hash(&mut h);
            t.exec_steps.hash(&mut h);
            let n = t.exec_steps.min(t.steps.len());
            format!("{:?}{:?}", t.source, &t.steps[..n]).hash(&mut h);
        }
        let fp = h.finish();
        if self.shell6.kpis_page.last_fp == Some(fp) {
            return;
        }
        self.shell6.kpis_page.last_fp = Some(fp);
        for page in &dash.pages {
            for item in page.items.iter().filter(|i| matches!(i.kind, DashItemKind::Kpi(_))) {
                let view = self.dashboard_ui.items.entry(item.id.clone()).or_default().clone();
                let Ok(res) = self.dash_resolve(item) else { continue };
                let (picks, _) = self.dash_picks_for(page, res.data_tab.as_deref(), &item.id);
                let drill: Vec<String> = page.state.drill_of(&item.id).to_vec();
                let sig = self.dash_item_sig(&res, &picks, &drill);
                if view.sig == sig || view.pending.as_deref() == Some(sig.as_str()) {
                    continue;
                }
                let req = ItemRequest { item_id: item.id.clone(), source: res.source, picks, drill, temp_dir: self.paths.temp_dir.clone() };
                if let Some(v) = self.dashboard_ui.items.get_mut(&item.id) {
                    v.pending = Some(sig.clone());
                    v.scale = res.scale;
                }
                let scope = scope_of(&item.id);
                self.dashboard_ui.scopes.insert(scope, item.id.clone());
                self.jobs.submit(JobKey::tab(JobKind::DashItem, scope), "Calculating the dashboard item", false, move |ctx| dash_item_job(req, sig, ctx));
            }
        }
        let _ = source_signature;
    }

    /// The names of the measures a card can show: the model's and the formula measures'.
    pub(crate) fn kpi_measure_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.project.model.measures.iter().map(|m| m.name().to_string()).collect();
        for f in &self.project.model.formula_measures {
            if !v.contains(&f.name) {
                v.push(f.name.clone());
            }
        }
        v
    }

    /// Every KPI card of the dashboard with what the engine made of it.
    pub(crate) fn kpi_cards(&self) -> Vec<KpiCard> {
        let Some(dash) = &self.project.dashboard else { return Vec::new() };
        let mut out = Vec::new();
        for (pi, page) in dash.pages.iter().enumerate() {
            for item in &page.items {
                let DashItemKind::Kpi(spec) = &item.kind else { continue };
                let item_view = self.dashboard_ui.items.get(&item.id);
                let value = match item_view.and_then(|v| v.data.as_ref()) {
                    Some(ItemData::Kpi(k)) => Some((**k).clone()),
                    _ => None,
                };
                let problem = match (item_view.and_then(|v| v.data.as_ref()), self.dash_resolve(item)) {
                    (_, Err(e)) => Some(e),
                    (Some(ItemData::Problem(m)), _) => Some(m.clone()),
                    (_, Ok(_)) => item_view.and_then(|v| v.error.clone()),
                };
                let shown = value.clone().unwrap_or_default();
                let mut kv = view(spec, &shown, dash.default_kpi_unit);
                if value.is_none() {
                    match &problem {
                        Some(p) => kv.reason = Some(p.clone()),
                        None => kv.value_text = words::WORKING.to_string(),
                    }
                }
                let measure_name = match &spec.source {
                    KpiSource::Measure(n) if !n.is_empty() => Some(n.clone()),
                    KpiSource::Value { value, .. } if value.agg == PivotAgg::Formula => Some(value.field.clone()),
                    _ => None,
                };
                let source_text = match &spec.source {
                    KpiSource::Value { value, .. } if value.agg != PivotAgg::Formula => format!("{} of {}", quick_label(&value.clone()), value.field),
                    _ => String::new(),
                };
                let compare_words = match spec.compare {
                    KpiCompare::PriorPeriod => words::VS_LAST_MONTH,
                    KpiCompare::Sply => words::VS_LAST_YEAR,
                    KpiCompare::None => "",
                };
                out.push(KpiCard {
                    id: item.id.clone(),
                    page: pi,
                    title: card_title(item, spec),
                    band_text: insp::band_text(spec, &shown, dash.default_kpi_unit),
                    band: kv.threshold,
                    spec: spec.clone(),
                    value,
                    kv,
                    compare_words,
                    measure_name,
                    source_text,
                });
            }
        }
        out
    }

    /// The page.
    pub(crate) fn render_kpis_page(&mut self, ui: &mut egui::Ui) {
        let m = colours(self.dark_mode);
        self.kpi_tick();
        let cards = self.kpi_cards();
        let measures = self.kpi_measure_names();
        let read_only = self.shell6.mode.is_read_only();
        if !self.shell6.kpis_page.selected.as_ref().is_some_and(|s| cards.iter().any(|c| c.id == *s)) {
            self.shell6.kpis_page.selected = cards.first().map(|c| c.id.clone());
        }
        let mg = theme::MARGIN_CENTRAL;
        let full = egui::Rect::from_min_max(ui.max_rect().min - egui::vec2(mg.left, mg.top), ui.max_rect().max + egui::vec2(mg.right, mg.bottom));
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::top_down(egui::Align::Min)));
        page.set_clip_rect(full.intersect(ui.clip_rect().expand2(egui::vec2(mg.left, mg.top))));
        let ui = &mut page;
        ui.painter().rect_filled(full, 0.0, m.canvas);
        self.shell6.kpis_page.rects.clear();
        let mut acts: Vec<KpiAct> = Vec::new();

        let bar = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), theme::KPIS_BAR_H));
        self.kpi_toolbar(ui, bar, &m, cards.len(), read_only, &mut acts);

        let body = egui::Rect::from_min_max(egui::pos2(full.left(), bar.bottom()), full.max);
        let selected = self.shell6.kpis_page.selected.clone();
        let cur = cards.iter().find(|c| Some(&c.id) == selected.as_ref()).cloned();
        let show_inspector = !read_only && cur.is_some();
        let side_w = if show_inspector { theme::KPIS_INSP_W.min(body.width() * 0.5) } else { 0.0 };
        let canvas = egui::Rect::from_min_max(body.min, egui::pos2(body.right() - side_w, body.bottom()));
        self.kpi_canvas(ui, canvas, &m, &cards, selected.as_deref(), !read_only, &mut acts);
        if let (true, Some(card)) = (show_inspector, &cur) {
            let side = egui::Rect::from_min_max(egui::pos2(body.right() - side_w, body.top()), body.max);
            self.kpi_inspector(ui, side, &m, card, &measures, &mut acts);
        }
        let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
        let ctx = ui.ctx().clone();
        self.render_quick_kpi_dialog(&ctx, &m);
        for a in acts {
            self.apply_kpi_act(a, &cards, busy);
        }
        self.ws.hint_rects = self.shell6.kpis_page.rects.clone();
    }

    fn kpi_toolbar(&mut self, ui: &mut egui::Ui, bar: egui::Rect, m: &Mc, count: usize, read_only: bool, acts: &mut Vec<KpiAct>) {
        let c = &m.c;
        ui.painter().rect_filled(bar, 0.0, c.surface);
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, theme::line(c.border));
        let cy = bar.center().y;
        let mut x = bar.left() + theme::KPIS_BAR_PAD_X;
        let g = galley(ui, words::TITLE, theme::KPIS_BAR_TEXT, theme::family_semibold(), c.text, None);
        let w = g.size().x;
        ui.painter().galley(egui::pos2(x, cy - g.size().y / 2.0), g, c.text);
        x += w + theme::KPIS_BAR_GAP;
        let tail = format!("{} card{} \u{b7} {}", count, if count == 1 { "" } else { "s" }, words::COUNT_TAIL);
        let g = galley(ui, &tail, theme::KPIS_BAR_TEXT, egui::FontFamily::Proportional, c.muted, Some((bar.width() - x - 2.0 * theme::KPIS_BAR_PAD_X).max(1.0)));
        ui.painter().galley(egui::pos2(x, cy - g.size().y / 2.0), g, c.muted);
        // the buttons, from the right
        let mut buttons: Vec<(&str, Look, KpiAct, bool)> = vec![(words::TO_DASHBOARD, Look::Plain, KpiAct::ToDashboard, false), (words::TO_REPORT, Look::Plain, KpiAct::ToReport, false)];
        if !read_only {
            buttons.insert(0, (super::slides::words::SEND, Look::Plain, KpiAct::ToSlides, false));
            buttons.insert(0, (words::NEW_CARD, Look::Primary, KpiAct::NewCard, true));
            buttons.insert(0, (words::FROM_COLUMN, Look::Plain, KpiAct::FromColumn, true));
        }
        let mut right = bar.right() - theme::KPIS_BAR_PAD_X;
        let mut placed: Vec<(egui::Rect, &str, Look, KpiAct)> = Vec::new();
        for (label, look, act, _) in buttons.into_iter().rev() {
            let sz = button_size(ui, label, true);
            let r = egui::Rect::from_min_size(egui::pos2(right - sz.x, cy - sz.y / 2.0), sz);
            right = r.left() - theme::KPIS_BAR_BTN_GAP;
            placed.push((r, label, look, act));
        }
        for (r, label, look, act) in placed {
            self.shell6.kpis_page.rects.push((label.to_string(), r));
            if button(ui, r, label, look, true, None, m).clicked() {
                acts.push(act);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn kpi_canvas(&mut self, ui: &mut egui::Ui, canvas: egui::Rect, m: &Mc, cards: &[KpiCard], selected: Option<&str>, author: bool, acts: &mut Vec<KpiAct>) {
        let c = &m.c;
        let pad = theme::KPIS_CANVAS_PAD;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(canvas).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(canvas.intersect(ui.clip_rect()));
        if cards.is_empty() {
            let g = super::kpis_inspector::galley_wrapped(ui, words::NO_CARDS, theme::KPIS_BAR_TEXT, c.muted, (canvas.width() - 2.0 * pad).max(1.0));
            let pos = egui::pos2(canvas.left() + pad, canvas.top() + pad);
            ui.painter().galley(pos, g, c.muted);
            return;
        }
        let grid_w = (canvas.width() - 2.0 * pad).min(theme::KPIS_GRID_MAX_W).max(1.0);
        let cols = theme::KPIS_GRID_COLS;
        let gap = theme::KPIS_GRID_GAP;
        let card_w = (grid_w - gap * (cols as f32 - 1.0)) / cols as f32;
        let inner_w = card_w - 2.0 - 2.0 * theme::KPIS_CARD_PAD;
        let heights: Vec<f32> = cards.iter().map(|k| card_height(ui, k, inner_w)).collect();
        let rows: Vec<f32> = heights.chunks(cols).map(|r| r.iter().cloned().fold(0.0, f32::max)).collect();
        let content_h = rows.iter().sum::<f32>() + gap * (rows.len() as f32 - 1.0).max(0.0) + 2.0 * pad;
        egui::ScrollArea::vertical().id_salt("kpis_canvas").auto_shrink([false, false]).show(&mut child, |ui| {
            let (area, _) = ui.allocate_exact_size(egui::vec2(canvas.width(), content_h.max(canvas.height())), egui::Sense::hover());
            let x0 = area.left() + (canvas.width() - grid_w) / 2.0;
            let mut y = area.top() + pad;
            for (ri, row) in cards.chunks(cols).enumerate() {
                for (ci, k) in row.iter().enumerate() {
                    let r = egui::Rect::from_min_size(egui::pos2(x0 + ci as f32 * (card_w + gap), y), egui::vec2(card_w, rows[ri]));
                    let resp = ui.interact(r, egui::Id::unique(("kpis_card", &k.id)), egui::Sense::click());
                    let is_sel = author && selected == Some(k.id.as_str());
                    paint_card(ui, r, k, is_sel, m);
                    self.shell6.kpis_page.rects.push((format!("KPI {}", k.title), r));
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        acts.push(KpiAct::Select(k.id.clone()));
                    }
                }
                y += rows[ri] + gap;
            }
        });
    }

    /// For tests: one change of the inspector, as a frame with no pointer down applies it.
    #[cfg(test)]
    pub(crate) fn kpi_edit_for_test(&mut self, id: &str, edit: KpiEdit) {
        let cards = self.kpi_cards();
        self.kpi_edit(id, edit, &cards, false);
    }

    #[cfg(test)]
    pub(crate) fn kpis_to_report_for_test(&mut self, cards: &[KpiCard]) -> Result<String, String> {
        self.kpis_to_report(cards)
    }

    fn apply_kpi_act(&mut self, a: KpiAct, cards: &[KpiCard], busy: bool) {
        self.shell6.kpis_page.notice.clear();
        match a {
            KpiAct::Select(id) => {
                self.shell6.kpis_page.selected = Some(id);
                self.shell6.kpis_page.inspector.notice.clear();
            }
            KpiAct::Edit(id, edit) => self.kpi_edit(&id, edit, cards, busy),
            KpiAct::PickMeasure(id, name) => match self.kpi_source_of_measure(&name) {
                Ok(edit) => self.kpi_edit(&id, edit, cards, busy),
                Err(e) => self.shell6.kpis_page.inspector.notice = e,
            },
            KpiAct::NewCard => {
                let spec = KpiSpec { title: words::NEW_TITLE.to_string(), compare: KpiCompare::PriorPeriod, sparkline: true, ..Default::default() };
                if let Err(e) = self.kpi_add_card(spec) {
                    self.status_message = e;
                }
            }
            KpiAct::FromColumn => self.open_quick_kpi(),
            KpiAct::ToDashboard => {
                let entry = cards.iter().find(|c| Some(&c.id) == self.shell6.kpis_page.selected.as_ref()).map(|c| KpiEntry { page: c.page, page_title: String::new(), item_id: c.id.clone(), title: c.title.clone() });
                self.open_kpi_on_dashboard(entry.as_ref());
                self.status_message = match entry {
                    Some(e) => format!("'{}' is on the dashboard.", e.title),
                    None => words::ON_DASHBOARD.to_string(),
                };
            }
            KpiAct::ToReport => match self.kpis_to_report(cards) {
                Ok(msg) => self.status_message = msg,
                Err(e) => self.status_message = e,
            },
            // the selected card (the page always has one selected), with the title it has here
            KpiAct::ToSlides => match cards.iter().find(|c| Some(&c.id) == self.shell6.kpis_page.selected.as_ref()) {
                Some(c) => self.send_to_slides(DashItemKind::Kpi(KpiSpec { title: c.title.clone(), ..c.spec.clone() }), &c.title),
                None => self.status_message = super::slides::words::NO_CARDS.to_string(),
            },
        }
    }

    /// The source a card shows when it is switched to the measure `name`.
    fn kpi_source_of_measure(&mut self, name: &str) -> Result<KpiEdit, String> {
        if let Some(rec) = self.project.model.formula_measures.iter().find(|f| f.name == name).cloned() {
            let Some(tab_id) = self.tabs.get(self.measure_tab_for(name, None).0).map(|t| t.id) else {
                return Err(words::NEED_TABLE.to_string());
            };
            let key = self.model_ensure_key(tab_id);
            let spec = micro_parquet::formula_measures::kpi_card_for(name, &key, &rec.meta).map_err(|e| format!("{e:#}"))?;
            let unit = (spec.unit == KpiUnit::AsIs).then_some(KpiUnit::AsIs);
            return Ok(KpiEdit::Source(spec.source, spec.table_stat, spec.closing_on, unit));
        }
        Ok(KpiEdit::Source(KpiSource::Measure(name.to_string()), None, None, None))
    }

    /// One change of the inspector on card `id`, through the dashboard's one change path.
    fn kpi_edit(&mut self, id: &str, edit: KpiEdit, cards: &[KpiCard], busy: bool) {
        let Some(before) = self.project.dashboard.clone() else { return };
        let mut after = before.clone();
        let Some(item) = after.pages.iter_mut().flat_map(|p| p.items.iter_mut()).find(|i| i.id == id) else { return };
        let DashItemKind::Kpi(spec) = &mut item.kind else { return };
        let card = cards.iter().find(|c| c.id == id);
        let band = card.and_then(|c| c.measure_name.as_ref()).and_then(|n| self.project.model.formula_measures.iter().find(|f| f.name == *n)).and_then(|f| f.meta.target_band);
        let ctx = EditCtx { measure_band: band, is_ratio: card.and_then(|c| c.value.as_ref()).is_some_and(|v| v.is_ratio), default_unit: before.default_kpi_unit };
        if let Err(e) = insp::apply_edit(spec, &edit, &ctx) {
            self.shell6.kpis_page.inspector.notice = e;
            return;
        }
        // a card still called "New KPI card" takes the name of the measure picked for it
        if let (KpiEdit::Source(source, ..), true) = (&edit, words::NEW_TITLES.contains(&spec.title.as_str())) {
            match source {
                KpiSource::Measure(name) => spec.title = name.replace('_', " "),
                KpiSource::Value { value, .. } if !value.field.is_empty() => spec.title = value.field.replace('_', " "),
                KpiSource::Value { .. } => {}
            }
        }
        if let KpiEdit::Title(t) = &edit {
            if item.title_override.is_some() {
                item.title_override = Some(t.clone());
            }
        }
        if self.settle_dashboard_edit(before, after, busy) {
            self.project.dirty = true;
        } else {
            self.shell6.kpis_page.inspector.notice = insp::words::READ_ONLY.to_string();
        }
    }

    /// Puts a new card on the dashboard's open page (the dashboard and the project are made when there are none yet) and selects it.
    pub(crate) fn kpi_add_card(&mut self, spec: KpiSpec) -> Result<String, String> {
        if self.shell6.mode.is_read_only() {
            return Err(words::READ_ONLY.to_string());
        }
        self.project.active = true;
        let before = self.project.dashboard.clone().unwrap_or_default();
        let mut dash = before.clone();
        if dash.pages.is_empty() {
            dash.pages.push(DashPage { id: "p1".into(), title: "Page 1".into(), layout: micro_parquet::dashboard::PageLayout::Columns, ..Default::default() });
        }
        if dash.id.is_empty() {
            dash.id = "d1".into();
            dash.title = "Dashboard".into();
        }
        let pi = self.dashboard_ui.page.min(dash.pages.len() - 1);
        self.dashboard_ui.notice.clear();
        self.dashboard_ui.selected = None;
        self.dash_add_item(&mut dash, pi, DashItemKind::Kpi(spec));
        let Some(id) = self.dashboard_ui.selected.clone() else { return Err(self.dashboard_ui.notice.clone()) };
        if !self.settle_dashboard_edit(before, dash, false) {
            return Err(self.dashboard_ui.notice.clone());
        }
        self.project.dirty = true;
        self.shell6.kpis_page.selected = Some(id.clone());
        Ok(id)
    }

    /// "Send to Report": a KPI strip of the cards that show a named measure, added to the report after the selected block.
    fn kpis_to_report(&mut self, cards: &[KpiCard]) -> Result<String, String> {
        // the prototype sends the selected cards: the selected one when there is one, else all of them
        let picked: Vec<KpiCard> = cards.iter().filter(|c| Some(&c.id) == self.shell6.kpis_page.selected.as_ref()).cloned().collect();
        let cards: &[KpiCard] = if picked.is_empty() { cards } else { &picked };
        let names: Vec<String> = cards.iter().filter_map(|c| c.measure_name.clone()).fold(Vec::new(), |mut v, n| {
            if !v.contains(&n) {
                v.push(n);
            }
            v
        });
        if names.is_empty() {
            return Err(words::STRIP_NONE.to_string());
        }
        let skipped: Vec<String> = cards.iter().filter(|c| c.measure_name.is_none()).map(|c| c.title.clone()).collect();
        let pre = self.shell6.capture_undo_snapshot();
        let sel = self.shell6.report_selected.clone();
        let id = self.shell6.report.add(micro_parquet::report_studio::DesignBlockKind::KpiStrip { measures: names.clone() }, sel.as_deref());
        if !self.shell6.settle_report_edit(pre, false) {
            return Err(self.shell6.report_status.clone().unwrap_or_default());
        }
        self.shell6.report_selected = Some(id);
        self.shell6.report_live_sig.clear();
        let mut msg = format!("Added a KPI strip of {} measure{} to the report.", names.len(), if names.len() == 1 { "" } else { "s" });
        if !skipped.is_empty() {
            msg.push_str(&format!(" {} {}.", words::STRIP_NAMES, skipped.join(", ")));
        }
        Ok(msg)
    }
}

/// The prototype's line box: `size` × 1.4.
pub(crate) fn lh(size: f32) -> f32 {
    size * theme::KPIS_LINE
}

/// A galley wrapped at `width` with the given line height factor (any number of lines).
fn wrapped(ui: &egui::Ui, s: &str, size: f32, family: egui::FontFamily, colour: egui::Color32, width: f32, leading: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), egui::FontId::new(size, family), colour, width.max(1.0));
    for sec in &mut job.sections {
        sec.format.line_height = Some(size * leading);
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

/// The number's size: 26 px, smaller only when the number would not fit the card (it is never cut).
fn value_size(ui: &egui::Ui, text: &str, width: f32) -> f32 {
    let size = theme::KPIS_VALUE_TEXT;
    let g = galley(ui, text, size, theme::family_mono_bold(), egui::Color32::WHITE, None);
    if g.size().x <= width {
        size
    } else {
        (size * width / g.size().x).max(theme::KPIS_TITLE_TEXT)
    }
}

/// The height of a card whose inside is `inner_w` wide.
fn card_height(ui: &egui::Ui, k: &KpiCard, inner_w: f32) -> f32 {
    let dot = if k.band.is_some() { theme::KPIS_DOT + theme::KPIS_TITLE_GAP } else { 0.0 };
    let title = wrapped(ui, &k.title, theme::KPIS_TITLE_TEXT, theme::family_semibold(), egui::Color32::WHITE, inner_w - dot, theme::KPIS_TITLE_LEADING);
    let size = value_size(ui, &k.kv.value_text, inner_w);
    2.0 + 2.0 * theme::KPIS_CARD_PAD + title.size().y + theme::KPIS_VALUE_TOP + lh(size) + theme::KPIS_DELTA_TOP + change_line(ui, k, inner_w, egui::Color32::WHITE, egui::Color32::WHITE).size().y + theme::KPIS_SPARK_H
}

/// The line under the number: the change and what it is against (or the target, or why there is no number). It goes on to a next
/// line when the card is too narrow for it (v6 U3).
fn change_line(ui: &egui::Ui, k: &KpiCard, width: f32, tone: egui::Color32, ink: egui::Color32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width.max(1.0);
    let mut add = |s: &str, family: egui::FontFamily, colour: egui::Color32, space: f32| {
        let mut f = egui::TextFormat::simple(egui::FontId::new(theme::KPIS_DELTA_TEXT, family), colour);
        f.line_height = Some(lh(theme::KPIS_DELTA_TEXT));
        job.append(s, space, f);
    };
    let change = format!("{} {}", k.kv.arrow, k.kv.change_text).trim().to_string();
    let tail = if !k.compare_words.is_empty() {
        k.compare_words.to_string()
    } else if let Some(why) = &k.kv.reason {
        why.clone()
    } else {
        k.kv.target_text.clone()
    };
    if k.kv.change_text.is_empty() {
        add(&tail, egui::FontFamily::Proportional, ink, 0.0);
    } else {
        add(&change, theme::family_semibold(), tone, 0.0);
        if !tail.is_empty() {
            // a plain space, so that the line can break between the two
            add(" ", egui::FontFamily::Proportional, ink, 0.0);
            add(&tail, egui::FontFamily::Proportional, ink, 0.0);
        }
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Draws one card in `r` (a `pv-surface border rounded-xl p-4 shadow-sm` box).
fn paint_card(ui: &mut egui::Ui, r: egui::Rect, k: &KpiCard, selected: bool, m: &Mc) {
    let c = &m.c;
    let rounding = egui::epaint::CornerRadiusF32::same(theme::KPIS_CARD_RADIUS);
    let shadow = egui::epaint::Shadow { offset: [0, (theme::KPIS_SHADOW_Y) as i8], blur: (theme::KPIS_SHADOW_BLUR) as u8, spread: 0, color: if m.dark { egui::Color32::from_black_alpha(theme::KPIS_SHADOW_DARK) } else { egui::Color32::from_rgba_unmultiplied(15, 23, 42, theme::KPIS_SHADOW_LIGHT) } };
    if !selected {
        // a selected card has the ring in place of the shadow (`ring-1` replaces `shadow-sm`)
        ui.painter().add(shadow.as_shape(r, rounding));
    }
    ui.painter().rect(r, rounding, c.surface, egui::Stroke::new(1.0_f32, if selected { c.accent } else { c.border }), egui::StrokeKind::Middle);
    if selected {
        // `ring-1 ring-[var(--accent-ring)]`: a 1 px ring just outside the border
        let ring = egui::Color32::from_rgba_unmultiplied(c.accent.r(), c.accent.g(), c.accent.b(), 71);
        ui.painter().rect_stroke(r.expand(theme::KPIS_CARD_RING / 2.0), egui::epaint::CornerRadiusF32::same(theme::KPIS_CARD_RADIUS + theme::KPIS_CARD_RING / 2.0), egui::Stroke::new(theme::KPIS_CARD_RING, ring), egui::StrokeKind::Middle);
    }
    let inner = r.shrink(1.0 + theme::KPIS_CARD_PAD);
    let mut y = inner.top();
    // title and the band dot
    let dot_w = if k.band.is_some() { theme::KPIS_DOT + theme::KPIS_TITLE_GAP } else { 0.0 };
    let title = wrapped(ui, &k.title, theme::KPIS_TITLE_TEXT, theme::family_semibold(), c.text2, inner.width() - dot_w, theme::KPIS_TITLE_LEADING);
    let th = title.size().y;
    ui.painter().galley(egui::pos2(inner.left(), y), title, c.text2);
    if let Some(band) = k.band {
        let centre = egui::pos2(inner.right() - theme::KPIS_DOT / 2.0, y + theme::KPIS_DOT_TOP + theme::KPIS_DOT / 2.0);
        ui.painter().circle_filled(centre, theme::KPIS_DOT / 2.0, band_colour(band));
        ui.interact(egui::Rect::from_center_size(centre, egui::Vec2::splat(theme::KPIS_DOT)), ui.scope_id().with(("kpis_dot", &k.id)), egui::Sense::hover()).on_hover_text(match band {
            ThresholdColour::Green => "green",
            ThresholdColour::Amber => "amber",
            ThresholdColour::Red => "red",
        });
    }
    y += th + theme::KPIS_VALUE_TOP;
    // the number
    let size = value_size(ui, &k.kv.value_text, inner.width());
    let g = wrapped(ui, &k.kv.value_text, size, theme::family_mono_bold(), c.text, f32::INFINITY, theme::KPIS_LINE);
    ui.painter().galley(egui::pos2(inner.left(), y), g, c.text);
    y += lh(size) + theme::KPIS_DELTA_TOP;
    let tone = k.band.map(band_colour).unwrap_or(c.muted);
    let g = change_line(ui, k, inner.width(), tone, c.muted);
    let gh = g.size().y;
    ui.painter().galley(egui::pos2(inner.left(), y), g, c.muted);
    y += gh;
    // the sparkline: the prototype's 100 : 30 drawing, as high as `h-7`, in the middle of the card
    if k.spec.sparkline && !k.kv.spark.is_empty() {
        let scale = (inner.width() / theme::KPIS_SPARK_VIEW.x).min(theme::KPIS_SPARK_H / theme::KPIS_SPARK_VIEW.y);
        let box_w = theme::KPIS_SPARK_VIEW.x * scale;
        let origin = egui::pos2(inner.center().x - box_w / 2.0, y);
        let stroke = egui::Stroke::new(theme::KPIS_SPARK_STROKE * scale, c.accent);
        for run in spark_runs(&k.kv.spark) {
            let pts: Vec<egui::Pos2> = run.iter().map(|(px, py)| origin + egui::vec2(px * scale, py * scale)).collect();
            match pts.len() {
                1 => {
                    ui.painter().circle_filled(pts[0], stroke.width, c.accent);
                }
                _ => {
                    ui.painter().add(egui::Shape::line(pts, stroke));
                }
            }
        }
    }
}
