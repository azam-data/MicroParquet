//! A chart, a "More charts" form and a KPI card read a closing balance as the pivot does (owner, 28 Dec 2026): on the table's last date,
//! whatever rows the page's filters leave. A branch with no row on that date is 0, never the balance of an earlier date.

use crate::common::{dir, parquet};
use crate::p9_m3::*;
use micro_parquet::charts::data::ChartData;
use micro_parquet::charts::spec::{ChartAgg, ChartSpec, MeasureSpec};
use micro_parquet::dashboard::{compute_item, ItemData, ItemRequest, ItemSource, PageFilter};
use micro_parquet::formula_measures::with_measures_scope;
use micro_parquet::kpi::{KpiSource, KpiSpec, KpiValue, TableStat};
use micro_parquet::measures::{MeasureKind, MeasureMeta, NamedMeasure, Sign};
use micro_parquet::model::{with_scope, ModelContext, ModelFieldRef, SavedFormulaMeasure};
use micro_parquet::models::*;
use micro_parquet::project::SavedExtendedChart;
use polars::prelude::*;
use std::path::Path;
use std::sync::Arc;

/// BR-01 has a balance on every date; BR-02 left after November.
pub fn data() -> DataFrame {
    DataFrame::new(vec![
        strs("Branch", &["BR-01", "BR-02", "BR-01", "BR-02", "BR-01"]).into(),
        strs("Side", &["A", "B", "A", "B", "A"]).into(),
        dates("Date", &["2026-10-31", "2026-10-31", "2026-11-30", "2026-11-30", "2026-12-18"]).into(),
        nums("Balance", &[100.0, 10.0, 200.0, 20.0, 300.0]),
        nums("Interest", &[1.0; 5]),
        nums("Rate", &[1.0, 1.0, 2.0, 2.0, 9.0]),
    ])
    .expect("data")
}

pub fn base() -> NamedMeasure {
    NamedMeasure::Base { name: "Closing".into(), tab: "t1".into(), column: "Balance".into(), aggregation: TimeAgg::ClosingBalance, filters: vec![], sign: Sign::Plus, weight: None }
}

pub fn model(dd: &Path) -> Option<Arc<ModelContext>> {
    crate::p9_m5::scope5(dd, "2026-12-18", None, vec![base()])
}

pub fn pick(field: &str, value: &str) -> (PageFilter, Vec<String>) {
    (PageFilter { id: "f".into(), label: field.into(), tab: "t1".into(), field: field.into(), ..Default::default() }, vec![value.into()])
}

pub fn pick_month(value: &str) -> (PageFilter, Vec<String>) {
    let f: ModelFieldRef = cal_field("Month-Year");
    (PageFilter { model: Some(f.clone()), ..pick(&f.name, value).0 }, vec![value.into()])
}

pub fn item(dd: &Path, source: ItemSource, picks: &[(PageFilter, Vec<String>)]) -> Result<ItemData, String> {
    let stock = SavedFormulaMeasure { name: "Stock".into(), formula: "SUM(Balance)".into(), meta: MeasureMeta { kind: MeasureKind::Stock, date_column: Some("Date".into()), ..Default::default() }, ..Default::default() };
    let req = ItemRequest { item_id: "i".into(), source, picks: picks.to_vec(), drill: vec![], temp_dir: dd.to_path_buf() };
    with_measures_scope(Some(Arc::new(vec![stock])), || with_scope(model(dd), || compute_item(&req))).map_err(|e| format!("{e:#}"))
}

pub fn chart(dd: &Path, spec: ChartSpec, picks: &[(PageFilter, Vec<String>)]) -> ChartData {
    match item(dd, ItemSource::Chart { base: parquet(dd, "accounts", &data()), steps: vec![], spec }, picks) {
        Ok(ItemData::Chart(c)) => *c,
        other => panic!("{other:?}"),
    }
}

pub fn card(dd: &Path, spec: KpiSpec, picks: &[(PageFilter, Vec<String>)]) -> KpiValue {
    match item(dd, ItemSource::Kpi { spec, tab_key: "t1".into(), base: parquet(dd, "accounts", &data()), steps: vec![] }, picks) {
        Ok(ItemData::Kpi(k)) => *k,
        other => panic!("{other:?}"),
    }
}

pub fn more(dd: &Path, c: SavedExtendedChart, picks: &[(PageFilter, Vec<String>)]) -> Result<micro_parquet::charts::extended::ExtendedData, String> {
    match item(dd, ItemSource::Extended { base: parquet(dd, "accounts", &data()), steps: vec![], chart: c }, picks)? {
        ItemData::Extended(e) => Ok(*e),
        other => panic!("{other:?}"),
    }
}

/// The pivot's own closing balances by branch.
pub fn pivot(dd: &Path, value: PivotValue, picks: &[(PageFilter, Vec<String>)]) -> Vec<(String, Option<f64>)> {
    let heading = value.label();
    let source = ItemSource::Pivot { base: parquet(dd, "accounts", &data()), steps: vec![], spec: spec(&["Branch"], &[], vec![value], &[]) };
    let Ok(ItemData::Table(t)) = item(dd, source, picks) else { panic!("a pivot") };
    let names = crate::common::strings(&t.df, "Branch");
    names.into_iter().flatten().zip(crate::common::floats(&t.df, t.df.get_column_names()[1].as_str())).filter(|(n, _)| n != "Grand total").inspect(|(n, v)| println!("{heading}: {n} {v:?}")).collect()
}

pub fn of_chart(d: &ChartData) -> Vec<(String, Option<f64>)> {
    d.categories.iter().cloned().zip(d.values[0].iter().copied()).collect()
}

pub fn by_branch(time: bool) -> ChartSpec {
    let mut s = ChartSpec { category: "Branch".into(), by_value: false, ..Default::default() };
    if time {
        s.value = Some("Balance".into());
        s.agg = ChartAgg::Sum;
        s.time = Some(TimeValue::of(TimeAgg::ClosingBalance));
        s.data_tab = "t1".into();
    } else {
        s.measures = vec![MeasureSpec { column: Some("Balance".into()), agg: ChartAgg::Sum, ..Default::default() }];
    }
    s
}

#[test]
fn closing_every_kind_of_chart_shows_the_pivots_number_with_and_without_a_page_filter() {
    let dd = dir("p9closing_charts");
    let zero = |b: &str, v: f64| (b.to_string(), Some(v));
    for (picks, want) in [(vec![], vec![zero("BR-01", 300.0), zero("BR-02", 0.0)]), (vec![pick("Branch", "BR-02")], vec![zero("BR-02", 0.0)]), (vec![pick("Branch", "BR-01")], vec![zero("BR-01", 300.0)])] {
        assert_eq!(pivot(&dd, time("Balance", TimeAgg::ClosingBalance), &picks), want, "the pivot, {picks:?}");
        assert_eq!(pivot(&dd, plain("Stock", PivotAgg::Formula), &picks).iter().map(|(b, v)| (b.clone(), v.or(Some(0.0)))).collect::<Vec<_>>(), want, "a pivot of a Stock measure, {picks:?}");
        assert_eq!(of_chart(&chart(&dd, by_branch(false), &picks)), want, "a chart, {picks:?}");
        assert_eq!(of_chart(&chart(&dd, by_branch(true), &picks)), want, "a chart of a time value, {picks:?}");
        let e = more(&dd, SavedExtendedChart { kind: "Funnel".into(), cat_col: "Branch".into(), val_col: "Balance".into(), ..Default::default() }, &picks).expect("a funnel");
        assert_eq!(e.pairs.cats.iter().cloned().zip(e.pairs.v1.iter().map(|v| Some(*v))).collect::<Vec<_>>(), want, "more charts, {picks:?}");
    }
    // the reader's own choice of date: November's balances
    let nov = [pick_month("Nov 2026"), pick("Branch", "BR-02")];
    assert_eq!(of_chart(&chart(&dd, by_branch(false), &nov)), [zero("BR-02", 20.0)]);
    assert_eq!(of_chart(&chart(&dd, by_branch(true), &nov)), [zero("BR-02", 20.0)]);
}

#[test]
fn closing_a_time_chart_by_month_and_branch_is_the_pivots_grid() {
    let dd = dir("p9closing_grid");
    let f = cal_field("Month-Year");
    let mut time = by_branch(true);
    (time.category, time.category_model, time.series) = (f.name.clone(), Some(f.clone()), Some("Branch".into()));
    let mut plain = by_branch(false);
    (plain.category, plain.category_model, plain.series) = (f.name.clone(), Some(f), Some("Branch".into()));
    for s in [time, plain] {
        let d = chart(&dd, s, &[]);
        let at = |month: &str, branch: &str| d.values[d.series.iter().position(|x| x == branch).expect("series")][d.categories.iter().position(|x| x == month).expect("month")];
        assert_eq!([at("Nov 2026", "BR-01"), at("Nov 2026", "BR-02"), at("Dec 2026", "BR-01"), at("Dec 2026", "BR-02")], [Some(200.0), Some(20.0), Some(300.0), Some(0.0)], "{:?}", d.values);
    }
}

#[test]
fn closing_every_kpi_card_is_0_when_the_filter_leaves_no_row_on_the_last_date() {
    let dd = dir("p9closing_cards");
    let whole = |value: PivotValue, closing_on: Option<&str>| KpiSpec { source: KpiSource::Value { tab: "t1".into(), value }, table_stat: Some(TableStat::Value), closing_on: closing_on.map(Into::into), ..Default::default() };
    let cards = [
        ("a column", whole(plain("Balance", PivotAgg::Sum), Some("Date"))),
        ("a base measure", KpiSpec { source: KpiSource::Measure("Closing".into()), sparkline: true, ..Default::default() }),
        ("a time value", KpiSpec { source: KpiSource::Value { tab: "t1".into(), value: time("Balance", TimeAgg::ClosingBalance) }, ..Default::default() }),
    ];
    for (name, spec) in cards {
        assert_eq!(card(&dd, spec.clone(), &[]).current, Some(300.0), "{name}");
        assert_eq!(card(&dd, spec.clone(), &[pick("Branch", "BR-01")]).current, Some(300.0), "{name}");
        let v = card(&dd, spec.clone(), &[pick("Branch", "BR-02")]);
        assert_eq!((v.current, v.reason.clone()), (Some(0.0), None), "{name}");
        if spec.sparkline {
            assert_eq!(v.spark[9..], [Some(10.0), Some(20.0), Some(0.0)], "{name}");
            assert!(v.spark[..9].iter().all(Option::is_none), "months the table does not have stay gaps: {:?}", v.spark);
        }
    }
    let v = card(&dd, whole(plain("Balance", PivotAgg::Sum), Some("Date")), &[pick("Branch", "BR-02")]);
    assert!(v.period.contains("18 Dec 2026"), "the card says which date: {}", v.period);
    // a Stock measure: no balance on 18 Dec, so never November's 20
    let v = card(&dd, whole(plain("Stock", PivotAgg::Formula), None), &[pick("Branch", "BR-02")]);
    assert!(v.current.is_none_or(|x| x == 0.0), "{v:?}");
    let v = card(&dd, whole(plain("Balance", PivotAgg::Sum), Some("Date")), &[pick("Branch", "BR-02"), pick_month("Nov 2026")]);
    assert_eq!(v.current, Some(20.0), "a month picked is the reader's own date");
}

/// Every form of More charts, filtered to the branch that left: 0, or a message that names the date; never 20 or 10.
#[test]
fn closing_no_form_of_more_charts_brings_back_an_earlier_balance() {
    let dd = dir("p9closing_more");
    let c = |s: &str| s.to_string();
    for kind in ["Combo", "Funnel", "Gauge", "Radar", "Pareto", "Small Multiples", "Sunburst", "Slope", "Spine", "Lollipop", "Bump", "Dot Plot", "Dot Strip", "Beeswarm", "Marimekko", "Arc"] {
        let mut x = SavedExtendedChart { kind: c(kind), title: c(kind), cat_col: c("Branch"), level2_col: c("Side"), val_col: c("Balance"), date_col: c("Side"), target: Some(5.0), ..Default::default() };
        if matches!(kind, "Combo" | "Radar" | "Slope") {
            x.val2_col = c("Interest");
        }
        match more(&dd, x, &[pick("Branch", "BR-02")]) {
            Ok(e) => {
                let (heads, rows) = micro_parquet::charts::extended::number_table(&e);
                assert!(rows.iter().flatten().all(|v| v != "20" && v != "10" && v != "30" && !v.starts_with("20.") && !v.starts_with("10.")), "{kind}: {heads:?} {rows:?}");
                assert!(e.notes.iter().any(|n| n.contains("no rows on the last date, 18 Dec 2026")), "{kind}: {:?}", e.notes);
                let l = micro_parquet::charts::extended::extended_layout(&e, kind, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 300.0)), false).unwrap_or_else(|m| panic!("{kind}: {m}"));
                assert!(!format!("{:?}", l.prims).contains("NaN"), "{kind} is drawn");
                println!("{kind}: {rows:?} {:?}", e.notes);
            }
            Err(m) => {
                assert!(m.contains("18 Dec 2026"), "{kind}: {m}");
                println!("{kind}: {m}");
            }
        }
    }
}

/// An amount beside a balance keeps every date's rows.
#[test]
fn closing_an_amount_beside_a_balance_still_adds_up_over_the_dates() {
    let dd = dir("p9closing_mixed");
    let e = more(&dd, SavedExtendedChart { kind: "Combo".into(), cat_col: "Branch".into(), val_col: "Balance".into(), val2_col: "Interest".into(), ..Default::default() }, &[]).expect("a combo");
    assert_eq!((e.pairs.v1, e.pairs.v2), (vec![300.0, 0.0], vec![3.0, 2.0]));
}

/// A chart of balances that are all 0 is drawn whatever its form is, or says which date it has no rows for.
#[test]
fn closing_every_chart_kind_draws_a_balance_of_0() {
    use micro_parquet::charts::{layout::{layout_chart, ApproxMeasure, LayoutOpts}, spec::ChartKind};
    let dd = dir("p9closing_kinds");
    for kind in ChartKind::all() {
        let spec = ChartSpec { kind: *kind, ..by_branch(false) };
        let source = ItemSource::Chart { base: parquet(&dd, "accounts", &data()), steps: vec![], spec };
        match item(&dd, source, &[pick("Branch", "BR-02")]) {
            Ok(ItemData::Chart(c)) => {
                let l = layout_chart(&c, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 300.0)), &LayoutOpts::default(), &ApproxMeasure);
                assert!(!format!("{:?}{:?}", l.prims, l.texts).contains("NaN"), "{kind:?}");
                assert!(c.values.iter().flatten().flatten().all(|v| *v == 0.0), "{kind:?}: {:?}", c.values);
                assert!(c.notes.iter().any(|n| n.contains("no rows on the last date")), "{kind:?}: {:?}", c.notes);
            }
            Ok(other) => panic!("{other:?}"),
            Err(m) => println!("{kind:?}: {m}"),
        }
    }
}

fn by(field: &str, values: &[&str]) -> PivotFilter {
    PivotFilter { field: field.into(), values: values.iter().map(|v| Some(v.to_string())).collect() }
}

/// A month (or the date itself) picked in the pivot's filter, and not in Rows or Columns: the pivot shows what it shows for that month in
/// Rows. It used to show the latest balance for a Calendar field, and 0 for the date column.
#[test]
fn closing_a_month_filter_off_the_rows_chooses_the_pivots_closing_date() {
    let dd = dir("p9closing_month_filter");
    let month = month_year();
    let mut rate = time("Rate", TimeAgg::WAvgAtClosing);
    rate.weight_col = Some("Balance".into());
    let values = || vec![time("Balance", TimeAgg::ClosingBalance), time("Interest", TimeAgg::TotalFlow), time("Balance", TimeAgg::OpeningBalance), time("Balance", TimeAgg::PeriodAmount), time("Balance", TimeAgg::AverageBalance), rate.clone()];
    let pivot = |filters: Vec<PivotFilter>, rows: &[&str]| run(&dd, &data(), model(&dd), &PivotSpec { filters, ..spec(rows, &[], values(), &["Month-Year"]) });
    let numbers = |b: &micro_parquet::pivot_table::PivotBuild, row: &str| -> Vec<Option<f64>> { names(b)[1..].iter().map(|c| at(b, row, c)).collect() };
    let nov = pivot(vec![by(&month, &["Nov 2026"])], &["Branch"]);
    let col = "Closing balance of Balance";
    assert_eq!([at(&nov, "BR-01", col), at(&nov, "BR-02", col), at(&nov, "Grand total", col)], [Some(200.0), Some(20.0), Some(220.0)]);
    let in_rows = pivot(vec![], &[&month]);
    assert_eq!(numbers(&nov, "Grand total"), numbers(&in_rows, "Nov 2026"), "every value is the month's own");
    // two months: the later one closes
    let two = pivot(vec![by(&month, &["Oct 2026", "Nov 2026"])], &["Branch"]);
    assert_eq!((at(&two, "BR-01", col), at(&two, "BR-01", "Total of Interest")), (Some(200.0), Some(2.0)), "{:?}", names(&two));
    // the date column itself
    let day = pivot(vec![by("Date", &["2026-11-30"])], &["Branch"]);
    assert_eq!([at(&day, "BR-01", col), at(&day, "BR-02", col)], [Some(200.0), Some(20.0)]);
    // with another filter beside it, and with no filter, nothing else moves
    let both = pivot(vec![by(&month, &["Nov 2026"]), by("Branch", &["BR-02"])], &["Branch"]);
    assert_eq!(at(&both, "BR-02", col), Some(20.0));
    let none = pivot(vec![], &["Branch"]);
    assert_eq!([at(&none, "BR-01", col), at(&none, "BR-02", col)], [Some(300.0), Some(0.0)]);
}

/// The page filter of a dashboard reaches its pivots the same way.
#[test]
fn closing_a_page_filter_on_the_month_moves_the_pivot_card() {
    let dd = dir("p9closing_month_page");
    let got = pivot(&dd, time("Balance", TimeAgg::ClosingBalance), &[pick_month("Nov 2026")]);
    assert_eq!(got, [("BR-01".to_string(), Some(200.0)), ("BR-02".to_string(), Some(20.0))]);
}

/// Month to date and the prior period count from the month picked.
#[test]
fn closing_a_shift_counts_from_the_month_picked() {
    let dd = dir("p9closing_month_shift");
    let v = crate::p9_m4::tv("Balance", TimeAgg::ClosingBalance, TimeWindow::Mtd, TimeShift::PriorPeriod, TimeShow::Value, TimePartial::FullPeriod);
    let s = PivotSpec { filters: vec![by(&month_year(), &["Nov 2026"])], ..spec(&["Branch"], &[], vec![v], &["Month-Year"]) };
    let b = run(&dd, &data(), model(&dd), &s);
    assert_eq!(at(&b, "BR-01", &names(&b)[1]), Some(100.0), "October's closing: {:?}", b.df);
}
