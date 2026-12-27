//! The command list behind the toolbar, the menus and the Ctrl+K search (Phase 3 T6): every
//! action with its title, group and search words, which of them are available in a given state,
//! and how a typed query ranks them.

use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CommandId {
    // File
    OpenFile,
    DirectConvert,
    Batch,
    Stack,
    ProjectNew,
    ProjectOpen,
    ProjectRecent,
    ProjectSave,
    ProjectSaveAs,
    ProjectClose,
    /// The Sources and next month page: every outside file of the project, next month's places, update all.
    ProjectNextMonth,
    SaveMacro,
    LoadMacro,
    LoadMacroNewTab,
    PythonExport,
    /// v6 E2: the step log editor (every change in the project; check, export, import, audit, replay).
    StepEditor,
    /// v6 E4: the full-screen SQL editor (Polars SQL on the open table; run, save as a step, open the result as a tab).
    SqlEditor,
    /// v6 P2: the full-screen Python editor (a script on the open table with the Python pack; run, save as a step).
    PythonEditor,
    SavedRuns,
    Quit,
    // Edit
    Undo,
    Redo,
    // Transform
    Filter,
    Sort,
    Columns,
    CalcColumn,
    Pivot,
    Conditional,
    Normaliser,
    CleanBreaks,
    SplitDate,
    JoinTabs,
    CopyTable,
    /// v6 D1: Data ▸ Home ▸ Columns & types…: the import dialog of the active tab's file again.
    ColumnsTypes,
    /// v6 D1: Data ▸ Transform ▸ Text → number: the selected column read as numbers.
    TextToNumber,
    /// v6 D1: Data ▸ Transform ▸ Round ▾: the Round menu for the selected column.
    Round,
    /// v6 G3a: Data ▸ Transform ▸ Trim & Clean: the selected text column's spaces trimmed (Table.Trim).
    TrimClean,
    /// v6 G3a: Data ▸ Transform ▸ UPPERCASE: the selected text column in capitals (Text.Upper).
    Uppercase,
    /// v6 G3a: Data ▸ Transform ▸ Check total…: a Check.Total step with the selected number column's total now.
    CheckTotal,
    /// v6 T1: the Data page's row and column tools.
    AppendTabs,
    RefreshData,
    Parameters,
    ToggleQuality,
    ToggleDistribution,
    ToggleFormulaBar,
    RemoveBlankRows,
    RemoveDuplicates,
    KeepTopRows,
    KeepBottomRows,
    KeepRowRange,
    PromoteHeaders,
    Unpivot,
    FillDown,
    DetectTypes,
    SplitColumn,
    SplitTables,
    BinColumn,
    IndexColumn,
    DuplicateColumn,
    WindowColumn,
    // Banking
    #[cfg(feature = "banking")]
    Buckets,
    #[cfg(feature = "banking")]
    GapLadder,
    #[cfg(feature = "banking")]
    IrrbbLadder,
    #[cfg(feature = "banking")]
    IrrbbSix,
    #[cfg(feature = "banking")]
    Liquidity,
    #[cfg(feature = "banking")]
    BehaviourProfile,
    #[cfg(feature = "banking")]
    RateProfile,
    #[cfg(feature = "banking")]
    RateShock,
    #[cfg(feature = "banking")]
    Duration,
    #[cfg(feature = "banking")]
    Ftp,
    #[cfg(feature = "banking")]
    YieldCurves,
    #[cfg(feature = "banking")]
    Provision,
    #[cfg(feature = "banking")]
    ClassifyOverdue,
    #[cfg(feature = "banking")]
    IfrsEcl,
    #[cfg(feature = "banking")]
    Cl1Summary,
    #[cfg(feature = "banking")]
    Limits,
    #[cfg(feature = "banking")]
    Reconcile,
    #[cfg(feature = "banking")]
    ClMigration,
    #[cfg(feature = "banking")]
    Audit,
    Packs,
    MomVariance,
    TopMovers,
    #[cfg(feature = "banking")]
    Mudaraba,
    DqScorecard,
    // Charts
    ChartNew,
    ChartThis,
    ChartOpenSaved,
    ChartBook,
    Dashboard,
    // Export
    ExportChartHtml,
    ExportChartXlsx,
    ExportTabPptx,
    ExportParquet,
    ExportCsv,
    ExportXlsx,
    #[cfg(feature = "banking")]
    ExportCl1,
    ExportPdf,
    ExportSplit,
    ParquetArchive,
    ParquetSnappy,
    // View
    ToggleTheme,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ZoomSetDefault,
    ScaleCrore,
    ScaleLakh,
    ScaleMillion,
    ScaleThousand,
    ScaleBillion,
    ScalePlain,
    ScaleRaw,
    DecimalsUp,
    DecimalsDown,
    TogglePanel,
    ToggleFilterBar,
    ToggleSources,
    ToggleChart,
    ToggleSummary,
    SortLists,
    CalendarSettings,
    HouseColours,
    // Help
    About,
    // The workspace (UI revamp): the three views, the Settings dialog, the model's set-up
    Settings,
    GoHome,
    GoData,
    GoModel,
    GoMeasures,
    GoPivots,
    GoVisuals,
    GoKpis,
    GoDashboard,
    GoReport,
    GoSlides,
    ImportPdf,
    AutoExplore,
    WhatsNew,
    SendToReport,
    ToggleAnalytics,
    /// v6 D3: the Quick Analytics drawer.
    QuickAnalytics,
    ModelSetup,
    ModelLinks,
    ModelKeyCheck,
    ModelCalendar,
    ModelAsOf,
    ModelMeasures,
}

/// Where a command lives in the menus and toolbar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommandGroup {
    File,
    Edit,
    Transform,
    Banking,
    Charts,
    Export,
    View,
    Help,
    /// The model's set-up (Links, Key check, Calendar, As-of date, Measures).
    Model,
    /// The views, the Settings dialog and the Analytics pane.
    Workspace,
}

impl CommandGroup {
    pub fn label(&self) -> &'static str {
        match self {
            CommandGroup::File => "File",
            CommandGroup::Edit => "Edit",
            CommandGroup::Transform => "Transform",
            CommandGroup::Banking => "Banking",
            CommandGroup::Charts => "Charts",
            CommandGroup::Export => "Export",
            CommandGroup::View => "View",
            CommandGroup::Help => "Help",
            CommandGroup::Model => "Model",
            CommandGroup::Workspace => "Workspace",
        }
    }
}

/// What a command needs before it can run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Needs {
    Nothing,
    /// An open tab.
    Tab,
    /// At least two open tabs.
    TwoTabs,
    /// The active tab is a tool's result (gap ladder, IRRBB, MoM variance, …).
    ResultTab,
    /// Something to undo on the active tab.
    Undo,
    /// Something to redo on the active tab.
    Redo,
    /// A project is open (Phase 8 W4).
    Project,
}

#[derive(Clone, Copy, Debug)]
pub struct Command {
    pub id: CommandId,
    pub title: &'static str,
    pub group: CommandGroup,
    /// Extra words the search matches ("excel" finds the Excel export).
    pub words: &'static str,
    pub needs: Needs,
}

const fn c(id: CommandId, title: &'static str, group: CommandGroup, words: &'static str, needs: Needs) -> Command {
    Command { id, title, group, words, needs }
}

use CommandGroup as G;
use CommandId as I;
use Needs as N;

/// Every command, in menu order.
pub const COMMANDS: &[Command] = &[
    c(I::OpenFile, "Open CSV or Parquet file\u{2026}", G::File, "load import browse", N::Nothing),
    c(I::DirectConvert, "Convert CSV to Parquet directly\u{2026}", G::File, "converter transform file", N::Nothing),
    c(I::Batch, "Recursive batch folder mirror\u{2026}", G::File, "folder convert many files", N::Nothing),
    c(I::Stack, "Stack / merge several files\u{2026}", G::File, "append union combine vertical", N::Nothing),
    c(I::ProjectNew, "New project", G::File, "workspace session clear start fresh mpproj", N::Nothing),
    c(I::ProjectOpen, "Open project\u{2026}", G::File, "workspace session reopen mpproj sources files relink", N::Nothing),
    c(I::ProjectRecent, "Open recent project\u{2026}", G::File, "workspace session last mpproj history", N::Nothing),
    c(I::ProjectSave, "Save project", G::File, "workspace session tabs steps pivots charts mpproj", N::Nothing),
    c(I::ProjectSaveAs, "Save project as\u{2026}", G::File, "workspace session copy rename mpproj", N::Nothing),
    c(I::ProjectClose, "Close project", G::File, "workspace session end tabs mpproj", N::Project),
    c(I::ProjectNextMonth, "Sources and next month\u{2026}", G::File, "files locations relink month end next month update refresh recalculate path folder rename", N::Project),
    c(I::SaveMacro, "Save steps as a macro\u{2026}", G::File, "recipe pivlog mplog", N::Tab),
    c(I::LoadMacro, "Load and replay a macro on this tab\u{2026}", G::File, "recipe pivlog mplog apply", N::Tab),
    c(I::LoadMacroNewTab, "Load and replay a macro into a new tab\u{2026}", G::File, "recipe pivlog mplog apply", N::Tab),
    c(I::PythonExport, "Export the steps as a Python script\u{2026}", G::File, "py polars code", N::Tab),
    c(I::SqlEditor, "Full-screen SQL editor\u{2026}", G::View, "sql ide query select polars full screen import export run result save step new tab", N::Tab),
    c(I::PythonEditor, "Full-screen Python editor\u{2026}", G::View, "python py ide script polars pandas run result save step pack", N::Tab),
    c(I::StepEditor, "Advanced step editor: the project's step log\u{2026}", G::File, "steps log history audit csv replay recipe export import check pivlog mplog", N::Nothing),
    c(I::DqScorecard, "Data-quality scorecard\u{2026}", G::Edit, "data checks dq completeness unique duplicate blank range consistency control total gl rag green amber red score hygiene", N::Tab),
    c(I::SavedRuns, "Saved tool runs: re-run one\u{2026}", G::File, "repeat again rerun result tab gap ladder irrbb reconcile json inputs", N::Nothing),
    c(I::Quit, "Quit", G::File, "exit close", N::Nothing),
    c(I::Undo, "Undo the last change to the steps", G::Edit, "ctrl z back", N::Undo),
    c(I::Redo, "Redo the change to the steps", G::Edit, "ctrl y forward", N::Redo),
    c(I::Filter, "Filter rows\u{2026}", G::Transform, "condition where keep delete", N::Tab),
    c(I::Sort, "Sort rows\u{2026}", G::Transform, "order ascending descending", N::Tab),
    c(I::Columns, "Columns: drop, order, rename, format\u{2026}", G::Transform, "select hide rename decimals", N::Tab),
    c(I::CalcColumn, "Calc column\u{2026}", G::Transform, "formula math add divide new", N::Tab),
    c(I::Pivot, "Pivot table (Rows, Columns, Values)\u{2026}", G::Transform, "group by aggregate wavg weighted average summary crosstab subtotal", N::Tab),
    c(I::Conditional, "Conditional column (IF / ELSE)\u{2026}", G::Transform, "case when flag", N::Tab),
    c(I::CleanBreaks, "Clean line breaks\u{2026}", G::Transform, "newline carriage return quoted multiline cell wrap spaces replace", N::Tab),
    c(I::SplitDate, "Split date\u{2026}", G::Transform, "date parts year quarter month month-year week day name fiscal open date calendar columns", N::Tab),
    c(I::Normaliser, "Counterparty name normaliser\u{2026}", G::Transform, "clean entity names ltd", N::Tab),
    c(I::JoinTabs, "SQL join of two open tabs\u{2026}", G::Transform, "merge lookup left right", N::TwoTabs),
    c(I::CopyTable, "Copy the table to the clipboard", G::Transform, "excel powerpoint slides paste spreadsheet", N::Tab),
    c(I::ColumnsTypes, "Columns and types of the file\u{2026}", G::File, "schema import read again header delimiter types re-read", N::Tab),
    c(I::TextToNumber, "Text \u{2192} number (selected column)", G::Transform, "convert set to number amount parse cast", N::Tab),
    c(I::Round, "Round the selected column\u{2026}", G::Transform, "round up down decimals places roundup rounddown excel", N::Tab),
    c(I::TrimClean, "Trim & Clean the selected column", G::Transform, "trim spaces clean whitespace strip table.trim", N::Tab),
    c(I::Uppercase, "UPPERCASE the selected column", G::Transform, "upper capitals case text.upper", N::Tab),
    c(I::CheckTotal, "Check total of the selected column\u{2026}", G::Transform, "control total stop reconcile check.total balance", N::Tab),
    c(I::RefreshData, "Refresh the table from its files", G::File, "reload read again update data", N::Tab),
    c(I::Parameters, "Query parameters\u{2026}", G::View, "as-of date parameter", N::Nothing),
    c(I::ToggleQuality, "Show or hide column quality", G::View, "valid empty blank error line heading", N::Nothing),
    c(I::ToggleDistribution, "Show or hide column distribution", G::View, "distinct unique values heading", N::Nothing),
    c(I::ToggleFormulaBar, "Show or hide the Formula Bar", G::View, "fx step code", N::Nothing),
    c(I::SplitTables, "Split into master tables\u{2026}", G::Transform, "master branch gl customer product dimension lookup normalise star schema link id name address smaller redundant repeated columns", N::Tab),
    c(I::AppendTabs, "Append another tab\u{2026}", G::Transform, "union stack rows under", N::TwoTabs),
    c(I::RemoveBlankRows, "Remove blank rows", G::Transform, "empty", N::Tab),
    c(I::RemoveDuplicates, "Remove duplicate rows", G::Transform, "distinct unique repeat", N::Tab),
    c(I::KeepTopRows, "Keep top N rows\u{2026}", G::Transform, "first head limit", N::Tab),
    c(I::KeepBottomRows, "Keep bottom N rows\u{2026}", G::Transform, "last tail", N::Tab),
    c(I::KeepRowRange, "Keep a range of rows\u{2026}", G::Transform, "slice from to", N::Tab),
    c(I::PromoteHeaders, "Use first row as headers", G::Transform, "promote header names", N::Tab),
    c(I::Unpivot, "Unpivot columns\u{2026}", G::Transform, "melt attribute value columns to rows", N::Tab),
    c(I::FillDown, "Fill Down the selected column", G::Transform, "forward fill blanks above", N::Tab),
    c(I::DetectTypes, "Detect column types", G::Transform, "number date convert text", N::Tab),
    c(I::SplitColumn, "Split Column\u{2026}", G::Transform, "delimiter parts separate", N::Tab),
    c(I::BinColumn, "Bin / Bucket\u{2026}", G::Transform, "tiers bands groups range", N::Tab),
    c(I::IndexColumn, "Index Column\u{2026}", G::Transform, "row number sequence", N::Tab),
    c(I::DuplicateColumn, "Duplicate Column\u{2026}", G::Transform, "copy", N::Tab),
    c(I::WindowColumn, "Window / Rank\u{2026}", G::Transform, "running total percent rank partition", N::Tab),
    #[cfg(feature = "banking")]
    c(I::Buckets, "Maturity bucketer (SLP / LCR / custom)\u{2026}", G::Banking, "alm gap liquidity tenor", N::Tab),
    #[cfg(feature = "banking")]
    c(I::GapLadder, "Liquidity gap ladder\u{2026}", G::Banking, "alm gap slp cumulative inflow outflow mismatch limit buckets", N::Tab),
    #[cfg(feature = "banking")]
    c(I::IrrbbLadder, "IRRBB cash-flow ladder\u{2026}", G::Banking, "irrbb cash flow ladder bucket repricing eve nmd prepayment cpr tdrr behaviour schedule instalment", N::Tab),
    #[cfg(feature = "banking")]
    c(I::IrrbbSix, "IRRBB (six scenarios): \u{394}EVE and \u{394}NII\u{2026}", G::Banking, "irrbb eve nii outlier tier 1 parallel short steepener flattener shock bb guideline 15 percent", N::Tab),
    #[cfg(feature = "banking")]
    c(I::Liquidity, "LCR / NSFR from GL balances\u{2026}", G::Banking, "lcr nsfr liquidity coverage net stable funding hqla asf rsf gl trial balance dos circular 01 2015 sdad", N::Tab),
    #[cfg(feature = "banking")]
    c(I::BehaviourProfile, "Behaviour profile (core and volatile deposits)\u{2026}", G::Banking, "behavioural behavioral casa nmd non-maturity deposit savings current core volatile cpr tdrr prepayment early redemption irrbb caps", N::Nothing),
    #[cfg(feature = "banking")]
    c(I::RateProfile, "Rate profile (rate bands)\u{2026}", G::Banking, "rate band bucket interest lending deposit yield cost profile", N::Tab),
    #[cfg(feature = "banking")]
    c(I::RateShock, "Interest rate shock / \u{394}NII\u{2026}", G::Banking, "nii irrbb bps delta income", N::Tab),
    #[cfg(feature = "banking")]
    c(I::Duration, "Duration, DV01 and \u{394}EVE\u{2026}", G::Banking, "eve irrbb modified macaulay", N::Tab),
    #[cfg(feature = "banking")]
    c(I::Ftp, "FTP yield curve mapper\u{2026}", G::Banking, "funds transfer pricing margin", N::Tab),
    #[cfg(feature = "banking")]
    c(I::YieldCurves, "Yield curves (dated FTP curves)\u{2026}", G::Banking, "curve ftp tenor store csv import dated origination", N::Nothing),
    c(I::MomVariance, "MoM variance and commentary\u{2026}", G::Banking, "month on month change prev curr volume rate mix effect interest materiality narrative alco paper", N::TwoTabs),
    #[cfg(feature = "banking")]
    c(I::Provision, "Classified-loan provision and BFP\u{2026}", G::Banking, "cl npl bangladesh bank base", N::Tab),
    #[cfg(feature = "banking")]
    c(I::ClassifyOverdue, "Classify by overdue\u{2026}", G::Banking, "cl classification overdue dpd days past due months std sma ss df bl brpd 15 2024 grade stage override", N::Tab),
    #[cfg(feature = "banking")]
    c(I::IfrsEcl, "IFRS 9 ECL\u{2026}", G::Banking, "ifrs9 ifrs 9 ecl expected credit loss stage 1 2 3 sicr pd lgd ead ccf scenario cure brpd 06 2026 provision shortfall", N::Tab),
    #[cfg(feature = "banking")]
    c(I::Cl1Summary, "CL-1 summary\u{2026}", G::Banking, "cl1 classified loans return bangladesh bank grade category outstanding base for provision template excel", N::Tab),
    #[cfg(feature = "banking")]
    c(I::Limits, "Limit utilisation, over-limit and undrawn CCF\u{2026}", G::Banking, "credit exposure", N::Tab),
    #[cfg(feature = "banking")]
    c(I::Reconcile, "Two-period variance and CL migration\u{2026}", G::Banking, "compare previous current movement", N::TwoTabs),
    #[cfg(feature = "banking")]
    c(I::ClMigration, "CL migration matrix\u{2026}", G::Banking, "classified loans grade upgrade downgrade npl roll rate movement transition", N::TwoTabs),
    #[cfg(feature = "banking")]
    c(I::Audit, "Core banking dirty-data auditor\u{2026}", G::Edit, "hygiene audit data checks ghost exceptions quality", N::Tab),
    #[cfg(feature = "banking")]
    c(I::Mudaraba, "Mudaraba profit distribution\u{2026}", G::Banking, "islamic window psr weightage profit sharing ratio mudarib depositors pool crr investable shariah", N::Tab),
    c(I::Packs, "Report packs: build and run\u{2026}", G::Banking, "monthly workbook cover slots items alco return pack headless", N::Nothing),
    c(I::TopMovers, "Top movers (biggest monthly changes)\u{2026}", G::Banking, "top movers biggest change month on month gainers losers largest increase decrease account customer gl head balance variance ranking", N::Tab),
    c(I::ChartNew, "New chart\u{2026}", G::Charts, "graph plot gallery visualise visualize studio bar line area donut histogram box scatter bubble heatmap waterfall sankey treemap suggest", N::Tab),
    c(I::ChartThis, "Chart this result", G::Charts, "template graph result tab gap ladder bridge irrbb scenarios migration yield curves lcr nsfr ecl", N::ResultTab),
    c(I::ChartOpenSaved, "Open saved chart\u{2026}", G::Charts, "load charts folder json named", N::Tab),
    c(I::ChartBook, "Chart book (HTML)\u{2026}", G::Charts, "html page several charts report alco pack", N::Tab),
    c(I::Dashboard, "Dashboard\u{2026}", G::Charts, "pages kpi cards report html pptx pdf filters pack alco", N::Nothing),
    c(I::ExportParquet, "Export this tab to Parquet\u{2026}", G::Export, "save parquet", N::Tab),
    c(I::ExportCsv, "Export this tab to CSV\u{2026}", G::Export, "save csv", N::Tab),
    c(I::ExportXlsx, "Export tabs to an Excel workbook\u{2026}", G::Export, "xlsx save spreadsheet totals", N::Tab),
    c(I::ExportChartHtml, "Chart to HTML\u{2026}", G::Export, "echarts html page interactive png svg sankey treemap offline web browser share", N::Tab),
    c(I::ExportTabPptx, "Chart or pivot to PowerPoint\u{2026}", G::Export, "pptx powerpoint slide deck present chart pivot table share one slide", N::Tab),
    c(I::ExportChartXlsx, "Chart to Excel\u{2026}", G::Export, "xlsx native editable chart workbook spreadsheet columns bars line waterfall heatmap", N::Tab),
    #[cfg(feature = "banking")]
    c(I::ExportCl1, "Export the CL-1 summary to Excel\u{2026}", G::Export, "cl1 excel xlsx template return layout merged headers", N::Tab),
    c(I::ExportPdf, "Export tabs to a PDF report\u{2026}", G::Export, "save print", N::Tab),
    c(I::ExportSplit, "Split export by column\u{2026}", G::Export, "partition branch files", N::Tab),
    c(I::ParquetArchive, "Parquet compression: archive (Zstd)", G::Export, "smaller", N::Nothing),
    c(I::ParquetSnappy, "Parquet compression: Power BI (Snappy)", G::Export, "faster powerbi", N::Nothing),
    c(I::ToggleTheme, "Switch light / dark theme", G::View, "dark mode night appearance", N::Nothing),
    c(I::ZoomIn, "Zoom in (UI scale)", G::View, "bigger larger", N::Nothing),
    c(I::ZoomOut, "Zoom out (UI scale)", G::View, "smaller", N::Nothing),
    c(I::ZoomReset, "Reset zoom to the default", G::View, "ctrl 0 scale 100 105 percent", N::Nothing),
    c(I::ZoomSetDefault, "Set the current zoom as the default", G::View, "start up scale percent remember save", N::Nothing),
    c(I::ScaleCrore, "Show money in Crore", G::View, "scale cr 10000000", N::Nothing),
    c(I::ScaleLakh, "Show money in Lakh", G::View, "scale lac 100000", N::Nothing),
    c(I::ScaleMillion, "Show money in Million", G::View, "scale mn m 1000000", N::Nothing),
    c(I::ScaleThousand, "Show money in Thousand", G::View, "scale k 1000", N::Nothing),
    c(I::ScaleBillion, "Show money in Billion", G::View, "scale bn b 1000000000", N::Nothing),
    c(I::ScalePlain, "Show money as plain numbers with commas", G::View, "scale commas", N::Nothing),
    c(I::ScaleRaw, "Show money as raw numbers", G::View, "scale unformatted", N::Nothing),
    c(I::DecimalsUp, "More decimal places", G::View, "precision", N::Nothing),
    c(I::DecimalsDown, "Fewer decimal places", G::View, "precision", N::Nothing),
    c(I::TogglePanel, "Show or hide the right panel", G::View, "steps column inspector sidebar", N::Nothing),
    c(I::ToggleFilterBar, "Show or hide the Filter Bar", G::View, "filter bar contains search rows quick", N::Nothing),
    c(I::ToggleSources, "Show or hide Queries & Sources", G::View, "sources queries tables pane list left", N::Nothing),
    c(I::ToggleChart, "Show or hide the chart", G::View, "graph plot bar line category series aggregation top n", N::Nothing),
    c(I::ToggleSummary, "Show/hide summary row", G::View, "totals sum count average footer selectors band", N::Nothing),
    c(I::SortLists, "Custom sort lists\u{2026}", G::View, "order tenor custom list rank sequence high medium low", N::Nothing),
    c(I::CalendarSettings, "Calendar\u{2026}", G::View, "fiscal year start month week start saturday sunday monday date parts quarter", N::Nothing),
    c(I::HouseColours, "House colours\u{2026}", G::View, "house colour colours palette brand name item pick swatch hex", N::Nothing),
    #[cfg(feature = "banking")]
    c(I::About, "About MicroParquet", G::Help, "version data folder path", N::Nothing),
    #[cfg(not(feature = "banking"))]
    c(I::About, "About Pivotry", G::Help, "version data folder path", N::Nothing),
    c(I::Settings, "Settings\u{2026}", G::Workspace, "preferences options units numbers decimals crore display calendar fiscal colours sort lists toolbar panels", N::Nothing),
    // the rail's pages, with the prototype's names (v6 S4)
    c(I::GoHome, "Go to Home", G::Workspace, "start open recent project import stack batch welcome switch page", N::Nothing),
    c(I::GoData, "Go to Data", G::Workspace, "source files steps sql columns tables grid switch page", N::Nothing),
    c(I::GoModel, "Go to Model", G::Workspace, "relationships links key check calendar as of star schema switch page", N::Nothing),
    c(I::GoMeasures, "Go to Measures", G::Workspace, "formula measure ratio balance average switch page", N::Nothing),
    c(I::GoPivots, "Go to Pivots", G::Workspace, "pivot table matrix rows columns values switch page", N::Nothing),
    c(I::GoVisuals, "Go to Visuals", G::Workspace, "charts shelves gallery drill saved views switch page", N::Nothing),
    c(I::GoKpis, "Go to KPIs", G::Workspace, "kpi cards targets red amber green switch page", N::Nothing),
    c(I::GoDashboard, "Go to Dashboard", G::Workspace, "pages board kpi cards text picture present switch page", N::Nothing),
    c(I::GoReport, "Go to Report", G::Workspace, "report studio a4 pdf blocks paginated switch page", N::Nothing),
    c(I::GoSlides, "Go to Slides", G::Workspace, "powerpoint deck pptx presentation switch page", N::Nothing),
    c(I::ImportPdf, "Import a table from a PDF\u{2026}", G::File, "pdf publication recipe bangladesh bank return mark a table", N::Nothing),
    c(I::AutoExplore, "Auto-Explore this table", G::Workspace, "starter dashboard kpis charts explore", N::Tab),
    c(I::WhatsNew, "What changed in v6", G::Help, "whats new release notes list changes", N::Nothing),
    c(I::SendToReport, "Send this table to the report", G::Workspace, "show publish report view add pivot result table", N::Tab),
    c(I::QuickAnalytics, "Open Quick Analytics drawer", G::Workspace, "diagnostics benford skew outliers nulls duplicates data checks top contributors", N::Tab),
    c(I::ToggleAnalytics, "Show or hide the Analytics pane", G::Workspace, "forecast plan actual movers placeholder dock", N::Nothing),
    c(I::ModelSetup, "Model set-up: step by step\u{2026}", G::Model, "tables links key check calendar as of measures relationships wizard flow", N::Nothing),
    c(I::ModelLinks, "Model links\u{2026}", G::Model, "relationship lookup branch product master join keys", N::Nothing),
    c(I::ModelKeyCheck, "Model key check\u{2026}", G::Model, "duplicate unmatched keys lookup problems", N::Nothing),
    c(I::ModelCalendar, "Model calendar\u{2026}", G::Model, "shared calendar date table mtd ytd time intelligence", N::Nothing),
    c(I::ModelAsOf, "Set the as-of date\u{2026}", G::Model, "as of date latest reporting date", N::Nothing),
    c(I::ModelMeasures, "Model measures\u{2026}", G::Model, "measure nim yield cost of funds ratio average daily balance", N::Nothing),
];

/// The heading a Banking command is listed under in the menu (the Banking menu lists them in
/// order, so the commands of one heading are next to each other).
pub fn banking_section(id: CommandId) -> Option<&'static str> {
    match id {
        #[cfg(feature = "banking")]
        CommandId::Buckets
        | CommandId::GapLadder
        | CommandId::IrrbbLadder
        | CommandId::IrrbbSix
        | CommandId::Liquidity
        | CommandId::BehaviourProfile
        | CommandId::RateProfile
        | CommandId::RateShock
        | CommandId::Duration
        | CommandId::Ftp
        | CommandId::YieldCurves => Some("Treasury & ALM"),
        CommandId::MomVariance => {
            if cfg!(feature = "banking") {
                Some("Treasury & ALM")
            } else {
                Some("Variance & reports")
            }
        }
        #[cfg(feature = "banking")]
        CommandId::Provision
        | CommandId::ClassifyOverdue
        | CommandId::IfrsEcl
        | CommandId::Cl1Summary
        | CommandId::Limits
        | CommandId::Reconcile
        | CommandId::ClMigration => Some("Loans & credit"),
        #[cfg(feature = "banking")]
        CommandId::Mudaraba => Some("Islamic window"),
        CommandId::Packs | CommandId::TopMovers => {
            if cfg!(feature = "banking") {
                Some("Reports")
            } else {
                Some("Variance & reports")
            }
        }
        _ => None,
    }
}

pub fn command(id: CommandId) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// The commands of one group, in menu order.
pub fn in_group(group: CommandGroup) -> impl Iterator<Item = &'static Command> {
    COMMANDS.iter().filter(move |c| c.group == group)
}

/// The toolbar: groups of buttons (File / Edit / View / Banking / Export / Help are menus that never fold).
pub const TOOLBAR_BUTTONS_FILE: &[CommandId] = &[I::OpenFile, I::Stack, I::Batch];
#[cfg(feature = "banking")]
pub const TOOLBAR_BUTTONS_TRANSFORM: &[CommandId] = &[I::Filter, I::Sort, I::Columns, I::CalcColumn, I::Pivot, I::RateProfile];
#[cfg(not(feature = "banking"))]
pub const TOOLBAR_BUTTONS_TRANSFORM: &[CommandId] = &[I::Filter, I::Sort, I::Columns, I::CalcColumn, I::Pivot];
pub const TOOLBAR_BUTTONS_VIEW: &[CommandId] = &[I::ToggleChart];
/// The items of the Edit menu below Undo and Redo (Undo and Redo come first).
pub const EDIT_MENU: &[CommandId] = &[I::Undo, I::Redo, I::Conditional, I::Normaliser, I::CleanBreaks, I::SplitDate, I::JoinTabs, I::CopyTable];
/// Edit ▸ "Data checks".
#[cfg(feature = "banking")]
pub const DATA_CHECKS: &[CommandId] = &[I::Audit, I::DqScorecard];
#[cfg(not(feature = "banking"))]
pub const DATA_CHECKS: &[CommandId] = &[I::DqScorecard];

/// Every toolbar button in the order the bar draws them.
pub fn toolbar_buttons() -> Vec<CommandId> {
    let mut v: Vec<CommandId> = Vec::new();
    v.extend_from_slice(TOOLBAR_BUTTONS_FILE);
    v.extend_from_slice(TOOLBAR_BUTTONS_TRANSFORM);
    v.extend_from_slice(TOOLBAR_BUTTONS_VIEW);
    v
}

/// Every command the toolbar can reach: its buttons, the Edit menu and its Data checks, and the
/// Banking and Export menus.
pub fn toolbar_commands() -> Vec<CommandId> {
    let mut v = toolbar_buttons();
    v.extend_from_slice(EDIT_MENU);
    v.extend_from_slice(DATA_CHECKS);
    v.extend(in_group(CommandGroup::Banking).map(|c| c.id));
    v.extend(in_group(CommandGroup::Charts).map(|c| c.id));
    v.extend(in_group(CommandGroup::Export).map(|c| c.id));
    v
}

/// What the app looks like right now, as far as availability goes.
#[derive(Clone, Copy, Debug, Default)]
pub struct CommandState {
    pub tabs: usize,
    /// The active tab is a tool's result tab.
    pub result_tab: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    /// A project is open.
    pub project: bool,
    /// The active tab draws a chart of another tab (Phase 8 W5): its steps are the source tab's.
    pub chart_tab: bool,
}

/// The short reason a step command gives on a chart tab (the full text is the note of the steps panel).
pub const CHART_TAB_STEP_REASON: &str = "Not on a chart tab.";

/// The commands that add a step to the active tab in place (their dialogs end in "Add" on that tab). On a chart tab
/// they are greyed: the tab has no steps of its own (they are its source tab's), and the steps panel says so.
pub fn adds_step_to_active_tab(id: CommandId) -> bool {
    match id {
        CommandId::Filter
        | CommandId::Sort
        | CommandId::Columns
        | CommandId::CalcColumn
        | CommandId::Pivot
        | CommandId::Conditional
        | CommandId::Normaliser
        | CommandId::CleanBreaks
        | CommandId::SplitDate
        | CommandId::TextToNumber
        | CommandId::Round
        | CommandId::TrimClean
        | CommandId::Uppercase
        | CommandId::CheckTotal
        | CommandId::RemoveBlankRows
        | CommandId::RemoveDuplicates
        | CommandId::KeepTopRows
        | CommandId::KeepBottomRows
        | CommandId::KeepRowRange
        | CommandId::PromoteHeaders
        | CommandId::Unpivot
        | CommandId::FillDown
        | CommandId::DetectTypes
        | CommandId::SplitColumn
        | CommandId::BinColumn
        | CommandId::IndexColumn
        | CommandId::DuplicateColumn
        | CommandId::WindowColumn => true,
        #[cfg(feature = "banking")]
        CommandId::Buckets
        | CommandId::RateProfile
        | CommandId::Duration
        | CommandId::Ftp
        | CommandId::Provision
        | CommandId::ClassifyOverdue
        | CommandId::IfrsEcl
        | CommandId::Limits => true,
        _ => false,
    }
}

/// Why a command cannot run now; `None` when it can.
pub fn unavailable_reason(cmd: &Command, state: CommandState) -> Option<&'static str> {
    if state.tabs > 0 && state.chart_tab && adds_step_to_active_tab(cmd.id) {
        return Some(CHART_TAB_STEP_REASON);
    }
    match cmd.needs {
        Needs::Nothing => None,
        Needs::Tab if state.tabs == 0 => Some("Open a file first."),
        Needs::TwoTabs if state.tabs < 2 => Some("Needs two open tabs."),
        Needs::ResultTab if state.tabs == 0 || !state.result_tab => Some("Open a tool's result tab (for example the gap ladder or the IRRBB scenarios) to chart it."),
        Needs::Undo if state.tabs == 0 || !state.can_undo => Some("Nothing to undo."),
        Needs::Redo if state.tabs == 0 || !state.can_redo => Some("Nothing to redo."),
        Needs::Project if !state.project => Some("No project is open."),
        _ => None,
    }
}

// ------------------------------------------------------------------------------------ ranking

/// How well `word` matches `text` (higher is better): a word that starts with it is best, then a
/// text that starts with it, then a match inside a word, then the letters in order ("flt" finds
/// "Filter"). `None` when it does not match.
pub fn word_score(word: &str, text: &str) -> Option<u32> {
    let w = word.to_lowercase();
    if w.is_empty() {
        return Some(0);
    }
    let t = text.to_lowercase();
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect();
    if let Some(pos) = words.iter().position(|x| *x == w) {
        // an earlier word in the text ranks higher
        return Some(1000 - (pos as u32).min(20) * 5);
    }
    if words.iter().any(|x| x.starts_with(&w)) {
        // earlier words rank higher
        let pos = words.iter().position(|x| x.starts_with(&w)).unwrap_or(0) as u32;
        return Some(900 - pos.min(20) * 5);
    }
    if t.contains(&w) {
        return Some(300);
    }
    // letters in order, all inside the text
    let mut it = t.chars();
    if w.chars().all(|ch| it.any(|x| x == ch)) {
        return Some(100);
    }
    None
}

/// A searchable entry: the text shown, extra words, and when it was last used (0 = most recent).
pub struct Entry<'a> {
    pub label: &'a str,
    pub words: &'a str,
    pub recent: Option<usize>,
}

/// The score of a whole query against an entry: every word of the query must match the label or
/// the extra words (label matches count double). `None` when one does not.
pub fn query_score(query: &str, entry: &Entry) -> Option<u32> {
    let mut total = 0u32;
    for word in query.split_whitespace() {
        let in_label = word_score(word, entry.label).map(|s| s * 2);
        let in_words = word_score(word, entry.words);
        total += in_label.into_iter().chain(in_words).max()?;
    }
    Some(total)
}

/// Indexes of `entries` in the order to show them. A better match comes first; equal matches are
/// ordered by how recently they were used, then by their place in the list. With an empty query,
/// the recently used come first and the rest keep their order.
pub fn rank(query: &str, entries: &[Entry]) -> Vec<usize> {
    let mut scored: Vec<(usize, u32)> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| query_score(query, e).map(|s| (i, s)))
        .collect();
    scored.sort_by(|(ia, sa), (ib, sb)| {
        let (ra, rb) = (entries[*ia].recent.unwrap_or(usize::MAX), entries[*ib].recent.unwrap_or(usize::MAX));
        sb.cmp(sa).then(ra.cmp(&rb)).then(ia.cmp(ib))
    });
    scored.into_iter().map(|(i, _)| i).collect()
}

/// Puts `id` first in the list of recently used commands (no duplicates, at most `keep`).
pub fn note_used(recent: &mut Vec<CommandId>, id: CommandId, keep: usize) {
    recent.retain(|x| *x != id);
    recent.insert(0, id);
    recent.truncate(keep);
}

/// The recently used commands as text, for saving.
pub fn recent_to_text(recent: &[CommandId]) -> String {
    recent.iter().map(|i| format!("{:?}", i)).collect::<Vec<_>>().join("\n")
}

/// The recently used commands from saved text; names that no longer exist are dropped.
pub fn recent_from_text(text: &str) -> Vec<CommandId> {
    let by_name: HashMap<String, CommandId> = COMMANDS.iter().map(|c| (format!("{:?}", c.id), c.id)).collect();
    text.lines().filter_map(|l| by_name.get(l.trim()).copied()).collect()
}
