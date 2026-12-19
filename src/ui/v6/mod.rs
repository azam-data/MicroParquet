//! v6 screens: one file per page, plus the shell's top bar. Screen code here only lays out and calls the app and the engine.

pub mod kpis;
pub mod pivots;
pub mod top_bar;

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

    /// The short name of a unit, for the status bar ("Crore").
    pub fn unit_short(f: micro_parquet::models::NumberDisplayFormat) -> &'static str {
        use micro_parquet::models::NumberDisplayFormat as F;
        match f {
            F::Raw => "Raw",
            F::StandardCommas => "Plain",
            F::BdtThousand => "Thousand",
            F::BdtMillion => "Million",
            F::BdtBillion => "Billion",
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
