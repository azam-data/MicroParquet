//! R4: the Visuals shelves give the right numbers. Each Values field picks its aggregation (Sum, Average, Count, Distinct count, Min,
//! Max; Closing balance and Average balance on a date-linked tab), a balance starts as Closing balance, text starts as Count, the
//! Filters shelf filters the pivot, and the chart is drawn from the same pivot with every Rows and Columns field.
//!
//! The table is written here (a fixed pattern over three month-ends), so every expected number is worked out again by Polars
//! `group_by`. No user file is read.

use chrono::NaiveDate;
use micro_parquet::charts::calc::chart_from_pivot;
use micro_parquet::charts::data::ChartData;
use micro_parquet::dates::{CalendarSettings, Weekday};
use micro_parquet::engine::compile_tab_lazy;
use micro_parquet::measures::{ColumnKind, ColumnTag};
use micro_parquet::model::*;
use micro_parquet::model_calendar::date_link;
use micro_parquet::models::*;
use micro_parquet::pivot_table::build_pivot;
use micro_parquet::shell6::{shelf_default_value, shelf_pivot_spec, shelf_stock_fix, shelf_value_choices, ShelfField};
use polars::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const REGIONS: [&str; 4] = ["North", "South", "East", "West"];
const PRODUCTS: [&str; 3] = ["Savings", "FDR", "Loan"];
const MONTH_ENDS: [&str; 3] = ["2026-08-31", "2026-09-30", "2026-10-31"];

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_r4_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

fn day(text: &str) -> NaiveDate {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").expect("a date")
}

/// `n` accounts on each of three month-ends: Region (4), Branch (3 a region), Product (3), Segment (text, every 7th blank), Date,
/// Balance, Interest (every 11th blank), Interest Rate.
fn frame(n: usize) -> DataFrame {
    let rows = n * MONTH_ENDS.len();
    let acct = |i: usize| i % n;
    let month = |i: usize| i / n;
    let days: Vec<i32> = (0..rows).map(|i| micro_parquet::dates::days_from_date(day(MONTH_ENDS[month(i)]))).collect();
    DataFrame::new(vec![
        Series::new("Region".into(), (0..rows).map(|i| REGIONS[acct(i) % 4]).collect::<Vec<_>>()).into(),
        Series::new("Branch".into(), (0..rows).map(|i| format!("{} {}", REGIONS[acct(i) % 4], 1 + (acct(i) / 4) % 3)).collect::<Vec<_>>()).into(),
        Series::new("Product".into(), (0..rows).map(|i| PRODUCTS[(acct(i) / 12) % 3]).collect::<Vec<_>>()).into(),
        Series::new("Segment".into(), (0..rows).map(|i| if acct(i) % 7 == 0 { None } else { Some(["Retail", "SME", "Corporate", "Staff", "Govt"][acct(i) % 5]) }).collect::<Vec<_>>()).into(),
        Series::new("Date".into(), days).cast(&DataType::Date).expect("dates").into_series().into(),
        Series::new("Balance".into(), (0..rows).map(|i| ((acct(i) * 7_919) % 100_000) as f64 * 10.0 + month(i) as f64 * 1_000.0).collect::<Vec<f64>>()).into(),
        Series::new("Interest".into(), (0..rows).map(|i| if acct(i) % 11 == 0 { None } else { Some(((acct(i) * 31) % 500) as f64 + month(i) as f64) }).collect::<Vec<_>>()).into(),
        Series::new("Interest Rate".into(), (0..rows).map(|i| 4.0 + ((acct(i) * 37) % 900) as f64 / 100.0).collect::<Vec<f64>>()).into(),
    ])
    .expect("frame")
}

/// The frame as a Parquet file and the tab's LazyFrame, through the same engine as an open tab.
fn tab(d: &Path, df: &mut DataFrame) -> LazyFrame {
    let path = d.join("accounts.parquet");
    ParquetWriter::new(std::fs::File::create(&path).expect("file")).finish(df).expect("write");
    let src = TabSource::SingleFile { path, is_parquet: true, config: IngestionConfig::default() };
    compile_tab_lazy(&src, &[], d).expect("the tab")
}

fn number(name: &str) -> ShelfField {
    ShelfField { name: name.into(), number: true, ..Default::default() }
}

fn text(name: &str) -> ShelfField {
    ShelfField { name: name.into(), ..Default::default() }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1.0)
}

/// The chart's value of measure `m` at (category, series).
fn mark(c: &ChartData, m: usize, category: &str, series: &str) -> Option<f64> {
    let ci = c.categories.iter().position(|x| x == category).unwrap_or_else(|| panic!("no category '{category}' in {:?}", c.categories));
    let si = c.series.iter().position(|x| x == series).unwrap_or_else(|| panic!("no series '{series}' in {:?}", c.series));
    if m == 0 { c.values[si][ci] } else { c.extra[m - 1].values[si][ci] }
}

/// The model of a project: the data tab t1 (date column "Date") linked to its Calendar, with Balance tagged as a balance.
fn scope(d: &Path) -> Option<Arc<ModelContext>> {
    let cal = CalendarSettings { fy_start_month: 7, week_start: Weekday::Sat };
    let calendar = ModelTab { key: "t2".into(), title: "Calendar".into(), source: TabSource::Calendar { settings: cal, first_year: 2025, last_year: 2027 }, steps: vec![] };
    Some(Arc::new(ModelContext {
        links: vec![ScopeLink { link: date_link("t1", "Date", "t2"), lookup: Some(calendar), refusal: None }],
        temp_dir: d.to_path_buf(),
        calendar: Some(CalendarScope {
            settings: cal,
            tab: "t2".into(),
            date_links: vec![DateLink { data_tab: "t1".into(), column: "Date".into() }],
            as_of: Some(day("2026-10-31")),
            titles: vec![("t1".into(), "Accounts".into())],
        }),
        kinds: vec![ColumnKind { tab: "t1".into(), column: "Balance".into(), kind: ColumnTag::Balance }],
        ..Default::default()
    }))
}

#[test]
fn r4_a_field_starts_with_the_right_aggregation_and_offers_the_six() {
    assert_eq!(shelf_default_value(&number("Interest")).agg, PivotAgg::Sum);
    assert!(shelf_default_value(&number("Interest")).time.is_none());
    assert_eq!(shelf_default_value(&text("Segment")).agg, PivotAgg::Count, "text is counted");
    assert_eq!(shelf_default_value(&number("Interest Rate")).agg, PivotAgg::Average, "a sum of rates means nothing");
    let six: Vec<PivotAgg> = shelf_value_choices(&number("Interest")).iter().map(|v| v.agg).collect();
    assert_eq!(six, vec![PivotAgg::Sum, PivotAgg::Average, PivotAgg::Count, PivotAgg::CountDistinct, PivotAgg::Min, PivotAgg::Max]);
    let txt: Vec<PivotAgg> = shelf_value_choices(&text("Segment")).iter().map(|v| v.agg).collect();
    assert_eq!(txt, vec![PivotAgg::Count, PivotAgg::CountDistinct], "text can't be summed");
    // a balance on a date-linked tab starts as Closing balance, and can pick Average balance (of the month-ends)
    let bal = ShelfField { name: "Balance".into(), number: true, time_ok: true, tag: Some(ColumnTag::Balance), weight: None, chosen: None };
    assert_eq!(shelf_default_value(&bal).time.map(|t| t.agg), Some(TimeAgg::ClosingBalance));
    let times: Vec<TimeAgg> = shelf_value_choices(&bal).iter().filter_map(|v| v.time.map(|t| t.agg)).collect();
    assert_eq!(times, vec![TimeAgg::ClosingBalance, TimeAgg::AverageBalance]);
    // the warning's fix turns a Sum of a balance into Closing balance; an untagged column needs none
    let sum = PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, weight_col: None, time: None };
    assert_eq!(shelf_stock_fix(&sum, &bal).and_then(|v| v.time).map(|t| t.agg), Some(TimeAgg::ClosingBalance));
    assert!(shelf_stock_fix(&sum, &number("Balance")).is_none());
    // a plain file: the name says balance, but there is no date link, so the shelf says why Closing balance is not offered
    assert!(number("Outstanding Balance").looks_like_balance());
    assert!(!bal.looks_like_balance());
}

#[test]
fn r4_every_aggregation_and_every_rows_and_columns_field_equal_polars_group_by() {
    let d = dir("aggs");
    let mut df = frame(600);
    let lf = tab(&d, &mut df);
    let v = |field: &str, agg: PivotAgg| PivotValue { field: field.into(), agg, weight_col: None, time: None };
    let values = vec![v("Interest", PivotAgg::Sum), v("Interest Rate", PivotAgg::Average), v("Segment", PivotAgg::Count), v("Segment", PivotAgg::CountDistinct), v("Balance", PivotAgg::Min), v("Balance", PivotAgg::Max)];
    let spec = shelf_pivot_spec(&["Region".into(), "Branch".into()], &["Product".into()], values, vec![], "");
    assert!(matches!(spec.layout, PivotLayout::Nested { .. }), "two Rows fields make a nested pivot");
    let chart = chart_from_pivot(lf.clone(), &spec).expect("the chart");
    assert_eq!(chart.categories.len(), 12, "Region › Branch: {:?}", chart.categories);
    assert!(chart.categories.contains(&"North \u{203a} North 1".to_string()), "both Rows fields reach the chart: {:?}", chart.categories);
    let mut series = chart.series.clone();
    series.sort();
    assert_eq!(series, vec!["FDR".to_string(), "Loan".into(), "Savings".into()], "the Columns field is the series");
    assert_eq!(chart.measure_names.len(), 6);
    let expected = df
        .clone()
        .lazy()
        .group_by([col("Region"), col("Branch"), col("Product")])
        .agg([
            col("Interest").sum().alias("sum"),
            col("Interest Rate").mean().alias("avg"),
            col("Segment").count().alias("count"),
            col("Segment").drop_nulls().n_unique().alias("distinct"),
            col("Balance").min().alias("min"),
            col("Balance").max().alias("max"),
        ])
        .collect()
        .expect("group_by");
    let s = |name: &str| expected.column(name).unwrap().str().unwrap().into_iter().map(|x| x.unwrap().to_string()).collect::<Vec<_>>();
    let f = |name: &str| expected.column(name).unwrap().cast(&DataType::Float64).unwrap().f64().unwrap().into_iter().map(|x| x.unwrap()).collect::<Vec<_>>();
    let (r, b, p) = (s("Region"), s("Branch"), s("Product"));
    let cols = ["sum", "avg", "count", "distinct", "min", "max"].map(f);
    assert!(r.len() >= 30, "most cells have rows");
    for i in 0..r.len() {
        let cat = format!("{} \u{203a} {}", r[i], b[i]);
        for (m, want) in cols.iter().enumerate() {
            let got = mark(&chart, m, &cat, &p[i]).unwrap_or(f64::NAN);
            assert!(close(got, want[i]), "{} at {cat} / {}: {got} vs Polars {}", chart.measure_names[m], p[i], want[i]);
        }
    }
    // the pivot's grand total of the Sum is the table's total
    let build = build_pivot(lf, &spec).expect("pivot");
    let grand = build.row_keys.iter().position(|k| k.is_empty()).expect("a grand total row");
    let total_col = build.df.get_column_names().iter().enumerate().skip(build.label_columns).find(|(i, _)| build.col_keys[i - build.label_columns].is_empty() && build.col_values[i - build.label_columns] == 0).map(|(_, n)| n.to_string()).expect("the Sum's total column");
    let got = build.df.column(&total_col).unwrap().cast(&DataType::Float64).unwrap().f64().unwrap().get(grand).unwrap();
    let want = df.column("Interest").unwrap().f64().unwrap().sum().unwrap();
    assert!(close(got, want), "grand total {got} vs {want}");
}

#[test]
fn r4_a_filter_on_the_shelf_limits_the_pivot_and_the_chart() {
    let d = dir("filter");
    let mut df = frame(600);
    let lf = tab(&d, &mut df);
    let filters = vec![PivotFilter { field: "Region".into(), values: vec![Some("North".into()), Some("East".into())] }];
    let spec = shelf_pivot_spec(&["Branch".into()], &[], vec![shelf_default_value(&number("Interest"))], filters, "");
    let chart = chart_from_pivot(lf.clone(), &spec).expect("the chart");
    assert_eq!(chart.categories.len(), 6, "{:?}", chart.categories);
    assert!(chart.categories.iter().all(|c| c.starts_with("North") || c.starts_with("East")), "{:?}", chart.categories);
    let got: f64 = chart.values[0].iter().map(|v| v.unwrap_or(0.0)).sum();
    let want = df.clone().lazy().filter(col("Region").is_in(lit(Series::new("r".into(), ["North", "East"])))).select([col("Interest").sum()]).collect().unwrap().column("Interest").unwrap().f64().unwrap().get(0).unwrap();
    assert!(close(got, want), "{got} vs {want}");
    let build = build_pivot(lf, &spec).expect("pivot");
    let grand = build.row_keys.iter().position(|k| k.is_empty()).expect("total row");
    let total = build.df.column(build.df.get_column_names()[1].as_str()).unwrap().f64().unwrap().get(grand).unwrap();
    assert!(close(total, want), "the pivot's total follows the filter: {total} vs {want}");
}

#[test]
fn r4_a_balance_gives_the_closing_balance_not_a_sum_and_a_sum_of_it_shows_the_warning() {
    let d = dir("closing");
    let mut df = frame(600);
    let lf = tab(&d, &mut df);
    let bal = ShelfField { name: "Balance".into(), number: true, time_ok: true, tag: Some(ColumnTag::Balance), weight: None, chosen: None };
    with_scope(scope(&d), || {
        // the default of a balance: Closing balance = the balances of the last month-end
        let spec = shelf_pivot_spec(&["Region".into()], &[], vec![shelf_default_value(&bal)], vec![], "t1");
        let chart = chart_from_pivot(lf.clone(), &spec).expect("the chart");
        assert_eq!(chart.measure_names, vec!["Closing balance of Balance".to_string()]);
        let last = micro_parquet::dates::days_from_date(day("2026-10-31"));
        let want = df.clone().lazy().filter(col("Date").cast(DataType::Int32).eq(lit(last))).group_by([col("Region")]).agg([col("Balance").sum()]).collect().unwrap();
        let all = df.clone().lazy().group_by([col("Region")]).agg([col("Balance").sum()]).collect().unwrap();
        for i in 0..want.height() {
            let r = want.column("Region").unwrap().str().unwrap().get(i).unwrap();
            let w = want.column("Balance").unwrap().f64().unwrap().get(i).unwrap();
            let got = mark(&chart, 0, r, "").expect("a value");
            assert!(close(got, w), "{r}: closing {got} vs Polars {w}");
            let j = (0..all.height()).find(|&j| all.column("Region").unwrap().str().unwrap().get(j) == Some(r)).unwrap();
            assert!(!close(got, all.column("Balance").unwrap().f64().unwrap().get(j).unwrap()), "{r}: the closing balance is not the sum of the three month-ends");
        }
        assert!(chart.notes.iter().all(|n| !n.contains("adds")), "no warning on Closing balance: {:?}", chart.notes);

        // Average balance on a month-end table: the mean of the three month-end totals
        let avg = shelf_value_choices(&bal).into_iter().find(|v| v.time.map(|t| t.agg) == Some(TimeAgg::AverageBalance)).unwrap();
        let spec = shelf_pivot_spec(&["Region".into()], &[], vec![avg], vec![], "t1");
        let chart = chart_from_pivot(lf.clone(), &spec).expect("the chart");
        assert_eq!(chart.measure_names, vec!["Average balance of Balance".to_string()]);
        let means = df.clone().lazy().group_by([col("Region"), col("Date")]).agg([col("Balance").sum()]).group_by([col("Region")]).agg([col("Balance").mean()]).collect().unwrap();
        for i in 0..means.height() {
            let r = means.column("Region").unwrap().str().unwrap().get(i).unwrap();
            let w = means.column("Balance").unwrap().f64().unwrap().get(i).unwrap();
            let got = mark(&chart, 0, r, "").expect("a value");
            assert!(close(got, w), "{r}: average of month-ends {got} vs Polars {w}");
        }

        // Sum of the balance: the pivot and the chart say it adds three dates of balances
        let sum = PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, weight_col: None, time: None };
        let spec = shelf_pivot_spec(&["Region".into()], &[], vec![sum], vec![], "t1");
        let chart = chart_from_pivot(lf.clone(), &spec).expect("the chart");
        assert!(chart.notes.iter().any(|n| n.contains("Sum of Balance adds 3 dates of balances")), "{:?}", chart.notes);
    });
}

#[test]
fn r4_too_many_categories_stop_and_too_many_series_keep_the_largest_and_an_exact_other() {
    let d = dir("limits");
    let mut df = frame(600);
    let lf = tab(&d, &mut df);
    let spec = shelf_pivot_spec(&["Region".into(), "Branch".into(), "Segment".into()], &[], vec![shelf_default_value(&number("Interest"))], vec![], "");
    let e = chart_from_pivot(lf.clone(), &spec).unwrap_err().to_string();
    assert!(e.contains("cannot be read side by side") && e.contains("Filters shelf"), "{e}");
    // Branch has 12 values: 7 stay and 5 are one series "Other (5)", named in a note. The second measure is an Average, so
    // "Other" can only be right if it is worked out on the folded rows (a sum of averages would be wrong).
    let avg = PivotValue { field: "Interest".into(), agg: PivotAgg::Average, weight_col: None, time: None };
    let spec = shelf_pivot_spec(&["Product".into()], &["Branch".into()], vec![shelf_default_value(&number("Interest")), avg], vec![], "");
    let chart = chart_from_pivot(lf, &spec).expect("a chart, not an error");
    assert_eq!(chart.series.len(), 8, "{:?}", chart.series);
    assert_eq!(chart.series.last().map(String::as_str), Some("Other (5)"));
    let note = chart.notes.iter().find(|n| n.contains("Other (5)")).unwrap_or_else(|| panic!("no note: {:?}", chart.notes));
    assert!(note.contains("12 values") && note.contains("7 largest"), "{note}");
    let kept: Vec<String> = chart.series[..7].to_vec();
    // the 7 kept are the largest by Sum of Interest
    let sums = df.clone().lazy().group_by([col("Branch")]).agg([col("Interest").sum()]).sort(["Interest"], SortMultipleOptions::default().with_order_descending(true)).collect().unwrap();
    let mut top: Vec<String> = (0..7).map(|i| sums.column("Branch").unwrap().str().unwrap().get(i).unwrap().to_string()).collect();
    let mut k = kept.clone();
    top.sort();
    k.sort();
    assert_eq!(k, top);
    let rest = df.clone().lazy().filter(col("Branch").is_in(lit(Series::new("k".into(), kept.clone()))).not()).group_by([col("Product")]).agg([col("Interest").sum().alias("s"), col("Interest").mean().alias("m")]).collect().unwrap();
    for i in 0..rest.height() {
        let p = rest.column("Product").unwrap().str().unwrap().get(i).unwrap();
        let s = rest.column("s").unwrap().f64().unwrap().get(i).unwrap();
        let m = rest.column("m").unwrap().f64().unwrap().get(i).unwrap();
        assert!(close(mark(&chart, 0, p, "Other (5)").unwrap(), s), "{p}: Other sum");
        assert!(close(mark(&chart, 1, p, "Other (5)").unwrap(), m), "{p}: Other average");
    }
    // a kept series is the pivot's own cell
    let one = df.clone().lazy().filter(col("Branch").eq(lit(kept[0].clone())).and(col("Product").eq(lit("Loan")))).select([col("Interest").sum()]).collect().unwrap();
    assert!(close(mark(&chart, 0, "Loan", &kept[0]).unwrap(), one.column("Interest").unwrap().f64().unwrap().get(0).unwrap()));
}

/// The pass check of the plan: the shelves' totals equal Polars `group_by` on a 1,000,000-row table. Slow in a debug build:
/// `cargo test --release --test r4_shelves -- --ignored`.
#[test]
#[ignore]
fn r4_totals_equal_polars_group_by_on_a_million_rows() {
    let d = dir("million");
    let mut df = frame(333_334);
    assert!(df.height() >= 1_000_000);
    let lf = tab(&d, &mut df);
    let spec = shelf_pivot_spec(&["Region".into(), "Branch".into()], &["Product".into()], vec![shelf_default_value(&number("Interest")), shelf_default_value(&text("Segment"))], vec![], "");
    let t = std::time::Instant::now();
    let chart = chart_from_pivot(lf, &spec).expect("the chart");
    eprintln!("1,000,002 rows: chart from the shelves in {:?}", t.elapsed());
    let want = df.clone().lazy().group_by([col("Region"), col("Branch"), col("Product")]).agg([col("Interest").sum(), col("Segment").count()]).collect().unwrap();
    for i in 0..want.height() {
        let g = |c: &str| want.column(c).unwrap().str().unwrap().get(i).unwrap().to_string();
        let cat = format!("{} \u{203a} {}", g("Region"), g("Branch"));
        let s = want.column("Interest").unwrap().f64().unwrap().get(i).unwrap();
        let n = want.column("Segment").unwrap().cast(&DataType::Float64).unwrap().f64().unwrap().get(i).unwrap();
        assert!(close(mark(&chart, 0, &cat, &g("Product")).unwrap(), s), "{cat}");
        assert!(close(mark(&chart, 1, &cat, &g("Product")).unwrap(), n), "{cat}");
    }
}


#[test]
fn r4_a_rate_is_weighted_by_the_balance_as_in_microparquet() {
    use micro_parquet::measures::rate_weight_column;
    let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    // the user's file has "Balance Fc" (foreign currency) before "Balance": the exact name wins
    assert_eq!(rate_weight_column(&v(&["Crirte", "Balance Fc", "Balance", "Matamt"]), None, "Crirte", &Default::default()).as_deref(), Some("Balance"));
    assert_eq!(rate_weight_column(&v(&["Rate", "Outstanding Balance"]), None, "Rate", &Default::default()).as_deref(), Some("Outstanding Balance"));
    assert_eq!(rate_weight_column(&v(&["Rate", "Balance", "Limit"]), Some("Limit"), "Rate", &Default::default()).as_deref(), Some("Limit"), "the pinned control column first");
    assert_eq!(rate_weight_column(&v(&["Rate", "Amount"]), None, "Rate", &Default::default()), None);
    let rate = ShelfField { name: "Interest Rate".into(), number: true, weight: Some("Balance".into()), ..Default::default() };
    let def = shelf_default_value(&rate);
    assert_eq!((def.agg, def.weight_col.as_deref()), (PivotAgg::WeightedAvg, Some("Balance")));
    assert_eq!(def.label(), "W.Avg of Interest Rate by Balance");
    let on_dates = ShelfField { time_ok: true, ..rate.clone() };
    assert_eq!(shelf_default_value(&on_dates).time.map(|t| t.agg), Some(TimeAgg::WAvgAtClosing));
    // the chart's weighted rate equals sum(rate × balance) / sum(balance) by Polars
    let d = dir("wavg");
    let mut df = frame(600);
    let lf = tab(&d, &mut df);
    let spec = shelf_pivot_spec(&["Region".into()], &[], vec![def], vec![], "");
    let chart = chart_from_pivot(lf, &spec).expect("chart");
    assert_eq!(chart.spec.measures[0].agg, micro_parquet::charts::spec::ChartAgg::WeightedAvg, "a rate is never scaled like an amount");
    let want = df.lazy().group_by([col("Region")]).agg([((col("Interest Rate") * col("Balance")).sum() / col("Balance").sum()).alias("w")]).collect().unwrap();
    for i in 0..want.height() {
        let r = want.column("Region").unwrap().str().unwrap().get(i).unwrap();
        let w = want.column("w").unwrap().f64().unwrap().get(i).unwrap();
        let got = mark(&chart, 0, r, "").unwrap();
        assert!(close(got, w), "{r}: {got} vs {w}");
    }
}
