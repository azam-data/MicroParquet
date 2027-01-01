//! KPI cards (Phase 10 D2): a card's saved settings, the worker's calculation of its number, and how the number is shown.
//!
//! The number is the measure at the model's as-of date and period, worked out by the pivot's own code (`build_pivot` with a
//! Calendar Month-Year row), so a card shows the number the pivot shows. A number that can't be worked out is `None` with its
//! reason, never 0. The unit changes the display, never the stored number.

use crate::dashboard::{pivot_spec_with, PageFilter};
use crate::models::*;
use crate::target::{self, Bands, Direction, Rag};
use anyhow::{bail, Context, Result};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

/// What a card shows.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum KpiSource {
    /// A named measure of the model, by name.
    Measure(String),
    /// A time value of a column of a data tab (by project key).
    Value { tab: String, value: PivotValue },
}

impl Default for KpiSource {
    fn default() -> Self {
        KpiSource::Measure(String::new())
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum KpiUnit {
    /// Crore for money, Percent for a ratio (or the dashboard's own default for money).
    #[default]
    Auto,
    Crore,
    Lakh,
    Million,
    Absolute,
    Percent,
    Thousand,
    Billion,
    /// Percentage points.
    Pp,
    /// The stored number as it is.
    AsIs,
}

impl KpiUnit {
    pub const ALL: [KpiUnit; 10] = [KpiUnit::Auto, KpiUnit::Crore, KpiUnit::Lakh, KpiUnit::Million, KpiUnit::Absolute, KpiUnit::Percent, KpiUnit::Pp, KpiUnit::AsIs, KpiUnit::Thousand, KpiUnit::Billion];
    pub fn label(self) -> &'static str {
        match self {
            KpiUnit::Auto => "Automatic",
            KpiUnit::Crore => "Crore",
            KpiUnit::Lakh => "Lakh",
            KpiUnit::Million => "Million",
            KpiUnit::Thousand => "Thousand",
            KpiUnit::Billion => "Billion",
            KpiUnit::Absolute => "Absolute",
            KpiUnit::Percent => "Percent",
            KpiUnit::Pp => "Percentage points",
            KpiUnit::AsIs => "As is",
        }
    }
    /// The suffix shown after the number.
    fn suffix(self) -> &'static str {
        match self {
            KpiUnit::Crore => " Cr",
            KpiUnit::Lakh => " Lakh",
            KpiUnit::Million => " M",
            KpiUnit::Thousand => " K",
            KpiUnit::Billion => " B",
            KpiUnit::Percent => "%",
            KpiUnit::Pp => " pp",
            KpiUnit::Auto | KpiUnit::Absolute | KpiUnit::AsIs => "",
        }
    }
    /// What the stored number is divided by.
    pub fn divisor(self) -> f64 {
        match self {
            KpiUnit::Crore => 10_000_000.0,
            KpiUnit::Lakh => 100_000.0,
            KpiUnit::Million => 1_000_000.0,
            KpiUnit::Thousand => 1_000.0,
            KpiUnit::Billion => 1_000_000_000.0,
            _ => 1.0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum KpiCompare {
    #[default]
    None,
    PriorPeriod,
    Sply,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GoodDirection {
    #[default]
    Up,
    Down,
    Neutral,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThresholdOp {
    #[default]
    Below,
    Above,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThresholdColour {
    #[default]
    Amber,
    Red,
    Green,
}

/// "below 80.00 → amber": the owner's number, in the card's unit.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Threshold {
    pub op: ThresholdOp,
    pub limit: f64,
    pub colour: ThresholdColour,
}

/// A card's saved settings. Every field is `#[serde(default)]`, so a card saved by D0 loads in D2.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct KpiSpec {
    pub title: String,
    pub source: KpiSource,
    pub unit: KpiUnit,
    pub decimals: usize,
    pub compare: KpiCompare,
    pub good_direction: GoodDirection,
    /// At most `MAX_THRESHOLDS`; the first that matches colours the number.
    pub thresholds: Vec<Threshold>,
    pub sparkline: bool,
    /// Phase 12: the window of a measure card (Period, MTD, QTD, YTD, rolling 3 or 12 months). A card on a time value of a column
    /// has its window in the value itself.
    pub window: TimeWindow,
    /// Phase 12: a moving average of the measure over the last periods (needs no comparison).
    pub smooth: Smooth,
    /// Phase 12: a target with red/amber/green bands; the bands decide the colour of the number (they replace the limits).
    pub target: Option<KpiTarget>,
    /// Phase 12: how the card draws the number: as text, as a bullet bar or as a gauge.
    pub visual: KpiVisual,
    /// R2: set for a card over the whole table (Auto-Explore's cards): it needs no project model or calendar, so it works on a
    /// plain opened file. `None` is a Phase 10 card: the measure at the model's as-of period.
    #[serde(default)]
    pub table_stat: Option<TableStat>,
    /// R10: a whole-table card on a balance column reads the rows of the last date of this date column only (a balance is never
    /// added across dates). `None`: every row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing_on: Option<String>,
}

/// What a whole-table card counts (R2). Every one is over all rows of the tab after its steps (total rows left out) and the
/// page's filters, worked out by Polars on the worker.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum TableStat {
    /// The card's value (its column and Sum, Average, Count, Distinct count, Min or Max) over all the rows.
    Value,
    /// How many rows.
    Rows,
    /// The share, in percent, of the card's column held by the top `k` values of `dim` (absolute sums).
    TopShare { dim: String, k: usize },
    /// Blank cells across every column; the notes name the columns with blanks.
    BlankCells,
}

impl Default for KpiSpec {
    fn default() -> Self {
        KpiSpec {
            title: String::new(),
            source: KpiSource::default(),
            unit: KpiUnit::Auto,
            decimals: 2,
            compare: KpiCompare::None,
            good_direction: GoodDirection::Up,
            thresholds: Vec::new(),
            sparkline: false,
            window: TimeWindow::Period,
            smooth: Smooth::None,
            target: None,
            visual: KpiVisual::Number,
            table_stat: None,
            closing_on: None,
        }
    }
}

/// How a card draws its number.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum KpiVisual {
    /// The number, its change and its sparkline.
    #[default]
    Number,
    /// A horizontal bar for the number on a track of red, amber and green bands, with a mark at the target.
    Bullet,
    /// A half-circle dial of the three bands with a needle at the number and a mark at the target.
    Gauge,
}

impl KpiVisual {
    pub const ALL: [KpiVisual; 3] = [KpiVisual::Number, KpiVisual::Bullet, KpiVisual::Gauge];
    pub fn label(self) -> &'static str {
        match self {
            KpiVisual::Number => "Number",
            KpiVisual::Bullet => "Bullet bar",
            KpiVisual::Gauge => "Gauge",
        }
    }
}

/// Where a card's target comes from.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum TargetSource {
    /// A number typed in the card's unit (5,000 with Crore = 5,000 Cr).
    Fixed(f64),
    /// A measure of the same tab (a Phase 11 plan measure such as the budget), worked out for the card's period and window.
    Measure(String),
    /// R11: a number as it is stored (not in the card's unit): the green limit of a measure's target band, put on the card by
    /// "Send to".
    Stored(f64),
}

impl Default for TargetSource {
    fn default() -> Self {
        TargetSource::Fixed(0.0)
    }
}

/// A card's target and how far from it is still green, then amber.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct KpiTarget {
    pub source: TargetSource,
    pub bands: Bands,
}

pub const MAX_THRESHOLDS: usize = 2;
/// The sparkline shows this many periods of the model calendar.
pub const SPARK_PERIODS: usize = 12;

// -------------------------------------------------------------------------------------- the number

/// What the worker found for a card. The numbers are the stored ones (BDT, or percent for a ratio).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct KpiValue {
    pub current: Option<f64>,
    pub earlier: Option<f64>,
    /// Why `current` is blank ("No balance in Nov 2026 for 'Accounts' (last date 31 Oct 2026)").
    pub reason: Option<String>,
    /// The measure for the last 12 periods, oldest first; a period that can't be worked out is `None` (a gap, never 0).
    pub spark: Vec<Option<f64>>,
    pub spark_labels: Vec<String>,
    /// The period the number is for ("Oct 2026").
    pub period: String,
    /// The pivot's notes (the month-end note among them).
    pub notes: Vec<String>,
    pub is_ratio: bool,
    /// The target worked out from a measure (stored units); a typed target is not here (it is in the card's own unit).
    pub target: Option<f64>,
    /// Why the target measure has no number for the period.
    pub target_reason: Option<String>,
}

pub struct KpiRequest {
    pub spec: KpiSpec,
    /// The project key of the data tab.
    pub tab_key: String,
    pub base: TabSource,
    pub steps: Vec<TransformStep>,
    pub picks: Vec<(PageFilter, Vec<String>)>,
    pub temp_dir: std::path::PathBuf,
}

/// The tab a card reads: a measure's tab, or the value's.
pub fn source_tab(source: &KpiSource) -> Result<String> {
    match source {
        KpiSource::Measure(name) => crate::measures::find_measure(name).map(|m| m.tab().to_string()).with_context(|| format!("The measure '{}' is not in the model. Pick another in the card's settings.", name)),
        KpiSource::Value { tab, .. } => Ok(tab.clone()),
    }
}

fn month_start(d: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d)
}

fn months_back(first: NaiveDate, n: i32) -> NaiveDate {
    let total = first.year() * 12 + first.month0() as i32 - n;
    NaiveDate::from_ymd_opt(total.div_euclid(12), total.rem_euclid(12) as u32 + 1, 1).unwrap_or(first)
}

fn value_of(spec: &KpiSpec, source: &KpiSource, shift: TimeShift) -> PivotValue {
    match source {
        KpiSource::Measure(name) => PivotValue { field: name.clone(), agg: PivotAgg::Sum, weight_col: None, time: Some(TimeValue { agg: TimeAgg::Measure, shift, show: TimeShow::Value, window: spec.window, smooth: spec.smooth, ..Default::default() }), ..Default::default() },
        KpiSource::Value { value, .. } => {
            let mut v = value.clone();
            let t = v.time.unwrap_or_default();
            // a card on a column keeps the window and the moving average chosen in the value itself
            v.time = Some(TimeValue { shift, show: TimeShow::Value, ..t });
            v
        }
    }
}

/// The number of a card, by the pivot's own code. Runs on the worker, inside the model scope.
pub fn compute_kpi(req: &KpiRequest) -> Result<KpiValue> {
    if let Some(stat) = &req.spec.table_stat {
        return compute_table_kpi(req, stat);
    }
    let Some(ctx) = crate::model::scope() else {
        bail!("{}", crate::model::outside_project_message("a KPI card"));
    };
    let Some(cal) = ctx.calendar.clone() else {
        bail!("A KPI card needs the model calendar. Turn it on and link the tab's date column in Data Model \u{25b8} Calendar set-up.");
    };
    let Some(as_of) = cal.as_of else {
        bail!("The as-of date is not known yet (the dates of the tabs are still being read). Try again in a moment, or set the date in Data Model \u{25b8} Reporting As-Of Date.");
    };
    let Some(link) = cal.date_links.iter().find(|l| l.data_tab == req.tab_key) else {
        bail!("The tab '{}' is not linked to the calendar. Link its date column in Data Model \u{25b8} Calendar set-up.", cal.title_of(&req.tab_key));
    };
    let lf = crate::engine::compile_tab_lazy(&req.base, &req.steps, &req.temp_dir)?;
    // a slicer on the date is the reader's own choice of date: the card shows the period of the last date it leaves
    let on_date = |f: &PageFilter| f.model.as_ref().map_or(f.field == link.column, |m| m.lookup_tab == cal.tab);
    let as_of = crate::slicers::as_of_left(&lf, &req.picks, &on_date, &link.column, as_of)?;
    let field = crate::model::ModelFieldRef::new(&crate::model_calendar::date_link(&req.tab_key, &link.column, &cal.tab), &format!("{} \u{2192} Calendar", cal.title_of(&req.tab_key)), "Calendar", "Month-Year");
    let this = month_start(as_of);
    let labels: Vec<String> = (0..SPARK_PERIODS as i32).rev().map(|k| months_back(this, k).format("%b %Y").to_string()).collect();
    let period = labels.last().cloned().unwrap_or_default();
    let shown: Vec<String> = if req.spec.sparkline { labels.clone() } else { vec![period.clone()] };
    let shift = match req.spec.compare {
        KpiCompare::None => None,
        KpiCompare::PriorPeriod => Some(TimeShift::PriorPeriod),
        KpiCompare::Sply => Some(TimeShift::Sply),
    };
    let smoothed = match &req.spec.source {
        KpiSource::Measure(_) => req.spec.smooth != Smooth::None,
        KpiSource::Value { value, .. } => value.time.is_some_and(|t| t.smooth != Smooth::None),
    };
    if smoothed && shift.is_some() {
        bail!("A moving average can't be compared with an earlier period. Set \"Compare with\" to Nothing, or take the moving average off.");
    }
    let mut values = vec![value_of(&req.spec, &req.spec.source, TimeShift::None)];
    if let Some(s) = shift {
        values.push(value_of(&req.spec, &req.spec.source, s));
    }
    // Phase 12: a target taken from a measure (a budget or target of the plan tables) for the same period and window
    let target_j = match req.spec.target.as_ref().map(|t| &t.source) {
        Some(TargetSource::Measure(name)) => {
            let Some(m) = crate::measures::find_measure(name) else {
                bail!("The target measure '{}' is not in the model. Pick another in the card's settings.", name);
            };
            if m.tab() != req.tab_key {
                bail!("The target measure '{}' belongs to another tab than the card's measure. Pick a measure of the same tab (a plan measure of it, for example).", name);
            }
            values.push(value_of(&req.spec, &KpiSource::Measure(name.clone()), TimeShift::None));
            Some(values.len() - 1)
        }
        _ => None,
    };
    let spec = PivotSpec {
        rows: vec![field.name.clone()],
        values,
        filters: vec![PivotFilter { field: field.name.clone(), values: shown.iter().map(|l| Some(l.clone())).collect() }],
        model_fields: vec![field.clone()],
        data_tab: req.tab_key.clone(),
        ..Default::default()
    };
    let (lf, picks, _) = crate::slicers::for_pivot(lf, &req.picks)?;
    let spec = pivot_spec_with(&spec, &picks);
    let build = crate::pivot_table::build_pivot(lf, &spec)?;
    let names: Vec<String> = build.df.get_column_names().iter().map(|n| n.to_string()).collect();
    let label_col = build.df.column(names.first().map(String::as_str).unwrap_or(""))?.cast(&polars::prelude::DataType::String)?;
    let labels_found: Vec<Option<String>> = label_col.str()?.into_iter().map(|s| s.map(|x| x.to_string())).collect();
    let col_of = |j: usize| -> Option<String> { build.col_values.iter().position(|v| *v == j).and_then(|k| names.get(build.label_columns + k).cloned()) };
    let cell = |label: &str, j: usize| -> (Option<f64>, Option<String>) {
        let Some(row) = labels_found.iter().position(|l| l.as_deref() == Some(label)) else {
            return (None, Some(format!("No value for {}", label)));
        };
        let Some(col) = col_of(j) else { return (None, Some("The value is not in the table".to_string())) };
        let v = build.df.column(col.as_str()).ok().and_then(|c| c.cast(&polars::prelude::DataType::Float64).ok()).and_then(|c| c.f64().ok().and_then(|f| f.get(row)));
        let why = build.notes.iter().find(|n| n.row == row && n.column == col).map(|n| n.text.clone());
        (v, if v.is_none() { why.or_else(|| Some(format!("No value for {}", label))) } else { None })
    };
    let (mut current, mut reason) = cell(&period, 0);
    let missing = |label: &str| !labels_found.iter().any(|l| l.as_deref() == Some(label));
    // the page's filters leave no row in a month that has dates in the table: a closing balance is 0 there, as a pivot shows beside
    // the other branches. A filter on the date is the reader's own choice of date.
    let closes = match &req.spec.source {
        KpiSource::Measure(n) => matches!(crate::measures::find_measure(n), Some(crate::measures::NamedMeasure::Base { aggregation: crate::models::TimeAgg::ClosingBalance, .. })),
        KpiSource::Value { value, .. } => value.time.is_some_and(|t| t.agg == crate::models::TimeAgg::ClosingBalance),
    };
    let empty_months: Vec<String> = if closes && !smoothed && !req.picks.is_empty() && !req.picks.iter().any(|(f, _)| on_date(f)) && shown.iter().any(|l| missing(l)) {
        let lf = crate::engine::compile_tab_lazy(&req.base, &req.steps, &req.temp_dir)?;
        let dates = crate::model_calendar::snapshot_counts(lf, &link.column)?;
        dates.into_iter().filter(|(d, _)| *d <= as_of).map(|(d, _)| d.format("%b %Y").to_string()).filter(|l| missing(l)).collect()
    } else {
        Vec::new()
    };
    if current.is_none() && empty_months.contains(&period) {
        (current, reason) = (Some(0.0), None);
    }
    // the month has no rows at all, so the pivot has no row to explain it: say it as the pivot does for a blank cell
    if current.is_none() && missing(&period) {
        let lf = crate::engine::compile_tab_lazy(&req.base, &req.steps, &req.temp_dir)?;
        let last = crate::model_calendar::snapshot_counts(lf, &link.column).ok().and_then(|c| c.into_iter().map(|(d, _)| d).filter(|d| *d <= as_of).max());
        let balance = match &req.spec.source {
            KpiSource::Measure(n) => matches!(crate::measures::find_measure(n), Some(crate::measures::NamedMeasure::Base { aggregation, .. }) if !crate::measures::is_flow(aggregation)),
            KpiSource::Value { value, .. } => value.time.is_some_and(|t| !crate::measures::is_flow(t.agg)),
        };
        reason = Some(format!("No {} in {} for '{}'{}", if balance { "balance" } else { "data" }, period, cal.title_of(&req.tab_key), last.map(|d| format!(" (last date {})", crate::model_calendar::long_date(d))).unwrap_or_default()));
    }
    let earlier = if shift.is_some() { cell(&period, 1).0 } else { None };
    let (target, target_reason) = match target_j {
        Some(j) => cell(&period, j),
        None => (None, None),
    };
    let spark: Vec<Option<f64>> = if req.spec.sparkline { labels.iter().map(|l| if empty_months.contains(l) { Some(0.0) } else { cell(l, 0).0 }).collect() } else { Vec::new() };
    let is_ratio = match &req.spec.source {
        KpiSource::Measure(n) => crate::measures::find_measure(n).is_some_and(|m| m.is_ratio()),
        KpiSource::Value { .. } => false,
    };
    // Phase 12: a card whose measure is changed by the active scenario says so beside its period, in every output
    let scenario = match (&ctx.what_if, &req.spec.source) {
        (Some(w), KpiSource::Measure(n)) if current.is_some() && w.role_of(n).is_some() => format!(" \u{b7} Scenario {} ({})", w.name, crate::whatif::Scenario { name: String::new(), rate_shift_bp: w.rate_shift_bp, growth_pct: w.growth_pct }.words()),
        _ => String::new(),
    };
    Ok(KpiValue { current, earlier, reason, spark, spark_labels: if req.spec.sparkline { labels } else { Vec::new() }, period: format!("{}{}", period, scenario), notes: build.warnings, is_ratio, target, target_reason })
}

/// The pivot spec of a whole-table card: no Rows, the page's picks as its filters.
fn table_spec(req: &KpiRequest, picks: &[(PageFilter, Vec<String>)]) -> PivotSpec {
    pivot_spec_with(&PivotSpec { data_tab: req.tab_key.clone(), ..Default::default() }, picks)
}

/// The table a whole-table card reads: the tab after its steps, total rows left out, the page's filters applied. With it, the last date of
/// each date column before those filters: the date a balance is read on.
fn table_frame(req: &KpiRequest) -> Result<(polars::prelude::LazyFrame, crate::formula_measures::LastDates)> {
    let lf = crate::engine::compile_tab_lazy(&req.base, &req.steps, &req.temp_dir)?;
    let (lf, picks, _) = crate::slicers::for_pivot(crate::pivot_table::without_total_rows(lf, &req.steps), &req.picks)?;
    let spec = table_spec(req, &picks);
    let mut lf = crate::pivot_table::pivot_input(lf, &spec)?;
    let schema = lf.collect_schema().context("Could not read the column types of the card's table")?;
    let last = crate::pivot_table::last_dates(&lf, &spec, &schema)?;
    let lf = match crate::pivot_table::filter_predicate(&spec, &schema) {
        Some(p) => lf.filter(p),
        None => lf,
    };
    Ok((lf, last))
}

/// The column a table of one row may have beside a figure, with the words for the period the figure is for ("Nov 2026").
pub fn period_column(figure: &str) -> String {
    format!("{figure}, period")
}

fn its_period(lf: &polars::prelude::LazyFrame, figure: &str) -> Result<Option<String>> {
    use polars::prelude::*;
    let name = period_column(figure);
    let mut lf = lf.clone();
    if lf.collect_schema().context("Could not read the column types of the card's table")?.get(&name) != Some(&DataType::String) {
        return Ok(None);
    }
    let df = lf.select([col(&name)]).collect().context("Could not read the period of the card's figure")?;
    Ok(df.column(&name)?.str()?.get(0).filter(|t| !t.is_empty()).map(str::to_string))
}

fn first_u64(df: &polars::prelude::DataFrame, name: &str) -> Result<u64> {
    let c = df.column(name)?.cast(&polars::prelude::DataType::UInt64)?;
    Ok(c.u64()?.get(0).unwrap_or(0))
}

/// The number of a whole-table card (R2): no model, no calendar, no period.
fn compute_table_kpi(req: &KpiRequest, stat: &TableStat) -> Result<KpiValue> {
    use polars::prelude::*;
    let KpiSource::Value { value, .. } = &req.spec.source else {
        bail!("A whole-table card reads a column of its tab, not a measure. Open the card's settings and pick a column.");
    };
    let (mut lf, last_dates) = table_frame(req)?;
    // the page's filters leave rows, but none on the date the card's balances are read on: they are 0, as on a pivot
    let mut none_on_date = false;
    let mut closing_text: Option<String> = None;
    if let Some(d) = req.spec.closing_on.as_deref().filter(|d| !d.trim().is_empty()) {
        let schema = lf.collect_schema().context("Could not read the column types of the card's table")?;
        match schema.get(d) {
            None => bail!("The date column '{}' the card's balances close on is not in the table any more. Pick the column again in the card's settings.", d),
            Some(dt) if !matches!(dt, DataType::Date | DataType::Datetime(_, _)) => bail!("'{}' is not a date column, so the card's balances can't close on it. Set its type to a date first.", d),
            _ => {}
        }
        let day = || col(d).cast(DataType::Date);
        let seen = lf.clone().select([day().cast(DataType::Int32).max().alias("__d")]).collect().context("Could not read the last date of the card's table")?;
        let left = seen.column("__d")?.i32()?.get(0).and_then(crate::dates::date_from_days);
        let date = last_dates.get(d).copied().or(left);
        none_on_date = left.is_some() && left != date;
        lf = match date {
            Some(x) => lf.filter(day().eq(lit(x))),
            None => lf.filter(lit(false)),
        };
        closing_text = Some(match date {
            Some(x) => format!("Balances on {} (last date in {})", crate::model_calendar::long_date(x), d),
            None => format!("No dates in {}", d),
        });
    }
    let rows = first_u64(&lf.clone().select([crate::merged_rows::count(crate::merged_rows::of(&lf)).alias("__n")]).collect().context("Could not count the rows of the card's table")?, "__n")?;
    let rows_text = match closing_text {
        Some(t) => format!("{} \u{b7} {} rows", t, format_with_commas(rows as f64, 0)),
        None => format!("All {} rows", format_with_commas(rows as f64, 0)),
    };
    let mut out = KpiValue { period: rows_text, ..Default::default() };
    if rows == 1 {
        if let Some(p) = its_period(&lf, &value.field)? {
            out.period = p;
        }
    }
    match stat {
        TableStat::Rows => out.current = Some(rows as f64),
        // R11: a formula measure: worked out by the formula engine on these rows (its links followed, a Stock measure on its last
        // date), the same path as the Measures panel, so the card and "How is this worked out?" agree
        TableStat::Value if value.agg == PivotAgg::Formula => {
            let df = lf.collect().with_context(|| format!("Could not read the rows of the card's measure [{}]", value.field))?;
            let mut run = crate::formula_measures::MeasureRun::new_on(&value.field, df, &req.tab_key, &last_dates)?;
            match run.at(&crate::formula_measures::FilterContext::new())? {
                crate::formula_measures::EvalValue::Number(x) => out.current = Some(x),
                crate::formula_measures::EvalValue::Blank { reason } => out.reason = Some(reason),
            }
            out.is_ratio = run.meta.kind == crate::measures::MeasureKind::Ratio || run.meta.format == crate::measures::ValueFormat::Percent;
            if let Some(c) = &run.cut {
                out.period = c.words();
            }
        }
        TableStat::Value => {
            if value.field.is_empty() {
                bail!("Pick a column in the card's settings.");
            }
            if value.time.is_some() {
                bail!("A whole-table card has no period, so it can't use a time value. Take the time setting off the card's value.");
            }
            let mut lf2 = lf.clone();
            let schema = lf2.collect_schema().context("Could not read the column types of the card's table")?;
            let Some(dt) = schema.get(value.field.as_str()) else {
                bail!("The column '{}' is not in the table any more. Explore the table again, or pick another column in the card's settings.", value.field);
            };
            let numeric = dt.is_numeric();
            let c = || col(value.field.as_str());
            let x = || c().cast(DataType::Float64);
            let merged = crate::merged_rows::is_merged(&schema);
            let agg = match value.agg {
                PivotAgg::Count => crate::merged_rows::count_where(merged, c().is_not_null()).cast(DataType::Float64),
                PivotAgg::CountDistinct => c().drop_nulls().n_unique().cast(DataType::Float64),
                _ if !numeric => bail!("'{}' is not a number column, so its {} can't be worked out. Change its type to a number first.", value.field, value.agg.label()),
                PivotAgg::Sum => x().sum(),
                PivotAgg::Average => crate::merged_rows::mean(merged, x()),
                PivotAgg::Min => x().min(),
                PivotAgg::Max => x().max(),
                PivotAgg::WeightedAvg => {
                    // R4: a rate weighted by its balance column, as MicroParquet does (weights of both signs give no rate)
                    let Some(w) = value.weight_col.as_deref().filter(|w| !w.trim().is_empty()) else {
                        bail!("The weighted average of '{}' needs a weight column (usually Balance). Pick one in the card's settings.", value.field);
                    };
                    match schema.get(w) {
                        None => bail!("The weight column '{}' is not in the table any more. Pick another in the card's settings.", w),
                        Some(wt) if !wt.is_numeric() => bail!("The weight column '{}' is not a number column.", w),
                        _ => {}
                    }
                    crate::summary::weighted_rate_exprs(x(), col(w).cast(DataType::Float64)).0
                }
                PivotAgg::Formula => bail!("The card's measure [{}] could not be worked out here. Open the card's settings and pick it again.", value.field),
            };
            let df = lf.select([agg.alias("__v"), c().count().alias("__n")]).collect().with_context(|| format!("Could not work out the {} of '{}'", value.agg.label(), value.field))?;
            let filled = first_u64(&df, "__n")?;
            out.current = if none_on_date && value.agg == PivotAgg::Sum {
                Some(0.0)
            } else if filled == 0 && !matches!(value.agg, PivotAgg::Count | PivotAgg::CountDistinct) { None } else { df.column("__v")?.cast(&DataType::Float64)?.f64()?.get(0) };
            if out.current.is_none() {
                out.reason = Some(if value.agg == PivotAgg::WeightedAvg && filled > 0 {
                    format!("The weights of '{}' add up to zero or have both signs in these rows, so there is no weighted rate", value.field)
                } else {
                    format!("No value of '{}' in these rows", value.field)
                });
            }
        }
        TableStat::TopShare { dim, k } => {
            let mut lf2 = lf.clone();
            let schema = lf2.collect_schema().context("Could not read the column types of the card's table")?;
            match schema.get(value.field.as_str()) {
                None => bail!("The column '{}' is not in the table any more. Explore the table again, or pick another column in the card's settings.", value.field),
                Some(dt) if !dt.is_numeric() => bail!("'{}' is not a number column, so its share can't be worked out. Change its type to a number first.", value.field),
                _ => {}
            }
            if schema.get(dim.as_str()).is_none() {
                bail!("The column '{}' is not in the table any more. Explore the table again.", dim);
            }
            let grouped = crate::explore::group_sums(lf, dim, &value.field).map_err(anyhow::Error::msg)?;
            out.current = crate::explore::top_share_pct(&grouped, *k);
            if out.current.is_none() {
                out.reason = Some(format!("'{}' adds up to zero in these rows, so there is no share", value.field));
            }
            out.is_ratio = true;
            out.notes.push(format!("Top {} of {} values of '{}'", k, format_with_commas(grouped.len() as f64, 0), dim));
        }
        TableStat::BlankCells => {
            let df = lf.select([all().null_count()]).collect().context("Could not count the blank cells of the card's table")?;
            let mut total = 0u64;
            let mut cols: Vec<(String, u64)> = Vec::new();
            for c in df.get_columns() {
                let n = c.cast(&DataType::UInt64)?.u64()?.get(0).unwrap_or(0);
                total += n;
                if n > 0 {
                    cols.push((c.name().to_string(), n));
                }
            }
            cols.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            out.current = Some(total as f64);
            out.notes = if cols.is_empty() {
                vec!["No blank cells".to_string()]
            } else {
                cols.iter().map(|(c, n)| format!("{}: {} of {} blank", c, format_with_commas(*n as f64, 0), format_with_commas(rows as f64, 0))).collect()
            };
        }
    }
    Ok(out)
}

/// The rows behind a card's number (Phase 13): the card is a one-cell pivot, so its rows are the pivot cell's rows. A measure card
/// has rows when the measure is a base measure; a ratio or plan measure says why not.
pub fn kpi_rows(req: &KpiRequest) -> Result<crate::pivot_table::CellRows> {
    if req.spec.table_stat.is_some() {
        // a whole-table card stands for every row the page's filters keep
        // as in `pivot_spec_with`, a later pick of values on the same field takes the place of an earlier one
        let replaced = |i: usize, f: &PageFilter| f.kind != crate::slicers::SlicerKind::NumberRange && req.picks.iter().skip(i + 1).any(|(g, _)| g.field == f.field && g.kind != crate::slicers::SlicerKind::NumberRange);
        let conditions = req.picks.iter().enumerate().filter(|(i, (f, _))| !replaced(*i, f)).filter_map(|(_, (f, v))| crate::slicers::condition(f, v)).collect();
        let what = if req.spec.title.is_empty() { "KPI".to_string() } else { req.spec.title.clone() };
        return Ok(crate::pivot_table::CellRows { conditions, title: format!("Rows behind {}", what), extra_steps: Vec::new(), note: None });
    }
    let Some(ctx) = crate::model::scope() else {
        bail!("{}", crate::model::outside_project_message("a KPI card"));
    };
    let Some(cal) = ctx.calendar.clone() else {
        bail!("A KPI card needs the model calendar. Turn it on and link the tab's date column in Data Model \u{25b8} Calendar set-up.");
    };
    let Some(as_of) = cal.as_of else {
        bail!("The as-of date is not known yet. Try again in a moment, or set the date in Data Model \u{25b8} Reporting As-Of Date.");
    };
    let Some(link) = cal.date_links.iter().find(|l| l.data_tab == req.tab_key) else {
        bail!("The tab '{}' is not linked to the calendar. Link its date column in Data Model \u{25b8} Calendar set-up.", cal.title_of(&req.tab_key));
    };
    let lf = crate::engine::compile_tab_lazy(&req.base, &req.steps, &req.temp_dir)?;
    // a slicer on the date is the reader's own choice of date: the card shows the period of the last date it leaves
    let on_date = |f: &PageFilter| f.model.as_ref().map_or(f.field == link.column, |m| m.lookup_tab == cal.tab);
    let as_of = crate::slicers::as_of_left(&lf, &req.picks, &on_date, &link.column, as_of)?;
    let field = crate::model::ModelFieldRef::new(&crate::model_calendar::date_link(&req.tab_key, &link.column, &cal.tab), &format!("{} \u{2192} Calendar", cal.title_of(&req.tab_key)), "Calendar", "Month-Year");
    let period = month_start(as_of).format("%b %Y").to_string();
    if let KpiSource::Measure(name) = &req.spec.source {
        if let Err(why) = crate::pivot_table::measure_rows_filters(name) {
            bail!("{}", why);
        }
    }
    let spec = PivotSpec {
        rows: vec![field.name.clone()],
        values: vec![value_of(&req.spec, &req.spec.source, TimeShift::None)],
        filters: vec![PivotFilter { field: field.name.clone(), values: vec![Some(period.clone())] }],
        model_fields: vec![field.clone()],
        data_tab: req.tab_key.clone(),
        ..Default::default()
    };
    let (lf, picks, swapped) = crate::slicers::for_pivot(lf, &req.picks)?;
    let spec = pivot_spec_with(&spec, &picks);
    let build = crate::pivot_table::build_pivot(lf, &spec)?;
    let names: Vec<String> = build.df.get_column_names().iter().map(|n| n.to_string()).collect();
    let Some(col) = build.col_values.iter().position(|v| *v == 0).and_then(|k| names.get(build.label_columns + k).cloned()) else {
        bail!("The card's number is not in the table. Open the card's settings and check its source.");
    };
    if let Some(reason) = build.notes.iter().find(|n| n.column == col).map(|n| n.text.clone()) {
        bail!("{}", reason);
    }
    let mut rows = crate::pivot_table::cell_rows_at(&spec, &build, &[Some(period.clone())], &col)?;
    crate::slicers::put_back(&mut rows.conditions, &swapped);
    let what = if req.spec.title.is_empty() { "KPI".to_string() } else { req.spec.title.clone() };
    rows.title = format!("Rows behind {} \u{b7} {}", what, period);
    Ok(rows)
}

// -------------------------------------------------------------------------------------- how it is shown

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    Bad,
    Neutral,
}

/// What a card draws and says. The colour is never the only signal: the arrow and the words carry it too.
#[derive(Clone, Debug, PartialEq)]
pub struct KpiView {
    /// "4,825.00 Cr", or "\u{2014}" when the number can't be worked out.
    pub value_text: String,
    /// "+125.00 Cr \u{b7} +2.66%", "+0.50 pp", or "" without a comparison.
    pub change_text: String,
    /// "\u{25b2}", "\u{25bc}", "\u{25ba}" or "" without a comparison.
    pub arrow: &'static str,
    /// "up", "down" or "unchanged" (or "" without a comparison).
    pub words: &'static str,
    pub tone: Tone,
    pub threshold: Option<ThresholdColour>,
    /// Why the number is blank.
    pub reason: Option<String>,
    /// The sparkline in the card's unit, with gaps.
    pub spark: Vec<Option<f64>>,
    /// The words for a tooltip and the alt text of the HTML and the PPTX.
    pub alt: String,
    /// Phase 12: "Target 5,000.00 Cr \u{b7} 97.2% of target \u{b7} amber", or why there is no target number; empty without a target.
    pub target_text: String,
    /// Phase 12: the bullet bar or gauge, when the card has a target and draws one.
    pub graphic: Option<Graphic>,
}

/// What a bullet bar or a gauge draws, in the card's unit. Every renderer (screen, HTML, PDF, PPTX) draws from this one description.
#[derive(Clone, Debug, PartialEq)]
pub struct Graphic {
    pub kind: KpiVisual,
    pub lo: f64,
    pub hi: f64,
    pub value: f64,
    pub target: f64,
    /// (from, to, colour) over `lo..hi`.
    pub bands: Vec<(f64, f64, Rag)>,
    pub lo_text: String,
    pub hi_text: String,
    pub value_text: String,
    pub target_text: String,
}

impl Graphic {
    /// Where `x` stands on the axis, 0 at `lo` and 1 at `hi`.
    pub fn frac(&self, x: f64) -> f64 {
        if self.hi > self.lo {
            ((x - self.lo) / (self.hi - self.lo)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// The outline of a ring segment of a gauge from `f0` to `f1` (0 = the left end of the half circle, 1 = the right end), as points
/// of a polygon: the outer arc one way and the inner arc back. Centre (cx, cy), radii `r_out` and `r_in`; y grows downwards.
pub fn ring_segment(cx: f64, cy: f64, r_out: f64, r_in: f64, f0: f64, f1: f64, steps: usize) -> Vec<(f64, f64)> {
    let at = |f: f64, r: f64| {
        let a = std::f64::consts::PI * (1.0 - f);
        (cx + r * a.cos(), cy - r * a.sin())
    };
    let n = steps.max(2);
    let mut pts = Vec::with_capacity(2 * n + 2);
    for i in 0..=n {
        pts.push(at(f0 + (f1 - f0) * i as f64 / n as f64, r_out));
    }
    for i in (0..=n).rev() {
        pts.push(at(f0 + (f1 - f0) * i as f64 / n as f64, r_in));
    }
    pts
}

pub fn rag_colour(r: Rag) -> ThresholdColour {
    match r {
        Rag::Green => ThresholdColour::Green,
        Rag::Amber => ThresholdColour::Amber,
        Rag::Red => ThresholdColour::Red,
    }
}

/// The unit a card shows in: its own, else Crore for money (or the dashboard's default) and Percent for a ratio.
pub fn resolved_unit(spec: &KpiSpec, is_ratio: bool, money_default: KpiUnit) -> KpiUnit {
    match spec.unit {
        KpiUnit::Auto if is_ratio => KpiUnit::Percent,
        KpiUnit::Auto => match money_default {
            KpiUnit::Auto | KpiUnit::Percent | KpiUnit::Pp => {
                if crate::edition::HAS_BANKING { KpiUnit::Crore } else { KpiUnit::Absolute }
            }
            u => u,
        },
        u => u,
    }
}

fn signed(v: f64, decimals: usize) -> String {
    let t = format_with_commas(v.abs(), decimals);
    if v < 0.0 && t.chars().any(|c| c.is_ascii_digit() && c != '0') {
        format!("\u{2212}{}", t)
    } else {
        format!("+{}", t)
    }
}

pub fn view(spec: &KpiSpec, v: &KpiValue, money_default: KpiUnit) -> KpiView {
    let unit = resolved_unit(spec, v.is_ratio, money_default);
    let dec = spec.decimals;
    let div = unit.divisor();
    let show = |x: f64| format!("{}{}", format_with_commas(x / div, dec), unit.suffix());
    let ratio_like = matches!(unit, KpiUnit::Percent | KpiUnit::Pp) || v.is_ratio;
    let value_text = v.current.map(show).unwrap_or_else(|| "\u{2014}".to_string());
    // the change: money in the unit and a percent; a ratio in percentage points
    let mut change_text = String::new();
    let (mut arrow, mut words, mut tone) = ("", "", Tone::Neutral);
    if spec.compare != KpiCompare::None {
        if let (Some(c), Some(e)) = (v.current, v.earlier) {
            let diff = c - e;
            let shown_diff = diff / if ratio_like { 1.0 } else { div };
            let rounded_zero = format_with_commas(shown_diff.abs(), dec).chars().all(|ch| !ch.is_ascii_digit() || ch == '0');
            (arrow, words) = if rounded_zero { ("\u{25ba}", "unchanged") } else if diff > 0.0 { ("\u{25b2}", "up") } else { ("\u{25bc}", "down") };
            tone = match (spec.good_direction, words) {
                (GoodDirection::Neutral, _) | (_, "unchanged") => Tone::Neutral,
                (GoodDirection::Up, "up") | (GoodDirection::Down, "down") => Tone::Good,
                _ => Tone::Bad,
            };
            change_text = if ratio_like {
                format!("{} pp", signed(shown_diff, dec))
            } else {
                let pct = if e == 0.0 { "\u{2014}".to_string() } else { format!("{}%", signed(diff / e.abs() * 100.0, 2)) };
                format!("{}{} \u{b7} {}", signed(shown_diff, dec), unit.suffix(), pct)
            };
        } else {
            change_text = "\u{2014}".to_string();
        }
    }
    let threshold = v.current.and_then(|c| {
        let in_unit = c / div;
        spec.thresholds.iter().take(MAX_THRESHOLDS).find(|t| match t.op {
            ThresholdOp::Below => in_unit < t.limit,
            ThresholdOp::Above => in_unit > t.limit,
        })
    });
    let threshold = threshold.map(|t| t.colour);
    // Phase 12: a target replaces the limits: its bands decide the colour, and the card can draw them
    let (threshold, target_text, graphic) = match &spec.target {
        None => (threshold, String::new(), None),
        Some(t) => {
            let stored = match &t.source {
                TargetSource::Fixed(x) => Some(*x * div),
                TargetSource::Stored(x) => Some(*x),
                TargetSource::Measure(_) => v.target,
            };
            let dir = match spec.good_direction {
                GoodDirection::Up => Some(Direction::Up),
                GoodDirection::Down => Some(Direction::Down),
                GoodDirection::Neutral => None,
            };
            match (stored, v.current, dir) {
                (_, _, None) => (threshold, "Target bands need \"Up is good\" or \"Down is good\"; \"No judgement\" has no good side.".to_string(), None),
                (_, _, Some(_)) if t.bands.check().is_err() => (threshold, t.bands.check().err().unwrap_or_default(), None),
                (None, _, _) => (threshold, format!("No target: {}", v.target_reason.clone().unwrap_or_else(|| "pick a target number or measure".to_string())), None),
                (Some(tg), None, Some(_)) => (threshold, format!("Target {}", show(tg)), None),
                (Some(tg), Some(cur), Some(dir)) => {
                    let rag = target::status(cur, tg, dir, &t.bands);
                    let pct = target::percent_of_target(cur, tg).map(|p| format!(" \u{b7} {}% of target", format_with_commas(p, 1))).unwrap_or_default();
                    let text = format!("Target {}{} \u{b7} {}", show(tg), pct, rag.word());
                    let graphic = match spec.visual {
                        KpiVisual::Number => None,
                        kind => Some(graphic_of(kind, cur, tg, dir, &t.bands, div, dec, unit)),
                    };
                    (Some(rag_colour(rag)), text, graphic)
                }
            }
        }
    };
    let alt = {
        let mut a = format!("{}: {}", if spec.title.is_empty() { "KPI" } else { &spec.title }, value_text);
        if !words.is_empty() {
            a.push_str(&format!(", {} {}", words, change_text));
        }
        if let Some(t) = threshold {
            a.push_str(&format!(", {} by your limit", match t { ThresholdColour::Amber => "amber", ThresholdColour::Red => "red", ThresholdColour::Green => "green" }));
        }
        if !target_text.is_empty() {
            a.push_str(&format!(", {}", target_text.to_lowercase()));
        }
        if let Some(r) = &v.reason {
            a.push_str(&format!(" ({})", r));
        }
        a
    };
    KpiView { value_text, change_text, arrow, words, tone, threshold, reason: if v.current.is_none() { v.reason.clone() } else { None }, spark: v.spark.iter().map(|x| x.map(|y| y / div)).collect(), alt, target_text, graphic }
}

/// The axis, bands and marks of a bullet bar or gauge, in the card's unit.
#[allow(clippy::too_many_arguments)]
fn graphic_of(kind: KpiVisual, cur: f64, tg: f64, dir: Direction, b: &Bands, div: f64, dec: usize, unit: KpiUnit) -> Graphic {
    let (value, target) = (cur / div, tg / div);
    let size = if target != 0.0 { target.abs() } else if value != 0.0 { value.abs() } else { 1.0 };
    let lo = (0.0f64).min(value).min(target - size);
    let hi = (value + 0.05 * size).max(target + size * (0.3f64).max(b.amber_within_pct / 100.0 + 0.15)).max(lo + size);
    // the bands are of the target in the card's unit, so they scale with it
    let bands = target::bands_over(lo, hi, target, dir, b);
    let text = |x: f64| format!("{}{}", format_with_commas(x, dec), unit.suffix());
    Graphic { kind, lo, hi, value, target, bands, lo_text: text(lo), hi_text: text(hi), value_text: text(value), target_text: text(target) }
}

// -------------------------------------------------------------------------------------- R10: a quick measure from a column

/// What a quick measure of a column is worked out as, and its card's title.
#[derive(Clone, Debug, PartialEq)]
pub struct QuickMeasure {
    pub value: PivotValue,
    /// The date column a balance closes on (the card reads its last date only).
    pub closing_on: Option<String>,
    pub title: String,
}

/// The aggregations a quick measure of a column can pick: a number column's Sum, Average, weighted average (when the table has a
/// balance to weigh by), Min, Max, Count and Distinct count; a text or date column's Count and Distinct count.
pub fn quick_choices(column: &str, is_number: bool, numeric: &[String], roles: &crate::treat_as::Roles) -> Vec<PivotValue> {
    let plain = |agg: PivotAgg| PivotValue { field: column.to_string(), agg, weight_col: None, time: None, ..Default::default() };
    if !is_number {
        return vec![plain(PivotAgg::Count), plain(PivotAgg::CountDistinct)];
    }
    let mut out = vec![plain(PivotAgg::Sum), plain(PivotAgg::Average)];
    if let Some(w) = crate::measures::rate_weight_column(numeric, None, column, roles) {
        out.push(PivotValue { field: column.to_string(), agg: PivotAgg::WeightedAvg, weight_col: Some(w), time: None, ..Default::default() });
    }
    out.extend([PivotAgg::Min, PivotAgg::Max, PivotAgg::Count, PivotAgg::CountDistinct].into_iter().map(plain));
    out
}

/// The quick measure's default for a column: a rate is weighted by its balance (as MicroParquet does), a balance is a Sum read on
/// the last date of the snapshot date column, any other number a Sum, a text or date column a Count. A rate and a balance are
/// what "Treat as" says (M2), else what the name says.
pub fn quick_default(column: &str, is_number: bool, numeric: &[String], roles: &crate::treat_as::Roles) -> PivotValue {
    let choices = quick_choices(column, is_number, numeric, roles);
    let want = if !is_number {
        PivotAgg::Count
    } else if roles.is_rate(column) {
        if choices.iter().any(|c| c.agg == PivotAgg::WeightedAvg) {
            PivotAgg::WeightedAvg
        } else {
            PivotAgg::Average
        }
    } else {
        PivotAgg::Sum
    };
    choices.into_iter().find(|c| c.agg == want).unwrap_or(PivotValue { field: column.to_string(), agg: want, weight_col: None, time: None, ..Default::default() })
}

/// A quick measure of `value` on a table with the date columns `dates`. A balance (a sum of a balance column, or a rate weighted by
/// one) is never added across dates: it closes on the snapshot date column, and a table with several date columns, none named as
/// the snapshot, is refused with what to do (a silently added-up balance would be a wrong number).
pub fn quick_measure(value: PivotValue, dates: &[String], roles: &crate::treat_as::Roles) -> std::result::Result<QuickMeasure, String> {
    let balance = match value.agg {
        PivotAgg::Sum | PivotAgg::Average | PivotAgg::Min | PivotAgg::Max => roles.is_balance(&value.field),
        PivotAgg::WeightedAvg => value.weight_col.as_deref().is_some_and(|w| roles.is_balance(w)),
        PivotAgg::Count | PivotAgg::CountDistinct | PivotAgg::Formula => false,
    };
    let closing_on = if balance && !crate::measures::no_snapshot_date(dates) {
        match crate::measures::snapshot_column(dates, None) {
            Some(d) => Some(d),
            None => {
                return Err(format!(
                    "'{}' is a balance, which is read on one date only, and the table has several date columns ({}) with none named as the balance date. Rename that column (for example to \"Report Date\") or build the card from a pivot.",
                    value.field,
                    dates.join(", ")
                ))
            }
        }
    } else {
        None
    };
    let title = match value.agg {
        PivotAgg::Sum => format!("Total {}", value.field),
        PivotAgg::WeightedAvg => format!("{} (weighted by {})", value.field, value.weight_col.clone().unwrap_or_default()),
        other => format!("{} of {}", other.label(), value.field),
    };
    Ok(QuickMeasure { value, closing_on, title })
}

/// The label of a quick measure's aggregation in the picker ("Weighted average by Balance").
pub fn quick_label(v: &PivotValue) -> String {
    match (&v.agg, &v.weight_col) {
        (PivotAgg::WeightedAvg, Some(w)) => format!("Weighted average by {}", w),
        (a, _) => a.label().to_string(),
    }
}
