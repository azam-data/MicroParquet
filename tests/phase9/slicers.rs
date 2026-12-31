//! Slicers of numbers and dates (31 Dec 2026): a range reaches charts, pivots, cards and "More charts" with the same numbers, and a closing
//! balance keeps its date. BR-01 has 100, 200 and 300 on 31 Oct, 30 Nov and 18 Dec; BR-02 has 10 and 20 and left after November.

use crate::p9_closing::*;
use crate::common::{dir, parquet};
use crate::p9_m3::*;
use micro_parquet::dashboard::{field_values, ItemData, ItemSource, PageFilter};
use micro_parquet::kpi::{KpiSource, KpiSpec, TableStat};
use micro_parquet::models::*;
use micro_parquet::project::SavedExtendedChart;
use micro_parquet::slicers::SlicerKind;
use micro_parquet::tab_jobs::{show_rows_job, JobOutput, ShowRowsRequest};

type Picks = Vec<(PageFilter, Vec<String>)>;

fn range(kind: SlicerKind, field: &str, lo: &str, hi: &str) -> (PageFilter, Vec<String>) {
    (PageFilter { kind, ..pick(field, "").0 }, vec![lo.into(), hi.into()])
}

fn days(lo: &str, hi: &str) -> (PageFilter, Vec<String>) {
    range(SlicerKind::DateRange, "Date", lo, hi)
}

fn sizes(lo: &str, hi: &str) -> (PageFilter, Vec<String>) {
    range(SlicerKind::NumberRange, "Balance", lo, hi)
}

fn rows(v: &[(&str, f64)]) -> Vec<(String, Option<f64>)> {
    v.iter().map(|(b, x)| (b.to_string(), Some(*x))).collect()
}

/// The closing balance by branch, on every kind of item, and the balance of the three kinds of card.
fn check(name: &str, picks: Picks, want: &[(&str, f64)]) {
    let dd = dir(&format!("p9slicers_{name}"));
    let want = rows(want);
    assert_eq!(pivot(&dd, time("Balance", TimeAgg::ClosingBalance), &picks), want, "{name}: a pivot");
    let stock: Vec<_> = pivot(&dd, plain("Stock", PivotAgg::Formula), &picks).into_iter().map(|(b, v)| (b, v.or(Some(0.0)))).collect();
    assert_eq!(stock, want, "{name}: a pivot of a Stock measure");
    assert_eq!(of_chart(&chart(&dd, by_branch(false), &picks)), want, "{name}: a chart");
    assert_eq!(of_chart(&chart(&dd, by_branch(true), &picks)), want, "{name}: a chart of a time value");
    let e = more(&dd, SavedExtendedChart { kind: "Funnel".into(), cat_col: "Branch".into(), val_col: "Balance".into(), ..Default::default() }, &picks).expect("a funnel");
    let mut got: Vec<_> = e.pairs.cats.iter().cloned().zip(e.pairs.v1.iter().map(|v| Some(*v))).collect();
    got.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(got, want, "{name}: more charts");
    let total: f64 = want.iter().filter_map(|x| x.1).sum();
    for (what, spec) in cards() {
        let v = card(&dd, spec, &picks);
        assert_eq!((v.current, v.reason.clone()), (Some(total), None), "{name}: {what}, {}", v.period);
    }
}

fn cards() -> Vec<(&'static str, KpiSpec)> {
    let column = KpiSpec { source: KpiSource::Value { tab: "t1".into(), value: plain("Balance", PivotAgg::Sum) }, table_stat: Some(TableStat::Value), closing_on: Some("Date".into()), ..Default::default() };
    vec![
        ("a column", column),
        ("a base measure", KpiSpec { source: KpiSource::Measure("Closing".into()), sparkline: true, ..Default::default() }),
        ("a time value", KpiSpec { source: KpiSource::Value { tab: "t1".into(), value: time("Balance", TimeAgg::ClosingBalance) }, ..Default::default() }),
    ]
}

#[test]
fn slicers_a_date_range_closes_on_the_last_date_it_leaves() {
    check("dates", vec![days("", "2026-11-30")], &[("BR-01", 200.0), ("BR-02", 20.0)]);
    check("one_month", vec![days("2026-10-01", "2026-10-31")], &[("BR-01", 100.0), ("BR-02", 10.0)]);
    check("dates_and_branch", vec![days("2026-10-01", "2026-12-10"), pick("Branch", "BR-02")], &[("BR-02", 20.0)]);
}

#[test]
fn slicers_a_number_range_keeps_the_tables_last_date() {
    check("large", vec![sizes("150", "")], &[("BR-01", 300.0)]);
    // BR-02 has no row on 18 Dec: 0, never November's 20
    check("small", vec![sizes("", "50")], &[("BR-02", 0.0)]);
    check("both", vec![sizes("15", "250"), days("", "2026-11-30")], &[("BR-01", 200.0), ("BR-02", 20.0)]);
}

#[test]
fn slicers_a_month_list_moves_the_cards_too() {
    check("month", vec![pick_month("Nov 2026")], &[("BR-01", 200.0), ("BR-02", 20.0)]);
    let dd = dir("p9slicers_period");
    let v = card(&dd, cards().remove(1).1, &[days("", "2026-11-30")]);
    assert_eq!((v.period.as_str(), v.spark.last().copied().flatten()), ("Nov 2026", Some(220.0)));
}

#[test]
fn slicers_a_flow_adds_up_only_the_rows_in_the_range() {
    let dd = dir("p9slicers_flow");
    let of = |picks: &Picks| pivot(&dd, plain("Interest", PivotAgg::Sum), picks);
    assert_eq!(of(&vec![sizes("15", "250")]), rows(&[("BR-01", 2.0), ("BR-02", 1.0)]));
    assert_eq!(of(&vec![sizes("10", "10")]), rows(&[("BR-02", 1.0)]), "both ends count");
    assert_eq!(of(&vec![days("2026-11-01", "")]), rows(&[("BR-01", 2.0), ("BR-02", 1.0)]));
    assert_eq!(of(&vec![sizes("", "")]), rows(&[("BR-01", 3.0), ("BR-02", 2.0)]), "an open range keeps every row");
}

#[test]
fn slicers_a_range_with_no_rows_shows_nothing_and_never_everything() {
    let dd = dir("p9slicers_none");
    for picks in [vec![days("2026-11-01", "2026-11-15")], vec![sizes("5000", "")]] {
        let p = std::panic::catch_unwind(|| pivot(&dd, plain("Interest", PivotAgg::Sum), &picks)).unwrap_or_default();
        assert!(p.iter().all(|(_, v)| v.is_none_or(|x| x == 0.0)), "{p:?}");
        for (what, spec) in cards() {
            let v = card(&dd, spec, &picks);
            assert!(v.current.is_none_or(|x| x == 0.0), "{what}: {v:?}");
        }
    }
}

#[test]
fn slicers_the_rows_behind_a_cell_are_the_rows_of_the_range() {
    let dd = dir("p9slicers_rows");
    let source = parquet(&dd, "accounts", &data());
    let s = spec(&["Branch"], &[], vec![plain("Interest", PivotAgg::Sum)], &[]);
    let picks = vec![sizes("15", "250"), days("", "2026-11-30")];
    let Ok(ItemData::Table(t)) = item(&dd, ItemSource::Pivot { base: source.clone(), steps: vec![], spec: s.clone() }, &picks) else { panic!("a pivot") };
    let column = t.df.get_column_names()[1].to_string();
    let req = ShowRowsRequest { base: source, steps: vec![TransformStep::from_pivot_spec(s.clone())], pivot_at: 0, spec: s, later_made: vec![], row: 0, column, expected_rows: t.df.height(), picks, temp_dir: dd.clone() };
    let r = micro_parquet::model::with_scope(model(&dd), || show_rows_job(req, &micro_parquet::jobs::JobCtx::inert())).expect("the rows");
    let JobOutput::ShowRows(r) = r else { panic!("rows") };
    let df = micro_parquet::engine::compile_tab_lazy(&r.base, &r.steps, &dd).expect("a table").collect().expect("rows");
    assert_eq!(crate::common::floats(&df, "Balance"), [Some(100.0), Some(200.0)], "BR-01's rows in both ranges");
    let conditions = format!("{:?}", r.steps);
    assert!(conditions.contains("Between") && !conditions.contains("\"1\""), "the tab's filter is the range itself: {conditions}");
}

#[test]
fn slicers_a_range_offers_the_datas_own_ends_and_refuses_another_type() {
    let dd = dir("p9slicers_ends");
    let source = parquet(&dd, "accounts", &data());
    let ends = |f: &PageFilter| field_values(&source, &[], f, &dd).map(|v| v.0).map_err(|e| format!("{e:#}"));
    assert_eq!(ends(&sizes("", "").0), Ok(vec!["10".into(), "300".into()]));
    assert_eq!(ends(&days("", "").0), Ok(vec!["2026-10-31".into(), "2026-12-18".into()]));
    let wrong = range(SlicerKind::NumberRange, "Branch", "", "").0;
    assert!(ends(&wrong).is_err_and(|e| e.contains("needs a number column")));
    // a range on a linked table's column
    let month = PageFilter { kind: SlicerKind::NumberRange, field: cal_field("Year").name.clone(), model: Some(cal_field("Year")), ..sizes("", "").0 };
    let years = micro_parquet::model::with_scope(model(&dd), || ends(&month));
    println!("{years:?}");
}
