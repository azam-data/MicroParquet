//! v6 D3: the numbers of the Quick Analytics drawer, worked out by hand on a six-row table.

use micro_parquet::column_stats::compute_column_stats;
use micro_parquet::quick_analytics::{benford_expected, compute_quick_stats, first_digit, pick_columns, spread, top_contributors};
use polars::prelude::*;

fn frame() -> DataFrame {
    DataFrame::new(vec![
        Series::new("Account_ID".into(), &["A1", "A2", "A3", "A4", "A5", "A1"]).into(),
        Series::new("Counterparty".into(), &["Apex", "Bengal", "Apex", "Capital", "Delta", "Apex"]).into(),
        Series::new("Balance".into(), &[100.0f64, 200.0, 300.0, 400.0, 1000.0, 100.0]).into(),
        Series::new("Note".into(), &[None, Some("x"), None, Some("y"), Some("z"), Some("w")]).into(),
    ])
    .unwrap()
}

#[test]
fn d3_nulls_dupes_skew_outliers_and_total_are_of_the_whole_table() {
    let s = compute_quick_stats(frame().lazy(), None, None, 9).unwrap();
    assert_eq!((s.column.as_str(), s.label_col.as_deref()), ("Balance", Some("Counterparty")), "the first number column and the first text column that is not an ID");
    assert_eq!(s.rows, 6);
    assert_eq!(s.nulls, 2, "two empty cells in Note");
    assert_eq!(s.dupes, 0, "Note differs, so no row repeats");
    assert_eq!(s.total, 2100.0);
    assert_eq!(s.outliers, 1, "only 1,000 is above 350 + 2 x 309.6");
    let std3 = (575_000.0f64 / 6.0).powf(1.5);
    assert!((s.skew.unwrap() - 40_000_000.0 / std3).abs() < 1e-9, "population skew");
    assert_eq!(s.key, 9);
}

#[test]
fn d3_a_repeated_row_is_a_dupe() {
    let mut df = frame();
    df = df.drop("Note").unwrap();
    let s = compute_quick_stats(df.lazy(), Some("Balance"), None, 1).unwrap();
    assert_eq!(s.dupes, 1, "(A1, Apex, 100) is there twice");
    assert_eq!(s.nulls, 0);
}

#[test]
fn d3_contributors_are_added_up_per_label_and_ranked() {
    let s = compute_quick_stats(frame().lazy(), Some("Balance"), None, 1).unwrap();
    let names: Vec<(&str, f64)> = s.top.iter().map(|c| (c.label.as_str(), c.value)).collect();
    assert_eq!(names, vec![("Delta", 1000.0), ("Apex", 500.0), ("Capital", 400.0), ("Bengal", 200.0)]);
    assert!((s.top[0].pct - 1000.0 / 2100.0 * 100.0).abs() < 1e-9);
    assert!((s.top_share() - 100.0).abs() < 1e-9, "four labels hold everything");
}

#[test]
fn d3_without_a_label_column_each_row_is_a_contributor_and_blank_labels_are_named() {
    let top = top_contributors(&[Some(5.0), Some(9.0), None], None, 14.0);
    assert_eq!(top[0].label, "Row 2");
    assert_eq!(top.len(), 2, "a missing value is not a contributor");
    let labels = vec![Some("  ".to_string()), Some("Apex".to_string())];
    let top = top_contributors(&[Some(1.0), Some(2.0)], Some(&labels), 3.0);
    assert!(top.iter().any(|c| c.label == "(blank)"), "a blank name is said, not hidden");
}

#[test]
fn d3_benford_counts_the_first_significant_digit_of_the_non_zero_values() {
    let s = compute_quick_stats(frame().lazy(), Some("Balance"), None, 1).unwrap();
    assert_eq!(s.benford_n, 6);
    assert!((s.benford[0] - 50.0).abs() < 1e-9, "100, 1000 and 100 start with 1");
    assert!((s.benford[1] - 100.0 / 6.0).abs() < 1e-9);
    assert_eq!(s.benford[4], 0.0);
    assert_eq!(first_digit(0.0042), Some(4), "a rate below 1 still has a first digit");
    assert_eq!(first_digit(-9_876.0), Some(9));
    assert_eq!(first_digit(0.0), None);
    let e = benford_expected();
    assert!((e[0] - 30.103).abs() < 1e-3 && (e[8] - 4.576).abs() < 1e-3);
    assert!((e.iter().sum::<f64>() - 100.0).abs() < 1e-9);
}

#[test]
fn d3_values_that_do_not_vary_have_no_skew_and_no_outliers() {
    assert_eq!(spread(&[5.0, 5.0, 5.0]), (None, 0));
    assert_eq!(spread(&[]), (None, 0));
}

#[test]
fn d3_the_selected_number_column_wins_then_the_control_column_and_a_table_without_numbers_says_so() {
    let cols = vec![("Name".to_string(), DataType::String), ("A".to_string(), DataType::Float64), ("B".to_string(), DataType::Int64)];
    assert_eq!(pick_columns(&cols, Some("B"), Some("A")).unwrap().0, "B");
    assert_eq!(pick_columns(&cols, Some("Name"), Some("B")).unwrap().0, "B", "a text column cannot be the number column");
    assert_eq!(pick_columns(&cols, None, None).unwrap().0, "A");
    let only_text = vec![("Name".to_string(), DataType::String)];
    let e = pick_columns(&only_text, None, None).unwrap_err().to_string();
    assert!(e.contains("no number column"), "{e}");
}

#[test]
fn d3_the_column_statistics_now_say_how_many_values_are_distinct_for_every_kind() {
    let s = compute_column_stats(frame().lazy(), "Counterparty", 1).unwrap();
    assert_eq!(s.distinct, Some(4));
    let s = compute_column_stats(frame().lazy(), "Balance", 1).unwrap();
    assert_eq!(s.distinct, Some(5));
}
