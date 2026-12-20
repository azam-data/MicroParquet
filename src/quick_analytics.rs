//! v6 D3: the numbers of the Quick Analytics drawer (prototype `renderQuickAnalyticsDrawer`): nulls and duplicate rows, the
//! skew and the outliers of one number column, its five biggest contributors, and the Benford first-digit check.
//!
//! The drawer only lays these out; every number here is worked out over the whole result of the tab, never over the rows on screen.
use crate::models::TabState;
use anyhow::{anyhow, Context, Result};
use polars::prelude::*;

/// How many contributors the drawer lists.
pub const TOP_N: usize = 5;

/// The expected share (percent) of each first digit 1..=9 by Benford's law: log10(1 + 1/d).
pub fn benford_expected() -> [f64; 9] {
    let mut out = [0.0; 9];
    for (i, o) in out.iter_mut().enumerate() {
        *o = (1.0 + 1.0 / (i as f64 + 1.0)).log10() * 100.0;
    }
    out
}

/// One of the biggest contributors.
#[derive(Clone, Debug, PartialEq)]
pub struct Contributor {
    pub label: String,
    pub value: f64,
    /// Percent of the column's total.
    pub pct: f64,
}

/// What the drawer shows for one number column of one tab.
#[derive(Clone, Debug, PartialEq)]
pub struct QuickStats {
    pub column: String,
    /// The text column the contributors are grouped by (none: each row is its own contributor).
    pub label_col: Option<String>,
    pub rows: u64,
    /// Empty cells in the whole table (every column).
    pub nulls: u64,
    /// Rows that repeat an earlier row exactly.
    pub dupes: u64,
    /// Skewness of the column (population), none when the values do not vary.
    pub skew: Option<f64>,
    /// Values above the mean plus two standard deviations.
    pub outliers: u64,
    /// Sum of the column.
    pub total: f64,
    pub top: Vec<Contributor>,
    /// Actual share (percent) of each first digit 1..=9 among the non-zero values.
    pub benford: [f64; 9],
    /// How many values the Benford shares are of.
    pub benford_n: u64,
    /// Identifies the pipeline these numbers belong to.
    pub key: u64,
}

impl QuickStats {
    /// Percent of the total the top contributors hold together.
    pub fn top_share(&self) -> f64 {
        self.top.iter().map(|c| c.pct).sum()
    }
}

/// The first significant digit (1..=9) of a non-zero finite number.
pub fn first_digit(v: f64) -> Option<usize> {
    if !v.is_finite() || v == 0.0 {
        return None;
    }
    let s = format!("{:e}", v.abs());
    s.chars().next().and_then(|c| c.to_digit(10)).filter(|d| *d >= 1).map(|d| d as usize)
}

/// Skew (population), mean, standard deviation, outlier count of the values.
pub fn spread(values: &[f64]) -> (Option<f64>, u64) {
    let n = values.len() as f64;
    if values.is_empty() {
        return (None, 0);
    }
    let mean = values.iter().sum::<f64>() / n;
    let std = (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt();
    let outliers = values.iter().filter(|v| **v > mean + 2.0 * std).count() as u64;
    if std == 0.0 || !std.is_finite() {
        return (None, outliers);
    }
    let skew = values.iter().map(|v| ((v - mean) / std).powi(3)).sum::<f64>() / n;
    (Some(skew), outliers)
}

/// The biggest `TOP_N` contributors: values with the same label are added together first.
pub fn top_contributors(values: &[Option<f64>], labels: Option<&[Option<String>]>, total: f64) -> Vec<Contributor> {
    let mut sums: Vec<(String, f64)> = Vec::new();
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (i, v) in values.iter().enumerate() {
        let Some(v) = v.filter(|v| v.is_finite()) else { continue };
        let label = match labels.and_then(|l| l.get(i)).and_then(|l| l.as_deref()).map(str::trim).filter(|s| !s.is_empty()) {
            Some(l) => l.to_string(),
            None if labels.is_some() => "(blank)".to_string(),
            None => format!("Row {}", i + 1),
        };
        match index.get(&label) {
            Some(&k) => sums[k].1 += v,
            None => {
                index.insert(label.clone(), sums.len());
                sums.push((label, v));
            }
        }
    }
    sums.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.0.cmp(&b.0)));
    sums.into_iter()
        .take(TOP_N)
        .map(|(label, value)| Contributor { label, value, pct: if total != 0.0 { value / total * 100.0 } else { 0.0 } })
        .collect()
}

/// The number column and the label column the drawer works on: the number column the owner has selected (else the tab's
/// control column, else the first number column) and the first text column that is not an ID.
pub fn pick_columns(columns: &[(String, DataType)], selected: Option<&str>, control: Option<&str>) -> Result<(String, Option<String>)> {
    let numeric = |n: &str| columns.iter().any(|(c, d)| c == n && d.is_numeric());
    let number = selected
        .filter(|c| numeric(c))
        .or(control.filter(|c| numeric(c)))
        .map(str::to_string)
        .or_else(|| columns.iter().find(|(_, d)| d.is_numeric()).map(|(c, _)| c.clone()))
        .ok_or_else(|| anyhow!("This table has no number column to check. Open a table with amounts or balances."))?;
    let label = columns.iter().find(|(c, d)| (d.is_string() || d.is_categorical()) && !TabState::is_likely_id_column(c)).map(|(c, _)| c.clone());
    Ok((number, label))
}

/// All the drawer's numbers over everything `lf` produces.
pub fn compute_quick_stats(lf: LazyFrame, selected: Option<&str>, control: Option<&str>, key: u64) -> Result<QuickStats> {
    let mut lf = lf;
    let schema = lf.collect_schema().context("Could not read the column types for Quick Analytics")?;
    let columns: Vec<(String, DataType)> = schema.iter().map(|(n, d)| (n.to_string(), d.clone())).collect();
    let (column, label_col) = pick_columns(&columns, selected, control)?;

    let rows = first_u64(&lf.clone().select([len().alias("n")]).collect().context("Could not count the rows")?, "n");
    let nulls: u64 = lf
        .clone()
        .select([all().null_count()])
        .collect()
        .context("Could not count the empty cells")?
        .get_columns()
        .iter()
        .map(|c| c.cast(&DataType::UInt64).ok().and_then(|s| s.u64().ok().and_then(|c| c.get(0))).unwrap_or(0))
        .sum();
    let distinct = first_u64(&lf.clone().unique(None, UniqueKeepStrategy::Any).select([len().alias("n")]).collect().context("Could not look for repeated rows")?, "n");
    let dupes = rows.saturating_sub(distinct);

    let mut picks = vec![col(column.as_str()).cast(DataType::Float64).alias("__v")];
    if let Some(l) = &label_col {
        picks.push(col(l.as_str()).cast(DataType::String).alias("__l"));
    }
    let df = lf.select(picks).collect().context("Could not read the column for Quick Analytics")?;
    let values: Vec<Option<f64>> = df.column("__v")?.f64()?.into_iter().collect();
    let labels: Option<Vec<Option<String>>> = match &label_col {
        Some(_) => Some(df.column("__l")?.str()?.into_iter().map(|v| v.map(str::to_string)).collect()),
        None => None,
    };
    let finite: Vec<f64> = values.iter().flatten().copied().filter(|v| v.is_finite()).collect();
    let total: f64 = finite.iter().sum();
    let (skew, outliers) = spread(&finite);
    let top = top_contributors(&values, labels.as_deref(), total);

    let mut counts = [0u64; 9];
    for v in &finite {
        if let Some(d) = first_digit(*v) {
            counts[d - 1] += 1;
        }
    }
    let benford_n: u64 = counts.iter().sum();
    let mut benford = [0.0; 9];
    if benford_n > 0 {
        for (b, c) in benford.iter_mut().zip(counts) {
            *b = c as f64 / benford_n as f64 * 100.0;
        }
    }
    Ok(QuickStats { column, label_col, rows, nulls, dupes, skew, outliers, total, top, benford, benford_n, key })
}

fn first_u64(df: &DataFrame, name: &str) -> u64 {
    df.column(name).ok().and_then(|s| s.cast(&DataType::UInt64).ok()).and_then(|s| s.u64().ok().and_then(|c| c.get(0))).unwrap_or(0)
}
