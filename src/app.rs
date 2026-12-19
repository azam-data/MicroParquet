use clap::Parser;

use crate::headless;
use crate::ui;
use crate::ui::prelude::*;
pub use crate::ui::theme;

#[derive(Parser, Debug)]
#[command(
    name = micro_parquet::edition::APP_NAME,
    about = micro_parquet::edition::APP_ABOUT
)]
pub struct CliArgs {
    #[arg(long)]
    pub(crate) headless: bool,
    #[arg(long)]
    pub(crate) macro_file: Option<PathBuf>,
    #[arg(long)]
    pub(crate) input: Option<PathBuf>,
    #[arg(long)]
    pub(crate) export_parquet: Option<PathBuf>,
    #[arg(long)]
    pub(crate) export_csv: Option<PathBuf>,
    #[arg(long)]
    pub(crate) export_xlsx: Option<PathBuf>,
    #[arg(long)]
    pub(crate) export_pdf: Option<PathBuf>,
    /// With --pack: write the pack's charts as one HTML chart book to this file.
    #[arg(long)]
    pub(crate) export_html: Option<PathBuf>,
    /// Export even when the control column has values that could not be converted.
    #[arg(long)]
    pub(crate) allow_parse_failures: bool,
    /// Run the report pack called this (`portable_data/packs/<name>.json`), with --slot, --cutoff and --export-xlsx.
    #[arg(long)]
    pub(crate) pack: Option<String>,
    /// A file for a slot of the pack: `Loans=loans.csv`. Repeat it for each slot.
    #[arg(long = "slot")]
    pub(crate) slot: Vec<String>,
    /// The cutoff date of the pack run, YYYY-MM-DD.
    #[arg(long)]
    pub(crate) cutoff: Option<String>,
    /// Open this project file (no relinking) and write every tab as Parquet into --export-dir (Phase 8 W4).
    #[arg(long)]
    pub(crate) project: Option<PathBuf>,
    /// With --project: the folder that gets one Parquet file per tab.
    #[arg(long)]
    pub(crate) export_dir: Option<PathBuf>,
}

pub fn run() -> eframe::Result<()> {
    let args = CliArgs::parse();
    let paths = PortablePaths::init();
    // Provisioning rule files: write defaults on first run, upgrade untouched old defaults,
    // and warn about edited files from an older version (shown in the status bar).
    #[cfg(feature = "banking")]
    let rule_notice: Option<String> =
        match micro_parquet::banking::ProvisionConfig::load_or_create(&paths.root_dir) {
            Ok(cfg) if cfg.warnings.is_empty() => None,
            Ok(cfg) => Some(format!("\u{E4E0} {}", cfg.warnings.join(" | "))),
            Err(e) => Some(format!("\u{E4E0} Provisioning rule files: {:#}", e)),
        };
    #[cfg(not(feature = "banking"))]
    let rule_notice: Option<String> = None;
    if let Some(n) = &rule_notice {
        eprintln!("[MicroParquet] {}", n);
    }
    // .part files the last session could not delete (for example Windows still held one).
    let sweep_notice = micro_parquet::jobs::sweep_pending_parts(&paths.root_dir).message();
    if let Some(n) = &sweep_notice {
        eprintln!("[MicroParquet] {}", n);
    }
    let rule_notice = match (rule_notice, sweep_notice) {
        (Some(a), Some(b)) => Some(format!("{} | {}", a, b)),
        (a, b) => a.or(b),
    };

    if args.headless {
        if let Err(e) = headless::run_headless_cli(&args, &paths) {
            eprintln!("[{} Headless Error]: {}", micro_parquet::edition::APP_NAME, e);
            std::process::exit(1);
        }
        return Ok(());
    }

    // Opens maximised unless the owner closed it un-maximised last time.
    let start_maximized = micro_parquet::settings::Settings::load(&paths.root_dir).0.window_maximized.unwrap_or(true);
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(ui::tabs::window_title(None))
            .with_inner_size(theme::WINDOW_SIZE)
            .with_min_inner_size(theme::WINDOW_MIN_SIZE)
            // Opens maximised. Windows ignores or undoes a maximise asked for while the window is still hidden, so
            // `keep_maximised` asks again from the frames that follow; WINDOW_SIZE is the restore size.
            .with_maximized(false)
            .with_icon(std::sync::Arc::new(theme::app_icon())),
        ..Default::default()
    };

    eframe::run_native(
        micro_parquet::edition::APP_NAME,
        native_options,
        Box::new(move |cc| {
            theme::load_fonts(&cc.egui_ctx);
            let mut app = MicroParquetApp::new(paths, cc.egui_ctx.clone());
            app.maximize_wanted = start_maximized;
            // the saved default zoom (105% when there is none)
            theme::apply_ui_theme(&cc.egui_ctx, false, app.ui_zoom);
            if let Some(n) = rule_notice {
                app.status_message = n;
            }
            Ok(Box::new(app))
        }),
    )
}

/// What Help > About drew (the render tests read it).
#[derive(Clone, Copy, Debug)]
pub struct AboutRects {
    pub version: egui::Rect,
    pub build: egui::Rect,
    pub folder: egui::Rect,
    pub open_folder: egui::Rect,
    pub key: egui::Rect,
    pub fonts: egui::Rect,
    pub close: egui::Rect,
}

impl Default for AboutRects {
    fn default() -> Self {
        let n = egui::Rect::NOTHING;
        Self { version: n, build: n, folder: n, open_folder: n, key: n, fonts: n, close: n }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveToolModal {
    None,
    FilterRows,
    SortRows,
    /// The custom sort-list manager (Phase 6 U3).
    SortLists,
    /// View ▸ Calendar… (Phase 8 W0).
    Calendar,
    /// The colour picker of a chart item (Phase 8 W7).
    ColourPicker,
    /// View ▸ House colours… (Phase 8 W7).
    HouseColours,
    /// The Sources dialog that comes before a project opens (Phase 8 W4).
    ProjectSources,
    /// Save project: the tabs that are left out (Phase 8 W4).
    ProjectSave,
    /// "Save / Don't save / Cancel" (Phase 8 W4).
    ProjectPrompt,
    /// File ▸ Open recent project (Phase 8 W4).
    ProjectRecent,
    /// Model ▸ Links… (Phase 9 M0).
    ModelLinks,
    /// Model ▸ Key check… (Phase 9 M0).
    ModelKeyCheck,
    /// A Model item with no project open (Phase 9 M0).
    ModelNoProject,
    /// The first step of the model's set-up: the tables.
    ModelTables,
    /// Model ▸ Calendar… (Phase 9 M2).
    ModelCalendar,
    /// Model ▸ As-of date… (Phase 9 M2).
    ModelAsOf,
    /// Model ▸ Measures… (Phase 9 M3).
    ModelMeasures,
    /// Transform ▸ Split date… (Phase 8 W1).
    SplitDate,
    /// New chart: the chart gallery (Phase 7 C2).
    ChartGallery,
    /// U3: the chart studio as a dialog of its own (like the pivot builder), never the side panel.
    ChartBuilder,
    /// Charts ▸ Save chart (Phase 7 C2).
    ChartSave,
    /// Charts ▸ Open saved chart (Phase 7 C2).
    ChartOpen,
    /// Charts ▸ Chart book (HTML) (Phase 7 C3).
    ChartBook,
    /// The Mudaraba profit distribution (Phase 6 P5).
    #[cfg(feature = "banking")]
    Mudaraba,
    /// The data-quality scorecard (Phase 6 P4).
    DqScorecard,
    /// Month-on-month variance (Phase 6 P3).
    MomVariance,
    /// Top movers (Phase 13).
    TopMovers,
    /// Report packs (Phase 6 P2).
    Packs,
    /// "Save run" of a result tab (Phase 6 P1).
    SaveRun,
    /// File ▸ "Saved tool runs" (Phase 6 P1).
    SavedRuns,
    ManageColumns,
    ConditionalCol,
    MathFormula,
    NormalizeEntity,
    /// Clean line breaks inside text values.
    CleanLineBreaks,
    GroupByPivot,
    /// The pivot builder (Phase 4 V1); `GroupByPivot` is the older dialog that edits old steps.
    PivotBuilder,
    StackFiles,
    JoinTabs,
    #[cfg(feature = "banking")]
    ReconcilePeriods,
    #[cfg(feature = "banking")]
    ClMigration,
    #[cfg(feature = "banking")]
    GapLadder,
    #[cfg(feature = "banking")]
    IrrbbLadder,
    #[cfg(feature = "banking")]
    IrrbbSix,
    #[cfg(feature = "banking")]
    BehaviourProfile,
    #[cfg(feature = "banking")]
    YieldCurves,
    #[cfg(feature = "banking")]
    MaturityBucket,
    #[cfg(feature = "banking")]
    RateBand,
    #[cfg(feature = "banking")]
    RateShockSim,
    #[cfg(feature = "banking")]
    FtpCurveMap,
    #[cfg(feature = "banking")]
    BankingAudit,
    #[cfg(feature = "banking")]
    DurationAnalysis,
    #[cfg(feature = "banking")]
    LoanProvision,
    /// Classify by overdue (Phase 5 R4).
    #[cfg(feature = "banking")]
    ClassifyOverdue,
    /// CL-1 summary (Phase 5 R5).
    #[cfg(feature = "banking")]
    Cl1Summary,
    /// LCR / NSFR (Phase 5 R6).
    #[cfg(feature = "banking")]
    Liquidity,
    /// IFRS 9 ECL (Phase 5 R7).
    #[cfg(feature = "banking")]
    IfrsEcl,
    #[cfg(feature = "banking")]
    LoanLimitUtil,
    SaveMacro,
    PythonCodePreview,
    MultiTabExport,
    SplitByColumn,
}

pub struct MicroParquetApp {
    /// The worker thread: all Polars work runs there (R2).
    pub jobs: JobQueue<JobOutput>,
    pub(crate) tab_id_counter: u64,
    pub(crate) pending_refresh: HashMap<u64, PendingRefresh>,
    /// Summary choices of a macro replayed into a tab that is still loading (by tab id).
    pub(crate) pending_summary: HashMap<u64, HashMap<String, SummarySpec>>,
    /// R2: tabs being opened that Auto-Explore runs on as soon as they are open (a Home sample with Auto-Explore on).
    pub(crate) pending_explore: std::collections::HashSet<u64>,
    pub(crate) paths: PortablePaths,
    pub(crate) tabs: Vec<TabState>,
    pub(crate) active_tab: usize,
    pub(crate) num_format: NumberDisplayFormat,
    pub(crate) global_decimals: usize,
    pub(crate) parquet_dialect: ParquetDialect,
    pub(crate) export_csv_mdy: bool,
    pub(crate) show_steps_sidebar: bool,
    /// The chart is shown in its own native window (View ▸ Side panel ▸ Chart ▸ Pop out).
    pub(crate) chart_popped: bool,
    /// U3: the chart dialog is to open as soon as no other dialog is open (a gallery card closes the gallery first).
    pub(crate) chart_builder_next: bool,
    /// What the chart dialog drew (the render tests read it).
    pub(crate) chart_builder_rects: crate::ui::chart_builder::ChartBuilderRects,
    /// How many times the chart was popped out (the render tests read it: a backend without windows docks it back at once).
    pub(crate) chart_pop_requests: u32,
    /// The tabs that are charts (Phase 7: "Open as tab"), by tab id: they fill the main area with the chart.
    pub(crate) chart_tabs: HashMap<u64, crate::ui::chart::ChartTabInfo>,
    /// The dashboard view of the open project (Phase 10 D1).
    pub(crate) dashboard_ui: crate::ui::dashboard::DashboardUi,
    /// R13: the Report studio's data tables (every row of a data tab), by block id.
    pub(crate) report_tables: std::collections::HashMap<String, ReportTableView>,
    /// When the linked chart tabs last looked at their source tabs (seconds on the egui clock).
    pub(crate) chart_tab_checked_at: f64,
    /// The breadcrumb entries of the chart last drawn (name, rectangle), for the render tests (Phase 8 W6).
    pub(crate) drill_rects: Vec<(String, egui::Rect)>,
    /// The summary row (selectors and values) under the column names; shown by default.
    pub(crate) show_summary_row: bool,
    /// Right panel: which tab is shown, and the column the Column tab describes.
    pub right_tab: RightTab,
    pub selected_column: Option<String>,
    /// Steps panel: the selected step, a delete waiting for confirmation, and where the next
    /// added step goes (after this step instead of at the end).
    pub selected_step: Option<usize>,
    pub confirm_delete_step: Option<usize>,
    /// The Column inspector draws its bars on a log scale.
    pub inspector_log: bool,
    pub insert_after: Option<usize>,
    /// A step reopened in its modal (edit in place).
    pub editing: Option<ui::step_edit::EditingStep>,
    pub(crate) show_about: bool,
    /// DS4.7: Help > Design kit gallery modal state.
    pub kit_gallery: ui::kit::gallery::KitGalleryState,
    /// Phase 14: the help assistant panel.
    pub assistant: ui::assistant::AssistantUi,
    /// The shell: the view, the rail, the Settings dialog (UI revamp).
    pub ws: ui::shell::WorkspaceUi,
    /// OB3a/OB3c/OB3d live 6-panel shell state (Home, Data, Model, Measures, Visuals, Dashboard studio, Report studio).
    pub(crate) shell6: ui::shell6::Shell6Ui,
    /// When true (default in the desktop app), renders the 6-panel collapsible labelled rail and full 6-panel workspace.
    pub(crate) use_shell6_rail: bool,
    /// R4: outside a project, a table with a snapshot date column gets Closing balance and Average balance without Model ▸ Calendar
    /// (`ui::visuals_shelf`). On in Pivotry; MicroParquet keeps the Phase 9 rule (a project with a date link).
    pub(crate) plain_time_scope: bool,
    /// The row-count "Details" dialog is open.
    pub row_details_open: bool,
    /// The last 50 status messages (time, text), newest last, and the "Messages" list's state.
    pub status_log: Vec<(String, String)>,
    pub status_logged: String,
    pub messages_open: bool,
    /// Closing: the "Export in progress — cancel and quit?" question is open, or was answered yes.
    pub quit_guard: bool,
    pub quit_confirmed: bool,
    /// Command search overlay (Ctrl K): open, what is typed, the highlighted row, and the commands
    /// used last (first = most recent).
    pub command_open: bool,
    pub command_query: String,
    pub command_cursor: usize,
    pub command_focus: bool,
    /// The pass the search overlay opened in, and where the search box in the bar is.
    pub command_opened_pass: u64,
    pub command_box_rect: egui::Rect,
    pub recent_commands: Vec<micro_parquet::commands::CommandId>,
    pub(crate) dark_mode: bool,
    pub(crate) ui_zoom: f32,
    /// The window should open maximised; cleared once it is (or after a few seconds, so a manual restore is never undone).
    pub(crate) maximize_wanted: bool,
    /// Frames spent asking the system to maximise the window.
    maximise_guard: MaximiseGuard,
    /// What the window was in at the last frame (saved on exit).
    window_maximized_now: Option<bool>,
    pub(crate) pending_csv_modal: Option<PendingCsvModal>,
    /// Several saved schemas match the file that was opened: which one? (Phase 6 U1)
    pub template_pick: Option<crate::ui::schema::TemplatePick>,
    /// A schema change that would break steps, waiting for "Apply anyway" or "Cancel" (U1).
    pub schema_confirm: Option<SchemaApplied>,
    /// A line that starts the status message of a tab that is still loading (by tab id): the
    /// saved schema it opened with (Phase 6 U1).
    pub open_notes: HashMap<u64, String>,
    /// `portable_data/settings.json` (Phase 6): panel width, default zoom, chart choices.
    pub settings: micro_parquet::settings::Settings,
    /// The right panel: its width in points this frame, whether a drag is under way, and a counter
    /// that gives the panel a new identity (so it starts at the width asked for).
    pub right_panel_w: f32,
    pub right_panel_dragging: bool,
    /// What the SQL tab drew (for the render tests).
    pub sql_rects: ui::sql::SqlRects,
    /// The title the window has now ("MicroParquet v1.6.0 — loans.csv"), and what About drew.
    pub window_title: String,
    pub about_rects: AboutRects,
    /// The folder "Open folder" in About last opened (tests read it; the program starts the
    /// file manager).
    pub opened_folder: Option<PathBuf>,
    /// Tests: the file the "Open" dialog would give (`None` = cancelled), and how often it was asked for.
    #[cfg(test)]
    pub test_pick: Option<PathBuf>,
    #[cfg(test)]
    pub file_dialog_requests: u32,
    pub(crate) batch_modal: BatchModalState,
    pub(crate) active_tool: ActiveToolModal,
    pub(crate) status_message: String,

    // One state struct per screen (src/ui/<name>.rs)
    pub filter: FilterState,
    pub sort: SortState,
    pub sort_lists: SortListsState,
    pub calendar_dialog: crate::ui::calendar::CalendarState,
    /// The colour picker and the House colours dialog (Phase 8 W7).
    pub colour_picker: crate::ui::colour_picker::PickerState,
    pub house_dialog: crate::ui::colour_picker::HouseState,
    pub split_date: crate::ui::split_date::SplitDateState,
    /// Fields whose labels the worker lists for their auto order (Phase 8 W0).
    pub auto_order_waits: Vec<crate::ui::auto_order::AutoOrderWait>,
    pub chart_gallery: crate::ui::chart_studio::ChartGalleryState,
    pub chart_save: crate::ui::chart_studio::ChartSaveState,
    pub chart_open: crate::ui::chart_studio::ChartOpenState,
    pub chart_book: crate::ui::chart_studio::ChartBookState,
    /// A template's chart for a tab that is still being opened (by tab id): taken by the studio when the tab is ready.
    pub chart_pending: HashMap<u64, micro_parquet::charts::spec::ChartSpec>,
    pub runs: RunsState,
    /// File ▸ projects (Phase 8 W4).
    pub project: crate::ui::project::ProjectState,
    pub packs: PacksState,
    pub mom: MomState,
    pub movers: MoversState,
    pub dq: DqState,
    #[cfg(feature = "banking")]
    pub mud: MudState,
    /// The value picker of the filter or conditional-column dialog that is open, and the number
    /// of distinct values last listed for each column (for "3 of 42 selected").
    pub picker: PickerPanel,
    pub picker_totals: HashMap<String, usize>,
    /// The tool the picker was last reset for (a new dialog starts with a new picker).
    pub picker_tool: ActiveToolModal,
    pub columns: ColumnsState,
    pub cond: CondState,
    pub calc: CalcState,
    pub normaliser: NormState,
    pub clean_breaks: CleanBreaksState,
    /// The tab whose name is being edited in the strip.
    pub tab_rename: Option<crate::ui::tabs::TabRename>,
    pub pivot: PivotState,
    pub pivot_builder: PivotBuilderState,
    pub pivot_bar: PivotBarState,
    /// The Nested view of each pivot tab that is in the Nested layout, by tab id (Phase 9 P2).
    pub nested_views: HashMap<u64, crate::ui::pivot_layout::NestedCache>,
    /// Why a cell of a pivot tab is blank, and its warnings (Phase 9 M3), by tab id.
    pub pivot_reports: HashMap<u64, crate::ui::pivot_layout::ReportCache>,
    /// A note said under a tab's title (the rows of an average): tab id → text. Not saved.
    pub tab_notes: HashMap<u64, String>,
    /// The key each tab's report job in flight was made for.
    pub pivot_report_key: HashMap<u64, (u64, u64)>,
    #[cfg(feature = "banking")]
    pub cl_migration: ClMigrationState,
    #[cfg(feature = "banking")]
    pub gap: GapState,
    #[cfg(feature = "banking")]
    pub cf: CfLadderState,
    #[cfg(feature = "banking")]
    pub irrbb: IrrbbState,
    #[cfg(feature = "banking")]
    pub behaviour: BehaviourState,
    #[cfg(feature = "banking")]
    pub curves: CurvesState,
    pub stack: StackState,
    pub join: JoinState,
    #[cfg(feature = "banking")]
    pub recon: ReconcileState,
    #[cfg(feature = "banking")]
    pub buckets: BucketState,
    #[cfg(feature = "banking")]
    pub rate_band: RateBandState,
    #[cfg(feature = "banking")]
    pub shock: ShockState,
    #[cfg(feature = "banking")]
    pub ftp: FtpState,
    #[cfg(feature = "banking")]
    pub audit: AuditState,
    #[cfg(feature = "banking")]
    pub duration: DurationState,
    #[cfg(feature = "banking")]
    pub provision: ProvisionState,
    #[cfg(feature = "banking")]
    pub overdue: OverdueState,
    #[cfg(feature = "banking")]
    pub cl1: Cl1State,
    #[cfg(feature = "banking")]
    pub liq: LiqState,
    #[cfg(feature = "banking")]
    pub ecl: EclState,
    /// The IFRS 9 summary tab to open once the step has been added to the active tab.
    #[cfg(feature = "banking")]
    pub pending_ecl_summary: Option<TabSource>,
    #[cfg(feature = "banking")]
    pub limits: LimitState,
    pub macros: MacroState,
    pub export: ExportState,
    pub chart: ChartState,
    /// Multi-sheet Excel picker modal (Group E).
    pub pending_xlsx_sheet_pick: Option<PendingXlsxSheetPick>,
    /// Import warnings dialog (merged cells, numbers stored as text, skipped files) (Group E).
    pub import_warnings_modal: Option<ImportWarningsModal>,
    /// Clipboard table paste modal (Group E).
    pub clipboard_paste_modal: ClipboardPasteModal,
    /// R16: the PDF import wizard.
    pub pdf_wizard: crate::ui::pdf_wizard::PdfWizard,
    /// Original source path + optional Excel sheet name waiting to attach when a snapshot tab finishes loading.
    pub pending_import_provenance: HashMap<u64, (PathBuf, Option<String>)>,
}

#[derive(Clone, Debug)]
pub struct PendingXlsxSheetPick {
    pub path: PathBuf,
    pub sheets: Vec<micro_parquet::connectors::XlsxSheetInfo>,
}

#[derive(Clone, Debug)]
pub struct ImportWarningsModal {
    pub source_label: String,
    pub warnings: Vec<micro_parquet::connectors::ImportWarning>,
}

#[derive(Clone, Debug, Default)]
pub struct ClipboardPasteModal {
    pub open: bool,
    pub text: String,
    pub error: Option<String>,
}

impl MicroParquetApp {
    pub fn new(paths: PortablePaths, egui_ctx: egui::Context) -> Self {
        #[cfg(feature = "banking")]
        let presets = CustomBucketDef::load_all_presets(&paths.buckets_file);
        #[cfg(feature = "banking")]
        let rate_presets = RateBandDef::load_all_presets(&paths.rate_bands_file());
        let (settings, settings_note) = micro_parquet::settings::Settings::load(&paths.root_dir);
        let (start_zoom, zoom_note) = settings.start_zoom(theme::UI_ZOOM_DEFAULT);
        let settings_note = match (settings_note, zoom_note) {
            (Some(a), Some(b)) => Some(format!("{} {}", a, b)),
            (a, b) => a.or(b),
        };
        let recent_commands = std::fs::read_to_string(paths.root_dir.join("recent_commands.txt"))
            .map(|t| micro_parquet::commands::recent_from_text(&t))
            .unwrap_or_default();
        // what an earlier run left of the chart studio's temporary files
        micro_parquet::charts::echarts::clean_chart_temp(&paths.temp_dir);
        let mut app = Self {
            jobs: JobQueue::new(move || egui_ctx.request_repaint()),
            tab_id_counter: 0,
            pending_refresh: HashMap::new(),
            pending_summary: HashMap::new(),
            pending_explore: Default::default(),
            paths,
            tabs: Vec::new(),
            active_tab: 0,
            num_format: micro_parquet::edition::default_number_format(),
            global_decimals: 2,
            parquet_dialect: ParquetDialect::ArchiveZstd,
            export_csv_mdy: false,
            // U2: the Data side panel starts folded; adding a step or clicking a column opens it (the Classic layout opens it)
            show_steps_sidebar: false,
            chart_popped: false,
            chart_builder_next: false,
            chart_builder_rects: Default::default(),
            chart_pop_requests: 0,
            chart_tabs: HashMap::new(),
            dashboard_ui: Default::default(),
            report_tables: Default::default(),
            chart_tab_checked_at: 0.0,
            drill_rects: Vec::new(),
            show_summary_row: true,
            right_tab: RightTab::Steps,
            selected_column: None,
            selected_step: None,
            confirm_delete_step: None,
            inspector_log: false,
            insert_after: None,
            editing: None,
            show_about: false,
            kit_gallery: ui::kit::gallery::KitGalleryState::default(),
            assistant: ui::assistant::AssistantUi { open: settings.assistant_open, ..Default::default() },
            ws: ui::shell::WorkspaceUi { view: settings.last_view.as_deref().and_then(micro_parquet::workspace::View::from_name).unwrap_or_default(), ..Default::default() },
            shell6: ui::shell6::Shell6Ui::default(),
            use_shell6_rail: true,
            plain_time_scope: !cfg!(feature = "banking"),
            row_details_open: false,
            status_log: Vec::new(),
            status_logged: String::new(),
            messages_open: false,
            quit_guard: false,
            quit_confirmed: false,
            command_open: false,
            command_query: String::new(),
            command_cursor: 0,
            command_focus: false,
            command_opened_pass: 0,
            command_box_rect: egui::Rect::NOTHING,
            recent_commands,
            dark_mode: false,
            ui_zoom: start_zoom,
            maximize_wanted: false,
            maximise_guard: MaximiseGuard::default(),
            window_maximized_now: None,
            pending_csv_modal: None,
            template_pick: None,
            schema_confirm: None,
            open_notes: HashMap::new(),
            settings: settings.clone(),
            right_panel_w: settings.right_panel_width.unwrap_or(ui::theme::RIGHT_PANEL_W).max(ui::theme::RIGHT_PANEL_W),
            right_panel_dragging: false,
            sql_rects: ui::sql::SqlRects::default(),
            window_title: ui::tabs::window_title(None),
            about_rects: AboutRects::default(),
            opened_folder: None,
            #[cfg(test)]
            test_pick: None,
            #[cfg(test)]
            file_dialog_requests: 0,
            batch_modal: BatchModalState::default(),
            active_tool: ActiveToolModal::None,
            status_message:
                "Ready. Open a CSV/Parquet file, load a .mpq.json macro, or run a Batch conversion."
                    .to_string(),

            filter: FilterState::default(),
            sort: SortState::default(),
            sort_lists: SortListsState::default(),
            calendar_dialog: Default::default(),
            colour_picker: Default::default(),
            house_dialog: Default::default(),
            split_date: Default::default(),
            auto_order_waits: Vec::new(),
            chart_gallery: Default::default(),
            chart_save: Default::default(),
            chart_open: Default::default(),
            chart_book: Default::default(),
            chart_pending: HashMap::new(),
            runs: RunsState::default(),
            project: Default::default(),
            packs: PacksState::default(),
            mom: MomState::default(),
            movers: MoversState::default(),
            dq: DqState::default(),
            #[cfg(feature = "banking")]
            mud: MudState::default(),
            picker: PickerPanel::default(),
            picker_totals: HashMap::new(),
            picker_tool: ActiveToolModal::None,
            columns: ColumnsState::default(),
            cond: CondState::default(),
            calc: CalcState::default(),
            normaliser: NormState::default(),
            clean_breaks: CleanBreaksState::default(),
            tab_rename: None,
            pivot: PivotState::default(),
            pivot_builder: PivotBuilderState::default(),
            pivot_bar: PivotBarState::default(),
            nested_views: HashMap::new(),
            pivot_reports: HashMap::new(),
            tab_notes: HashMap::new(),
            pivot_report_key: HashMap::new(),
            #[cfg(feature = "banking")]
            cl_migration: ClMigrationState::default(),
            #[cfg(feature = "banking")]
            gap: GapState::default(),
            #[cfg(feature = "banking")]
            cf: CfLadderState::default(),
            #[cfg(feature = "banking")]
            irrbb: IrrbbState::default(),
            #[cfg(feature = "banking")]
            behaviour: BehaviourState::default(),
            #[cfg(feature = "banking")]
            curves: CurvesState::default(),
            stack: StackState::default(),
            join: JoinState::default(),
            #[cfg(feature = "banking")]
            recon: ReconcileState::default(),
            #[cfg(feature = "banking")]
            buckets: BucketState { presets, ..BucketState::default() },
            #[cfg(feature = "banking")]
            rate_band: RateBandState { presets: rate_presets, ..RateBandState::default() },
            #[cfg(feature = "banking")]
            shock: ShockState::default(),
            #[cfg(feature = "banking")]
            ftp: FtpState::default(),
            #[cfg(feature = "banking")]
            audit: AuditState::default(),
            #[cfg(feature = "banking")]
            duration: DurationState::default(),
            #[cfg(feature = "banking")]
            provision: ProvisionState::default(),
            #[cfg(feature = "banking")]
            overdue: OverdueState::default(),
            #[cfg(feature = "banking")]
            cl1: Cl1State::default(),
            #[cfg(feature = "banking")]
            liq: LiqState::default(),
            #[cfg(feature = "banking")]
            ecl: EclState::default(),
            #[cfg(feature = "banking")]
            pending_ecl_summary: None,
            #[cfg(feature = "banking")]
            limits: LimitState::default(),
            macros: MacroState::default(),
            export: ExportState::default(),
            chart: ChartState::default(),
            pending_xlsx_sheet_pick: None,
            import_warnings_modal: None,
            clipboard_paste_modal: ClipboardPasteModal::default(),
            pdf_wizard: Default::default(),
            pending_import_provenance: HashMap::new(),
        };
        if let Some(note) = settings_note {
            app.status_message = note;
        }
        // a broken house colours file is refused at start-up, with its line; the charts use the palette (Phase 8 W7)
        if let Some(e) = micro_parquet::charts::colours::house::error() {
            app.status_message = e;
        }
        app
    }

    /// Writes `settings.json`; a failure goes to the status line.
    pub(crate) fn save_settings(&mut self) {
        if let Err(e) = self.settings.save(&self.paths.root_dir) {
            self.status_message = format!("Settings were not saved: {:#}", e);
        }
    }
}

impl eframe::App for MicroParquetApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame_ui(ctx);
    }

    /// The chart studio's temporary files (previews, chart-data tables) go when the app closes.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // the pivot builder's own window: where it was when the app closed
        if self.pivot_builder.popped {
            self.pivot_save_popout_rect();
        }
        micro_parquet::charts::echarts::clean_chart_temp(&self.paths.temp_dir);
        // the view the window was in comes back next time
        if let Some(m) = self.window_maximized_now {
            self.settings.window_maximized = Some(m);
        }
        self.save_settings();
    }
}

impl MicroParquetApp {
    /// Opens the window maximised and remembers whether it was maximised. The system can drop a maximise that is
    /// asked for before the window is shown (or when it is moved to a 125% screen), so the request is repeated every
    /// 10 frames until the window reports it is maximised, for at most 300 frames.
    fn keep_maximised(&mut self, ctx: &egui::Context) {
        let (maximized, minimized, outer, monitor) =
            ctx.input(|i| (i.viewport().maximized, i.viewport().minimized, i.viewport().outer_rect, i.viewport().monitor_size));
        if self.maximize_wanted {
            let (cmd, ask_again) = self.maximise_guard.step(MaximiseInfo { maximized, outer, monitor });
            match cmd {
                MaximiseCmd::Maximise => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true)),
                MaximiseCmd::Restore => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false)),
                MaximiseCmd::None => {}
                MaximiseCmd::Done => self.maximize_wanted = false,
            }
            if ask_again {
                ctx.request_repaint();
            }
        } else if minimized != Some(true) {
            if let Some(m) = maximized {
                self.window_maximized_now = Some(m);
            }
        }
    }

    /// One frame of the whole window: panels, central table, dialogs. (Tests draw it in a
    /// headless egui context at a given window size and scale.)
    pub(crate) fn frame_ui(&mut self, ctx: &egui::Context) {
        // A PII key created by a pipeline nobody announced it for is never silent.
        if let Some(note) = take_pii_key_created_note() {
            self.status_message = note;
        }
        self.keep_maximised(ctx);
        self.poll_jobs(ctx);
        self.project_tick(ctx);
        let now = ctx.input(|i| i.time);
        self.chart_tab_links_tick(now);
        self.dashboard_tick();
        if ctx.input(|i| i.viewport().close_requested()) {
            match self.close_requested() {
                ui::jobs::CloseDecision::Ask => ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose),
                ui::jobs::CloseDecision::Exit => {}
            }
        }
        self.handle_palette_shortcut(ctx);
        self.handle_assistant_shortcut(ctx);
        self.handle_copy_shortcut(ctx);
        self.handle_zoom_keys(ctx);
        self.update_window_title(ctx);
        self.handle_step_shortcuts(ctx);
        self.handle_drill_back_key(ctx);
        self.handle_tab_shortcuts(ctx);
        self.sync_view();
        // R6: the new shell has the prototype's top bar and a toolbar row in the Data, Visuals and Model panels; the
        // Classic layout (MicroParquet only, for one release) keeps the menu bar.
        let bar_h = if self.use_shell6_rail {
            self.ws.bar_rects = self.render_shell_top_bar(ctx);
            theme::SHELL_TOP_BAR_H
        } else {
            self.ws.bar_rects = self.render_top_bar(ctx);
            theme::TOP_BAR_H
        };
        self.render_status_bar(ctx);
        self.render_rail(ctx);
        // the tabs belong to the Data and Visuals panels: Home, Measures and the studios do not show them
        if !self.use_shell6_rail || matches!(self.shell6.active_panel, micro_parquet::shell6::Panel6::Data | micro_parquet::shell6::Panel6::Visuals) {
            self.render_tab_strip_panel(ctx);
        }
        if self.use_shell6_rail {
            let tool_rects = self.render_panel_toolbar(ctx);
            self.ws.bar_rects.extend(tool_rects);
        }
        // Modal dialogs may cover the right panel: their area is the window less the top bar, the
        // tab strip and the status bar. (The central panel takes the rest, so egui cannot be
        // asked for it later.) Only the non-modal panels keep clear of the right panel.
        // (a dialog may cover the rail, and in the Model view, which has no tab strip, it still stays clear of that strip's place)
        let mut area = ctx.available_rect();
        area.set_left(ctx.screen_rect().left());
        area.set_top(area.top().max(bar_h + theme::TAB_STRIP_H));
        theme::set_dialog_area(ctx, area);
        self.render_assistant_panel(ctx);
        self.render_right_panel(ctx);
        theme::set_central_area(ctx, ctx.available_rect());

        // Central workspace: 6-panel shell dispatch (Home, Data, Model, Measures, Visuals, Dashboard studio, Report studio).
        let tk = theme::active_tokens(self.dark_mode);
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(tk.bg).inner_margin(theme::MARGIN_CENTRAL))
            .show(ctx, |ui| {
                if self.use_shell6_rail {
                    match self.shell6.active_panel {
                        micro_parquet::shell6::Panel6::Home => {
                            self.render_home_live(ui);
                            return;
                        }
                        micro_parquet::shell6::Panel6::Measures => {
                            self.render_measures_live(ui);
                            return;
                        }
                        micro_parquet::shell6::Panel6::ReportStudio => {
                            self.render_report_studio_live(ui);
                            return;
                        }
                        // R6: the Dashboard panel before a project is open says so, instead of showing the data tab
                        micro_parquet::shell6::Panel6::DashboardStudio if self.ws.view != micro_parquet::workspace::View::Dashboard => {
                            let hint = micro_parquet::workspace::dashboard_needs_project_hint();
                            self.render_hint(ui, &hint);
                            return;
                        }
                        _ => {}
                    }
                }
                if self.ws.view == micro_parquet::workspace::View::Model {
                    self.render_model_page(ui);
                    return;
                }
                if self.dashboard_ui.open && self.project.dashboard.is_some() && self.ws.view == micro_parquet::workspace::View::Dashboard {
                    self.render_dashboard_main(ui);
                    return;
                }
                if self.use_shell6_rail && self.shell6.active_panel == micro_parquet::shell6::Panel6::Visuals {
                    let tab_id_opt: Option<u64> = self.tabs.get(self.active_tab).map(|t| t.id);
                    let fields = self.shelf_fields();
                    if self.shell6.shelf_tab_id != tab_id_opt {
                        // keep the shelves of the tab left, and bring back those of the tab shown (R4)
                        let s6 = &mut self.shell6;
                        if let Some(old) = s6.shelf_tab_id {
                            let set = crate::ui::shell6::ShelfSet {
                                rows: std::mem::take(&mut s6.shelf_rows),
                                cols: std::mem::take(&mut s6.shelf_cols),
                                vals: std::mem::take(&mut s6.shelf_vals),
                                filters: std::mem::take(&mut s6.shelf_filters),
                                val_aggs: std::mem::take(&mut s6.shelf_val_aggs),
                                filter_values: std::mem::take(&mut s6.shelf_filter_values),
                            };
                            s6.shelves_by_tab.insert(old, set.clone());
                            // a tab never seen yet starts from the same shelves (the fields it lacks are dropped below)
                            s6.shelf_rows = set.rows;
                            s6.shelf_cols = set.cols;
                            s6.shelf_vals = set.vals;
                            s6.shelf_filters = set.filters;
                            s6.shelf_val_aggs = set.val_aggs;
                            s6.shelf_filter_values = set.filter_values;
                        }
                        if let Some(set) = tab_id_opt.and_then(|id| s6.shelves_by_tab.get(&id)).cloned() {
                            s6.shelf_rows = set.rows;
                            s6.shelf_cols = set.cols;
                            s6.shelf_vals = set.vals;
                            s6.shelf_filters = set.filters;
                            s6.shelf_val_aggs = set.val_aggs;
                            s6.shelf_filter_values = set.filter_values;
                        }
                        s6.shelves_by_tab.retain(|id, _| self.tabs.iter().any(|t| t.id == *id));
                        self.shell6.shelf_tab_id = tab_id_opt;
                        // Remove any stale shelf columns that don't exist in the newly active tab.
                        let has = |c: &String| fields.iter().any(|f| &f.name == c);
                        self.shell6.shelf_rows.retain(has);
                        self.shell6.shelf_cols.retain(has);
                        self.shell6.shelf_vals.retain(has);
                        self.shell6.shelf_filters.retain(has);
                        self.shell6.shelf_val_aggs.retain(|c, _| has(c));
                        self.shell6.shelf_filter_values.retain(|c, _| has(c));
                        self.shell6.shelf_filter_popup = None;
                        self.shell6.sync_shelves_to_chart_studio();
                    }
                    // R20: the Visuals page scrolls when the shelves, their chart and the list leave the tab's own chart or
                    // pivot too little room: that part always gets at least VISUALS_MIN_CONTENT_H.
                    egui::ScrollArea::vertical().id_salt("visuals_page").auto_shrink([false, false]).show(ui, |ui| self.render_visuals_page(ui, &fields));
                    return;
                }
                self.render_main_tab_content(ui);
            });

        // Modals
        self.render_csv_schema_modal(ctx);
        self.render_xlsx_sheet_picker(ctx);
        self.render_import_warnings_modal(ctx);
        self.render_clipboard_paste_modal(ctx);
        self.render_pdf_wizard(ctx);
        self.render_template_picker(ctx);
        self.render_schema_confirm(ctx);
        self.render_export_guard(ctx);
        self.render_text_number_guard(ctx);
        self.render_pdf_options(ctx);
        self.render_batch_modal(ctx);
        self.render_active_tool_modal(ctx);
        self.render_about(ctx);
        self.render_row_details(ctx);
        self.render_messages(ctx);
        self.render_command_palette(ctx);
        self.render_settings_dialog(ctx);
        ui::kit::gallery::show_gallery(ctx, &mut self.kit_gallery, self.settings.reduce_motion);
        self.render_quit_guard(ctx);
        self.render_chart_popout(ctx);
    }
}

impl MicroParquetApp {
    pub(crate) fn file_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> egui::Response {
        use micro_parquet::commands::{CommandGroup, CommandId};
        ui.menu_button("File", |ui| {
            for c in micro_parquet::commands::in_group(CommandGroup::File) {
                if matches!(c.id, CommandId::ProjectNew | CommandId::SaveMacro | CommandId::Quit) {
                    ui.separator();
                }
                if c.id == CommandId::ProjectRecent {
                    // the last projects, newest first (the same list is in Ctrl+K as "Open recent project…")
                    let recent = self.settings.recent_projects.clone();
                    ui.menu_button(format!("{}  Open recent project", ui::commands::command_icon(c.id)), |ui| {
                        if recent.is_empty() {
                            ui.add_enabled(false, egui::Button::new("No recent projects"));
                        }
                        for p in &recent {
                            let path = PathBuf::from(p);
                            if ui.button(micro_parquet::project::project_name(&path)).on_hover_text(p).clicked() {
                                ui.close_menu();
                                self.project_request(ui::project::AfterPrompt::OpenPath(path));
                            }
                        }
                    });
                    continue;
                }
                self.command_menu_item(ui, ctx, c.id);
            }
        })
        .response
    }

    /// The Settings menu: the dialog, the theme and the zoom. Everything else is a section of the dialog.
    pub(crate) fn settings_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> egui::Response {
        ui.menu_button("Settings", |ui| {
            self.command_menu_item(ui, ctx, micro_parquet::commands::CommandId::Settings);
            ui.separator();
            let theme_label = if self.dark_mode { "Switch to Light Theme" } else { "Switch to Dark Theme" };
            if ui.button(format!("{}  {}", if self.dark_mode { theme::ph::SUN } else { theme::ph::MOON }, theme_label)).clicked() {
                self.dark_mode = !self.dark_mode;
                theme::apply_ui_theme(ctx, self.dark_mode, self.ui_zoom);
            }
            let zoom_title = format!("Zoom  {}", ui::zoom::percent_text(self.ui_zoom));
            ui.menu_button(zoom_title, |ui| self.zoom_menu_contents(ui, ctx));
            #[cfg(feature = "banking")]
            {
                ui.separator();
                let layout_label = if self.use_shell6_rail {
                    "Switch to Classic layout"
                } else {
                    "Switch to 6-panel layout"
                };
                if ui.button(layout_label).clicked() {
                    self.use_shell6_rail = !self.use_shell6_rail;
                    // U2: the Classic layout keeps its side panel open, as it always was
                    if !self.use_shell6_rail {
                        self.show_steps_sidebar = true;
                    }
                    self.status_message = if self.use_shell6_rail {
                        "Switched to 6-panel layout.".to_string()
                    } else {
                        "Switched to Classic layout.".to_string()
                    };
                    ui.close_menu();
                }
            }
        })
        .response
    }

    /// Copies the rows on the page to the clipboard, tab-separated (K4).
    pub(crate) fn copy_table_as(&mut self, ctx: &egui::Context, kind: CopyKind) {
        if let Some(tab) = self.tabs.get(self.active_tab) {
            // slice-ok: Copy copies the rows on the page by design
            let txt = copy_table_text(&tab.cached_slice, &tab.col_formats, self.num_format, self.global_decimals, kind);
            ctx.copy_text(txt);
            let n = tab.cached_slice.height().min(2000);
            let what = match kind {
                CopyKind::Plain => "plain numbers in the shown unit, the unit in the header",
                CopyKind::AsShown => "as shown",
                CopyKind::Raw => "raw BDT numbers",
            };
            self.status_message = if (n as usize) < tab.total_rows {
                format!("Copied {} of the table's {} rows (the rows on this page; {}).", n, format_with_commas(tab.total_rows as f64, 0), what)
            } else {
                format!("Copied {} rows to the clipboard ({}).", n, what)
            };
        }
    }

    pub(crate) fn copy_table_to_clipboard(&mut self, ctx: &egui::Context) {
        self.copy_table_as(ctx, CopyKind::Plain);
    }

    /// Ctrl+C copies the table, unless a text box (or a dialog's text) has the keyboard.
    pub(crate) fn handle_copy_shortcut(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() || self.tabs.is_empty() || self.active_tool != ActiveToolModal::None || self.command_open {
            return;
        }
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy))) {
            self.copy_table_as(ctx, CopyKind::Plain);
        }
    }

    /// A flat toolbar button for a command, always with its label; greyed with the reason when it cannot run.
    pub(crate) fn toolbar_button(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, id: micro_parquet::commands::CommandId) -> egui::Response {
        let reason = self.command_unavailable(id);
        let btn = ui
            .add_enabled_ui(reason.is_none(), |ui| theme::flat_button(ui, ui::commands::command_icon(id), ui::commands::toolbar_label(id)))
            .inner;
        let btn = match reason {
            Some(r) => btn.on_disabled_hover_text(r),
            None => btn,
        };
        if btn.clicked() {
            self.run_command(ctx, id);
        }
        btn
    }

    /// The search box on the right of the toolbar ("Search actions and columns", Ctrl K).
    pub(crate) fn command_box(&mut self, ui: &mut egui::Ui, width: f32) -> egui::Response {
        let tk = *theme::tokens(self.dark_mode);
        let resp = egui::Frame::none()
            .fill(tk.accent_soft)
            .stroke(theme::line(tk.accent_soft_border))
            .rounding(egui::Rounding::same(theme::RADIUS_PANEL))
            .inner_margin(theme::MARGIN_SEARCH_BOX)
            .show(ui, |ui| {
                ui.set_width((width - theme::SEARCH_FRAME_PAD).max(0.0));
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(theme::ph::MAGNIFYING_GLASS).color(tk.accent));
                    let hint = if width >= theme::SEARCH_LONG_HINT_W { "Search actions, columns, help\u{2026}" } else { "Search\u{2026}" };
                    ui.add(egui::Label::new(egui::RichText::new(hint).color(tk.accent)).truncate());
                    // a very narrow box keeps the icon and "Search…"; the Ctrl K badge needs room
                    if width >= theme::SEARCH_BADGE_MIN_W {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            egui::Frame::none()
                                .fill(tk.surface)
                                .stroke(theme::line(tk.border))
                                .rounding(egui::Rounding::same(theme::RADIUS_SMALL))
                                .inner_margin(theme::MARGIN_KEYCAP)
                                .show(ui, |ui| {
                                    ui.label(theme::mono("Ctrl K").size(theme::TEXT_KEYCAP).color(tk.muted));
                                });
                        });
                    }
                });
            })
            .response
            .interact(egui::Sense::click());
        self.command_box_rect = resp.rect;
        if resp.clicked() {
            // the box opens the search and closes it again
            if self.command_open {
                self.command_open = false;
            } else {
                self.open_command_palette();
            }
        }
        resp
    }

    pub(crate) fn render_about(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let tk = *theme::tokens(self.dark_mode);
        let mut open = true;
        let mut close = false;
        let mut open_folder = false;
        let mut rects = AboutRects::default();
        let key_text = match micro_parquet::engine::read_pii_key(&micro_parquet::engine::pii_key_path()) {
            Ok(Some(k)) => micro_parquet::engine::pii_key_fingerprint(&k),
            Ok(None) => "not created yet (it is made the first time a column is masked)".to_string(),
            Err(e) => format!("could not be read: {:#}", e),
        };
        let folder = self.paths.root_dir.display().to_string();
        let about_title = format!("About {}", micro_parquet::edition::APP_NAME);
        theme::modal(&about_title).open(&mut open).default_width(theme::DIALOG_W_ABOUT).show(ctx, |d| {
            d.body(|ui| {
                ui.set_max_width(ui.available_width());
                let wrap = |ui: &mut egui::Ui, text: String| {
                    ui.add(egui::Label::new(text).wrap());
                };
                rects.version = ui.label(theme::semibold(format!("{} v{}", micro_parquet::edition::APP_NAME, micro_parquet::edition::APP_VERSION)).size(theme::TEXT_HEADING)).rect;
                rects.build = ui.label(egui::RichText::new(format!("Built {}", env!("MP_BUILD_DATE"))).color(tk.muted)).rect;
                ui.add_space(theme::SPACE_S);
                #[cfg(feature = "banking")]
                let about_desc = "Portable CSV/Parquet viewer, converter and editor for treasury, ALM and loans analytics.";
                #[cfg(not(feature = "banking"))]
                let about_desc = micro_parquet::edition::APP_ABOUT;
                wrap(ui, about_desc.to_string());
                ui.add_space(theme::SPACE_S);
                ui.label(theme::semibold("What it does"));
                #[cfg(feature = "banking")]
                let bullets = [
                    "Out-of-core Polars engine: big files stay on disk",
                    "Multi-tab views, each with its own steps",
                    "Custom maturity buckets and rate bands",
                    "Per-metric number formats (Crore, Lakh, Million, Thousand)",
                ];
                #[cfg(not(feature = "banking"))]
                let bullets = [
                    "Out-of-core Polars engine: big files stay on disk",
                    "Multi-tab views, each with its own steps",
                    "Formula measures, nested pivots, charts and paginated reports",
                    "Per-metric number formats (Million, Thousand, Percent)",
                ];
                for line in bullets {
                    wrap(ui, format!("\u{2022}  {}", line));
                }
                ui.add_space(theme::SPACE_S);
                ui.label(theme::semibold(format!("Data folder ({})", micro_parquet::edition::PORTABLE_DIR_NAME)));
                ui.horizontal(|ui| {
                    rects.folder = ui.add(egui::Label::new(theme::mono(folder.clone())).truncate()).on_hover_text(folder.clone()).rect;
                });
                let b = ui.button("Open folder");
                rects.open_folder = b.rect;
                if b.clicked() {
                    open_folder = true;
                }
                ui.add_space(theme::SPACE_S);
                ui.label(theme::semibold("Masking key"));
                rects.key = ui.add(egui::Label::new(theme::mono(key_text.clone())).wrap()).rect;
                ui.add_space(theme::SPACE_S);
                ui.label(theme::semibold("Fonts"));
                rects.fonts = ui
                    .add(egui::Label::new("Source Sans 3 and JetBrains Mono, both under the SIL Open Font License 1.1 (OFL). The licence texts are in assets/fonts and THIRD_PARTY_NOTICES.md.").wrap())
                    .rect;
            });
            d.footer(|ui| {
                let b = ui.button("Close");
                rects.close = b.rect;
                if b.clicked() {
                    close = true;
                }
            });
        });
        self.about_rects = rects;
        if open_folder {
            self.open_data_folder();
        }
        if close {
            open = false;
        }
        if !open {
            self.show_about = false;
        }
    }

    /// Shows the data folder in the system's file manager.
    pub(crate) fn open_data_folder(&mut self) {
        let dir = self.paths.root_dir.clone();
        self.opened_folder = Some(dir.clone());
        #[cfg(not(test))]
        {
            let result = if cfg!(target_os = "windows") {
                std::process::Command::new("explorer").arg(&dir).spawn()
            } else if cfg!(target_os = "macos") {
                std::process::Command::new("open").arg(&dir).spawn()
            } else {
                std::process::Command::new("xdg-open").arg(&dir).spawn()
            };
            if let Err(e) = result {
                self.status_message = format!("Could not open the folder {}: {}", dir.display(), e);
            }
        }
    }

    /// Switches the 6-panel shell to `panel` and keeps the underlying 4-view state synchronized.
    pub(crate) fn activate_panel6(&mut self, panel: micro_parquet::shell6::Panel6) {
        self.shell6.active_panel = panel;
        if let Some(v) = crate::ui::shell6::view_for_panel(panel) {
            self.switch_view(v);
        }
    }

    /// Snapshots an in-memory Polars `DataFrame` into a unique `<temp_scratch>/<slug>_<pid>_<seq>.parquet`
    /// and opens it as a live tab, preserving the clean display `name` and optional original source path.
    pub(crate) fn open_in_memory_df_with_source(
        &mut self,
        name: &str,
        df: polars::prelude::DataFrame,
        source_path: Option<PathBuf>,
        sheet_name: Option<String>,
    ) -> Result<u64, String> {
        self.open_in_memory_df_formatted(name, df, source_path, sheet_name, HashMap::new())
    }

    /// Opens a table whose figures are in the source's own unit (a PDF publication's USD million, say): its number columns show as
    /// plain numbers with commas, never in the global Crore scale (which would show every value as 0.00 Cr).
    pub(crate) fn open_in_memory_df_plain(&mut self, name: &str, df: polars::prelude::DataFrame) -> Result<(), String> {
        let plain: HashMap<String, ColumnFormatSpec> = df
            .get_columns()
            .iter()
            .filter(|c| c.dtype().is_numeric())
            .map(|c| (c.name().to_string(), ColumnFormatSpec { fmt_type: MetricFormatType::StandardCommas, decimals: 2 }))
            .collect();
        self.open_in_memory_df_formatted(name, df, None, None, plain).map(|_| ())
    }

    pub(crate) fn open_in_memory_df_formatted(
        &mut self,
        name: &str,
        mut df: polars::prelude::DataFrame,
        source_path: Option<PathBuf>,
        sheet_name: Option<String>,
        col_formats: HashMap<String, ColumnFormatSpec>,
    ) -> Result<u64, String> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT_SNAPSHOT_ID: AtomicU64 = AtomicU64::new(1);

        let _ = std::fs::create_dir_all(&self.paths.temp_dir);
        let slug: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
            .collect();
        let slug = slug.trim_matches('_');
        let slug = if slug.is_empty() { "table" } else { slug };
        let seq = NEXT_SNAPSHOT_ID.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = self.paths.temp_dir.join(format!("{slug}_{pid}_{seq}.parquet"));
        let mut f = std::fs::File::create(&path)
            .map_err(|e| format!("Could not create snapshot {}: {e}", path.display()))?;
        polars::prelude::ParquetWriter::new(&mut f)
            .finish(&mut df)
            .map_err(|e| format!("Could not write Parquet snapshot: {e}"))?;
        let tab_id = self.create_tab_from_source_with(
            name.to_string(),
            TabSource::SingleFile {
                path,
                is_parquet: true,
                config: IngestionConfig::default(),
            },
            Vec::new(),
            col_formats,
            None,
        );
        if let Some(src) = source_path {
            self.pending_import_provenance.insert(tab_id, (src, sheet_name));
        }
        self.activate_panel6(micro_parquet::shell6::Panel6::Data);
        Ok(tab_id)
    }

    /// Snapshots an in-memory Polars `DataFrame` (from a sample dataset or pure-Rust connector)
    /// into a unique temporary Parquet file and opens it as a live tab.
    pub(crate) fn open_in_memory_df(&mut self, name: &str, df: polars::prelude::DataFrame) -> Result<(), String> {
        self.open_in_memory_df_with_source(name, df, None, None).map(|_| ())
    }

    /// Opens an `.xlsx` workbook: if it has multiple sheets, shows the worksheet picker modal;
    /// if it has a single sheet, imports it immediately.
    pub(crate) fn initiate_xlsx_open(&mut self, path: PathBuf) {
        match micro_parquet::connectors::list_xlsx_sheets(&path) {
            Ok(sheets) if sheets.len() > 1 => {
                let n = sheets.len();
                self.pending_xlsx_sheet_pick = Some(PendingXlsxSheetPick { path, sheets });
                self.status_message = format!("Workbook has {n} worksheets. Choose one to import.");
            }
            Ok(sheets) => {
                let first = sheets.first().map(|s| s.name.clone());
                self.import_xlsx_sheet(path, first.as_deref());
            }
            Err(e) => {
                self.status_message = format!("Excel import failed: {e}");
            }
        }
    }

    /// Imports a specific worksheet from an `.xlsx` workbook, recording provenance and displaying
    /// any import warnings in a modal dialog.
    pub(crate) fn import_xlsx_sheet(&mut self, path: PathBuf, sheet_name: Option<&str>) {
        match micro_parquet::connectors::read_xlsx_sheet(&path, sheet_name) {
            Ok(tbl) => {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("excel_sheet")
                    .to_string();
                let label = match sheet_name {
                    Some(sn) if !sn.is_empty() && !sn.eq_ignore_ascii_case("Sheet1") => {
                        format!("{stem} — {sn}")
                    }
                    _ => stem,
                };
                let warnings = tbl.warnings;
                let warn_txt = if warnings.is_empty() {
                    String::new()
                } else {
                    format!(" ({} warning(s))", warnings.len())
                };
                match self.open_in_memory_df_with_source(
                    &label,
                    tbl.df,
                    Some(path),
                    Some(tbl.name),
                ) {
                    Ok(_) => {
                        let msg = format!("Loaded Excel '{label}'{warn_txt}.");
                        self.shell6.connector_status = Some(msg.clone());
                        self.status_message = msg;
                        if !warnings.is_empty() {
                            self.import_warnings_modal = Some(ImportWarningsModal {
                                source_label: label,
                                warnings,
                            });
                        }
                    }
                    Err(e) => self.status_message = e,
                }
            }
            Err(e) => self.status_message = format!("Excel import failed: {e}"),
        }
    }

    /// Parses delimited text via `connectors::parse_clipboard_table` and opens it as a live tab.
    pub(crate) fn import_clipboard_text(&mut self, text: &str) -> Result<(), String> {
        let tbl = micro_parquet::connectors::parse_clipboard_table(text)
            .map_err(|e| format!("Clipboard import failed: {e}"))?;
        let warnings = tbl.warnings;
        let warn_txt = if warnings.is_empty() {
            String::new()
        } else {
            format!(" ({} warning(s))", warnings.len())
        };
        let rows = tbl.df.height();
        let cols = tbl.df.width();
        self.open_in_memory_df_with_source("Clipboard", tbl.df, None, None)?;
        let msg = format!("Imported clipboard table ({rows} rows x {cols} cols){warn_txt}.");
        self.shell6.connector_status = Some(msg.clone());
        self.status_message = msg;
        if !warnings.is_empty() {
            self.import_warnings_modal = Some(ImportWarningsModal {
                source_label: "Clipboard".to_string(),
                warnings,
            });
        }
        Ok(())
    }

    /// Multi-sheet Excel picker modal (Group E).
    pub(crate) fn render_xlsx_sheet_picker(&mut self, ctx: &egui::Context) {
        let Some(pick) = self.pending_xlsx_sheet_pick.clone() else {
            return;
        };
        let mut chosen: Option<String> = None;
        let mut cancel = false;
        let file_name = pick
            .path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("workbook.xlsx");
        egui::Window::new("Select Excel Worksheet")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!(
                    "'{file_name}' contains {} worksheets. Choose one to open:",
                    pick.sheets.len()
                ));
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for s in &pick.sheets {
                        if ui.button(&s.name).clicked() {
                            chosen = Some(s.name.clone());
                        }
                    }
                });
                ui.add_space(8.0);
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        if let Some(sheet) = chosen {
            self.pending_xlsx_sheet_pick = None;
            self.import_xlsx_sheet(pick.path, Some(&sheet));
        } else if cancel {
            self.pending_xlsx_sheet_pick = None;
            self.status_message = "Excel import cancelled.".to_string();
        }
    }

    /// Import warnings dialog (merged cells, numbers stored as text, skipped files) (Group E).
    pub(crate) fn render_import_warnings_modal(&mut self, ctx: &egui::Context) {
        let Some(modal) = self.import_warnings_modal.clone() else {
            return;
        };
        let mut close = false;
        egui::Window::new("Import Warnings")
            .collapsible(false)
            .resizable(true)
            .default_width(480.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} warning(s) while importing '{}':",
                        modal.warnings.len(),
                        modal.source_label
                    ))
                    .strong(),
                );
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for w in &modal.warnings {
                        ui.label(format!("• {w}"));
                        ui.add_space(2.0);
                    }
                });
                ui.add_space(8.0);
                if ui.button("OK").clicked() {
                    close = true;
                }
            });
        if close {
            self.import_warnings_modal = None;
        }
    }

    /// Clipboard table paste modal wired to `connectors::parse_clipboard_table` (Group E).
    pub(crate) fn render_clipboard_paste_modal(&mut self, ctx: &egui::Context) {
        if !self.clipboard_paste_modal.open {
            return;
        }
        let mut do_import = false;
        let mut cancel = false;
        egui::Window::new("Paste Table from Clipboard")
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Paste tab-, comma-, semicolon-, or pipe-separated rows below (Ctrl+V):");
                ui.add_space(4.0);
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.clipboard_paste_modal.text)
                            .desired_rows(10)
                            .desired_width(f32::INFINITY)
                            .hint_text("Account\tBalance\n1001\t2500.50\n1002\t4100.00"),
                    );
                });
                if let Some(err) = &self.clipboard_paste_modal.error {
                    ui.add_space(4.0);
                    ui.colored_label(egui::Color32::from_rgb(185, 28, 28), err);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Import Table").clicked() {
                        do_import = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if do_import {
            let txt = self.clipboard_paste_modal.text.clone();
            match self.import_clipboard_text(&txt) {
                Ok(()) => {
                    self.clipboard_paste_modal.open = false;
                    self.clipboard_paste_modal.text.clear();
                    self.clipboard_paste_modal.error = None;
                }
                Err(e) => {
                    self.clipboard_paste_modal.error = Some(e);
                }
            }
        } else if cancel {
            self.clipboard_paste_modal.open = false;
            self.clipboard_paste_modal.error = None;
        }
    }

    /// R8: what Home lists: the project, the open tables, the dashboard pages, the report, the Visuals count and the recent projects.
    pub(crate) fn home_overview(&self) -> crate::ui::shell6::HomeOverview {
        crate::ui::shell6::HomeOverview {
            project_name: self.project.active.then(|| self.project.name.clone()).filter(|n| !n.trim().is_empty()),
            tables: self.tabs.iter().map(|t| t.title.clone()).collect(),
            active_table: self.tabs.get(self.active_tab).map(|t| t.title.clone()),
            dashboard_pages: self.project.dashboard.as_ref().map(|d| d.pages.iter().map(|p| p.title.clone()).collect()).unwrap_or_default(),
            report_title: self.shell6.report_title_or(&format!("{} Executive Report", micro_parquet::edition::APP_NAME)).to_string(),
            charts: self.project.extended_charts.len() + self.chart_tabs.len(),
            pivots: (0..self.tabs.len()).filter(|&i| self.tab_is_pivot(i)).count(),
            recent: self
                .settings
                .recent_projects
                .iter()
                .map(|p| (micro_parquet::project::project_name(std::path::Path::new(p)), p.clone()))
                .collect(),
        }
    }

    pub(crate) fn render_home_live(&mut self, ui: &mut egui::Ui) {
        let home = self.home_overview();
        let action = crate::ui::shell6::render_home_panel(ui, &mut self.shell6, &home);
        let Some(act) = action else { return };
        use crate::ui::shell6::HomeAction;
        match act {
            HomeAction::OpenFile => self.initiate_file_open(false),
            HomeAction::OpenPdf => self.open_pdf_wizard(),
            HomeAction::OpenExcel => {
                #[cfg(not(test))]
                if let Some(p) = rfd::FileDialog::new().add_filter("Excel Workbook", &["xlsx"]).pick_file() {
                    self.initiate_xlsx_open(p);
                }
            }
            HomeAction::OpenJson => {
                #[cfg(not(test))]
                if let Some(p) = rfd::FileDialog::new().add_filter("JSON / NDJSON", &["json", "ndjson", "jsonl"]).pick_file() {
                    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                    let res = if ext == "ndjson" || ext == "jsonl" {
                        micro_parquet::connectors::read_ndjson_file(&p)
                    } else {
                        micro_parquet::connectors::read_json_file(&p)
                    };
                    match res {
                        Ok(tbl) => {
                            let label = p.file_stem().and_then(|s| s.to_str()).unwrap_or("json_data").to_string();
                            let warnings = tbl.warnings;
                            if let Err(e) = self.open_in_memory_df_with_source(&label, tbl.df, Some(p), None) {
                                self.status_message = e;
                            } else {
                                let msg = format!("Loaded JSON '{label}'.");
                                self.shell6.connector_status = Some(msg.clone());
                                self.status_message = msg;
                                if !warnings.is_empty() {
                                    self.import_warnings_modal = Some(ImportWarningsModal {
                                        source_label: label,
                                        warnings,
                                    });
                                }
                            }
                        }
                        Err(e) => self.status_message = format!("JSON import failed: {e}"),
                    }
                }
            }
            HomeAction::OpenHtml => {
                #[cfg(not(test))]
                if let Some(p) = rfd::FileDialog::new().add_filter("HTML Document", &["html", "htm"]).pick_file() {
                    match std::fs::read_to_string(&p)
                        .map_err(|e| anyhow::anyhow!(e))
                        .and_then(|html| micro_parquet::connectors::read_html_tables(&html))
                    {
                        Ok(mut tables) if !tables.is_empty() => {
                            let tbl = tables.remove(0);
                            let label = p.file_stem().and_then(|s| s.to_str()).unwrap_or("html_table").to_string();
                            let warnings = tbl.warnings;
                            if let Err(e) = self.open_in_memory_df_with_source(&label, tbl.df, Some(p.clone()), None) {
                                self.status_message = e;
                            } else {
                                let msg = format!("Loaded HTML table from {}.", p.display());
                                self.shell6.connector_status = Some(msg.clone());
                                self.status_message = msg;
                                if !warnings.is_empty() {
                                    self.import_warnings_modal = Some(ImportWarningsModal {
                                        source_label: label,
                                        warnings,
                                    });
                                }
                            }
                        }
                        Ok(_) => self.status_message = "No HTML <table> found in file.".to_string(),
                        Err(e) => self.status_message = format!("HTML import failed: {e}"),
                    }
                }
            }
            HomeAction::PasteClipboard => {
                self.clipboard_paste_modal.open = true;
                self.clipboard_paste_modal.error = None;
            }
            HomeAction::AppendFolder => {
                #[cfg(not(test))]
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    match micro_parquet::connectors::append_folder_tables(&dir) {
                        Ok(rep) => {
                            let label = dir.file_name().and_then(|s| s.to_str()).unwrap_or("folder_append").to_string();
                            if let Err(e) = self.open_in_memory_df(&label, rep.df) {
                                self.status_message = e;
                            } else {
                                let msg = format!("Appended {} file(s) from {}.", rep.files_loaded.len(), dir.display());
                                self.shell6.connector_status = Some(msg.clone());
                                self.status_message = msg;
                            }
                        }
                        Err(e) => self.status_message = format!("Folder append failed: {e}"),
                    }
                }
            }
            HomeAction::LoadSample { dataset, auto_explore } => {
                let df = dataset.build();
                let title = dataset.label().to_string();
                match self.open_in_memory_df_with_source(&title, df, None, None) {
                    Ok(tab_id) => {
                        let msg = format!("Loaded offline sample '{}'.", title);
                        self.shell6.connector_status = Some(msg.clone());
                        self.status_message = msg;
                        if auto_explore {
                            // R2: explored from the tab's own table on the worker, like any opened file, once the tab is open
                            self.pending_explore.insert(tab_id);
                            self.activate_panel6(micro_parquet::shell6::Panel6::DashboardStudio);
                        }
                    }
                    Err(e) => self.status_message = e,
                }
            }
            HomeAction::ExploreActive => {
                if !self.tabs.is_empty() {
                    self.explore_tab(self.active_tab);
                    self.activate_panel6(micro_parquet::shell6::Panel6::DashboardStudio);
                }
            }
            HomeAction::GoPanel(p) => self.activate_panel6(p),
            HomeAction::OpenDashboardPage(i) => {
                self.dashboard_ui.page = i;
                self.activate_panel6(micro_parquet::shell6::Panel6::DashboardStudio);
            }
            HomeAction::OpenRecent(path) => self.project_request(crate::ui::project::AfterPrompt::OpenPath(PathBuf::from(path))),
        }
    }

    /// R10: works out a formula measure on the open table's whole data, with each part ("How is this worked out?"). `draft`: the
    /// editor's formula and settings (Test live); `None`: the saved measure `name`.
    pub(crate) fn submit_formula_live_job(&mut self, name: String, draft: Option<(String, micro_parquet::measures::MeasureMeta)>) {
        let (at, note) = self.measure_tab_for(&name, draft.as_ref().map(|d| d.0.as_str()));
        let Some(tab) = self.tabs.get(at) else {
            self.shell6.formula_testing = false;
            self.shell6.measure_explain = Some(Err("Open a table first: a formula measure is worked out on the open table.".to_string()));
            return;
        };
        self.shell6.formula_testing = true;
        let (engine, _) = self.project.model.formula_engine();
        let req = micro_parquet::tab_jobs::FormulaLiveRequest {
            tab_id: tab.id,
            tab_key: self.project.keys.get(&tab.id).cloned().unwrap_or_default(),
            source: tab.source.clone(),
            steps: tab.steps[..tab.exec_steps.min(tab.steps.len())].to_vec(),
            temp_dir: self.paths.temp_dir.clone(),
            engine,
            name,
            draft,
            note,
            metas: self.project.model.formula_metas(),
        };
        self.jobs.submit(
            micro_parquet::jobs::JobKey::tab(micro_parquet::jobs::JobKind::FormulaLive, tab.id),
            format!("Work out the measure on {}", tab.title),
            true,
            move |ctx| {
                micro_parquet::tab_jobs::compute_formula_live_full(req, ctx)
                    .map(|r| micro_parquet::tab_jobs::JobOutput::FormulaLive(Box::new(r)))
            },
        );
    }

    /// R11: the tab a formula measure is worked out on: the open tab, unless the formula reads a linked table the open tab is not
    /// linked to (the lookup tab itself is open, for example) and exactly one open tab is: then that tab, with a note saying so.
    pub(crate) fn measure_tab_for(&self, name: &str, draft: Option<&str>) -> (usize, Option<String>) {
        let active = self.active_tab;
        let (engine, _) = self.project.model.formula_engine();
        let expr = match draft {
            Some(f) => micro_parquet::formula_measures::parse_formula(f).ok(),
            None => engine.measures.get(name).cloned(),
        };
        let Some(expr) = expr else { return (active, None) };
        let titles: Vec<String> = micro_parquet::formula_measures::referenced_columns(&engine, &expr)
            .iter()
            .filter_map(|c| c.split_once(" \u{b7} ").map(|(t, _)| t.trim().to_string()))
            .fold(Vec::new(), |mut v, t| {
                if !v.iter().any(|x: &String| x.eq_ignore_ascii_case(&t)) {
                    v.push(t);
                }
                v
            });
        if titles.is_empty() || !self.project.active {
            return (active, None);
        }
        let links = self.project.model.all_links();
        let covers = |key: &str| titles.iter().all(|t| links.iter().any(|l| l.data_tab == key && self.model_tab_title(&l.lookup_tab).trim_end_matches(" (not open)").trim().eq_ignore_ascii_case(t)));
        let open_key = self.tabs.get(active).and_then(|t| self.project.keys.get(&t.id)).cloned().unwrap_or_default();
        if covers(&open_key) {
            return (active, None);
        }
        let mut keys: Vec<String> = links.iter().map(|l| l.data_tab.clone()).filter(|k| covers(k)).collect();
        keys.dedup();
        keys.sort();
        keys.dedup();
        let found: Vec<usize> = keys.iter().filter_map(|k| self.model_tab_id(k)).filter_map(|id| self.tabs.iter().position(|t| t.id == id)).collect();
        match found.as_slice() {
            [i] => {
                let open = self.tabs.get(active).map(|t| t.title.clone()).unwrap_or_default();
                let used = self.tabs[*i].title.clone();
                (*i, Some(format!("Worked out on '{}', the table linked to {}; the open table '{}' is not linked to it.", used, titles.iter().map(|t| format!("'{t}'")).collect::<Vec<_>>().join(" and "), open)))
            }
            _ => (active, None),
        }
    }

    /// R10: the measures as they are, for an undo step.
    fn measures_snapshot(&self) -> (Vec<micro_parquet::model::SavedFormulaMeasure>, std::collections::BTreeMap<String, micro_parquet::measures::MeasureMeta>) {
        (self.project.model.formula_measures.clone(), self.project.model.measure_meta.clone())
    }

    /// R10: one undo step for a change to the measures (`before`: as they were).
    fn push_measures_undo(&mut self, label: String, before: (Vec<micro_parquet::model::SavedFormulaMeasure>, std::collections::BTreeMap<String, micro_parquet::measures::MeasureMeta>)) {
        let mut snap = self.shell6.capture_undo_snapshot();
        snap.measures = Some(before);
        self.shell6.undo_stack.push(label, snap);
    }

    /// R10: applies an edit of the Measures panel to the project's model. Returns the message for the editor, or the refusal.
    pub(crate) fn apply_measures_action(&mut self, action: crate::ui::shell6::MeasuresAction) -> Result<String, String> {
        use crate::ui::shell6::MeasuresAction;
        let mutating = !matches!(action, MeasuresAction::TestLive { .. } | MeasuresAction::Explain(_));
        if mutating && self.shell6.mode.is_read_only() {
            return Err("Viewer mode is read-only. Switch to Author mode to edit.".to_string());
        }
        match action {
            MeasuresAction::TestLive { name, formula, meta } => {
                micro_parquet::formula_measures::parse_formula(&formula).map_err(|e| format!("Syntax error: {e}"))?;
                self.submit_formula_live_job(name, Some((formula, meta)));
                Ok(String::new())
            }
            MeasuresAction::Explain(name) => {
                self.submit_formula_live_job(name, None);
                Ok(String::new())
            }
            MeasuresAction::SaveFormula { original, name, formula, meta } => {
                let name = name.trim().to_string();
                let others: Vec<String> = self.project.model.all_measure_names().into_iter().filter(|n| Some(n) != original.as_ref()).collect();
                if let Some(why) = micro_parquet::measures::formula_name_refusal(&name, &others) {
                    return Err(why);
                }
                let ast = micro_parquet::formula_measures::parse_formula(&formula).map_err(|e| format!("Syntax error: {e}"))?;
                // a formula may use other formula measures, never itself (directly or through them)
                let (mut engine, _) = self.project.model.formula_engine();
                if let Some(o) = &original {
                    engine.measures.remove(o);
                }
                engine.measures.insert(name.clone(), ast.clone());
                let uses = micro_parquet::formula_measures::referenced_measures(&engine, &ast);
                if uses.contains(&name) {
                    return Err(format!("[{}] uses itself (through {}). A measure can't be worked out from itself.", name, uses.iter().filter(|u| **u != name).map(|u| format!("[{u}]")).collect::<Vec<_>>().join(", ")));
                }
                if let Some(missing) = uses.iter().find(|u| !engine.measures.contains_key(*u)) {
                    let model = self.project.model.measures.iter().any(|m| m.name() == missing);
                    return Err(if model {
                        format!("[{}] is a column, ratio or plan measure, which a formula can't use yet. Use the columns it reads instead.", missing)
                    } else {
                        format!("There is no measure called [{}].", missing)
                    });
                }
                let before = self.measures_snapshot();
                let rec = micro_parquet::model::SavedFormulaMeasure { name: name.clone(), formula: formula.trim().to_string(), meta };
                let model = &mut self.project.model;
                match original.as_ref().and_then(|o| model.formula_measures.iter().position(|f| f.name == *o)) {
                    Some(i) => {
                        let old = model.formula_measures[i].name.clone();
                        model.formula_measures[i] = rec;
                        if old != name {
                            micro_parquet::formula_measures::rename_in_formulas(&mut model.formula_measures, &old, &name);
                            // R11: the KPI cards and pivots that show it follow the new name
                            let follow = |v: &mut micro_parquet::models::PivotValue| {
                                if v.agg == micro_parquet::models::PivotAgg::Formula && v.field == old {
                                    v.field = name.clone();
                                }
                            };
                            if let Some(d) = self.project.dashboard.as_mut() {
                                for it in d.pages.iter_mut().flat_map(|p| p.items.iter_mut()) {
                                    if let micro_parquet::dashboard::DashItemKind::Kpi(k) = &mut it.kind {
                                        if let micro_parquet::kpi::KpiSource::Value { value, .. } = &mut k.source {
                                            follow(value);
                                        }
                                    }
                                }
                            }
                            let mut changed_tabs = Vec::new();
                            for (ti, t) in self.tabs.iter_mut().enumerate() {
                                for st in t.steps.iter_mut() {
                                    if !matches!(st, micro_parquet::models::TransformStep::PivotTable { .. }) {
                                        continue;
                                    }
                                    let Some(mut p) = st.as_pivot_spec() else { continue };
                                    if p.values.iter().any(|v| v.agg == micro_parquet::models::PivotAgg::Formula && v.field == old) {
                                        p.values.iter_mut().for_each(follow);
                                        *st = micro_parquet::models::TransformStep::from_pivot_spec(p);
                                        changed_tabs.push(ti);
                                    }
                                }
                            }
                            for ti in changed_tabs {
                                self.refresh_tab_at(ti, false, None);
                            }
                        }
                    }
                    None => model.formula_measures.push(rec),
                }
                self.push_measures_undo(format!("Save measure [{name}]"), before);
                self.shell6.measure_selected = Some(name.clone());
                self.shell6.report_live_sig.clear();
                self.project.dirty = true;
                Ok(format!("Saved [{name}] with the project."))
            }
            MeasuresAction::SaveMeta { name, meta } => {
                if !self.project.model.measures.iter().any(|m| m.name() == name) {
                    return Err(format!("The measure '{}' is not in the model any more.", name));
                }
                let before = self.measures_snapshot();
                let keep = micro_parquet::measures::MeasureMeta { kind: Default::default(), date_column: None, ..meta };
                if keep == micro_parquet::measures::MeasureMeta::default() {
                    self.project.model.measure_meta.remove(&name);
                } else {
                    self.project.model.measure_meta.insert(name.clone(), keep);
                }
                self.push_measures_undo(format!("Folder and target of [{name}]"), before);
                self.project.dirty = true;
                Ok(format!("Saved the folder and target of [{name}]."))
            }
            MeasuresAction::DeleteFormula(name) => {
                let users: Vec<String> = {
                    let (engine, _) = self.project.model.formula_engine();
                    engine.measures.iter().filter(|(n, e)| **n != name && micro_parquet::formula_measures::referenced_measures(&engine, e).contains(&name)).map(|(n, _)| format!("[{n}]")).collect()
                };
                // R11: and the pivots and KPI cards that show it
                let mut users = users;
                let shows = |v: &micro_parquet::models::PivotValue| v.agg == micro_parquet::models::PivotAgg::Formula && v.field == name;
                for t in &self.tabs {
                    if t.steps.iter().any(|st| st.as_pivot_spec().is_some_and(|p| p.values.iter().any(shows))) {
                        users.push(format!("the pivot in '{}'", t.title));
                    }
                }
                if let Some(d) = &self.project.dashboard {
                    for p in &d.pages {
                        for it in &p.items {
                            if let micro_parquet::dashboard::DashItemKind::Kpi(k) = &it.kind {
                                if matches!(&k.source, micro_parquet::kpi::KpiSource::Value { value, .. } if shows(value)) {
                                    users.push(format!("the KPI card '{}' on '{}'", k.title, p.title));
                                }
                            }
                        }
                    }
                }
                if !users.is_empty() {
                    return Err(format!("[{}] is used by {}. Change those first.", name, users.join(", ")));
                }
                let before = self.measures_snapshot();
                self.project.model.formula_measures.retain(|f| f.name != name);
                self.push_measures_undo(format!("Delete measure [{name}]"), before);
                self.shell6.load_measure_draft(None);
                self.shell6.report_live_sig.clear();
                self.project.dirty = true;
                Ok(format!("Deleted [{name}]."))
            }
            MeasuresAction::EditModelMeasure => {
                self.open_model_flow(Some(micro_parquet::workspace::ModelStep::Measures));
                Ok(String::new())
            }
            MeasuresAction::SendToKpi(name) => self.send_measure_to_kpi(&name),
            MeasuresAction::SendToReport(name) => {
                let Some(rec) = self.project.model.formula_measures.iter().find(|f| f.name == name).cloned() else {
                    return Err(format!("[{}] is not a formula measure of this project.", name));
                };
                let pre = self.shell6.capture_undo_snapshot();
                let snippet = micro_parquet::formula_measures::report_snippet(&name, &rec.meta);
                let sel = self.shell6.report_selected.clone();
                let id = self.shell6.report.append_text(&snippet, sel.as_deref());
                if !self.shell6.settle_report_edit(pre, false) {
                    return Err(self.shell6.report_status.clone().unwrap_or_default());
                }
                self.shell6.report_selected = Some(id);
                self.shell6.report_live_sig.clear();
                Ok(format!("Added [{name}] to the report's text. Report studio shows its value{}.", if rec.meta.target_band.is_some() { " and its target band" } else { "" }))
            }
        }
    }

    /// R11: "Send to ▸ Dashboard KPI card": a new whole-table card of the formula measure `name` over the open table, with the
    /// measure's target band as the card's target, on the dashboard's open page (one undo step).
    pub(crate) fn send_measure_to_kpi(&mut self, name: &str) -> Result<String, String> {
        use micro_parquet::dashboard::{DashItemKind, DashPage};
        let Some(rec) = self.project.model.formula_measures.iter().find(|f| f.name == name).cloned() else {
            return Err(format!("[{}] is not a formula measure of this project.", name));
        };
        // R11: the open table, or the one table linked to the lookups the formula reads
        let Some(tab_id) = self.tabs.get(self.measure_tab_for(name, None).0).map(|t| t.id) else {
            return Err("Open a table first: the card works the measure out on it.".to_string());
        };
        let key = self.model_ensure_key(tab_id);
        let spec = micro_parquet::formula_measures::kpi_card_for(name, &key, &rec.meta).map_err(|e| format!("{e:#}"))?;
        self.project.active = true;
        let before = self.project.dashboard.clone().unwrap_or_default();
        let mut dash = before.clone();
        if dash.pages.is_empty() {
            dash.pages.push(DashPage { id: "p1".into(), title: "Page 1".into(), ..Default::default() });
        }
        let pi = self.dashboard_ui.page.min(dash.pages.len() - 1);
        self.dashboard_ui.notice.clear();
        self.dash_add_item(&mut dash, pi, DashItemKind::Kpi(spec));
        if self.dashboard_ui.selected.is_none() {
            return Err(self.dashboard_ui.notice.clone());
        }
        let page = dash.pages[pi].title.clone();
        if !self.settle_dashboard_edit(before, dash, false) {
            return Err(self.dashboard_ui.notice.clone());
        }
        self.project.dirty = true;
        Ok(format!("Put [{name}] on a KPI card on the dashboard page '{page}'{}.", if rec.meta.target_band.is_some() { ", with its target band" } else { "" }))
    }

    pub(crate) fn render_measures_live(&mut self, ui: &mut egui::Ui) {
        let list = self.project.model.measure_list();
        let has_active_table = self.tabs.get(self.active_tab).is_some();
        let date_columns: Vec<String> = self.tabs.get(self.active_tab).map(crate::ui::visuals_shelf::date_columns).unwrap_or_default();
        let view = crate::ui::shell6::MeasuresView { list: &list, has_active_table, date_columns: &date_columns, can_make_model_measures: self.project.active };
        let action = crate::ui::shell6::render_measures_panel_with_df(ui, &mut self.shell6, &view);
        if let Some(a) = action {
            match self.apply_measures_action(a) {
                Ok(msg) if msg.is_empty() => {}
                Ok(msg) => self.shell6.formula_preview = Some(msg),
                Err(why) => {
                    self.shell6.formula_testing = false;
                    self.shell6.formula_preview = Some(format!("Error: {why}"));
                }
            }
        }
    }

    /// R14: the chart with the project key of the open table and the columns the preview drew (read from the full table), so the
    /// chart reads the same numbers wherever it goes (dashboard, report). Fails with the reason when the table is not ready.
    pub(crate) fn pin_extended_chart(&mut self, mut chart: micro_parquet::project::SavedExtendedChart, pairs: Option<&Result<micro_parquet::charts::extended::ExtractedPairs, String>>) -> Result<micro_parquet::project::SavedExtendedChart, String> {
        let tab_id = self.tabs.get(self.active_tab).map(|t| t.id);
        match (tab_id, pairs) {
            (Some(id), Some(Ok(p))) => {
                chart.tab = self.model_ensure_key(id);
                chart.cat_col = p.cat_col.clone();
                chart.val_col = p.val_col.clone();
                chart.val2_col = p.val2_col.clone();
                Ok(chart)
            }
            (_, Some(Err(e))) => Err(e.clone()),
            _ => Err("The table is still loading. Try again in a moment.".to_string()),
        }
    }

    pub(crate) fn upsert_extended_chart(&mut self, chart: micro_parquet::project::SavedExtendedChart) {
        if let Some(existing) = self.project.extended_charts.iter_mut().find(|c| c.id == chart.id || c.title == chart.title) {
            *existing = chart;
        } else {
            self.project.extended_charts.push(chart);
        }
        self.project.dirty = true;
    }

    /// R3: "Add to dashboard" puts the chart itself on the dashboard's current page, in the next free place, with an id no other item
    /// has. The chart keeps the data tab it reads (`chart.tab`) and its columns, so the tile is worked out from the whole table, after
    /// the tab's steps and the page's filters. A form that would need numbers the table does not hold is refused, with the reason.
    pub(crate) fn add_extended_chart_to_dashboard(&mut self, chart: micro_parquet::project::SavedExtendedChart) -> Result<String, String> {
        use micro_parquet::charts::extended::{dashboard_form_check, uses_second_value};
        if self.shell6.mode.is_read_only() {
            return Err("Viewer mode is read-only. Switch to Author mode to change the dashboard.".to_string());
        }
        dashboard_form_check(&chart.kind)?;
        if chart.tab.is_empty() {
            return Err("Open the table the chart reads first.".to_string());
        }
        if chart.cat_col.is_empty() || chart.val_col.is_empty() || (uses_second_value(&chart.kind) && chart.val2_col.is_empty()) {
            return Err(format!("Pick the columns of the {} chart first.", chart.kind));
        }
        self.project.active = true;
        if let Some(prev) = self.project.dashboard.clone() {
            self.shell6.push_dashboard_undo("Add tile", &prev);
        }
        let mut dash = self.project.dashboard.take().unwrap_or_default();
        if dash.pages.is_empty() {
            dash.pages.push(micro_parquet::dashboard::DashPage { id: "page_1".into(), title: "Overview".into(), ..Default::default() });
        }
        let pi = self.dashboard_ui.page.min(dash.pages.len() - 1);
        let before = dash.pages[pi].items.len();
        self.dash_add_item(&mut dash, pi, micro_parquet::dashboard::DashItemKind::Extended(chart.clone()));
        let added = dash.pages[pi].items.len() > before;
        let id = match dash.pages[pi].items.last_mut().filter(|_| added) {
            Some(item) => {
                item.title_override = Some(chart.title.clone());
                Some(item.id.clone())
            }
            None => None,
        };
        self.project.dashboard = Some(dash);
        let Some(id) = id else {
            return Err(std::mem::take(&mut self.dashboard_ui.notice));
        };
        self.upsert_extended_chart(chart);
        self.dashboard_ui.last_tick_fp = None;
        self.project.dirty = true;
        Ok(id)
    }

    /// R12: the tab the report's measures are worked out on: the report's own table, else (automatic) the open one when it is a
    /// data table, else the first data table that has the columns the measures read. Never a pivot, a chart or an unavailable tab.
    /// `None` when none fits: the report then asks for a table to be picked.
    pub(crate) fn report_data_tab_index(&self) -> Option<usize> {
        let key = &self.shell6.report.data_tab;
        if !key.is_empty() {
            return self.tabs.iter().position(|t| self.project.keys.get(&t.id) == Some(key));
        }
        let usable = |i: usize| {
            let t = &self.tabs[i];
            !self.chart_tabs.contains_key(&t.id) && !self.tab_is_pivot(i) && !matches!(t.source, micro_parquet::models::TabSource::Unavailable { .. })
        };
        // the order tried: the open tab first, then the others as they are in the bar
        let order: Vec<usize> = std::iter::once(self.active_tab).chain(0..self.tabs.len()).filter(|&i| i < self.tabs.len() && usable(i)).collect();
        let (engine, _) = self.project.model.formula_engine();
        let mut needed: Vec<String> = Vec::new();
        for f in &self.project.model.formula_measures {
            if let Ok(expr) = micro_parquet::formula_measures::parse_formula(&f.formula) {
                for c in micro_parquet::formula_measures::referenced_columns(&engine, &expr) {
                    if !needed.contains(&c) {
                        needed.push(c);
                    }
                }
            }
        }
        let cols: Vec<Vec<String>> = order.iter().map(|&i| self.tabs[i].available_columns().iter().map(|c| c.to_lowercase()).collect()).collect();
        // a column no open data table has is read through the model's links: it does not count against a table
        needed.retain(|c| cols.iter().any(|t| t.contains(&c.to_lowercase())));
        order.iter().zip(&cols).find(|(_, t)| needed.iter().all(|c| t.contains(&c.to_lowercase()))).map(|(&i, _)| i)
    }

    /// R12: the report's measures (whole table, on the worker) and its tables and charts (by the dashboard's engine path) are
    /// worked out again when what they read changed.
    pub(crate) fn report_tick(&mut self) {
        // no data table has the measures' columns (the open one is a pivot, say): say so, and what to do, instead of a column error
        if self.shell6.report.data_tab.is_empty() && !self.tabs.is_empty() && !self.project.model.formula_measures.is_empty() && self.report_data_tab_index().is_none() {
            let why = "no open data table has the columns this measure reads. Pick the report's table under \"Measures worked out on\".";
            self.shell6.report_errors = self.project.model.formula_measures.iter().map(|f| (f.name.clone(), why.to_string())).collect();
        }
        let as_of_col = self.report_as_of_column().ok();
        if let Some(tab) = self.report_data_tab_index().and_then(|i| self.tabs.get(i)) {
            // R13: also with no measures, for the as-of date the report's header reads from the data
            if !self.project.model.formula_measures.is_empty() || !self.shell6.report.blocks.is_empty() {
                let n = tab.exec_steps.min(tab.steps.len());
                let sig = format!("{}:{}:{}:{:?}:{:?}:{:?}", tab.id, n, tab.total_rows, &tab.steps[..n], self.project.model.formula_measures, as_of_col);
                if self.shell6.report_live_sig != sig && !self.shell6.report_live_loading {
                    self.shell6.report_live_loading = true;
                    self.shell6.report_live_sig = sig.clone();
                    let req = micro_parquet::tab_jobs::ReportMeasuresRequest {
                        tab_id: tab.id,
                        tab_key: self.project.keys.get(&tab.id).cloned().unwrap_or_default(),
                        sig,
                        source: tab.source.clone(),
                        steps: tab.steps[..n].to_vec(),
                        temp_dir: self.paths.temp_dir.clone(),
                        engine: self.project.model.formula_engine().0,
                        metas: self.project.model.formula_metas(),
                        as_of_col: as_of_col.clone(),
                    };
                    self.jobs.submit(
                        micro_parquet::jobs::JobKey::tab(micro_parquet::jobs::JobKind::ReportMeasures, tab.id),
                        format!("Compute report measures on {}", tab.title),
                        true,
                        move |ctx| micro_parquet::tab_jobs::compute_report_measures_full(req, ctx).map(|r| micro_parquet::tab_jobs::JobOutput::ReportMeasures(Box::new(r))),
                    );
                }
            }
        }
        // tables and charts: the same request, job and cache as a dashboard item (id "report_<block>")
        let blocks: Vec<(String, micro_parquet::dashboard::DashItemKind)> = self
            .shell6
            .report
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                micro_parquet::report_studio::DesignBlockKind::Table { tab } if !tab.is_empty() && self.report_data_table_index(tab).is_none() => Some((report_item_id(&b.id), micro_parquet::dashboard::DashItemKind::Pivot(tab.clone()))),
                micro_parquet::report_studio::DesignBlockKind::Chart { tab } if !tab.is_empty() => Some((report_item_id(&b.id), micro_parquet::dashboard::DashItemKind::Chart(tab.clone()))),
                micro_parquet::report_studio::DesignBlockKind::Extended { chart } => Some((report_item_id(&b.id), micro_parquet::dashboard::DashItemKind::Extended(chart.clone()))),
                _ => None,
            })
            .collect();
        // R13: a table block on a data tab prints every row of it, in the column number format
        let data_blocks: Vec<(String, usize)> = self
            .shell6
            .report
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                micro_parquet::report_studio::DesignBlockKind::Table { tab } => self.report_data_table_index(tab).map(|i| (b.id.clone(), i)),
                _ => None,
            })
            .collect();
        for (block_id, i) in data_blocks {
            let Some(tab) = self.tabs.get(i) else { continue };
            let n = tab.exec_steps.min(tab.steps.len());
            let sig = format!("{}:{}:{}:{:?}:{:?}:{:?}:{}", tab.id, n, tab.total_rows, &tab.steps[..n], tab.col_formats, self.num_format, self.global_decimals);
            let view = self.report_tables.entry(block_id.clone()).or_default();
            if view.sig == sig {
                continue;
            }
            view.sig = sig.clone();
            view.pending = true;
            view.table = None;
            let req = micro_parquet::tab_jobs::ReportTableRequest {
                block_id: block_id.clone(),
                sig,
                title: tab.title.clone(),
                source: tab.source.clone(),
                steps: tab.steps[..n].to_vec(),
                temp_dir: self.paths.temp_dir.clone(),
                col_formats: tab.col_formats.clone(),
                num_format: self.num_format,
                decimals: self.global_decimals,
            };
            let scope = crate::ui::dashboard::scope_of(&format!("report_table_{block_id}"));
            self.jobs.submit(micro_parquet::jobs::JobKey::tab(micro_parquet::jobs::JobKind::ReportTable, scope), format!("Reading every row of {} for the report", tab.title), false, move |ctx| {
                micro_parquet::tab_jobs::report_table_job(req, ctx).map(|r| micro_parquet::tab_jobs::JobOutput::ReportTable(Box::new(r)))
            });
        }
        for (id, kind) in blocks {
            let item = micro_parquet::dashboard::DashItem { id: id.clone(), kind, ..Default::default() };
            let res = match self.dash_resolve(&item) {
                Ok(r) => r,
                Err(e) => {
                    let v = self.dashboard_ui.items.entry(id).or_default();
                    v.error = Some(e);
                    v.data = None;
                    v.sig.clear();
                    v.pending = None;
                    continue;
                }
            };
            let sig = self.dash_item_sig(&res, &[], &[]);
            let view = self.dashboard_ui.items.entry(id.clone()).or_default().clone();
            if view.sig == sig || view.pending.as_deref() == Some(sig.as_str()) {
                continue;
            }
            if let Some(v) = self.dashboard_ui.items.get_mut(&id) {
                v.pending = Some(sig.clone());
                v.error = None;
                v.scale = res.scale.clone();
            }
            let req = micro_parquet::dashboard::ItemRequest { item_id: id.clone(), source: res.source, picks: Vec::new(), drill: Vec::new(), temp_dir: self.paths.temp_dir.clone() };
            let scope = crate::ui::dashboard::scope_of(&id);
            self.dashboard_ui.scopes.insert(scope, id.clone());
            self.jobs.submit(micro_parquet::jobs::JobKey::tab(micro_parquet::jobs::JobKind::DashItem, scope), "Calculating the report's table or chart", false, move |ctx| micro_parquet::tab_jobs::dash_item_job(req, sig, ctx));
        }
    }

    /// R12: what the designer offers: the measures, and the pivot, chart and data tabs of the project.
    pub(crate) fn report_ctx(&mut self) -> crate::ui::shell6::ReportCtx {
        let active_info = self.report_data_tab_index().and_then(|i| self.tabs.get(i)).map(|t| (t.title.clone(), t.total_rows, t.cached_slice.width()));
        let measures = self.project.model.formula_measures.iter().map(|f| f.name.clone()).collect();
        let (mut pivot_tabs, mut chart_tabs, mut data_tabs) = (Vec::new(), Vec::new(), Vec::new());
        for (key, title, chart) in self.dash_source_choices() {
            if chart { chart_tabs.push((key, title)) } else { pivot_tabs.push((key, title)) }
        }
        let ids: Vec<(u64, String)> = (0..self.tabs.len())
            .filter(|&i| !self.chart_tabs.contains_key(&self.tabs[i].id) && !self.tab_is_pivot(i) && !matches!(self.tabs[i].source, micro_parquet::models::TabSource::Unavailable { .. }))
            .map(|i| (self.tabs[i].id, self.tabs[i].title.clone()))
            .collect();
        for (id, title) in ids {
            data_tabs.push((self.model_ensure_key(id), title));
        }
        let as_of = self.report_as_of_text();
        crate::ui::shell6::ReportCtx { active_info, measures, pivot_tabs, chart_tabs, data_tabs, as_of }
    }

    /// R13: "Pick logo…" in the report's header settings: the picture goes in the project (made small, as a dashboard picture).
    fn report_pick_logo(&mut self) {
        if !std::mem::take(&mut self.shell6.report_pick_logo) || self.shell6.mode.is_read_only() {
            return;
        }
        #[cfg(not(test))]
        let picked = rfd::FileDialog::new().add_filter("Picture", &["png", "jpg", "jpeg"]).pick_file();
        #[cfg(test)]
        let picked: Option<std::path::PathBuf> = None;
        if let Some(path) = picked {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Logo".into());
            match std::fs::read(&path).map_err(|e| anyhow::anyhow!("The logo {} could not be read: {}. Check the file and try again.", path.display(), e)).and_then(|b| micro_parquet::dashboard::ImageSpec::from_bytes(&name, &b)) {
                Ok(spec) => self.set_report_logo(Some(spec)),
                Err(e) => self.shell6.report_status = Some(format!("{e:#}")),
            }
        }
    }

    /// R13: puts a logo in the report's header (or takes it out): one undo step.
    pub(crate) fn set_report_logo(&mut self, logo: Option<micro_parquet::dashboard::ImageSpec>) {
        if self.shell6.mode.is_read_only() || self.shell6.report.logo == logo {
            return;
        }
        self.shell6.push_undo("Report logo");
        self.shell6.report.logo = logo;
    }

    /// R13: the tab a table block shows when it names a data tab (not a pivot, not a chart): it prints every row.
    pub(crate) fn report_data_table_index(&self, key: &str) -> Option<usize> {
        let i = self.tabs.iter().position(|t| self.project.keys.get(&t.id).map(String::as_str) == Some(key))?;
        let t = &self.tabs[i];
        (!self.chart_tabs.contains_key(&t.id) && !self.tab_is_pivot(i) && !matches!(t.source, micro_parquet::models::TabSource::Unavailable { .. })).then_some(i)
    }

    /// R13: the snapshot date column of the report's table (picked on the Visuals shelves, else named "Process Date",
    /// "As of"…, else the only date column), or why there is none.
    pub(crate) fn report_as_of_column(&self) -> Result<String, String> {
        let Some(tab) = self.report_data_tab_index().and_then(|i| self.tabs.get(i)) else {
            return Err("no table is open".to_string());
        };
        let dates = crate::ui::visuals_shelf::date_columns(tab);
        if dates.is_empty() {
            return Err(format!("'{}' has no date column", tab.title));
        }
        crate::ui::visuals_shelf::snapshot_column(&dates, self.shell6.shelf_date_cols.get(&tab.id))
            .ok_or_else(|| format!("'{}' has several date columns ({}) and none is named as the date the balances are on (such as Process Date); pick it on the Visuals shelves", tab.title, dates.join(", ")))
    }

    /// R13: the report's as-of date ("31 Oct 2026"): the model's as-of date in a project with a calendar, else the last date of
    /// the report table's snapshot column, worked out over every row. Else why there is none.
    pub(crate) fn report_as_of_text(&self) -> Result<String, String> {
        if let Some((d, _)) = self.model_as_of() {
            return Ok(micro_parquet::model_calendar::long_date(d));
        }
        self.report_as_of_column()?;
        match &self.shell6.report_as_of {
            Some(Ok(d)) => Ok(micro_parquet::model_calendar::long_date(*d)),
            Some(Err(e)) => Err(e.clone()),
            None => Err("being worked out".to_string()),
        }
    }

    pub(crate) fn render_report_studio_live(&mut self, ui: &mut egui::Ui) {
        self.report_tick();
        let rc = self.report_ctx();
        let fallback = format!("{} Executive Report", micro_parquet::edition::APP_NAME);
        let data_ids: std::collections::HashSet<String> = self
            .shell6
            .report
            .blocks
            .iter()
            .filter(|b| matches!(&b.kind, micro_parquet::report_studio::DesignBlockKind::Table { tab } if self.report_data_table_index(tab).is_some()))
            .map(|b| b.id.clone())
            .collect();
        self.report_pick_logo();
        let items = &self.dashboard_ui.items;
        let tables = &self.report_tables;
        let action = crate::ui::shell6::render_report_studio_panel_live(ui, &mut self.shell6, &fallback, &rc, &mut |ui, block, w| {
            if data_ids.contains(&block.id) {
                draw_report_data_table(ui, tables.get(&block.id), block, w)
            } else {
                draw_report_data(ui, items, block, w)
            }
        });
        if action == Some(crate::ui::shell6::ReportStudioAction::ExportPdf) {
            #[cfg(not(test))]
            if let Some(dest) = rfd::FileDialog::new().add_filter("PDF Document", &["pdf"]).set_file_name("report.pdf").save_file() {
                let msg = match self.export_report_design(&dest) {
                    Ok(m) => m,
                    Err(e) => format!("PDF export failed: {e:#}"),
                };
                self.shell6.report_status = Some(msg.clone());
                self.status_message = msg;
            }
        }
    }

    /// R12/R13: the report as a PDF. Every number comes from the engine: tokens from the measures worked out on the whole table,
    /// pivot tables and charts from the dashboard's engine path (as the screen shows them), data tables from every row of the
    /// data tab in the column number format. Anything still being worked out stops the export.
    pub(crate) fn export_report_design(&mut self, dest: &std::path::Path) -> anyhow::Result<String> {
        let (doc, live, as_of) = self.report_document()?;
        let rep = micro_parquet::report_studio::export_report_pdf(&doc, &live, dest)?;
        let mut msg = format!("Exported {} page(s) to {}", rep.page_count, dest.display());
        if !rep.chart_problems.is_empty() {
            msg.push_str(&format!(". Charts not drawn: {}", rep.chart_problems.join("; ")));
        }
        if !rep.missing_live_keys.is_empty() {
            msg.push_str(&format!(". Not worked out: {}", rep.missing_live_keys.join(", ")));
        }
        if let (Err(why), false) = (&as_of, self.shell6.report.hide_as_of) {
            msg.push_str(&format!(". No as-of date in the header: {why}"));
        }
        Ok(msg)
    }

    /// R13: the report's paper document (every number from the engine), the token values, and the as-of date (or why none).
    #[allow(clippy::type_complexity)]
    pub(crate) fn report_document(&mut self) -> anyhow::Result<(micro_parquet::report_studio::ReportDocument, std::collections::HashMap<String, String>, Result<String, String>)> {
        use micro_parquet::dashboard::ItemData;
        use micro_parquet::report_studio::{DesignBlockKind, ReportBlock};
        let rc = self.report_ctx();
        if self.shell6.report_live_loading {
            anyhow::bail!("The report's measures are still being worked out. Export again in a moment.");
        }
        let live = self.shell6.report_live_with(rc.active_info.as_ref().map(|(_, r, c)| (*r, *c)));
        let fallback = format!("{} Executive Report", micro_parquet::edition::APP_NAME);
        let items = &self.dashboard_ui.items;
        let tables = &self.report_tables;
        let titles: std::collections::HashMap<String, String> = rc.pivot_tabs.iter().chain(rc.chart_tabs.iter()).chain(rc.data_tabs.iter()).cloned().collect();
        let data_keys: Vec<String> = self.shell6.report.blocks.iter().filter_map(|b| match &b.kind {
            DesignBlockKind::Table { tab } if self.report_data_table_index(tab).is_some() => Some(tab.clone()),
            _ => None,
        }).collect();
        let as_of = rc.as_of.clone();
        let doc = self.shell6.report.to_document(&fallback, as_of.as_ref().ok().map(String::as_str), |b| {
            if let DesignBlockKind::Extended { chart } = &b.kind {
                return match items.get(&report_item_id(&b.id)) {
                    Some(v) if v.error.is_some() => anyhow::bail!("'{}' could not be worked out: {}", chart.title, v.error.clone().unwrap_or_default()),
                    Some(v) if v.pending.is_some() => anyhow::bail!("'{}' is still being worked out. Export again in a moment.", chart.title),
                    Some(crate::ui::dashboard::ItemView { data: Some(ItemData::Extended(e)), .. }) => Ok(ReportBlock::Extended { data: e.clone(), title: chart.title.clone() }),
                    Some(crate::ui::dashboard::ItemView { data: Some(ItemData::Problem(p)), .. }) => anyhow::bail!("'{}' can't be shown: {}", chart.title, p),
                    _ => anyhow::bail!("'{}' is still being worked out. Export again in a moment.", chart.title),
                };
            }
            let (tab, chart) = match &b.kind {
                DesignBlockKind::Table { tab } => (tab, false),
                DesignBlockKind::Chart { tab } => (tab, true),
                _ => anyhow::bail!("This block has no table or chart."),
            };
            let title = titles.get(tab).cloned().unwrap_or_else(|| tab.to_string());
            if !chart && data_keys.contains(tab) {
                return match tables.get(&b.id).and_then(|v| v.table.as_ref()) {
                    Some(Ok(t)) => Ok(ReportBlock::FlowTable { title, headers: t.headers.clone(), rows: t.rows.clone(), right: t.right.clone(), label_cols: 1, note: None }),
                    Some(Err(e)) => anyhow::bail!("The table '{}' can't be printed: {}", title, e),
                    None => anyhow::bail!("The table '{}' is still being read. Export again in a moment.", title),
                };
            }
            let view = items.get(&report_item_id(&b.id));
            match view {
                Some(v) if v.error.is_some() => anyhow::bail!("'{}' could not be worked out: {}", title, v.error.clone().unwrap_or_default()),
                Some(v) if v.pending.is_some() => anyhow::bail!("'{}' is still being worked out. Export again in a moment.", title),
                Some(crate::ui::dashboard::ItemView { data: Some(ItemData::Table(t)), .. }) if !chart => {
                    let (h, r) = crate::app::MicroParquetApp::dash_table_rows(t, Default::default());
                    let right = (0..h.len()).map(|c| c >= t.label_columns).collect();
                    let note = Some(t.notes.join(" ")).filter(|n| !n.trim().is_empty());
                    Ok(ReportBlock::FlowTable { title, headers: h, rows: r, right, label_cols: t.label_columns, note })
                }
                Some(v @ crate::ui::dashboard::ItemView { data: Some(ItemData::Chart(c)), .. }) if chart => {
                    let (divisor, decimals, unit) = v.scale.clone().unwrap_or((1.0, 2, String::new()));
                    Ok(ReportBlock::Chart { chart: c.clone(), divisor, decimals, unit })
                }
                Some(crate::ui::dashboard::ItemView { data: Some(ItemData::Problem(p)), .. }) => anyhow::bail!("'{}' can't be shown: {}", title, p),
                Some(crate::ui::dashboard::ItemView { data: Some(_), .. }) => anyhow::bail!("'{}' is not a pivot table or a chart the report can print.", title),
                _ => anyhow::bail!("'{}' is still being worked out. Export again in a moment.", title),
            }
        })?;
        if doc.blocks.is_empty() {
            anyhow::bail!("The report has nothing to print yet. Add a heading, text, KPI strip, table or chart.");
        }
        Ok((doc, live, as_of))
    }
}

/// R13: a Report studio data table: every row of a data tab, worked out on the worker.
#[derive(Clone, Debug, Default)]
pub(crate) struct ReportTableView {
    pub sig: String,
    pub pending: bool,
    pub table: Option<Result<std::sync::Arc<micro_parquet::tab_jobs::ReportTableText>, String>>,
}

/// R12: a report block's id in the dashboard's item cache.
pub(crate) fn report_item_id(block: &str) -> String {
    format!("report_{block}")
}

/// The rows of a data table the designer shows; the PDF prints them all.
const REPORT_PREVIEW_ROWS: usize = 12;

/// R13: a table block on a data tab: its first rows as the PDF prints them (same words, numbers on the right), and how many
/// rows the PDF prints.
fn draw_report_data_table(ui: &mut egui::Ui, view: Option<&ReportTableView>, block: &micro_parquet::report_studio::DesignBlock, w: f32) {
    let light = micro_parquet::design::active_palette(false);
    let muted = crate::ui::theme::rgb(light.text.tertiary);
    let ink = crate::ui::theme::rgb(light.text.primary);
    let bad = crate::ui::theme::rgb(light.status.bad.fg);
    match view.and_then(|v| v.table.as_ref()) {
        None => {
            ui.label(egui::RichText::new("Reading every row\u{2026}").color(muted));
        }
        Some(Err(e)) => {
            ui.add(egui::Label::new(egui::RichText::new(format!("Can't be printed: {e}")).color(bad)).wrap());
        }
        Some(Ok(t)) => {
            egui::ScrollArea::horizontal().id_salt(("report_data_table", block.id.as_str())).max_width(w).show(ui, |ui| {
                egui::Grid::new(("report_data_grid", block.id.as_str())).striped(true).spacing(egui::vec2(12.0, 2.0)).show(ui, |ui| {
                    let cell = |ui: &mut egui::Ui, text: egui::RichText, right: bool| {
                        let layout = if right { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
                        ui.with_layout(layout, |ui| ui.label(text));
                    };
                    for (c, h) in t.headers.iter().enumerate() {
                        cell(ui, crate::ui::theme::semibold(h).color(ink), t.right.get(c).copied().unwrap_or(false));
                    }
                    ui.end_row();
                    for r in t.rows.iter().take(REPORT_PREVIEW_ROWS) {
                        for (c, v) in r.iter().enumerate() {
                            cell(ui, egui::RichText::new(v).color(ink), t.right.get(c).copied().unwrap_or(false));
                        }
                        ui.end_row();
                    }
                });
            });
            let n = t.rows.len();
            let more = if n > REPORT_PREVIEW_ROWS { format!("The first {} of {} rows. The PDF prints all of them, with the header on every page.", REPORT_PREVIEW_ROWS, micro_parquet::models::format_with_commas(n as f64, 0)) } else { format!("{n} rows.") };
            ui.label(egui::RichText::new(more).size(crate::ui::theme::TEXT_LABEL).color(muted));
        }
    }
}

/// Freeform layout: the height (points) the designer gives a chart block, from its Height or "Same height as the line".
fn report_block_chart_h(ui: &egui::Ui, block_id: &str) -> Option<f32> {
    ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::new(("report_chart_h", block_id))))
}

/// R12: a table or chart block of the report, from the numbers the engine worked out (drawn on white paper).
fn draw_report_data(ui: &mut egui::Ui, items: &std::collections::HashMap<String, crate::ui::dashboard::ItemView>, block: &micro_parquet::report_studio::DesignBlock, w: f32) {
    use micro_parquet::dashboard::ItemData;
    let light = micro_parquet::design::active_palette(false);
    let muted = crate::ui::theme::rgb(light.text.tertiary);
    let bad = crate::ui::theme::rgb(light.status.bad.fg);
    let Some(view) = items.get(&report_item_id(&block.id)) else {
        ui.label(egui::RichText::new("Calculating\u{2026}").color(muted));
        return;
    };
    match (&view.data, &view.error) {
        (_, Some(e)) => {
            ui.add(egui::Label::new(egui::RichText::new(format!("Could not be calculated: {e}")).color(bad)).wrap());
        }
        (None, None) => {
            ui.label(egui::RichText::new("Calculating\u{2026}").color(muted));
        }
        (Some(ItemData::Problem(p)), _) => {
            ui.add(egui::Label::new(egui::RichText::new(p.clone()).color(bad)).wrap());
        }
        (Some(ItemData::Table(t)), _) => {
            let mut rects = Vec::new();
            egui::ScrollArea::horizontal().id_salt(("report_table", block.id.as_str())).max_width(w).show(ui, |ui| {
                let _ = crate::app::MicroParquetApp::draw_dash_table(ui, &report_item_id(&block.id), t, Default::default(), &mut rects);
            });
        }
        (Some(ItemData::Chart(data)), _) => {
            let (divisor, decimals, unit) = view.scale.clone().unwrap_or((1.0, 2, String::new()));
            // R13: the whole chart (title, unit, legend, footnote), as the PDF prints it, at the PDF's shape
            let opts = micro_parquet::charts::layout::LayoutOpts { dark: false, divisor, decimals, unit, bare: false, colours: None };
            let h = report_block_chart_h(ui, &block.id).unwrap_or_else(|| (w * 0.55).clamp(180.0, 420.0));
            ui.allocate_ui(egui::vec2(w, h), |ui| {
                let _ = crate::ui::chart_render::show_chart_with(ui, egui::Id::new(("report_chart", block.id.clone())), data, &opts, Some(h), None);
            });
        }
        (Some(ItemData::Extended(e)), _) => {
            // R14: the layout of the dashboard tile, at the PDF's shape
            let h = report_block_chart_h(ui, &block.id).unwrap_or_else(|| (w * 0.55).clamp(180.0, 420.0));
            let rect = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover()).0;
            match micro_parquet::charts::extended::extended_layout(e, &e.chart.title, egui::Rect::from_min_size(egui::Pos2::ZERO, rect.size()), false) {
                Ok(layout) => crate::ui::chart_render::paint_layout(&ui.painter_at(rect), &crate::ui::chart_render::layout_moved(layout, rect.min.to_vec2())),
                Err(m) => {
                    ui.label(egui::RichText::new(m).color(bad));
                }
            }
        }
        (Some(_), _) => {
            ui.label(egui::RichText::new("This block shows pivot tabs and chart tabs only.").color(bad));
        }
    }
}

impl MicroParquetApp {
    /// R20: the Visuals page under the tab strip: the shelves, their chart, the saved visuals, then the tab's own chart or pivot
    /// with at least `VISUALS_MIN_CONTENT_H` (the page scrolls when the window is short).
    fn render_visuals_page(&mut self, ui: &mut egui::Ui, fields: &[micro_parquet::shell6::ShelfField]) {
        let shelf_action = crate::ui::shell6::render_visuals_shelf_bar_interactive(
            ui,
            &mut self.shell6,
            fields,
        );
        match shelf_action {
            Some(crate::ui::shell6::VisualsShelfAction::ApplyToPivot) => self.shelf_apply_to_pivot(),
            Some(crate::ui::shell6::VisualsShelfAction::OpenFilter(f)) => self.shelf_open_filter(&f),
            Some(crate::ui::shell6::VisualsShelfAction::Undo) => self.undo_across_panels(),
            Some(crate::ui::shell6::VisualsShelfAction::Redo) => self.redo_across_panels(),
            None => {}
        }
        self.shelf_filter_popup_ui(&ui.ctx().clone());
        ui.add_space(micro_parquet::design::spacing::XS);
        self.render_shelf_chart(ui);
        ui.add_space(micro_parquet::design::spacing::XS);
        let library_h = if self.shell6.charts_abc.open { 120.0 } else { 220.0 };
        self.render_visuals_library(ui, library_h);
        ui.add_space(micro_parquet::design::spacing::XS);
        if self.shell6.charts_abc.open {
            if let Some(tab) = self.tabs.get(self.active_tab) {
                let c = &self.shell6.charts_abc;
                let sig = format!("{}:{}:{}:{}|{}|{}|{}|{:?}", tab.id, tab.exec_steps, tab.total_rows, tab.steps.len(), c.cat_col, c.val_col, c.val2_col, c.top_n);
                if c.pairs_sig != sig && !c.pairs_loading {
                    let (cat_col, val_col, val2_col, top_n) = (c.cat_col.clone(), c.val_col.clone(), c.val2_col.clone(), c.top_n);
                    self.shell6.charts_abc.pairs_loading = true;
                    let req = micro_parquet::tab_jobs::ChartsAbcRequest {
                        tab_id: tab.id,
                        sig,
                        source: tab.source.clone(),
                        steps: tab.steps[..tab.exec_steps].to_vec(),
                        temp_dir: self.paths.temp_dir.clone(),
                        cat_col,
                        val_col,
                        val2_col,
                        top_n,
                    };
                    self.jobs.submit(
                        micro_parquet::jobs::JobKey::tab(micro_parquet::jobs::JobKind::ChartsAbc, tab.id),
                        format!("Work out the chart: {}", tab.title),
                        true,
                        move |ctx| {
                            micro_parquet::tab_jobs::compute_charts_abc_full(req, ctx)
                                .map(|r| micro_parquet::tab_jobs::JobOutput::ChartsAbc(Box::new(r)))
                        },
                    );
                }
            } else {
                self.shell6.charts_abc.pairs = None;
                self.shell6.charts_abc.pairs_sig.clear();
                self.shell6.charts_abc.pairs_loading = false;
            }
            // only numbers worked out for the columns asked for now are drawn; after a change they are worked out again
            let current = match (self.tabs.get(self.active_tab), &self.shell6.charts_abc) {
                (Some(tab), c) => format!("{}:{}:{}:{}|{}|{}|{}|{:?}", tab.id, tab.exec_steps, tab.total_rows, tab.steps.len(), c.cat_col, c.val_col, c.val2_col, c.top_n) == c.pairs_sig,
                _ => false,
            };
            let pairs = if current { self.shell6.charts_abc.pairs.clone() } else { None };
            let data_dir = self.paths.root_dir.clone();
            let saved_charts = self.project.extended_charts.clone();
                        // R20: the page scrolls, so the studio is drawn straight onto it
            let chart_action = crate::ui::charts_abc::render_charts_abc_studio(ui, &mut self.shell6.charts_abc, pairs.as_ref(), &data_dir, &saved_charts);
            if let Some(act) = chart_action {
                if self.shell6.mode.is_read_only() {
                    let msg = "Viewer mode is read-only. Switch to Author mode to save charts.".to_string();
                    self.shell6.charts_abc.status = Some(msg.clone());
                    self.status_message = msg;
                } else {
                    match act {
                        crate::ui::charts_abc::ChartsAbcAction::SaveToProject(chart) => {
                            // R14: a saved chart keeps the table and the columns the preview drew, so "Send to" works from the library
                            let title = chart.title.clone();
                            let (chart, note) = match self.pin_extended_chart(chart.clone(), pairs.as_ref()) {
                                Ok(p) => (p, ""),
                                Err(_) => (chart, " Open its table and save it again before sending it to a dashboard or report."),
                            };
                            self.upsert_extended_chart(chart);
                            self.shell6.charts_abc.status = Some(format!("Saved chart '{title}' to project.{note}"));
                        }
                        crate::ui::charts_abc::ChartsAbcAction::AddToDashboard(chart) => {
                            // the chart keeps the tab it reads and the columns the preview drew, so the tile shows the same chart
                            let msg = match self.pin_extended_chart(chart, pairs.as_ref()) {
                                Ok(chart) => {
                                    let title = chart.title.clone();
                                    match self.add_extended_chart_to_dashboard(chart) {
                                        Ok(_) => format!("Added '{title}' to the dashboard."),
                                        Err(e) => e,
                                    }
                                }
                                Err(e) => e,
                            };
                            self.shell6.charts_abc.status = Some(msg.clone());
                            self.status_message = msg;
                        }
                    }
                }
            }
            return;
        }
        if !self.active_tab_in_view() {
            // the shelves' own view on a data tab: the shelf chart above is its content. R20: it no longer hands the page to
            // the last chart or pivot (that took the shelf view away for good once a pivot was built); a view with nothing
            // in it yet still says what to do next.
            if let Some(h) = self.current_hint() {
                self.render_hint(ui, &h);
            }
            return;
        }
        let w = ui.available_width();
        let h = ui.available_height().max(theme::VISUALS_MIN_CONTENT_H);
        ui.allocate_ui_with_layout(egui::vec2(w, h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_min_height(h);
            self.render_main_tab_content(ui);
        });
    }

    /// The active tab as the Data and Visuals views show it (a hint when the view has none).
    fn render_main_tab_content(&mut self, ui: &mut egui::Ui) {
        if !self.active_tab_in_view() {
            // a view with nothing to show says what to do next
            match self.current_hint() {
                Some(h) => self.render_hint(ui, &h),
                None => self.render_view_without_active_tab(ui),
            }
            return;
        }
        if self.active_is_unavailable() {
            self.render_unavailable_main(ui);
            return;
        }
        if self.active_is_chart_tab() {
            self.render_chart_main(ui);
            return;
        }
        self.render_pivot_bar(ui);
        self.render_filter_bar(ui);
        self.render_mom_commentary(ui);
        self.render_table_area(ui);
    }
}

/// What the window says about its own size (egui points).
#[derive(Clone, Copy, Debug)]
pub(crate) struct MaximiseInfo {
    pub maximized: Option<bool>,
    pub outer: Option<egui::Rect>,
    pub monitor: Option<egui::Vec2>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MaximiseCmd {
    None,
    Maximise,
    Restore,
    Done,
}

/// A window counts as really maximised when it covers this share of the screen in both directions (the taskbar
/// takes a few percent of the height).
const MAXIMISED_MIN_SHARE: f32 = 0.9;
/// How many times a maximise that the system reported but did not do is undone and asked for again.
const MAXIMISE_RETRIES: u32 = 3;
/// Frames between two requests, and the most frames the guard keeps trying.
const MAXIMISE_EVERY_FRAMES: u32 = 10;
const MAXIMISE_MAX_FRAMES: u32 = 300;

/// Gets the window really maximised. Windows can report "maximised" while the window still has its restore size
/// (the Pivotry window opened at 1320 x 740 on a bigger screen with a maximise button shaped as maximised). So the
/// reported flag is not trusted alone: the window's outer rectangle is compared with the monitor, and a
/// "maximised" window under 90 % of the screen is restored and maximised again, at most 3 times.
#[derive(Default, Debug)]
pub(crate) struct MaximiseGuard {
    frames: u32,
    retries: u32,
    restore_sent: bool,
    /// The window said "maximised" without giving its size: it is toggled once anyway (what pressing the button twice does).
    unknown_toggled: bool,
}

impl MaximiseGuard {
    /// One frame. Returns what to ask of the window, and whether to keep drawing frames to look again.
    pub(crate) fn step(&mut self, info: MaximiseInfo) -> (MaximiseCmd, bool) {
        let frame = self.frames;
        self.frames += 1;
        if self.frames > MAXIMISE_MAX_FRAMES {
            return (MaximiseCmd::Done, false);
        }
        let fills = match (info.outer, info.monitor) {
            (Some(o), Some(m)) if m.x > 1.0 && m.y > 1.0 => Some(o.width() >= m.x * MAXIMISED_MIN_SHARE && o.height() >= m.y * MAXIMISED_MIN_SHARE),
            _ => None,
        };
        if info.maximized == Some(true) && fills == Some(true) {
            return (MaximiseCmd::Done, false);
        }
        if info.maximized == Some(true) && fills.is_none() && !self.restore_sent {
            // no size to check against (the real Windows window gave none): one restore and maximise, as pressing the
            // button twice does, then trust it
            if self.unknown_toggled {
                return (MaximiseCmd::Done, false);
            }
            self.unknown_toggled = true;
        }
        if info.maximized == Some(true) {
            // reported maximised, yet small: undo it, then ask again (a few times, then give up)
            if self.restore_sent {
                self.restore_sent = false;
                return (MaximiseCmd::Maximise, true);
            }
            if self.retries >= MAXIMISE_RETRIES {
                return (MaximiseCmd::Done, false);
            }
            self.retries += 1;
            self.restore_sent = true;
            return (MaximiseCmd::Restore, true);
        }
        self.restore_sent = false;
        if frame % MAXIMISE_EVERY_FRAMES == 0 {
            (MaximiseCmd::Maximise, true)
        } else {
            (MaximiseCmd::None, true)
        }
    }
}

#[cfg(test)]
mod maximise_tests {
    use super::*;

    fn info(max: bool, w: f32, h: f32) -> MaximiseInfo {
        MaximiseInfo { maximized: Some(max), outer: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), monitor: Some(egui::vec2(1536.0, 864.0)) }
    }

    #[test]
    fn really_maximised_is_done() {
        let mut g = MaximiseGuard::default();
        assert_eq!(g.step(info(true, 1536.0, 824.0)).0, MaximiseCmd::Done);
    }

    #[test]
    fn reported_maximised_but_small_is_restored_and_maximised_again_then_given_up() {
        let mut g = MaximiseGuard::default();
        // the 1320 x 740 window on a 1536 x 864 screen
        let mut seen = vec![];
        for _ in 0..20 {
            seen.push(g.step(info(true, 1320.0, 740.0)).0);
            if *seen.last().unwrap() == MaximiseCmd::Done {
                break;
            }
        }
        assert_eq!(&seen[..4], &[MaximiseCmd::Restore, MaximiseCmd::Maximise, MaximiseCmd::Restore, MaximiseCmd::Maximise]);
        assert_eq!(seen.iter().filter(|c| **c == MaximiseCmd::Restore).count(), 3);
        assert_eq!(*seen.last().unwrap(), MaximiseCmd::Done);
    }

    #[test]
    fn a_small_window_that_then_grows_stops_the_retries() {
        let mut g = MaximiseGuard::default();
        assert_eq!(g.step(info(true, 1320.0, 740.0)).0, MaximiseCmd::Restore);
        assert_eq!(g.step(info(true, 1320.0, 740.0)).0, MaximiseCmd::Maximise);
        assert_eq!(g.step(info(true, 1536.0, 830.0)).0, MaximiseCmd::Done);
    }

    #[test]
    fn unknown_screen_size_trusts_the_flag_and_not_maximised_keeps_asking() {
        let mut g = MaximiseGuard::default();
        let unknown = MaximiseInfo { maximized: Some(true), outer: None, monitor: None };
        // reported maximised with no size to check: toggled once (restore, maximise), then trusted
        assert_eq!(g.step(unknown).0, MaximiseCmd::Restore);
        assert_eq!(g.step(unknown).0, MaximiseCmd::Maximise);
        assert_eq!(g.step(unknown).0, MaximiseCmd::Done);
        let mut g = MaximiseGuard::default();
        assert_eq!(g.step(info(false, 1320.0, 740.0)).0, MaximiseCmd::Maximise);
        assert_eq!(g.step(info(false, 1320.0, 740.0)).0, MaximiseCmd::None);
    }
}
