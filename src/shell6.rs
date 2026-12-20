//! The shell's pages, Author/Viewer mode and the studio insert guard, for both Pivotry and MicroParquet.
//!
//! Rail flow (v6 S1, nine pages):
//! - Home
//! - Prepare: Data, Model, Measures
//! - Analyse: Pivots, Visuals, KPIs
//! - Present: Dashboard, Report

use crate::dashboard::DashItemKind;
use crate::workspace::View;
use serde::{Deserialize, Serialize};

/// v6 S1: the rail is 172 px with labels and folds to 48 px icons, as the v6 prototype (R7's 148 / 39 px gave way to the owner's
/// 19 Dec rule that every element matches the prototype); it starts folded.
pub const RAIL_EXPANDED_W: f32 = 172.0;
pub const RAIL_COLLAPSED_W: f32 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RailGroup {
    Top,
    Prepare,
    Analyse,
    Present,
}

impl RailGroup {
    pub fn label(self) -> &'static str {
        match self {
            RailGroup::Top => "",
            RailGroup::Prepare => "PREPARE",
            RailGroup::Analyse => "ANALYSE",
            RailGroup::Present => "PRESENT",
        }
    }
}

/// The pages of the shell used by both Pivotry and MicroParquet (the name is older than the v6 KPIs and Pivots pages).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Panel6 {
    Home,
    #[default]
    Data,
    Model,
    Measures,
    /// v6 S1: the pivots of the open work (the full page is M3).
    Pivots,
    Visuals,
    /// v6 S1: the KPI cards of the project (the full page is V3).
    Kpis,
    DashboardStudio,
    ReportStudio,
}

impl Panel6 {
    /// The nine pages, in rail order.
    pub const ALL: [Panel6; 9] = [
        Panel6::Home,
        Panel6::Data,
        Panel6::Model,
        Panel6::Measures,
        Panel6::Pivots,
        Panel6::Visuals,
        Panel6::Kpis,
        Panel6::DashboardStudio,
        Panel6::ReportStudio,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Panel6::Home => "Home",
            Panel6::Data => "Data",
            Panel6::Model => "Model",
            Panel6::Measures => "Measures",
            Panel6::Pivots => "Pivots",
            Panel6::Visuals => "Visuals",
            Panel6::Kpis => "KPIs",
            Panel6::DashboardStudio => "Dashboard",
            Panel6::ReportStudio => "Report",
        }
    }

    pub fn group(self) -> RailGroup {
        match self {
            Panel6::Home => RailGroup::Top,
            Panel6::Data | Panel6::Model | Panel6::Measures => RailGroup::Prepare,
            Panel6::Pivots | Panel6::Visuals | Panel6::Kpis => RailGroup::Analyse,
            Panel6::DashboardStudio | Panel6::ReportStudio => RailGroup::Present,
        }
    }

    pub fn purpose(self) -> &'static str {
        match self {
            Panel6::Home => "Start screen, recent projects, and sample datasets",
            Panel6::Data => "Sources, tables, applied steps, data quality, and single-table tools",
            Panel6::Model => "Table diagram, relationships, shared calendar, and key check",
            Panel6::Measures => "Named measures with folders, stock/flow/ratio tags, time presets, and RAG targets",
            Panel6::Pivots => "The pivots of the open tables, and a new pivot",
            Panel6::Visuals => "Charts, pivots, KPI cards, and tables with fields pane and shelf bar",
            Panel6::Kpis => "The KPI cards of the project's dashboard",
            Panel6::DashboardStudio => "Interactive dashboards with grid or free layout, filters, cross-filtering, and Present mode",
            Panel6::ReportStudio => "Paginated A4/Letter paper reports with headers, footers, page numbers, and repeating tables",
        }
    }

    /// Viewer mode shows only the Dashboard, the KPIs and the Report (read-only) for managers.
    pub fn visible_in(self, mode: AppMode) -> bool {
        match mode {
            AppMode::Author => true,
            AppMode::Viewer => matches!(self, Panel6::DashboardStudio | Panel6::Kpis | Panel6::ReportStudio),
        }
    }

    /// Maps each 6-panel destination to its underlying legacy `View` so existing tabs and
    /// commands stay 100% compatible.
    pub fn to_legacy_view(self) -> View {
        match self {
            Panel6::Home | Panel6::Data | Panel6::Pivots => View::Data,
            Panel6::Model | Panel6::Measures => View::Model,
            Panel6::Visuals => View::Report,
            Panel6::DashboardStudio | Panel6::Kpis | Panel6::ReportStudio => View::Dashboard,
        }
    }

    pub fn from_legacy_view(v: View) -> Panel6 {
        match v {
            View::Data => Panel6::Data,
            View::Model => Panel6::Model,
            View::Report => Panel6::Visuals,
            View::Dashboard => Panel6::DashboardStudio,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppMode {
    #[default]
    Author,
    Viewer,
}

impl AppMode {
    pub fn label(self) -> &'static str {
        match self {
            AppMode::Author => "Author",
            AppMode::Viewer => "Viewer",
        }
    }

    pub fn is_read_only(self) -> bool {
        self == AppMode::Viewer
    }
}

/// What a Dashboard studio or Report studio is allowed to insert (never a raw unpivoted data table).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudioInsertKind {
    Visual,
    Measure,
    Text,
    Image,
    RawDataTable,
}

/// OB3a rule: dashboards and reports take only visuals, measures, text, and pictures — never raw data tables.
pub fn studio_allows_insert(kind: StudioInsertKind) -> bool {
    !matches!(kind, StudioInsertKind::RawDataTable)
}

/// Validates a `DashItemKind` against the studio insert policy (Charts, Pivots, KPIs/Measures, Text, Images).
pub fn dash_item_allowed_in_studio(kind: &DashItemKind) -> bool {
    matches!(
        kind,
        DashItemKind::Chart(_)
            | DashItemKind::TableChart(_)
            | DashItemKind::Extended(_)
            | DashItemKind::Pivot(_)
            | DashItemKind::Kpi(_)
            | DashItemKind::Text(_)
            | DashItemKind::Image(_)
    )
}
