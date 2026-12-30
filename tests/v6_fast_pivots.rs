//! Pivots over kept rows (`fast_rows`): every number, label, note and refusal is the one a query over the file gives. Random
//! pivots over a table with blanks, spaces, missing numbers and dates, weights of both signs, date parts, a linked table and
//! closing balances are built both ways and compared.

use chrono::{Datelike, NaiveDate};
use micro_parquet::dates::{CalendarSettings, DateFieldRef, DatePart};
use micro_parquet::engine::{compile_tab_lazy, detect_file_schema, validate_steps};
use micro_parquet::fast_rows::{self, on_screen, rows_for, InputRows};
use micro_parquet::formula_measures::with_measures_scope;
use micro_parquet::measures::{ColumnKind, ColumnTag, MeasureKind, MeasureMeta, NamedMeasure, Sign};
use micro_parquet::model::*;
use micro_parquet::model_calendar::date_link;
use micro_parquet::models::*;
use micro_parquet::pivot_table::{build_pivot, distinct_field_values, pivot_mixed_sign_cells, PivotBuild};
use polars::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_fast_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

/// A small random generator, the same on every run.
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 11) as usize % n
    }
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
}

/// 50,000 rows and more are shared between threads, so both sizes are tried.
fn table(rows: usize) -> DataFrame {
    let mut r = Dice(0x9E37_79B9_7F4A_7C15);
    let mut text = |name: &str, n: usize, blanks: bool| -> Series {
        let v: Vec<Option<String>> = (0..rows)
            .map(|_| match r.below(40) {
                0 if blanks => None,
                1 if blanks => Some("  ".into()),
                2 if blanks => Some(String::new()),
                3 => Some(format!("{name} with a long name that is not short {}", r.below(3))),
                _ => Some(format!("{} {}", name, r.below(n))),
            })
            .collect();
        Series::new(name.into(), v)
    };
    let (branch, region, product, customer) = (text("Branch", 30, true), text("Region", 4, false), text("Product", 7, true), text("Customer", 5000, true));
    let mut num = |name: &str, scale: f64, gap: usize, both: bool| -> Series {
        let v: Vec<Option<f64>> = (0..rows)
            .map(|_| {
                if r.one_in(gap) {
                    return None;
                }
                let x = (r.below(1_000_000) as f64 * scale).round() / 100.0;
                Some(if both && r.one_in(3000) { -x } else { x })
            })
            .collect();
        Series::new(name.into(), v)
    };
    let (balance, rate, step) = (num("Balance", 97.0, 50, true), num("Rate", 0.0015, 30, false), num("Step", 0.0005, 20, true));
    let mut r = Dice(77);
    let start = NaiveDate::from_ymd_opt(2026, 1, 1).expect("a date");
    let days: Vec<Option<i32>> = (0..rows)
        .map(|_| {
            let d = start + chrono::Duration::days(r.below(200) as i64);
            // month-ends and a few other days; some rows have no date
            let d = if r.one_in(5) { d } else { (d.with_day(1).expect("first") + chrono::Duration::days(32)).with_day(1).expect("first") - chrono::Duration::days(1) };
            (!r.one_in(100)).then(|| (d - NaiveDate::from_ymd_opt(1970, 1, 1).expect("a date")).num_days() as i32)
        })
        .collect();
    let codes: Vec<Option<i64>> = (0..rows).map(|_| (!r.one_in(60)).then(|| r.below(12) as i64 * 100 - 300)).collect();
    // one branch with no rows at all in the last months: its closing balance is 0, not an older balance
    let gl = Series::new("GL".into(), codes);
    let date = Series::new("Date".into(), days).cast(&DataType::Date).expect("dates");
    DataFrame::new(vec![branch, region, product, customer, gl, balance, rate, step, date]).expect("table")
}

fn source(d: &Path, name: &str, df: &DataFrame, csv: bool) -> TabSource {
    let path = d.join(format!("{name}.{}", if csv { "csv" } else { "parquet" }));
    let mut df = df.clone();
    let f = std::fs::File::create(&path).expect("file");
    if csv {
        CsvWriter::new(f).finish(&mut df).expect("csv");
    } else {
        ParquetWriter::new(f).finish(&mut df).expect("parquet");
    }
    let config = detect_file_schema(&path).expect("schema");
    TabSource::SingleFile { path, is_parquet: !csv, config }
}

fn branch_link() -> Link {
    Link { data_tab: "t1".into(), lookup_tab: "t3".into(), keys: vec![KeyPair { data: "Branch".into(), lookup: "Code".into() }], unmatched_value: None }
}

fn branch_field(column: &str) -> ModelFieldRef {
    ModelFieldRef::new(&branch_link(), "Accounts \u{2192} Branches", "Branches", column)
}

fn cal_field(column: &str) -> ModelFieldRef {
    ModelFieldRef::new(&date_link("t1", "Date", "t2"), "Accounts \u{2192} Calendar", "Calendar", column)
}

fn date_part(part: DatePart) -> DateFieldRef {
    DateFieldRef { name: micro_parquet::dates::field_name("Date", part), column: "Date".into(), part, calendar: CalendarSettings::default() }
}

/// The model: accounts t1 with the Calendar t2 (or its own dates) and the branch table t3, which misses some branches.
fn scope(d: &Path, own_dates: bool) -> Option<Arc<ModelContext>> {
    let cal = CalendarSettings::default();
    let codes: Vec<String> = (0..25).map(|i| format!("Branch {i}")).collect();
    let zones: Vec<Option<String>> = (0..25).map(|i| (i % 6 != 5).then(|| format!("Zone {}", i % 4))).collect();
    let limits: Vec<f64> = (0..25).map(|i| i as f64 * 10.5).collect();
    let branches = DataFrame::new(vec![Series::new("Code".into(), codes), Series::new("Zone".into(), zones), Series::new("Limit".into(), limits)]).expect("branches");
    let mut links = vec![ScopeLink { link: branch_link(), lookup: Some(ModelTab { key: "t3".into(), title: "Branches".into(), nickname: None, source: source(d, "branches", &branches, false), steps: vec![] }), refusal: None }];
    if !own_dates {
        let calendar = ModelTab { key: "t2".into(), title: "Calendar".into(), nickname: None, source: TabSource::Calendar { settings: cal, first_year: 2025, last_year: 2027 }, steps: vec![] };
        links.push(ScopeLink { link: date_link("t1", "Date", "t2"), lookup: Some(calendar), refusal: None });
    }
    let only = |column: &str, value: &str| vec![FilterCondition { column: column.into(), op: CondOp::Equals, value: value.into(), ..Default::default() }];
    let base = |name: &str, agg: TimeAgg, filters: Vec<FilterCondition>, weight: Option<&str>| NamedMeasure::Base { name: name.into(), tab: "t1".into(), column: if weight.is_some() { "Rate" } else { "Balance" }.into(), aggregation: agg, filters, sign: Sign::default(), weight: weight.map(|w| w.to_string()) };
    let zone = vec![FilterCondition { column: branch_field("Zone").name, op: CondOp::Equals, value: "Zone 1".into(), lookup: Some(branch_field("Zone")), ..Default::default() }];
    Some(Arc::new(ModelContext {
        links,
        temp_dir: d.to_path_buf(),
        calendar: Some(CalendarScope {
            settings: cal,
            tab: if own_dates { String::new() } else { "t2".into() },
            date_links: vec![DateLink { data_tab: "t1".into(), column: "Date".into() }],
            as_of: NaiveDate::from_ymd_opt(2026, 7, 15),
            titles: vec![("t1".into(), "Accounts".into())],
        }),
        kinds: vec![ColumnKind { tab: "t1".into(), column: "Balance".into(), kind: ColumnTag::Balance }],
        measures: vec![
            base("Region 1 closing", TimeAgg::ClosingBalance, only("Region", "Region 1"), None),
            base("Zone 1 average", TimeAgg::AverageBalance, zone, None),
            base("Closing rate", TimeAgg::WAvgAtClosing, vec![], Some("Balance")),
        ],
        ..Default::default()
    }))
}

fn random_spec(r: &mut Dice, own_dates: bool) -> PivotSpec {
    let time = r.one_in(2);
    let mut labels: Vec<String> = ["Branch", "Region", "Product", "GL", "Step"].iter().map(|s| s.to_string()).collect();
    let mut s = PivotSpec { row_totals: r.one_in(2), column_totals: !r.one_in(4), subtotals: r.one_in(2), data_tab: "t1".into(), ..Default::default() };
    let zone = branch_field("Zone");
    s.model_fields.push(zone.clone());
    labels.push(zone.name);
    s.model_fields.push(branch_field("Limit"));
    let part = date_part(*r.pick(&[DatePart::MonthYear, DatePart::Year, DatePart::Quarter, DatePart::DayName, DatePart::Date]));
    let month = cal_field("Month-Year");
    if own_dates || !time {
        labels.push(part.name.clone());
        labels.push(part.name.clone());
        s.date_fields.push(part);
    } else {
        labels.push(month.name.clone());
        labels.push(month.name.clone());
        s.model_fields.push(month);
    }
    let mut take = |r: &mut Dice| -> String { labels.remove(r.below(labels.len())) };
    for _ in 0..r.below(4) {
        let f = take(r);
        if !s.rows.contains(&f) {
            s.rows.push(f);
        }
    }
    if r.one_in(2) {
        let f = take(r);
        // many different numbers across the columns would only be refused
        if !s.rows.contains(&f) && f != "Step" {
            s.columns.push(f);
        }
    }
    if s.rows.is_empty() && s.columns.is_empty() {
        s.rows.push("Region".into());
    }
    for _ in 0..1 + r.below(3) {
        let v = if time {
            match r.below(12) {
                0 => PivotValue { field: "Region 1 closing".into(), time: Some(TimeValue::of(TimeAgg::Measure)), ..Default::default() },
                1 => PivotValue { field: "Zone 1 average".into(), time: Some(TimeValue::of(TimeAgg::Measure)), ..Default::default() },
                2 => PivotValue { field: "Closing rate".into(), time: Some(TimeValue::of(TimeAgg::Measure)), ..Default::default() },
                _ => {
                    let agg = *r.pick(TimeAgg::all());
                    let field = match agg {
                        TimeAgg::CountAtClosing | TimeAgg::DistinctCountAtClosing => *r.pick(&["Customer", "Balance", "Branch"]),
                        TimeAgg::WAvgAtClosing => "Rate",
                        _ => "Balance",
                    };
                    PivotValue { field: field.into(), weight_col: (agg == TimeAgg::WAvgAtClosing).then(|| "Balance".into()), time: Some(TimeValue::of(agg)), ..Default::default() }
                }
            }
        } else {
            let agg = *r.pick(&[PivotAgg::Sum, PivotAgg::Average, PivotAgg::Min, PivotAgg::Max, PivotAgg::Count, PivotAgg::CountDistinct, PivotAgg::WeightedAvg]);
            let limit = branch_field("Limit").name;
            let field = match agg {
                PivotAgg::Count | PivotAgg::CountDistinct => r.pick(&["Customer", "Balance", "GL", "Date", limit.as_str()]).to_string(),
                PivotAgg::WeightedAvg => "Rate".to_string(),
                _ => r.pick(&["Balance", "Rate", "GL", limit.as_str()]).to_string(),
            };
            PivotValue { field, agg, weight_col: (agg == PivotAgg::WeightedAvg).then(|| "Balance".into()), look: ValueLook { show_as: if agg == PivotAgg::Sum { *r.pick(PivotShowAs::all()) } else { Default::default() }, ..Default::default() }, ..Default::default() }
        };
        if !s.values.iter().any(|o| o.label() == v.label()) {
            s.values.push(v);
        }
    }
    if r.one_in(2) {
        s.filters.push(PivotFilter { field: "Product".into(), values: vec![Some("Product 1".into()), Some("Product 4".into()), None] });
    }
    if r.one_in(4) {
        s.filters.push(PivotFilter { field: branch_field("Zone").name, values: vec![Some("Zone 1".into()), Some("(no match)".into())] });
    }
    // a filter on a month or on the date itself, in Rows and Columns or not
    if r.one_in(3) {
        let (field, values) = match (r.below(3), own_dates) {
            (0, _) => ("Date".to_string(), ["2026-03-31", "2026-05-31"]),
            (_, true) => {
                let f = date_part(DatePart::MonthYear);
                if !s.date_fields.iter().any(|o| o.name == f.name) {
                    s.date_fields.push(f.clone());
                }
                (f.name, ["Mar 2026", "May 2026"])
            }
            (_, false) => {
                let f = cal_field("Month-Year");
                if !s.model_fields.iter().any(|o| o.name == f.name) {
                    s.model_fields.push(f.clone());
                }
                (f.name, ["Mar 2026", "May 2026"])
            }
        };
        s.filters.push(PivotFilter { field, values: values.iter().map(|v| Some(v.to_string())).collect() });
    }
    if r.one_in(3) {
        s.sort_by_value = Some(PivotSortByValue { value_index: 0, descending: r.one_in(2) });
    }
    s
}

fn near(a: f64, b: f64, scale: f64) -> bool {
    a == b || (a - b).abs() <= 1e-9_f64.min(1e-12 * scale) || (a - b).abs() <= 1e-11 * a.abs().max(b.abs())
}

fn compare(what: &str, a: &PivotBuild, b: &PivotBuild) {
    assert_eq!(a.df.get_column_names(), b.df.get_column_names(), "{what}: headings");
    assert_eq!(a.df.dtypes(), b.df.dtypes(), "{what}: types");
    assert_eq!(a.df.height(), b.df.height(), "{what}: rows");
    assert_eq!(a.warnings, b.warnings, "{what}: warnings");
    assert_eq!(a.notes, b.notes, "{what}: notes");
    assert_eq!(a.time_rows, b.time_rows, "{what}: the dates behind the cells");
    // rows that tie on the value they are sorted by may differ in the last digit of it: rows are matched by their labels
    let at: std::collections::HashMap<_, usize> = b.row_keys.iter().enumerate().map(|(i, k)| (k.clone(), i)).collect();
    assert_eq!(at.len(), b.row_keys.len());
    for (i, col) in a.df.get_columns().iter().enumerate() {
        let other = &b.df.get_columns()[i];
        for (r, key) in a.row_keys.iter().enumerate() {
            let q = *at.get(key).unwrap_or_else(|| panic!("{what}: row {key:?} is missing"));
            match (col.get(r).expect("cell"), other.get(q).expect("cell")) {
                (AnyValue::Float64(x), AnyValue::Float64(y)) => assert!(near(x, y, 1e6), "{what}: {} at {key:?}: {x} and {y}", col.name()),
                (x, y) => assert_eq!(x, y, "{what}: {} at {key:?}", col.name()),
            }
        }
    }
}

/// `n` random pivots built from the file and from the kept rows.
fn both_ways(name: &str, src: &TabSource, d: &Path, own_dates: bool, n: usize, seed: u64) -> usize {
    let mut r = Dice(seed);
    let mut built = 0;
    with_scope(scope(d, own_dates), || {
        for i in 0..n {
            let s = random_spec(&mut r, own_dates);
            let what = format!("{name} {i}: {s:?}");
            let slow = build_pivot(compile_tab_lazy(src, &[], d).expect("opens"), &s);
            let _screen = on_screen();
            let rows = rows_for(src, &[], d).expect("kept");
            assert!(matches!(rows, InputRows::Kept(_)), "the rows are kept");
            let fast = build_pivot(rows.clone(), &s);
            match (&slow, &fast) {
                (Ok(a), Ok(b)) => {
                    compare(&what, a, b);
                    if s.sort_by_value.is_none() {
                        assert_eq!(a.row_keys, b.row_keys, "{what}: the order of the rows");
                    }
                    built += 1;
                }
                (Err(a), Err(b)) => assert_eq!(format!("{a:#}"), format!("{b:#}"), "{what}"),
                (Ok(_), Err(e)) => panic!("{what}: only the kept rows refuse: {e:#}"),
                (Err(e), Ok(_)) => panic!("{what}: only the file refuses: {e:#}"),
            }
            if i % 5 == 0 && slow.is_ok() {
                let plain = pivot_mixed_sign_cells(compile_tab_lazy(src, &[], d).expect("opens"), &s).expect("mixed");
                assert_eq!(plain, pivot_mixed_sign_cells(rows, &s).expect("mixed"), "{what}");
            }
        }
    });
    built
}

#[test]
fn random_pivots_of_a_csv_file_are_the_same() {
    let d = dir("random_csv");
    let src = source(&d, "accounts", &table(8_000), true);
    let built = both_ways("csv", &src, &d, false, 30, 11);
    assert!(built >= 20, "most of the random pivots are real ones: {built}");
}

#[test]
fn random_pivots_shared_between_threads_are_the_same() {
    let d = dir("random_parquet");
    let src = source(&d, "accounts", &table(60_000), false);
    let built = both_ways("parquet", &src, &d, false, 10, 23);
    assert!(built >= 6, "most of the random pivots are real ones: {built}");
}

#[test]
fn random_pivots_by_the_dates_of_the_table_are_the_same() {
    let d = dir("random_dates");
    let src = source(&d, "accounts", &table(8_000), false);
    let built = both_ways("own dates", &src, &d, true, 60, 37);
    assert!(built >= 40, "most of the random pivots are real ones: {built}");
}

fn balances() -> DataFrame {
    let day = |t: &str| micro_parquet::dates::days_from_date(NaiveDate::parse_from_str(t, "%Y-%m-%d").expect("a date"));
    DataFrame::new(vec![
        Series::new("Branch".into(), vec!["Branch 1", "Branch 1", "Branch 2", "Branch 2", "Branch 3"]),
        Series::new("Date".into(), vec![day("2026-05-31"), day("2026-06-30"), day("2026-05-31"), day("2026-06-30"), day("2026-05-31")]).cast(&DataType::Date).expect("dates"),
        Series::new("Balance".into(), vec![100.0, 150.0, 200.0, 250.0, 900.0]),
        Series::new("Rate".into(), vec![9.0, 10.0, 6.0, 4.0, 5.0]),
    ])
    .expect("balances")
}

/// Worked by hand: at 30 June Branch 3 has no rows, so it closes at 0 and the bank at 150 + 250 = 400, not 1,300.
/// The rate at closing is (150 x 10 + 250 x 4) / 400 = 6.25.
#[test]
fn a_closing_balance_is_that_of_the_last_date_only() {
    let d = dir("closing");
    let src = source(&d, "balances", &balances(), false);
    let value = |f: &str, agg, w: Option<&str>| PivotValue { field: f.into(), weight_col: w.map(|w| w.into()), time: Some(TimeValue::of(agg)), ..Default::default() };
    let s = PivotSpec {
        rows: vec!["Branch".into()],
        values: vec![value("Balance", TimeAgg::ClosingBalance, None), value("Rate", TimeAgg::WAvgAtClosing, Some("Balance"))],
        column_totals: true,
        data_tab: "t1".into(),
        ..Default::default()
    };
    let _screen = on_screen();
    let b = with_scope(scope(&d, false), || fast_rows::pivot_of(&src, &[], &s, &d)).expect("the pivot");
    let read = |c: usize| -> Vec<Option<f64>> { b.df.get_columns()[c].f64().expect("numbers").into_iter().collect() };
    assert_eq!(read(1), vec![Some(150.0), Some(250.0), Some(0.0), Some(400.0)]);
    assert_eq!(read(2)[3], Some(6.25));
    // a month filter that is not in Rows or Columns chooses the closing date: 31 May, 100 + 200 + 900
    let f = cal_field("Month-Year");
    let of_may = PivotSpec { filters: vec![PivotFilter { field: f.name.clone(), values: vec![Some("May 2026".into())] }], model_fields: vec![f], ..s.clone() };
    let b = with_scope(scope(&d, false), || fast_rows::pivot_of(&src, &[], &of_may, &d)).expect("the pivot");
    assert_eq!(total(&b), 1200.0);
    // the reporting date set to 31 May: the finished pivot of June is not shown again
    let mut may = (*scope(&d, false).expect("scope")).clone();
    may.calendar.as_mut().expect("calendar").as_of = NaiveDate::from_ymd_opt(2026, 5, 31);
    let b = with_scope(Some(Arc::new(may)), || fast_rows::pivot_of(&src, &[], &s, &d)).expect("the pivot");
    assert_eq!(total(&b), 1200.0);
}

fn spec_of(rows: &[&str], field: &str, agg: PivotAgg) -> PivotSpec {
    PivotSpec { rows: rows.iter().map(|r| r.to_string()).collect(), values: vec![PivotValue { field: field.into(), agg, ..Default::default() }], column_totals: true, ..Default::default() }
}

fn total(b: &PivotBuild) -> f64 {
    b.df.get_columns()[1].f64().expect("numbers").get(b.df.height() - 1).expect("a total")
}

/// One test for what touches the limits and the files on disk: the copy is written once and read again, a changed file gives the
/// new numbers, and changed steps never reuse the rows of others.
#[test]
fn the_copy_follows_the_file_and_the_steps() {
    let d = dir("copy");
    let src = source(&d, "balances", &balances(), true);
    let copies = || std::fs::read_dir(&d).expect("dir").flatten().filter(|e| e.file_name().to_string_lossy().starts_with("pivotrows_")).flat_map(|e| std::fs::read_dir(e.path()).expect("the folder of this run").flatten()).filter(|e| e.path().extension().is_some_and(|x| x == "parquet")).count();
    fast_rows::SMALL_FILES_NOW.store(0, std::sync::atomic::Ordering::Relaxed);
    let _screen = on_screen();
    let s = spec_of(&["Branch"], "Balance", PivotAgg::Sum);
    assert_eq!(total(&fast_rows::pivot_of(&src, &[], &s, &d).expect("pivot")), 1600.0);
    assert_eq!(copies(), 1);
    // another pivot, and the table let go from memory in between: the same copy
    fast_rows::forget_all();
    assert_eq!(total(&fast_rows::pivot_of(&src, &[], &spec_of(&["Date"], "Balance", PivotAgg::Max), &d).expect("pivot")), 900.0);
    assert_eq!(copies(), 1);
    // a step before the pivot
    let steps = vec![TransformStep::KeepRows { keep: micro_parquet::table_steps::KeepWhich::Range, first: 1, count: 2 }];
    assert_eq!(total(&fast_rows::pivot_of(&src, &steps, &s, &d).expect("pivot")), 250.0);
    assert_eq!(copies(), 2);
    // the file is replaced: the old rows are not used again
    let mut more = balances();
    more = more.vstack(&balances()).expect("stacked");
    let src = source(&d, "balances", &more, true);
    assert_eq!(total(&fast_rows::pivot_of(&src, &[], &s, &d).expect("pivot")), 3200.0);
    // no room for a copy: the pivot is still right, read from the file
    let nowhere = d.join("not a folder");
    let steps = vec![TransformStep::RemoveBlankRows {}];
    assert!(matches!(rows_for(&src, &steps, &nowhere).expect("rows"), InputRows::Lazy(_)));
    assert_eq!(total(&fast_rows::pivot_of(&src, &steps, &s, &nowhere).expect("pivot")), 3200.0);
    // another window that starts leaves these copies alone; closing the app deletes them
    let before = copies();
    micro_parquet::fast_copies::clean_left(&d);
    assert_eq!((before, copies()), (3, 3));
    fast_rows::close(&d);
    assert_eq!(std::fs::read_dir(&d).expect("dir").flatten().filter(|e| e.file_name().to_string_lossy().starts_with("pivotrows_")).count(), 0);
    assert_eq!(total(&fast_rows::pivot_of(&src, &[], &s, &d).expect("pivot")), 3200.0);
    fast_rows::SMALL_FILES_NOW.store(fast_rows::SMALL_FILES, std::sync::atomic::Ordering::Relaxed);
}

/// A pivot step in a tab: the table on screen, the steps after the pivot and the check of the steps agree with the plain way.
#[test]
fn steps_after_a_pivot_and_filter_values_agree() {
    let d = dir("steps");
    let src = source(&d, "accounts", &table(8_000), false);
    let steps = vec![
        TransformStep::from_pivot_spec(spec_of(&["Region", "Product"], "Balance", PivotAgg::Average)),
        TransformStep::SortRows { levels: vec![SortLevel { column: "Region".into(), ..Default::default() }, SortLevel { column: "Product".into(), ..Default::default() }] },
    ];
    let plain = compile_tab_lazy(&src, &steps, &d).expect("compiles").collect().expect("collects");
    let values = |lf: LazyFrame| distinct_field_values(lf, "Branch", 10).expect("values");
    let listed = values(compile_tab_lazy(&src, &[], &d).expect("compiles"));
    let bad = vec![TransformStep::from_pivot_spec(spec_of(&["Nowhere"], "Balance", PivotAgg::Sum))];
    let issues = validate_steps(&src, &bad, &d).expect("checks");
    let _screen = on_screen();
    let kept = compile_tab_lazy(&src, &steps, &d).expect("compiles").collect().expect("collects");
    assert_eq!(plain.select(["Region", "Product"]).expect("labels"), kept.select(["Region", "Product"]).expect("labels"));
    let name = plain.get_column_names()[2].to_string();
    for (a, b) in plain.column(&name).expect("a").f64().expect("n").into_iter().zip(kept.column(&name).expect("b").f64().expect("n")) {
        assert!(near(a.expect("x"), b.expect("y"), 1e6));
    }
    assert_eq!(listed, values(fast_rows::values_for(&src, &[], "Branch", false, &d).expect("reads").expect("kept")));
    assert_eq!(issues, validate_steps(&src, &bad, &d).expect("checks"));
    assert_eq!(issues.len(), 1);
}

/// Formula measures read the same rows; only the columns nothing names are left out of memory.
#[test]
fn formula_measures_are_the_same() {
    let d = dir("formula");
    let src = source(&d, "accounts", &table(8_000), false);
    let m = |name: &str, formula: &str, kind| SavedFormulaMeasure { name: name.into(), formula: formula.into(), meta: MeasureMeta { kind, ..Default::default() } };
    let list = Some(Arc::new(vec![m("Yield", "WAVG(rate, Balance) * 2", MeasureKind::Ratio), m("Lines", "COUNT(Customer)", MeasureKind::Flow), m("Closing", "SUM(balance)", MeasureKind::Stock)]));
    let v = |f: &str| PivotValue { field: f.into(), agg: PivotAgg::Formula, ..Default::default() };
    let s = PivotSpec { rows: vec!["Region".into()], columns: vec!["GL".into()], values: vec![v("Yield"), v("Lines"), v("Closing")], filters: vec![PivotFilter { field: "Product".into(), values: vec![Some("Product 1".into())] }], row_totals: true, column_totals: true, ..Default::default() };
    with_measures_scope(list, || {
        let slow = build_pivot(compile_tab_lazy(&src, &[], &d).expect("opens"), &s).expect("slow");
        let _screen = on_screen();
        let fast = fast_rows::pivot_of(&src, &[], &s, &d).expect("fast");
        compare("formula", &slow, &fast);
    });
}

/// The rounding error of a long sum is carried along: a million small amounts beside a large one add up exactly.
#[test]
fn totals_do_not_drift() {
    let d = dir("drift");
    let mut v = vec![0.01f64; 200_000];
    v[0] = 1e14;
    v.push(-1e14);
    let df = DataFrame::new(vec![Series::new("K".into(), vec!["a"; v.len()]), Series::new("X".into(), v)]).expect("table");
    let src = source(&d, "drift", &df, false);
    let _screen = on_screen();
    let b = fast_rows::pivot_of(&src, &[], &spec_of(&["K"], "X", PivotAgg::Sum), &d).expect("pivot");
    assert!((total(&b) - 1999.99).abs() < 1e-9, "{}", total(&b));
}
