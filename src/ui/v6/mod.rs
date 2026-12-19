//! v6 screens: one file per page, plus the shell's top bar. Screen code here only lays out and calls the app and the engine.

pub mod kpis;
pub mod pivots;
pub mod project_name;
pub mod rail;
pub mod top_bar;

/// v6 S1: the prototype's colour roles (Pivotry-v6.html, :root and html.dark), read from the one palette.
#[derive(Clone, Copy, Debug)]
pub struct ShellColours {
    pub surface: egui::Color32,
    /// --bg-elevated: the search box, the switches, the units button.
    pub elevated: egui::Color32,
    /// --bg-hover.
    pub hover: egui::Color32,
    pub border: egui::Color32,
    pub border_strong: egui::Color32,
    pub text: egui::Color32,
    pub text2: egui::Color32,
    pub muted: egui::Color32,
    pub accent: egui::Color32,
    pub accent_soft: egui::Color32,
    pub warn: egui::Color32,
    pub warn_soft: egui::Color32,
    /// --shadow-sm (the active switch button).
    pub shadow: egui::Color32,
}

pub fn shell_colours(dark: bool) -> ShellColours {
    use crate::ui::theme::rgb;
    let p = micro_parquet::design::active_palette(dark);
    ShellColours {
        surface: rgb(p.surfaces.surface),
        elevated: rgb(p.surfaces.surface_sunken),
        hover: rgb(if dark { p.surfaces.surface_raised } else { p.surfaces.surface_sunken }),
        border: rgb(p.lines.border_subtle),
        border_strong: rgb(p.lines.border_strong),
        text: rgb(p.text.primary),
        text2: rgb(p.text.secondary),
        muted: rgb(p.text.tertiary),
        accent: rgb(p.brand.brand),
        accent_soft: rgb(p.brand.soft),
        warn: rgb(p.status.warn.fg),
        warn_soft: rgb(p.status.warn.soft),
        shadow: if dark { egui::Color32::from_black_alpha(64) } else { egui::Color32::from_rgba_unmultiplied(15, 23, 42, 13) },
    }
}

/// The wording of the v6 shell, in one place.
pub mod words {
    pub const SAVED: &str = "Saved";
    pub const UNSAVED: &str = "Unsaved";
    pub const NOT_SAVED: &str = "Not saved";
    pub const SAVED_TIP: &str = "Every change is saved in the project file";
    pub const UNSAVED_TIP: &str = "The project has changes that are not saved yet (Ctrl+S)";
    pub const NOT_SAVED_TIP: &str = "This work is not in a project yet. Save keeps it as one (Ctrl+S)";
    pub const PROJECTS_TIP: &str = "New, open, recent and save projects";
    pub const SAVE: &str = "Save";
    pub const SAVE_TIP: &str = "Save the project (Ctrl+S)";
    pub const UNDO_TIP: &str = "Undo the last change on this page (Ctrl+Z)";
    pub const REDO_TIP: &str = "Redo (Ctrl+Y)";
    pub const NOTHING_TO_UNDO: &str = "Nothing to undo on this page";
    pub const NOTHING_TO_REDO: &str = "Nothing to redo on this page";
    pub const UNITS_TIP: &str = "The unit of every money value on screen";
    pub const UNITS_PREFIX: &str = "Units:";
    pub const HOME_TIP: &str = "Home";
    pub const SEARCH: &str = "Search\u{2026}";
    pub const SEARCH_KEY: &str = "Ctrl+K";
    pub const SEARCH_TIP: &str = "Search commands, fields, measures (Ctrl+K)";
    pub const MODE_TIP: &str = "Switch Authoring vs Viewer mode";
    pub const AUTHOR: &str = "Author";
    pub const VIEWER: &str = "Viewer";
    pub const THEME_TIP: &str = "Toggle Light / Dark Mode";
    pub const SETTINGS_TIP: &str = "Workspace Settings";
    pub const NAME_TIP: &str = "The project's name. Click to rename it (the project file is renamed too)";
    pub const NAME_NO_PROJECT_TIP: &str = "Not a project yet. Save keeps this work as a project, with a name of your own";
    pub const NAME_EMPTY: &str = "Type a name for the project.";
    pub const NAME_BAD_CHARS: &str = "A project name can't hold any of \\ / : * ? \" < > |";
    pub const NAME_SAVING: &str = "The project is being saved. Rename it when the save is done.";
    pub const RAIL_TOGGLE: &str = "Navigation";
    pub const RAIL_TOGGLE_TIP: &str = "Expand / Collapse Rail";
    pub const ASK_AI: &str = "Ask AI";
    pub const ASK_AI_TIP: &str = "Ask AI Co-Analyst (F1): answers from the guide book, offline";
    pub const MESSAGES: &str = "Messages";
    pub const MESSAGES_TIP: &str = "The last 50 messages";
    pub const APP_ZOOM: &str = "App";
    pub const APP_ZOOM_TIP: &str = "Whole-app zoom (Ctrl + / Ctrl \u{2212})";
    pub const DELTA: &str = "\u{394} vs source:";
    pub const DELTA_FILTERED: &str = "\u{394} vs source (after filters):";

    /// The short name of a unit, for the status bar ("Crore").
    pub fn unit_short(f: micro_parquet::models::NumberDisplayFormat) -> &'static str {
        use micro_parquet::models::NumberDisplayFormat as F;
        match f {
            F::Raw => "Raw",
            F::StandardCommas => "Plain",
            F::BdtThousand => "Thousands",
            F::BdtMillion => "Millions",
            F::BdtBillion => "Billions",
            F::BdtLakh => "Lakh",
            F::BdtCrore => "Crore",
        }
    }

    pub const PIVOTS_TITLE: &str = "Pivots";
    pub const PIVOTS_LINE: &str = "The pivots of the open tables. Click one to open it.";
    pub const PIVOTS_NEW: &str = "New pivot";
    pub const PIVOTS_NEW_TIP: &str = "Build a pivot from the table that is open";
    pub const PIVOTS_NEED_TABLE: &str = "Open a table first: a pivot is built from one.";
    pub const PIVOTS_NONE: &str = "No pivots yet. Click New pivot to build one from the open table.";

    pub const KPIS_TITLE: &str = "KPIs";
    pub const KPIS_LINE: &str = "The KPI cards on the project's dashboard. Click one to see it there.";
    pub const KPIS_NEED_PROJECT: &str = "KPI cards live on a project's dashboard. Save your work as a project, then add a KPI card on the Dashboard page.";
    pub const KPIS_NONE: &str = "No KPI cards yet. Add one on the Dashboard page with + KPI.";
    pub const KPIS_GO_DASHBOARD: &str = "Go to the Dashboard";
}
