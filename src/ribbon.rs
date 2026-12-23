//! v6 D1: the Data page's ribbon, as the v6 prototype draws it (Pivotry-v6.html, renderDataStudio and renderDataRibbonActions):
//! a row of tabs (Home, Rows & Columns, Transform, Add Column, Analyse in MicroParquet only, View, Share) and, under it, the
//! buttons and menus of the open tab. This module is the plain list (no drawing): what each tab holds, in order, with the
//! prototype's wording, and which command each item runs. `src/ui/v6/ribbon.rs` draws it.
//!
//! Items the prototype has that the app does not do yet are listed as [`Act::Later`]: they are drawn, dimmed, with a note
//! that says so, and never pretend to work.

use crate::commands::CommandId as I;
use crate::commands::CommandId;

/// The tabs of the ribbon, in drawing order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum RibbonTab {
    #[default]
    Home,
    RowsColumns,
    Transform,
    AddColumn,
    /// MicroParquet only: the banking tools.
    Analyse,
    View,
    Share,
}

impl RibbonTab {
    pub fn label(self) -> &'static str {
        match self {
            RibbonTab::Home => "Home",
            RibbonTab::RowsColumns => "Rows & Columns",
            RibbonTab::Transform => "Transform",
            RibbonTab::AddColumn => "Add Column",
            RibbonTab::Analyse => "Analyse",
            RibbonTab::View => "View",
            RibbonTab::Share => "Share",
        }
    }

    /// The tabs of this edition: Analyse only where the banking tools are built in.
    pub fn all() -> Vec<RibbonTab> {
        let mut v = vec![RibbonTab::Home, RibbonTab::RowsColumns, RibbonTab::Transform, RibbonTab::AddColumn];
        if cfg!(feature = "banking") {
            v.push(RibbonTab::Analyse);
        }
        v.extend([RibbonTab::View, RibbonTab::Share]);
        v
    }
}

/// Why an item is dimmed: what it waits for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Later {
    /// In the prototype, not built in the app yet.
    NotBuilt,
    /// The prototype has it, but the app has no error cells to remove.
    NoErrorCells,
}

impl Later {
    pub fn note(self) -> &'static str {
        match self {
            Later::NotBuilt => "Not in the app yet: this is in the v6 design and still to be built.",
            Later::NoErrorCells => "This app has no error cells: a value that cannot be read is left blank and listed in the load problems. Use Filter rows to remove blanks.",
        }
    }
}

/// What a button or menu line does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Cmd(CommandId),
    /// Several commands one after the other (Parquet: set the compression, then export).
    Cmds(&'static [CommandId]),
    Later(Later),
}

/// How a button looks (prototype classes): pv-btn-xs, pv-btn-primary, or the accent outline of ⚡ Quick Analytics.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Plain,
    Primary,
    Accent,
}

/// The width of a menu (popMenu's `w`): 230 unless the prototype gives another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuSize {
    Standard,
    Analyse,
    Macros,
    ExportTabs,
}

/// One line of a ribbon menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Line {
    Item(&'static str, Act),
    Sep,
}

/// One item of the action row.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Item {
    Button { label: &'static str, act: Act, style: Style },
    /// A button with " ▾" that opens a menu headed `title`.
    Menu { label: &'static str, title: &'static str, size: MenuSize, lines: Vec<Line>, style: Style },
    /// "Round ▾": the Round menu (mode and decimal places).
    Round,
    /// A thin line between two groups.
    Sep,
    /// The small "MicroParquet only" badge.
    Badge(&'static str),
    /// A check box (Quality, Distribution, Formula Bar).
    Check { label: &'static str, act: Act },
    /// The grid's own zoom (− 100% +).
    GridZoom,
}

pub const ROUND_LABEL: &str = "Round \u{25be}";
pub const ROUND_TITLE: &str = "Round the selected column";
pub const ROUND_PLACES: &str = "Decimal places";
pub const ROUND_CANCEL: &str = "Cancel";
pub const ROUND_APPLY: &str = "Apply";
pub const ROUND_NO_COLUMN: &str = "Click the heading of a number column first: Round works on the selected column.";
pub const TEXT_NUMBER_NO_COLUMN: &str = "Click the heading of a text column first: Text \u{2192} number works on the selected column.";
/// v6 G3a: Trim & Clean, UPPERCASE and Check total with no column selected.
pub const TEXT_STEP_NO_COLUMN: &str = "Click the heading of a text column first: Trim & Clean and UPPERCASE work on the selected column.";
pub const CHECK_TOTAL_NO_COLUMN: &str = "Click the heading of a number column first: Check total works on the selected column.";
pub const FILL_DOWN_NO_COLUMN: &str = "Click a column heading first: Fill Down works on the selected column.";
pub const GRID_ZOOM: &str = "Grid Zoom";
pub const GRID_ZOOM_TIP: &str = "Zoom Data Grid Only (50%\u{2013}150%)";
pub const GRID_ZOOM_STEPS: [u32; 7] = [50, 65, 75, 85, 100, 125, 150];
pub const ANALYSE_BADGE: &str = "MicroParquet only";

fn b(label: &'static str, id: CommandId) -> Item {
    Item::Button { label, act: Act::Cmd(id), style: Style::Plain }
}

fn primary(label: &'static str, id: CommandId) -> Item {
    Item::Button { label, act: Act::Cmd(id), style: Style::Primary }
}

fn later(label: &'static str) -> Item {
    Item::Button { label, act: Act::Later(Later::NotBuilt), style: Style::Plain }
}

fn menu(label: &'static str, title: &'static str, size: MenuSize, lines: Vec<Line>) -> Item {
    Item::Menu { label, title, size, lines, style: Style::Plain }
}

fn cmd(label: &'static str, id: CommandId) -> Line {
    Line::Item(label, Act::Cmd(id))
}


/// The items of a tab, in drawing order, with the prototype's wording.
pub fn items(tab: RibbonTab) -> Vec<Item> {
    match tab {
        RibbonTab::Home => vec![
            b("Open\u{2026}", I::OpenFile),
            later("\u{21bb} Refresh"),
            b("Columns & types\u{2026}", I::ColumnsTypes),
            later("Parameters"),
            Item::Sep,
            b("Merge (Join)", I::JoinTabs),
            b("Append (Stack)", I::AppendTabs),
            b("Stack files\u{2026}", I::Stack),
            b("Batch\u{2026}", I::Batch),
        ],
        RibbonTab::RowsColumns => vec![
            b("Filter rows\u{2026}", I::Filter),
            b("Sort rows\u{2026}", I::Sort),
            primary("Columns\u{2026}", I::Columns),
            Item::Sep,
            menu(
                "Keep / remove rows \u{25be}",
                "Keep / remove rows",
                MenuSize::Standard,
                vec![
                    cmd("Remove blank rows", I::RemoveBlankRows),
                    cmd("Remove duplicate rows", I::RemoveDuplicates),
                    Line::Item("Remove rows with errors", Act::Later(Later::NoErrorCells)),
                    Line::Sep,
                    cmd("Keep top N rows\u{2026}", I::KeepTopRows),
                    cmd("Keep bottom N rows\u{2026}", I::KeepBottomRows),
                    cmd("Keep a range of rows\u{2026}", I::KeepRowRange),
                ],
            ),
            b("Use first row as headers", I::PromoteHeaders),
        ],
        RibbonTab::Transform => vec![
            b("Group By", I::Pivot),
            b("Unpivot", I::Unpivot),
            b("Fill Down", I::FillDown),
            b("Detect Types", I::DetectTypes),
            Item::Sep,
            b("Trim & Clean", I::TrimClean),
            b("UPPERCASE", I::Uppercase),
            b("Clean line breaks", I::CleanBreaks),
            b("Split date", I::SplitDate),
            b("Text \u{2192} number", I::TextToNumber),
            b("Check total\u{2026}", I::CheckTotal),
            b("Split Column", I::SplitColumn),
            Item::Round,
            b("Normalise names", I::Normaliser),
        ],
        RibbonTab::AddColumn => vec![
            primary("fx Calculated Column", I::CalcColumn),
            b("IF/ELSE Conditional", I::Conditional),
            later("Column from Examples"),
            b("Bin / Bucket", I::BinColumn),
            b("Index Column", I::IndexColumn),
            b("Duplicate Column", I::DuplicateColumn),
            b("Date Parts", I::SplitDate),
            b("Window / Rank", I::WindowColumn),
        ],
        RibbonTab::Analyse => analyse_items(),
        RibbonTab::View => view_items(),
        RibbonTab::Share => vec![
            Item::Menu {
                label: "Export table \u{25be}",
                title: "Export this table",
                size: MenuSize::Standard,
                lines: export_table_lines(),
                style: Style::Primary,
            },
            menu(
                "Export tabs \u{25be}",
                "Export several tabs",
                MenuSize::ExportTabs,
                vec![cmd("PDF report of the open tabs", I::ExportPdf), cmd("Excel workbook, a sheet per tab", I::ExportXlsx), cmd("Split export: a file per value of a column\u{2026}", I::ExportSplit)],
            ),
            b("Copy table", I::CopyTable),
            Item::Sep,
            menu(
                "Macros \u{25be}",
                "Macros (saved steps)",
                MenuSize::Macros,
                vec![
                    cmd("Save steps as a macro\u{2026}", I::SaveMacro),
                    cmd("Load macro on this tab\u{2026}", I::LoadMacro),
                    cmd("Load macro into a new tab\u{2026}", I::LoadMacroNewTab),
                    Line::Sep,
                    cmd("Saved tool runs\u{2026}", I::SavedRuns),
                ],
            ),
            b("Python code", I::PythonExport),
        ],
    }
}

fn export_table_lines() -> Vec<Line> {
    #[allow(unused_mut)]
    let mut v = vec![
        Line::Item("Parquet: archive (Zstd)", Act::Cmds(&[I::ParquetArchive, I::ExportParquet])),
        Line::Item("Parquet: Power BI (Snappy)", Act::Cmds(&[I::ParquetSnappy, I::ExportParquet])),
        cmd("CSV", I::ExportCsv),
        cmd("Excel (.xlsx)", I::ExportXlsx),
    ];
    #[cfg(feature = "banking")]
    v.push(cmd("CL-1 workbook (Excel)", I::ExportCl1));
    v
}

/// View: the editors, Quick Analytics and Query Dependencies, the grid's check boxes and its zoom. The chart side panel and
/// Send to report (the old Data toolbar's last group, not in the prototype) are kept at the end so nothing is lost.
fn view_items() -> Vec<Item> {
    let mut v = vec![
        primary("SQL Editor", I::SqlEditor),
        primary("Python Editor", I::PythonEditor),
        b("Advanced Step Editor", I::StepEditor),
        Item::Sep,
    ];
    if cfg!(feature = "banking") {
        v.push(Item::Button { label: "\u{26a1} Quick Analytics", act: Act::Cmd(I::QuickAnalytics), style: Style::Accent });
    } else {
        // Pivotry has no Analyse tab: the data checks and the variance tools sit with Quick Analytics
        v.push(Item::Menu {
            label: "\u{26a1} Quick Analytics \u{25be}",
            title: "Quick Analytics",
            size: MenuSize::Standard,
            lines: vec![
                cmd("Diagnostics drawer", I::QuickAnalytics),
                cmd("Analytics panel", I::ToggleAnalytics),
                Line::Sep,
                cmd("Data-quality scorecard\u{2026}", I::DqScorecard),
                cmd("MoM variance and commentary\u{2026}", I::MomVariance),
                cmd("Top movers\u{2026}", I::TopMovers),
                cmd("Report packs: build and run\u{2026}", I::Packs),
                Line::Sep,
                cmd("Saved tool runs\u{2026}", I::SavedRuns),
            ],
            style: Style::Accent,
        });
    }
    v.extend([
        b("Query Dependencies", I::GoModel),
        Item::Sep,
        Item::Check { label: "Quality", act: Act::Later(Later::NotBuilt) },
        Item::Check { label: "Distribution", act: Act::Later(Later::NotBuilt) },
        Item::Check { label: "Formula Bar", act: Act::Later(Later::NotBuilt) },
        Item::Sep,
        Item::GridZoom,
        Item::Sep,
        b("Chart panel", I::ToggleChart),
    ]);
    if cfg!(feature = "banking") {
        // v6 V1: MicroParquet reached it from the old Visuals toolbar (Pivotry has it under Quick Analytics)
        v.push(b("Analytics panel", I::ToggleAnalytics));
    }
    v.extend([
        // v6 V1: these were in the old Visuals toolbar's Visualise menu
        b("Chart this result", I::ChartThis),
        b("Open saved chart", I::ChartOpenSaved),
        b("Send to report", I::SendToReport),
    ]);
    v
}

/// Analyse (MicroParquet): the badge, one menu per group of banking tools, and Saved tool runs.
fn analyse_items() -> Vec<Item> {
    #[allow(unused_mut)]
    let mut v = vec![Item::Badge(ANALYSE_BADGE)];
    #[cfg(feature = "banking")]
    {
        let m = |label: &'static str, title: &'static str, lines: Vec<Line>| menu(label, title, MenuSize::Analyse, lines);
        v.push(m(
            "Treasury & ALM \u{25be}",
            "Treasury & ALM",
            vec![
                cmd("Maturity bucketer\u{2026}", I::Buckets),
                cmd("Liquidity gap ladder\u{2026}", I::GapLadder),
                cmd("IRRBB cash-flow ladder\u{2026}", I::IrrbbLadder),
                cmd("IRRBB six scenarios\u{2026}", I::IrrbbSix),
                cmd("LCR / NSFR from GL balances\u{2026}", I::Liquidity),
                cmd("Behaviour profile\u{2026}", I::BehaviourProfile),
                cmd("Rate profile (rate bands)\u{2026}", I::RateProfile),
                cmd("Interest rate shock / \u{394}NII\u{2026}", I::RateShock),
                cmd("Duration, DV01 and \u{394}EVE\u{2026}", I::Duration),
                cmd("FTP yield curve mapper\u{2026}", I::Ftp),
                cmd("Yield curves (dated FTP curves)\u{2026}", I::YieldCurves),
            ],
        ));
        v.push(m(
            "Loans & credit \u{25be}",
            "Loans & credit",
            vec![
                cmd("Classified-loan provision and BFP\u{2026}", I::Provision),
                cmd("Classify by overdue\u{2026}", I::ClassifyOverdue),
                cmd("IFRS 9 ECL\u{2026}", I::IfrsEcl),
                cmd("CL-1 summary\u{2026}", I::Cl1Summary),
                cmd("CL migration matrix\u{2026}", I::ClMigration),
                cmd("Limit utilisation\u{2026}", I::Limits),
            ],
        ));
        v.push(m("Islamic window \u{25be}", "Islamic window", vec![cmd("Mudaraba profit distribution\u{2026}", I::Mudaraba)]));
        v.push(m(
            "Reports \u{25be}",
            "Reports",
            vec![
                cmd("Report packs: build and run\u{2026}", I::Packs),
                cmd("Top movers\u{2026}", I::TopMovers),
                cmd("MoM variance and commentary\u{2026}", I::MomVariance),
                cmd("Reconcile two files\u{2026}", I::Reconcile),
            ],
        ));
        v.push(m("Data checks \u{25be}", "Data checks", vec![cmd("Core banking dirty-data auditor\u{2026}", I::Audit), cmd("Data-quality scorecard\u{2026}", I::DqScorecard)]));
        v.push(b("Saved tool runs\u{2026}", I::SavedRuns));
    }
    v
}

/// The buttons at the right end of the tab row: the filter bar, the sources pane and the Steps & Column panel.
pub const SIDE_TOGGLES: [(&str, Act); 3] = [("Filter Bar", Act::Cmd(I::ToggleFilterBar)), ("Sources", Act::Cmd(I::ToggleSources)), ("Steps & Column", Act::Cmd(I::TogglePanel))];

fn acts_of(item: &Item) -> Vec<Act> {
    match item {
        Item::Button { act, .. } | Item::Check { act, .. } => vec![*act],
        Item::Menu { lines, .. } => lines
            .iter()
            .filter_map(|l| match l {
                Line::Item(_, a) => Some(*a),
                Line::Sep => None,
            })
            .collect(),
        Item::Round => vec![Act::Cmd(I::Round)],
        Item::Sep | Item::Badge(_) | Item::GridZoom => Vec::new(),
    }
}

/// Every command the ribbon reaches (its tabs, menus and the tab row's buttons).
pub fn reachable_commands() -> Vec<CommandId> {
    let mut acts: Vec<Act> = RibbonTab::all().into_iter().flat_map(|t| items(t).iter().flat_map(acts_of).collect::<Vec<_>>()).collect();
    acts.extend(SIDE_TOGGLES.iter().map(|(_, a)| *a));
    let mut v = Vec::new();
    for a in acts {
        match a {
            Act::Cmd(id) => v.push(id),
            Act::Cmds(ids) => v.extend_from_slice(ids),
            Act::Later(_) => {}
        }
    }
    v
}

/// The tab that holds a command (the first one, in tab order): Ctrl+K opens it, so the person sees where the command lives.
pub fn tab_of(id: CommandId) -> Option<RibbonTab> {
    RibbonTab::all().into_iter().find(|t| items(*t).iter().any(|i| acts_of(i).iter().any(|a| matches!(a, Act::Cmd(c) if *c == id) || matches!(a, Act::Cmds(ids) if ids.contains(&id)))))
}

/// Every label drawn on the ribbon that waits for later work (the report to the owner lists them).
pub fn later_labels() -> Vec<&'static str> {
    let mut v = Vec::new();
    for t in RibbonTab::all() {
        for i in items(t) {
            match i {
                Item::Button { label, act: Act::Later(_), .. } | Item::Check { label, act: Act::Later(_) } => v.push(label),
                Item::Menu { lines, .. } => v.extend(lines.iter().filter_map(|l| match l {
                    Line::Item(label, Act::Later(_)) => Some(*label),
                    _ => None,
                })),
                Item::GridZoom => v.push(GRID_ZOOM),
                _ => {}
            }
        }
    }
    v.extend(SIDE_TOGGLES.iter().filter(|(_, a)| matches!(a, Act::Later(_))).map(|(l, _)| *l));
    v
}

/// How a person makes a step of each kind (by its saved name) from the ribbon: the command that makes it. `None` for a kind no
/// person makes (`Unavailable`: a step another edition saved). A kind missing here fails the D1 test, so a new step kind must
/// get a way in.
pub fn step_kind_command(kind: &str) -> Option<CommandId> {
    Some(match kind {
        "SelectAndReorderColumns" | "RenameColumn" => I::Columns,
        "ConvertToNumber" => I::TextToNumber,
        "FilterRows" | "FilterGroup" => I::Filter,
        // a step is turned off and on in the Steps & Column panel
        "Skipped" => I::TogglePanel,
        "SortRows" => I::Sort,
        "ConditionalColumn" => I::Conditional,
        "MathFormula" => I::CalcColumn,
        "NormalizeEntity" => I::Normaliser,
        "CleanLineBreaks" => I::CleanBreaks,
        // Group By makes pivot steps; the old Group/Pivot kind is only edited
        "GroupByPivot" | "PivotTable" => I::Pivot,
        "SqlQuery" => I::SqlEditor,
        "PythonScript" => I::PythonEditor,
        "SplitDate" => I::SplitDate,
        "RoundColumn" => I::Round,
        "ChangeCase" => I::Uppercase,
        "TrimText" => I::TrimClean,
        "CheckTotal" => I::CheckTotal,
        // a formula column is written in the step log editor
        "FormulaColumn" => I::StepEditor,
        "RemoveBlankRows" => I::RemoveBlankRows,
        "RemoveDuplicateRows" => I::RemoveDuplicates,
        "KeepRows" => I::KeepTopRows,
        "PromoteHeaders" => I::PromoteHeaders,
        "Unpivot" => I::Unpivot,
        "FillDown" => I::FillDown,
        "ConvertToDate" => I::DetectTypes,
        "SplitColumn" => I::SplitColumn,
        "BinColumn" => I::BinColumn,
        "IndexColumn" => I::IndexColumn,
        "DuplicateColumn" => I::DuplicateColumn,
        "WindowColumn" => I::WindowColumn,
        #[cfg(feature = "banking")]
        "MaturityBucket" => I::Buckets,
        #[cfg(feature = "banking")]
        "RateBand" => I::RateProfile,
        #[cfg(feature = "banking")]
        "RateShockSim" => I::RateShock,
        #[cfg(feature = "banking")]
        "FtpCurveMap" => I::Ftp,
        #[cfg(feature = "banking")]
        "BankingHygieneAudit" => I::Audit,
        #[cfg(feature = "banking")]
        "DurationAnalysis" => I::Duration,
        #[cfg(feature = "banking")]
        "LoanClassificationProvision" => I::Provision,
        #[cfg(feature = "banking")]
        "LoanLimitUtilization" => I::Limits,
        #[cfg(feature = "banking")]
        "IfrsEcl" => I::IfrsEcl,
        #[cfg(feature = "banking")]
        "ClassifyOverdue" => I::ClassifyOverdue,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_kind_is_reached_from_the_ribbon() {
        let reach = reachable_commands();
        let kinds = crate::models::step_kind_names();
        // 26 kinds in MicroParquet (the plan's count) and 16 in Pivotry, plus the Python step (v6 P2) and the case, trim,
        // formula column and check total steps (v6 G3a); `Unavailable` (another edition's step) is made by no one
        assert_eq!(kinds.len(), if cfg!(feature = "banking") { 43 } else { 33 }, "{kinds:?}");
        for k in kinds {
            let id = step_kind_command(k).unwrap_or_else(|| panic!("step kind {k} has no way in from the ribbon"));
            assert!(reach.contains(&id), "step kind {k}: {id:?} is not on the ribbon");
        }
    }

    #[test]
    fn tabs_match_the_prototype() {
        let names: Vec<&str> = RibbonTab::all().iter().map(|t| t.label()).collect();
        if cfg!(feature = "banking") {
            assert_eq!(names, ["Home", "Rows & Columns", "Transform", "Add Column", "Analyse", "View", "Share"]);
        } else {
            assert_eq!(names, ["Home", "Rows & Columns", "Transform", "Add Column", "View", "Share"]);
        }
        assert_eq!(tab_of(I::Round), Some(RibbonTab::Transform));
        assert_eq!(tab_of(I::OpenFile), Some(RibbonTab::Home));
        assert_eq!(tab_of(I::ExportParquet), Some(RibbonTab::Share));
    }
}
