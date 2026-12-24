//! The dashboard's data side (Phase 10 D1; v6 B1 draws the studio in `ui::v6::dashboard`): an item points at a chart tab or a pivot tab and
//! draws what that tab's own code gives (`dashboard::compute_item`, on the
//! worker); a page filter is a dropdown of a lookup, Calendar or data field of one data tab. The window never waits: a number that is
//! being calculated shows "Calculating…".

use crate::ui::prelude::*;
use micro_parquet::dashboard::*;
use micro_parquet::kpi::*;
use micro_parquet::model::ModelFieldRef;
use micro_parquet::models::*;
use micro_parquet::tab_jobs::{dash_item_job, dash_values_job, source_signature};
use std::collections::HashMap;

/// What "Dashboard" says outside a project.
pub const NO_PROJECT: &str = "Dashboards belong to a project. Save or open a project first.";

/// A design being made: the picture, the slots drawn so far.
pub struct TplEdit {
    pub name: String,
    pub design: micro_parquet::templates::Design,
    pub texture: egui::TextureHandle,
    pub slots: Vec<Slot>,
    /// The rectangle being drawn, in screen points: where the press was and where the pointer is.
    pub drawing: Option<(egui::Pos2, egui::Pos2)>,
    pub error: String,
}

impl std::fmt::Debug for TplEdit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TplEdit({})", self.name)
    }
}

/// A drag of an item (or one of its handles) on a Free page.
#[derive(Clone, Debug)]
pub struct DragState {
    pub item: String,
    pub handle: Handle,
    /// The item's rect when the drag started.
    pub start: DashRect,
    /// How far the pointer has gone since, in screen points.
    pub total: egui::Vec2,
    /// The last place that was allowed.
    pub last_ok: DashRect,
}

/// What a click on the page asked for; the page state is changed after the page is drawn.
pub enum PageAct {
    Cross(CrossPick),
    DrillDown(String, String),
    DrillBack(String, usize),
    Notice(String),
    /// A drag, a resize or an arrow key gave the item this place on a Free page.
    SetRect(String, DashRect),
    /// A click on an empty slot: its fill choices open.
    OpenSlot(String),
    /// An item chosen on the empty page's cards.
    Add(DashItemKind),
    /// Phase 13 drill-through: the rows behind a mark of a chart item.
    ShowRowsMark(String, micro_parquet::charts::data::MarkRef),
    /// Phase 13: the rows behind a KPI card's number.
    ShowRowsKpi(String),
    /// Phase 13: the rows behind a value cell of a pivot item (the row of its table, the column's heading, and the Rows values
    /// of the line when the item is Nested).
    ShowRowsCell(String, usize, String, Option<Vec<Option<String>>>),
    /// v6 B1: a card's source opened in its own page (a double-click on a chart or a table card).
    OpenSource(String),
}

/// One item's latest numbers.
#[derive(Default, Clone)]
pub struct ItemView {
    pub sig: String,
    /// The signature a calculation on the worker is for.
    pub pending: Option<String>,
    pub data: Option<ItemData>,
    pub error: Option<String>,
    /// The chart tab's scale (divisor, decimals, unit).
    pub scale: Option<(f64, usize, String)>,
}

#[derive(Default, Clone)]
pub struct FilterValues {
    pub sig: String,
    pub pending: Option<String>,
    pub values: Vec<String>,
    pub truncated: bool,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct DashboardUi {
    pub open: bool,
    pub page: usize,
    pub selected: Option<String>,
    pub items: HashMap<String, ItemView>,
    pub values: HashMap<String, FilterValues>,
    /// DS2.4: Presentation mode (full-screen canvas, chrome hidden, type scaled x1.25; Esc exits).
    pub presentation_mode: bool,
    /// v6 T5: the blueprint window, where its parts were drawn, and the file a test picks in place of the file dialog.
    pub blueprint: Option<crate::ui::v6::blueprint::BlueprintDlg>,
    pub blueprint_rects: Vec<(String, egui::Rect)>,
    pub blueprint_file: Option<std::path::PathBuf>,
    /// DS3.1: Cheap zero-allocation fingerprint of the last `dashboard_tick` pass so idle frames skip cloning & signature rebuilds.
    pub last_tick_fp: Option<u64>,
    pub tick_skips: u64,
    pub tick_runs: u64,
    /// DS6.2: Starter-dashboard banner text after Auto-explore (R17: its undo is a step of the shared undo stack).
    pub explore_banner: Option<String>,
    /// R9: the label of the edit gesture in progress (a drag, a typed title), so one gesture is one undo step.
    pub undo_open: Option<String>,
    /// The drag in progress on a Free page.
    pub drag: Option<DragState>,
    /// The design editor (D5): a picture just imported, its slots being drawn.
    pub tpl: Option<TplEdit>,
    /// The slot being filled: its name; the choices show under the header.
    pub fill_slot: Option<String>,
    /// The background pictures of the pages, by blake3, and what went wrong with a design, by name.
    pub textures: HashMap<String, egui::TextureHandle>,
    pub design_notes: HashMap<String, String>,
    /// A file the owner picked to import (the Import button sets it; the next frame reads it).
    pub import_path: Option<std::path::PathBuf>,
    /// A refusal or a note in plain words, shown under the header.
    pub notice: String,
    pub next_id: u64,
    /// The controls drawn in the last frame, by name (the render tests click these rects).
    pub rects: Vec<(String, egui::Rect)>,
    /// A picture the owner picked for a text/picture item: (the item to change, or `None` for a new one, the file). Read next frame.
    pub image_job: Option<(Option<String>, std::path::PathBuf)>,
    /// A test sets this to skip the file dialog.
    pub image_override: Option<std::path::PathBuf>,
    /// The pictures of the picture items, by name, shape and size.
    pub img_textures: HashMap<String, egui::TextureHandle>,
    /// The right-click menu of an item: its id and where the pointer was.
    pub ctx_menu: Option<(String, egui::Pos2)>,
    /// The project key of a source tab to open (the menu asked for it; the next frame goes there).
    pub open_source: Option<String>,
    /// A test sets this to skip the save dialog of the one-slide PowerPoint export.
    pub export_tab_path: Option<std::path::PathBuf>,
    /// The id of each worker job's scope, by item or filter id.
    pub scopes: HashMap<u64, String>,
    /// The Export dialog, when open.
    pub export: Option<crate::ui::dashboard_export::ExportDlg>,
    /// v6 B1: the Dashboard studio's own state (menus, focus, drags, dialogs, the Auto-Explore preview).
    pub v6: crate::ui::v6::dashboard::Dash6,
}

pub(crate) fn scope_of(id: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    h.finish()
}

impl DashboardUi {
    pub(crate) fn fresh_id(&mut self, prefix: &str, taken: &[String]) -> String {
        loop {
            self.next_id += 1;
            let id = format!("{}{}", prefix, self.next_id);
            if !taken.contains(&id) {
                return id;
            }
        }
    }
}

/// What a dashboard item is asked for the rows of (Phase 13).
pub(crate) enum DashRows {
    Mark(micro_parquet::charts::data::MarkRef),
    Kpi,
    Cell { row: usize, column: String, nested_key: Option<Vec<Option<String>>> },
}

/// What an item is built from, found in the open tabs.
pub(crate) struct Resolved {
    pub(crate) source: ItemSource,
    /// The project key of the data tab the item reads (what page filters are matched against).
    pub(crate) data_tab: Option<String>,
    pub(crate) scale: Option<(f64, usize, String)>,
    pub(crate) title: String,
}

impl MicroParquetApp {
    /// The Dashboard command: opens the dashboard of the project, making it the first time.
    /// `false` when there is no project to keep it in.
    pub(crate) fn dashboard_command(&mut self) -> bool {
        if !self.project.active {
            self.status_message = NO_PROJECT.to_string();
            return false;
        }
        if self.project.dashboard.is_none() {
            self.project.dashboard = Some(Dashboard { id: "d1".into(), title: "Dashboard".into(), pages: vec![DashPage { id: "p1".into(), title: "Page 1".into(), layout: PageLayout::Columns, ..Default::default() }], ..Default::default() });
        }
        self.dashboard_ui.open = true;
        true
    }

    /// Asks for a picture file (or takes the one a test set) for a new picture item, or for item `replace`.
    pub(crate) fn dash_pick_image(&mut self, replace: Option<String>) {
        let path = self.dashboard_ui.image_override.take().or_else(|| rfd::FileDialog::new().add_filter("Picture", &["png", "jpg", "jpeg"]).set_title("Pick a picture").pick_file());
        if let Some(p) = path {
            self.dashboard_ui.image_job = Some((replace, p));
        }
    }

    /// Phase 13 drill-through: the rows behind a mark, a card or a cell of an item, opened as a tab. The item's own picks, the page's
    /// filters and the click on another item apply, so the rows are those the number was made of.
    pub(crate) fn dash_show_rows(&mut self, page: &DashPage, item_id: &str, what: DashRows) {
        let Some(item) = page.items.iter().find(|i| i.id == item_id) else { return };
        let res = match self.dash_resolve(item) {
            Ok(r) => r,
            Err(e) => {
                self.dashboard_ui.notice = e;
                return;
            }
        };
        let (picks, _) = self.dash_picks_for(page, res.data_tab.as_deref(), item_id);
        let formats = res.data_tab.as_deref().and_then(|k| self.model_tab_id(k)).and_then(|id| self.tabs.iter().find(|t| t.id == id)).map(|t| t.col_formats.clone()).unwrap_or_default();
        let temp_dir = self.paths.temp_dir.clone();
        let tab_scope = scope_of(item_id);
        match (what, res.source) {
            (DashRows::Mark(mark), ItemSource::Chart { base, steps, spec }) => {
                let drill: Vec<String> = page.state.drill_of(item_id).to_vec();
                let spec = chart_spec_with(&chart_spec_drilled(&spec, &drill), &picks);
                self.show_rows_of_mark_in(base, steps, formats, &spec, &mark);
            }
            (DashRows::Kpi, ItemSource::Kpi { spec, tab_key, base, steps }) => {
                let req = KpiRequest { spec, tab_key, base, steps, picks, temp_dir };
                self.jobs.submit(JobKey::tab(JobKind::ShowRows, tab_scope), "Finding the rows behind the card", false, move |ctx| micro_parquet::tab_jobs::kpi_rows_job(req, ctx));
            }
            (DashRows::Cell { row, column, nested_key }, ItemSource::Pivot { base, steps, spec }) => {
                let spec = pivot_spec_with(&spec, &picks);
                let expected_rows = match self.dashboard_ui.items.get(item_id).and_then(|v| v.data.as_ref()) {
                    Some(ItemData::Table(t)) => t.df.height(),
                    _ => 0,
                };
                let pivot_at = steps.len();
                let request = micro_parquet::tab_jobs::ShowRowsRequest { base, steps, pivot_at, spec, later_made: Vec::new(), row, column, expected_rows, temp_dir };
                match nested_key {
                    Some(row_key) => {
                        let req = micro_parquet::tab_jobs::NestedShowRowsRequest { request, row_key };
                        self.jobs.submit(JobKey::tab(JobKind::ShowRows, tab_scope), "Finding the rows of that cell", false, move |ctx| micro_parquet::tab_jobs::show_rows_nested_job(req, ctx));
                    }
                    None => {
                        self.jobs.submit(JobKey::tab(JobKind::ShowRows, tab_scope), "Finding the rows of that cell", false, move |ctx| micro_parquet::tab_jobs::show_rows_job(request, ctx));
                    }
                }
            }
            _ => self.dashboard_ui.notice = "This item has no rows to show.".to_string(),
        }
    }

    /// Goes to the tab an item reads: the chart or pivot in the Report view, a data table in the Data view.
    pub(crate) fn dash_open_source(&mut self, key: &str) {
        let Some(i) = self.dash_index_of_key(key) else {
            self.dashboard_ui.notice = SOURCE_REMOVED.to_string();
            return;
        };
        self.active_tab = i;
        self.selected_column = None;
        use micro_parquet::workspace::View;
        let view = [View::Report, View::Data].into_iter().find(|v| self.tab_visible_in(*v, i)).unwrap_or(View::Data);
        self.switch_view(view);
        if self.ws.view == view {
            self.active_tab = i;
        }
    }

    pub(crate) fn dash_index_of_key(&self, key: &str) -> Option<usize> {
        let id = self.model_tab_id(key)?;
        self.tabs.iter().position(|t| t.id == id)
    }

    /// What the item reads, or why it can't be drawn.
    pub(crate) fn dash_resolve(&self, item: &DashItem) -> Result<Resolved, String> {
        match &item.kind {
            DashItemKind::Text(t) => Ok(Resolved { source: ItemSource::Text(t.clone()), data_tab: None, scale: None, title: String::new() }),
            DashItemKind::Image(i) => Ok(Resolved { source: ItemSource::Image(i.clone()), data_tab: None, scale: None, title: String::new() }),
            DashItemKind::Kpi(k) => {
                // Q3b: a card of a formula measure (made on the Measures page) reads it on the measure's table
                let formula = self.kpi_formula_spec(k)?;
                let k = formula.as_ref().unwrap_or(k);
                let key = match &k.source {
                    KpiSource::Measure(name) => self.project.model.measures.iter().find(|m| m.name() == name).map(|m| m.tab().to_string()).ok_or_else(|| if name.is_empty() { "Pick a measure for this card on the KPIs page.".to_string() } else { format!("The measure '{}' is not in the model. Pick another in the card's settings.", name) })?,
                    KpiSource::Value { tab, .. } => {
                        if tab.is_empty() {
                            return Err("Pick a data tab and a column in the card's settings.".to_string());
                        }
                        tab.clone()
                    }
                };
                let idx = self.dash_index_of_key(&key).ok_or_else(|| SOURCE_REMOVED.to_string())?;
                let t = &self.tabs[idx];
                let n = t.exec_steps.min(t.steps.len());
                Ok(Resolved { source: ItemSource::Kpi { spec: k.clone(), tab_key: key.clone(), base: t.source.clone(), steps: t.steps[..n].to_vec() }, data_tab: Some(key), scale: None, title: if k.title.is_empty() { "KPI".to_string() } else { k.title.clone() } })
            }
            DashItemKind::Chart(key) => {
                let idx = self.dash_index_of_key(key).ok_or_else(|| SOURCE_REMOVED.to_string())?;
                let tab = &self.tabs[idx];
                let info = self.chart_tabs.get(&tab.id).ok_or_else(|| format!("'{}' is not a chart tab.", tab.title))?;
                let sid = info.source_tab.ok_or_else(|| format!("The source of '{}' is closed. Open it again from the chart tab.", tab.title))?;
                let src = self.tabs.iter().find(|t| t.id == sid).ok_or_else(|| format!("The source of '{}' is closed. Open it again from the chart tab.", tab.title))?;
                let n = src.exec_steps.min(src.steps.len());
                let spec = info.next_spec.clone().unwrap_or_else(|| info.data.spec.clone());
                if micro_parquet::charts::visual::missing(&spec).is_some() {
                    return Err(format!("'{}' has no chart yet. Add its fields on the Visuals page.", tab.title));
                }
                Ok(Resolved {
                    source: ItemSource::Chart { base: src.source.clone(), steps: src.steps[..n].to_vec(), spec },
                    data_tab: self.project.keys.get(&sid).cloned(),
                    scale: Some((info.divisor, info.decimals, info.unit.clone())),
                    title: tab.title.clone(),
                })
            }
            DashItemKind::TableChart(t) => {
                // R3: a chart straight from a data tab, worked out by the engine from every row the tab keeps after its steps
                if t.tab.is_empty() {
                    return Err("This chart has no data tab. Explore the table again or add the chart from the Visuals panel.".to_string());
                }
                let idx = self.dash_index_of_key(&t.tab).ok_or_else(|| SOURCE_REMOVED.to_string())?;
                let tab = &self.tabs[idx];
                let n = tab.exec_steps.min(tab.steps.len());
                let money = self.chart_scale_of(&t.chart, Some(tab));
                let scale = (money.as_ref().map(|s| s.divisor).unwrap_or(1.0), self.global_decimals, money.as_ref().map(crate::ui::chart::scale_word).unwrap_or("").to_string());
                let title = if t.chart.title.is_empty() { tab.title.clone() } else { t.chart.title.clone() };
                Ok(Resolved { source: ItemSource::Chart { base: tab.source.clone(), steps: tab.steps[..n].to_vec(), spec: t.chart.clone() }, data_tab: Some(t.tab.clone()), scale: Some(scale), title })
            }
            DashItemKind::Extended(c) => {
                if c.tab.is_empty() {
                    return Err("This chart was added before charts kept their table. Add it again from the Visuals panel.".to_string());
                }
                micro_parquet::charts::extended::dashboard_form_check(&c.kind)?;
                let idx = self.dash_index_of_key(&c.tab).ok_or_else(|| SOURCE_REMOVED.to_string())?;
                let tab = &self.tabs[idx];
                let n = tab.exec_steps.min(tab.steps.len());
                Ok(Resolved { source: ItemSource::Extended { base: tab.source.clone(), steps: tab.steps[..n].to_vec(), chart: c.clone() }, data_tab: Some(c.tab.clone()), scale: None, title: c.title.clone() })
            }
            DashItemKind::Pivot(key) => {
                let idx = self.dash_index_of_key(key).ok_or_else(|| SOURCE_REMOVED.to_string())?;
                let tab = &self.tabs[idx];
                let n = tab.exec_steps.min(tab.steps.len());
                let at = tab.steps[..n].iter().rposition(|s| s.as_pivot_spec().is_some()).ok_or_else(|| format!("'{}' is not a pivot tab.", tab.title))?;
                let spec = tab.steps[at].as_pivot_spec().ok_or_else(|| format!("'{}' is not a pivot tab.", tab.title))?;
                if spec.is_blank() {
                    return Err(format!("'{}' is a blank pivot. Add its fields on the Pivots page.", tab.title));
                }
                let before = tab.steps[..at].to_vec();
                // the data tab: the pivot's own (a model pivot), else the tab whose table the pivot reads
                let data_tab = if !spec.data_tab.is_empty() {
                    Some(spec.data_tab.clone())
                } else {
                    let want = (format!("{:?}", tab.source), format!("{:?}", before));
                    self.tabs.iter().find(|t| t.id != tab.id && !self.chart_tabs.contains_key(&t.id) && (format!("{:?}", t.source), format!("{:?}", t.steps[..t.exec_steps.min(t.steps.len())].to_vec())) == want).and_then(|t| self.project.keys.get(&t.id).cloned())
                };
                Ok(Resolved { source: ItemSource::Pivot { base: tab.source.clone(), steps: before, spec }, data_tab, scale: None, title: tab.title.clone() })
            }
        }
    }

    /// The picks of a page that reach an item, and the labels of the filters that have a pick but don't reach it.
    pub(crate) fn dash_picks_for(&self, page: &DashPage, data_tab: Option<&str>, item_id: &str) -> (Vec<(PageFilter, Vec<String>)>, Vec<String>) {
        let (mut yes, mut no) = (Vec::new(), Vec::new());
        // the page filters, then the click (the item that was clicked is not filtered by its own click)
        let all = page.active_picks().into_iter().map(|(_, f, v)| (f.clone(), v.clone())).chain(page.cross_for(item_id));
        for (f, v) in all {
            if filter_applies(&f, data_tab) {
                yes.push((f, v));
            } else {
                no.push(f.label.clone());
            }
        }
        (yes, no)
    }

    /// What an item's numbers depend on: change it and they are calculated again. A card's unit, decimals, limits, direction and
    /// title are not in it (they change the display, not the stored number).
    pub(crate) fn dash_sig(&self, res: &Resolved, picks: &[(PageFilter, Vec<String>)]) -> String {
        match &res.source {
            ItemSource::Chart { base, steps, spec } => format!("{}|{:?}|{:?}", source_signature(base, steps), spec, picks),
            ItemSource::Pivot { base, steps, spec } => format!("{}|{:?}|{:?}", source_signature(base, steps), spec, picks),
            ItemSource::Text(t) => format!("{:?}", t),
            ItemSource::Image(i) => format!("{:?}", i),
            ItemSource::Extended { base, steps, chart } => format!("{}|{:?}|{:?}", source_signature(base, steps), chart, picks),
            // a card also depends on the as-of date and the measures (the model)
            ItemSource::Kpi { spec, base, steps, .. } => format!("{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}", source_signature(base, steps), spec.source, spec.compare, spec.sparkline, picks, self.project.model.measures, self.project.model.as_of, (&spec.window, &spec.smooth, &spec.target), self.project.model.what_if.scope(), (&spec.table_stat, &spec.closing_on)),
        }
    }

    /// `dash_sig` with the item's own drill path: what the worker's answer is checked against.
    pub(crate) fn dash_item_sig(&self, res: &Resolved, picks: &[(PageFilter, Vec<String>)], drill: &[String]) -> String {
        format!("{}|{:?}", self.dash_sig(res, picks), drill)
    }

    /// Cheap zero-allocation fingerprint of every input `dashboard_tick` reads so idle frames
    /// skip cloning `Dashboard` / `DashPage` and rebuilding item/filter signatures.
    fn dash_tick_fingerprint(&self) -> Option<u64> {
        use std::collections::hash_map::DefaultHasher;
        use std::fmt::Write as _;
        use std::hash::{Hash, Hasher};

        struct HashWriter<'a>(&'a mut DefaultHasher);
        impl std::fmt::Write for HashWriter<'_> {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                self.0.write(s.as_bytes());
                Ok(())
            }
        }

        let dash = self.project.dashboard.as_ref()?;
        let page_idx = self.dashboard_ui.page.min(dash.pages.len().saturating_sub(1));
        let page = dash.pages.get(page_idx)?;

        let mut h = DefaultHasher::new();
        page_idx.hash(&mut h);
        dash.pages.len().hash(&mut h);
        page.id.hash(&mut h);
        let _ = write!(HashWriter(&mut h), "{:?}", page.items);
        let _ = write!(HashWriter(&mut h), "{:?}", page.filters);
        let _ = write!(HashWriter(&mut h), "{:?}", page.state);
        self.project.keys.len().hash(&mut h);
        let _ = write!(HashWriter(&mut h), "{:?}", self.project.model.measures);
        let _ = write!(HashWriter(&mut h), "{:?}", self.project.model.as_of);
        let _ = write!(HashWriter(&mut h), "{:?}", self.project.model.what_if.scope());
        self.tabs.len().hash(&mut h);
        for t in &self.tabs {
            t.id.hash(&mut h);
            t.exec_steps.hash(&mut h);
            t.steps.len().hash(&mut h);
            t.title.hash(&mut h);
            let _ = write!(HashWriter(&mut h), "{:?}", t.source);
            let n = t.exec_steps.min(t.steps.len());
            let _ = write!(HashWriter(&mut h), "{:?}", &t.steps[..n]);
            if let Some(ct) = self.chart_tabs.get(&t.id) {
                let _ = write!(HashWriter(&mut h), "{:?}", ct);
            }
        }
        Some(h.finish())
    }

    /// Called every frame: the items of the open page and the values of its filters are calculated again when what they read changed.
    pub(crate) fn dashboard_tick(&mut self) {
        if !self.dashboard_ui.open {
            return;
        }
        let Some(fp) = self.dash_tick_fingerprint() else { return };
        if self.dashboard_ui.last_tick_fp == Some(fp) {
            self.dashboard_ui.tick_skips = self.dashboard_ui.tick_skips.saturating_add(1);
            return;
        }
        self.dashboard_ui.last_tick_fp = Some(fp);
        self.dashboard_ui.tick_runs = self.dashboard_ui.tick_runs.saturating_add(1);

        let Some(dash) = self.project.dashboard.clone() else { return };
        let Some(page) = dash.pages.get(self.dashboard_ui.page.min(dash.pages.len().saturating_sub(1))).cloned() else { return };
        self.dash_tick_items(&page);
    }

    /// Asks the worker for the numbers of `page`'s items and the values of its filters that are out of date (the dashboard's
    /// current page, or the pages of the Auto-Explore preview).
    pub(crate) fn dash_tick_items(&mut self, page: &DashPage) {
        for item in &page.items {
            // a text box and a picture read no data: they are drawn from what they hold
            if matches!(item.kind, DashItemKind::Text(_) | DashItemKind::Image(_)) {
                continue;
            }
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
        for f in &page.filters {
            let Some(idx) = self.dash_index_of_key(&f.tab) else { continue };
            let t = &self.tabs[idx];
            let n = t.exec_steps.min(t.steps.len());
            let sig = format!("{}|{}|{:?}", source_signature(&t.source, &t.steps[..n]), f.field, f.model);
            let cur = self.dashboard_ui.values.entry(f.id.clone()).or_default().clone();
            if cur.sig == sig || cur.pending.as_deref() == Some(sig.as_str()) {
                continue;
            }
            if let Some(v) = self.dashboard_ui.values.get_mut(&f.id) {
                v.pending = Some(sig.clone());
            }
            let (base, steps, filter, temp) = (t.source.clone(), t.steps[..n].to_vec(), f.clone(), self.paths.temp_dir.clone());
            let scope = scope_of(&f.id);
            self.dashboard_ui.scopes.insert(scope, f.id.clone());
            self.jobs.submit(JobKey::tab(JobKind::DashValues, scope), "Reading the values of the filter", false, move |ctx| dash_values_job(base, steps, filter, sig, temp, ctx));
        }
    }

    /// DS6.2: Generates an offline, reconciled starter dashboard from tab `idx` with 1-step undo. R2: the profile is worked out
    /// on the worker over the whole table (the tab's source after its steps), never the rows on screen; `apply_explore` shows it.
    pub(crate) fn explore_tab(&mut self, idx: usize) {
        let Some(tab) = self.tabs.get(idx) else { return };
        let n = tab.exec_steps.min(tab.steps.len());
        let (tab_id, title, base, steps, temp) = (tab.id, tab.title.clone(), tab.source.clone(), tab.steps[..n].to_vec(), self.paths.temp_dir.clone());
        self.status_message = format!("Exploring all rows of '{}'\u{2026}", title);
        self.jobs.submit(JobKey::tab(JobKind::Explore, tab_id), "Exploring the whole table", false, move |ctx| micro_parquet::tab_jobs::explore_job(tab_id, title, base, steps, temp, ctx));
    }

    pub(crate) fn apply_dash_item(&mut self, r: DashItemResult) {
        if let Some(v) = self.dashboard_ui.items.get_mut(&r.item_id) {
            if v.pending.as_deref() == Some(r.sig.as_str()) {
                v.pending = None;
                v.sig = r.sig;
                v.data = Some(r.data);
                v.error = None;
            }
        }
    }

    pub(crate) fn dash_item_failed(&mut self, scope: u64, msg: &str) {
        let Some(id) = self.dashboard_ui.scopes.get(&scope).cloned() else { return };
        if let Some(v) = self.dashboard_ui.items.get_mut(&id) {
            // not tried again until something it reads changes
            v.sig = v.pending.take().unwrap_or_default();
            v.error = Some(msg.to_string());
            v.data = None;
        }
    }

    pub(crate) fn apply_dash_values(&mut self, r: DashValuesResult) {
        if let Some(v) = self.dashboard_ui.values.get_mut(&r.filter_id) {
            if v.pending.as_deref() == Some(r.sig.as_str()) {
                v.pending = None;
                v.sig = r.sig;
                v.values = r.values;
                v.truncated = r.truncated;
                v.error = None;
            }
        }
    }

    pub(crate) fn dash_values_failed(&mut self, scope: u64, msg: &str) {
        let Some(id) = self.dashboard_ui.scopes.get(&scope).cloned() else { return };
        if let Some(v) = self.dashboard_ui.values.get_mut(&id) {
            v.sig = v.pending.take().unwrap_or_default();
            v.error = Some(msg.to_string());
        }
    }

    /// The tabs an item can point at: (project key, title, is a chart tab), in tab order.
    pub(crate) fn dash_source_choices(&mut self) -> Vec<(String, String, bool)> {
        let ids: Vec<(u64, String, bool, bool)> = self
            .tabs
            .iter()
            .filter(|t| !matches!(t.source, TabSource::Unavailable { .. }))
            .map(|t| {
                let n = t.exec_steps.min(t.steps.len());
                (t.id, t.title.clone(), self.chart_tabs.contains_key(&t.id), t.steps[..n].iter().any(|s| s.as_pivot_spec().is_some()))
            })
            .filter(|(_, _, chart, pivot)| *chart || *pivot)
            .collect();
        ids.into_iter().map(|(id, title, chart, _)| (self.model_ensure_key(id), title, chart)).collect()
    }

    /// The fields a page filter can use on a data tab: its columns, then each linked lookup's (and the Calendar's) fields.
    pub(crate) fn dash_field_choices(&self, tab_id: u64) -> Vec<(String, Option<ModelFieldRef>)> {
        let mut out: Vec<(String, Option<ModelFieldRef>)> = self.model_tab_info(tab_id).map(|i| i.columns.into_iter().map(|(c, _)| (c, None)).collect()).unwrap_or_default();
        for g in self.model_groups_for(tab_id) {
            if g.refusal.is_some() {
                continue;
            }
            out.extend(g.columns.into_iter().map(|(f, _)| (f.name.clone(), Some(f))));
        }
        out
    }

    /// R9: the one place every dashboard edit passes. `before` is the dashboard as the frame began, `after` what the frame made of it
    /// (an edit made straight on `project.dashboard`, such as a template, counts too). In Viewer mode a change to the dashboard's
    /// layout, tiles, pages or filters is refused: the dashboard stays as it was (what the viewer picks on a chart, the cross-filter
    /// and the drill-down, is not an edit and stays). In Author mode a change is one undo step; `busy` (the pointer is down, or a
    /// text box has the keyboard) keeps a drag or a typed title one step. Returns whether the change was kept.
    pub(crate) fn settle_dashboard_edit(&mut self, before: Dashboard, after: Dashboard, busy: bool) -> bool {
        fn without_view_state(d: &Dashboard) -> Dashboard {
            let mut d = d.clone();
            for p in &mut d.pages {
                p.state = Default::default();
            }
            d
        }
        let direct = self.project.dashboard.clone();
        let edited_directly = direct.as_ref().is_some_and(|d| *d != before);
        let edited = edited_directly || without_view_state(&after) != without_view_state(&before);
        if !busy {
            self.dashboard_ui.undo_open = None;
        }
        if !edited {
            if after != before {
                self.project.dashboard = Some(after);
            }
            return true;
        }
        if self.shell6.mode.is_read_only() {
            // keep the viewer's own picks, drop the edit
            let mut kept = before;
            for (k, a) in kept.pages.iter_mut().zip(&after.pages) {
                if k.id == a.id {
                    k.state = a.state.clone();
                }
            }
            self.project.dashboard = Some(kept);
            self.dashboard_ui.notice = "Viewer mode is read-only. Switch to Author mode to change the dashboard.".to_string();
            return false;
        }
        let label = if after.pages.len() > before.pages.len() {
            "Add page"
        } else if after.pages.len() < before.pages.len() {
            "Delete page"
        } else {
            let (a, b): (usize, usize) = (after.pages.iter().map(|p| p.items.len()).sum(), before.pages.iter().map(|p| p.items.len()).sum());
            if a > b {
                "Add tile"
            } else if a < b {
                "Remove tile"
            } else if after.pages.iter().zip(&before.pages).any(|(x, y)| x.items.iter().zip(&y.items).any(|(i, j)| i.rect != j.rect)) {
                "Move tile"
            } else {
                "Edit dashboard"
            }
        };
        let same_gesture = busy && self.dashboard_ui.undo_open.as_deref() == Some(label);
        if !same_gesture {
            self.apply_dashboard_change(label, &before);
        }
        self.dashboard_ui.undo_open = if busy { Some(label.to_string()) } else { None };
        self.project.dashboard = Some(after);
        true
    }

    /// Puts a new item on page `pi` and selects it (on a Free page, in the first free spot; a full page says so).
    pub(crate) fn dash_add_item(&mut self, dash: &mut Dashboard, pi: usize, kind: DashItemKind) {
        // ids are unique over the whole dashboard (an item's numbers are kept by its id)
        let taken: Vec<String> = dash.pages.iter().flat_map(|p| p.items.iter().map(|i| i.id.clone())).collect();
        let id = self.dashboard_ui.fresh_id("i", &taken);
        self.dashboard_ui.selected = Some(id.clone());
        let mut rect = None;
        let mut ok = true;
        if dash.pages[pi].layout == PageLayout::Free {
            match dash.pages[pi].first_free_spot(NEW_ITEM_W, NEW_ITEM_H) {
                Ok(r) => rect = Some(r),
                Err(e) => {
                    self.dashboard_ui.notice = format!("{:#}", e);
                    ok = false;
                }
            }
        }
        if ok {
            dash.pages[pi].items.push(DashItem { id, kind, rect, ..Default::default() });
        } else {
            self.dashboard_ui.selected = None;
        }
    }

    /// An empty page says what to add first: a chart or a table that is already open, a KPI card, or a design to import.
    pub(crate) fn render_empty_page_hint(&mut self, ui: &mut egui::Ui, area: egui::Rect, rects: &mut Vec<(String, egui::Rect)>, acts: &mut Vec<PageAct>) {
        let tk = *theme::tokens(self.dark_mode);
        let choices = self.dash_source_choices();
        let (charts, tables): (Vec<_>, Vec<_>) = choices.iter().partition(|(_, _, c)| *c);
        let hint = micro_parquet::workspace::empty_dashboard_hint(charts.len(), tables.len());
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(theme::SPACE_M)).layout(egui::Layout::top_down(egui::Align::Center)));
        child.set_clip_rect(area);
        child.add_space(area.height() * theme::HINT_TOP_SHARE);
        child.label(theme::semibold(hint.title).size(theme::TEXT_HINT_TITLE).color(tk.ink));
        child.add(egui::Label::new(egui::RichText::new(hint.line).color(tk.muted)).wrap());
        child.add_space(theme::SPACE_S);
        child.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_S, theme::SPACE_S);
            for (i, c) in hint.cards.iter().enumerate() {
                egui::Frame::NONE.fill(tk.bg).stroke(theme::line(tk.border)).corner_radius(egui::epaint::CornerRadiusF32::same(theme::RADIUS_PANEL)).inner_margin(egui::epaint::MarginF32::same(theme::SPACE_S)).show(ui, |ui| {
                    ui.set_width(theme::HINT_CARD_W);
                    ui.vertical(|ui| {
                        ui.label(theme::semibold(c.title).color(tk.ink));
                        ui.add(egui::Label::new(egui::RichText::new(c.body).color(tk.muted)).wrap());
                        match i {
                            0 | 1 => {
                                let list = if i == 0 { &charts } else { &tables };
                                let r = crate::ui::kit::overlays::menu_button(ui, if i == 0 { "Add chart" } else { "Add table" }, |ui| {
                                    if list.is_empty() {
                                        ui.label("None is open. Make one in the Report view first.");
                                    }
                                    for (key, title, chart) in list.iter().copied() {
                                        if ui.button(title).clicked() {
                                            acts.push(PageAct::Add(if *chart { DashItemKind::Chart(key.clone()) } else { DashItemKind::Pivot(key.clone()) }));
                                            ui.close();
                                        }
                                    }
                                });
                                rects.push((format!("Hint {}", if i == 0 { "Add chart" } else { "Add table" }), r.response.rect));
                            }
                            _ => {
                                let b = ui.button("Add KPI card");
                                rects.push(("Hint Add KPI".into(), b.rect));
                                if b.clicked() {
                                    acts.push(PageAct::Add(DashItemKind::Kpi(KpiSpec { title: "New KPI".into(), ..Default::default() })));
                                }
                            }
                        }
                    });
                });
            }
            // the design card is last: a picture from Claude Design or Canva becomes the page's layout
            egui::Frame::NONE.fill(tk.bg).stroke(theme::line(tk.border)).corner_radius(egui::epaint::CornerRadiusF32::same(theme::RADIUS_PANEL)).inner_margin(egui::epaint::MarginF32::same(theme::SPACE_S)).show(ui, |ui| {
                ui.set_width(theme::HINT_CARD_W);
                ui.vertical(|ui| {
                    ui.label(theme::semibold("Import a design").color(tk.ink));
                    ui.add(egui::Label::new(egui::RichText::new("A page layout made in Claude Design or Canva").color(tk.muted)).wrap());
                    let b = ui.button("Import design\u{2026}");
                    rects.push(("Hint Import design".into(), b.rect));
                    if b.clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Picture", &["png", "jpg", "jpeg"]).pick_file() {
                            self.dashboard_ui.import_path = Some(p);
                        }
                    }
                });
            });
        });
    }

    /// A text box or a picture, drawn on the page itself at the page's scale.
    pub(crate) fn draw_static_item(&mut self, ui: &mut egui::Ui, rect: egui::Rect, item: &DashItem, scale: f32) {
        let tk = *theme::tokens(self.dark_mode);
        let painter = ui.painter_at(rect);
        match &item.kind {
            DashItemKind::Text(t) => {
                let family = if t.bold { egui::FontFamily::Name("sans-semibold".into()) } else { egui::FontFamily::Proportional };
                let font = egui::FontId::new((t.size.units() as f32 * scale).max(theme::TEXT_LABEL), family);
                let pad = theme::SPACE_XS;
                let galley = painter.layout(t.text.clone(), font, tk.ink, (rect.width() - 2.0 * pad).max(1.0));
                let x = match t.align {
                    TextAlign::Left => rect.left() + pad,
                    TextAlign::Centre => rect.center().x - galley.size().x / 2.0,
                    TextAlign::Right => rect.right() - pad - galley.size().x,
                };
                painter.galley(egui::pos2(x, rect.top() + pad), galley, tk.ink);
            }
            DashItemKind::Image(im) => {
                let key = format!("{}|{}x{}|{}", im.name, im.w, im.h, im.png_b64.len());
                if !self.dashboard_ui.img_textures.contains_key(&key) {
                    let decoded = im.png().and_then(|b| ::image::load_from_memory(&b).map_err(|e| anyhow::anyhow!("{}", e)));
                    match decoded {
                        Ok(img) => {
                            let rgba = img.to_rgba8();
                            let ci = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
                            let tex = ui.ctx().load_texture(format!("dash_img_{}", item.id), ci, egui::TextureOptions::LINEAR);
                            self.dashboard_ui.img_textures.insert(key.clone(), tex);
                        }
                        Err(e) => {
                            painter.text(rect.center(), egui::Align2::CENTER_CENTER, format!("The picture could not be shown: {:#}", e), egui::FontId::proportional(theme::TEXT_LABEL), tk.danger);
                            return;
                        }
                    }
                }
                if let Some(tex) = self.dashboard_ui.img_textures.get(&key) {
                    let (iw, ih) = (im.w.max(1) as f32, im.h.max(1) as f32);
                    let k = (rect.width() / iw).min(rect.height() / ih);
                    let fitted = egui::Rect::from_center_size(rect.center(), egui::vec2(iw * k, ih * k));
                    painter.image(tex.id(), fitted, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                }
            }
            _ => {}
        }
    }

    /// The right-click menu of an item: go to the tab it shows, or remove it.
    pub(crate) fn render_item_menu(&mut self, ctx: &egui::Context, dash: &Dashboard, pi: usize, rects: &mut Vec<(String, egui::Rect)>) -> Option<(&'static str, String)> {
        let (id, pos) = self.dashboard_ui.ctx_menu.clone()?;
        let Some(item) = dash.pages[pi].items.iter().find(|i| i.id == id) else {
            self.dashboard_ui.ctx_menu = None;
            return None;
        };
        // a chart or a pivot opens its own tab; a card opens the table it reads
        let key = item.source_key().map(|k| k.to_string()).or_else(|| self.dash_resolve(item).ok().and_then(|r| r.data_tab));
        let mut op = None;
        let mut open = None;
        let area = egui::Area::new(egui::Id::unique("dash_item_menu")).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let b = ui.add_enabled(key.is_some(), egui::Button::new(format!("{}  Open in the main view", theme::ph::ARROW_SQUARE_OUT)));
                let b = if key.is_none() { b.on_disabled_hover_text("A text box or a picture has no source to open.") } else { b };
                rects.push(("Open source".into(), b.rect));
                if b.clicked() {
                    open = key.clone();
                }
                let r = ui.button(format!("{}  Remove from the page", theme::ph::TRASH));
                rects.push(("Menu remove".into(), r.rect));
                if r.clicked() {
                    op = Some("remove");
                }
            });
        });
        rects.push(("Item menu".into(), area.response.rect));
        let clicked_away = ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| !area.response.rect.contains(p));
        if open.is_some() || op.is_some() || clicked_away || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.dashboard_ui.ctx_menu = None;
        }
        if let Some(k) = open {
            self.dashboard_ui.open_source = Some(k);
        }
        op.map(|o| (o, id))
    }

    /// One drag step of an item or a handle on a Free page: the pointer's travel since the press, in page units, gives the place
    /// (snapped, inside the page, not over another item unless allowed). Returns the new place when it changed.
    pub(crate) fn free_drag(&mut self, resp: &egui::Response, page: &DashPage, ii: usize, handle: Handle, scale: f32) -> Option<PageAct> {
        let item = page.items.get(ii)?;
        let cur = item.rect?;
        if resp.drag_started_by(egui::PointerButton::Primary) {
            self.dashboard_ui.drag = Some(DragState { item: item.id.clone(), handle, start: cur, total: egui::Vec2::ZERO, last_ok: cur });
            self.dashboard_ui.selected = Some(item.id.clone());
        }
        let mut out = None;
        if resp.dragged() {
            if let Some(d) = self.dashboard_ui.drag.as_mut().filter(|d| d.item == item.id && d.handle == handle) {
                d.total += resp.drag_delta();
                let want = drag_rect(d.start, handle, (d.total.x / scale) as f64, (d.total.y / scale) as f64, page.height());
                let new = page.place(ii, want, d.last_ok);
                d.last_ok = new;
                if new != cur {
                    out = Some(PageAct::SetRect(item.id.clone(), new));
                }
            }
        }
        if resp.drag_stopped() && self.dashboard_ui.drag.as_ref().is_some_and(|d| d.item == item.id && d.handle == handle) {
            self.dashboard_ui.drag = None;
        }
        out
    }

    /// A pivot as a table (Nested, with its indents, when the pivot is Nested). A click on a row label comes back as
    /// (the Rows field it belongs to, its text); the labels are buttons without a frame, named "Row <item> <text>".
    /// A pivot item's cell as the screen shows it. `k` is the value column (None for a label column): money is shown in the
    /// item's unit, counts whole, the rest as they are. R12: the report's PDF writes the same words.
    pub(crate) fn dash_cell_text(t: &TableData, s: &polars::prelude::Series, i: usize, k: Option<usize>, unit: ItemUnit) -> String {
        use polars::prelude::AnyValue;
        let (div, dec) = k.map(|k| cell_scale(t.kind_of(k), unit)).unwrap_or((1.0, 2));
        match s.get(i) {
            Ok(AnyValue::Null) | Err(_) => String::new(),
            Ok(AnyValue::Float64(v)) => format_with_commas(v / div, dec),
            Ok(AnyValue::Float32(v)) => format_with_commas(v as f64 / div, dec),
            Ok(AnyValue::String(v)) => v.to_string(),
            Ok(AnyValue::StringOwned(v)) => v.to_string(),
            Ok(v) => format!("{}", v),
        }
    }

    pub(crate) fn draw_dash_table(ui: &mut egui::Ui, id: &str, t: &TableData, unit: ItemUnit, rects: &mut Vec<(String, egui::Rect)>) -> (Option<(usize, String)>, Option<(usize, String, Option<Vec<Option<String>>>)>) {
        let text = |s: &polars::prelude::Series, i: usize, k: Option<usize>| -> String { Self::dash_cell_text(t, s, i, k, unit) };
        let mut clicked: Option<(usize, String)> = None;
        // Phase 13: a double-click on a value cell asks for the rows behind it
        let mut cell_hit: Option<(usize, String, Option<Vec<Option<String>>>)> = None;
        let mut cell_rects: Vec<(String, egui::Rect)> = Vec::new();
        let cols: Vec<_> = t.df.get_columns().iter().collect();
        let mut label = |ui: &mut egui::Ui, shown: String, plain: &str, level: usize, clicked: &mut Option<(usize, String)>| {
            if plain.is_empty() {
                ui.label(shown);
                return;
            }
            let r = ui.add(egui::Label::new(shown).sense(egui::Sense::click())).on_hover_text("Click to filter the page by this row");
            rects.push((format!("Row {} {}", id, plain), r.rect));
            if r.clicked() {
                *clicked = Some((level, plain.to_string()));
            }
        };
        let pal = micro_parquet::design::active_palette(ui.visuals().dark_mode);
        let head_col = theme::rgb(pal.text.secondary);
        let ink_col = theme::rgb(pal.text.primary);
        // a card cut off at its edge must show that it scrolls: thin bars that stay visible, not egui's hover-only ones
        let mut bars = egui::style::ScrollStyle { foreground_color: true, ..egui::style::ScrollStyle::thin() };
        bars.dormant_background_opacity = 0.0;
        bars.dormant_handle_opacity = theme::DASH_SCROLL_DORMANT;
        theme::no_scroll_effects(&mut bars);
        ui.spacing_mut().scroll = bars;
        egui::ScrollArea::both().id_salt(("dash_table", id.to_string())).auto_shrink([false, false]).show(ui, |ui| {
            // DS2.4 Table v2: no zebra stripes, clean breathing room, right-aligned tabular numbers, bold totals row.
            egui::Grid::new(("dash_grid", id.to_string())).striped(false).spacing(egui::vec2(micro_parquet::design::spacing::LG, 4.0)).show(ui, |ui| {
                match &t.nested {
                    Some(n) => {
                        ui.label(theme::semibold(n.label_header.clone()).size(micro_parquet::design::type_scale::SMALL).color(head_col));
                        for (k, c) in n.values.get_columns().iter().enumerate() {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(theme::semibold(heading_with_unit(c.name(), t.kind_of(k), unit)).size(micro_parquet::design::type_scale::SMALL).color(head_col));
                            });
                        }
                        ui.end_row();
                        for (i, r) in n.rows.iter().enumerate().take(300) {
                            let is_total = r.is_subtotal() || r.label == micro_parquet::pivot_table::GRAND_TOTAL_LABEL;
                            let plain = if is_total { "" } else { r.label.as_str() };
                            let shown = format!("{}{}", "\u{a0}\u{a0}".repeat(r.level), r.label);
                            if is_total {
                                ui.label(theme::semibold(shown).color(ink_col));
                            } else {
                                label(ui, shown, plain, r.level, &mut clicked);
                            }
                            let line_blank = r.is_blank();
                            for (k, c) in n.values.get_columns().iter().enumerate() {
                                let val_str = text(c, i, Some(k));
                                let rich = if is_total { theme::semibold(val_str).color(ink_col) } else { egui::RichText::new(val_str).color(ink_col) };
                                let cell = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.add(egui::Label::new(rich).sense(egui::Sense::click()))
                                }).inner;
                                cell_rects.push((format!("Cell {} {} {}", id, i, c.name()), cell.rect));
                                if cell.double_clicked() && !line_blank {
                                    cell_hit = Some((i, c.name().to_string(), Some(r.keys.clone())));
                                }
                            }
                            ui.end_row();
                        }
                    }
                    None => {
                        for (ci, c) in cols.iter().enumerate() {
                            if ci < t.label_columns {
                                ui.label(theme::semibold(c.name().to_string()).size(micro_parquet::design::type_scale::SMALL).color(head_col));
                            } else {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(theme::semibold(heading_with_unit(c.name(), t.kind_of(ci - t.label_columns), unit)).size(micro_parquet::design::type_scale::SMALL).color(head_col));
                                });
                            }
                        }
                        ui.end_row();
                        for i in 0..t.df.height().min(300) {
                            let row_is_total = cols.first().is_some_and(|c| text(c, i, None) == micro_parquet::pivot_table::GRAND_TOTAL_LABEL);
                            for (ci, c) in cols.iter().enumerate() {
                                let s = text(c, i, ci.checked_sub(t.label_columns));
                                if ci < t.label_columns {
                                    let plain = if s == micro_parquet::pivot_table::GRAND_TOTAL_LABEL { "" } else { s.as_str() };
                                    if row_is_total {
                                        ui.label(theme::semibold(s).color(ink_col));
                                    } else {
                                        label(ui, s.clone(), plain, ci, &mut clicked);
                                    }
                                } else {
                                    let rich = if row_is_total { theme::semibold(s).color(ink_col) } else { egui::RichText::new(s).color(ink_col) };
                                    let cell = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.add(egui::Label::new(rich).sense(egui::Sense::click())).on_hover_text("Double-click to see the rows behind this number")
                                    }).inner;
                                    cell_rects.push((format!("Cell {} {} {}", id, i, c.name()), cell.rect));
                                    if cell.double_clicked() {
                                        cell_hit = Some((i, c.name().to_string(), None));
                                    }
                                }
                            }
                            ui.end_row();
                        }
                    }
                }
            });
        });
        rects.extend(cell_rects);
        (clicked, cell_hit)
    }
}

