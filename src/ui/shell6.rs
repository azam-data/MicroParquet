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
}

#[derive(Debug)]
pub struct Shell6Ui {
    pub active_panel: Panel6,
    pub mode: AppMode,
    pub rail_collapsed: bool,
    /// R6: the window is narrower than `RAIL_AUTO_FOLD_W`: the rail shows icons whatever `rail_collapsed` says.
    pub rail_narrow: bool,
    pub visual_filter: VisualFilter,
    pub report_portrait: bool,
    pub report_title: String,
    pub report_narrative: String,
    pub report_status: Option<String>,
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
            visual_filter: VisualFilter::All,
            report_portrait: true,
            report_title: format!("{} Executive Report", micro_parquet::edition::APP_NAME),
            report_narrative: "This report summarises {{row_count}} rows across {{col_count}} columns from the active dataset.".to_string(),
            report_status: None,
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
        }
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
    ui.set_min_width(target_w);
    ui.set_max_width(target_w);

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
                let side = RAIL_COLLAPSED_W - 2.0 * micro_parquet::shell6::RAIL_FOLDED_MARGIN;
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
                    .min_size(egui::vec2(target_w - 2.0 * spacing::XS, RAIL_ITEM_H)),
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

/// Renders the calm DS1 Home hub: Connect data sources, try built-in offline samples, or jump to studios.
pub fn render_home_panel(
    ui: &mut egui::Ui,
    state: &Shell6Ui,
    has_tabs: bool,
    active_tab_name: Option<&str>,
) -> Option<HomeAction> {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let avail = ui.available_rect_before_wrap();
    tile::page_canvas(ui, avail, dark);

    let mut action: Option<HomeAction> = None;

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::none()
            .inner_margin(egui::Margin::same(spacing::LG))
            .show(ui, |ui| {
                // Hero header card
                tile::card_frame(dark)
                    .inner_margin(egui::Margin::same(spacing::LG))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                theme::semibold(micro_parquet::edition::APP_NAME)
                                    .size(22.0)
                                    .color(theme::rgb(pal.brand.brand)),
                            );
                            ui.add_space(spacing::SM);
                            chips::status_badge(
                                ui,
                                "100% Offline · Fail Loudly",
                                chips::BadgeTone::Info,
                            );
                        });
                        ui.add_space(spacing::XS);
                        ui.label(
                            egui::RichText::new(micro_parquet::edition::APP_ABOUT)
                                .size(type_scale::BODY)
                                .color(theme::rgb(pal.text.secondary)),
                        );
                        ui.add_space(spacing::SM);
                        ui.horizontal_wrapped(|ui| {
                            for step in ["1. Connect", "2. Explore", "3. Prepare", "4. Model", "5. Build", "6. Share"] {
                                let _ = chips::chip(ui, step, false);
                            }
                        });
                        if let Some(status) = &state.connector_status {
                            ui.add_space(spacing::SM);
                            chips::status_badge(ui, status, chips::BadgeTone::Good);
                        }
                    });

                ui.add_space(spacing::MD);

                // Section 1: Connect Data
                ui.label(
                    theme::semibold("Connect data")
                        .size(type_scale::TITLE)
                        .color(theme::rgb(pal.text.primary)),
                );
                ui.add_space(spacing::XS);
                tile::card_frame(dark)
                    .inner_margin(egui::Margin::same(spacing::MD))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if buttons::button(ui, "Open CSV / Parquet", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::OpenFile);
                            }
                            if buttons::button(ui, "Open Excel (.xlsx)", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::OpenExcel);
                            }
                            if buttons::button(ui, "Open JSON / NDJSON", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::OpenJson);
                            }
                            if buttons::button(ui, "Open HTML Table", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::OpenHtml);
                            }
                            if buttons::button(ui, "Open PDF Publication (.pdf)", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::OpenPdf);
                            }
                            if buttons::button(ui, "Inspect PDF Layout", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::InspectPdfLayout);
                            }
                            if buttons::button(ui, "Paste Clipboard", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::PasteClipboard);
                            }
                            if buttons::button(ui, "Append Folder", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::AppendFolder);
                            }
                        });
                    });

                ui.add_space(spacing::MD);

                // Section 2: Built-in Offline Sample Datasets
                ui.label(
                    theme::semibold("Try a built-in offline sample dataset")
                        .size(type_scale::TITLE)
                        .color(theme::rgb(pal.text.primary)),
                );
                ui.add_space(spacing::XS);
                // R6: as many cards in a row as fit (a frame does not wrap in `horizontal_wrapped`, so the rows are counted)
                let card_w = SAMPLE_CARD_W + 2.0 * spacing::MD + 2.0;
                let per_row = (((ui.available_width() + spacing::SM) / (card_w + spacing::SM)).floor() as usize).max(1);
                for row in SampleDataset::ALL.chunks(per_row) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = spacing::SM;
                    for ds in row.iter().copied() {
                        tile::card_frame(dark)
                            .inner_margin(egui::Margin::same(spacing::MD))
                            .show(ui, |ui| ui.vertical(|ui| {
                                ui.set_width(SAMPLE_CARD_W);
                                ui.label(
                                    theme::semibold(ds.label())
                                        .size(type_scale::TILE_TITLE)
                                        .color(theme::rgb(pal.text.primary)),
                                );
                                ui.add_space(spacing::XS);
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(ds.description())
                                            .size(type_scale::CAPTION)
                                            .color(theme::rgb(pal.text.secondary)),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(spacing::SM);
                                ui.horizontal(|ui| {
                                    if buttons::button(ui, "Load table", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                        action = Some(HomeAction::LoadSample {
                                            dataset: ds,
                                            auto_explore: false,
                                        });
                                    }
                                    if buttons::button(ui, "Auto-Explore", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                                        action = Some(HomeAction::LoadSample {
                                            dataset: ds,
                                            auto_explore: true,
                                        });
                                    }
                                });
                            }));
                    }
                });
                ui.add_space(spacing::SM);
                }

                ui.add_space(spacing::MD);

                // Section 3: Jump to Workspace
                ui.label(
                    theme::semibold("Jump to studio")
                        .size(type_scale::TITLE)
                        .color(theme::rgb(pal.text.primary)),
                );
                ui.add_space(spacing::XS);
                tile::card_frame(dark)
                    .inner_margin(egui::Margin::same(spacing::MD))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if has_tabs {
                                let lbl = active_tab_name
                                    .map(|n| format!("Explore '{n}'"))
                                    .unwrap_or_else(|| "Explore active table".into());
                                if buttons::button(ui, &lbl, buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                                    action = Some(HomeAction::ExploreActive);
                                }
                            }
                            if buttons::button(ui, "Measures & Formulas", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::GoPanel(Panel6::Measures));
                            }
                            if buttons::button(ui, "Visuals Studio", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::GoPanel(Panel6::Visuals));
                            }
                            if buttons::button(ui, "Dashboard Studio", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::GoPanel(Panel6::DashboardStudio));
                            }
                            if buttons::button(ui, "Report Studio (A4 PDF)", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::GoPanel(Panel6::ReportStudio));
                            }
                        });
                    });
            });
    });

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
                            theme::semibold("Formula Measure Editor (OB3d)")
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
                let _ = state.undo_global();
            }
            if ui
                .add_enabled(state.undo_stack.can_redo(), egui::Button::new("Redo"))
                .clicked()
            {
                let _ = state.redo_global();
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
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        theme::semibold("Report studio")
                            .size(type_scale::TITLE)
                            .color(theme::rgb(pal.text.primary)),
                    );
                    ui.add_space(spacing::MD);
                    buttons::segmented_control(
                        ui,
                        &mut state.report_portrait,
                        &[(true, "A4 Portrait"), (false, "A4 Landscape")],
                    );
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
                        ui.horizontal(|ui| {
                            ui.label(theme::semibold("Title:").size(type_scale::CAPTION));
                            ui.add(egui::TextEdit::singleline(&mut state.report_title).desired_width(340.0));
                        });
                        ui.add_space(spacing::XS);
                        ui.label(theme::semibold("Executive narrative (supports {{row_count}}, {{col_count}}, and {{MeasureName}} live placeholders):").size(type_scale::CAPTION));
                        ui.add(egui::TextEdit::multiline(&mut state.report_narrative).desired_rows(2).desired_width(520.0));
                    });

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
