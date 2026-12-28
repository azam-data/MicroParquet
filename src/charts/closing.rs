//! Final check (24 Dec 2026): a balance is never added across dates on a chart. The owner's rule (7 Dec 2026) already held on pivots
//! and KPI cards; the v6 Visuals page, Dashboard chart cards and "More charts" added the balances of every date in the file together.
//!
//! On a table with a snapshot date column, a chart reads each balance on the last date its rows have: of the whole chart, or of each
//! period when the chart is split by that date ("As_Of_Date \u{203a} Month"). A rate weighted by the balance follows it. The chart says so in
//! a note, which every output carries. Which columns these are is worked out from the table each time and never saved.

use crate::charts::spec::{ChartAgg, ChartSpec};
use crate::models::TabSource;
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

/// The last date of the rows, overall or for each value of `periods`.
fn last_day(date: &str, periods: &[(String, String)]) -> Expr {
    let last = col(date).cast(DataType::Date).max();
    if periods.is_empty() { last } else { last.over(periods.iter().map(|(c, _)| col(c.as_str())).collect::<Vec<_>>()) }
}

/// Only the rows of the last date: for a chart that shows nothing but closing balances, so that the rows of the other dates are not
/// counted as blank.
pub fn last_rows(lf: LazyFrame, closing: &[ClosingColumn], periods: &[(String, String)]) -> LazyFrame {
    match closing.first() {
        Some(c) => lf.filter(col(c.date.as_str()).cast(DataType::Date).eq(last_day(&c.date, periods))),
        None => lf,
    }
}

/// `lf` with each balance blank on every date but the last one its rows have, overall or for each value of `periods` (columns that
/// split the chart by the date, with the words for the note). The notes are empty when the rows have one date only.
pub fn on_last_date(lf: LazyFrame, closing: &[ClosingColumn], periods: &[(String, String)]) -> Result<(LazyFrame, Vec<String>)> {
    let Some(date) = closing.first().map(|c| c.date.clone()) else { return Ok((lf, Vec::new())) };
    let day = || col(date.as_str()).cast(DataType::Date);
    let seen = lf
        .clone()
        .select([day().n_unique().alias("n"), day().null_count().alias("blank"), day().max().dt().strftime("%-d %b %Y").alias("last")])
        .collect()
        .with_context(|| format!("Chart: the dates of '{date}' could not be read"))?;
    let count = |name: &str| -> Result<u64> { Ok(seen.column(name)?.cast(&DataType::UInt64)?.u64()?.get(0).unwrap_or(0)) };
    let blank = count("blank")?;
    let dates = count("n")?.saturating_sub(u64::from(blank > 0));
    if dates < 2 {
        return Ok((lf, Vec::new()));
    }
    let last = last_day(&date, periods);
    let lf = lf.with_columns(closing.iter().map(|c| when(day().eq(last.clone())).then(col(c.column.as_str())).otherwise(lit(NULL)).alias(c.column.as_str())).collect::<Vec<_>>());
    let names: Vec<&str> = closing.iter().map(|c| c.column.as_str()).collect();
    let when = match periods.first() {
        Some((_, word)) => format!("on the last date of each {word}"),
        None => format!("on {}", seen.column("last")?.str()?.get(0).unwrap_or("the last date")),
    };
    let mut note = format!("{}: closing balance {when} ('{date}' has {dates} dates).", names.join(", "));
    if blank > 0 {
        note.push_str(&format!(" {blank} row(s) with no date are left out."));
    }
    Ok((lf, vec![note]))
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

    /// BR-02 has no row on 18 Dec: filtered to it, the balance is of November, and the chart says so. A filter on the date itself is
    /// the reader's own choice of date, so nothing is said.
    #[test]
    fn a_filter_that_empties_the_last_date_is_named() {
        use crate::models::{CondOp, FilterCondition};
        let base = TabSource::SingleFile { path: "x.csv".into(), is_parquet: false, config: Default::default() };
        let run = |c: FilterCondition| {
            let spec = ChartSpec { category: "Branch".into(), by_value: false, measures: vec![m("Balance", ChartAgg::Sum, None)], filters: vec![c], ..Default::default() };
            compute(table(), &mark(spec, &table(), &base).expect("marked")).expect("a chart")
        };
        let named = |d: &crate::chart::ChartData| d.notes.iter().any(|n| n.contains("no rows on the last date, 18 Dec 2026") && n.contains("are of 30 Nov 2026"));
        let d = run(FilterCondition { column: "Branch".into(), op: CondOp::InList, values: vec!["BR-02".into()], ..Default::default() });
        assert_eq!((total(&d), named(&d)), (20.0, true), "{:?}", d.notes);
        // rows are tested one by one, before they are added up
        let d = run(FilterCondition { column: "Balance".into(), op: CondOp::Lte, value: "200".into(), ..Default::default() });
        assert_eq!((total(&d), named(&d)), (220.0, true), "{:?}", d.notes);
        let d = run(FilterCondition { column: "As_Of_Date".into(), op: CondOp::Lte, value: "2026-11-30".into(), ..Default::default() });
        assert_eq!((total(&d), named(&d)), (220.0, false), "{:?}", d.notes);
        let d = run(FilterCondition { column: "Branch".into(), op: CondOp::InList, values: vec!["BR-01".into()], ..Default::default() });
        assert_eq!((total(&d), named(&d)), (300.0, false), "{:?}", d.notes);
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
