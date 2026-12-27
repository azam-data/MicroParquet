//! The workspace (UI revamp, Phase 10): the three views of one open project (Report, Data, Model), which commands belong
//! to which workflow, what each view's toolbar offers, how far the model's set-up has got, the relationship diagram and
//! the hints an empty screen gives. All of it is plain logic (no drawing), so it is tested without a window.

use crate::commands::{self as cmds, CommandGroup, CommandId};

// ------------------------------------------------------------------------------------------------- the views

/// The three views of the window, switched by the rail on the left. They are views of one project: the pivots, charts and
/// dashboards all read the same loaded data.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum View {
    Report,
    Dashboard,
    #[default]
    Data,
    Model,
}

impl View {
    pub const ALL: [View; 4] = [View::Report, View::Dashboard, View::Data, View::Model];

    /// The word on the rail and in `settings.json`.
    pub fn label(self) -> &'static str {
        match self {
            View::Report => "Report",
            View::Dashboard => "Dashboard",
            View::Data => "Data",
            View::Model => "Model",
        }
    }

    /// What the view is for, in one line (the rail's hover text).
    pub fn purpose(self) -> &'static str {
        match self {
            View::Report => "Pivots, charts and saved views",
            View::Dashboard => "Pages of charts, tables, KPI cards, text and pictures, shown as one board and exported to HTML, PowerPoint and PDF",
            View::Data => "Source files, steps, SQL, column details and single-table banking tools",
            View::Model => "Relationships, key check, calendar, as-of date and measures",
        }
    }

    /// The view named in `settings.json`; an unknown name is `None` (the default view is used).
    pub fn from_name(name: &str) -> Option<View> {
        View::ALL.iter().copied().find(|v| v.label().eq_ignore_ascii_case(name.trim()))
    }
}

/// Which view's tab strip a tab is listed in. Data lists every table tab (a pivot is a table with a pivot step, and its steps
/// are edited there); Report lists the chart tabs, the pivot tabs and the tabs sent to the report. A chart tab has no data of its own.
pub fn tab_in_view(view: View, chart_tab: bool, pivot_tab: bool, sent_to_report: bool) -> bool {
    match view {
        View::Data => !chart_tab,
        View::Report => chart_tab || pivot_tab || sent_to_report,
        View::Model | View::Dashboard => false,
    }
}

/// The view a command works in. Running it from Ctrl+K switches there first. `None`: it works wherever you are (or it is
/// about the project and the app, not a table).
pub fn home_view(id: CommandId) -> Option<View> {
    use CommandId as I;
    match id {
        I::Dashboard => Some(View::Dashboard),
        I::ModelSetup | I::ModelLinks | I::ModelKeyCheck | I::ModelCalendar | I::ModelAsOf | I::ModelMeasures => Some(View::Model),
        _ if cmds::adds_step_to_active_tab(id) && id != I::Pivot => Some(View::Data),
        I::OpenFile
        | I::DirectConvert
        | I::Batch
        | I::Stack
        | I::SplitTables
        | I::SaveMacro
        | I::LoadMacro
        | I::LoadMacroNewTab
        | I::Conditional
        | I::Normaliser
        | I::CleanBreaks
        | I::JoinTabs
        | I::CopyTable
        | I::DqScorecard
        | I::MomVariance
        | I::TopMovers
        | I::Packs
        | I::SavedRuns
        | I::SqlEditor
        | I::PythonEditor => Some(View::Data),
        #[cfg(feature = "banking")]
        I::GapLadder
        | I::IrrbbLadder
        | I::IrrbbSix
        | I::Liquidity
        | I::BehaviourProfile
        | I::RateShock
        | I::YieldCurves
        | I::Cl1Summary
        | I::Reconcile
        | I::ClMigration
        | I::Audit
        | I::Mudaraba => Some(View::Data),
        _ => None,
    }
}

// ------------------------------------------------------------------------------------------------- workflow names

/// The workflow a command is listed under in the search (the small tag at the right of each result).
pub fn workflow_of(id: CommandId) -> &'static str {
    use CommandId as I;
    let Some(c) = cmds::command(id) else { return "" };
    match id {
        I::OpenFile | I::DirectConvert | I::Batch | I::Stack | I::SaveMacro | I::LoadMacro | I::LoadMacroNewTab | I::StepEditor | I::Undo | I::Redo | I::SqlEditor | I::PythonEditor => "Data",
        I::PythonExport => "Share",
        I::SavedRuns | I::Pivot | I::DqScorecard => "Analyse",
        #[cfg(feature = "banking")]
        I::Audit => "Analyse",
        I::ToggleChart => "Visualise",
        I::Settings | I::TogglePanel => "Settings",
        I::GoHome | I::GoData | I::GoModel | I::GoMeasures | I::GoPivots | I::GoVisuals | I::GoKpis | I::GoDashboard | I::GoReport | I::GoSlides | I::AutoExplore | I::SendToReport | I::ToggleAnalytics | I::QuickAnalytics => "Workspace",
        _ => match c.group {
            CommandGroup::File => "File",
            CommandGroup::Edit | CommandGroup::Transform => "Data",
            CommandGroup::Banking => "Analyse",
            CommandGroup::Charts => "Visualise",
            CommandGroup::Export => "Share",
            CommandGroup::View => "Settings",
            CommandGroup::Help => "Help",
            CommandGroup::Model => "Model",
            CommandGroup::Workspace => "Workspace",
        },
    }
}

// ------------------------------------------------------------------------------------------------- the bar

/// The label of the top bar's Projects menu.
pub const PROJECT_MENU_LABEL: &str = "Projects";
/// What the Projects menu lists, in order; a line separates the groups.
pub const PROJECT_MENU: &[&[CommandId]] = &[
    &[CommandId::ProjectNew, CommandId::ProjectOpen, CommandId::ProjectRecent, CommandId::ProjectSave, CommandId::ProjectSaveAs, CommandId::ProjectViewerCopy, CommandId::ProjectClose, CommandId::ProjectNextMonth],
    &[CommandId::DirectConvert],
    &[CommandId::Quit],
];

/// v6 S1: the commands of the top bar: the Projects menu, Save, Undo and Redo, the theme and Settings.
pub fn shell_top_bar_commands() -> Vec<CommandId> {
    let mut v: Vec<CommandId> = PROJECT_MENU.concat();
    v.extend([CommandId::ProjectSave, CommandId::Undo, CommandId::Redo, CommandId::ToggleTheme, CommandId::Settings, CommandId::About]);
    v
}

/// v6 M1: the set-up commands the Model page reaches: New Connection and the link cards (Links), Open key check…, Calendar set-up…,
/// the as-of box and the six set-up steps (each opens its step), Step-by-step set-up….
/// v6 V1: the commands the Visuals page's toolbar and inspector reach (its Export menu and "More charts…", the gallery).
pub const VISUALS_PAGE_COMMANDS: [CommandId; 6] = [CommandId::ExportChartHtml, CommandId::ExportChartXlsx, CommandId::ExportTabPptx, CommandId::ChartBook, CommandId::ChartNew, CommandId::DesignGallery];
pub const MODEL_PAGE_COMMANDS: [CommandId; 6] = [CommandId::ModelSetup, CommandId::ModelLinks, CommandId::ModelKeyCheck, CommandId::ModelCalendar, CommandId::ModelAsOf, CommandId::ModelMeasures];

/// The nine rail pages as commands, in rail order (v6 S4: the search can take you to every page).
pub const GO_COMMANDS: [CommandId; 10] = [
    CommandId::GoHome,
    CommandId::GoData,
    CommandId::GoModel,
    CommandId::GoMeasures,
    CommandId::GoPivots,
    CommandId::GoVisuals,
    CommandId::GoKpis,
    CommandId::GoDashboard,
    CommandId::GoReport,
    CommandId::GoSlides,
];

/// R7: every command a person reaches in the new shell without Ctrl+K: the page toolbars and their menus, the top bar,
/// the rail, and the Settings dialog (the units, zoom and display commands that never had a button).
pub fn shell_reachable_commands() -> Vec<CommandId> {
    let mut v: Vec<CommandId> = shell_top_bar_commands();
    v.extend(GO_COMMANDS);
    // "Dashboard…" opens the Dashboard page, as the rail's Dashboard does (v6 V1: it was in the old Visuals Share menu)
    v.push(CommandId::Dashboard);
    v.extend([CommandId::ImportPdf, CommandId::AutoExplore, CommandId::WhatsNew]);
    v.extend_from_slice(SETTINGS_ONLY);
    v.extend(crate::ribbon::reachable_commands());
    v.extend(MODEL_PAGE_COMMANDS);
    v.extend(VISUALS_PAGE_COMMANDS);
    v
}

/// Commands that have no button or menu entry: they are found with Ctrl+K and set in the Settings dialog (Units & numbers, Display).
pub const SETTINGS_ONLY: &[CommandId] = &[
    CommandId::ScaleCrore,
    CommandId::ScaleLakh,
    CommandId::ScaleMillion,
    CommandId::ScaleThousand,
    CommandId::ScaleBillion,
    CommandId::ScalePlain,
    CommandId::ScaleRaw,
    CommandId::DecimalsUp,
    CommandId::DecimalsDown,
    CommandId::ZoomIn,
    CommandId::ZoomOut,
    CommandId::ZoomReset,
    CommandId::ZoomSetDefault,
    CommandId::TogglePanel,
    CommandId::ToggleSummary,
    CommandId::SortLists,
    CommandId::CalendarSettings,
    CommandId::HouseColours,
];

// ------------------------------------------------------------------------------------------------- settings

/// The list on the left of the Settings dialog.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum SettingsSection {
    #[default]
    Display,
    Units,
    Calendar,
    AsOf,
    Colours,
    SortLists,
    Toolbar,
    /// v6 S3: which program this is (read-only: the edition is chosen when the app is built).
    Edition,
    /// Assistant, Python packages and Design kit (they were in the gear's menu until 27 Dec).
    Tools,
    About,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 10] = [
        SettingsSection::Display,
        SettingsSection::Units,
        SettingsSection::Calendar,
        SettingsSection::AsOf,
        SettingsSection::Colours,
        SettingsSection::SortLists,
        SettingsSection::Toolbar,
        SettingsSection::Edition,
        SettingsSection::Tools,
        SettingsSection::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsSection::Display => "Display",
            SettingsSection::Units => "Units",
            SettingsSection::Calendar => "Calendar",
            SettingsSection::AsOf => "As-of date",
            SettingsSection::Colours => "House colours",
            SettingsSection::SortLists => "Sort lists",
            SettingsSection::Toolbar => "Toolbar & panels",
            SettingsSection::Edition => "Edition",
            SettingsSection::Tools => "Tools & help",
            SettingsSection::About => "About",
        }
    }
}

// ------------------------------------------------------------------------------------------------- model set-up

/// The steps of the model's set-up, in the order to do them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ModelStep {
    Tables,
    Links,
    KeyCheck,
    Calendar,
    AsOf,
    Measures,
}

impl ModelStep {
    pub const ALL: [ModelStep; 6] = [ModelStep::Tables, ModelStep::Links, ModelStep::KeyCheck, ModelStep::Calendar, ModelStep::AsOf, ModelStep::Measures];

    pub fn label(self) -> &'static str {
        match self {
            ModelStep::Tables => "Tables",
            ModelStep::Links => "Links",
            ModelStep::KeyCheck => "Key check",
            ModelStep::Calendar => "Calendar",
            ModelStep::AsOf => "As-of date",
            ModelStep::Measures => "Measures",
        }
    }

    pub fn index(self) -> usize {
        ModelStep::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    pub fn next(self) -> Option<ModelStep> {
        ModelStep::ALL.get(self.index() + 1).copied()
    }

    pub fn previous(self) -> Option<ModelStep> {
        self.index().checked_sub(1).and_then(|i| ModelStep::ALL.get(i).copied())
    }
}

/// What the set-up has so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModelProgress {
    /// Open tabs that hold data (not chart tabs).
    pub tables: usize,
    pub links: usize,
    /// Links whose key check has run.
    pub checked: usize,
    /// Links that cannot be used (a tab is closed, a column is missing, duplicate keys).
    pub broken: usize,
    /// Links that work but leave some data keys unmatched.
    pub unmatched: usize,
    pub calendar: bool,
    pub as_of_chosen: bool,
    pub measures: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepState {
    Done,
    /// Still to do.
    Todo,
    /// Nothing is wrong, but the step is not needed to use the model.
    Optional,
    /// Done, with something to fix.
    Problem,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepInfo {
    pub step: ModelStep,
    pub state: StepState,
    /// One line for the status: "2 links", "2 problems", "Latest data date".
    pub note: String,
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", n, if n == 1 { one } else { many })
}

/// Each step's state and its one-line note.
pub fn model_steps(p: &ModelProgress) -> Vec<StepInfo> {
    let mut out = Vec::new();
    out.push(StepInfo {
        step: ModelStep::Tables,
        state: if p.tables > 0 { StepState::Done } else { StepState::Todo },
        note: if p.tables > 0 { plural(p.tables, "table open", "tables open") } else { "Open the files the model uses".to_string() },
    });
    out.push(StepInfo {
        step: ModelStep::Links,
        state: if p.links > 0 { StepState::Done } else { StepState::Todo },
        note: if p.links > 0 { plural(p.links, "link", "links") } else { "No links yet".to_string() },
    });
    let problems = p.broken + p.unmatched;
    out.push(StepInfo {
        step: ModelStep::KeyCheck,
        state: if p.links == 0 {
            StepState::Todo
        } else if problems > 0 {
            StepState::Problem
        } else if p.checked >= p.links {
            StepState::Done
        } else {
            StepState::Todo
        },
        note: if p.links == 0 {
            "Needs a link first".to_string()
        } else if problems > 0 {
            plural(problems, "problem", "problems")
        } else if p.checked >= p.links {
            "All keys match".to_string()
        } else {
            "Not run yet".to_string()
        },
    });
    out.push(StepInfo {
        step: ModelStep::Calendar,
        state: if p.calendar { StepState::Done } else { StepState::Todo },
        note: if p.calendar { "Shared calendar set".to_string() } else { "Needed for month and year comparisons".to_string() },
    });
    out.push(StepInfo {
        step: ModelStep::AsOf,
        state: if p.calendar { StepState::Done } else { StepState::Optional },
        note: if p.as_of_chosen { "Date chosen".to_string() } else { "Latest data date".to_string() },
    });
    out.push(StepInfo {
        step: ModelStep::Measures,
        state: if p.measures > 0 { StepState::Done } else { StepState::Optional },
        note: if p.measures > 0 { plural(p.measures, "measure", "measures") } else { "Optional: yield, cost of funds, NIM".to_string() },
    });
    out
}

/// The step to open when the set-up is started from the Model view: the first that is not done (a problem counts as not done), else the last.
pub fn first_open_step(steps: &[StepInfo]) -> ModelStep {
    steps.iter().find(|s| matches!(s.state, StepState::Todo | StepState::Problem)).map(|s| s.step).unwrap_or(ModelStep::Measures)
}

// ------------------------------------------------------------------------------------------------- empty screens

/// What a button of an empty screen does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HintAction {
    Run(CommandId),
    /// A dashboard in the project (made when there is none).
    NewDashboard,
}

/// One suggestion on an empty screen: a card with a title, a line and a button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HintCard {
    pub title: &'static str,
    pub body: &'static str,
    pub button: &'static str,
    pub action: HintAction,
}

/// An empty screen: what is missing and the likely next steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub title: &'static str,
    pub line: &'static str,
    pub cards: Vec<HintCard>,
}

/// What the empty screen's text depends on.
#[derive(Clone, Copy, Debug, Default)]
pub struct HintState {
    /// Tabs of the Data view.
    pub data_tabs: usize,
}

fn card(title: &'static str, body: &'static str, button: &'static str, action: HintAction) -> HintCard {
    HintCard { title, body, button, action }
}

/// The hint of a view that has nothing to show. `None` when the view has something (no hint then).
pub fn empty_hint(view: View, s: HintState) -> Option<Hint> {
    match view {
        View::Data if s.data_tabs == 0 => Some(Hint {
            title: "No data yet",
            line: "Open a CSV or Parquet file to start. Everything you open here can feed pivots, charts and dashboards.",
            cards: vec![
                card(
                    "Open a file",
                    if crate::edition::HAS_BANKING {
                        "A CSV or Parquet file from the core banking system"
                    } else {
                        "A CSV, Excel, Parquet, or JSON file"
                    },
                    "Open file\u{2026}",
                    HintAction::Run(CommandId::OpenFile),
                ),
                card("Stack several files", "Months or branches in separate files, joined into one table", "Stack files\u{2026}", HintAction::Run(CommandId::Stack)),
                card("Convert a folder", "Many CSV files to Parquet in one go", "Batch convert\u{2026}", HintAction::Run(CommandId::Batch)),
            ],
        }),
        _ => None,
    }
}

/// R6: the Dashboard panel while no project is open (a dashboard is saved in a project).
pub fn dashboard_needs_project_hint() -> Hint {
    Hint {
        title: "Dashboards belong to a project",
        line: "Save the tables you have open as a project, or open one, and the dashboard is kept with it.",
        cards: vec![
            card("Save as a project", "Keeps the open tables, their steps and the dashboard in one file", "Save project\u{2026}", HintAction::Run(CommandId::ProjectSave)),
            card("Open a project", "A project saved earlier", "Open project\u{2026}", HintAction::Run(CommandId::ProjectOpen)),
        ],
    }
}

/// The empty dashboard: what to add first.
pub fn empty_dashboard_hint(chart_tabs: usize, pivot_tabs: usize) -> Hint {
    Hint {
        title: "Nothing on this dashboard yet",
        line: "Add a chart or table you already made, or start with a KPI card.",
        cards: vec![
            card("Chart tab", if chart_tabs == 0 { "No chart tab is open yet" } else { "Pick from the chart tabs that are open" }, "Add chart", HintAction::Run(CommandId::ChartNew)),
            card("Table", if pivot_tabs == 0 { "No pivot tab is open yet" } else { "Pick from the pivot tabs that are open" }, "Add table", HintAction::Run(CommandId::Pivot)),
            card("KPI card", "Control balance, NIM, ADR", "Add KPI", HintAction::NewDashboard),
        ],
    }
}

// ------------------------------------------------------------------------------------------------- the palette

/// The hint's rows for the empty search: the recent commands (those that exist), newest first, at most `n`.
pub fn recent_for_palette(recent: &[CommandId], n: usize) -> Vec<CommandId> {
    recent.iter().copied().filter(|id| cmds::command(*id).is_some()).take(n).collect()
}

// ------------------------------------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn views_have_names_that_round_trip() {
        for v in View::ALL {
            assert_eq!(View::from_name(v.label()), Some(v));
        }
        assert_eq!(View::from_name("data"), Some(View::Data));
        assert_eq!(View::from_name("nonsense"), None);
        assert_eq!(View::default(), View::Data);
    }

    #[test]
    fn a_tab_is_listed_where_it_belongs() {
        // (chart, pivot, sent) → Data, Report
        assert!(tab_in_view(View::Data, false, false, false) && !tab_in_view(View::Report, false, false, false));
        assert!(tab_in_view(View::Data, false, true, false) && tab_in_view(View::Report, false, true, false), "a pivot is in both");
        assert!(!tab_in_view(View::Data, true, false, false) && tab_in_view(View::Report, true, false, false), "a chart tab is in the report only");
        assert!(tab_in_view(View::Data, false, false, true) && tab_in_view(View::Report, false, false, true), "a table sent to the report is in both");
        assert!(!tab_in_view(View::Model, false, true, true));
    }

    #[test]
    fn a_command_runs_in_its_view() {
        #[cfg(feature = "banking")]
        assert_eq!(home_view(CommandId::GapLadder), Some(View::Data));
        assert_eq!(home_view(CommandId::MomVariance), Some(View::Data));
        assert_eq!(home_view(CommandId::Filter), Some(View::Data));
        assert_eq!(home_view(CommandId::Dashboard), Some(View::Dashboard));
        assert_eq!(home_view(CommandId::ModelKeyCheck), Some(View::Model));
        assert_eq!(home_view(CommandId::Quit), None);
        assert_eq!(home_view(CommandId::Pivot), None, "a pivot is made from wherever you are");
        assert_eq!(home_view(CommandId::ChartNew), None, "a chart is made from the table you are on; the view follows the new chart tab");
    }

    #[test]
    fn every_command_has_a_workflow_and_the_new_names_are_the_five() {
        let names: HashSet<&str> = cmds::COMMANDS.iter().map(|c| workflow_of(c.id)).collect();
        for n in ["File", "Data", "Analyse", "Visualise", "Share", "Settings", "Help", "Model", "Workspace"] {
            assert!(names.contains(n), "no command under {n}");
        }
        assert!(!names.contains(""), "a command without a workflow");
        #[cfg(feature = "banking")]
        assert_eq!(workflow_of(CommandId::GapLadder), "Analyse");
        assert_eq!(workflow_of(CommandId::MomVariance), "Analyse");
        assert_eq!(workflow_of(CommandId::Pivot), "Analyse");
        assert_eq!(workflow_of(CommandId::ExportCsv), "Share");
        assert_eq!(workflow_of(CommandId::Filter), "Data");
        assert_eq!(workflow_of(CommandId::ChartNew), "Visualise");
    }

    #[test]
    fn the_model_steps_say_what_is_done_and_what_is_wrong() {
        let none = model_steps(&ModelProgress::default());
        assert_eq!(none.len(), 6);
        assert_eq!(none[0].state, StepState::Todo);
        assert_eq!(first_open_step(&none), ModelStep::Tables);
        let p = ModelProgress { tables: 3, links: 2, checked: 2, broken: 1, unmatched: 1, calendar: false, as_of_chosen: false, measures: 0 };
        let s = model_steps(&p);
        assert_eq!(s[1].state, StepState::Done);
        assert_eq!((s[2].state.clone(), s[2].note.as_str()), (StepState::Problem, "2 problems"));
        assert_eq!(s[3].state, StepState::Todo);
        assert_eq!(s[4].state, StepState::Optional);
        assert_eq!(first_open_step(&s), ModelStep::KeyCheck, "the first step that needs work, a problem included");
        let ok = ModelProgress { tables: 3, links: 2, checked: 2, broken: 0, unmatched: 0, calendar: true, as_of_chosen: false, measures: 1 };
        let s = model_steps(&ok);
        assert!(s.iter().all(|i| i.state == StepState::Done), "{s:?}");
        assert_eq!(s[2].note, "All keys match");
        assert_eq!(s[4].note, "Latest data date");
        // a key check that has not run is still to do
        let unchecked = ModelProgress { tables: 2, links: 1, checked: 0, ..Default::default() };
        assert_eq!(model_steps(&unchecked)[2].state, StepState::Todo);
    }

    #[test]
    fn steps_move_back_and_next() {
        assert_eq!(ModelStep::Tables.previous(), None);
        assert_eq!(ModelStep::Tables.next(), Some(ModelStep::Links));
        assert_eq!(ModelStep::KeyCheck.previous(), Some(ModelStep::Links));
        assert_eq!(ModelStep::Measures.next(), None);
    }

    #[test]
    fn each_empty_view_says_what_to_do_next_and_the_buttons_do_something() {
        let none = HintState::default();
        let data = empty_hint(View::Data, none).expect("an empty Data view has a hint");
        assert_eq!(data.cards.iter().map(|c| c.action).collect::<Vec<_>>(), vec![HintAction::Run(CommandId::OpenFile), HintAction::Run(CommandId::Stack), HintAction::Run(CommandId::Batch)]);
        assert!(empty_hint(View::Data, HintState { data_tabs: 1 }).is_none(), "a Data view with a table has no hint");
        assert!(empty_hint(View::Report, none).is_none(), "the Visuals and Report pages say it themselves");
        assert!(empty_hint(View::Dashboard, none).is_none(), "the Dashboard view has its own empty-page cards");
        assert!(empty_hint(View::Model, none).is_none(), "v6 M1: the Model page draws its tables and set-up, empty or not");
        for v in View::ALL {
            if let Some(h) = empty_hint(v, none) {
                assert!(!h.title.is_empty() && !h.line.is_empty() && h.cards.iter().all(|c| !c.button.is_empty() && !c.body.is_empty()));
            }
        }
        let dash = empty_dashboard_hint(3, 0);
        assert_eq!(dash.cards.len(), 3);
        assert_eq!(dash.cards[0].body, "Pick from the chart tabs that are open");
        assert_eq!(dash.cards[1].body, "No pivot tab is open yet");
    }

    #[test]
    fn the_empty_search_lists_only_commands_that_exist() {
        let r = recent_for_palette(&[CommandId::MomVariance, CommandId::Pivot, CommandId::ExportPdf, CommandId::Filter], 3);
        assert_eq!(r, vec![CommandId::MomVariance, CommandId::Pivot, CommandId::ExportPdf]);
    }
}
