//! SQL queries that filter on a total (HAVING), sort by one, or group by a calculation. Polars SQL 0.43.1 worked these out
//! on the finished result, so it refused correct queries or kept the wrong rows; `vendor/polars-sql` corrects that, and
//! these tests fail without it (see `vendor/README.md`).

use micro_parquet::models::*;
use micro_parquet::sql_run::run_sql_preview;

/// Units per branch: DHK 1,000 + 900, SYL 500 + 400, CTG 1,600. Rate: 9 and 8, 7 and 6, 5.
fn run(query: &str) -> Result<Vec<Vec<String>>, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("mp_sql_totals_{}_{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&d).unwrap();
    let path = d.join("loans.csv");
    std::fs::write(&path, "Branch,Units,Rate\nDHK,1000,9\nDHK,900,8\nSYL,500,7\nSYL,400,6\nCTG,1600,5\n").unwrap();
    let mut config = IngestionConfig::default();
    for c in ["Units", "Rate"] {
        config.columns.push(ColumnSchemaConfig { name: c.into(), dtype: ColDataType::Float64, ..Default::default() });
    }
    let r = run_sql_preview(&TabSource::SingleFile { path, is_parquet: false, config }, &[], query, None, &d);
    let _ = std::fs::remove_dir_all(&d);
    r.map(|p| p.rows).map_err(|e| e.to_string())
}

/// The first column of the result, in order.
fn first(query: &str) -> Vec<String> {
    run(query).unwrap_or_else(|e| panic!("{query}: {e}")).into_iter().map(|r| r[0].clone()).collect()
}

/// The first column of the result, sorted by name (a query without ORDER BY gives the groups in any order).
fn kept(query: &str) -> Vec<String> {
    let mut v = first(query);
    v.sort();
    v
}

#[test]
fn having_filters_on_the_groups_own_total_whatever_the_column_is_called() {
    for name in ["AS Total", "AS Units", ""] {
        assert_eq!(kept(&format!("SELECT Branch, SUM(Units) {name} FROM self GROUP BY Branch HAVING SUM(Units) > 1500")), ["CTG", "DHK"], "SUM {name}");
        assert_eq!(kept(&format!("SELECT Branch, AVG(Units) {name} FROM self GROUP BY Branch HAVING AVG(Units) > 940")), ["CTG", "DHK"], "AVG {name}");
        assert_eq!(kept(&format!("SELECT Branch, COUNT(Units) {name} FROM self GROUP BY Branch HAVING COUNT(Units) > 1")), ["DHK", "SYL"], "COUNT {name}");
    }
    assert_eq!(kept("SELECT Branch, COUNT(*) AS n FROM self GROUP BY Branch HAVING COUNT(*) > 1"), ["DHK", "SYL"]);
    assert_eq!(kept("SELECT Branch, SUM(Units) AS Total FROM self GROUP BY Branch HAVING Total > 1500"), ["CTG", "DHK"], "by its new name");
    assert_eq!(kept("SELECT Branch, SUM(Units) AS Units FROM self GROUP BY Branch HAVING Units > 1500"), ["CTG", "DHK"], "by the name of the column it adds up");
}

#[test]
fn having_takes_totals_and_groups_that_are_not_shown() {
    assert_eq!(kept("SELECT Branch FROM self GROUP BY Branch HAVING SUM(Units) > 1500 AND MIN(Rate) >= 8"), ["DHK"]);
    assert_eq!(kept("SELECT Branch FROM self GROUP BY Branch HAVING COUNT(DISTINCT Rate) > 1 AND ROUND(AVG(Units), 0) < 900"), ["SYL"]);
    assert_eq!(run("SELECT SUM(Units) AS Total FROM self GROUP BY Branch HAVING Branch = 'DHK'").unwrap(), [["1,900.00"]], "no hidden column is left in the result");
    assert_eq!(kept("SELECT Branch AS b, SUM(Units) AS Total FROM self GROUP BY Branch HAVING b <> 'SYL'"), ["CTG", "DHK"]);
    assert_eq!(kept("SELECT Branch, SUM(Units) AS Total FROM self GROUP BY Branch HAVING Branch IN (SELECT Branch FROM self WHERE Rate > 8)"), ["DHK"]);
}

#[test]
fn order_by_sorts_on_the_groups_own_total() {
    for name in ["AS Total", "AS Units", ""] {
        assert_eq!(first(&format!("SELECT Branch, SUM(Units) {name} FROM self GROUP BY Branch ORDER BY SUM(Units) DESC")), ["DHK", "CTG", "SYL"], "{name}");
    }
    assert_eq!(first("SELECT Branch FROM self GROUP BY Branch HAVING SUM(Units) > 1500 ORDER BY SUM(Units) LIMIT 1"), ["CTG"]);
    assert_eq!(first("SELECT SUM(Units) AS Total FROM self GROUP BY Branch ORDER BY Branch"), ["1,600.00", "1,900.00", "900.00"]);
    assert_eq!(first("SELECT Branch, SUM(Units) AS Total FROM self GROUP BY Branch ORDER BY 2"), ["SYL", "CTG", "DHK"]);
}

#[test]
fn a_calculation_grouped_by_is_worked_out_once() {
    for by in ["Rate - 1", "1"] {
        assert_eq!(first(&format!("SELECT Rate - 1 AS r, SUM(Units) AS Total FROM self GROUP BY {by} ORDER BY r")), ["4.00", "5.00", "6.00", "7.00", "8.00"], "GROUP BY {by}");
    }
    let q = "SELECT SUBSTR(Branch, 2, 2) AS b, SUM(Units) AS Total FROM self GROUP BY SUBSTR(Branch, 2, 2) HAVING SUBSTR(Branch, 2, 2) <> 'YL' ORDER BY b";
    assert_eq!(first(q), ["HK", "TG"]);
    // two calculations on the same column
    let q = "SELECT SUBSTR(Branch, 1, 1) AS a, SUBSTR(Branch, 2, 2) AS b, SUM(Units) AS Total FROM self GROUP BY SUBSTR(Branch, 1, 1), SUBSTR(Branch, 2, 2) ORDER BY a DESC";
    assert_eq!(run(q).unwrap(), [["S", "YL", "900.00"], ["D", "HK", "1,900.00"], ["C", "TG", "1,600.00"]]);
}

#[test]
fn a_query_that_cannot_be_right_is_refused() {
    let refused = |q: &str, why: &str| {
        let e = run(q).expect_err(q);
        assert!(e.contains(why), "{q}: {e}");
    };
    refused("SELECT SUM(Units) AS Total FROM self HAVING SUM(Units) > 99999", "HAVING needs a GROUP BY");
    refused("SELECT Branch, SUM(Units) AS Total FROM self GROUP BY Branch HAVING Rate > 5", "'Rate' in HAVING");
    refused("SELECT Branch FROM self WHERE nosuch = 'x'", "nosuch");
}
