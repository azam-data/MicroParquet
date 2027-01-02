//! OB3a.3 + Live 6-Panel Shell: Shared 6-panel collapsible labelled rail, Home hub
//! (samples + general connectors), Measures panel (Stock/Flow/Ratio + live DAX formula tester),
//! and paginated Report studio (A4 Portrait/Landscape + PDF export),
//! shared by both Pivotry and MicroParquet.

use eframe::egui;
use micro_parquet::formula_measures::Explanation;
use micro_parquet::measures::{MeasureEntry, MeasureKind, MeasureMeta, MeasureSource};
use micro_parquet::model::SavedFormulaMeasure;
use micro_parquet::shell6::{
    AppMode, Panel6,
};
use micro_parquet::workspace::View;

#[derive(Clone, Debug, PartialEq)]
pub struct Shell6UndoSnapshot {
    /// R10: the measures as they were (formula measures, and the model measures' folders and targets); `None`: this step did not
    /// touch them. The app holds the measures, so it fills this in.
    pub measures: Option<(Vec<SavedFormulaMeasure>, std::collections::BTreeMap<String, MeasureMeta>)>,
    /// R12: the report (title, page shape, blocks).
    pub report: micro_parquet::report_studio::ReportDesign,
    /// R9: the dashboard as it was (`None`: this step did not touch the dashboard).
    pub dashboard: Option<Option<micro_parquet::dashboard::Dashboard>>,
    /// v6 M1: the model's links, as-of date and calendar settings as they were (`None`: this step did not touch them).
    pub model: Option<crate::ui::change::ModelUndoState>,
    /// v6 V1: every visual's chart (chart tab id, spec) as it was (`None`: this step did not touch the visuals).
    pub visuals: Option<Vec<(u64, micro_parquet::charts::spec::ChartSpec)>>,
    /// The project's extended charts, its designs among them, as they were (`None`: this step did not touch them).
    pub extended: Option<Vec<micro_parquet::project::SavedExtendedChart>>,
    /// The project's decks as they were (`None`: this step did not touch them).
    pub slides: Option<micro_parquet::slides::SlideBook>,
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
    /// v6 S2: "Try sample projects" is open.
    pub home_samples_open: bool,
    /// v6 S2: the What's new window is open.
    pub whats_new_open: bool,
    /// v6 D3: the Quick Analytics drawer.
    pub quick: crate::ui::v6::quick_analytics::QuickState,
    /// v6 S2: the recent-project cards (read at, the paths they were read for, the cards).
    pub home_recent: Option<(f64, Vec<String>, Vec<crate::ui::v6::home::RecentCard>)>,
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
    /// v6 R2: the Preflight or Burst PDF dialog that is open.
    pub report_dialog: Option<crate::ui::v6::report_pdf::ReportDialog>,
    /// v6 E2: the step log editor, while it is open, and where its buttons were drawn (for the tests).
    pub step_editor: Option<crate::ui::v6::step_editor::StepEditor>,
    pub step_editor_rects: Vec<(String, egui::Rect)>,
    pub editor_window: crate::ui::v6::editor_window::EditorWindow,
    /// The Python editor's cells with what they showed, and their running Python; kept while the editor is closed.
    pub notebook: Option<crate::ui::v6::notebook::Notebook>,
    /// The saved code each table's editor was last on, by kind and tab.
    pub code_last: std::collections::HashMap<(micro_parquet::saved_code::CodeKind, u64), String>,
    /// The Python editor was last a notebook (else a script): it opens as it was.
    pub notebook_style: bool,
    /// Tables a notebook sent on that are still being made, and what to start from each.
    pub sent_tables: std::collections::HashMap<u64, micro_parquet::step_replay::SendTo>,
    /// v6 P4: the Python packages dialog, while it is open.
    pub python_packages: Option<crate::ui::v6::python_packages::PackagesDialog>,
    /// The window that explains a viewer copy before it is made is open, and where its buttons were drawn (for the tests).
    pub viewer_copy_open: bool,
    /// The window that saves a protected viewer file.
    pub viewer_save: Option<crate::ui::v6::viewer_file_save::SaveDlg>,
    /// The window that saves the project with its data.
    pub data_save: Option<crate::ui::v6::project_data_save::DataSaveDlg>,
    /// "Bangladesh Bank reports".
    #[cfg(feature = "banking")]
    pub bb_fetch: crate::ui::v6::bb_fetch::BbFetchDlg,
    /// "From web".
    pub web: crate::ui::v6::web_import::WebDlg,
    pub viewer_job: Option<micro_parquet::jobs::JobId>,
    /// The password window of one that is being opened, and the one that is open.
    pub viewer_ask: Option<crate::ui::v6::viewer_file_page::AskDlg>,
    pub viewer_file: Option<crate::ui::v6::viewer_file_page::OpenFile>,
    pub viewer_copy_rects: Vec<(String, egui::Rect)>,
    /// The window that gives a table its nickname, while it is open.
    pub nickname: Option<crate::ui::v6::nicknames::NickWindow>,
    /// v6 D6: the Data page's Queries & Sources pane and Filter Bar (the ribbon's toggles), and the quick filter's words.
    pub data: crate::ui::v6::data_page::DataPageUi,
    /// The Sources and next month page, while it is open, and the confirmation after "Update all".
    pub next_month: Option<crate::ui::v6::sources::NextMonth>,
    pub next_month_done: Option<crate::ui::v6::sources::NextMonthDone>,
    /// Where the page's buttons and rows were drawn (for the tests).
    pub next_month_rects: Vec<(String, egui::Rect)>,
    /// v6 R2: a Burst PDF is being made.
    pub report_burst_busy: bool,
    /// Freeform layout: the block being dragged to a new place, by id.
    pub report_drag: Option<String>,
    /// Freeform layout: each block's box on screen last frame, by id (where a dragged block can be dropped; the tests read it).
    pub report_block_rects: Vec<(String, egui::Rect)>,
    /// R9: a report text box has the keyboard, so typing in it is one undo step.
    pub report_edit_open: bool,
    /// v6 R1: the block whose text box takes the keyboard on the next frame (it was just selected or added).
    pub report_focus: Option<String>,
    /// v6 R1: the insert menu is open: the block a new block goes after (`None`: the end), and where the menu opens.
    pub report_menu: Option<(Option<String>, egui::Pos2)>,
    /// v6 U3: the text box the format bar works on, and its selection.
    pub report_text: crate::ui::v6::report_format::ReportTextState,
    pub draft_measure: MeasureMeta,
    pub draft_folder: String,
    pub draft_rag_enabled: bool,
    pub draft_rag_red: String,
    pub draft_rag_green: String,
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
    /// v6 M2: the Measures page (search, syntax help, the list's values).
    pub measures_page: crate::ui::v6::measures::MeasuresPageUi,
    pub pivots_page: crate::ui::v6::pivots_inspector::PivotsPageUi,
    pub refresh: crate::ui::v6::refresh::RefreshUi,
    pub recovery: crate::ui::v6::recovery::RecoveryUi,
    /// v6 V1: the Visuals page (inspector tab, field list, the boxes being typed in, the pop-out).
    pub visuals_page: crate::ui::v6::visuals_inspector::VisualsPageUi,
    pub kpis_page: crate::ui::v6::kpis::KpisPageUi,
    /// The project's decks, and what the Slides page holds while it is open.
    pub slides: micro_parquet::slides::SlideBook,
    pub slides_page: crate::ui::v6::slides::SlidesPageUi,
    pub report_live_values: std::collections::HashMap<String, String>,
    pub report_live_sig: String,
    pub report_live_loading: bool,
    pub connector_status: Option<String>,
    pub charts_abc: crate::ui::charts_abc::ChartsAbcUi,
    pub chart_recipes: crate::ui::v6::chart_recipes::ChartRecipesUi,
    /// The design gallery, and what it worked out.
    pub gallery: crate::ui::v6::gallery::GalleryUi,
    /// R4: the date column a plain table's balances close on, picked by the user (by tab id); none = chosen from the column names.
    pub shelf_date_cols: std::collections::BTreeMap<u64, String>,
    /// Undo/redo across Measures, Visuals shelves, Report studio and Dashboard studio. Only `MicroParquetApp::apply` pushes to it.
    pub undo_stack: micro_parquet::change::UndoStack<Shell6UndoSnapshot>,
    /// v6 F2: changes made by screen code that has no access to the app; applied at the end of the frame.
    pub proposed: Vec<crate::ui::change::Change>,
}

impl Default for Shell6Ui {
    fn default() -> Self {
        Self {
            active_panel: Panel6::Home,
            mode: AppMode::Author,
            rail_collapsed: true,
            rail_narrow: false,
            home_rects: Vec::new(),
            home_samples_open: false,
            whats_new_open: false,
            quick: Default::default(),
            home_recent: None,
            report: Default::default(),
            report_selected: None,
            report_errors: Default::default(),
            report_as_of: None,
            report_logo_tex: None,
            report_pick_logo: false,
            report_dialog: None,
            step_editor: None,
            notebook_style: true,
            sent_tables: Default::default(),
            step_editor_rects: Vec::new(),
            editor_window: Default::default(),
            notebook: None,
            code_last: Default::default(),
            python_packages: None,
            viewer_copy_open: false,
            viewer_save: None,
            data_save: None,
            #[cfg(feature = "banking")]
            bb_fetch: Default::default(),
            web: Default::default(),
            viewer_job: None,
            viewer_ask: None,
            viewer_file: None,
            viewer_copy_rects: Vec::new(),
            nickname: None,
            data: Default::default(),
            next_month: None,
            next_month_done: None,
            next_month_rects: Vec::new(),
            report_burst_busy: false,
            report_drag: None,
            report_block_rects: Vec::new(),
            report_status: None,
            report_edit_open: false,
            report_focus: None,
            report_menu: None,
            report_text: Default::default(),
            draft_measure: MeasureMeta::default(),
            draft_folder: String::new(),
            draft_rag_enabled: false,
            draft_rag_red: "50".to_string(),
            draft_rag_green: "80".to_string(),
            formula_name: String::new(),
            formula_input: String::new(),
            formula_preview: None,
            formula_testing: false,
            measure_selected: None,
            draft_date_column: String::new(),
            measure_explain: None,
            explain_for: String::new(),
            measures_page: Default::default(),
            pivots_page: Default::default(),
            refresh: Default::default(),
            recovery: Default::default(),
            visuals_page: Default::default(),
            kpis_page: Default::default(),
            slides: Default::default(),
            slides_page: Default::default(),
            report_live_values: std::collections::HashMap::new(),
            report_live_sig: String::new(),
            report_live_loading: false,
            connector_status: None,
            charts_abc: crate::ui::charts_abc::ChartsAbcUi::default(),
            chart_recipes: Default::default(),
            gallery: Default::default(),
            shelf_date_cols: std::collections::BTreeMap::new(),
            undo_stack: micro_parquet::change::UndoStack::default(),
            proposed: Vec::new(),
        }
    }
}

impl Shell6Ui {
    /// Captures a snapshot of cross-panel shell state for `the undo stack`.
    pub fn capture_undo_snapshot(&self) -> Shell6UndoSnapshot {
        Shell6UndoSnapshot {
            measures: None,
            report: self.report.clone(),
            dashboard: None,
            model: None,
            visuals: None,
            extended: None,
            slides: None,
        }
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
            self.proposed.push(crate::ui::change::Change::pages(Panel6::ReportStudio, "Edit report", pre));
        }
        self.report_edit_open = busy;
        true
    }

    /// Restores a snapshot from `the undo stack`.
    pub fn restore_undo_snapshot(&mut self, snap: Shell6UndoSnapshot) {
        if snap.measures.is_some() {
            self.measure_explain = None;
            self.explain_for.clear();
        }
        self.report = snap.report;
        if self.report_selected.as_deref().is_some_and(|id| self.report.index_of(id).is_none()) {
            self.report_selected = None;
        }
        self.report_live_sig.clear();
    }

    /// Call before an edit on `page` made by screen code: the state as it is now goes to the one change path.
    pub fn propose_edit(&mut self, page: Panel6, label: impl Into<String>) {
        let snap = self.capture_undo_snapshot();
        self.proposed.push(crate::ui::change::Change::pages(page, label, snap));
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
            self.measures_page.kind_picked = false;
            self.measures_page.kind_given = None;
            self.draft_folder.clear();
            self.draft_rag_enabled = false;
            self.draft_date_column.clear();
            self.measures_page.decimals_text = self.draft_measure.decimals.to_string();
            self.measures_page.show_explain = false;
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
            }
            None => {
                self.draft_rag_enabled = false;
                self.draft_rag_red.clear();
                self.draft_rag_green.clear();
            }
        }
        self.draft_measure = e.meta.clone();
        self.draft_measure.kind = e.kind;
        self.measures_page.decimals_text = e.meta.decimals.to_string();
        self.measures_page.new_draft = false;
        self.measures_page.show_explain = false;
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
        let dec = self.measures_page.decimals_text.trim();
        if !dec.is_empty() {
            meta.decimals = dec
                .parse::<u8>()
                .ok()
                .filter(|d| *d <= micro_parquet::measures::MAX_MEASURE_DECIMALS)
                .ok_or_else(|| format!("Decimals must be a whole number from 0 to {}.", micro_parquet::measures::MAX_MEASURE_DECIMALS))?;
        }
        meta.target_band = if self.draft_rag_enabled {
            let num = |t: &str, which: &str| -> Result<f64, String> {
                t.trim().replace(',', "").parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("The {which} limit '{}' is not a number.", t.trim()))
            };
            // M2: the prototype's "Green Target" and "Amber Warning": a green above the amber limit means higher is better
            let (green, amber) = (num(&self.draft_rag_green, "green")?, num(&self.draft_rag_red, "amber")?);
            let band = micro_parquet::measures::RagBand { red_threshold: amber, green_threshold: green, higher_is_better: green >= amber };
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
        Panel6::Home | Panel6::Measures | Panel6::Pivots | Panel6::Kpis | Panel6::ReportStudio | Panel6::Slides => None,
    }
}

/// R6: below this window width the rail folds to icons by itself, so the panel keeps its room.
pub const RAIL_AUTO_FOLD_W: f32 = 1000.0;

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

/// R13: the report logo as a texture for the page preview (made again only when the logo changes). `None` without a logo, or
/// when the picture can't be read (the PDF export then says why).
pub(crate) fn report_logo_texture(ctx: &egui::Context, state: &mut Shell6Ui) -> Option<(String, egui::TextureHandle)> {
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
