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

// ------------------------------------------------------------------------------------------------ R4: the Visuals shelves

use crate::measures::ColumnTag;
use crate::models::{PivotAgg, PivotFilter, PivotLayout, PivotSpec, PivotValue, TimeAgg, TimeValue};

/// What the Visuals shelves know about a field of the active tab: its type, and on a date-linked data tab of a project its tag.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ShelfField {
    pub name: String,
    /// A number column (Sum, Average, Min and Max need one).
    pub number: bool,
    /// The tab is a date-linked data tab of the open project, so the time aggregations (Closing balance ...) can be used.
    pub time_ok: bool,
    /// The column's tag on that tab (Model ▸ Measures ▸ Columns), if any.
    pub tag: Option<ColumnTag>,
    /// The column a rate of this field is weighted by (`measures::rate_weight_column`), if the table has one.
    pub weight: Option<String>,
    /// M2: the owner's "Treat as" for the column (Columns and types), if any; none = read from the name.
    pub chosen: Option<crate::treat_as::TreatAs>,
}

impl ShelfField {
    /// The field's name suggests a balance ("Outstanding", "Balance") but the tab has no date link: Closing balance can't be
    /// worked out yet, and the shelf says why.
    pub fn looks_like_balance(&self) -> bool {
        self.number && !self.time_ok && crate::treat_as::is_balance(self.chosen, &self.name)
    }
}

/// The value a field gets when it is put on the Values shelf: a column tagged as a balance (a stock) gets Closing balance, a flow
/// its total, a YTD balance its period amount (Phase 9); a rate is averaged (a sum of rates means nothing); another number is
/// summed; text and dates are counted.
pub fn shelf_default_value(f: &ShelfField) -> PivotValue {
    let plain = |agg: PivotAgg| PivotValue { field: f.name.clone(), agg, weight_col: None, time: None };
    if !f.number {
        return plain(PivotAgg::Count);
    }
    if f.time_ok {
        if let Some(tag) = f.tag {
            return PivotValue { field: f.name.clone(), agg: PivotAgg::Sum, weight_col: None, time: Some(TimeValue::of(tag.default_agg())) };
        }
    }
    // a rate is weighted by the balance, as in MicroParquet (at the closing date on a date-linked tab); a plain average only when
    // the table has no balance column
    if crate::treat_as::is_rate(f.chosen, &f.name) {
        return match (&f.weight, f.time_ok) {
            (Some(w), true) => PivotValue { field: f.name.clone(), agg: PivotAgg::WeightedAvg, weight_col: Some(w.clone()), time: Some(TimeValue::of(TimeAgg::WAvgAtClosing)) },
            (Some(w), false) => PivotValue { field: f.name.clone(), agg: PivotAgg::WeightedAvg, weight_col: Some(w.clone()), time: None },
            (None, _) => plain(PivotAgg::Average),
        };
    }
    plain(PivotAgg::Sum)
}

/// The aggregations a Values field can pick on the shelf. A number: Sum, Average, Count, Distinct count, Min, Max, and on a
/// date-linked data tab Closing balance and Average balance (the average of the month-ends on a month-end table). Text or a date:
/// Count and Distinct count.
pub fn shelf_value_choices(f: &ShelfField) -> Vec<PivotValue> {
    let plain = |agg: PivotAgg| PivotValue { field: f.name.clone(), agg, weight_col: None, time: None };
    if !f.number {
        return vec![plain(PivotAgg::Count), plain(PivotAgg::CountDistinct)];
    }
    let mut out: Vec<PivotValue> = [PivotAgg::Sum, PivotAgg::Average, PivotAgg::Count, PivotAgg::CountDistinct, PivotAgg::Min, PivotAgg::Max].into_iter().map(plain).collect();
    if let Some(w) = &f.weight {
        out.insert(2, PivotValue { field: f.name.clone(), agg: PivotAgg::WeightedAvg, weight_col: Some(w.clone()), time: None });
    }
    if f.time_ok {
        let mut times = vec![TimeAgg::ClosingBalance, TimeAgg::AverageBalance];
        if let Some(t) = f.tag.map(|t| t.default_agg()).filter(|t| !times.contains(t)) {
            times.push(t);
        }
        out.extend(times.into_iter().map(|t| PivotValue { field: f.name.clone(), agg: PivotAgg::Sum, weight_col: None, time: Some(TimeValue::of(t)) }));
        if let Some(w) = &f.weight {
            out.push(PivotValue { field: f.name.clone(), agg: PivotAgg::WeightedAvg, weight_col: Some(w.clone()), time: Some(TimeValue::of(TimeAgg::WAvgAtClosing)) });
        }
    }
    out
}

/// The short name of a shelf aggregation, for the chip: "Sum", "Closing balance", "W.Avg by Balance".
pub fn shelf_agg_label(v: &PivotValue) -> String {
    let base = match v.time {
        Some(t) => t.agg.label(),
        None => v.agg.label(),
    };
    match v.weight_col.as_deref().filter(|w| !w.is_empty()) {
        Some(w) if v.agg == PivotAgg::WeightedAvg || v.time.is_some_and(|t| t.agg == TimeAgg::WAvgAtClosing) => format!("{base} by {w}"),
        _ => base.to_string(),
    }
}

/// The one-click fix of the stock warning: a plain Sum or Count of a column tagged as a balance on a date-linked tab becomes
/// Closing balance. `None` when the value needs no fix.
pub fn shelf_stock_fix(v: &PivotValue, f: &ShelfField) -> Option<PivotValue> {
    let plain_sum = v.time.is_none() && matches!(v.agg, PivotAgg::Sum | PivotAgg::Count);
    (plain_sum && f.time_ok && f.number && f.tag == Some(ColumnTag::Balance)).then(|| PivotValue { field: v.field.clone(), agg: PivotAgg::Sum, weight_col: None, time: Some(TimeValue::of(TimeAgg::ClosingBalance)) })
}

/// The pivot the shelves make: every Rows field (nested when there are two or more), every Columns field, each Values field with
/// its aggregation, and each Filters field with its picked values (none picked = all rows). `data_tab` is the tab's project key
/// when it is a date-linked data tab (the time aggregations and the stock warning read it), else empty.
pub fn shelf_pivot_spec(rows: &[String], columns: &[String], values: Vec<PivotValue>, filters: Vec<PivotFilter>, data_tab: &str) -> PivotSpec {
    PivotSpec {
        rows: rows.to_vec(),
        columns: columns.to_vec(),
        values,
        filters,
        row_totals: true,
        column_totals: true,
        layout: if rows.len() > 1 { PivotLayout::Nested { blank_line_after_group: false } } else { PivotLayout::default() },
        data_tab: data_tab.to_string(),
        ..Default::default()
    }
}
