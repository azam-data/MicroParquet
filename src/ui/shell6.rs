//! OB3a.3 + Live 6-Panel Shell: Shared 6-panel collapsible labelled rail, Home hub
//! (samples + general connectors), Measures panel (Stock/Flow/Ratio + live DAX formula tester),
//! Visuals shelf bar, and paginated Report studio (A4 Portrait/Landscape + PDF export),
//! shared by both Pivotry and MicroParquet.

use crate::ui::kit::{buttons, chips, nav};
use crate::ui::theme;
use crate::ui::tile;
use eframe::egui;
use micro_parquet::design::{active_palette, radius, spacing, stroke, type_scale};
use micro_parquet::formula_measures::FormulaEngine;
use micro_parquet::measures::{MeasureKind, MeasureMeta, TimePreset};
use micro_parquet::samples::SampleDataset;
use micro_parquet::shell6::{
    AppMode, Panel6, RailGroup, VisualFilter, RAIL_COLLAPSED_W, RAIL_EXPANDED_W,
};
use micro_parquet::workspace::View;
use micro_parquet::models::{PivotFilter, PivotValue};
use micro_parquet::shell6::{shelf_agg_label, shelf_default_value, shelf_pivot_spec, shelf_value_choices, ShelfField};

/// R4: the open value checklist of a Filters field on the Visuals shelf.
#[derive(Clone, Debug, Default)]
pub struct ShelfFilterPopup {
    pub tab_id: u64,
    pub field: String,
    pub search: String,
    /// `None` while the values are being read (over the whole table, on the worker).
    pub values: Option<Result<(Vec<Option<String>>, bool), String>>,
    pub checked: std::collections::HashSet<Option<String>>,
}

/// The shelves of one tab, kept while another tab is shown (R4): "Build Pivot from Shelves" opens the pivot in a new tab, and
/// coming back to the data tab shows its shelves and chart as they were.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShelfSet {
    pub rows: Vec<String>,
    pub cols: Vec<String>,
    pub vals: Vec<String>,
    pub filters: Vec<String>,
    pub val_aggs: std::collections::BTreeMap<String, PivotValue>,
    pub filter_values: std::collections::BTreeMap<String, Vec<Option<String>>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shell6UndoSnapshot {
    pub shelf_rows: Vec<String>,
    pub shelf_cols: Vec<String>,
    pub shelf_vals: Vec<String>,
    pub shelf_filters: Vec<String>,
    pub shelf_val_aggs: std::collections::BTreeMap<String, PivotValue>,
    pub shelf_filter_values: std::collections::BTreeMap<String, Vec<Option<String>>>,
    pub formula_sources: std::collections::BTreeMap<String, String>,
    pub formula_metas: std::collections::BTreeMap<String, MeasureMeta>,
    pub report_title: String,
    pub report_narrative: String,
    pub report_portrait: bool,
    /// R9: the dashboard as it was (`None`: this step did not touch the dashboard).
    pub dashboard: Option<Option<micro_parquet::dashboard::Dashboard>>,
}

#[derive(Debug)]
pub struct Shell6Ui {
    pub active_panel: Panel6,
    pub mode: AppMode,
    pub rail_collapsed: bool,
    /// R6: the window is narrower than `RAIL_AUTO_FOLD_W`: the rail shows icons whatever `rail_collapsed` says.
    pub rail_narrow: bool,
    /// R8: the cards Home drew last frame, by name (for the layout tests).
    pub home_rects: Vec<(String, egui::Rect)>,
    pub visual_filter: VisualFilter,
    pub report_portrait: bool,
    pub report_title: String,
    pub report_narrative: String,
    pub report_status: Option<String>,
    /// R9: a report text box has the keyboard, so typing in it is one undo step.
    pub report_edit_open: bool,
    pub draft_measure: MeasureMeta,
    pub draft_folder: String,
    pub draft_rag_enabled: bool,
    pub draft_rag_red: String,
    pub draft_rag_green: String,
    pub draft_rag_higher_better: bool,
    pub formula_name: String,
    pub formula_input: String,
    pub formula_preview: Option<String>,
    pub formula_testing: bool,
    pub formula_engine: FormulaEngine,
    /// Raw formula text per saved measure name (persisted to `Model.formula_measures`).
    pub formula_sources: std::collections::BTreeMap<String, String>,
    /// `MeasureMeta` (folder, kind, time presets, RAG target band) per saved measure name.
    pub formula_metas: std::collections::BTreeMap<String, MeasureMeta>,
    pub report_live_values: std::collections::HashMap<String, String>,
    pub report_live_sig: String,
    pub report_live_loading: bool,
    pub connector_status: Option<String>,
    pub charts_abc: crate::ui::charts_abc::ChartsAbcUi,
    /// Interactive Visuals shelves (unlimited Rows fields with indented levels).
    pub shelf_rows: Vec<String>,
    pub shelf_cols: Vec<String>,
    pub shelf_vals: Vec<String>,
    pub shelf_filters: Vec<String>,
    /// R4: the aggregation each Values field picked (a field with none uses `shelf_default_value`).
    pub shelf_val_aggs: std::collections::BTreeMap<String, PivotValue>,
    /// R4: the values picked for each Filters field (none picked, or no entry = all rows).
    pub shelf_filter_values: std::collections::BTreeMap<String, Vec<Option<String>>>,
    /// R4: the open value checklist of a Filters field.
    pub shelf_filter_popup: Option<ShelfFilterPopup>,
    /// R4: where each Filters chip was drawn, for the checklist.
    pub shelf_filter_rects: Vec<(String, egui::Rect)>,
    /// R4: the chart of the shelves (from the pivot they make), its signature and whether it is being worked out.
    pub shelf_chart: Option<Result<micro_parquet::charts::data::ChartData, String>>,
    pub shelf_chart_sig: String,
    pub shelf_chart_loading: bool,
    /// R4: the date column a plain table's balances close on, picked by the user (by tab id); none = chosen from the column names.
    pub shelf_date_cols: std::collections::BTreeMap<u64, String>,
    /// Tab ID that the current shelves were last synced against.
    pub shelf_tab_id: Option<u64>,
    /// The shelves of the other tabs (by tab id).
    pub shelves_by_tab: std::collections::BTreeMap<u64, ShelfSet>,
    /// Global undo/redo stack across Measures, Visuals shelves, and Report Studio.
    pub undo_stack: micro_parquet::shell6::GlobalUndoStack<Shell6UndoSnapshot>,
}

impl Default for Shell6Ui {
    fn default() -> Self {
        Self {
            active_panel: Panel6::Home,
            mode: AppMode::Author,
            rail_collapsed: true,
            rail_narrow: false,
            home_rects: Vec::new(),
            visual_filter: VisualFilter::All,
            report_portrait: true,
            report_title: format!("{} Executive Report", micro_parquet::edition::APP_NAME),
            report_narrative: "This report summarises {{row_count}} rows across {{col_count}} columns from the active dataset.".to_string(),
            report_status: None,
            report_edit_open: false,
            draft_measure: MeasureMeta::default(),
            draft_folder: String::new(),
            draft_rag_enabled: false,
            draft_rag_red: "50".to_string(),
            draft_rag_green: "80".to_string(),
            draft_rag_higher_better: true,
            formula_name: "TotalValue".to_string(),
            formula_input: "SUM(revenue)".to_string(),
            formula_preview: None,
            formula_testing: false,
            formula_engine: FormulaEngine::new(),
            formula_sources: std::collections::BTreeMap::new(),
            formula_metas: std::collections::BTreeMap::new(),
            report_live_values: std::collections::HashMap::new(),
            report_live_sig: String::new(),
            report_live_loading: false,
            connector_status: None,
            charts_abc: crate::ui::charts_abc::ChartsAbcUi::default(),
            shelf_rows: Vec::new(),
            shelf_cols: Vec::new(),
            shelf_vals: Vec::new(),
            shelf_filters: Vec::new(),
            shelf_val_aggs: std::collections::BTreeMap::new(),
            shelf_filter_values: std::collections::BTreeMap::new(),
            shelf_filter_popup: None,
            shelf_filter_rects: Vec::new(),
            shelf_chart: None,
            shelf_chart_sig: String::new(),
            shelf_chart_loading: false,
            shelf_date_cols: std::collections::BTreeMap::new(),
            shelf_tab_id: None,
            shelves_by_tab: Default::default(),
            undo_stack: micro_parquet::shell6::GlobalUndoStack::default(),
        }
    }
}

impl Shell6Ui {
    /// Captures a snapshot of cross-panel shell state for `GlobalUndoStack`.
    pub fn capture_undo_snapshot(&self) -> Shell6UndoSnapshot {
        Shell6UndoSnapshot {
            shelf_rows: self.shelf_rows.clone(),
            shelf_cols: self.shelf_cols.clone(),
            shelf_vals: self.shelf_vals.clone(),
            shelf_filters: self.shelf_filters.clone(),
            shelf_val_aggs: self.shelf_val_aggs.clone(),
            shelf_filter_values: self.shelf_filter_values.clone(),
            formula_sources: self.formula_sources.clone(),
            formula_metas: self.formula_metas.clone(),
            report_title: self.report_title.clone(),
            report_narrative: self.report_narrative.clone(),
            report_portrait: self.report_portrait,
            dashboard: None,
        }
    }

    /// R9: pushes the dashboard as it was before an edit (with the shelves and report as they are now) as one undo step.
    pub fn push_dashboard_undo(&mut self, label: impl Into<String>, before: &micro_parquet::dashboard::Dashboard) {
        let mut snap = self.capture_undo_snapshot();
        snap.dashboard = Some(Some(before.clone()));
        self.undo_stack.push(label, snap);
    }

    /// R9: the report's title, narrative and page shape settle after the panel drew them. `pre` is the state before the widgets ran.
    /// In Viewer mode a change is refused and put back; in Author mode it is one undo step (`busy`: a text box still has the keyboard,
    /// so typing a title is one step). Returns whether the change was kept.
    pub fn settle_report_edit(&mut self, pre: Shell6UndoSnapshot, busy: bool) -> bool {
        let changed = pre.report_title != self.report_title || pre.report_narrative != self.report_narrative || pre.report_portrait != self.report_portrait;
        if !busy {
            self.report_edit_open = false;
        }
        if !changed {
            return true;
        }
        if self.mode.is_read_only() {
            self.report_title = pre.report_title;
            self.report_narrative = pre.report_narrative;
            self.report_portrait = pre.report_portrait;
            self.report_status = Some("Viewer mode is read-only. Switch to Author mode to edit the report.".to_string());
            return false;
        }
        if !(busy && self.report_edit_open) {
            self.undo_stack.push("Edit report", pre);
        }
        self.report_edit_open = busy;
        true
    }

    /// Restores a snapshot from `GlobalUndoStack`.
    pub fn restore_undo_snapshot(&mut self, snap: Shell6UndoSnapshot) {
        self.shelf_rows = snap.shelf_rows;
        self.shelf_cols = snap.shelf_cols;
        self.shelf_vals = snap.shelf_vals;
        self.shelf_filters = snap.shelf_filters;
        self.shelf_val_aggs = snap.shelf_val_aggs;
        self.shelf_filter_values = snap.shelf_filter_values;
        self.formula_engine = FormulaEngine::new();
        self.formula_sources = snap.formula_sources;
        self.formula_metas = snap.formula_metas;
        for (name, expr) in &self.formula_sources {
            let _ = self.formula_engine.define(name.clone(), expr);
        }
        self.report_title = snap.report_title;
        self.report_narrative = snap.report_narrative;
        self.report_portrait = snap.report_portrait;
        self.report_live_sig.clear();
        self.sync_shelves_to_chart_studio();
    }

    /// Pushes the current state onto `GlobalUndoStack` before a mutation.
    pub fn push_undo(&mut self, label: impl Into<String>) {
        let snap = self.capture_undo_snapshot();
        self.undo_stack.push(label, snap);
    }

    /// Undoes the last cross-panel action, returning its label if any.
    pub fn undo_global(&mut self) -> Option<String> {
        let cur = self.capture_undo_snapshot();
        let (label, prev) = self.undo_stack.undo(cur)?;
        self.restore_undo_snapshot(prev);
        Some(label)
    }

    /// Redoes the last undone cross-panel action, returning its label if any.
    pub fn redo_global(&mut self) -> Option<String> {
        let cur = self.capture_undo_snapshot();
        let (label, next) = self.undo_stack.redo(cur)?;
        self.restore_undo_snapshot(next);
        Some(label)
    }

    /// Syncs interactive Rows/Values shelves to the Extended Chart Studio fields.
    pub fn sync_shelves_to_chart_studio(&mut self) {
        if let Some(first_row) = self.shelf_rows.first() {
            self.charts_abc.cat_col = first_row.clone();
        }
        if let Some(first_val) = self.shelf_vals.first() {
            self.charts_abc.val_col = first_val.clone();
        }
        if let Some(second_val) = self.shelf_vals.get(1) {
            self.charts_abc.val2_col = second_val.clone();
        } else {
            self.charts_abc.val2_col.clear();
        }
    }

    /// R4: the aggregation of a Values field: the one picked, else the field's default.
    pub fn shelf_value(&self, f: &ShelfField) -> PivotValue {
        self.shelf_val_aggs.get(&f.name).filter(|v| v.field == f.name).cloned().unwrap_or_else(|| shelf_default_value(f))
    }

    /// R4: the pivot the shelves make, on the fields of the active tab. A shelf field the tab no longer has stops with a message.
    pub fn shelf_spec(&self, fields: &[ShelfField], data_tab: &str) -> Result<micro_parquet::models::PivotSpec, String> {
        let find = |name: &str| fields.iter().find(|f| f.name == name).ok_or_else(|| format!("The field '{name}' is not in this table any more. Remove it from the shelf."));
        for name in self.shelf_rows.iter().chain(&self.shelf_cols).chain(&self.shelf_filters) {
            find(name)?;
        }
        let mut values = Vec::new();
        for name in &self.shelf_vals {
            values.push(self.shelf_value(find(name)?));
        }
        let filters = self
            .shelf_filters
            .iter()
            .map(|f| PivotFilter { field: f.clone(), values: self.shelf_filter_values.get(f).cloned().unwrap_or_default() })
            .collect();
        Ok(shelf_pivot_spec(&self.shelf_rows, &self.shelf_cols, values, filters, data_tab))
    }

    /// Export all saved formula measures and their `MeasureMeta` for project serialization.
    pub fn export_formula_measures(&self) -> Vec<micro_parquet::model::SavedFormulaMeasure> {
        self.formula_sources
            .iter()
            .map(|(name, formula)| micro_parquet::model::SavedFormulaMeasure {
                name: name.clone(),
                formula: formula.clone(),
                meta: self.formula_metas.get(name).cloned().unwrap_or_default(),
            })
            .collect()
    }

    /// Restore saved formula measures and their `MeasureMeta` when opening a project.
    pub fn import_formula_measures(&mut self, saved: &[micro_parquet::model::SavedFormulaMeasure]) {
        self.formula_engine = FormulaEngine::new();
        self.formula_sources.clear();
        self.formula_metas.clear();
        self.report_live_values.clear();
        self.report_live_sig.clear();
        for m in saved {
            if self.formula_engine.define(m.name.clone(), &m.formula).is_ok() {
                self.formula_sources.insert(m.name.clone(), m.formula.clone());
                self.formula_metas.insert(m.name.clone(), m.meta.clone());
            }
        }
    }

    /// Build a `MeasureMeta` from the current draft controls (folder, kind, time presets, RAG target band).
    pub fn build_draft_meta(&self) -> MeasureMeta {
        let mut meta = self.draft_measure.clone();
        let f = self.draft_folder.trim();
        meta.folder = if f.is_empty() { None } else { Some(f.to_string()) };
        meta.target_band = if self.draft_rag_enabled {
            match (self.draft_rag_red.trim().parse::<f64>(), self.draft_rag_green.trim().parse::<f64>()) {
                (Ok(red), Ok(green)) => Some(micro_parquet::measures::RagBand {
                    red_threshold: red,
                    green_threshold: green,
                    higher_is_better: self.draft_rag_higher_better,
                }),
                _ => None,
            }
        } else {
            None
        };
        meta
    }
}

/// Actions triggered on the Measures panel (evaluated off the UI thread on the full table).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MeasuresAction {
    TestLive(String),
    MeasuresChanged,
}

/// Actions triggered by the interactive Visuals shelf bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisualsShelfAction {
    ApplyToPivot,
    /// Open the value checklist of this Filters field (its values are read on the worker).
    OpenFilter(String),
    /// R9: the Undo and Redo buttons (they also cover the dashboard, which the app holds).
    Undo,
    Redo,
}

/// Actions triggered by buttons on the Home panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HomeAction {
    OpenFile,
    OpenExcel,
    OpenJson,
    OpenHtml,
    PasteClipboard,
    AppendFolder,
    LoadSample { dataset: SampleDataset, auto_explore: bool },
    OpenPdf,
    InspectPdfLayout,
    ExploreActive,
    GoPanel(Panel6),
    /// R8: the Open list on Home: show this dashboard page.
    OpenDashboardPage(usize),
    /// R8: Recent projects on Home: open the project at this path.
    OpenRecent(String),
}

/// Actions triggered on the Report Studio panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReportStudioAction {
    ExportPdf,
}

pub fn panel_from_view(v: View) -> Panel6 {
    match v {
        View::Data => Panel6::Data,
        View::Model => Panel6::Model,
        View::Report => Panel6::Visuals,
        View::Dashboard => Panel6::DashboardStudio,
    }
}

pub fn view_for_panel(p: Panel6) -> Option<View> {
    match p {
        Panel6::Data => Some(View::Data),
        Panel6::Model => Some(View::Model),
        Panel6::Visuals => Some(View::Report),
        Panel6::DashboardStudio => Some(View::Dashboard),
        Panel6::Home | Panel6::Measures | Panel6::ReportStudio => None,
    }
}

fn panel_glyph(p: Panel6) -> &'static str {
    match p {
        Panel6::Home => theme::ph::HOUSE,
        Panel6::Data => theme::ph::TABLE,
        Panel6::Model => theme::ph::GRAPH,
        Panel6::Measures => theme::ph::CALCULATOR,
        Panel6::Visuals => theme::ph::CHART_BAR,
        Panel6::DashboardStudio => theme::ph::SQUARES_FOUR,
        Panel6::ReportStudio => theme::ph::FILE_TEXT,
    }
}

/// R6: the width of a sample card on Home.
const SAMPLE_CARD_W: f32 = 240.0;

/// R6: below this window width the rail folds to icons by itself, so the panel keeps its room.
pub const RAIL_AUTO_FOLD_W: f32 = 1000.0;

/// R6: the height of a rail item with its label.
const RAIL_ITEM_H: f32 = 34.0;

/// Renders the shared 6-panel left rail (labelled 212 px by default; collapses to 56 px icons).
pub fn render_rail6(ui: &mut egui::Ui, state: &mut Shell6Ui) {
    let _ = render_rail6_with_views(ui, state);
}

/// Renders the 6-panel rail and returns `(legacy_view_rects, clicked_panel)` so `MicroParquetApp`
/// can sync `Panel6` with `View` and preserve rail-rect tracking for UI tests.
pub fn render_rail6_with_views(
    ui: &mut egui::Ui,
    state: &mut Shell6Ui,
) -> (Vec<(View, egui::Rect)>, Option<Panel6>) {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    // (a narrow window folds the rail by itself; the person's own choice comes back when the window is wide again)
    let folded = state.rail_collapsed || state.rail_narrow;
    let target_w = if folded { RAIL_COLLAPSED_W } else { RAIL_EXPANDED_W };
    // R9: the items are as wide as the room inside the panel's margins (less the 1 px divider on its right edge). Before, the
    // panel was asked for its full width on top of its margins, so the icons sat against the right line and looked cut off.
    let inner_w = (ui.available_width().min(target_w) - 1.0).max(1.0);
    ui.set_max_width(inner_w);

    let mut view_rects: Vec<(View, egui::Rect)> = Vec::new();
    let mut clicked_panel: Option<Panel6> = None;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = spacing::XS;
        if !state.rail_narrow {
        ui.horizontal(|ui| {
            let toggle_glyph = if state.rail_collapsed {
                theme::ph::CARET_RIGHT
            } else {
                theme::ph::CARET_LEFT
            };
            if buttons::icon_button(
                ui,
                toggle_glyph,
                if state.rail_collapsed { "Show the panel names" } else { "Fold the rail to icons" },
                false,
                None,
            )
            .clicked()
            {
                state.rail_collapsed = !state.rail_collapsed;
            }
            // (R6: the app's name, the project and the Author/Viewer switch are in the top bar)
        });
        ui.separator();
        }

        let mut last_group = RailGroup::Top;
        for panel in Panel6::ALL {
            if !panel.visible_in(state.mode) {
                continue;
            }
            let grp = panel.group();
            if grp != last_group && grp != RailGroup::Top {
                ui.add_space(spacing::XS);
                if !folded {
                    ui.label(
                        egui::RichText::new(grp.label())
                            .size(10.5)
                            .color(theme::rgb(pal.text.tertiary)),
                    );
                }
                last_group = grp;
            }

            let selected = state.active_panel == panel;
            let resp = if folded {
                let side = inner_w;
                nav::rail_item_sized(ui, panel_glyph(panel), panel.label(), selected, side)
            } else {
                let fill = if selected {
                    theme::rgb(pal.brand.soft)
                } else {
                    egui::Color32::TRANSPARENT
                };
                let fg = if selected {
                    theme::rgb(pal.brand.brand)
                } else {
                    theme::rgb(pal.text.primary)
                };
                // (R6: left-aligned, as the prototype's rail)
                ui.add(
                    egui::Button::new(
                        egui::RichText::new(format!("{}   {}", panel_glyph(panel), panel.label()))
                            .size(type_scale::BODY)
                            .color(fg),
                    )
                    .fill(fill)
                    .stroke(egui::Stroke::NONE)
                    .rounding(egui::Rounding::same(radius::CONTROL))
                    .min_size(egui::vec2(inner_w, RAIL_ITEM_H)),
                )
                .on_hover_text(panel.purpose())
            };
            if let Some(v) = view_for_panel(panel) {
                view_rects.push((v, resp.rect));
            }
            if resp.clicked() {
                state.active_panel = panel;
                clicked_panel = Some(panel);
            }
        }

    });

    (view_rects, clicked_panel)
}

/// R8: what Home lists about the open work (the prototype's project overview). Built by the app each frame from what is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HomeOverview {
    /// The open project's name; `None` outside a project.
    pub project_name: Option<String>,
    /// The names of the open tables (tabs).
    pub tables: Vec<String>,
    /// The active tab's name.
    pub active_table: Option<String>,
    /// The dashboard's pages, by title, in order.
    pub dashboard_pages: Vec<String>,
    /// The A4 report's title.
    pub report_title: String,
    /// What Visuals holds: saved charts and pivot tabs.
    pub charts: usize,
    pub pivots: usize,
    /// The recent projects, newest first: (name, path).
    pub recent: Vec<(String, String)>,
}

/// R8: lays `n` cards out in rows, as many to a row as fit at `min_w` (the prototype's `auto-fit, minmax(min_w, 1fr)`), each card
/// filling its share of the row. `f` draws card `i` given its outer width. `avail` is the page's width, measured once.
fn card_rows(ui: &mut egui::Ui, avail: f32, n: usize, min_w: f32, mut f: impl FnMut(&mut egui::Ui, usize, f32)) {
    if n == 0 {
        return;
    }
    let gap = spacing::SM;
    let per_row = (((avail + gap) / (min_w + gap)).floor() as usize).clamp(1, n);
    let card_w = ((avail - gap * (per_row as f32 - 1.0)) / per_row as f32).max(1.0).floor();
    let ids: Vec<usize> = (0..n).collect();
    for row in ids.chunks(per_row) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &i in row {
                f(ui, i, card_w);
            }
        });
        ui.add_space(gap);
    }
}

/// R8: one Home card exactly `outer_w` wide: the content is laid out in a column of the inner width (and clipped to it), then the
/// card is painted behind it. Returns the card's rect.
fn home_card(ui: &mut egui::Ui, outer_w: f32, dark: bool, add: impl FnOnce(&mut egui::Ui, f32)) -> egui::Rect {
    let m = spacing::MD;
    let behind = ui.painter().add(egui::Shape::Noop);
    let top_left = ui.cursor().min;
    let inner_w = (outer_w - 2.0 * m).max(1.0);
    let inner = egui::Rect::from_min_size(top_left + egui::vec2(m, m), egui::vec2(inner_w, f32::INFINITY));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(ui.clip_rect().intersect(egui::Rect::from_x_y_ranges(inner.x_range(), ui.clip_rect().y_range())));
    add(&mut child, inner_w);
    let h = child.min_rect().height();
    let outer = egui::Rect::from_min_size(top_left, egui::vec2(outer_w, h + 2.0 * m));
    ui.painter().set(behind, tile::card_frame(dark).paint(outer));
    ui.allocate_rect(outer, egui::Sense::hover());
    outer
}

fn home_heading(ui: &mut egui::Ui, text: &str, size: f32, dark: bool) {
    let pal = active_palette(dark);
    ui.label(theme::semibold(text).size(size).color(theme::rgb(pal.text.primary)));
    ui.add_space(spacing::XS);
}

/// One line of the Open or Recent list: a glyph, the name and a muted kind, left-aligned on the card's full width, cut short with
/// "…" when too long. Returns the click.
fn home_list_row(ui: &mut egui::Ui, glyph: &str, name: &str, kind: &str, dark: bool) -> egui::Response {
    let pal = active_palette(dark);
    let width = ui.available_width();
    let pad = spacing::SM;
    let mut job = egui::text::LayoutJob::default();
    let body = egui::FontId::proportional(type_scale::BODY);
    job.append(&format!("{glyph}  "), 0.0, egui::TextFormat { font_id: body.clone(), color: theme::rgb(pal.brand.brand), ..Default::default() });
    job.append(name, 0.0, egui::TextFormat { font_id: body.clone(), color: theme::rgb(pal.text.primary), ..Default::default() });
    if !kind.is_empty() {
        job.append(&format!("  \u{b7} {kind}"), 0.0, egui::TextFormat { font_id: body, color: theme::rgb(pal.text.secondary), ..Default::default() });
    }
    job.wrap.max_width = (width - 2.0 * pad).max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.fonts(|f| f.layout_job(job));
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, galley.size().y + 2.0 * spacing::XS + 2.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, egui::Rounding::same(radius::CONTROL), theme::rgb(pal.surfaces.surface_raised));
    }
    ui.painter().galley(egui::pos2(rect.left() + pad, rect.center().y - galley.size().y / 2.0), galley, theme::rgb(pal.text.primary));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Renders Home as the project overview (R8, after the prototype): what is open, quick starts, recent projects, the other ways to
/// bring data in, and the offline samples. Every card wraps to the window, so none is cut off. `state.home_rects` gets each card.
pub fn render_home_panel(ui: &mut egui::Ui, state: &mut Shell6Ui, home: &HomeOverview) -> Option<HomeAction> {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let avail = ui.available_rect_before_wrap();
    tile::page_canvas(ui, avail, dark);

    let mut action: Option<HomeAction> = None;
    let mut rects: Vec<(String, egui::Rect)> = Vec::new();
    let has_tabs = !home.tables.is_empty();

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::none()
            .inner_margin(egui::Margin::same(spacing::LG))
            .show(ui, |ui| {
                let page_w = ui.available_width();
                // the heading: the project, or a welcome outside one
                let title = home.project_name.clone().unwrap_or_else(|| format!("Welcome to {}", micro_parquet::edition::APP_NAME));
                ui.label(theme::semibold(&title).size(22.0).color(theme::rgb(pal.text.primary)));
                let sub = match (home.project_name.is_some(), home.tables.len()) {
                    (_, 0) => "Open a file or a sample to start. Everything stays on this computer.".to_string(),
                    (true, n) => format!("Project with {n} table{} open. Everything stays on this computer.", if n == 1 { "" } else { "s" }),
                    (false, n) => format!("{n} table{} open, not yet saved as a project. Everything stays on this computer.", if n == 1 { "" } else { "s" }),
                };
                ui.add(egui::Label::new(egui::RichText::new(sub).size(type_scale::BODY).color(theme::rgb(pal.text.secondary))).wrap());
                if let Some(status) = &state.connector_status {
                    ui.add_space(spacing::XS);
                    chips::status_badge(ui, status, chips::BadgeTone::Good);
                }
                ui.add_space(spacing::MD);

                // quick starts
                let explore_label = home.active_table.as_ref().map(|n| format!("Explore \u{201c}{n}\u{201d}")).unwrap_or_else(|| "Auto-Explore".into());
                let starts: [(&str, String, &str, Option<HomeAction>); 4] = [
                    (theme::ph::UPLOAD_SIMPLE, "Open data".into(), "CSV, Parquet, Excel and more", Some(HomeAction::OpenFile)),
                    (theme::ph::SPARKLE, explore_label, if has_tabs { "A starter dashboard from the table" } else { "Open a table first" }, has_tabs.then_some(HomeAction::ExploreActive)),
                    (theme::ph::CHART_BAR, "Build a visual".into(), "Pivots, charts and KPI cards", Some(HomeAction::GoPanel(Panel6::Visuals))),
                    (theme::ph::CALCULATOR, "New measure".into(), "Balance, flow or ratio, with a target", Some(HomeAction::GoPanel(Panel6::Measures))),
                ];
                card_rows(ui, page_w, starts.len(), 200.0, |ui, i, w| {
                    let (glyph, label, hint, act) = &starts[i];
                    let enabled = act.is_some();
                    let r = home_card(ui, w, dark, |ui, _inner_w| {
                            ui.add_enabled_ui(enabled, |ui| {
                                ui.label(egui::RichText::new(*glyph).size(22.0).color(theme::rgb(pal.brand.brand)));
                                ui.add(egui::Label::new(theme::semibold(label).size(type_scale::TILE_TITLE).color(theme::rgb(pal.text.primary))).truncate());
                                ui.add(egui::Label::new(egui::RichText::new(*hint).size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary))).truncate());
                            });
                        });
                    let click = ui.interact(r, ui.id().with(("home_start", i)), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
                    let click = if enabled { click.on_hover_cursor(egui::CursorIcon::PointingHand) } else { click.on_hover_text("Open a table or a sample first") };
                    if click.clicked() {
                        action = act.clone();
                    }
                    rects.push((format!("Start {label}"), r));
                });
                ui.add_space(spacing::XS);

                // what is open, and the recent projects, side by side when there is room
                card_rows(ui, page_w, 2, 320.0, |ui, i, w| {
                    let r = home_card(ui, w, dark, |ui, _inner_w| {
                            if i == 0 {
                                home_heading(ui, "Open", type_scale::TILE_TITLE, dark);
                                let mut any = false;
                                for (pi, page) in home.dashboard_pages.iter().enumerate() {
                                    any = true;
                                    let name = if page.is_empty() { "(untitled page)" } else { page.as_str() };
                                    if home_list_row(ui, theme::ph::SQUARES_FOUR, name, "dashboard", dark).clicked() {
                                        action = Some(HomeAction::OpenDashboardPage(pi));
                                    }
                                }
                                if has_tabs || any {
                                    any = true;
                                    if home_list_row(ui, theme::ph::FILE_TEXT, &home.report_title, "A4 report", dark).clicked() {
                                        action = Some(HomeAction::GoPanel(Panel6::ReportStudio));
                                    }
                                }
                                if home.charts + home.pivots > 0 {
                                    any = true;
                                    let what = format!(
                                        "{} chart{}, {} pivot{}",
                                        home.charts,
                                        if home.charts == 1 { "" } else { "s" },
                                        home.pivots,
                                        if home.pivots == 1 { "" } else { "s" }
                                    );
                                    if home_list_row(ui, theme::ph::CHART_BAR, &what, "Visuals", dark).clicked() {
                                        action = Some(HomeAction::GoPanel(Panel6::Visuals));
                                    }
                                }
                                if !any {
                                    ui.add(egui::Label::new(egui::RichText::new("Nothing open yet. Open data or try a sample below.").color(theme::rgb(pal.text.secondary))).wrap());
                                }
                            } else {
                                home_heading(ui, "Recent projects", type_scale::TILE_TITLE, dark);
                                if home.recent.is_empty() {
                                    ui.add(egui::Label::new(egui::RichText::new("No recent projects yet. Save a project and it is listed here.").color(theme::rgb(pal.text.secondary))).wrap());
                                }
                                for (name, path) in home.recent.iter().take(6) {
                                    if home_list_row(ui, theme::ph::FOLDER_OPEN, name, "", dark).on_hover_text(path).clicked() {
                                        action = Some(HomeAction::OpenRecent(path.clone()));
                                    }
                                }
                            }
                        });
                    rects.push((if i == 0 { "Open".to_string() } else { "Recent projects".to_string() }, r));
                });
                ui.add_space(spacing::XS);

                // the other ways to bring data in
                home_heading(ui, "More ways to bring data in", type_scale::TITLE, dark);
                card_rows(ui, page_w, 1, 0.0, |ui, _, w| {
                    let r = home_card(ui, w, dark, |ui, _inner_w| {
                            ui.horizontal_wrapped(|ui| {
                                let more: [(&str, HomeAction); 8] = [
                                    ("Open CSV / Parquet", HomeAction::OpenFile),
                                    ("Open Excel (.xlsx)", HomeAction::OpenExcel),
                                    ("Open JSON / NDJSON", HomeAction::OpenJson),
                                    ("Open HTML table", HomeAction::OpenHtml),
                                    ("Open PDF publication", HomeAction::OpenPdf),
                                    ("Inspect PDF layout", HomeAction::InspectPdfLayout),
                                    ("Paste from clipboard", HomeAction::PasteClipboard),
                                    ("Append a folder", HomeAction::AppendFolder),
                                ];
                                for (label, act) in more {
                                    if buttons::button(ui, label, buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                        action = Some(act);
                                    }
                                }
                            });
                        });
                    rects.push(("More ways".to_string(), r));
                });
                ui.add_space(spacing::XS);

                // the offline samples
                home_heading(ui, "Try a sample (offline)", type_scale::TITLE, dark);
                let samples = SampleDataset::ALL;
                card_rows(ui, page_w, samples.len(), SAMPLE_CARD_W, |ui, i, w| {
                    let ds = samples[i];
                    let r = home_card(ui, w, dark, |ui, _inner_w| {
                            ui.label(theme::semibold(ds.label()).size(type_scale::TILE_TITLE).color(theme::rgb(pal.text.primary)));
                            ui.add_space(spacing::XS);
                            ui.add(egui::Label::new(egui::RichText::new(ds.description()).size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary))).wrap());
                            ui.add_space(spacing::SM);
                            ui.horizontal_wrapped(|ui| {
                                if buttons::button(ui, "Load table", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                    action = Some(HomeAction::LoadSample { dataset: ds, auto_explore: false });
                                }
                                if buttons::button(ui, "Auto-Explore", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                                    action = Some(HomeAction::LoadSample { dataset: ds, auto_explore: true });
                                }
                            });
                        });
                    rects.push((format!("Sample {}", ds.label()), r));
                });
            });
    });

    state.home_rects = rects;
    action
}

/// Renders the OB3a Measures panel (folders, Stock/Flow/Ratio kind, time-intelligence presets,
/// plus OB3d live DAX-style formula editor against `active_df`).
pub fn render_measures_panel(ui: &mut egui::Ui, state: &mut Shell6Ui, measure_names: &[String]) {
    let _ = render_measures_panel_with_df(ui, state, measure_names, false);
}

pub fn render_measures_panel_with_df(
    ui: &mut egui::Ui,
    state: &mut Shell6Ui,
    measure_names: &[String],
    has_active_table: bool,
) -> Option<MeasuresAction> {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let avail = ui.available_rect_before_wrap();
    tile::page_canvas(ui, avail, dark);
    let mut action: Option<MeasuresAction> = None;

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::none()
            .inner_margin(egui::Margin::same(spacing::MD))
            .show(ui, |ui| {
                ui.label(
                    theme::semibold("Measures & Formulas")
                        .size(type_scale::TITLE)
                        .color(theme::rgb(pal.text.primary)),
                );
                ui.add_space(spacing::SM);

                // Card 1: Measure metadata (Kind, Time Presets)
                tile::card_frame(dark)
                    .inner_margin(egui::Margin::same(spacing::LG))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(theme::semibold("Kind:").size(type_scale::CAPTION));
                            for k in MeasureKind::ALL {
                                if chips::chip(ui, k.label(), state.draft_measure.kind == k).clicked() {
                                    state.draft_measure.kind = k;
                                }
                            }
                        });
                        if !state.draft_measure.kind.allows_date_sum() {
                            ui.add_space(spacing::XS);
                            chips::status_badge(
                                ui,
                                "Never summed across dates (uses closing/average or recomputes)",
                                chips::BadgeTone::Info,
                            );
                        }
                        ui.add_space(spacing::SM);
                        ui.label(theme::semibold("Time intelligence presets").size(type_scale::CAPTION));
                        ui.horizontal_wrapped(|ui| {
                            for preset in TimePreset::ALL {
                                let mut on = state.draft_measure.time_presets.contains(&preset);
                                if buttons::checkbox(ui, &mut on, preset.label(), None).changed() {
                                    if on {
                                        state.draft_measure.time_presets.push(preset);
                                    } else {
                                        state.draft_measure.time_presets.retain(|p| *p != preset);
                                    }
                                }
                            }
                        });
                        ui.add_space(spacing::SM);
                        ui.label(
                            egui::RichText::new(format!(
                                "{} model measure(s) + {} formula measure(s) available across Pivots, Charts, and Studios.",
                                measure_names.len(),
                                state.formula_engine.measures.len()
                            ))
                            .size(type_scale::CAPTION)
                            .color(theme::rgb(pal.text.secondary)),
                        );
                    });

                ui.add_space(spacing::MD);

                // Card 2: OB3d Live DAX-Style Formula Editor
                tile::card_frame(dark)
                    .inner_margin(egui::Margin::same(spacing::LG))
                    .show(ui, |ui| {
                        ui.label(
                            theme::semibold("Formula measures")
                                .size(type_scale::TILE_TITLE)
                                .color(theme::rgb(pal.text.primary)),
                        );
                        ui.label(
                            egui::RichText::new(
                                "Supports SUM/AVG/MIN/MAX/COUNT, [MeasureRef], CALCULATE(expr, Col = \"Val\", ALL(Col)), DIVIDE(a, b), RANK(expr, Col), RUNNING_TOTAL(expr, Col).",
                            )
                            .size(type_scale::CAPTION)
                            .color(theme::rgb(pal.text.secondary)),
                        );
                        ui.add_space(spacing::SM);
                        ui.horizontal(|ui| {
                            ui.label(theme::semibold("Name:").size(type_scale::CAPTION));
                            ui.add(egui::TextEdit::singleline(&mut state.formula_name).desired_width(180.0));
                        });
                        ui.add_space(spacing::XS);
                        ui.horizontal(|ui| {
                            ui.label(theme::semibold("Formula:").size(type_scale::CAPTION));
                            ui.add(
                                egui::TextEdit::singleline(&mut state.formula_input)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(420.0),
                            );
                        });
                        ui.add_space(spacing::SM);
                        ui.horizontal(|ui| {
                            ui.label(theme::semibold("Folder:").size(type_scale::CAPTION));
                            ui.add(egui::TextEdit::singleline(&mut state.draft_folder).hint_text("e.g. Revenue / KPIs").desired_width(180.0));
                        });
                        ui.add_space(spacing::XS);
                        ui.horizontal_wrapped(|ui| {
                            buttons::checkbox(ui, &mut state.draft_rag_enabled, "RAG target band", None);
                            if state.draft_rag_enabled {
                                ui.label(theme::semibold("Red:").size(type_scale::CAPTION));
                                ui.add(egui::TextEdit::singleline(&mut state.draft_rag_red).desired_width(64.0));
                                ui.label(theme::semibold("Green:").size(type_scale::CAPTION));
                                ui.add(egui::TextEdit::singleline(&mut state.draft_rag_green).desired_width(64.0));
                                buttons::checkbox(ui, &mut state.draft_rag_higher_better, "Higher is better", None);
                            }
                        });
                        ui.add_space(spacing::SM);
                        ui.horizontal(|ui| {
                            if buttons::button(ui, "Test live", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                if has_active_table {
                                    state.formula_testing = true;
                                    action = Some(MeasuresAction::TestLive(state.formula_input.clone()));
                                } else {
                                    state.formula_preview = Some(
                                        "Open a table or sample dataset on Home first to test live.".to_string(),
                                    );
                                }
                            }
                            let read_only = state.mode.is_read_only();
                            let save_resp = ui
                                .add_enabled_ui(!read_only, |ui| {
                                    buttons::button(ui, "Save measure", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default())
                                })
                                .inner
                                .on_disabled_hover_text("Viewer mode is read-only. Switch to Author mode to edit.");
                            if !read_only && save_resp.clicked() {
                                let name = state.formula_name.trim().to_string();
                                if name.is_empty() {
                                    state.formula_preview = Some("Error: Measure name cannot be empty.".into());
                                } else {
                                    state.push_undo(format!("Save measure [{name}]"));
                                    match state.formula_engine.define(name.clone(), &state.formula_input) {
                                        Ok(()) => {
                                            let meta = state.build_draft_meta();
                                            state.formula_sources.insert(name.clone(), state.formula_input.clone());
                                            state.formula_metas.insert(name.clone(), meta);
                                            state.formula_preview = Some(format!("Saved measure [{name}] (persisted with project)."));
                                            state.report_live_sig.clear();
                                            action = Some(MeasuresAction::MeasuresChanged);
                                        }
                                        Err(e) => {
                                            state.formula_preview = Some(format!("Syntax error: {e}"));
                                        }
                                    }
                                }
                            }
                            if read_only {
                                chips::status_badge(ui, "Viewer mode (read-only)", chips::BadgeTone::Warn);
                            }
                            if state.formula_testing {
                                chips::status_badge(ui, "Evaluating on full table\u{2026}", chips::BadgeTone::Info);
                            }
                        });
                        if let Some(prev) = &state.formula_preview {
                            ui.add_space(spacing::XS);
                            let tone = if prev.starts_with("Error") || prev.starts_with("Syntax") {
                                chips::BadgeTone::Bad
                            } else {
                                chips::BadgeTone::Good
                            };
                            chips::status_badge(ui, prev, tone);
                        }
                        if !state.formula_engine.measures.is_empty() {
                            ui.add_space(spacing::SM);
                            ui.label(theme::semibold("Defined formula measures (click to edit):").size(type_scale::CAPTION));
                            let names: Vec<String> = state.formula_engine.measures.keys().cloned().collect();
                            let mut clicked_name: Option<String> = None;
                            ui.horizontal_wrapped(|ui| {
                                for m in &names {
                                    let lbl = match state.formula_metas.get(m).and_then(|mm| mm.folder.as_deref()) {
                                        Some(f) => format!("{f} / [{m}]"),
                                        None => format!("[{m}]"),
                                    };
                                    if chips::chip(ui, &lbl, state.formula_name == *m).clicked() {
                                        clicked_name = Some(m.clone());
                                    }
                                }
                            });
                            if let Some(m) = clicked_name {
                                state.formula_name = m.clone();
                                if let Some(src) = state.formula_sources.get(&m) {
                                    state.formula_input = src.clone();
                                }
                                if let Some(meta) = state.formula_metas.get(&m).cloned() {
                                    state.draft_folder = meta.folder.clone().unwrap_or_default();
                                    if let Some(rag) = meta.target_band {
                                        state.draft_rag_enabled = true;
                                        state.draft_rag_red = rag.red_threshold.to_string();
                                        state.draft_rag_green = rag.green_threshold.to_string();
                                        state.draft_rag_higher_better = rag.higher_is_better;
                                    } else {
                                        state.draft_rag_enabled = false;
                                    }
                                    state.draft_measure = meta;
                                }
                            }
                        }
                    });
            });
    });
    action
}

/// Interactive Visuals panel filter bar & Tableau-style shelf strip (Rows with unlimited indented
/// levels, Columns, Values, and Filters). Drives the shelf chart and Pivot Builder directly.
/// R4: each Values chip picks its aggregation; each Filters chip opens its value checklist.
pub fn render_visuals_shelf_bar_interactive(
    ui: &mut egui::Ui,
    state: &mut Shell6Ui,
    fields: &[ShelfField],
) -> Option<VisualsShelfAction> {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let read_only = state.mode.is_read_only();
    let mut action: Option<VisualsShelfAction> = None;

    nav::toolbar_row(ui, |ui| {
        for f in VisualFilter::ALL {
            if chips::chip(ui, f.label(), state.visual_filter == f).clicked() {
                state.visual_filter = f;
            }
        }
        ui.add_space(spacing::SM);
        if chips::chip(ui, "More charts and maps", state.charts_abc.open).clicked() {
            state.charts_abc.open = !state.charts_abc.open;
        }
        if !read_only {
            ui.add_space(spacing::SM);
            let can_build = !state.shelf_rows.is_empty() || !state.shelf_vals.is_empty();
            if ui
                .add_enabled(can_build, egui::Button::new("Build Pivot from Shelves"))
                .on_hover_text("Create a pivot using all Rows levels, Columns, Values (with their aggregations) and Filters on the shelves")
                .clicked()
            {
                action = Some(VisualsShelfAction::ApplyToPivot);
            }
            if ui
                .add_enabled(state.undo_stack.can_undo(), egui::Button::new("Undo"))
                .clicked()
            {
                action = Some(VisualsShelfAction::Undo);
            }
            if ui
                .add_enabled(state.undo_stack.can_redo(), egui::Button::new("Redo"))
                .clicked()
            {
                action = Some(VisualsShelfAction::Redo);
            }
        } else {
            ui.add_space(spacing::SM);
            chips::status_badge(ui, "Viewer mode (read-only)", chips::BadgeTone::Warn);
        }
    });
    ui.add_space(spacing::XS);

    // Track shelf mutations so we push to GlobalUndoStack once per click.
    enum ShelfEdit {
        Add(&'static str, String),
        Remove(&'static str, usize),
        MoveLeft(&'static str, usize),
        SetAgg(PivotValue),
    }
    let mut edit: Option<ShelfEdit> = None;
    let names: Vec<String> = fields.iter().map(|f| f.name.clone()).collect();
    let field_of = |name: &str| fields.iter().find(|f| f.name == name).cloned().unwrap_or_else(|| ShelfField { name: name.to_string(), ..Default::default() });
    let mut filter_rects: Vec<(String, egui::Rect)> = Vec::new();

    tile::card_frame(dark)
        .inner_margin(egui::Margin::symmetric(spacing::MD, spacing::SM))
        .show(ui, |ui| {
            let shelves: [(&'static str, &[String]); 4] = [
                ("Rows", &state.shelf_rows),
                ("Columns", &state.shelf_cols),
                ("Values", &state.shelf_vals),
                ("Filters", &state.shelf_filters),
            ];
            for (shelf_name, items) in shelves {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        theme::semibold(shelf_name)
                            .size(type_scale::CAPTION)
                            .color(theme::rgb(pal.text.secondary)),
                    );
                    if items.is_empty() {
                        ui.label(
                            egui::RichText::new("No fields — click + Add")
                                .size(type_scale::CAPTION)
                                .color(theme::rgb(pal.text.tertiary)),
                        );
                    } else {
                        for (idx, it) in items.iter().enumerate() {
                            match shelf_name {
                                "Values" => {
                                    // the aggregation of the field, picked from a menu
                                    let f = field_of(it);
                                    let current = state.shelf_value(&f);
                                    let label = format!("{} \u{25BE}", current.label());
                                    if read_only {
                                        let _ = chips::chip(ui, &label, true);
                                    } else {
                                        ui.menu_button(label, |ui| {
                                            for choice in shelf_value_choices(&f) {
                                                if ui.selectable_label(choice == current, shelf_agg_label(&choice)).clicked() {
                                                    edit = Some(ShelfEdit::SetAgg(choice));
                                                    ui.close_menu();
                                                }
                                            }
                                            if f.looks_like_balance() {
                                                ui.separator();
                                                let _ = ui
                                                    .add_enabled(false, egui::Button::new("Closing balance"))
                                                    .on_disabled_hover_text("Closing balance needs the date the balances are on: a column of type Date (set it in the schema screen), picked under the shelves when the table has several. In a project, link it in Model \u{25b8} Calendar\u{2026}.");
                                            }
                                        })
                                        .response
                                        .on_hover_text("Pick how this field is added up");
                                    }
                                }
                                "Filters" => {
                                    let pf = PivotFilter { field: it.clone(), values: state.shelf_filter_values.get(it).cloned().unwrap_or_default() };
                                    let r = chips::chip(ui, &crate::ui::pivot_bar::filter_label(&pf), true).on_hover_text("Pick the values the pivot and the chart keep");
                                    filter_rects.push((it.clone(), r.rect));
                                    if r.clicked() {
                                        action = Some(VisualsShelfAction::OpenFilter(it.clone()));
                                    }
                                }
                                "Rows" => {
                                    let _ = chips::chip(ui, &format!("L{}: {it}", idx + 1), true);
                                }
                                _ => {
                                    let _ = chips::chip(ui, it, true);
                                }
                            }
                            if !read_only {
                                if idx > 0 && ui.small_button("\u{25C0}").on_hover_text("Move left").clicked() {
                                    edit = Some(ShelfEdit::MoveLeft(shelf_name, idx));
                                }
                                if ui.small_button("\u{00D7}").on_hover_text("Remove field").clicked() {
                                    edit = Some(ShelfEdit::Remove(shelf_name, idx));
                                }
                            }
                        }
                    }
                    if !read_only && !names.is_empty() {
                        ui.menu_button("+ Add", |ui| {
                            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                for col in &names {
                                    let already = items.iter().any(|x| x == col);
                                    if ui
                                        .add_enabled(!already, egui::Button::new(col))
                                        .clicked()
                                    {
                                        edit = Some(ShelfEdit::Add(shelf_name, col.clone()));
                                        ui.close_menu();
                                    }
                                }
                            });
                        });
                    }
                });
            }
        });
    state.shelf_filter_rects = filter_rects;

    if let Some(ev) = edit {
        match ev {
            ShelfEdit::Add(shelf, col) => {
                state.push_undo(format!("Add {col} to {shelf}"));
                let target = match shelf {
                    "Rows" => &mut state.shelf_rows,
                    "Columns" => &mut state.shelf_cols,
                    "Values" => &mut state.shelf_vals,
                    _ => &mut state.shelf_filters,
                };
                if !target.iter().any(|x| x == &col) {
                    target.push(col.clone());
                }
                // a new Values field starts with its default (Closing balance for a balance, Count for text)
                if shelf == "Values" {
                    let v = shelf_default_value(&field_of(&col));
                    state.shelf_val_aggs.insert(col, v);
                }
            }
            ShelfEdit::Remove(shelf, idx) => {
                state.push_undo(format!("Remove field from {shelf}"));
                let target = match shelf {
                    "Rows" => &mut state.shelf_rows,
                    "Columns" => &mut state.shelf_cols,
                    "Values" => &mut state.shelf_vals,
                    _ => &mut state.shelf_filters,
                };
                if idx < target.len() {
                    let gone = target.remove(idx);
                    match shelf {
                        "Values" => {
                            state.shelf_val_aggs.remove(&gone);
                        }
                        "Filters" => {
                            state.shelf_filter_values.remove(&gone);
                            if state.shelf_filter_popup.as_ref().is_some_and(|p| p.field == gone) {
                                state.shelf_filter_popup = None;
                            }
                        }
                        _ => {}
                    }
                }
            }
            ShelfEdit::MoveLeft(shelf, idx) => {
                state.push_undo(format!("Reorder {shelf}"));
                let target = match shelf {
                    "Rows" => &mut state.shelf_rows,
                    "Columns" => &mut state.shelf_cols,
                    "Values" => &mut state.shelf_vals,
                    _ => &mut state.shelf_filters,
                };
                if idx > 0 && idx < target.len() {
                    target.swap(idx - 1, idx);
                }
            }
            ShelfEdit::SetAgg(v) => {
                state.push_undo(format!("{} of {}", shelf_agg_label(&v), v.field));
                state.shelf_val_aggs.insert(v.field.clone(), v);
            }
        }
        state.sync_shelves_to_chart_studio();
    }
    action
}

/// Legacy static wrapper kept for existing render tests.
pub fn render_visuals_shelf_bar(
    ui: &mut egui::Ui,
    state: &mut Shell6Ui,
    rows: &[&str],
    cols: &[&str],
    values: &[&str],
) {
    if state.shelf_rows.is_empty() && !rows.is_empty() {
        state.shelf_rows = rows.iter().map(|s| (*s).to_string()).collect();
    }
    if state.shelf_cols.is_empty() && !cols.is_empty() {
        state.shelf_cols = cols.iter().map(|s| (*s).to_string()).collect();
    }
    if state.shelf_vals.is_empty() && !values.is_empty() {
        state.shelf_vals = values.iter().map(|s| (*s).to_string()).collect();
    }
    let avail: Vec<ShelfField> = rows
        .iter()
        .chain(cols.iter())
        .map(|s| ShelfField { name: (*s).to_string(), ..Default::default() })
        .chain(values.iter().map(|s| ShelfField { name: (*s).to_string(), number: true, ..Default::default() }))
        .collect();
    let _ = render_visuals_shelf_bar_interactive(ui, state, &avail);
}

/// Renders the OB3a/OB3c Report studio paginated A4 preview shell (portrait / landscape).
pub fn render_report_studio_panel(ui: &mut egui::Ui, state: &mut Shell6Ui, title: &str) {
    let _ = render_report_studio_panel_live(ui, state, title, None);
}

pub fn render_report_studio_panel_live(
    ui: &mut egui::Ui,
    state: &mut Shell6Ui,
    fallback_title: &str,
    active_info: Option<(&str, usize, usize)>,
) -> Option<ReportStudioAction> {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let avail = ui.available_rect_before_wrap();
    tile::page_canvas(ui, avail, dark);

    let mut action: Option<ReportStudioAction> = None;

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::none()
            .inner_margin(egui::Margin::same(spacing::MD))
            .show(ui, |ui| {
                let pre_report_edit = state.capture_undo_snapshot();
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        theme::semibold("Report studio")
                            .size(type_scale::TITLE)
                            .color(theme::rgb(pal.text.primary)),
                    );
                    ui.add_space(spacing::MD);
                    ui.add_enabled_ui(!state.mode.is_read_only(), |ui| {
                        buttons::segmented_control(
                            ui,
                            &mut state.report_portrait,
                            &[(true, "A4 Portrait"), (false, "A4 Landscape")],
                        );
                    });
                    ui.add_space(spacing::MD);
                    if buttons::button(ui, "Export Vector PDF", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                        action = Some(ReportStudioAction::ExportPdf);
                    }
                    if state.report_live_loading {
                        chips::status_badge(ui, "Computing live measures on full table\u{2026}", chips::BadgeTone::Info);
                    }
                });
                if let Some(status) = &state.report_status {
                    ui.add_space(spacing::XS);
                    chips::status_badge(ui, status, chips::BadgeTone::Info);
                }

                ui.add_space(spacing::SM);
                tile::card_frame(dark)
                    .inner_margin(egui::Margin::same(spacing::MD))
                    .show(ui, |ui| {
                        ui.add_enabled_ui(!state.mode.is_read_only(), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(theme::semibold("Title:").size(type_scale::CAPTION));
                            ui.add(egui::TextEdit::singleline(&mut state.report_title).desired_width(340.0));
                        });
                        ui.add_space(spacing::XS);
                        ui.label(theme::semibold("Executive narrative (supports {{row_count}}, {{col_count}}, and {{MeasureName}} live placeholders):").size(type_scale::CAPTION));
                        ui.add(egui::TextEdit::multiline(&mut state.report_narrative).desired_rows(2).desired_width(520.0));
                        });
                    });
                let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().wants_keyboard_input();
                state.settle_report_edit(pre_report_edit, busy);

                ui.add_space(spacing::SM);
                let display_title = if state.report_title.trim().is_empty() {
                    fallback_title
                } else {
                    state.report_title.trim()
                };
                let (rows_n, cols_n) = active_info.map(|(_, r, c)| (r, c)).unwrap_or((0, 0));
                let mut live_vals = state.report_live_values.clone();
                live_vals.insert("row_count".to_string(), rows_n.to_string());
                live_vals.insert("col_count".to_string(), cols_n.to_string());
                let (resolved_text, _) =
                    micro_parquet::report_studio::resolve_live_text(&state.report_narrative, &live_vals);

                let page_w = if state.report_portrait { 380.0_f32 } else { 520.0_f32 }
                    .min((ui.available_width() - 24.0).max(200.0));
                let page_h = if state.report_portrait {
                    (page_w * 1.414).min(420.0)
                } else {
                    (page_w / 1.414).min(360.0)
                };
                let (rect, _) = ui.allocate_exact_size(egui::vec2(page_w, page_h), egui::Sense::hover());
                let p = ui.painter();
                // Paper report preview is always print-safe white
                let light = active_palette(false);
                p.rect(
                    rect,
                    egui::Rounding::same(radius::CHIP),
                    theme::rgb(light.surfaces.surface),
                    egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_strong)),
                );
                // Brand header stripe on paper page
                let header_bar = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 6.0));
                p.rect_filled(header_bar, egui::Rounding::ZERO, theme::rgb(light.brand.brand));
                p.text(
                    rect.min + egui::vec2(18.0, 20.0),
                    egui::Align2::LEFT_TOP,
                    display_title,
                    egui::FontId::proportional(type_scale::TITLE),
                    theme::rgb(light.text.primary),
                );
                p.text(
                    rect.min + egui::vec2(18.0, 44.0),
                    egui::Align2::LEFT_TOP,
                    resolved_text,
                    egui::FontId::proportional(type_scale::SMALL),
                    theme::rgb(light.text.secondary),
                );
                let footer_lbl = if let Some((name, r, c)) = active_info {
                    format!("Active source: {name} ({r} rows × {c} cols) · Page 1 of 1")
                } else {
                    "Paginated A4 report · Flowing tables repeat headers · Page 1 of 1".to_string()
                };
                p.text(
                    egui::pos2(rect.left() + 18.0, rect.bottom() - 16.0),
                    egui::Align2::LEFT_BOTTOM,
                    footer_lbl,
                    egui::FontId::proportional(type_scale::CAPTION),
                    theme::rgb(light.text.tertiary),
                );
            });
    });

    action
}
