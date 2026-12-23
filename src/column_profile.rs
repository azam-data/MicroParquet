//! v6 T2: what View ▸ Quality and View ▸ Distribution show under each column heading, over the whole table (never only the rows on
//! screen): the values that are blank (null, or text that is empty after trimming, as in `column_stats`) and, when asked for, the
//! distinct values among the rest. The app has no error cells (an unreadable value loads blank and is listed with the load problems).

use anyhow::{Context, Result};
use polars::prelude::*;

/// How many columns are counted in one pass for Distribution (keeps memory low on a small laptop).
const DISTINCT_PER_PASS: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct ColumnProfile {
    pub name: String,
    pub rows: u64,
    pub blanks: u64,
    /// Distinct values that are not blank; `None` when Distribution is off.
    pub distinct: Option<u64>,
}

impl ColumnProfile {
    /// The share of rows that hold a value, 0 to 1 (1 for an empty table).
    pub fn valid_share(&self) -> f32 {
        if self.rows == 0 {
            1.0
        } else {
            (self.rows.saturating_sub(self.blanks)) as f32 / self.rows as f32
        }
    }

    /// The tooltip of the quality line. A part that is there never reads as 0% or 100%.
    pub fn quality_text(&self) -> String {
        let empty = if self.blanks == 0 {
            "0%".to_string()
        } else if self.blanks >= self.rows {
            "100%".to_string()
        } else {
            let pct = self.blanks as f64 * 100.0 / self.rows as f64;
            if pct < 1.0 { "<1%".to_string() } else { format!("{}%", pct.min(99.0).round()) }
        };
        let valid = match empty.as_str() {
            "0%" => "100%".to_string(),
            "100%" => "0%".to_string(),
            "<1%" => ">99%".to_string(),
            e => format!("{}%", 100 - e.trim_end_matches('%').parse::<u32>().unwrap_or(0)),
        };
        format!("{valid} Valid \u{b7} 0% Error \u{b7} {empty} Empty ({} of {} blank)", self.blanks, self.rows)
    }
}

fn blank(name: &str, dtype: &DataType) -> Expr {
    if *dtype == DataType::String {
        col(name).is_null().or(col(name).str().strip_chars(lit(NULL)).eq(lit("")))
    } else {
        col(name).is_null()
    }
}

fn number(df: &DataFrame, at: usize) -> Result<u64> {
    let c = df.get_columns().get(at).context("A column count is missing")?;
    let c = c.cast(&DataType::UInt64)?;
    Ok(c.u64()?.get(0).unwrap_or(0))
}

/// Profiles every column of `lf`. `check` is asked between passes so a cancelled job stops early.
pub fn profile(lf: LazyFrame, distinct: bool, check: &dyn Fn() -> Result<()>) -> Result<Vec<ColumnProfile>> {
    let mut lf = lf;
    let schema = lf.collect_schema().context("Could not read the column types")?;
    let columns: Vec<(String, DataType)> = schema.iter().map(|(n, t)| (n.to_string(), t.clone())).collect();
    let mut exprs = vec![len().cast(DataType::UInt64).alias("__rows")];
    exprs.extend(columns.iter().enumerate().map(|(i, (n, t))| blank(n, t).cast(DataType::UInt64).sum().alias(format!("__b{i}").as_str())));
    let counts = lf.clone().select(exprs).collect().context("Could not count the blank values")?;
    let rows = number(&counts, 0)?;
    let mut out = Vec::with_capacity(columns.len());
    for (i, (name, _)) in columns.iter().enumerate() {
        out.push(ColumnProfile { name: name.clone(), rows, blanks: number(&counts, i + 1)?, distinct: None });
    }
    if distinct {
        for (pass, chunk) in columns.chunks(DISTINCT_PER_PASS).enumerate() {
            check()?;
            let exprs: Vec<Expr> = chunk
                .iter()
                .enumerate()
                .map(|(i, (n, t))| col(n.as_str()).filter(blank(n, t).not()).n_unique().cast(DataType::UInt64).alias(format!("__d{i}").as_str()))
                .collect();
            let df = lf.clone().select(exprs).collect().context("Could not count the distinct values")?;
            for i in 0..chunk.len() {
                let n = number(&df, i)?;
                if let Some(p) = out.get_mut(pass * DISTINCT_PER_PASS + i) {
                    p.distinct = Some(n);
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_whole_table_and_blank_text_is_blank() {
        let n = 10_000;
        let text: Vec<Option<&str>> = (0..n).map(|i| match i % 4 { 0 => Some("a"), 1 => Some("b"), 2 => Some("  "), _ => None }).collect();
        let num: Vec<Option<f64>> = (0..n).map(|i| if i == n - 1 { None } else { Some((i % 7) as f64) }).collect();
        let df = df!("t" => text, "n" => num).unwrap();
        let p = profile(df.lazy(), true, &|| Ok(())).unwrap();
        assert_eq!((p[0].rows, p[0].blanks, p[0].distinct), (10_000, 5_000, Some(2)));
        assert_eq!((p[1].blanks, p[1].distinct), (1, Some(7)));
        assert!(p[1].quality_text().starts_with(">99% Valid \u{b7} 0% Error \u{b7} <1% Empty"));
    }
}
