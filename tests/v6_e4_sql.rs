//! v6 E4: the SQL editor's engine: a query runs on the table made by the tab's steps (Polars SQL, the table is `self`),
//! the first rows come back as text with the count of all rows, and a query that cannot run says why.

use micro_parquet::models::*;
use micro_parquet::sql_run::{run_sql_preview, PREVIEW_ROWS};
use std::path::PathBuf;

fn csv_tab(name: &str, rows: usize) -> (TabSource, PathBuf) {
    let d = std::env::temp_dir().join(format!("mp_e4_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("loans.csv");
    let mut text = String::from("Branch,Balance\n");
    for i in 0..rows {
        text.push_str(&format!("{},{}\n", ["DHK", "SYL", "CTG"][i % 3], 1000 + i));
    }
    std::fs::write(&p, text).unwrap();
    let mut cfg = IngestionConfig::default();
    cfg.columns.push(ColumnSchemaConfig { name: "Balance".into(), dtype: ColDataType::Float64, ..Default::default() });
    (TabSource::SingleFile { path: p, is_parquet: false, config: cfg }, d)
}

#[test]
fn the_first_rows_come_back_with_the_count_of_all() {
    let (src, d) = csv_tab("count", 450);
    let all = run_sql_preview(&src, &[], "SELECT * FROM self", None, &d).unwrap();
    assert_eq!((all.total_rows, all.rows.len()), (450, PREVIEW_ROWS), "the pane shows the first {PREVIEW_ROWS}, the count is of all");
    let small = run_sql_preview(&src, &[], "SELECT Branch, COUNT(*) AS Accounts, SUM(Balance) AS Total FROM self GROUP BY Branch ORDER BY Branch", None, &d).unwrap();
    assert_eq!(small.columns, ["Branch", "Accounts", "Total"]);
    assert_eq!(small.rows.len(), 3);
    assert_eq!(small.rows[0][0], "CTG");
    assert_eq!(small.rows[0][1], "150");
    // the 150 balances of CTG are 1002, 1005, ... 1449: the total is shown with a comma
    assert_eq!(small.rows[0][2], "183,825.00");
}

#[test]
fn the_query_runs_on_the_tabs_steps_not_on_the_file() {
    let (src, d) = csv_tab("steps", 6);
    let steps = vec![TransformStep::FilterRows { column: "Branch".into(), operator: FilterOp::Eq, value: "DHK".into(), keep_matching: true }];
    let r = run_sql_preview(&src, &steps, "SELECT COUNT(*) AS n FROM self", None, &d).unwrap();
    assert_eq!(r.rows, vec![vec!["2".to_string()]], "only the rows the steps keep are seen");
}

#[test]
fn a_query_that_cannot_run_says_why_in_one_line() {
    let (src, d) = csv_tab("bad", 3);
    let e = run_sql_preview(&src, &[], "SELECT nosuchcolumn FROM self", None, &d).unwrap_err().to_string();
    assert!(e.contains("nosuchcolumn") && !e.contains('\n'), "{e}");
    let e = run_sql_preview(&src, &[], "SELEKT 1", None, &d).unwrap_err().to_string();
    assert!(!e.is_empty(), "a mistake in the SQL is an error, never an empty result");
    let e = run_sql_preview(&src, &[], "  \n ", None, &d).unwrap_err().to_string();
    assert!(e.contains("Type a query first"), "{e}");
    let e = run_sql_preview(&src, &[], "SELECT * FROM other_table", None, &d).unwrap_err().to_string();
    assert!(e.contains("other_table") || e.contains("self"), "{e}");
}
