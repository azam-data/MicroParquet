//! v6 F3: the one number formatter and the six units (Plain, K, L, M, Cr, B).

use micro_parquet::charts::data::ChartData;
use micro_parquet::charts::labels::LabelPlan;
use micro_parquet::charts::layout::LayoutOpts;
use micro_parquet::charts::spec::{ChartScale, LabelUnit};
use micro_parquet::dashboard::ItemUnit;
use micro_parquet::kpi::KpiUnit;
use micro_parquet::models::{MetricFormatType, NumberDisplayFormat, PivotScale};
use micro_parquet::numfmt::{distinct_tick_decimals, format, label_decimals, Unit, NO_NUMBER};

#[test]
fn f3_six_units_with_their_divisors_and_suffixes() {
    let got: Vec<(f64, &str)> = Unit::ALL.iter().map(|u| (u.divisor(), u.suffix())).collect();
    assert_eq!(got, vec![(1.0, ""), (1e3, "K"), (1e5, "L"), (1e6, "M"), (1e7, "Cr"), (1e9, "B")]);
}

#[test]
fn f3_format_writes_the_unit_and_never_a_silent_zero() {
    assert_eq!(format(25_000_000.0, Unit::M, 2), "25.00 M");
    assert_eq!(format(2_500_000_000.0, Unit::B, 2), "2.50 B");
    assert_eq!(format(1_234_567.0, Unit::Plain, 0), "1,234,567");
    assert_eq!(format(-25_000_000.0, Unit::Cr, 1), "-2.5 Cr");
    assert_eq!(format(f64::NAN, Unit::M, 2), NO_NUMBER);
    assert_eq!(format(f64::INFINITY, Unit::Plain, 2), NO_NUMBER);
}

#[test]
fn f3_every_unit_list_has_billion() {
    assert_eq!(NumberDisplayFormat::BdtBillion.scale().map(|s| s.suffix), Some("B"));
    assert!(NumberDisplayFormat::all().contains(&NumberDisplayFormat::BdtBillion));
    assert_eq!(MetricFormatType::BdtBillion.scale().map(|s| s.divisor), Some(1e9));
    assert!(MetricFormatType::all().contains(&MetricFormatType::BdtBillion));
    assert_eq!(PivotScale::Billion.format_type(), Some(MetricFormatType::BdtBillion));
    assert!(PivotScale::all().contains(&PivotScale::Billion));
    assert_eq!(ChartScale::Billion.fixed().and_then(|s| s.map(|m| m.suffix)), Some("B"));
    assert!(ChartScale::all().contains(&ChartScale::Billion));
    assert_eq!(LabelUnit::Billion.divisor(), Some(1e9));
    assert!(LabelUnit::all().contains(&LabelUnit::Billion));
    assert_eq!(ItemUnit::Billion.divisor(), 1e9);
    assert!(ItemUnit::ALL.contains(&ItemUnit::Billion));
    assert_eq!(KpiUnit::Billion.divisor(), 1e9);
    assert_eq!(KpiUnit::Thousand.divisor(), 1e3);
    assert!(KpiUnit::ALL.contains(&KpiUnit::Billion) && KpiUnit::ALL.contains(&KpiUnit::Thousand));
}

#[test]
fn f3_money_scale_shows_a_dash_for_a_missing_number() {
    let s = NumberDisplayFormat::BdtCrore.scale().expect("crore");
    assert_eq!(s.format(f64::NAN, 2), NO_NUMBER);
    assert_eq!(s.format(25_000_000.0, 2), "2.50 Cr");
}

#[test]
fn f3_axis_ticks_never_repeat() {
    // "1B, 1B, 0B" in whole numbers: the decimals rise until the labels differ
    let ticks = [0.0, 0.4, 0.8, 1.2];
    assert_eq!(distinct_tick_decimals(&ticks, 0), 1);
    // already distinct: unchanged
    assert_eq!(distinct_tick_decimals(&[0.0, 5.0, 10.0], 0), 0);
    assert_eq!(distinct_tick_decimals(&[0.0, 0.25, 0.5], 2), 2);
}

#[test]
fn f3_bar_values_keep_two_significant_figures() {
    // 120.3 M shown in billions is 0.1203 B: two figures need two decimals (0.12), not one (0.1)
    assert_eq!(label_decimals([0.1203, 2.5], 1), 2);
    assert_eq!(label_decimals([0.0123, 2.5], 1), 3);
    // big numbers keep the base
    assert_eq!(label_decimals([120.3, 900.0], 2), 2);
    assert_eq!(label_decimals([120.3, 900.0], 1), 1);
    // zeros and missing numbers do not count; nothing to measure keeps the base
    assert_eq!(label_decimals([0.0, f64::NAN], 2), 2);
    assert_eq!(label_decimals(Vec::<f64>::new(), 2), 2);
}

#[test]
fn f3_chart_labels_use_the_two_figure_rule_unless_set_by_hand() {
    let mut data = ChartData::default();
    data.values = vec![vec![Some(120_300_000.0), Some(2_500_000_000.0)]];
    let opts = LayoutOpts { divisor: 1e9, decimals: 1, ..LayoutOpts::default() };
    let plan = LabelPlan::for_data(&data, &opts);
    assert_eq!(plan.text(120_300_000.0, micro_parquet::charts::axis::ValueKind::Amount, false), "0.12B", "v6 V2: the unit after the value");
    // decimals set by hand are kept
    let mut by_hand = data.clone();
    by_hand.spec.labels.decimals = Some(1);
    let plan = LabelPlan::for_data(&by_hand, &opts);
    assert_eq!(plan.text(120_300_000.0, micro_parquet::charts::axis::ValueKind::Amount, false), "0.1B");
}
