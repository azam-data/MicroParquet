//! The made-up tables of the gallery: what a design is shown with when the user's own table does not have its columns.

use polars::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const TABLES: &str = include_str!("../../assets/designs/samples.json");

#[derive(Deserialize)]
struct Table {
    note: String,
    cols: Vec<String>,
    dates: Vec<String>,
    /// Amounts, written in the unit the page shows.
    money: Vec<String>,
    rows: Vec<Vec<Value>>,
}

fn tables() -> &'static BTreeMap<String, Table> {
    static READ: OnceLock<BTreeMap<String, Table>> = OnceLock::new();
    READ.get_or_init(|| serde_json::from_str(TABLES).unwrap_or_default())
}

pub fn names() -> impl Iterator<Item = &'static str> {
    tables().keys().map(String::as_str)
}

/// What one row of the sample is.
pub fn note(name: &str) -> &'static str {
    tables().get(name).map(|t| t.note.as_str()).unwrap_or_default()
}

pub fn table(name: &str) -> Result<DataFrame, String> {
    let odd = |e: PolarsError| format!("The sample table '{name}' could not be read: {e}");
    let t = tables().get(name).ok_or_else(|| format!("There is no sample table '{name}'."))?;
    let unit = if crate::edition::HAS_BANKING { 1e7 } else { 1e6 };
    let columns: Vec<Series> = t
        .cols
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let cell = |r: &Vec<Value>| r.get(i).cloned().unwrap_or(Value::Null);
            if t.rows.iter().any(|r| cell(r).is_number()) {
                let k = if t.money.contains(c) { unit } else { 1.0 };
                Series::new(c.as_str().into(), t.rows.iter().map(|r| cell(r).as_f64().map(|v| v * k)).collect::<Vec<Option<f64>>>())
            } else {
                Series::new(c.as_str().into(), t.rows.iter().map(|r| cell(r).as_str().map(str::to_string)).collect::<Vec<Option<String>>>())
            }
        })
        .collect();
    let df = DataFrame::new(columns).map_err(odd)?;
    let dates: Vec<Expr> = t.dates.iter().map(|d| col(d.as_str()).str().to_date(StrptimeOptions::default())).collect();
    df.lazy().with_columns(dates).collect().map_err(odd)
}
