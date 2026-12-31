//! A table whose rows are totals of other rows, as a protected viewer file holds them (`viewer_file`).
//!
//! Such a table has the column [`ROWS`]: how many rows of the author's table each line stands for. Sums, weighted rates, the lowest and
//! the highest come out right on it as they are; anything that counts rows asks this module, so that a count is of the author's rows.
//! On every other table the answers here are the plain ones, and nothing changes.

use polars::prelude::*;

/// How many rows a line stands for.
pub const ROWS: &str = "__mp_rows";

pub fn is_merged(schema: &Schema) -> bool {
    schema.get(ROWS).is_some()
}

/// [`is_merged`] for a query whose columns are not known yet (`false` when they can't be read: the caller's own read says why).
pub fn of(lf: &LazyFrame) -> bool {
    lf.clone().collect_schema().is_ok_and(|s| is_merged(&s))
}

/// The column to take along in a `select`, when there is one.
pub fn carried(merged: bool) -> Vec<Expr> {
    if merged { vec![col(ROWS)] } else { Vec::new() }
}

/// The number of rows of a group.
pub fn count(merged: bool) -> Expr {
    if merged { col(ROWS).sum().cast(DataType::UInt32) } else { len() }
}

/// The number of rows where `test` holds.
pub fn count_where(merged: bool, test: Expr) -> Expr {
    let one = test.cast(DataType::Int64);
    if merged { (one * col(ROWS)).sum() } else { one.sum() }
}

/// The average of a number column over its rows with a number. A line of a merged table holds the sum of its rows, all of them with a
/// number or all without one.
pub fn mean(merged: bool, value: Expr) -> Expr {
    if !merged {
        return value.mean();
    }
    let n = count_where(true, value.clone().is_not_null()).cast(DataType::Float64);
    when(n.clone().gt(lit(0.0))).then(value.sum() / n).otherwise(lit(NULL).cast(DataType::Float64))
}

/// The number of rows of a table in memory.
pub fn height(df: &DataFrame) -> usize {
    match df.column(ROWS).ok().and_then(|c| c.cast(&DataType::Int64).ok()).and_then(|c| c.i64().ok().map(|v| v.sum())) {
        Some(n) => n.unwrap_or(0).max(0) as usize,
        None => df.height(),
    }
}
