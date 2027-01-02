//! A result that does not exist is blank, never a number: a division by 0, and a SQL total of nothing.

use micro_parquet::engine::apply_steps_to;
use micro_parquet::models::*;
use polars::prelude::*;

fn table() -> LazyFrame {
    df!(
        "Branch" => ["DHK", "DHK", "SYL", "SYL", "CTG"],
        "Interest" => [Some(50.0), Some(0.0), None, None, Some(-4.0)],
        "Balance" => [Some(1000.0), Some(0.0), Some(0.0), Some(500.0), Some(0.0)],
        "Count" => [4i64, 0, 2, 0, 1]
    )
    .expect("table")
    .lazy()
}

fn sql(query: &str) -> DataFrame {
    apply_steps_to(table(), &[TransformStep::SqlQuery { query: query.into(), tables: vec![] }]).and_then(|lf| Ok(lf.collect()?)).unwrap_or_else(|e| panic!("{query}: {e:#}"))
}

fn numbers(d: &DataFrame, c: &str) -> Vec<Option<f64>> {
    d.column(c).expect(c).cast(&DataType::Float64).expect("number").f64().expect("f64").into_iter().collect()
}

#[test]
fn a_math_column_is_blank_where_it_divides_by_zero() {
    let step = TransformStep::MathFormula { new_col: "R".into(), left_col: "Interest".into(), op: MathOp::Div, right_is_col: true, right_val_or_col: "Balance".into() };
    let d = apply_steps_to(table(), &[step]).expect("step").collect().expect("rows");
    assert_eq!(numbers(&d, "R"), [Some(0.05), None, None, None, None]);
}

#[test]
fn sql_division_by_zero_is_blank_in_rows_and_in_groups() {
    assert_eq!(numbers(&sql("SELECT Interest / Balance AS r FROM self"), "r"), [Some(0.05), None, None, None, None]);
    assert_eq!(numbers(&sql("SELECT Balance / 10 AS r, Branch FROM self"), "r")[0], Some(100.0));
    let d = sql("SELECT Branch, SUM(Interest) / SUM(Balance) AS r FROM self GROUP BY Branch ORDER BY Branch");
    assert_eq!(numbers(&d, "r"), [None, Some(0.05), None]);
    // no name given: the column is called as before
    assert_eq!(sql("SELECT Interest / Balance FROM self").get_column_names(), ["Interest"]);
}

#[test]
fn a_sql_total_of_nothing_is_blank() {
    let d = sql("SELECT Branch, SUM(Interest) AS t FROM self GROUP BY Branch ORDER BY Branch");
    assert_eq!(numbers(&d, "t"), [Some(-4.0), Some(50.0), None]);
    assert_eq!(numbers(&sql("SELECT SUM(Interest) AS t FROM self WHERE Branch = 'none'"), "t"), [None]);
    assert_eq!(numbers(&sql("SELECT SUM(Balance) FROM self"), "Balance"), [Some(1500.0)], "a real total, and a real 0, stay");
    assert_eq!(numbers(&sql("SELECT SUM(Balance) AS t FROM self WHERE Branch = 'CTG'"), "t"), [Some(0.0)]);
    assert_eq!(sql("SELECT SUM(Count) AS t FROM self").column("t").expect("t").dtype(), &DataType::Int64, "a whole number stays one");
    // over a window, and in HAVING
    assert_eq!(numbers(&sql("SELECT SUM(Interest) OVER (PARTITION BY Branch) AS t FROM self"), "t"), [Some(50.0), Some(50.0), None, None, Some(-4.0)]);
    assert_eq!(sql("SELECT Branch FROM self GROUP BY Branch HAVING SUM(Interest) >= 0").height(), 1, "a blank total is not 0 or more");
}
