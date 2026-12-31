//! R3, v6 T6: the extended chart forms (Combo, Funnel, Gauge, Small Multiples, …) of the Visuals page's "More charts and maps".
//!
//! The studio, a dashboard tile, the report and every export draw the same `ExtendedData`: one group-by over every row the tab
//! keeps after its steps and the page's filters (`extended_data`). Every number comes from a column of the table (a gauge's target
//! may be typed). A form whose columns are not there is refused with what to pick, never drawn with made-up values.

use crate::charts::extended_data as data;
use crate::charts::layout::ChartLayout;
use crate::charts::wave_a::{layout_wave_a, wave_a_echarts_option, WaveAChart};
use crate::charts::wave_b::{day_after, layout_wave_b, wave_b_echarts_option, SlopeSeries, WaveBChart};
use crate::charts::wave_d::{layout_wave_d, FormD, WaveDChart};
use crate::charts::wave_d_data as wave_d;
use crate::project::SavedExtendedChart;
use crate::treat_as::{Roles, TreatAs};
use egui::Rect;
use polars::prelude::*;

pub use data::{MAX_PERIODS, NO_ROWS, NO_TARGET};

/// The forms a dashboard, a report and the exports can draw: all but the map, whose pack is a file of its own.
pub const DASHBOARD_FORMS: [&str; 24] = [
    "Combo", "Funnel", "Gauge", "Radar", "Pareto", "Small Multiples", "Sunburst", "Calendar", "Candlestick", "Slope", "Gantt", "Spine", "Surplus and Deficit", "Lollipop",
    "Bump", "Dot Plot", "Dot Strip", "Beeswarm", "Fan Chart", "Marimekko", "Arc", "Flow Map", crate::recipes::KIND, crate::designs::KIND,
];
/// The map is drawn in the studio only.
const MAP: &str = "Choropleth Map";

/// Why a form cannot go on a dashboard, or `Ok` when it can. `kind` is the form's label as the studio saves it.
pub fn dashboard_form_check(kind: &str) -> Result<(), String> {
    let k = kind.trim();
    if DASHBOARD_FORMS.iter().any(|f| f.eq_ignore_ascii_case(k)) {
        return Ok(());
    }
    match k.to_ascii_lowercase().as_str() {
        // v6 T4: the studio's Bullet drew a made-up target; the Visuals page has the real one
        "bullet" => Err("A Bullet chart is made on the Visuals page: pick the Bullet type and put the target column on Target (Bullet Tick). Then send it to the dashboard.".to_string()),
        "choropleth map" => Err(format!("A {kind} chart can't go on a dashboard, a report or an Excel file: it needs a map pack, which they do not keep. Export it as HTML or PDF instead.")),
        _ => Err(format!("'{kind}' is not a chart form this app knows.")),
    }
}

/// Whether the form draws the second value column.
pub fn uses_second_value(kind: &str) -> bool {
    wells(kind).iter().any(|w| w.well == Well::Value2)
}

// ------------------------------------------------------------------------------------------------ the columns a form reads

/// What a column is for on an extended chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Well {
    Category,
    Level2,
    Value,
    Value2,
    Target,
    Date,
    End,
}

/// The columns a well takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wants {
    Any,
    Number,
    Date,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WellDef {
    pub well: Well,
    pub label: &'static str,
    pub wants: Wants,
    /// The form is drawn without it; it is never filled in by itself.
    pub optional: bool,
}

const fn w(well: Well, label: &'static str, wants: Wants) -> WellDef {
    WellDef { well, label, wants, optional: false }
}

const fn may(well: Well, label: &'static str, wants: Wants) -> WellDef {
    WellDef { well, label, wants, optional: true }
}

/// The columns a form reads, in the order the studio lists them.
pub fn wells(kind: &str) -> &'static [WellDef] {
    use Wants::*;
    match kind.trim().to_ascii_lowercase().as_str() {
        "combo" => const { &[w(Well::Category, "Category", Any), w(Well::Value, "Value", Number), w(Well::Value2, "Line value", Number)] },
        "radar" => const { &[w(Well::Category, "Category", Any), w(Well::Value, "Value", Number), w(Well::Value2, "Second value", Number)] },
        "slope" => const { &[w(Well::Category, "Category", Any), w(Well::Value, "Value", Number), w(Well::Value2, "End value", Number)] },
        "gauge" => const { &[w(Well::Value, "Value", Number), w(Well::Target, "Target", Number)] },
        "small multiples" => const { &[w(Well::Category, "Category", Any), w(Well::Value, "Value", Number), w(Well::Date, "Period", Any)] },
        "sunburst" => const { &[w(Well::Category, "First ring", Any), w(Well::Level2, "Second ring", Any), w(Well::Value, "Value", Number)] },
        "calendar" | "candlestick" => const { &[w(Well::Date, "Date", Wants::Date), w(Well::Value, "Value", Number)] },
        "gantt" => const { &[w(Well::Category, "Task", Any), w(Well::Date, "Start date", Wants::Date), w(Well::End, "End date", Wants::Date)] },
        "spine" => const { &[w(Well::Category, "Category", Any), w(Well::Level2, "Two sides", Any), w(Well::Value, "Value", Number)] },
        "surplus and deficit" => const { &[w(Well::Date, "Period", Any), w(Well::Value, "Value", Number), may(Well::Value2, "Compare with", Number)] },
        "bump" => const { &[w(Well::Category, "Category", Any), w(Well::Date, "Period", Any), w(Well::Value, "Value", Number)] },
        "dot plot" => const { &[w(Well::Category, "Category", Any), w(Well::Value, "Value", Number), may(Well::Value2, "Second value", Number)] },
        "beeswarm" => const { &[w(Well::Category, "A dot for each", Any), w(Well::Value, "Value", Number), may(Well::Value2, "Size", Number)] },
        "fan chart" => const { &[w(Well::Date, "Date", Wants::Date), w(Well::Value, "Value", Number)] },
        "marimekko" => const { &[w(Well::Category, "Columns", Any), w(Well::Level2, "Parts", Any), w(Well::Value, "Value", Number)] },
        "flow map" => const { &[w(Well::Category, "From", Any), w(Well::Level2, "To", Any), w(Well::Value, "Value", Number)] },
        // a recipe and a design list their own columns (`recipes`, `designs`)
        "recipe" | "design" => &[],
        _ => const { &[w(Well::Category, "Category", Any), w(Well::Value, "Value", Number)] },
    }
}

/// Whether the "Top N" choice does something on the form.
pub fn uses_top_n(kind: &str) -> bool {
    !matches!(kind.trim().to_ascii_lowercase().as_str(), "surplus and deficit" | "fan chart" | "recipe" | "design")
}

impl SavedExtendedChart {
    pub fn column(&self, w: Well) -> &str {
        match w {
            Well::Category => &self.cat_col,
            Well::Level2 => &self.level2_col,
            Well::Value => &self.val_col,
            Well::Value2 => &self.val2_col,
            Well::Target => &self.target_col,
            Well::Date => &self.date_col,
            Well::End => &self.end_col,
        }
    }

    pub fn column_mut(&mut self, w: Well) -> &mut String {
        match w {
            Well::Category => &mut self.cat_col,
            Well::Level2 => &mut self.level2_col,
            Well::Value => &mut self.val_col,
            Well::Value2 => &mut self.val2_col,
            Well::Target => &mut self.target_col,
            Well::Date => &mut self.date_col,
            Well::End => &mut self.end_col,
        }
    }

    /// Why the chart cannot be worked out yet: a column of its form that is not picked, or a gauge without a target.
    pub fn missing(&self) -> Option<String> {
        if is_recipe(&self.kind) {
            return crate::recipes::data::missing(self);
        }
        if is_design(&self.kind) {
            return crate::designs::fit::missing(self);
        }
        for d in wells(&self.kind) {
            if d.optional || !self.column(d.well).trim().is_empty() {
                continue;
            }
            if d.well == Well::Target {
                if self.target.is_none() {
                    return Some(NO_TARGET.to_string());
                }
                continue;
            }
            let what = match d.well {
                Well::Value2 => "a second value column".to_string(),
                _ => format!("a column for {}", d.label),
            };
            return Some(format!("The {} chart '{}' needs {what}. Pick it under More charts on the Visuals page.", self.kind, self.title));
        }
        None
    }
}

pub(crate) fn is_recipe(kind: &str) -> bool {
    kind.trim().eq_ignore_ascii_case(crate::recipes::KIND)
}

pub fn is_design(kind: &str) -> bool {
    kind.trim().eq_ignore_ascii_case(crate::designs::KIND)
}

fn is_date(t: &DataType) -> bool {
    matches!(t, DataType::Date | DataType::Datetime(_, _))
}

/// The studio's chart with every column of its form filled in: the ones picked, and for a blank one the first column of the table
/// that fits. A target is never guessed, nor is a column for a date the table does not have. Rates get their balance column.
pub fn resolve(chart: &SavedExtendedChart, cols: &[(String, DataType)], roles: &Roles, control: Option<&str>) -> Result<SavedExtendedChart, String> {
    if is_recipe(&chart.kind) {
        return crate::recipes::data::resolve(chart, cols, roles, control);
    }
    if is_design(&chart.kind) {
        return crate::designs::fit::resolve(chart, cols, roles, control);
    }
    let mut out = SavedExtendedChart { id: chart.id.clone(), title: chart.title.clone(), kind: chart.kind.clone(), tab: chart.tab.clone(), top_n: chart.top_n, months_ahead: chart.months_ahead, map: chart.map.clone(), palette: chart.palette, ..Default::default() };
    let numeric: Vec<String> = cols.iter().filter(|(_, t)| t.is_numeric()).map(|(n, _)| n.clone()).collect();
    let weight = |c: &str| crate::measures::rate_weight_column(&numeric, control, c, roles);
    let fits = |t: &DataType, wants: Wants| match wants {
        Wants::Any => true,
        Wants::Number => t.is_numeric(),
        Wants::Date => is_date(t),
    };
    let word = |wants: Wants| match wants {
        Wants::Any => "column",
        Wants::Number => "numeric column",
        Wants::Date => "date column",
    };
    let mut used: Vec<String> = Vec::new();
    for d in wells(&chart.kind) {
        let picked = chart.column(d.well).trim();
        let name = match cols.iter().find(|(n, _)| !picked.is_empty() && n == picked) {
            Some((n, t)) if fits(t, d.wants) => Some(n.clone()),
            Some((n, _)) => return Err(format!("Pick a {} for {} ('{n}' is not one)", word(d.wants), d.label)),
            None if d.optional => continue,
            None => {
                let free = |n: &String| !used.contains(n);
                let first = |ok: &dyn Fn(&String, &DataType) -> bool| cols.iter().find(|(n, t)| free(n) && ok(n, t)).map(|(n, _)| n.clone());
                match d.well {
                    // text first, then anything that is not a number
                    Well::Category => first(&|_, t| t.is_string()).or_else(|| first(&|_, t| !t.is_numeric())).or_else(|| first(&|_, _| true)),
                    Well::Level2 => first(&|_, t| t.is_string()),
                    Well::Value | Well::Value2 => {
                        let number = |n: &String, t: &DataType| t.is_numeric() && roles.chosen(n) != Some(TreatAs::Id);
                        first(&|n, t| number(n, t) && (!roles.is_rate(n) || weight(n).is_some()))
                            .or_else(|| first(&number))
                            // a table with one number draws it twice rather than nothing
                            .or_else(|| (d.well == Well::Value2).then(|| out.val_col.clone()).filter(|v| !v.is_empty()))
                    }
                    Well::Target => None,
                    Well::Date | Well::End => first(&|_, t| is_date(t)),
                }
            }
        };
        match name {
            Some(n) => {
                used.push(n.clone());
                *out.column_mut(d.well) = n;
            }
            None if d.well == Well::Target => {
                out.target = chart.target;
                if out.target.is_none() {
                    return Err(NO_TARGET.to_string());
                }
            }
            None if d.wants == Wants::Number => return Err(format!("Pick a numeric column for {}", d.label)),
            None if d.wants == Wants::Date => return Err(format!("Pick a date column for {}: this table has no other column marked as a date. Set its type under Columns and types.", d.label)),
            None => return Err(format!("Pick a column for {}", d.label)),
        }
    }
    for c in [&out.val_col, &out.val2_col, &out.target_col].into_iter().filter(|c| !c.is_empty() && roles.is_rate(c)).cloned().collect::<Vec<_>>() {
        // the same refusal as the Visuals page: a rate is never added, and never averaged without its balance
        crate::charts::visual::measure_for(&c, true, weight(&c))?;
        out.weight_col = weight(&c).unwrap_or_default();
        out.rate_cols.push(c);
    }
    Ok(out)
}

// ------------------------------------------------------------------------------------------------ the numbers

/// The category forms' numbers.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct ExtractedPairs {
    pub cats: Vec<String>,
    pub v1: Vec<f64>,
    /// Empty when the form draws one value.
    pub v2: Vec<f64>,
    /// Rows skipped because category or primary numeric value was blank/null (never treated as 0).
    pub blank_count: usize,
    /// Number of tail categories rolled into `"Other"` when `top_n` is set.
    pub other_count: usize,
}

/// A form's drawing, without its title.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Drawing {
    A(WaveAChart),
    B(WaveBChart),
    D(Box<WaveDChart>),
    /// A chart recipe with the numbers it was given.
    R(Box<crate::recipes::draw::RecipeDrawing>),
    /// A ready-made design with the numbers it was given.
    G(Box<crate::designs::draw::DesignDrawing>),
}

/// The numbers of an extended chart: what the studio, a tile, the report and the exports draw.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ExtendedData {
    pub chart: SavedExtendedChart,
    pub pairs: ExtractedPairs,
    /// The forms that are not category and value pairs (Gauge, Small Multiples, Sunburst, Calendar, Candlestick, Gantt, and
    /// all of Wave D).
    pub own: Option<Drawing>,
    /// Rows read (after the tab's steps and the page's filters).
    pub rows: usize,
    pub notes: Vec<String>,
}

/// `compute_extended` with every balance read on its last date, never added across dates (`closing`): the way each page works a chart out.
pub fn compute_closing(lf: LazyFrame, chart: &SavedExtendedChart, roles: &crate::treat_as::Roles) -> anyhow::Result<ExtendedData> {
    compute_filtered(lf, &[], chart, roles)
}

/// [`compute_closing`] on the rows a page's filters leave of `lf`; a balance is still read on the last date of the table itself.
pub fn compute_filtered(lf: LazyFrame, filters: &[crate::models::FilterCondition], chart: &SavedExtendedChart, roles: &crate::treat_as::Roles) -> anyhow::Result<ExtendedData> {
    let (lf, whole) = if filters.is_empty() {
        (lf, None)
    } else {
        let schema = lf.clone().collect_schema().map_err(|e| anyhow::anyhow!("The columns of the chart's table could not be read: {e}"))?;
        let whole = match super::closing::date_of(&schema) {
            Some(date) => super::closing::before_filters(&lf, filters, &date)?,
            None => None,
        };
        (crate::engine::filter_by_conditions(lf, filters).map_err(|e| e.context("The page's filters could not be applied to the chart"))?, whole)
    };
    if is_recipe(&chart.kind) || is_design(&chart.kind) {
        return compute_own(lf, whole, chart, roles);
    }
    let schema = lf.clone().collect_schema().map_err(|e| anyhow::anyhow!("The columns of the chart's table could not be read: {e}"))?;
    let used = |w: &[Well]| -> Vec<String> { wells(&chart.kind).iter().filter(|d| w.contains(&d.well)).map(|d| chart.column(d.well).to_string()).filter(|c| !c.is_empty()).collect() };
    let shown = used(&[Well::Value, Well::Value2, Well::Target]);
    let mut values = shown.clone();
    // the dots of these are the rows themselves: a rate is read as it stands, not averaged
    let kind = chart.kind.trim().to_ascii_lowercase();
    let raw = kind == "dot strip" || (kind == "dot plot" && chart.val2_col.is_empty());
    // these draw the rows themselves too, so a row of another date is taken out; every other form adds up, and a total with no row on
    // the date is 0
    let by_row = raw || kind == "candlestick";
    if !raw && !chart.weight_col.is_empty() && values.iter().any(|c| chart.is_rate(c)) {
        values.push(chart.weight_col.clone());
    }
    let closing = super::closing::columns_of(&schema, roles, values);
    let date = closing.first().map(|c| c.date.clone()).unwrap_or_default();
    let (lf, whole, periods) = if kind == "fan chart" && date == chart.date_col && !date.is_empty() {
        // a month shows its own closing balance
        (wave_d::with_month(lf, chart), whole.map(|w| wave_d::with_month(w, chart)), vec![(wave_d::FAN_MONTH.to_string(), "month".to_string())])
    } else if used(&[Well::Category, Well::Level2, Well::Date]).contains(&date) {
        // each date shows its own balance already
        return compute_extended(lf, chart);
    } else {
        (lf, whole, Vec::new())
    };
    let Some(last) = super::closing::last_days(whole.as_ref().unwrap_or(&lf), whole.as_ref().map(|_| &lf), &closing, &periods)? else {
        return compute_extended(lf, chart);
    };
    if !by_row {
        let mut data = compute_extended(last.zero_others(lf, &closing), chart).map_err(|e| anyhow::anyhow!(last.no_rows(format!("{e:#}"))))?;
        data.notes.extend(last.notes);
        return Ok(data);
    }
    let mut lf = last.blank_others(lf, &closing);
    let mut rows = None;
    if shown.iter().all(|c| chart.is_rate(c) || closing.iter().any(|x| x.column == *c)) {
        let seen = lf.clone().select([len().alias("n")]).collect().map_err(|e| anyhow::anyhow!("The rows of the chart's table could not be counted: {e}"))?;
        rows = Some(seen.column("n")?.cast(&DataType::UInt64)?.u64()?.get(0).unwrap_or(0) as usize);
        lf = last.only(lf);
    }
    let mut data = compute_extended(lf, chart).map_err(|e| anyhow::anyhow!(last.no_rows(format!("{e:#}"))))?;
    data.rows = rows.unwrap_or(data.rows);
    data.notes.extend(last.notes);
    Ok(data)
}

/// The numbers of `chart` over `lf` (the tab after its steps and the page's filters): only its own columns are read, and every row is.
/// The columns must be named and present; a chart never picks a column by itself here (`resolve` does, in the studio).
pub fn compute_extended(lf: LazyFrame, chart: &SavedExtendedChart) -> anyhow::Result<ExtendedData> {
    if !chart.kind.trim().eq_ignore_ascii_case(MAP) {
        dashboard_form_check(&chart.kind).map_err(anyhow::Error::msg)?;
    }
    if is_recipe(&chart.kind) || is_design(&chart.kind) {
        return compute_own(lf, None, chart, &Roles::default());
    }
    if let Some(why) = chart.missing() {
        anyhow::bail!(why);
    }
    let schema = lf.clone().collect_schema().map_err(|e| anyhow::anyhow!("The columns of the chart's table could not be read: {e}"))?;
    let mut c = chart.clone();
    let defs = wells(&chart.kind);
    if !defs.iter().any(|d| d.well == Well::Value2) {
        c.val2_col.clear();
    }
    let gone = |name: &str| anyhow::anyhow!("The column '{}' of the chart '{}' is not in the table any more. Pick another under More charts on the Visuals page.", name, chart.title);
    for d in defs {
        let name = chart.column(d.well);
        if name.is_empty() {
            continue;
        }
        let t = schema.get(name).ok_or_else(|| gone(name))?;
        if (d.wants == Wants::Number && !t.is_numeric()) || (d.wants == Wants::Date && !is_date(t)) {
            anyhow::bail!("'{}' of the chart '{}' is not a {} any more. Change its type back, or pick another column.", name, chart.title, if d.wants == Wants::Date { "date" } else { "number" });
        }
        if chart.is_rate(name) && schema.get(&chart.weight_col).is_none() {
            return Err(gone(&chart.weight_col));
        }
    }
    let kind = c.kind.trim().to_ascii_lowercase();
    if matches!(kind.as_str(), "pareto" | "sunburst" | "spine" | "marimekko" | "arc" | "flow map") && c.is_rate(&c.val_col) {
        anyhow::bail!("'{}' is a rate, and rates don't add up to a total, so a {} can't show shares of it. Pick an amount.", c.val_col, c.kind);
    }
    let worked = match kind.as_str() {
        "gauge" => data::gauge(lf, &c),
        "small multiples" => data::panels(lf, &c),
        "sunburst" => data::sunburst(lf, &c),
        "calendar" => data::calendar(lf, &c),
        "candlestick" => data::candles(lf, &c),
        "gantt" => data::gantt(lf, &c),
        "spine" => wave_d::spine(lf, &c),
        "surplus and deficit" => wave_d::surplus(lf, &c),
        "lollipop" => wave_d::lollipop(lf, &c),
        "bump" => wave_d::bump(lf, &c),
        "dot plot" => wave_d::dot_plot(lf, &c),
        "dot strip" => wave_d::strip(lf, &c),
        "beeswarm" => wave_d::beeswarm(lf, &c),
        "fan chart" => wave_d::fan(lf, &c),
        "marimekko" => wave_d::marimekko(lf, &c),
        "arc" => wave_d::arc(lf, &c),
        "flow map" => wave_d::flow_map(lf, &c),
        _ => data::pairs(lf, &c),
    }
    .map_err(|e| if e == NO_ROWS { anyhow::anyhow!("No rows are left for the chart '{}' (check the page's filters).", chart.title) } else { anyhow::anyhow!(e) })?;
    let mut chart = chart.clone();
    if let Some(Drawing::D(d)) = &worked.own {
        if let FormD::FlowMap { map, .. } = &d.form {
            // the map found is kept, so that the chart shows the same one next month
            chart.map = map.clone();
        }
    }
    Ok(ExtendedData { chart, pairs: worked.pairs, own: worked.own, rows: worked.rows, notes: worked.notes })
}

/// The numbers of a recipe or a design, which pick their columns by their own names. Each is tried once, to see that it works.
/// `whole` is the table before the page's filters, when those pick rows.
fn compute_own(lf: LazyFrame, whole: Option<LazyFrame>, chart: &SavedExtendedChart, roles: &Roles) -> anyhow::Result<ExtendedData> {
    if let Some(why) = chart.missing() {
        anyhow::bail!(why);
    }
    let worked = if is_design(&chart.kind) { crate::designs::data::compute(lf, whole, chart, roles) } else { crate::recipes::data::compute(lf, whole, chart, roles) };
    let worked = worked.map_err(|e| if e == NO_ROWS { anyhow::anyhow!("No rows are left for the chart '{}' (check the page's filters).", chart.title) } else { anyhow::anyhow!(e) })?;
    Ok(ExtendedData { chart: chart.clone(), pairs: worked.pairs, own: worked.own, rows: worked.rows, notes: worked.notes })
}

// ------------------------------------------------------------------------------------------------ the drawing

/// The chart as it is drawn, named `title`; its series are named after their columns.
pub fn drawing(data: &ExtendedData, title: &str) -> Result<Drawing, String> {
    let title = title.to_string();
    if let Some(mut d) = data.own.clone() {
        match &mut d {
            Drawing::A(WaveAChart::Gauge { title: t, .. } | WaveAChart::SmallMultiples { title: t, .. }) => *t = title,
            Drawing::B(WaveBChart::Sunburst { title: t, .. } | WaveBChart::CalendarHeatmap { title: t, .. } | WaveBChart::Candlestick { title: t, .. } | WaveBChart::GanttTimeline { title: t, .. }) => *t = title,
            Drawing::D(c) => c.title = title,
            Drawing::R(c) => c.title = title,
            Drawing::G(c) => c.title = title,
            _ => {}
        }
        return Ok(d);
    }
    let (p, c) = (&data.pairs, &data.chart);
    Ok(match c.kind.trim().to_ascii_lowercase().as_str() {
        "combo" => Drawing::A(WaveAChart::Combo { title, categories: p.cats.clone(), bar_label: c.val_col.clone(), bar_values: p.v1.clone(), line_label: c.val2_col.clone(), line_values: p.v2.clone() }),
        "funnel" => {
            let mut stages: Vec<(String, f64)> = p.cats.iter().cloned().zip(p.v1.iter().copied()).collect();
            stages.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            Drawing::A(WaveAChart::Funnel { title, stages })
        }
        "radar" => Drawing::A(WaveAChart::Radar { title, axes: p.cats.clone(), series: vec![(c.val_col.clone(), p.v1.clone()), (c.val2_col.clone(), p.v2.clone())] }),
        "pareto" => Drawing::A(WaveAChart::Pareto { title, value_label: c.val_col.clone(), categories: p.cats.clone(), values: p.v1.clone() }),
        "slope" => {
            let series = p.cats.iter().zip(p.v1.iter().zip(&p.v2)).map(|(name, (s, e))| SlopeSeries { name: name.clone(), start: *s, end: *e }).collect();
            Drawing::B(WaveBChart::SlopeChart { title, start_label: c.val_col.clone(), end_label: c.val2_col.clone(), series })
        }
        _ => {
            dashboard_form_check(&c.kind)?;
            return Err(format!("The {} chart '{}' has no numbers yet.", c.kind, c.title));
        }
    })
}

impl Drawing {
    pub fn layout(&self, rect: Rect, dark: bool) -> ChartLayout {
        match self {
            Drawing::A(c) => layout_wave_a(c, rect, dark),
            Drawing::B(c) => layout_wave_b(c, rect.width(), rect.height(), dark),
            Drawing::D(c) => layout_wave_d(c, rect, dark),
            Drawing::R(c) => c.layout(rect, dark),
            Drawing::G(c) => c.layout(rect, dark),
        }
    }

    /// The interactive chart for an HTML file, with what the reader must know (`notes`) under its title; nothing for Wave D, recipes and designs,
    /// whose page holds the drawing itself (`svg::layout_page`).
    pub fn echarts(&self, dark: bool, notes: &[String]) -> serde_json::Value {
        let mut o = match self {
            Drawing::A(c) => wave_a_echarts_option(c, dark),
            Drawing::B(c) => wave_b_echarts_option(c, dark),
            Drawing::D(_) | Drawing::R(_) | Drawing::G(_) => return serde_json::Value::Null,
        };
        if !notes.is_empty() {
            let title = if o["title"].is_array() { &mut o["title"][0] } else { &mut o["title"] };
            let own = title["subtext"].as_str().filter(|_| matches!(self, Drawing::A(_))).map(|s| format!("{s} \u{b7} ")).unwrap_or_default();
            title["subtext"] = format!("{own}{}", notes.join(" \u{b7} ")).into();
        }
        o
    }
}

/// The tile's drawing, in `rect`. `title` is drawn at the top (the PDF's tile has no header of its own; the app's tile passes "").
pub fn extended_layout(data: &ExtendedData, title: &str, rect: Rect, dark: bool) -> Result<ChartLayout, String> {
    dashboard_form_check(&data.chart.kind)?;
    let l = super::looks::with_palette(data.chart.palette, || drawing(data, title).map(|d| d.layout(rect, dark)))?;
    match &l.message {
        // a file never holds a chart's fault in place of the chart
        Some(why) if (is_recipe(&data.chart.kind) || is_design(&data.chart.kind)) && !crate::recipes::draw::for_screen() => Err(why.clone()),
        _ => Ok(l),
    }
}

// ------------------------------------------------------------------------------------------------ the numbers as a table

/// A cell of an extended chart's table; a blank is a period a category has no rows in.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Text(String),
    Number(Option<f64>),
}

/// The chart's numbers as a table, unrounded: what the Excel files hold, and what a PowerPoint slide shows for a form it cannot draw.
pub fn table(data: &ExtendedData) -> (Vec<String>, Vec<Vec<Cell>>) {
    let c = &data.chart;
    let text = |s: &str| Cell::Text(s.to_string());
    let num = |v: f64| Cell::Number(Some(v));
    let head = |h: &[&str]| h.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    match &data.own {
        None => {
            let p = &data.pairs;
            let two = !p.v2.is_empty();
            let rows = p.cats.iter().enumerate().map(|(i, k)| [text(k), num(p.v1[i])].into_iter().chain(p.v2.get(i).map(|v| num(*v))).collect()).collect();
            (if two { head(&[&c.cat_col, &c.val_col, &c.val2_col]) } else { head(&[&c.cat_col, &c.val_col]) }, rows)
        }
        Some(Drawing::A(WaveAChart::Gauge { value_label, value, target_label, target, .. })) => {
            let mut rows = vec![vec![text(value_label), num(*value)], vec![text(&format!("Target: {target_label}")), num(*target)]];
            if target_label == "Target" {
                rows[1][0] = text("Target");
            }
            if *target != 0.0 {
                rows.push(vec![text("% of target"), num(value / target * 100.0)]);
            }
            (head(&["Measure", "Number"]), rows)
        }
        Some(Drawing::A(WaveAChart::SmallMultiples { periods, panels, .. })) => {
            let mut h = vec![c.date_col.clone()];
            h.extend(panels.iter().map(|p| p.0.clone()));
            (h, periods.iter().enumerate().map(|(i, p)| std::iter::once(text(p)).chain(panels.iter().map(|(_, v)| Cell::Number(v.get(i).copied().flatten()))).collect()).collect())
        }
        Some(Drawing::B(WaveBChart::Sunburst { roots, .. })) => {
            let rows = roots.iter().flat_map(|r| r.children.iter().map(move |k| vec![text(&r.name), text(&k.name), num(k.total_value())])).collect();
            (head(&[&c.cat_col, &c.level2_col, &c.val_col]), rows)
        }
        Some(Drawing::B(WaveBChart::CalendarHeatmap { entries, .. })) => (head(&[&c.date_col, &c.val_col]), entries.iter().map(|(d, v)| vec![text(&day_after(d, 0)), num(*v)]).collect()),
        Some(Drawing::B(WaveBChart::Candlestick { points, .. })) => {
            (head(&[&c.date_col, "First", "Highest", "Lowest", "Last"]), points.iter().map(|p| vec![text(&p.label), num(p.open), num(p.high), num(p.low), num(p.close)]).collect())
        }
        Some(Drawing::B(WaveBChart::GanttTimeline { first_day, tasks, .. })) => {
            let rows = tasks.iter().map(|t| vec![text(&t.name), text(&day_after(first_day, t.start_day)), text(&day_after(first_day, t.end_day)), num((t.end_day - t.start_day + 1) as f64)]).collect();
            (head(&[&c.cat_col, &c.date_col, &c.end_col, "Days"]), rows)
        }
        Some(Drawing::D(d)) => wave_d_table(c, d),
        Some(Drawing::R(d)) => d.table(),
        Some(Drawing::G(d)) => d.table(),
        Some(_) => (Vec::new(), Vec::new()),
    }
}

/// The numbers of a Wave D chart.
fn wave_d_table(c: &SavedExtendedChart, d: &WaveDChart) -> (Vec<String>, Vec<Vec<Cell>>) {
    let text = |s: &str| Cell::Text(s.to_string());
    let num = |v: f64| Cell::Number(Some(v));
    let head = |h: &[&str]| h.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    let v = d.value_label.as_str();
    match &d.form {
        FormD::Spine { left, right, items } => (head(&[&c.cat_col, left, right]), items.iter().map(|i| vec![text(&i.0), num(i.1), num(i.2)]).collect()),
        FormD::Surplus { base_label, periods, value, base, .. } => {
            let two = !base_label.is_empty();
            let mut h = head(&[&c.date_col, v]);
            if two {
                h.push(base_label.clone());
            }
            (h, periods.iter().enumerate().map(|(i, p)| [text(p), Cell::Number(value[i])].into_iter().chain(two.then(|| Cell::Number(base[i]))).collect()).collect())
        }
        FormD::Lollipop { items } => (head(&[&c.cat_col, v]), items.iter().map(|i| vec![text(&i.0), num(i.1)]).collect()),
        FormD::Bump { periods, lines } => {
            let h = std::iter::once(c.date_col.clone()).chain(lines.iter().map(|l| l.0.clone())).collect();
            (h, periods.iter().enumerate().map(|(k, p)| std::iter::once(text(p)).chain(lines.iter().map(|l| Cell::Number(l.1[k].map(|x| x.0 as f64)))).collect()).collect())
        }
        FormD::DotPlot { first, second, items, .. } => (head(&[&c.cat_col, first, second]), items.iter().map(|i| vec![text(&i.0), num(i.1), num(i.2)]).collect()),
        FormD::Strip { lines } => {
            let rows = lines.iter().flat_map(|(k, dots)| dots.iter().map(move |d| vec![text(k), num(d.lowest), num(d.highest), num(d.rows as f64)])).collect();
            (head(&[&c.cat_col, &format!("{v}, from"), &format!("{v}, to"), "Rows"]), rows)
        }
        FormD::Beeswarm { size_label, dots } => {
            let mut h = head(&[&c.cat_col, v]);
            if !size_label.is_empty() {
                h.push(size_label.clone());
            }
            (h, dots.iter().map(|d| [text(&d.name), num(d.value)].into_iter().chain(d.size.map(num)).collect()).collect())
        }
        FormD::Fan { periods, actual, point, bands } => {
            let rows = periods
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let k = i.checked_sub(actual.len());
                    let band = |j: usize| Cell::Number(k.map(|k| bands[k][j]));
                    vec![text(p), Cell::Number(actual.get(i).copied()), Cell::Number(k.map(|k| point[k])), band(0), band(1), band(2), band(3)]
                })
                .collect();
            (head(&["Month", v, "Forecast (estimate)", "80% low", "80% high", "95% low", "95% high"]), rows)
        }
        FormD::Marimekko { parts, columns } => {
            let h = std::iter::once(c.cat_col.clone()).chain(parts.iter().cloned()).collect();
            (h, columns.iter().map(|(k, x)| std::iter::once(text(k)).chain(x.iter().map(|x| num(*x))).collect()).collect())
        }
        FormD::Arc { items } => {
            let total: f64 = items.iter().map(|i| i.1).sum();
            (head(&[&c.cat_col, v, "% of total"]), items.iter().map(|i| vec![text(&i.0), num(i.1), num(i.1 / total * 100.0)]).collect())
        }
        FormD::FlowMap { places, flows, .. } => (head(&[&c.cat_col, &c.level2_col, v]), flows.iter().map(|f| vec![text(&places[f.from].0), text(&places[f.to].0), num(f.value)]).collect()),
    }
}

/// `table` as text, two decimals.
pub fn number_table(data: &ExtendedData) -> (Vec<String>, Vec<Vec<String>>) {
    let (head, rows) = table(data);
    let text = |c: Cell| match c {
        Cell::Text(s) => s,
        Cell::Number(v) => v.map(|v| crate::models::format_with_commas(v, 2)).unwrap_or_default(),
    };
    (head, rows.into_iter().map(|r| r.into_iter().map(text).collect()).collect())
}
