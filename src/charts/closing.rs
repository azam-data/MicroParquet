//! Final check (24 Dec 2026): a balance is never added across dates on a chart. The owner's rule (7 Dec 2026) already held on pivots
//! and KPI cards; the v6 Visuals page, Dashboard chart cards and "More charts" added the balances of every date in the file together.
//!
//! On a table with a snapshot date column, a chart reads each balance on the table's last date, or on the last date of each period when
//! the chart is split by that date ("As_Of_Date \u{203a} Month"). As on a pivot, that date is the table's, before the chart's filters: a
//! branch with no row on it is 0. A rate weighted by the balance follows it. The chart says so in a note, which every output carries. Which columns these are is worked out from the table each time and never saved.

use crate::charts::spec::{ChartAgg, ChartSpec};
use crate::models::{FilterCondition, TabSource};
use crate::treat_as::Roles;
use anyhow::{Context, Result};
use polars::prelude::*;

/// A balance column and the date column it is a balance on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClosingColumn {
    pub column: String,
    pub date: String,
}

/// The snapshot date column of a table with these columns, or `None`: no date, only a deal's own (a maturity date), or several and no
/// name says which.
pub fn date_of(schema: &Schema) -> Option<String> {
    let dates: Vec<String> = schema.iter().filter(|(_, t)| matches!(t, DataType::Date | DataType::Datetime(_, _))).map(|(n, _)| n.to_string()).collect();
    crate::measures::snapshot_column(&dates, None)
}

/// The columns among `used` that are balances of a table with these columns.
pub fn columns_of(schema: &Schema, roles: &Roles, used: impl IntoIterator<Item = String>) -> Vec<ClosingColumn> {
    let Some(date) = date_of(schema) else { return Vec::new() };
    let mut out: Vec<ClosingColumn> = Vec::new();
    for column in used {
        let number = schema.get(column.as_str()).is_some_and(|t| t.is_numeric());
        if number && roles.is_balance(&column) && !roles.is_rate(&column) && !out.iter().any(|c| c.column == column) {
            out.push(ClosingColumn { column, date: date.clone() });
        }
    }
    out
}

/// The spec with the balances it reads on their last date. A chart of time values (Closing balance, a shift) or of the old chart
/// builder on a date-linked tab (`data_tab`) has its own rule for dates, and a Python chart its own script: both are left alone.
pub fn mark(spec: ChartSpec, lf: &LazyFrame, base: &TabSource) -> Result<ChartSpec> {
    mark_as(spec, lf, &Roles::of_source(base))
}

/// [`mark`] for a table that is not a tab's (an item of a report pack), with the Treat as choices given.
pub fn mark_as(mut spec: ChartSpec, lf: &LazyFrame, roles: &Roles) -> Result<ChartSpec> {
    let measures = spec.measure_list();
    spec.closing = if spec.python.is_some() || !spec.data_tab.is_empty() || measures.iter().any(|m| m.time.is_some()) {
        Vec::new()
    } else {
        let schema = lf.clone().collect_schema().context("Chart: could not read the columns of the table")?;
        let linked = |c: &String| spec.value_models.iter().any(|f| f.name == *c);
        let used = measures.iter().filter_map(|m| match m.agg {
            ChartAgg::Count => None,
            ChartAgg::WeightedAvg => m.weight.clone(),
            _ => m.column.clone(),
        });
        columns_of(&schema, roles, used.filter(|c| !linked(c)).collect::<Vec<_>>())
    };
    Ok(spec)
}

/// Whether a condition picks dates: it is on the date the balances are on, a part of it, or a field of the Calendar. Such a condition
/// is the reader's own choice of date, so the last date is the last one it leaves; any other condition only picks rows.
fn picks_dates(c: &FilterCondition, date: &str) -> bool {
    match &c.lookup {
        Some(f) => crate::model::scope().and_then(|s| s.calendar.as_ref().map(|k| k.tab == f.lookup_tab)).unwrap_or(false),
        None => c.column == date,
    }
}

/// The table the last date is read from, when `conditions` pick rows of it: the whole table on the dates they leave. `None` when they
/// pick nothing but dates, so that the rows they leave are that table already.
pub fn before_filters(lf: &LazyFrame, conditions: &[FilterCondition], date: &str) -> Result<Option<LazyFrame>> {
    let dates: Vec<FilterCondition> = conditions.iter().filter(|c| picks_dates(c, date)).cloned().collect();
    if dates.len() == conditions.len() {
        return Ok(None);
    }
    if dates.is_empty() {
        return Ok(Some(lf.clone()));
    }
    crate::engine::filter_by_conditions(lf.clone(), &dates).map(Some).context("Chart: the filter on the date could not be applied")
}

/// The dates the balances of a chart are read on, as a pivot does: the last date of the table, or of each period, whatever rows the
/// chart's filters leave. A branch with no row on that date has no balance: 0, never the balance of an earlier date.
#[derive(Clone, Debug)]
pub struct LastDays {
    date: String,
    days: Vec<i32>,
    /// What the chart says about it.
    pub notes: Vec<String>,
}

/// How the note begins when the filters leave no row on the last date.
pub const NO_ROWS_ON_DATE: &str = "The filters leave no rows on the last date";

/// The column `mark_rows` adds: whether the row is on the date its balance is read.
pub const ON_LAST: &str = "__on_last_date";

/// The last dates of `whole` (the table before the filters that pick rows), overall or for each value of `periods` (columns of it that
/// split the chart by the date, with the words for the note). `shown` is what those filters leave, when there are some. `None` when
/// there is nothing to choose: no balance, or one date only.
pub fn last_days(whole: &LazyFrame, shown: Option<&LazyFrame>, closing: &[ClosingColumn], periods: &[(String, String)]) -> Result<Option<LastDays>> {
    let Some(date) = closing.first().map(|c| c.date.clone()) else { return Ok(None) };
    let unread = || format!("Chart: the dates of '{date}' could not be read");
    let day = || col(date.as_str()).cast(DataType::Date).cast(DataType::Int32);
    let by: Vec<Expr> = if periods.is_empty() { vec![lit(1).alias("__all")] } else { periods.iter().map(|(c, _)| col(c.as_str())).collect() };
    // a date is in one period only, so the last dates of the periods say for every row whether it counts
    let seen = whole.clone().filter(day().is_not_null()).group_by(by).agg([day().max().alias("__last"), day().n_unique().alias("__n")]).collect().with_context(unread)?;
    let dates: u64 = seen.column("__n")?.cast(&DataType::UInt64)?.u64()?.into_iter().flatten().sum();
    if dates < 2 {
        return Ok(None);
    }
    let days: Vec<i32> = seen.column("__last")?.i32()?.into_iter().flatten().collect();
    let last = days.iter().max().and_then(|d| crate::dates::date_from_days(*d)).map(|d| d.format("%-d %b %Y").to_string()).unwrap_or_else(|| "the last date".to_string());
    let mut out = LastDays { date: date.clone(), days, notes: Vec::new() };
    let left = shown.unwrap_or(whole).clone().select([crate::merged_rows::count_where(crate::merged_rows::of(shown.unwrap_or(whole)), day().is_null()).cast(DataType::UInt64).alias("blank"), out.on_last().cast(DataType::UInt64).sum().alias("on")]).collect().with_context(unread)?;
    let count = |name: &str| -> Result<u64> { Ok(left.column(name)?.cast(&DataType::UInt64)?.u64()?.get(0).unwrap_or(0)) };
    let names: Vec<&str> = closing.iter().map(|c| c.column.as_str()).collect();
    let when = match periods.first() {
        Some((_, word)) => format!("on the last date of each {word}"),
        None => format!("on {last}"),
    };
    let mut note = format!("{}: closing balance {when} ('{date}' has {dates} dates).", names.join(", "));
    let blank = count("blank")?;
    if blank > 0 {
        note.push_str(&format!(" {blank} row(s) with no date are left out."));
    }
    out.notes.push(note);
    if shown.is_some() && periods.is_empty() && count("on")? == 0 {
        out.notes.push(format!("{NO_ROWS_ON_DATE}, {last}, so the balances are 0."));
    }
    Ok(Some(out))
}

impl LastDays {
    /// Whether a row is on a date its balance is read; blank for a row with no date.
    fn on_last(&self) -> Expr {
        let day = col(self.date.as_str()).cast(DataType::Date).cast(DataType::Int32);
        match self.days[..] {
            [d] => day.eq(lit(d)),
            _ => day.is_in(lit(Series::new("days".into(), &self.days))),
        }
    }

    /// `lf` with each balance blank off its date, and `ON_LAST`, by which a sum tells "no row on the date" (0) from "no number" (blank).
    pub fn mark_rows(&self, lf: LazyFrame, closing: &[ClosingColumn]) -> LazyFrame {
        let mut with: Vec<Expr> = closing.iter().map(|c| when(self.on_last()).then(col(c.column.as_str())).otherwise(lit(NULL)).alias(c.column.as_str())).collect();
        with.push(self.on_last().fill_null(lit(false)).alias(ON_LAST));
        lf.with_columns(with)
    }

    /// `lf` with each balance blank off its date.
    pub fn blank_others(&self, lf: LazyFrame, closing: &[ClosingColumn]) -> LazyFrame {
        self.others(lf, closing, lit(NULL).cast(DataType::Float64))
    }

    /// `lf` with each balance 0 off its date: for totals only, where a group with no row on the date is 0.
    pub fn zero_others(&self, lf: LazyFrame, closing: &[ClosingColumn]) -> LazyFrame {
        self.others(lf, closing, lit(0.0))
    }

    fn others(&self, lf: LazyFrame, closing: &[ClosingColumn], other: Expr) -> LazyFrame {
        lf.with_columns(closing.iter().map(|c| when(self.on_last()).then(col(c.column.as_str()).cast(DataType::Float64)).otherwise(other.clone()).alias(c.column.as_str())).collect::<Vec<_>>())
    }

    /// Only the rows on the date: for a chart that draws the rows one by one, so that those of other dates are not counted as blank.
    pub fn only(&self, lf: LazyFrame) -> LazyFrame {
        lf.filter(self.on_last())
    }

    /// What to say when no row is left to draw.
    pub fn no_rows(&self, why: String) -> String {
        match self.notes.get(1) {
            Some(n) => format!("{why} {n}"),
            None => why,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charts::calc::compute;
    use crate::charts::spec::MeasureSpec;

    /// Two branches on three dates; BR-02 has no row on the last one.
    fn table() -> LazyFrame {
        df!(
            "Branch" => ["BR-01", "BR-02", "BR-01", "BR-02", "BR-01"],
            "As_Of_Date" => ["2026-10-31", "2026-10-31", "2026-11-30", "2026-11-30", "2026-12-18"],
            "Balance" => [100.0, 10.0, 200.0, 20.0, 300.0],
            "Rate_Pct" => [1.0, 1.0, 2.0, 2.0, 9.0],
            "Interest" => [1.0, 1.0, 1.0, 1.0, 1.0],
        )
        .expect("a table")
        .lazy()
        .with_column(col("As_Of_Date").str().to_date(StrptimeOptions::default()))
    }

    fn chart(category: &str, measures: Vec<MeasureSpec>) -> crate::chart::ChartData {
        let base = TabSource::SingleFile { path: "x.csv".into(), is_parquet: false, config: Default::default() };
        let spec = ChartSpec { category: category.into(), by_value: false, measures, ..Default::default() };
        compute(table(), &mark(spec, &table(), &base).expect("marked")).expect("a chart")
    }

    fn m(column: &str, agg: ChartAgg, weight: Option<&str>) -> MeasureSpec {
        MeasureSpec { column: Some(column.into()), agg, weight: weight.map(Into::into), ..Default::default() }
    }

    fn total(d: &crate::chart::ChartData) -> f64 {
        d.values.iter().flatten().flatten().sum()
    }

    #[test]
    fn a_balance_is_never_added_across_dates_and_an_amount_still_is() {
        let d = chart("Branch", vec![m("Balance", ChartAgg::Sum, None)]);
        assert_eq!(total(&d), 300.0, "the last date only: {:?}", d.values);
        assert!(d.notes.iter().any(|n| n.contains("closing balance on 18 Dec 2026") && n.contains("3 dates")), "{:?}", d.notes);
        let d = chart("Branch", vec![m("Interest", ChartAgg::Sum, None)]);
        assert_eq!((total(&d), d.notes.len()), (5.0, 0), "an amount adds up over the dates");
    }

    #[test]
    fn a_rate_is_weighted_by_the_closing_balance() {
        let d = chart("As_Of_Date", vec![m("Rate_Pct", ChartAgg::WeightedAvg, Some("Balance"))]);
        assert_eq!(total(&d), 12.0, "each date by itself: 1 + 2 + 9");
        let d = chart("Branch", vec![m("Rate_Pct", ChartAgg::WeightedAvg, Some("Balance"))]);
        assert_eq!(total(&d), 9.0, "{:?}", d.values);
    }

    fn value(d: &crate::chart::ChartData, category: &str, series: &str) -> Option<f64> {
        let c = d.categories.iter().position(|x| x == category).unwrap_or_else(|| panic!("no '{category}' in {:?}", d.categories));
        let s = d.series.iter().position(|x| x == series).unwrap_or_else(|| panic!("no '{series}' in {:?}", d.series));
        d.values[s][c]
    }

    /// BR-02 has no row on 18 Dec: its balance is 0 whatever the filters leave, never November's. A filter on the date itself is the
    /// reader's own choice of date.
    #[test]
    fn the_last_date_is_the_tables_whatever_the_filters_leave() {
        use crate::models::CondOp;
        let base = TabSource::SingleFile { path: "x.csv".into(), is_parquet: false, config: Default::default() };
        let run = |filters: Vec<FilterCondition>| {
            let spec = ChartSpec { category: "Branch".into(), by_value: false, measures: vec![m("Balance", ChartAgg::Sum, None)], filters, ..Default::default() };
            compute(table(), &mark(spec, &table(), &base).expect("marked")).expect("a chart")
        };
        let named = |d: &crate::chart::ChartData| d.notes.iter().any(|n| n.contains("no rows on the last date, 18 Dec 2026, so the balances are 0"));
        let branch = |b: &str| FilterCondition { column: "Branch".into(), op: CondOp::InList, values: vec![b.into()], ..Default::default() };
        let upto = |d: &str| FilterCondition { column: "As_Of_Date".into(), op: CondOp::Lte, value: d.into(), ..Default::default() };
        let d = run(vec![]);
        assert_eq!((value(&d, "BR-01", ""), value(&d, "BR-02", ""), named(&d)), (Some(300.0), Some(0.0), false), "{:?}", d.notes);
        let d = run(vec![branch("BR-02")]);
        assert_eq!((value(&d, "BR-02", ""), named(&d)), (Some(0.0), true), "{:?}", d.notes);
        // rows are tested one by one, before they are added up
        let d = run(vec![FilterCondition { column: "Balance".into(), op: CondOp::Lte, value: "200".into(), ..Default::default() }]);
        assert_eq!((total(&d), named(&d)), (0.0, true), "{:?}", d.notes);
        let d = run(vec![upto("2026-11-30")]);
        assert_eq!((value(&d, "BR-01", ""), value(&d, "BR-02", ""), named(&d)), (Some(200.0), Some(20.0), false), "{:?}", d.notes);
        let d = run(vec![upto("2026-11-30"), branch("BR-02")]);
        assert_eq!((value(&d, "BR-02", ""), named(&d)), (Some(20.0), false), "{:?}", d.notes);
        let d = run(vec![branch("BR-01")]);
        assert_eq!((value(&d, "BR-01", ""), named(&d)), (Some(300.0), false), "{:?}", d.notes);
    }

    /// Each month closes on the table's last date in it, and a branch with no row there is 0 in that month.
    #[test]
    fn split_by_month_and_branch_a_missing_balance_is_0() {
        use crate::models::CondOp;
        let base = TabSource::SingleFile { path: "x.csv".into(), is_parquet: false, config: Default::default() };
        let early = table().filter(col("Branch").eq(lit("BR-02"))).with_columns([lit("2026-11-15").str().to_date(StrptimeOptions::default()).alias("As_Of_Date"), lit(7.0).alias("Balance"), lit("BR-03").alias("Branch")]).limit(1);
        let table = concat([table(), early], UnionArgs::default()).expect("a table");
        let part = crate::dates::DateFieldRef::new("As_Of_Date", crate::dates::DatePart::MonthYear, Default::default());
        let run = |filters: Vec<FilterCondition>| {
            let spec = ChartSpec { category: part.name.clone(), category_part: Some(part.clone()), series: Some("Branch".into()), by_value: false, measures: vec![m("Balance", ChartAgg::Sum, None)], filters, ..Default::default() };
            compute(table.clone(), &mark(spec, &table, &base).expect("marked")).expect("a chart")
        };
        let d = run(vec![]);
        assert_eq!([value(&d, "Nov 2026", "BR-02"), value(&d, "Dec 2026", "BR-02"), value(&d, "Nov 2026", "BR-03")], [Some(20.0), Some(0.0), Some(0.0)], "{:?}", d.values);
        let d = run(vec![FilterCondition { column: "Branch".into(), op: CondOp::InList, values: vec!["BR-03".into()], ..Default::default() }]);
        assert_eq!(value(&d, "Nov 2026", "BR-03"), Some(0.0), "15 Nov is not the last date of November: {:?}", d.notes);
    }

    /// On the last date with no number is not the same as no row there: it stays blank.
    #[test]
    fn a_blank_balance_on_the_last_date_stays_blank() {
        let base = TabSource::SingleFile { path: "x.csv".into(), is_parquet: false, config: Default::default() };
        let t = table().with_column(when(col("Balance").eq(lit(300.0))).then(lit(NULL)).otherwise(col("Balance")).alias("Balance"));
        let spec = ChartSpec { category: "Branch".into(), by_value: false, measures: vec![m("Balance", ChartAgg::Sum, None)], ..Default::default() };
        let d = compute(t.clone(), &mark(spec, &t, &base).expect("marked")).expect("a chart");
        assert_eq!((value(&d, "BR-01", ""), value(&d, "BR-02", "")), (None, Some(0.0)));
    }

    #[test]
    fn split_by_the_date_every_date_shows_its_own_balance() {
        let d = chart("As_Of_Date", vec![m("Balance", ChartAgg::Sum, None)]);
        assert_eq!(total(&d), 630.0, "{:?}", d.values);
    }

    #[test]
    fn a_listing_with_only_a_maturity_date_keeps_every_row() {
        let df = df!("Region" => ["A", "A"], "Maturity Date" => [20_454i32, 20_800], "Balance" => [100.0, 40.0]).expect("frame");
        let df = df.lazy().with_column(col("Maturity Date").cast(DataType::Date)).collect().expect("dates");
        assert_eq!(date_of(&df.schema()), None, "the last maturity is not the date the balances are on");
    }
}
