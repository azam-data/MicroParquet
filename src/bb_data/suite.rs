//! The ready project beside the master file: pivots, charts, a dashboard of several pages and a report over the Bangladesh Bank
//! figures. It is made again after each fetch for as long as nobody has saved it in the app; from then on it is the user's, and only
//! the data under it moves on.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::NaiveDate;

use super::master::{self, HEADLINE_FILE, LATEST_FILE, MASTER_FILE};
use super::run::Report;
use super::store::{self, Filed};
use super::tables::{VALUE, YEARLY};
use crate::charts::spec::{ChartAgg, ChartKind, ChartScale, ChartSpec, Stack};
use crate::dash_columns::CardSpan;
use crate::dashboard::{DashItem, DashItemKind, DashPage, Dashboard, ItemUnit, PageFilter, PageLayout, PageState, TextSize, TextSpec};
use crate::dates::{CalendarSettings, DateFieldRef, DatePart};
use crate::jobs::JobCtx;
use crate::kpi::{KpiSource, KpiSpec, KpiUnit, TableStat};
use crate::models::{CondOp, FilterCondition, IngestionConfig, PivotAgg, PivotDisplay, PivotFieldOrder, PivotFilter, PivotLayout, PivotScale, PivotSpec, PivotValue, TransformStep, ValueLook};
use crate::project::{renewed_file, load_project, write_project, ChartRecipe, FileRecipe, Project, ProjectTab, Recipe, RunRecipe};
use crate::report_studio::{DesignBlock, DesignBlockKind, ReportDesign};
use crate::slicers::{SlicerKind, SlicerLook, SlicerSpec};
use crate::sort_lists::SortOrder;
use crate::tool_runs::{PivotTabRun, ToolRun};

pub const SUITE_NAME: &str = "Bangladesh Bank analysis";

const MASTER: &str = "bb_master";
const LATEST: &str = "bb_latest";
const HEADLINE: &str = "bb_headline";
const AUCTIONS: &str = "bb_auctions";

const MONTH: &str = "Month";
const MONTHS: &str = "Several months";
const YEAR: &str = "Fiscal year";
const DAY: &str = "Day";

/// Where the project is, in the folder of the tables.
pub fn path_in(folder: &Path) -> PathBuf {
    crate::project::with_project_ext(folder.join(SUITE_NAME))
}

/// After a fetch: the master and the tables made from it, then the project over them. Returns where the project is.
pub fn renew(folder: &Path, ctx: &JobCtx) -> Result<Option<PathBuf>> {
    ctx.set_progress("Putting the master file together", None);
    master::rebuild(folder, ctx)?;
    prepare(folder)
}

/// Writes the project, unless the one in the folder was saved in the app. Returns where it is, or `None` when there is no master yet.
pub fn prepare(folder: &Path) -> Result<Option<PathBuf>> {
    let path = path_in(folder);
    if path.is_file() {
        // `saved_at` is filled by every save in the app, and is left empty here
        match load_project(&path) {
            Ok(p) if p.saved_at.is_empty() => {}
            _ => return Ok(Some(path)),
        }
    }
    let all = store::load_filed(&folder.join(MASTER_FILE))?;
    if all.is_empty() {
        return Ok(None);
    }
    write_project(&path, &build(folder, &all)?).context("The ready-made analysis could not be written")?;
    Ok(Some(path))
}

/// Which rows of the master a chart or a pivot reads. An empty list takes them all.
#[derive(Clone, Copy, Default)]
struct Rows {
    report: &'static str,
    tables: &'static [&'static str],
    indicators: &'static [&'static str],
    measures: &'static [&'static str],
    spans: &'static [&'static str],
    newest: bool,
}

const MEI: &str = Report::Major.name();
const WEEKLY: &str = Report::Weekly.name();
const REMITTANCE: &str = Report::Remittance.name();
const BORROWING: &str = Report::Borrowing.name();

impl Rows {
    const fn of(report: &'static str, tables: &'static [&'static str], spans: &'static [&'static str]) -> Rows {
        Rows { report, tables, indicators: &[], measures: &[VALUE], spans, newest: false }
    }
    const fn only(mut self, indicators: &'static [&'static str]) -> Rows {
        self.indicators = indicators;
        self
    }
    const fn measure(mut self, measures: &'static [&'static str]) -> Rows {
        self.measures = measures;
        self
    }
    const fn newest(mut self) -> Rows {
        self.newest = true;
        self
    }

    fn lists(&self) -> Vec<(&'static str, Vec<String>)> {
        let own = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut out = vec![("Report", own(&[self.report])), ("Table", own(self.tables)), ("Indicator", own(self.indicators)), ("Measure", own(self.measures)), ("Period type", own(self.spans))];
        if self.newest {
            out.push(("Newest", own(&["Yes"])));
        }
        out.retain(|(_, v)| !v.is_empty());
        out
    }

    /// The column that names the lines: the short name where the title says the rest.
    fn names(&self) -> &'static str {
        match self.tables {
            [table] if store::SHARED_NAMES.iter().any(|(t, _)| t == table) => store::ITEM,
            _ => "Indicator",
        }
    }

    fn take<'a>(&self, all: &'a [Filed]) -> Vec<&'a Filed> {
        let has = |l: &[&str], v: &str| l.is_empty() || l.contains(&v);
        all.iter()
            .filter(|f| f.report == self.report && has(self.tables, &f.figure.table) && has(self.indicators, &f.figure.indicator) && has(self.measures, &f.figure.measure) && has(self.spans, f.figure.period.span.words()))
            .collect()
    }
}

/// A chart over the master: its rows, its form and whether it runs over the months or shows one bar for each line of the newest issue.
struct Chart {
    key: &'static str,
    title: &'static str,
    kind: ChartKind,
    stacked: bool,
    rows: Rows,
}

const fn chart(key: &'static str, title: &'static str, kind: ChartKind, rows: Rows) -> Chart {
    Chart { key, title, kind, stacked: false, rows }
}
const fn stacked(mut c: Chart) -> Chart {
    c.stacked = true;
    c
}

const CHARTS: &[Chart] = &[
    // External sector
    chart("c_reserves", "Foreign exchange reserves (million US$)", ChartKind::Line, Rows::of(MEI, &["Foreign exchange reserves"], &[MONTH])),
    chart("c_reserves_week", "Foreign exchange reserves, average of the weeks (billion US$)", ChartKind::Line, Rows::of(WEEKLY, &["Reserves, exchange rate and call money"], &[DAY]).only(&["Foreign exchange reserve", "Foreign exchange reserve (BPM6)"])),
    chart("c_remittance", "Workers' remittance (million US$ a month)", ChartKind::Bar, Rows::of(REMITTANCE, &["Remittance by month"], &[MONTH])),
    chart("c_trade", "Exports and imports (million US$ a month)", ChartKind::Line, Rows::of(MEI, &["Exports", "Imports and import L/Cs"], &[MONTH]).only(&["Exports", "Imports, customs-based (C&F)"])),
    chart("c_dollar", "US dollar, month end (BDT)", ChartKind::Line, Rows::of(MEI, &["Exchange rates"], &[MONTH]).only(&["US dollar, month end"])),
    chart("c_lcs", "Import L/Cs opened and settled (million US$ a month)", ChartKind::Bar, Rows::of(MEI, &["Imports and import L/Cs"], &[MONTH]).only(&["Import L/Cs, opening", "Import L/Cs, settlement"])),
    chart("c_bop", "Balance of payments since July (million US$)", ChartKind::Bar, Rows::of(MEI, &["Balance of payments"], &[MONTH, MONTHS, YEAR]).only(&["Current account balance", "Financial account", "Overall balance"])),
    chart("c_remit_country", "Remittance by country since July (million US$)", ChartKind::Bar, Rows::of(MEI, &["Workers' remittances by country"], &[MONTHS]).only(&[
        "Workers' remittances, Italy", "Workers' remittances, Kuwait", "Workers' remittances, Malaysia", "Workers' remittances, Oman", "Workers' remittances, Qatar", "Workers' remittances, Saudi Arabia", "Workers' remittances, Singapore",
        "Workers' remittances, United Arab Emirates", "Workers' remittances, United Kingdom", "Workers' remittances, United States", "Workers' remittances, other countries",
    ]).newest()),
    chart("c_exports_goods", "Exports by product since July (million US$)", ChartKind::Bar, Rows::of(MEI, &["Exports by category"], &[MONTHS]).only(&[
        "Exports, agricultural products", "Exports, chemical products", "Exports, engineering products", "Exports, frozen and live fish", "Exports, home textiles", "Exports, jute and jute goods", "Exports, knitwear",
        "Exports, leather and leather products", "Exports, others", "Exports, plastic products", "Exports, woven garments",
    ]).newest()),
    // Money, prices and rates
    chart("c_inflation", "Inflation, point to point (%)", ChartKind::Line, Rows::of(MEI, &["Consumer prices"], &[MONTH]).only(&["Inflation general, point to point", "Inflation food, point to point", "Inflation non-food, point to point"])),
    chart("c_wages", "Prices and wages, growth in a year (%)", ChartKind::Line, Rows::of(MEI, &["Consumer prices", "Wage rates"], &[MONTH]).only(&["Inflation general, point to point", "Wage growth, general"])),
    chart("c_policy", "Policy rates and call money (%)", ChartKind::Line, Rows::of(MEI, &["Yields and policy rates"], &[MONTH]).only(&["Policy rate (repo)", "Standing deposit facility rate (SDF)", "Standing lending facility rate (SLF)", "Call money rate"])),
    chart("c_money_growth", "Money and credit, growth in a year (%)", ChartKind::Line, Rows::of(WEEKLY, &["Money and credit"], &[MONTH]).only(&["Broad money (M2)", "Credit to the private sector", "Net credit to the government"]).measure(&[YEARLY])),
    chart("c_credit", "Credit to the private sector and the government (BDT crore)", ChartKind::Line, Rows::of(WEEKLY, &["Money and credit"], &[MONTH]).only(&["Credit to the private sector", "Net credit to the government"])),
    chart("c_spread", "Interest rates of all banks (%)", ChartKind::Line, Rows::of(MEI, &["Interest rate spread"], &[MONTH]).only(&["All banks, deposit rate", "All banks, advance rate", "All banks, spread"])),
    // Government finance
    stacked(chart("c_debt", "Government domestic debt (BDT crore)", ChartKind::Bar, Rows::of(BORROWING, &["Net government domestic borrowing"], &[MONTH]).only(&["Outstanding borrowing, banks", "Outstanding borrowing, non-bank sources"]))),
    chart("c_borrowing", "Net government borrowing since July (BDT crore)", ChartKind::Bar, Rows::of(BORROWING, &["Net government domestic borrowing"], &[MONTH, MONTHS, YEAR]).only(&["Net borrowing since July, banks", "Net borrowing since July, non-bank sources"])),
    chart("c_savings", "Savings certificates, net sale (BDT crore a month)", ChartKind::Bar, Rows::of(MEI, &["National savings certificates"], &[MONTH]).only(&["National savings certificates, net sale"])),
    chart("c_tax", "Tax revenue of NBR (BDT crore a month)", ChartKind::Bar, Rows::of(WEEKLY, &["Tax revenue (NBR)"], &[MONTH])),
    // Banks and markets
    chart("c_classified", "Classified loans (% of all loans)", ChartKind::Bar, Rows::of(WEEKLY, &["Classified loans"], &[MONTH]).only(&["Classified loans to total outstanding"])),
    chart("c_liquidity", "Liquidity ratios of banks (%)", ChartKind::Line, Rows::of(MEI, &["Liquidity ratios"], &[MONTH])),
    chart("c_dsex", "Share index DSEX, average of the weeks", ChartKind::Line, Rows::of(WEEKLY, &["Share price indices"], &[DAY]).only(&["DSE broad index (DSEX)"])),
    chart("c_industry", "Industrial production, growth in a year (%)", ChartKind::Bar, Rows::of(MEI, &["Industrial production"], &[MONTH]).measure(&[YEARLY])),
];

/// A pivot over the master: lines down, months across (the newest first).
struct Pivot {
    key: &'static str,
    title: &'static str,
    rows: Rows,
}

const PIVOTS: &[Pivot] = &[
    Pivot { key: "p_bop", title: "Balance of payments since July (million US$)", rows: Rows::of(MEI, &["Balance of payments"], &[MONTH, MONTHS, YEAR]) },
    Pivot { key: "p_remit_country", title: "Remittance by country since July (million US$)", rows: Rows::of(MEI, &["Workers' remittances by country"], &[MONTH, MONTHS, YEAR]) },
    Pivot { key: "p_imports", title: "Imports by product since July (million US$)", rows: Rows::of(MEI, &["Imports by category"], &[MONTH, MONTHS, YEAR]) },
    Pivot { key: "p_exports", title: "Exports by product since July (million US$)", rows: Rows::of(MEI, &["Exports by category"], &[MONTH, MONTHS, YEAR]) },
    Pivot { key: "p_prices", title: "Prices and wages", rows: Rows::of(MEI, &["Consumer prices", "Wage rates"], &[MONTH]) },
    Pivot { key: "p_money", title: "Money and credit (BDT crore)", rows: Rows::of(WEEKLY, &["Money and credit"], &[MONTH]) },
    Pivot { key: "p_rates", title: "Yields and policy rates (%)", rows: Rows::of(MEI, &["Yields and policy rates"], &[MONTH]) },
    Pivot { key: "p_spread", title: "Interest rate spread (%)", rows: Rows::of(MEI, &["Interest rate spread"], &[MONTH]) },
    Pivot { key: "p_borrowing", title: "Government borrowing since July (BDT crore)", rows: Rows::of(BORROWING, &["Net government domestic borrowing"], &[MONTH, MONTHS, YEAR]) },
    Pivot { key: "p_borrow_banks", title: "Government borrowing from banks, by instrument (BDT crore)", rows: Rows::of(BORROWING, &["Borrowing from the banking system (Annex 1)"], &[MONTH, MONTHS, YEAR]) },
    Pivot { key: "p_borrow_other", title: "Government borrowing outside banks, by instrument (BDT crore)", rows: Rows::of(BORROWING, &["Borrowing from non-bank sources (Annex 2)"], &[MONTH, MONTHS, YEAR]) },
    Pivot { key: "p_tax", title: "Tax revenue (BDT crore)", rows: Rows::of(MEI, &["Tax revenue"], &[MONTH]) },
    Pivot { key: "p_liquid", title: "Liquid assets by bank group (BDT crore)", rows: Rows::of(MEI, &["Liquid assets by bank group"], &[MONTH]) },
];

/// The cards on the first page, by key figure.
const CARDS: [&str; 8] = ["Gross reserves", "US dollar rate", "Remittance, month", "Inflation, point to point", "Policy rate (repo)", "364-day bill, cut-off yield", "Credit to the private sector", "Classified loans"];

const PAGES: &[(&str, &[&str])] = &[
    ("External sector", &["c_reserves|c_reserves_week", "c_remittance", "c_trade", "c_dollar", "c_lcs", "c_bop", "c_remit_country", "c_exports_goods", "p_bop"]),
    ("Money, prices and rates", &["c_inflation", "c_wages", "c_policy", "c_spread", "c_money_growth", "c_credit", "p_money"]),
    ("Government finance", &["c_debt", "c_borrowing", "c_savings", "c_tax", "p_borrow_banks", "p_borrow_other"]),
    ("Treasury auctions", &["a_bills", "a_bonds", "a_raised", "p_auctions"]),
    ("Banks and markets", &["c_classified", "c_liquidity", "c_dsex", "c_industry", "p_spread", "p_liquid"]),
];

fn month_of(column: &str) -> DateFieldRef {
    DateFieldRef::new(column, DatePart::MonthYear, CalendarSettings::default())
}

fn by_month() -> SortOrder {
    SortOrder::Calendar { week_start: CalendarSettings::default().week_start }
}

/// No month or line is put together with others as "Other": an average of them would mean nothing.
const EVERY: usize = 10_000;

fn plain(field: &str, agg: PivotAgg, decimals: Option<u8>) -> PivotValue {
    PivotValue { field: field.into(), agg, look: ValueLook { scale: PivotScale::Plain, decimals, ..Default::default() }, ..Default::default() }
}

fn conditions(lists: impl IntoIterator<Item = (&'static str, Vec<String>)>) -> Vec<FilterCondition> {
    lists.into_iter().map(|(column, values)| FilterCondition { column: column.into(), op: CondOp::InList, value: values.join(", "), values, ..Default::default() }).collect()
}

/// Bars are for the last three years: more of them can't be read side by side, and the history only grows.
fn recent() -> FilterCondition {
    FilterCondition { column: store::MONTHS_BACK.into(), op: CondOp::Lt, value: "36".into(), ..Default::default() }
}

struct Maker<'a> {
    all: &'a [Filed],
    tabs: Vec<ProjectTab>,
}

impl Maker<'_> {
    fn has(&self, key: &str) -> bool {
        self.tabs.iter().any(|t| t.key == key)
    }
    fn is_chart(&self, key: &str) -> bool {
        self.tabs.iter().any(|t| t.key == key && matches!(t.recipe, Recipe::Chart(_)))
    }
    fn add(&mut self, key: &str, title: &str, recipe: Recipe) {
        self.tabs.push(ProjectTab { key: key.into(), title: title.into(), nickname: None, recipe, steps: Vec::new(), col_formats: Default::default(), summary: Default::default(), control_col: None, chart: None });
    }

    fn file(&mut self, folder: &Path, key: &str, name: &str) -> Result<()> {
        let path = folder.join(name);
        if path.is_file() {
            let source = renewed_file(&path, folder)?;
            self.add(key, name.trim_end_matches(".parquet"), Recipe::File(FileRecipe { source, is_parquet: true, config: IngestionConfig::default() }));
        }
        Ok(())
    }

    fn pivot(&mut self, key: &str, title: &str, source: &str, mut spec: PivotSpec) {
        spec.data_tab = source.into();
        self.add(key, title, Recipe::Run(RunRecipe { run: ToolRun::PivotTab(PivotTabRun { source: source.into(), pivot: Some(TransformStep::from_pivot_spec(spec)) }), stack_files: Vec::new() }));
    }

    /// A chart, when the master has enough for one: two periods, or two lines of the newest issue.
    fn chart(&mut self, c: &Chart) {
        let rows = c.rows.take(self.all);
        let ends: BTreeSet<NaiveDate> = rows.iter().map(|f| f.figure.period.end).collect();
        let lines: BTreeSet<&str> = rows.iter().map(|f| f.figure.indicator.as_str()).collect();
        if if c.rows.newest { lines.len() < 2 } else { ends.len() < 2 } {
            return;
        }
        let month = month_of("Period end");
        let mut spec = ChartSpec { value: Some("Value".into()), agg: ChartAgg::Average, kind: c.kind, scale: ChartScale::Plain, title: c.title.into(), subtitle: format!("Bangladesh Bank, {}", c.rows.report), filters: conditions(c.rows.lists()), data_tab: MASTER.into(), top_n: EVERY, ..Default::default() };
        if c.rows.newest {
            // the legend says which months the figures are for
            spec.category = c.rows.names().into();
            spec.series = Some("Period".into());
            spec.horizontal = true;
            spec.by_value = true;
            spec.labels.decimals = Some(0);
        } else {
            spec.category = month.name.clone();
            spec.order = by_month();
            spec.category_part = Some(month);
            spec.series = Some(c.rows.names().into());
        }
        if c.kind == ChartKind::Bar && !c.rows.newest {
            spec.filters.push(recent());
        }
        if c.stacked {
            spec.stack = Stack::Stacked;
        }
        self.add(c.key, c.title, Recipe::Chart(ChartRecipe { source: MASTER.into(), spec }));
    }

    fn lines_by_month(&mut self, p: &Pivot) {
        let rows = p.rows.take(self.all);
        let Some(first) = rows.first() else { return };
        let month = month_of("Period end");
        let mut field_orders = vec![PivotFieldOrder { field: month.name.clone(), order: by_month(), descending: true }];
        let values = super::mei::printed_order(&first.figure.table);
        if !values.is_empty() {
            field_orders.push(PivotFieldOrder { field: p.rows.names().into(), order: SortOrder::List { name: String::new(), values, case_insensitive: true }, descending: false });
        }
        let decimals = if rows.iter().all(|f| f.figure.value.fract() == 0.0) { 0 } else { 2 };
        self.pivot(p.key, p.title, MASTER, PivotSpec {
            rows: vec![p.rows.names().into(), "Unit".into()],
            columns: vec![month.name.clone()],
            values: vec![plain("Value", PivotAgg::Average, Some(decimals))],
            filters: p.rows.lists().into_iter().map(|(field, v)| PivotFilter { field: field.into(), values: v.into_iter().map(Some).collect() }).collect(),
            date_fields: vec![month],
            field_orders,
            ..no_totals()
        });
    }

    /// The auctions have a table of their own, where a yield can be weighted with the amount sold.
    fn auctions(&mut self) {
        let rows = Rows { report: Report::Auctions.name(), ..Default::default() }.take(self.all);
        if !self.has(AUCTIONS) || rows.iter().map(|f| f.figure.period.end).collect::<BTreeSet<_>>().len() < 2 {
            return;
        }
        let month = month_of("Issue date");
        let base = ChartSpec { category: month.name.clone(), category_part: Some(month.clone()), scale: ChartScale::Plain, subtitle: format!("Bangladesh Bank, {}", Report::Auctions.name()), data_tab: AUCTIONS.into(), top_n: EVERY, order: by_month(), ..Default::default() };
        for (key, title, kind) in [("a_bills", "Treasury bills, cut-off yield (%)", "Treasury bill"), ("a_bonds", "Treasury bonds, cut-off yield (%)", "Treasury bond")] {
            let spec = ChartSpec {
                series: Some("Security".into()), value: Some(master::CUT_OFF.into()), weight: Some(SOLD.into()), agg: ChartAgg::WeightedAvg, kind: ChartKind::Line, title: title.into(),
                filters: conditions([("Type", vec![kind.to_string()])]), ..base.clone()
            };
            self.add(key, title, Recipe::Chart(ChartRecipe { source: AUCTIONS.into(), spec }));
        }
        let title = "Raised at auctions (BDT crore a month)";
        let spec = ChartSpec { series: Some("Type".into()), value: Some(SOLD.into()), kind: ChartKind::Bar, stack: Stack::Stacked, title: title.into(), filters: vec![recent()], ..base };
        self.add("a_raised", title, Recipe::Chart(ChartRecipe { source: AUCTIONS.into(), spec }));
        self.pivot("p_auctions", "Auctions by month and security", AUCTIONS, PivotSpec {
            rows: vec![month.name.clone(), "Type".into(), "Security".into()],
            values: vec![
                plain("Received, face value (BDT crore)", PivotAgg::Sum, Some(0)),
                plain(SOLD, PivotAgg::Sum, Some(0)),
                PivotValue { weight_col: Some(SOLD.into()), ..plain(master::CUT_OFF, PivotAgg::WeightedAvg, Some(2)) },
            ],
            field_orders: vec![PivotFieldOrder { field: month.name.clone(), order: by_month(), descending: true }],
            date_fields: vec![month],
            ..no_totals()
        });
    }
}

const SOLD: &str = "Accepted, face value (BDT crore)";

/// Lines of different things are not added up.
fn no_totals() -> PivotSpec {
    PivotSpec { row_totals: false, column_totals: false, subtotals: false, layout: PivotLayout::SideBySide, display: PivotDisplay::default(), ..Default::default() }
}

fn build(folder: &Path, all: &[Filed]) -> Result<Project> {
    let mut m = Maker { all, tabs: Vec::new() };
    m.file(folder, MASTER, MASTER_FILE)?;
    m.file(folder, LATEST, LATEST_FILE)?;
    m.file(folder, HEADLINE, HEADLINE_FILE)?;
    m.file(folder, AUCTIONS, Report::Auctions.file())?;
    let names = |pick: fn(&master::Latest) -> &str| {
        let mut values: Vec<String> = master::latest(all).iter().map(|l| pick(l).to_string()).collect();
        values.dedup();
        SortOrder::List { name: String::new(), values, case_insensitive: true }
    };
    let field_orders = [
        PivotFieldOrder { field: "Group".into(), order: names(|l| l.group), descending: false },
        PivotFieldOrder { field: "Key figure".into(), order: names(|l| l.name), descending: false },
    ];
    let of_latest = |rows: &[&str], values: &[&str]| PivotSpec {
        rows: rows.iter().map(|r| r.to_string()).collect(),
        values: values.iter().map(|f| plain(f, PivotAgg::Average, Some(2))).collect(),
        field_orders: field_orders.iter().filter(|o| rows.contains(&o.field.as_str())).cloned().collect(),
        ..no_totals()
    };
    m.pivot("p_latest", "Key figures", LATEST, of_latest(&["Group", "Key figure", "Unit", "Latest period"], &["Latest", "Before", "Change", "A year ago", "Change in a year", "Change in a year %"]));
    // as wide as a page of paper
    m.pivot("p_latest_page", "Key figures for the report", LATEST, of_latest(&["Key figure", "Unit", "Latest period"], &["Latest", "Before", "A year ago"]));
    for p in PIVOTS {
        m.lines_by_month(p);
    }
    let month = month_of("Period end");
    m.pivot("p_any", "Any table of the reports", MASTER, PivotSpec {
        rows: ["Table", "Indicator", "Measure", "Unit", "Period type"].map(String::from).to_vec(),
        columns: vec![month.name.clone()],
        values: vec![plain("Value", PivotAgg::Average, Some(2))],
        field_orders: vec![PivotFieldOrder { field: month.name.clone(), order: by_month(), descending: true }],
        date_fields: vec![month],
        ..no_totals()
    });
    for c in CHARTS {
        // the weekly reserves stand in for the monthly ones
        if c.key != "c_reserves_week" || !m.has("c_reserves") {
            m.chart(c);
        }
    }
    m.auctions();
    let (dashboard, report) = (dashboard(&m), report(&m));
    Ok(Project { active_tab: MASTER.into(), tabs: m.tabs, dashboard: Some(dashboard), report_design: Some(report), ..Default::default() })
}

fn item(id: String, kind: DashItemKind, cols: u8, height: u16) -> DashItem {
    // the amounts are in the unit their name says
    DashItem { id, kind, unit: Some(ItemUnit::Absolute), span: Some(CardSpan { cols, height }), ..Default::default() }
}

fn cards(all: &[Filed]) -> Vec<DashItem> {
    let latest = master::latest(all);
    CARDS
        .iter()
        .filter_map(|name| latest.iter().find(|l| l.name == *name && l.now.is_some()))
        .enumerate()
        .map(|(i, l)| {
            let column = master::headline_column(l.name, l.unit);
            let spec = KpiSpec { title: column.clone(), source: KpiSource::Value { tab: HEADLINE.into(), value: PivotValue { field: column, agg: PivotAgg::Average, ..Default::default() } }, unit: KpiUnit::Absolute, decimals: l.decimals.clamp(0, 4) as usize, table_stat: Some(TableStat::Value), ..Default::default() };
            item(format!("k{}", i + 1), DashItemKind::Kpi(spec), 3, 108)
        })
        .collect()
}

/// The first of "a|b" the project has.
fn first_of<'a>(m: &Maker, keys: &'a str) -> Option<&'a str> {
    keys.split('|').find(|k| m.has(k))
}

fn since(tab: &str, field: &str) -> (PageFilter, DashItem) {
    let id = format!("f_{tab}");
    let filter = PageFilter { id: id.clone(), label: "Period".into(), tab: tab.into(), field: field.into(), kind: SlicerKind::DateRange, ..Default::default() };
    (filter, item(format!("s_{tab}"), DashItemKind::Slicer(SlicerSpec { filter: id, look: SlicerLook::List }), 12, 96))
}

fn dashboard(m: &Maker) -> Dashboard {
    let page = |n: usize, title: &str| DashPage { id: format!("p{n}"), title: title.into(), layout: PageLayout::Columns, ..Default::default() };
    let mut first = page(1, "Overview");
    first.items = cards(m.all);
    for key in ["c_reserves|c_reserves_week", "c_remittance", "c_inflation", "a_bills"] {
        if let Some(k) = first_of(m, key) {
            first.items.push(item(format!("i_{k}"), DashItemKind::Chart(k.into()), 6, 260));
        }
    }
    first.items.push(item("i_p_latest".into(), DashItemKind::Pivot("p_latest".into()), 12, 520));
    let mut pages = vec![first];
    for (title, keys) in PAGES {
        let found: Vec<&str> = keys.iter().filter_map(|k| first_of(m, k)).collect();
        if found.is_empty() {
            continue;
        }
        let mut p = page(pages.len() + 1, title);
        let (filter, slicer) = if keys.contains(&"p_auctions") { since(AUCTIONS, "Issue date") } else { since(MASTER, "Period end") };
        p.filters.push(filter);
        p.items.push(slicer);
        let charts = found.iter().filter(|k| m.is_chart(k)).count();
        for (i, k) in found.into_iter().enumerate() {
            // an odd chart takes the whole line
            let wide = charts % 2 == 1 && i + 1 == charts;
            let (kind, cols, height) = if m.is_chart(k) { (DashItemKind::Chart(k.into()), if wide { 12 } else { 6 }, 270) } else { (DashItemKind::Pivot(k.into()), 12, 420) };
            p.items.push(item(format!("i_{k}"), kind, cols, height));
        }
        pages.push(p);
    }
    let mut any = page(pages.len() + 1, "Any table");
    any.items.push(item("t_any".into(), DashItemKind::Text(TextSpec { text: "Pick a table to see all its lines, month by month.".into(), size: TextSize::Small, ..Default::default() }), 12, 96));
    for (i, (field, look)) in [("Report", SlicerLook::Dropdown), ("Table", SlicerLook::Dropdown), ("Measure", SlicerLook::Dropdown), ("Period type", SlicerLook::Dropdown)].into_iter().enumerate() {
        let id = format!("f{}", i + 1);
        any.filters.push(PageFilter { id: id.clone(), label: field.into(), tab: MASTER.into(), field: field.into(), multi: true, ..Default::default() });
        any.items.push(item(format!("s{}", i + 1), DashItemKind::Slicer(SlicerSpec { filter: id, look }), 3, 110));
    }
    // all the tables at once are thousands of lines
    let table = ["Foreign exchange reserves", "Remittance by month"].into_iter().find(|t| m.all.iter().any(|f| f.figure.table == *t)).map(str::to_string).or_else(|| m.all.first().map(|f| f.figure.table.clone()));
    let mut state = PageState::default();
    if let Some(slot) = state.filter_picks.get_mut(1) {
        *slot = table.map(|t| vec![t]);
    }
    any.state = state;
    any.items.push(item("i_p_any".into(), DashItemKind::Pivot("p_any".into()), 12, 520));
    pages.push(any);
    Dashboard { id: "bb".into(), title: SUITE_NAME.into(), pages, ..Default::default() }
}

fn report(m: &Maker) -> ReportDesign {
    let mut blocks: Vec<DesignBlock> = Vec::new();
    let mut add = |kind: DesignBlockKind, width: u8, beside: bool, height_mm: u16| {
        let id = format!("b{}", blocks.len() + 1);
        blocks.push(DesignBlock { id, kind, width, beside, height_mm, unit: Some(ItemUnit::Absolute), ..Default::default() });
    };
    add(DesignBlockKind::Heading { text: "Key figures".into() }, 100, false, 0);
    add(DesignBlockKind::Text { template: "The newest figures Bangladesh Bank has published, with the period each is for.".into() }, 100, false, 0);
    add(DesignBlockKind::Table { tab: "p_latest_page".into() }, 100, false, 0);
    for (title, keys) in PAGES {
        let charts: Vec<&str> = keys.iter().filter_map(|k| first_of(m, k)).filter(|k| m.is_chart(k)).collect();
        if charts.is_empty() {
            continue;
        }
        add(DesignBlockKind::PageBreak, 100, false, 0);
        add(DesignBlockKind::Heading { text: title.to_string() }, 100, false, 0);
        for (i, k) in charts.iter().enumerate() {
            add(DesignBlockKind::Chart { tab: k.to_string() }, 50, i % 2 == 1, 65);
        }
    }
    add(DesignBlockKind::Text { template: "Source: Bangladesh Bank, www.bb.org.bd.".into() }, 100, false, 0);
    let next_id = blocks.len() as u64 + 1;
    ReportDesign { title: SUITE_NAME.into(), data_tab: LATEST.into(), blocks, next_id, ..Default::default() }
}
