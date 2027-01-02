//! v6 T1: the Data page's row and column tools, run by the engine. The numbers they make are pinned here.

use micro_parquet::engine::{apply_steps_to, column_orders};
use micro_parquet::models::TransformStep;
use micro_parquet::steps_lang::{read_step, write_step};
use micro_parquet::table_steps::{self as ts, DateOrder, KeepWhich, WindowFunc};
use polars::prelude::*;

fn table() -> DataFrame {
    df!(
        "Account" => ["A1", "A2", "A3", "A4", "A5"],
        "Segment" => [Some("Retail"), None, Some("SME"), Some(""), Some("SME")],
        "Balance" => [100.0, 300.0, 300.0, 50.0, 500.0],
        "Rate" => [9.0, 6.0, 5.5, 12.0, 8.0]
    )
    .expect("table")
}

fn run(df: DataFrame, steps: &[TransformStep]) -> anyhow::Result<DataFrame> {
    Ok(apply_steps_to(df.lazy(), steps)?.collect()?)
}

fn text(df: &DataFrame, c: &str) -> Vec<Option<String>> {
    df.column(c).expect("column").cast(&DataType::String).expect("text").str().expect("str").into_iter().map(|v| v.map(str::to_string)).collect()
}

fn numbers(df: &DataFrame, c: &str) -> Vec<Option<f64>> {
    df.column(c).expect("column").cast(&DataType::Float64).expect("number").f64().expect("f64").into_iter().collect()
}

fn s(v: &[&str]) -> Vec<Option<String>> {
    v.iter().map(|x| Some(x.to_string())).collect()
}

#[test]
fn t1_fill_down_keep_and_remove_rows() {
    let out = run(table(), &[TransformStep::FillDown { column: "Segment".into() }]).expect("fill");
    assert_eq!(text(&out, "Segment"), s(&["Retail", "Retail", "SME", "SME", "SME"]));
    let out = run(table(), &[TransformStep::KeepRows { keep: KeepWhich::Range, first: 2, count: 2 }]).expect("range");
    assert_eq!(text(&out, "Account"), s(&["A2", "A3"]));
    let out = run(table(), &[TransformStep::KeepRows { keep: KeepWhich::Bottom, first: 0, count: 2 }]).expect("bottom");
    assert_eq!(text(&out, "Account"), s(&["A4", "A5"]));
    let blanks = df!("a" => [Some("x"), Some(" "), None, Some("x")], "b" => [Some(1), None, None, Some(1)]).expect("df");
    assert_eq!(run(blanks.clone(), &[TransformStep::RemoveBlankRows {}]).expect("blank").height(), 2);
    assert_eq!(run(blanks, &[TransformStep::RemoveDuplicateRows { columns: vec![] }]).expect("dup").height(), 3);
}

#[test]
fn t1_promote_headers_and_unpivot() {
    let raw = df!("c1" => ["Branch", "Dhaka"], "c2" => ["Branch", "7"], "c3" => [None, Some("x")]).expect("df");
    let out = run(raw, &[TransformStep::PromoteHeaders {}]).expect("promote");
    assert_eq!(out.get_column_names_str(), ["Branch", "Branch_2", "Column 3"]);
    assert_eq!(out.height(), 1);

    let wide = df!("Region" => ["N", "S"], "Jan" => [1, 2], "Feb" => [10.5, 20.5]).expect("df");
    let out = run(wide, &[TransformStep::Unpivot { columns: vec!["Region".into()], others: true }]).expect("unpivot");
    assert_eq!(out.get_column_names_str(), ["Region", "Attribute", "Value"]);
    assert_eq!(text(&out, "Attribute"), s(&["Jan", "Feb", "Jan", "Feb"]));
    // whole and decimal numbers share one decimal column: the total is unchanged
    assert_eq!(numbers(&out, "Value"), [Some(1.0), Some(10.5), Some(2.0), Some(20.5)]);
}

#[test]
fn t1_split_column_stops_rather_than_drop_a_part() {
    let df = df!("Code" => [Some("a-b"), Some("c"), None], "n" => [1, 2, 3]).expect("df");
    let split = |parts| TransformStep::SplitColumn { column: "Code".into(), delimiter: "-".into(), parts };
    let out = run(df.clone(), &[split(2)]).expect("split");
    assert_eq!(out.get_column_names_str(), ["Code.1", "Code.2", "n"]);
    assert_eq!(text(&out, "Code.2"), [Some("b".to_string()), None, None]);
    let longer = df!("Code" => ["a-b-c"]).expect("df");
    let e = format!("{:#}", run(longer, &[split(2)]).expect_err("stops"));
    assert!(e.contains("a-b-c") && e.contains("row 1"), "{e}");
}

#[test]
fn t1_bin_index_duplicate() {
    let bin = TransformStep::BinColumn { column: "Balance".into(), new_col: "Tier".into(), edges: vec![100.0, 300.0] };
    let out = run(table(), &[bin.clone()]).expect("bin");
    assert_eq!(text(&out, "Tier"), s(&["100 \u{2013} 300", "\u{2265} 300", "\u{2265} 300", "< 100", "\u{2265} 300"]));
    assert!(column_orders(&[bin]).contains_key("Tier"), "bins sort lowest first");
    assert!(ts::parse_edges("5, 3").is_err() && ts::parse_edges("a").is_err());
    let out = run(table(), &[TransformStep::IndexColumn { new_col: "Row".into(), start: 10, step: 5 }, TransformStep::DuplicateColumn { column: "Balance".into(), new_col: "Balance_Copy".into() }]).expect("index");
    assert_eq!(numbers(&out, "Row"), [Some(10.0), Some(15.0), Some(20.0), Some(25.0), Some(30.0)]);
    assert_eq!(numbers(&out, "Balance_Copy"), numbers(&out, "Balance"));
    assert!(run(table(), &[TransformStep::DuplicateColumn { column: "Balance".into(), new_col: "Rate".into() }]).is_err());
}

#[test]
fn t1_window_rank_running_total_and_percent() {
    let w = |func, partition: &str| TransformStep::WindowColumn { func, partition: partition.into(), order: "Balance".into(), new_col: "W".into() };
    let out = run(table(), &[w(WindowFunc::Rank, "")]).expect("rank");
    assert_eq!(numbers(&out, "W"), [Some(4.0), Some(2.0), Some(2.0), Some(5.0), Some(1.0)]);
    let out = run(table(), &[w(WindowFunc::RunningTotal, "")]).expect("running");
    assert_eq!(numbers(&out, "W"), [Some(1200.0), Some(800.0), Some(1100.0), Some(1250.0), Some(500.0)]);
    let out = run(table(), &[w(WindowFunc::PercentRank, "Segment")]).expect("percent");
    // SME holds A3 and A5: the larger is half of the way down, the other all of it
    assert_eq!(numbers(&out, "W")[2], Some(100.0));
    assert_eq!(numbers(&out, "W")[4], Some(50.0));
    // a rate is never added up
    let rate = TransformStep::WindowColumn { func: WindowFunc::RunningTotal, partition: String::new(), order: "Rate".into(), new_col: "W".into() };
    assert!(run(table(), &[rate]).is_err());
}

#[test]
fn t1_detect_types_keeps_codes_and_converts_numbers_and_dates() {
    let df = df!("Code" => ["007", "012"], "Amount" => ["1,200.50", "-"], "Open Date" => ["31/01/2026", ""], "Name" => ["x", "y"]).expect("df");
    let steps = ts::detect_types(df.clone().lazy()).expect("detect");
    assert_eq!(steps.len(), 2, "{steps:?}");
    assert!(matches!(&steps[0], TransformStep::ConvertToNumber { columns } if columns == &["Amount"]));
    assert!(matches!(&steps[1], TransformStep::ConvertToDate { columns, order: DateOrder::Dmy } if columns == &["Open Date"]));
    let out = run(df, &steps).expect("run");
    assert_eq!(numbers(&out, "Amount"), [Some(1200.5), Some(0.0)]);
    assert_eq!(out.column("Open Date").expect("d").dtype(), &DataType::Date);
    let bad = df!("d" => ["31/01/2026", "soon"]).expect("df");
    let e = format!("{:#}", run(bad, &[TransformStep::ConvertToDate { columns: vec!["d".into()], order: DateOrder::Dmy }]).expect_err("stops"));
    assert!(e.contains("soon"), "{e}");
}

#[test]
fn t1_steps_read_back_from_the_step_language_and_the_python_names_them() {
    let steps = [
        TransformStep::RemoveBlankRows {},
        TransformStep::RemoveDuplicateRows { columns: vec!["a".into()] },
        TransformStep::KeepRows { keep: KeepWhich::Top, first: 0, count: 5 },
        TransformStep::PromoteHeaders {},
        TransformStep::Unpivot { columns: vec!["a".into()], others: false },
        TransformStep::FillDown { column: "a".into() },
        TransformStep::ConvertToDate { columns: vec!["a".into()], order: DateOrder::Mdy },
        TransformStep::SplitColumn { column: "a".into(), delimiter: ",".into(), parts: 3 },
        TransformStep::BinColumn { column: "a".into(), new_col: "b".into(), edges: vec![1.5, 2.0] },
        TransformStep::IndexColumn { new_col: "i".into(), start: 1, step: 1 },
        TransformStep::DuplicateColumn { column: "a".into(), new_col: "b".into() },
        TransformStep::WindowColumn { func: WindowFunc::Rank, partition: String::new(), order: "a".into(), new_col: "r".into() },
    ];
    for step in &steps {
        let line = write_step(step);
        let back = read_step(&line).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(serde_json::to_value(&back).expect("json"), serde_json::to_value(step).expect("json"), "{line}");
        assert!(ts::python(step).starts_with(['l', '_']), "{step:?}");
    }
}

/// Edges closer than a hundredth are told apart; the usual labels are as they were.
#[test]
fn bins_with_small_edges_keep_their_own_names() {
    use micro_parquet::table_steps::bin_labels;
    assert_eq!(bin_labels(&[0.001, 0.002]), ["< 0.001", "0.001 \u{2013} 0.002", "\u{2265} 0.002"]);
    assert_eq!(bin_labels(&[6.5, 9.0, 1_000_000.0]), ["< 6.50", "6.50 \u{2013} 9", "9 \u{2013} 1,000,000", "\u{2265} 1,000,000"]);
}
