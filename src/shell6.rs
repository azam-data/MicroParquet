//! OB3a: Shared 6-panel navigation shell model, Author/Viewer mode, studio insert guard,
//! and global undo/redo stack for both Pivotry and MicroParquet.
//!
//! Rail flow:
//! - Home
//! - Prepare: Data, Model, Measures
//! - Analyse: Visuals
//! - Present: Dashboard studio, Report studio

use crate::dashboard::DashItemKind;
use crate::workspace::View;
use serde::{Deserialize, Serialize};

pub const RAIL_EXPANDED_W: f32 = 168.0;
pub const RAIL_COLLAPSED_W: f32 = 48.0;
pub const MAX_GLOBAL_UNDO: usize = 50;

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

/// The shared 6-panel shell (+ Home) used by both Pivotry and MicroParquet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Panel6 {
    Home,
    #[default]
    Data,
    Model,
    Measures,
    Visuals,
    DashboardStudio,
    ReportStudio,
}

impl Panel6 {
    pub const ALL: [Panel6; 7] = [
        Panel6::Home,
        Panel6::Data,
        Panel6::Model,
        Panel6::Measures,
        Panel6::Visuals,
        Panel6::DashboardStudio,
        Panel6::ReportStudio,
    ];

    /// The six core workspace panels (excluding Home).
    pub const SIX_PANELS: [Panel6; 6] = [
        Panel6::Data,
        Panel6::Model,
        Panel6::Measures,
        Panel6::Visuals,
        Panel6::DashboardStudio,
        Panel6::ReportStudio,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Panel6::Home => "Home",
            Panel6::Data => "Data",
            Panel6::Model => "Model",
            Panel6::Measures => "Measures",
            Panel6::Visuals => "Visuals",
            Panel6::DashboardStudio => "Dashboard studio",
            Panel6::ReportStudio => "Report studio",
        }
    }

    pub fn group(self) -> RailGroup {
        match self {
            Panel6::Home => RailGroup::Top,
            Panel6::Data | Panel6::Model | Panel6::Measures => RailGroup::Prepare,
            Panel6::Visuals => RailGroup::Analyse,
            Panel6::DashboardStudio | Panel6::ReportStudio => RailGroup::Present,
        }
    }

    pub fn purpose(self) -> &'static str {
        match self {
            Panel6::Home => "Start screen, recent projects, and sample datasets",
            Panel6::Data => "Sources, tables, applied steps, data quality, and single-table tools",
            Panel6::Model => "Table diagram, relationships, shared calendar, and key check",
            Panel6::Measures => "Named measures with folders, stock/flow/ratio tags, time presets, and RAG targets",
            Panel6::Visuals => "Charts, pivots, KPI cards, and tables with fields pane and shelf bar",
            Panel6::DashboardStudio => "Interactive dashboards with grid or free layout, filters, cross-filtering, and Present mode",
            Panel6::ReportStudio => "Paginated A4/Letter paper reports with headers, footers, page numbers, and repeating tables",
        }
    }

    /// Viewer mode shows only Dashboards and Reports (read-only) for managers.
    pub fn visible_in(self, mode: AppMode) -> bool {
        match mode {
            AppMode::Author => true,
            AppMode::Viewer => matches!(self, Panel6::DashboardStudio | Panel6::ReportStudio),
        }
    }

    /// Maps each 6-panel destination to its underlying legacy `View` so existing tabs and
    /// commands stay 100% compatible.
    pub fn to_legacy_view(self) -> View {
        match self {
            Panel6::Home | Panel6::Data => View::Data,
            Panel6::Model | Panel6::Measures => View::Model,
            Panel6::Visuals => View::Report,
            Panel6::DashboardStudio | Panel6::ReportStudio => View::Dashboard,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum VisualFilter {
    #[default]
    All,
    Charts,
    Pivots,
    Kpis,
    Tables,
}

impl VisualFilter {
    pub const ALL: [VisualFilter; 5] = [
        VisualFilter::All,
        VisualFilter::Charts,
        VisualFilter::Pivots,
        VisualFilter::Kpis,
        VisualFilter::Tables,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VisualFilter::All => "All",
            VisualFilter::Charts => "Charts",
            VisualFilter::Pivots => "Pivots",
            VisualFilter::Kpis => "KPIs",
            VisualFilter::Tables => "Tables",
        }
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

/// Bounded global undo/redo stack with plain-English action labels.
#[derive(Clone, Debug)]
pub struct GlobalUndoStack<T> {
    undo: Vec<(String, T)>,
    redo: Vec<(String, T)>,
}

impl<T> Default for GlobalUndoStack<T> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
}

impl<T: Clone> GlobalUndoStack<T> {
    pub fn push(&mut self, label: impl Into<String>, snapshot: T) {
        self.redo.clear();
        if self.undo.len() >= MAX_GLOBAL_UNDO {
            self.undo.remove(0);
        }
        self.undo.push((label.into(), snapshot));
    }

    pub fn undo(&mut self, current: T) -> Option<(String, T)> {
        let (label, prev) = self.undo.pop()?;
        self.redo.push((label.clone(), current));
        Some((label, prev))
    }

    pub fn redo(&mut self, current: T) -> Option<(String, T)> {
        let (label, next) = self.redo.pop()?;
        self.undo.push((label.clone(), current));
        Some((label, next))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn next_undo_label(&self) -> Option<&str> {
        self.undo.last().map(|(l, _)| l.as_str())
    }

    pub fn next_redo_label(&self) -> Option<&str> {
        self.redo.last().map(|(l, _)| l.as_str())
    }
}
