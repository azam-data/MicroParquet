//! OB3a.3 + Live 6-Panel Shell: Shared 6-panel collapsible labelled rail, Home hub
//! (samples + general connectors), Measures panel (Stock/Flow/Ratio + live DAX formula tester),
//! Visuals shelf bar, and paginated Report studio (A4 Portrait/Landscape + PDF export),
//! shared by both Pivotry and MicroParquet.

use crate::ui::kit::{buttons, chips, nav};
use crate::ui::theme;
use crate::ui::tile;
use eframe::egui;
use micro_parquet::design::{active_palette, radius, spacing, stroke, type_scale};
use micro_parquet::formula_measures::Explanation;
use micro_parquet::measures::{MeasureEntry, MeasureKind, MeasureMeta, MeasureSource, TimePreset};
use micro_parquet::model::SavedFormulaMeasure;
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
    /// R10: the measures as they were (formula measures, and the model measures' folders and targets); `None`: this step did not
    /// touch them. The app holds the measures, so it fills this in.
    pub measures: Option<(Vec<SavedFormulaMeasure>, std::collections::BTreeMap<String, MeasureMeta>)>,
    /// R12: the report (title, page shape, blocks).
    pub report: micro_parquet::report_studio::ReportDesign,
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
    /// R12: the report the Report studio designs; saved in the project.
    pub report: micro_parquet::report_studio::ReportDesign,
    /// R12: the block open for editing, by id.
    pub report_selected: Option<String>,
    /// R12: why a measure of the report could not be worked out, by name.
    pub report_errors: std::collections::BTreeMap<String, String>,
    pub report_status: Option<String>,
    /// R13: the as-of date read from the data (the last date of the snapshot column), or why there is none.
    pub report_as_of: Option<Result<chrono::NaiveDate, String>>,
    /// R13: the logo of the page preview's header, by the picture's key.
    pub report_logo_tex: Option<ReportLogoTex>,
    /// R13: "Pick logo…" was pressed: the app opens the file dialog.
    pub report_pick_logo: bool,
    /// Freeform layout: the block being dragged to a new place, by id.
    pub report_drag: Option<String>,
    /// Freeform layout: each block's box on screen last frame, by id (where a dragged block can be dropped; the tests read it).
    pub report_block_rects: Vec<(String, egui::Rect)>,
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
    /// R10: the measure open in the editor (`None`: a new formula measure).
    pub measure_selected: Option<String>,
    /// R10: the date column a Stock formula measure closes on ("" = chosen from the column names).
    pub draft_date_column: String,
    /// R10: "How is this worked out?" of the measure named in `explain_for` (`None` while it is worked out).
    pub measure_explain: Option<Result<Explanation, String>>,
    pub explain_for: String,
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
            report: Default::default(),
            report_selected: None,
            report_errors: Default::default(),
            report_as_of: None,
            report_logo_tex: None,
            report_pick_logo: false,
            report_drag: None,
            report_block_rects: Vec::new(),
            report_status: None,
            report_edit_open: false,
            draft_measure: MeasureMeta::default(),
            draft_folder: String::new(),
            draft_rag_enabled: false,
            draft_rag_red: "50".to_string(),
            draft_rag_green: "80".to_string(),
            draft_rag_higher_better: true,
            formula_name: String::new(),
            formula_input: String::new(),
            formula_preview: None,
            formula_testing: false,
            measure_selected: None,
            draft_date_column: String::new(),
            measure_explain: None,
            explain_for: String::new(),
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
            measures: None,
            report: self.report.clone(),
            dashboard: None,
        }
    }

    /// R9: pushes the dashboard as it was before an edit (with the shelves and report as they are now) as one undo step.
    pub fn push_dashboard_undo(&mut self, label: impl Into<String>, before: &micro_parquet::dashboard::Dashboard) {
        let mut snap = self.capture_undo_snapshot();
        snap.dashboard = Some(Some(before.clone()));
        self.undo_stack.push(label, snap);
    }

    /// R9/R12: the report's title, page shape and blocks settle after the panel drew them. `pre` is the state before the widgets ran.
    /// In Viewer mode a change is refused and put back; in Author mode it is one undo step (`busy`: a text box still has the keyboard,
    /// so typing a title is one step). Returns whether the change was kept.
    pub fn settle_report_edit(&mut self, pre: Shell6UndoSnapshot, busy: bool) -> bool {
        let changed = pre.report != self.report;
        if !busy {
            self.report_edit_open = false;
        }
        if !changed {
            return true;
        }
        if self.mode.is_read_only() {
            self.report = pre.report;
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
        if snap.measures.is_some() {
            self.measure_explain = None;
            self.explain_for.clear();
        }
        self.report = snap.report;
        if self.report_selected.as_deref().is_some_and(|id| self.report.index_of(id).is_none()) {
            self.report_selected = None;
        }
        self.report_live_sig.clear();
        self.sync_shelves_to_chart_studio();
    }

    /// Pushes the current state onto `GlobalUndoStack` before a mutation.
    pub fn push_undo(&mut self, label: impl Into<String>) {
        let snap = self.capture_undo_snapshot();
        self.undo_stack.push(label, snap);
    }

    /// Undoes the last cross-panel action, returning its label if any.
    #[cfg(test)]
    pub fn undo_global(&mut self) -> Option<String> {
        let cur = self.capture_undo_snapshot();
        let (label, prev) = self.undo_stack.undo(cur)?;
        self.restore_undo_snapshot(prev);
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

    /// R10: opens a measure of the list in the editor (its formula, folder, kind and target), or a new formula measure (`None`).
    pub fn load_measure_draft(&mut self, entry: Option<&MeasureEntry>) {
        self.formula_preview = None;
        self.measure_explain = None;
        self.explain_for.clear();
        let Some(e) = entry else {
            self.measure_selected = None;
            self.formula_name.clear();
            self.formula_input.clear();
            self.draft_measure = MeasureMeta::default();
            self.draft_folder.clear();
            self.draft_rag_enabled = false;
            self.draft_date_column.clear();
            return;
        };
        self.measure_selected = Some(e.name.clone());
        self.formula_name = e.name.clone();
        self.formula_input = if e.source == MeasureSource::Formula { e.summary.clone() } else { String::new() };
        self.draft_folder = e.meta.folder.clone().unwrap_or_default();
        self.draft_date_column = e.meta.date_column.clone().unwrap_or_default();
        match e.meta.target_band {
            Some(rag) => {
                self.draft_rag_enabled = true;
                self.draft_rag_red = rag.red_threshold.to_string();
                self.draft_rag_green = rag.green_threshold.to_string();
                self.draft_rag_higher_better = rag.higher_is_better;
            }
            None => self.draft_rag_enabled = false,
        }
        self.draft_measure = e.meta.clone();
        self.draft_measure.kind = e.kind;
    }

    /// R10: the project's measures were replaced (a project opened, or a new one): the editor starts empty.
    pub fn reset_measures_ui(&mut self) {
        self.load_measure_draft(None);
        self.report_live_values.clear();
        self.report_live_sig.clear();
    }

    /// Build a `MeasureMeta` from the current draft controls (folder, kind, time presets, RAG target band).
    /// R10: a target band that can't be read (a limit that is not a number, red and green the wrong way round) is refused with
    /// the reason, never dropped.
    pub fn build_draft_meta(&self) -> Result<MeasureMeta, String> {
        let mut meta = self.draft_measure.clone();
        let f = self.draft_folder.trim();
        meta.folder = if f.is_empty() { None } else { Some(f.to_string()) };
        let d = self.draft_date_column.trim();
        meta.date_column = if d.is_empty() || meta.kind != MeasureKind::Stock { None } else { Some(d.to_string()) };
        meta.target_band = if self.draft_rag_enabled {
            let num = |t: &str, which: &str| -> Result<f64, String> {
                t.trim().replace(',', "").parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("The {which} limit '{}' is not a number.", t.trim()))
            };
            let band = micro_parquet::measures::RagBand {
                red_threshold: num(&self.draft_rag_red, "red")?,
                green_threshold: num(&self.draft_rag_green, "green")?,
                higher_is_better: self.draft_rag_higher_better,
            };
            if let Some(why) = band.refusal() {
                return Err(why);
            }
            Some(band)
        } else {
            None
        };
        Ok(meta)
    }
}

/// Actions triggered on the Measures panel (evaluated off the UI thread on the full table).
#[derive(Clone, Debug, PartialEq)]
pub enum MeasuresAction {
    /// Work out the formula in the editor on the open table, with each part (it is not saved).
    TestLive { name: String, formula: String, meta: MeasureMeta },
    /// "How is this worked out?" of a saved measure.
    Explain(String),
    /// Save the formula measure in the editor (`original`: the name it had, when it is being edited).
    SaveFormula { original: Option<String>, name: String, formula: String, meta: MeasureMeta },
    /// Save the folder and target of a model measure (its calculation is edited in Model \u{25b8} Measures).
    SaveMeta { name: String, meta: MeasureMeta },
    DeleteFormula(String),
    /// Open Model \u{25b8} Measures to change how a model measure is worked out.
    EditModelMeasure,
    /// R11: put the formula measure on a new KPI card of the dashboard's open page (with its target band), over the open table.
    SendToKpi(String),
    /// R11: add the formula measure's value (and its target band) to the report's narrative as live placeholders.
    SendToReport(String),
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
#[cfg(test)]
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
                                let more: [(&str, HomeAction); 7] = [
                                    ("Open CSV / Parquet", HomeAction::OpenFile),
                                    ("Open Excel (.xlsx)", HomeAction::OpenExcel),
                                    ("Open JSON / NDJSON", HomeAction::OpenJson),
                                    ("Open HTML table", HomeAction::OpenHtml),
                                    ("Open PDF publication", HomeAction::OpenPdf),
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

/// R10: what the Measures panel needs from the app: every measure in one list, whether a table is open, and its date columns.
pub struct MeasuresView<'a> {
    pub list: &'a [MeasureEntry],
    pub has_active_table: bool,
    /// The open table's date columns (for the date a Stock formula measure closes on).
    pub date_columns: &'a [String],
    /// Model measures (column, ratio, plan) can be made here: a project is open.
    pub can_make_model_measures: bool,
}

/// The OB3a Measures panel with no app behind it (the layout tests).
#[cfg(test)]
pub fn render_measures_panel(ui: &mut egui::Ui, state: &mut Shell6Ui, list: &[MeasureEntry]) {
    let view = MeasuresView { list, has_active_table: false, date_columns: &[], can_make_model_measures: false };
    let _ = render_measures_panel_with_df(ui, state, &view);
}

fn caption(ui: &mut egui::Ui, text: &str, colour: egui::Color32) {
    ui.label(egui::RichText::new(text).size(type_scale::CAPTION).color(colour));
}

/// R10: the Measures panel. One list of every measure (formula measures and the model's column, ratio and plan measures), by folder,
/// each with its kind (Stock, Flow, Ratio) and its red/amber/green target; the editor of the one picked; and "How is this worked
/// out?", which shows the formula, its filters, the rows it reads and the value of each part.
pub fn render_measures_panel_with_df(ui: &mut egui::Ui, state: &mut Shell6Ui, view: &MeasuresView) -> Option<MeasuresAction> {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let primary = theme::rgb(pal.text.primary);
    let secondary = theme::rgb(pal.text.secondary);
    let avail = ui.available_rect_before_wrap();
    tile::page_canvas(ui, avail, dark);
    let mut action: Option<MeasuresAction> = None;
    let selected_entry: Option<MeasureEntry> = state.measure_selected.as_ref().and_then(|n| view.list.iter().find(|e| e.name == *n)).cloned();
    if state.measure_selected.is_some() && selected_entry.is_none() {
        // the measure was deleted or renamed elsewhere (undo, Model > Measures): the editor starts a new one
        state.load_measure_draft(None);
    }

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::none().inner_margin(egui::Margin::same(spacing::MD)).show(ui, |ui| {
            ui.label(theme::semibold("Measures").size(type_scale::TITLE).color(primary));
            caption(ui, "Every measure of the project in one list: formula measures and the column, ratio and plan measures of the model.", secondary);
            ui.add_space(spacing::SM);

            // R10: on a wide window the explanation sits beside the list and the editor
            if ui.available_width() >= MEASURES_TWO_COLUMNS_W {
                ui.columns(2, |cols| {
                    let (l, r) = cols.split_at_mut(1);
                    measures_list_and_editor(&mut l[0], state, view, selected_entry.as_ref(), &mut action);
                    measures_explain(&mut r[0], state, view);
                });
            } else {
                measures_list_and_editor(ui, state, view, selected_entry.as_ref(), &mut action);
                ui.add_space(spacing::MD);
                measures_explain(ui, state, view);
            }
        });
    });
    action
}

/// The Measures panel shows the explanation beside the list from this width (points).
const MEASURES_TWO_COLUMNS_W: f32 = 1100.0;

/// The list of every measure and the editor of the one picked.
fn measures_list_and_editor(ui: &mut egui::Ui, state: &mut Shell6Ui, view: &MeasuresView, selected_entry: Option<&MeasureEntry>, action: &mut Option<MeasuresAction>) {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let primary = theme::rgb(pal.text.primary);
    let secondary = theme::rgb(pal.text.secondary);
    let read_only = state.mode.is_read_only();
    // ------------------------------------------------------------------ the list
    tile::card_frame(dark).inner_margin(egui::Margin::same(spacing::LG)).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::semibold(&format!("All measures ({})", view.list.len())).size(type_scale::TILE_TITLE).color(primary));
            let new_resp = ui.add_enabled_ui(!read_only, |ui| buttons::button(ui, "New formula measure", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default())).inner;
            if !read_only && new_resp.clicked() {
                state.load_measure_draft(None);
            }
            if view.can_make_model_measures {
                let r = ui.add_enabled_ui(!read_only, |ui| buttons::button(ui, "Column, ratio or plan measure\u{2026}", buttons::ButtonVariant::Ghost, buttons::ButtonOpts::default())).inner;
                if !read_only && r.on_hover_text("Model \u{25b8} Measures: a column over time, a ratio of measures, or a budget").clicked() {
                    *action = Some(MeasuresAction::EditModelMeasure);
                }
            }
        });
        ui.add_space(spacing::XS);
        if view.list.is_empty() {
            caption(ui, "No measures yet. Write a formula below, such as SUM(Balance) or DIVIDE(SUM(Interest), SUM(Balance)).", secondary);
        }
        let mut folder: Option<String> = None;
        for e in view.list {
            let f = if e.folder().is_empty() { "No folder".to_string() } else { e.folder().to_string() };
            if folder.as_deref() != Some(f.as_str()) {
                ui.add_space(spacing::XS);
                ui.label(theme::semibold(&format!("{} {}", theme::ph::FOLDER, f)).size(type_scale::CAPTION).color(secondary));
                folder = Some(f);
            }
            ui.horizontal_wrapped(|ui| {
                ui.add_space(spacing::MD);
                let picked = state.measure_selected.as_deref() == Some(e.name.as_str());
                if chips::chip(ui, &e.name, picked).clicked() {
                    state.load_measure_draft(Some(e));
                }
                chips::status_badge(ui, e.kind.word(), chips::BadgeTone::Brand);
                chips::status_badge(ui, e.source.label(), chips::BadgeTone::Neutral);
                if let Some(b) = e.meta.target_band {
                    chips::status_badge(ui, &format!("Target: {}", b.words()), chips::BadgeTone::Neutral);
                }
                if e.clash {
                    chips::status_badge(ui, "Two measures have this name: rename one", chips::BadgeTone::Warn);
                }
                if e.source == MeasureSource::Formula && !read_only {
                    // R11: Send to a dashboard KPI card or into the report's text
                    ui.menu_button(format!("Send to {}", theme::ph::CARET_DOWN), |ui| {
                        let card = ui.add_enabled(view.has_active_table, egui::Button::new("Dashboard KPI card")).on_disabled_hover_text("Open a table first: the card works the measure out on it.");
                        if card.clicked() {
                            *action = Some(MeasuresAction::SendToKpi(e.name.clone()));
                            ui.close_menu();
                        }
                        if ui.button("Report text").clicked() {
                            *action = Some(MeasuresAction::SendToReport(e.name.clone()));
                            ui.close_menu();
                        }
                    });
                }
                if buttons::button(ui, "How is this worked out?", buttons::ButtonVariant::Ghost, buttons::ButtonOpts::default()).clicked() {
                    state.load_measure_draft(Some(e));
                    state.explain_for = e.name.clone();
                    if e.source == MeasureSource::Formula {
                        if view.has_active_table {
                            state.measure_explain = None;
                            state.formula_testing = true;
                            *action = Some(MeasuresAction::Explain(e.name.clone()));
                        } else {
                            state.measure_explain = Some(Err("Open a table first: a formula measure is worked out on the open table.".to_string()));
                        }
                    }
                }
            });
            let short: String = e.summary.chars().take(140).collect();
            ui.horizontal(|ui| {
                ui.add_space(spacing::MD * 2.0);
                caption(ui, &short, secondary);
            });
        }
    });

    ui.add_space(spacing::MD);

    // ------------------------------------------------------------------ the editor
    tile::card_frame(dark).inner_margin(egui::Margin::same(spacing::LG)).show(ui, |ui| {
        let model_measure = selected_entry.filter(|e| e.source != MeasureSource::Formula);
        let heading = match (selected_entry, model_measure) {
            (None, _) => "New formula measure".to_string(),
            (Some(e), Some(_)) => format!("{} ({} measure)", e.name, e.source.label().to_lowercase()),
            (Some(e), None) => format!("Edit {}", e.name),
        };
        ui.label(theme::semibold(&heading).size(type_scale::TILE_TITLE).color(primary));
        if let Some(e) = model_measure {
            for line in e.summary.split("; ") {
                caption(ui, line, secondary);
            }
            ui.horizontal_wrapped(|ui| {
                chips::status_badge(ui, e.kind.label(), chips::BadgeTone::Brand);
                caption(ui, "The kind follows the calculation.", secondary);
                if view.can_make_model_measures && !read_only && buttons::button(ui, "Change the calculation\u{2026}", buttons::ButtonVariant::Ghost, buttons::ButtonOpts::default()).clicked() {
                    *action = Some(MeasuresAction::EditModelMeasure);
                }
            });
        } else {
            caption(ui, "SUM, AVG, MIN, MAX, COUNT of a column; WAVG(Rate, Balance); [Another measure]; + - * /; DIVIDE(a, b); CALCULATE(expr, Column = \"Value\", ALL(Column)); RANK(expr, Column); RUNNING_TOTAL(expr, Column). A linked table's column: 'Branch master'[Region].", secondary);
            ui.add_space(spacing::XS);
            ui.horizontal(|ui| {
                ui.label(theme::semibold("Name").size(type_scale::CAPTION));
                ui.add(egui::TextEdit::singleline(&mut state.formula_name).hint_text("Net interest").desired_width(220.0));
            });
            ui.horizontal(|ui| {
                ui.label(theme::semibold("Formula").size(type_scale::CAPTION));
                ui.add(egui::TextEdit::singleline(&mut state.formula_input).hint_text("SUM(Interest) - SUM(Expense)").font(egui::TextStyle::Monospace).desired_width(420.0));
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::semibold("Kind").size(type_scale::CAPTION));
                for k in MeasureKind::ALL {
                    if chips::chip(ui, k.label(), state.draft_measure.kind == k).clicked() {
                        state.draft_measure.kind = k;
                    }
                }
            });
            if state.draft_measure.kind == MeasureKind::Stock {
                ui.horizontal_wrapped(|ui| {
                    caption(ui, "A balance is read on the last date only. Date of the balances:", secondary);
                    let shown = if state.draft_date_column.is_empty() { "Chosen from the column names".to_string() } else { state.draft_date_column.clone() };
                    crate::ui::colpick::SearchCombo::from_id_salt("measure_stock_date").selected_text(shown).show_ui(ui, view.date_columns.len(), |ui, pick_q| {
                        ui.selectable_value(&mut state.draft_date_column, String::new(), "Chosen from the column names");
                        for d in view.date_columns.iter().filter(|pick_c| crate::ui::colpick::hit(pick_q, pick_c)) {
                            ui.selectable_value(&mut state.draft_date_column, d.clone(), d);
                        }
                    });
                });
            }
        }
        ui.add_space(spacing::XS);
        ui.horizontal(|ui| {
            ui.label(theme::semibold("Folder").size(type_scale::CAPTION));
            ui.add(egui::TextEdit::singleline(&mut state.draft_folder).hint_text("Income").desired_width(180.0));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::semibold("Time presets").size(type_scale::CAPTION));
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
        ui.horizontal_wrapped(|ui| {
            buttons::checkbox(ui, &mut state.draft_rag_enabled, "Target (red, amber, green)", None);
            if state.draft_rag_enabled {
                ui.label(theme::semibold("Red").size(type_scale::CAPTION));
                ui.add(egui::TextEdit::singleline(&mut state.draft_rag_red).desired_width(64.0));
                ui.label(theme::semibold("Green").size(type_scale::CAPTION));
                ui.add(egui::TextEdit::singleline(&mut state.draft_rag_green).desired_width(64.0));
                buttons::checkbox(ui, &mut state.draft_rag_higher_better, "Higher is better", None);
            }
        });
        ui.add_space(spacing::SM);
        ui.horizontal_wrapped(|ui| {
            if model_measure.is_none() && buttons::button(ui, "Test live", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                match state.build_draft_meta() {
                    Err(why) => state.formula_preview = Some(format!("Error: {why}")),
                    Ok(_) if !view.has_active_table => state.formula_preview = Some("Error: Open a table first: a formula measure is worked out on the open table.".to_string()),
                    Ok(meta) => {
                        state.formula_testing = true;
                        state.formula_preview = None;
                        state.measure_explain = None;
                        let name = if state.formula_name.trim().is_empty() { "New measure".to_string() } else { state.formula_name.trim().to_string() };
                        state.explain_for = name.clone();
                        *action = Some(MeasuresAction::TestLive { name, formula: state.formula_input.clone(), meta });
                    }
                }
            }
            let save_label = if model_measure.is_some() { "Save folder and target" } else { "Save measure" };
            let save_resp = ui
                .add_enabled_ui(!read_only, |ui| buttons::button(ui, save_label, buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()))
                .inner
                .on_disabled_hover_text("Viewer mode is read-only. Switch to Author mode to edit.");
            if !read_only && save_resp.clicked() {
                match state.build_draft_meta() {
                    Err(why) => state.formula_preview = Some(format!("Error: {why}")),
                    Ok(meta) => {
                        *action = Some(match model_measure {
                            Some(e) => MeasuresAction::SaveMeta { name: e.name.clone(), meta },
                            None => MeasuresAction::SaveFormula { original: state.measure_selected.clone(), name: state.formula_name.trim().to_string(), formula: state.formula_input.clone(), meta },
                        });
                    }
                }
            }
            if let (Some(e), None) = (selected_entry, model_measure) {
                let del = ui.add_enabled_ui(!read_only, |ui| buttons::button(ui, "Delete", buttons::ButtonVariant::Ghost, buttons::ButtonOpts::default())).inner;
                if !read_only && del.clicked() {
                    *action = Some(MeasuresAction::DeleteFormula(e.name.clone()));
                }
            }
            if read_only {
                chips::status_badge(ui, "Viewer mode (read-only)", chips::BadgeTone::Warn);
            }
            if state.formula_testing {
                chips::status_badge(ui, "Working out on the whole table\u{2026}", chips::BadgeTone::Info);
            }
        });
        if let Some(prev) = &state.formula_preview {
            ui.add_space(spacing::XS);
            let tone = if prev.starts_with("Error") { chips::BadgeTone::Bad } else { chips::BadgeTone::Good };
            chips::status_badge(ui, prev, tone);
        }
    });

}

/// "How is this worked out?" of the measure asked about.
fn measures_explain(ui: &mut egui::Ui, state: &mut Shell6Ui, view: &MeasuresView) {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let primary = theme::rgb(pal.text.primary);
    let secondary = theme::rgb(pal.text.secondary);
    // ------------------------------------------------------------------ How is this worked out?
    if !state.explain_for.is_empty() {
        ui.add_space(spacing::MD);
        tile::card_frame(dark).inner_margin(egui::Margin::same(spacing::LG)).show(ui, |ui| {
            ui.label(theme::semibold(&format!("How is [{}] worked out?", state.explain_for)).size(type_scale::TILE_TITLE).color(primary));
            let model_entry = view.list.iter().find(|e| e.name == state.explain_for && e.source != MeasureSource::Formula);
            if let Some(e) = model_entry {
                for line in e.summary.split("; ") {
                    caption(ui, line, primary);
                }
                caption(ui, &format!("{}. Its number depends on the period of the pivot or KPI card it is in; on a pivot cell, Show rows lists the rows behind it.", e.kind.label()), secondary);
                return;
            }
            match &state.measure_explain {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        caption(ui, "Working out on the whole table\u{2026}", secondary);
                    });
                }
                Some(Err(why)) => {
                    chips::status_badge(ui, why, chips::BadgeTone::Bad);
                }
                Some(Ok(x)) => explanation_body(ui, x, primary, secondary),
            }
        });
    }
}

/// The body of "How is this worked out?": the value, the formula, the rows read, the filters, each part and the first rows.
fn explanation_body(ui: &mut egui::Ui, x: &Explanation, primary: egui::Color32, secondary: egui::Color32) {
    ui.label(egui::RichText::new(&x.value_text).size(type_scale::TITLE).color(primary));
    ui.label(egui::RichText::new(&x.formula).monospace().color(primary));
    caption(ui, &format!("{} \u{b7} reads {} of {} rows of the open table (the whole table after its steps, total rows left out)", x.kind.label(), micro_parquet::models::format_with_commas(x.rows_read as f64, 0), micro_parquet::models::format_with_commas(x.table_rows as f64, 0)), secondary);
    if let Some(n) = &x.stock_note {
        caption(ui, n, secondary);
    }
    ui.add_space(spacing::XS);
    ui.label(theme::semibold("Filters").size(type_scale::CAPTION));
    if x.filters.is_empty() {
        caption(ui, "None: every row it reads counts.", secondary);
    }
    for f in &x.filters {
        caption(ui, &format!("\u{2022} {}", f), secondary);
    }
    ui.add_space(spacing::XS);
    ui.label(theme::semibold("Step by step").size(type_scale::CAPTION));
    egui::Grid::new("measure_explain_parts").num_columns(2).spacing([spacing::LG, 2.0]).show(ui, |ui| {
        for l in &x.lines {
            ui.horizontal(|ui| {
                ui.add_space(l.depth as f32 * spacing::MD);
                caption(ui, &l.text, primary);
            });
            ui.label(egui::RichText::new(&l.value).size(type_scale::CAPTION).monospace().color(primary));
            ui.end_row();
        }
    });
    for n in &x.notes {
        ui.add_space(spacing::XS);
        chips::status_badge(ui, n, chips::BadgeTone::Warn);
    }
    if !x.sample_columns.is_empty() {
        ui.add_space(spacing::XS);
        ui.label(theme::semibold(&format!("Its rows (first {} of {})", x.sample.len(), micro_parquet::models::format_with_commas(x.rows_read as f64, 0))).size(type_scale::CAPTION));
        egui::ScrollArea::horizontal().id_salt("measure_explain_rows").show(ui, |ui| {
            egui::Grid::new("measure_explain_rows_grid").striped(true).spacing([spacing::LG, 2.0]).show(ui, |ui| {
                for c in &x.sample_columns {
                    ui.label(theme::semibold(c).size(type_scale::CAPTION));
                }
                ui.end_row();
                for r in &x.sample {
                    for v in r {
                        caption(ui, v, primary);
                    }
                    ui.end_row();
                }
            });
        });
    }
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
            // U2: the four shelves sit side by side in one row (they were stacked and took about 200 px from the chart).
            // Each column has its name and "+ Add" on the first line and its fields, wrapped, under it.
            ui.columns(shelves.len(), |cols| {
            for ((shelf_name, items), ui) in shelves.into_iter().zip(cols.iter_mut()) {
                ui.horizontal(|ui| {
                    ui.label(
                        theme::semibold(shelf_name)
                            .size(type_scale::CAPTION)
                            .color(theme::rgb(pal.text.secondary)),
                    );
                    if !read_only && !names.is_empty() {
                        ui.menu_button("+ Add", |ui| {
                            // R20: type to find a column instead of scrolling through all of them.
                            let q = crate::ui::colpick::search_field(ui, ui.id().with(("shelf_add", shelf_name)), names.len());
                            crate::ui::colpick::no_match(ui, &q, names.iter().any(|c| crate::ui::colpick::hit(&q, c)));
                            egui::ScrollArea::vertical().max_height(theme::PICK_MENU_LIST_H).show(ui, |ui| {
                                for col in names.iter().filter(|c| crate::ui::colpick::hit(&q, c)) {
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
                ui.horizontal_wrapped(|ui| {
                    if items.is_empty() {
                        ui.label(
                            egui::RichText::new("No fields")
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
                });
            }
            });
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
#[cfg(test)]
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

/// R12: what the Report studio shows that the app holds.
#[derive(Clone, Debug)]
pub struct ReportCtx {
    /// The open table: (title, rows, columns).
    pub active_info: Option<(String, usize, usize)>,
    /// The measures a token or KPI strip can name.
    pub measures: Vec<String>,
    /// (project key, title) of the pivot tabs, the chart tabs and the data tabs.
    pub pivot_tabs: Vec<(String, String)>,
    pub chart_tabs: Vec<(String, String)>,
    pub data_tabs: Vec<(String, String)>,
    /// R13: the as-of date read from the data ("31 Oct 2026"), or why there is none.
    pub as_of: Result<String, String>,
}

impl Default for ReportCtx {
    fn default() -> Self {
        Self { active_info: None, measures: Vec::new(), pivot_tabs: Vec::new(), chart_tabs: Vec::new(), data_tabs: Vec::new(), as_of: Err("no table is open".to_string()) }
    }
}

/// R12: the widest an A4 page is drawn, portrait and landscape (points).
pub const REPORT_PAGE_W_PORTRAIT: f32 = 560.0;
pub const REPORT_PAGE_W_LANDSCAPE: f32 = 800.0;

/// Renders the Report studio with no data blocks drawn (the tests of the shell).
#[cfg(test)]
pub fn render_report_studio_panel(ui: &mut egui::Ui, state: &mut Shell6Ui, title: &str) {
    let _ = render_report_studio_panel_live(ui, state, title, &ReportCtx::default(), &mut |_, _, _| {});
}

enum BlockOp {
    Select(String),
    Shift(String, bool),
    Remove(String),
    /// Freeform layout: a dragged block dropped next to another block.
    Place(String, String, micro_parquet::report_studio::DropSide),
    /// Freeform layout: a block's width, in percent of the page's content width (from its handle or its Width list).
    Width(String, f32),
    /// Freeform layout: beside the block before it, or on a line of its own.
    Beside(String, bool),
    /// Freeform layout: a block's height in mm of the printed page (`None`: Auto), from its bottom edge or its Height list.
    Height(String, Option<f32>),
    /// Freeform layout: the block takes the height of the tallest block on its line.
    SameHeight(String, bool),
}

/// Freeform layout: the gap between two blocks on one line of the page preview (points).
const REPORT_ROW_GAP: f32 = spacing::SM;
/// Freeform layout: how wide the grab strip on a block's right edge is (points).
const REPORT_HANDLE_W: f32 = spacing::SM;
/// The narrowest a KPI card of the report is drawn (points).
const REPORT_KPI_CARD_W: f32 = 120.0;
/// Freeform layout: a block narrower than this leaves its width off its toolbar (the Width list shows it) (points).
const REPORT_TOOLBAR_PCT_MIN_W: f32 = 260.0;
/// Freeform layout: the widths the Width list offers (percent).
const REPORT_WIDTHS: [u8; 6] = [100, 75, 60, 50, 40, 25];
/// Freeform layout: the heights the Height list offers (mm of the printed page), besides Auto.
const REPORT_HEIGHTS: [u16; 7] = [40, 60, 80, 100, 120, 150, 200];
/// Freeform layout: the room under a chart on the printed page (mm); a block's height includes it.
const REPORT_CHART_GAP_MM: f32 = 4.0;
/// Freeform layout: the shortest a chart is drawn in the page preview (mm of the printed page).
const REPORT_CHART_MIN_MM: f32 = 10.0;

/// Freeform layout: where a block dropped at `pos` goes next to the block in `rect`: its left or right quarter puts it beside,
/// else the top or bottom half puts it on a line above or below.
pub fn report_drop_side(rect: egui::Rect, pos: egui::Pos2) -> micro_parquet::report_studio::DropSide {
    use micro_parquet::report_studio::DropSide;
    let fx = (pos.x - rect.left()) / rect.width().max(1.0);
    if fx < 0.25 {
        DropSide::Left
    } else if fx > 0.75 {
        DropSide::Right
    } else if pos.y < rect.center().y {
        DropSide::Above
    } else {
        DropSide::Below
    }
}

impl Shell6Ui {
    /// R12: the report's title as shown, or `fallback` while it has none.
    pub fn report_title_or<'a>(&'a self, fallback: &'a str) -> &'a str {
        let t = self.report.title.trim();
        if t.is_empty() { fallback } else { t }
    }

    /// R12: the live values a report's tokens read: the measures worked out by the engine, and the open table's size.
    pub fn report_live_with(&self, active_info: Option<(usize, usize)>) -> std::collections::HashMap<String, String> {
        // a number reads with thousands separators, at the two decimals the engine gave it (the PDF uses these same words)
        let mut live: std::collections::HashMap<String, String> = self
            .report_live_values
            .iter()
            .map(|(k, v)| (k.clone(), v.parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| micro_parquet::models::format_with_commas(x, 2)).unwrap_or_else(|| v.clone())))
            .collect();
        let (r, c) = active_info.unwrap_or((0, 0));
        live.insert("row_count".to_string(), micro_parquet::models::format_with_commas(r as f64, 0));
        live.insert("col_count".to_string(), c.to_string());
        live
    }
}

/// R12: the Report studio designer: A4 pages of blocks (heading, text with live tokens, KPI strip, table, chart, page break)
/// that are added, moved and deleted, one undo step each. Tables and charts are drawn by `draw_data` (the app has their numbers).
pub fn render_report_studio_panel_live(
    ui: &mut egui::Ui,
    state: &mut Shell6Ui,
    fallback_title: &str,
    rc: &ReportCtx,
    draw_data: &mut dyn FnMut(&mut egui::Ui, &micro_parquet::report_studio::DesignBlock, f32),
) -> Option<ReportStudioAction> {
    use micro_parquet::report_studio::{DesignBlockKind, Orientation};
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let light = active_palette(false);
    let avail = ui.available_rect_before_wrap();
    tile::page_canvas(ui, avail, dark);
    let read_only = state.mode.is_read_only();
    let mut action: Option<ReportStudioAction> = None;
    let pre_report_edit = state.capture_undo_snapshot();
    let live = state.report_live_with(rc.active_info.as_ref().map(|(_, r, c)| (*r, *c)));
    let mut ops: Vec<BlockOp> = Vec::new();

    egui::ScrollArea::vertical().id_salt("report_studio_scroll").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::none().inner_margin(egui::Margin::same(spacing::MD)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::semibold("Report studio").size(type_scale::TITLE).color(theme::rgb(pal.text.primary)));
                ui.add_space(spacing::MD);
                ui.add_enabled_ui(!read_only, |ui| {
                    buttons::segmented_control(ui, &mut state.report.orientation, &[(Orientation::Portrait, "A4 Portrait"), (Orientation::Landscape, "A4 Landscape")]);
                });
                ui.add_space(spacing::MD);
                if buttons::button(ui, "Export Vector PDF", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                    action = Some(ReportStudioAction::ExportPdf);
                }
                if state.report_live_loading {
                    chips::status_badge(ui, "Working out the measures on the whole table\u{2026}", chips::BadgeTone::Info);
                }
            });
            if let Some(status) = &state.report_status {
                ui.add_space(spacing::XS);
                chips::status_badge(ui, status, chips::BadgeTone::Info);
            }
            ui.add_space(spacing::SM);
            ui.add_enabled_ui(!read_only, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::semibold("Title:").size(type_scale::CAPTION));
                    ui.add(egui::TextEdit::singleline(&mut state.report.title).hint_text(fallback_title).desired_width(320.0));
                    ui.add_space(spacing::MD);
                    ui.label(theme::semibold("Measures worked out on:").size(type_scale::CAPTION));
                    let open = rc.active_info.as_ref().map(|(t, _, _)| format!("Automatic ({t})")).unwrap_or_else(|| "Automatic (the open data table, else the first that fits)".to_string());
                    let shown = if state.report.data_tab.is_empty() {
                        open.clone()
                    } else {
                        rc.data_tabs.iter().find(|(k, _)| *k == state.report.data_tab).map(|(_, t)| t.clone()).unwrap_or_else(|| format!("{} (not open)", state.report.data_tab))
                    };
                    egui::ComboBox::from_id_salt("report_data_tab").selected_text(shown).show_ui(ui, |ui| {
                        ui.selectable_value(&mut state.report.data_tab, String::new(), open);
                        for (k, t) in &rc.data_tabs {
                            ui.selectable_value(&mut state.report.data_tab, k.clone(), t);
                        }
                    });
                });
                // R13: the running header (logo, title, as-of date) and footer (words, Page n of N) of every page
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::semibold("Header and footer:").size(type_scale::CAPTION));
                    match &state.report.logo {
                        Some(l) => {
                            ui.label(egui::RichText::new(format!("Logo: {}", l.name)).size(type_scale::CAPTION));
                            if buttons::button(ui, "Remove logo", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                state.report.logo = None;
                            }
                        }
                        None => {
                            if buttons::button(ui, &format!("{} Pick logo\u{2026}", theme::ph::PLUS), buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                state.report_pick_logo = true;
                            }
                        }
                    }
                    let mut show_as_of = !state.report.hide_as_of;
                    let as_of_label = match &rc.as_of {
                        Ok(d) => format!("As-of date ({d})"),
                        Err(_) => "As-of date".to_string(),
                    };
                    if ui.checkbox(&mut show_as_of, as_of_label).changed() {
                        state.report.hide_as_of = !show_as_of;
                    }
                    let mut pages = !state.report.hide_page_numbers;
                    if ui.checkbox(&mut pages, "Page n of N").changed() {
                        state.report.hide_page_numbers = !pages;
                    }
                    ui.label(egui::RichText::new("Footer:").size(type_scale::CAPTION));
                    ui.add(egui::TextEdit::singleline(&mut state.report.footer).hint_text("Confidential: management only").desired_width(220.0));
                });
                if let (Err(why), false) = (&rc.as_of, state.report.hide_as_of) {
                    if why != "being worked out" {
                        ui.label(egui::RichText::new(format!("No as-of date in the header: {why}.")).size(type_scale::CAPTION).color(theme::rgb(pal.text.tertiary)));
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::semibold("Add:").size(type_scale::CAPTION));
                    for kind in DesignBlockKind::starters() {
                        let label = format!("{} {}", theme::ph::PLUS, kind.label());
                        if buttons::button(ui, &label, buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                            let after = state.report_selected.clone();
                            let id = state.report.add(kind, after.as_deref());
                            state.report_selected = Some(id);
                        }
                    }
                });
            });
            if !state.report_errors.is_empty() {
                for (m, e) in &state.report_errors {
                    chips::status_badge(ui, &format!("[{m}] could not be worked out: {e}"), chips::BadgeTone::Bad);
                }
            }
            ui.add_space(spacing::SM);

            let portrait = state.report.orientation == Orientation::Portrait;
            let (wmm, hmm) = state.report.paper.dims_mm(state.report.orientation);
            let max_w = if portrait { REPORT_PAGE_W_PORTRAIT } else { REPORT_PAGE_W_LANDSCAPE };
            let page_w = max_w.min(ui.available_width() - spacing::MD).max(240.0);
            let page_h = page_w * hmm / wmm;
            let pad = spacing::LG;
            let pages = state.report.page_rows();
            let n_pages = pages.len();
            let title = state.report_title_or(fallback_title).to_string();
            let n_blocks = state.report.blocks.len();
            let (footer, hide_as_of, hide_pages) = (state.report.footer.trim().to_string(), state.report.hide_as_of, state.report.hide_page_numbers);
            let logo_tex = report_logo_texture(ui.ctx(), state);
            let mut block_rects: Vec<(String, egui::Rect)> = Vec::new();
            let dragging = state.report_drag.clone();
            for (pi, rows) in pages.iter().enumerate() {
                let idxs: Vec<usize> = rows.iter().flatten().copied().collect();
                ui.label(egui::RichText::new(format!("Page {} of {}", pi + 1, n_pages)).size(type_scale::CAPTION).color(theme::rgb(pal.text.tertiary)));
                let resp = egui::Frame::none()
                    .fill(theme::rgb(light.surfaces.surface))
                    .stroke(egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_strong)))
                    .rounding(egui::Rounding::same(radius::CHIP))
                    .inner_margin(egui::Margin::same(pad))
                    .show(ui, |ui| {
                        // the paper is always print-white: its words and controls are drawn light
                        *ui.visuals_mut() = egui::Visuals::light();
                        ui.set_width(page_w - 2.0 * pad);
                        ui.set_min_height(page_h - 2.0 * pad);
                        let inner_w = page_w - 2.0 * pad;
                        let brand = theme::rgb(light.brand.brand);
                        // R13: the running header as the PDF prints it: logo, title, as-of date at the right
                        ui.horizontal(|ui| {
                            if let Some((_, tex)) = &logo_tex {
                                let [tw, th] = tex.size();
                                let h = 22.0_f32;
                                let wl = (h * tw as f32 / th.max(1) as f32).min(100.0);
                                ui.add(egui::Image::new((tex.id(), egui::vec2(wl, wl * th as f32 / tw.max(1) as f32))));
                            }
                            ui.label(theme::semibold(&title).size(type_scale::CAPTION).color(theme::rgb(light.text.primary)));
                            if let (Ok(d), false) = (&rc.as_of, hide_as_of) {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(egui::RichText::new(format!("As of {d}")).size(type_scale::CAPTION).color(theme::rgb(light.text.secondary)));
                                });
                            }
                        });
                        let (bar, _) = ui.allocate_exact_size(egui::vec2(inner_w, 2.0), egui::Sense::hover());
                        ui.painter().rect_filled(bar, egui::Rounding::ZERO, brand);
                        if pi == 0 {
                            ui.add(egui::Label::new(theme::semibold(&title).size(type_scale::TITLE).color(theme::rgb(light.text.primary))).wrap());
                            ui.add_space(spacing::SM);
                        }
                        if idxs.is_empty() || (idxs.len() == 1 && state.report.blocks.get(idxs[0]).is_some_and(|b| b.kind == DesignBlockKind::PageBreak)) && pi == 0 && n_pages == 1 {
                            ui.label(egui::RichText::new(if read_only { "This report has no blocks." } else { "Add a heading, text, KPI strip, table, chart or page break with the Add buttons above." }).color(theme::rgb(light.text.tertiary)));
                        }
                        // freeform layout: each line of the page holds one block or blocks side by side, each its share of
                        // the width; a block is dragged by its grip, and made wider or narrower by its right edge
                        // points of the preview per mm of the printed page (the content is the page less its margins)
                        let mm_px = inner_w / (wmm - 2.0 * micro_parquet::pdf_layout::LEFT_MM).max(1.0);
                        for row in rows {
                            let line_blocks: Vec<(String, bool)> = row.iter().filter_map(|&bi| state.report.blocks.get(bi)).map(|b| (b.id.clone(), b.same_height)).collect();
                            let pcts: Vec<u8> = row.iter().filter_map(|&bi| state.report.blocks.get(bi)).map(|b| b.width_pct()).collect();
                            let geo = micro_parquet::report_studio::row_cells_mm(&pcts, inner_w, REPORT_ROW_GAP);
                            let first_in_report = row.first().copied() == Some(0);
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                let line_left = ui.cursor().left();
                                for (k, &bi) in row.iter().enumerate() {
                                    let Some(&(left, cell_w)) = geo.get(k) else { continue };
                                    let at = line_left + left;
                                    if at > ui.cursor().left() {
                                        ui.add_space(at - ui.cursor().left());
                                    }
                                    let Some(block) = state.report.blocks.get_mut(bi) else { continue };
                                    let selected = !read_only && state.report_selected.as_deref() == Some(block.id.as_str());
                                    if read_only && block.kind == DesignBlockKind::PageBreak {
                                        continue;
                                    }
                                    let border = if selected { theme::rgb(light.brand.brand) } else { theme::rgb(light.lines.border_subtle) };
                                    let pct = block.width_pct();
                                    let in_line = row.len() > 1;
                                    // freeform layout: the room the block takes at least: its own height, or the tallest other block
                                    // of its line (as measured the frame before)
                                    let is_break = block.kind == DesignBlockKind::PageBreak;
                                    let fixed_px = if is_break { 0.0 } else { block.height_mm as f32 * mm_px };
                                    let match_px = if block.same_height && in_line && !is_break {
                                        line_blocks.iter().filter(|(i, same)| *i != block.id && !*same).filter_map(|(i, _)| ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::new(("report_content_h", i.as_str()))))).fold(0.0_f32, f32::max)
                                    } else {
                                        0.0
                                    };
                                    let min_px = fixed_px.max(match_px);
                                    let chart_id = egui::Id::new(("report_chart_h", block.id.as_str()));
                                    ui.ctx().data_mut(|d| {
                                        if min_px > 0.0 {
                                            d.insert_temp(chart_id, (min_px - REPORT_CHART_GAP_MM * mm_px).max(REPORT_CHART_MIN_MM * mm_px));
                                        } else {
                                            d.remove::<f32>(chart_id);
                                        }
                                    });
                                    let mut content_top = f32::NAN;
                                    let frame = ui.allocate_ui_with_layout(egui::vec2(cell_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                        ui.set_width(cell_w);
                                        egui::Frame::none()
                                            .stroke(egui::Stroke::new(if selected { 1.5 } else if read_only { 0.0 } else { stroke::HAIRLINE }, border))
                                            .rounding(egui::Rounding::same(radius::CHIP))
                                            .inner_margin(egui::Margin::same(if read_only { 0.0 } else { spacing::SM }))
                                            .show(ui, |ui| {
                                                ui.set_width(cell_w - if read_only { 0.0 } else { 2.0 * spacing::SM });
                                                let w = ui.available_width();
                                                if !read_only {
                                                    ui.horizontal(|ui| {
                                                        let grip = ui
                                                            .add(egui::Label::new(egui::RichText::new(theme::ph::DOTS_SIX_VERTICAL).color(theme::rgb(light.text.tertiary))).sense(egui::Sense::click_and_drag()))
                                                            .on_hover_text("Drag to move this block. Drop it on the left or right edge of another block to put them side by side, or on its top or bottom half for a line of its own.");
                                                        let tag = ui
                                                            .add(egui::SelectableLabel::new(selected, egui::RichText::new(block.kind.label()).size(type_scale::CAPTION)))
                                                            .interact(egui::Sense::drag())
                                                            .on_hover_text("Click to edit this block; drag to move it");
                                                        if grip.hovered() || tag.dragged() || grip.dragged() {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                                        }
                                                        if grip.drag_started() || tag.drag_started() {
                                                            state.report_drag = Some(block.id.clone());
                                                        }
                                                        if tag.clicked() || grip.clicked() {
                                                            ops.push(BlockOp::Select(block.id.clone()));
                                                        }
                                                        if (in_line || pct < 100) && w >= REPORT_TOOLBAR_PCT_MIN_W {
                                                            ui.label(egui::RichText::new(format!("{pct}%")).size(type_scale::CAPTION).color(theme::rgb(light.text.tertiary)));
                                                        }
                                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                            if ui.small_button(theme::ph::TRASH).on_hover_text("Delete this block").clicked() {
                                                                ops.push(BlockOp::Remove(block.id.clone()));
                                                            }
                                                            if ui.add_enabled(bi + 1 < n_blocks, egui::Button::new(theme::ph::ARROW_DOWN).small()).on_hover_text("Move down").clicked() {
                                                                ops.push(BlockOp::Shift(block.id.clone(), false));
                                                            }
                                                            if ui.add_enabled(bi > 0, egui::Button::new(theme::ph::ARROW_UP).small()).on_hover_text("Move up").clicked() {
                                                                ops.push(BlockOp::Shift(block.id.clone(), true));
                                                            }
                                                        });
                                                    });
                                                    // freeform layout: the width, and whether it sits beside the block before it (the
                                                    // keyboard's way to do what the grip and the edge do)
                                                    if selected && block.kind != DesignBlockKind::PageBreak {
                                                        ui.horizontal_wrapped(|ui| {
                                                            ui.label(egui::RichText::new("Width:").size(type_scale::CAPTION));
                                                            egui::ComboBox::from_id_salt(("report_width", block.id.as_str())).selected_text(format!("{pct}%")).width(spacing::XXL * 2.0).show_ui(ui, |ui| {
                                                                for p in REPORT_WIDTHS {
                                                                    let label = if p == 100 { "100% (full width)".to_string() } else { format!("{p}%") };
                                                                    if ui.selectable_label(p == pct, label).clicked() {
                                                                        ops.push(BlockOp::Width(block.id.clone(), p as f32));
                                                                    }
                                                                }
                                                            });
                                                            let mut beside = in_line && row.first() != Some(&bi);
                                                            let can = !first_in_report || row.first() != Some(&bi);
                                                            if ui
                                                                .add_enabled(can, egui::Checkbox::new(&mut beside, egui::RichText::new("Beside the block before").size(type_scale::CAPTION)))
                                                                .on_hover_text("Put this block on the same line as the block before it. Blocks that would not fit share the line equally.")
                                                                .changed()
                                                            {
                                                                ops.push(BlockOp::Beside(block.id.clone(), beside));
                                                            }
                                                            // the height: Auto, or a fixed room on the printed page; drag the bottom edge as well
                                                            ui.label(egui::RichText::new("Height:").size(type_scale::CAPTION));
                                                            let shown = if block.height_mm == 0 { "Auto".to_string() } else { format!("{} mm", block.height_mm) };
                                                            egui::ComboBox::from_id_salt(("report_height", block.id.as_str())).selected_text(shown).width(spacing::XXL * 2.0).show_ui(ui, |ui| {
                                                                if ui.selectable_label(block.height_mm == 0, "Auto (as tall as its content)").clicked() {
                                                                    ops.push(BlockOp::Height(block.id.clone(), None));
                                                                }
                                                                for h in REPORT_HEIGHTS {
                                                                    if ui.selectable_label(block.height_mm == h, format!("{h} mm")).clicked() {
                                                                        ops.push(BlockOp::Height(block.id.clone(), Some(h as f32)));
                                                                    }
                                                                }
                                                            });
                                                            if in_line {
                                                                let mut same = block.same_height;
                                                                if ui
                                                                    .checkbox(&mut same, egui::RichText::new("Same height as the line").size(type_scale::CAPTION))
                                                                    .on_hover_text("This block is as tall as the tallest block on its line. A chart grows to fit.")
                                                                    .changed()
                                                                {
                                                                    ops.push(BlockOp::SameHeight(block.id.clone(), same));
                                                                }
                                                            }
                                                        });
                                                    }
                                                }
                                                content_top = ui.cursor().top();
                                                draw_block(ui, block, selected, w, &live, rc, state.report_live_loading, &state.report_errors, draw_data);
                                                let used = ui.cursor().top() - content_top;
                                                if min_px > used {
                                                    // add_space also leaves the item spacing under it
                                                    ui.add_space((min_px - used - ui.spacing().item_spacing.y).max(0.0));
                                                }
                                                if !block.same_height {
                                                    let h = used.max(min_px);
                                                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(("report_content_h", block.id.as_str())), h));
                                                }
                                            });
                                    });
                                    let rect = frame.response.rect;
                                    block_rects.push((block.id.clone(), rect));
                                    // freeform layout: the right edge is a grab strip: drag it to make the block wider or narrower
                                    if !read_only && block.kind != DesignBlockKind::PageBreak {
                                        let strip = egui::Rect::from_min_max(egui::pos2(rect.right() - REPORT_HANDLE_W / 2.0, rect.top()), egui::pos2(rect.right() + REPORT_HANDLE_W / 2.0, rect.bottom()));
                                        let h = ui.interact(strip, egui::Id::new(("report_block_width", block.id.as_str())), egui::Sense::drag()).on_hover_text("Drag to make this block wider or narrower");
                                        if h.hovered() || h.dragged() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                                            let bar = egui::Rect::from_center_size(egui::pos2(rect.right(), rect.center().y), egui::vec2(2.0 * stroke::HAIRLINE + 2.0, rect.height().min(spacing::XXL)));
                                            ui.painter().rect_filled(bar, egui::Rounding::same(1.0), theme::rgb(light.brand.brand));
                                        }
                                        if h.dragged() {
                                            if let Some(p) = h.interact_pointer_pos() {
                                                let n = row.len() as f32;
                                                let want = (p.x - rect.left() + REPORT_ROW_GAP * (n - 1.0) / n) / inner_w.max(1.0) * 100.0;
                                                ops.push(BlockOp::Width(block.id.clone(), want));
                                                egui::show_tooltip_at_pointer(ui.ctx(), ui.layer_id(), egui::Id::new("report_width_tip"), |ui| {
                                                    ui.label(format!("{}% of the page's width", micro_parquet::report_studio::snap_pct(want)));
                                                });
                                            }
                                        }
                                        // freeform layout: the bottom edge is a grab strip too: drag it for the block's height
                                        let strip = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - REPORT_HANDLE_W / 2.0), egui::pos2(rect.right() - REPORT_HANDLE_W / 2.0, rect.bottom() + REPORT_HANDLE_W / 2.0));
                                        let h = ui.interact(strip, egui::Id::new(("report_block_height", block.id.as_str())), egui::Sense::drag()).on_hover_text("Drag to set this block's height");
                                        if h.hovered() || h.dragged() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                                            let bar = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.bottom()), egui::vec2(rect.width().min(spacing::XXL), 2.0 * stroke::HAIRLINE + 2.0));
                                            ui.painter().rect_filled(bar, egui::Rounding::same(1.0), theme::rgb(light.brand.brand));
                                        }
                                        if h.dragged() && content_top.is_finite() {
                                            if let Some(p) = h.interact_pointer_pos() {
                                                // the frame's bottom padding sits under the content
                                                let want = (p.y - spacing::SM - content_top) / mm_px.max(0.01);
                                                ops.push(BlockOp::Height(block.id.clone(), Some(want)));
                                                egui::show_tooltip_at_pointer(ui.ctx(), ui.layer_id(), egui::Id::new("report_height_tip"), |ui| {
                                                    ui.label(format!("{} mm tall", want.clamp(micro_parquet::report_studio::MIN_BLOCK_MM as f32, state.report.max_block_height_mm() as f32).round()));
                                                });
                                            }
                                        }
                                    }
                                }
                            });
                            ui.add_space(spacing::XS);
                        }
                        // R13: the footer: its words at the left, Page n of N at the right
                        if !footer.is_empty() || !hide_pages {
                            ui.add_space(spacing::SM);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&footer).size(type_scale::CAPTION).color(theme::rgb(light.text.secondary)));
                                if !hide_pages {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(egui::RichText::new(format!("Page {} of {}", pi + 1, n_pages)).size(type_scale::CAPTION).color(theme::rgb(light.text.secondary)));
                                    });
                                }
                            });
                        }
                    });
                if resp.response.rect.height() > page_h + 1.0 {
                    chips::status_badge(ui, &format!("Page {} is longer than A4: the PDF carries the rest onto the next page.", pi + 1), chips::BadgeTone::Warn);
                }
                ui.add_space(spacing::MD);
            }
            // freeform layout: a dragged block shows where it would go; let go to put it there, Escape to leave it
            if let Some(drag_id) = dragging.filter(|_| !read_only) {
                let pos = ui.input(|i| i.pointer.latest_pos());
                let down = ui.input(|i| i.pointer.primary_down());
                let target = pos.and_then(|p| block_rects.iter().find(|(id, r)| *id != drag_id && r.contains(p)).map(|(id, r)| (id.clone(), *r, report_drop_side(*r, p))));
                let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("report_drop")));
                let brand = theme::rgb(light.brand.brand);
                if let Some((_, r, side)) = &target {
                    use micro_parquet::report_studio::DropSide;
                    let t = spacing::XS;
                    let mark = match side {
                        DropSide::Left => egui::Rect::from_min_max(egui::pos2(r.left() - t, r.top()), egui::pos2(r.left(), r.bottom())),
                        DropSide::Right => egui::Rect::from_min_max(egui::pos2(r.right(), r.top()), egui::pos2(r.right() + t, r.bottom())),
                        DropSide::Above => egui::Rect::from_min_max(egui::pos2(r.left(), r.top() - t), egui::pos2(r.right(), r.top())),
                        DropSide::Below => egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom()), egui::pos2(r.right(), r.bottom() + t)),
                    };
                    painter.rect_filled(*r, egui::Rounding::same(radius::CHIP), brand.gamma_multiply(0.08));
                    painter.rect_filled(mark, egui::Rounding::same(1.0), brand);
                }
                if pos.is_some() {
                    let label = state.report.index_of(&drag_id).map(|i| state.report.blocks[i].kind.label()).unwrap_or("Block");
                    let words = match &target {
                        Some((_, _, micro_parquet::report_studio::DropSide::Left)) => format!("{label}: beside, on the left"),
                        Some((_, _, micro_parquet::report_studio::DropSide::Right)) => format!("{label}: beside, on the right"),
                        Some((_, _, micro_parquet::report_studio::DropSide::Above)) => format!("{label}: a line of its own above"),
                        Some((_, _, micro_parquet::report_studio::DropSide::Below)) => format!("{label}: a line of its own below"),
                        None => format!("Moving {label}"),
                    };
                    egui::show_tooltip_at_pointer(ui.ctx(), ui.layer_id(), egui::Id::new("report_drag_tip"), |ui| {
                        ui.label(words);
                    });
                }
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    state.report_drag = None;
                } else if !down {
                    if let Some((target, _, side)) = target {
                        ops.push(BlockOp::Place(drag_id, target, side));
                    }
                    state.report_drag = None;
                }
            }
            state.report_block_rects = block_rects;
        });
    });

    for op in ops {
        match op {
            BlockOp::Select(id) => state.report_selected = if state.report_selected.as_deref() == Some(id.as_str()) { None } else { Some(id) },
            BlockOp::Shift(id, up) => {
                state.report.shift(&id, up);
            }
            BlockOp::Place(id, target, side) => {
                if state.report.place(&id, &target, side) {
                    state.report_selected = Some(id);
                }
            }
            BlockOp::Width(id, pct) => {
                state.report.set_width(&id, pct);
            }
            BlockOp::Beside(id, beside) => {
                state.report.set_beside(&id, beside);
            }
            BlockOp::Height(id, mm) => {
                state.report.set_height(&id, mm);
            }
            BlockOp::SameHeight(id, same) => {
                state.report.set_same_height(&id, same);
            }
            BlockOp::Remove(id) => {
                state.report.remove(&id);
                if state.report_selected.as_deref() == Some(id.as_str()) {
                    state.report_selected = None;
                }
            }
        }
    }
    let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().wants_keyboard_input();
    state.settle_report_edit(pre_report_edit, busy);
    action
}

/// R12: one block of the report: its editor when it is selected, else as it prints.
#[allow(clippy::too_many_arguments)]
fn draw_block(
    ui: &mut egui::Ui,
    block: &mut micro_parquet::report_studio::DesignBlock,
    selected: bool,
    w: f32,
    live: &std::collections::HashMap<String, String>,
    rc: &ReportCtx,
    loading: bool,
    errors: &std::collections::BTreeMap<String, String>,
    draw_data: &mut dyn FnMut(&mut egui::Ui, &micro_parquet::report_studio::DesignBlock, f32),
) {
    use micro_parquet::report_studio::{resolve_live_text, DesignBlockKind};
    let light = active_palette(false);
    let ink = theme::rgb(light.text.primary);
    let muted = theme::rgb(light.text.tertiary);
    let id = block.id.clone();
    let measure_picker = |ui: &mut egui::Ui, salt: &str, label: &str| -> Option<String> {
        let mut pick = None;
        egui::ComboBox::from_id_salt((salt, id.as_str())).selected_text(label).show_ui(ui, |ui| {
            if rc.measures.is_empty() {
                ui.label("No measures yet: make one in the Measures panel.");
            }
            for m in &rc.measures {
                if ui.selectable_label(false, m).clicked() {
                    pick = Some(m.clone());
                }
            }
        });
        pick
    };
    let tab_picker = |ui: &mut egui::Ui, tab: &mut String, choices: &[(String, String)], none: &str| {
        let shown = choices.iter().find(|(k, _)| k == tab).map(|(_, t)| t.clone()).unwrap_or_else(|| if tab.is_empty() { "Pick\u{2026}".to_string() } else { format!("{tab} (not open)") });
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Shows:").size(type_scale::CAPTION));
            egui::ComboBox::from_id_salt(("report_tab", id.as_str())).selected_text(shown).show_ui(ui, |ui| {
                for (k, t) in choices {
                    ui.selectable_value(tab, k.clone(), t);
                }
            });
            if choices.is_empty() {
                ui.label(egui::RichText::new(none).size(type_scale::CAPTION).color(muted));
            }
        });
    };
    let block_view = block.clone();
    match &mut block.kind {
        DesignBlockKind::Heading { text } => {
            if selected {
                ui.add(egui::TextEdit::singleline(text).hint_text("Heading").font(egui::FontId::proportional(type_scale::HEADING)).desired_width(w));
            } else if text.trim().is_empty() {
                ui.label(egui::RichText::new("Empty heading: click Heading to type it.").color(muted));
            } else {
                ui.add(egui::Label::new(theme::semibold(text.as_str()).size(type_scale::HEADING).color(ink)).wrap());
            }
        }
        DesignBlockKind::Text { template } => {
            if selected {
                ui.add(egui::TextEdit::multiline(template).hint_text("Type the text. {{Measure name}} puts in the measure's value.").desired_rows(3).desired_width(w));
                if let Some(m) = measure_picker(ui, "report_token", "Insert a measure\u{2026}") {
                    let t = template.trim_end().to_string();
                    *template = if t.is_empty() { format!("{{{{{m}}}}}") } else { format!("{t} {{{{{m}}}}}") };
                }
            }
            let (text, missing) = resolve_live_text(template, live);
            if template.trim().is_empty() && !selected {
                ui.label(egui::RichText::new("Empty text: click Text to type it.").color(muted));
            } else {
                ui.add(egui::Label::new(egui::RichText::new(text).size(type_scale::BODY).color(ink)).wrap());
            }
            if !missing.is_empty() {
                let why = if loading { "being worked out" } else { "not a measure of this project, or could not be worked out" };
                ui.label(egui::RichText::new(format!("{}: {}", missing.join(", "), why)).size(type_scale::CAPTION).color(if loading { muted } else { theme::rgb(light.status.bad.fg) }));
            }
        }
        DesignBlockKind::KpiStrip { measures } => {
            let mut drop = None;
            // freeform layout: as many cards on a line as the block's width takes (a narrow block puts them under each other)
            let card_w = REPORT_KPI_CARD_W + 2.0 * spacing::SM + ui.spacing().item_spacing.x;
            let per_line = ((w / card_w).floor() as usize).max(1);
            let chunks: Vec<Vec<(usize, &String)>> = measures.iter().enumerate().collect::<Vec<_>>().chunks(per_line).map(|c| c.to_vec()).collect();
            for chunk in chunks {
                ui.horizontal(|ui| {
                    for (i, m) in chunk {
                        egui::Frame::none()
                            .fill(theme::rgb(light.surfaces.surface_sunken))
                            .rounding(egui::Rounding::same(radius::CHIP))
                            .inner_margin(egui::Margin::same(spacing::SM))
                            .show(ui, |ui| {
                                ui.set_min_width(REPORT_KPI_CARD_W.min(w - 2.0 * spacing::SM));
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(m).size(type_scale::CAPTION).color(muted));
                                        if selected && ui.small_button(theme::ph::X).on_hover_text("Take this measure off the strip").clicked() {
                                            drop = Some(i);
                                        }
                                    });
                                    let (v, colour) = match (live.get(m), errors.get(m)) {
                                        (Some(v), _) => (v.clone(), ink),
                                        (None, Some(_)) => ("Could not be worked out".to_string(), theme::rgb(light.status.bad.fg)),
                                        (None, None) if loading => ("\u{2026}".to_string(), muted),
                                        (None, None) => (format!("[missing:{m}]"), theme::rgb(light.status.bad.fg)),
                                    };
                                    ui.label(theme::semibold(&v).size(type_scale::HEADING).color(colour));
                                });
                            });
                    }
                });
            }
            if let Some(i) = drop {
                measures.remove(i);
            }
            if measures.is_empty() && !selected {
                ui.label(egui::RichText::new("Empty KPI strip: click KPI strip to add measures.").color(muted));
            }
            if selected {
                if let Some(m) = measure_picker(ui, "report_kpi", "Add a measure\u{2026}") {
                    if !measures.contains(&m) {
                        measures.push(m);
                    }
                }
            }
        }
        DesignBlockKind::Table { tab } => {
            if selected {
                // R13: a pivot tab, or a data tab (every row of it prints)
                let choices: Vec<(String, String)> = rc.pivot_tabs.iter().cloned().chain(rc.data_tabs.iter().map(|(k, t)| (k.clone(), format!("{t} (every row)")))).collect();
                tab_picker(ui, tab, &choices, "No pivot or data tabs yet: open a table, or build a pivot in Visuals (Build Pivot), then pick it here.");
            }
            if tab.is_empty() {
                ui.label(egui::RichText::new("Pick the pivot tab or data tab this table shows.").color(muted));
            } else {
                draw_data(ui, &block_view, w);
            }
        }
        DesignBlockKind::Chart { tab } => {
            if selected {
                tab_picker(ui, tab, &rc.chart_tabs, "No chart tabs yet: make one with New chart, then pick it here.");
            }
            if tab.is_empty() {
                ui.label(egui::RichText::new("Pick the chart tab this chart shows.").color(muted));
            } else {
                draw_data(ui, &block_view, w);
            }
        }
        DesignBlockKind::Extended { chart } => {
            // R14: sent from the Visuals library: it names its own table and columns, so there is nothing to pick here
            ui.label(egui::RichText::new(format!("{} chart \u{b7} {}: {} by {}", chart.kind, chart.title, chart.val_col, chart.cat_col)).size(type_scale::CAPTION).color(muted));
            draw_data(ui, &block_view, w);
        }
        DesignBlockKind::PageBreak => {
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, 12.0), egui::Sense::hover());
            let y = r.center().y;
            let mut x = r.left();
            while x < r.right() {
                ui.painter().line_segment([egui::pos2(x, y), egui::pos2((x + 6.0).min(r.right()), y)], egui::Stroke::new(1.0_f32, muted));
                x += 10.0;
            }
            ui.label(egui::RichText::new("The next block starts a new page.").size(type_scale::CAPTION).color(muted));
        }
    }
}

/// R13: the report logo as a texture for the page preview (made again only when the logo changes). `None` without a logo, or
/// when the picture can't be read (the PDF export then says why).
fn report_logo_texture(ctx: &egui::Context, state: &mut Shell6Ui) -> Option<(String, egui::TextureHandle)> {
    let Some(l) = &state.report.logo else {
        state.report_logo_tex = None;
        return None;
    };
    let key = format!("{}|{}x{}|{}", l.name, l.w, l.h, l.png_b64.len());
    if state.report_logo_tex.as_ref().map(|t| &t.0) != Some(&key) {
        let img = l.png().ok().and_then(|b| ::image::load_from_memory(&b).ok())?;
        let rgba = img.to_rgba8();
        let ci = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
        state.report_logo_tex = Some(ReportLogoTex(key, ctx.load_texture("report_logo", ci, egui::TextureOptions::LINEAR)));
    }
    state.report_logo_tex.as_ref().map(|t| (t.0.clone(), t.1.clone()))
}

/// R13: the logo's texture of the page preview, by the picture's key.
#[derive(Clone)]
pub struct ReportLogoTex(pub String, pub egui::TextureHandle);

impl std::fmt::Debug for ReportLogoTex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ReportLogoTex({})", self.0)
    }
}
