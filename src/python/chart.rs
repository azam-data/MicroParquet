//! v6 P3: Python charts. A chart script draws with matplotlib or seaborn and ends with `pivotry.show(fig)`; the runner hands
//! back the picture (at twice the figure's size) and the numbers behind it. When Python cannot be used the caller shows the
//! chart's last saved picture with `UNAVAILABLE_NOTE`; a script that stops is an error, never an old picture.

use super::pack;
use super::runner::{run_in_pack, Picture, RunError, COULD_NOT_START};
use crate::linked_tables::StepTable;
use polars::prelude::*;

/// The note under a Python chart that shows its last saved picture because Python can't run here.
pub const UNAVAILABLE_NOTE: &str = "Python not available, showing the last result";

/// A good chart run.
#[derive(Debug, Clone)]
pub struct ChartRun {
    pub picture: Picture,
    /// The numbers behind the chart: the table given to `show(data=...)`, or the figure's lines and bars as
    /// Series / Category / Value.
    pub numbers: DataFrame,
    pub printed: String,
    pub millis: u128,
    pub reused: bool,
}

/// Why a chart has no new picture.
#[derive(Debug, Clone, PartialEq)]
pub enum ChartError {
    /// Python is missing, broken or blocked: the message says what to ask IT. The chart may show its last picture.
    Unavailable(String),
    /// The script ran and stopped (or drew nothing): the message says where.
    Stopped(RunError),
}

impl ChartError {
    pub fn message(&self) -> &str {
        match self {
            ChartError::Unavailable(m) => m,
            ChartError::Stopped(e) => &e.message,
        }
    }
}

/// Runs a chart script on `df` (the rows the chart reads, after its filters) with the model tables it reads by name.
pub fn run_chart(df: &DataFrame, script: &str, tables: &[StepTable], cancelled: &dyn Fn() -> bool) -> Result<ChartRun, ChartError> {
    if let Some(m) = super::gate::held_back() {
        return Err(ChartError::Unavailable(m.to_string()));
    }
    if let Some(m) = pack::message(&pack::check()) {
        return Err(ChartError::Unavailable(m));
    }
    let plain = |message: String| ChartError::Stopped(RunError { line: None, message, printed: String::new() });
    let others = super::runner::linked(tables).map_err(|e| plain(format!("{e:#}")))?;
    let r = run_in_pack(script, df, &others, true, cancelled).map_err(|e| if e.message.starts_with(COULD_NOT_START) { ChartError::Unavailable(e.message) } else { ChartError::Stopped(e) })?;
    match r.chart {
        Some((picture, numbers)) => Ok(ChartRun { picture, numbers, printed: r.printed, millis: r.millis, reused: r.reused }),
        None => Err(plain("The script ran but drew no chart. End it with pivotry.show(fig).".to_string())),
    }
}

/// True when the script hands back a chart (`pivotry.show(...)` on a line that is not a comment): the editor then runs it as a
/// chart.
pub fn calls_show(script: &str) -> bool {
    script.lines().map(str::trim).filter(|l| !l.starts_with('#')).any(|l| super::runner::HELPER_NAMES.iter().any(|h| l.contains(&format!("{h}.show("))))
}

/// A chart's categories, series and values (`[series][category]`).
pub type Grid = (Vec<String>, Vec<String>, Vec<Vec<Option<f64>>>);

/// The rows a chart's numbers table is cut to (a chart of more points is a table, not a chart).
pub const MAX_NUMBER_ROWS: usize = 10_000;

/// The numbers as a chart's categories, series and values: a Series / Category / Value table (what `show` reads from a figure)
/// is spread by series; any other table takes its first text column as the categories (else the row number) and each
/// number column as a series. Text that is not a number is never made into one.
pub fn numbers_grid(numbers: &DataFrame) -> anyhow::Result<Grid> {
    let df = numbers.head(Some(MAX_NUMBER_ROWS));
    let text = |name: &str| -> anyhow::Result<Vec<String>> {
        let c = df.column(name)?.cast(&DataType::String)?;
        Ok(c.str()?.into_iter().map(|v| v.unwrap_or("").to_string()).collect())
    };
    let nums = |name: &str| -> anyhow::Result<Vec<Option<f64>>> {
        let c = df.column(name)?.cast(&DataType::Float64)?;
        Ok(c.f64()?.into_iter().collect())
    };
    let names: Vec<String> = df.get_column_names().iter().map(|n| n.to_string()).collect();
    if names == ["Series", "Category", "Value"] {
        let (ser, cat, val) = (text("Series")?, text("Category")?, nums("Value")?);
        let mut cats: Vec<String> = Vec::new();
        let mut series: Vec<String> = Vec::new();
        for c in &cat {
            if !cats.contains(c) {
                cats.push(c.clone());
            }
        }
        for s in &ser {
            if !series.contains(s) {
                series.push(s.clone());
            }
        }
        let mut values = vec![vec![None; cats.len()]; series.len()];
        for ((s, c), v) in ser.iter().zip(&cat).zip(&val) {
            if let (Some(si), Some(ci)) = (series.iter().position(|x| x == s), cats.iter().position(|x| x == c)) {
                values[si][ci] = *v;
            }
        }
        return Ok((cats, series, values));
    }
    let is_number = |n: &str| df.column(n).map(|c| c.dtype().is_numeric()).unwrap_or(false);
    let label = names.iter().find(|n| !is_number(n));
    let cats = match label {
        Some(n) => text(n)?,
        None => (1..=df.height()).map(|i| i.to_string()).collect(),
    };
    let mut series = Vec::new();
    let mut values = Vec::new();
    for n in names.iter().filter(|n| is_number(n)) {
        series.push(n.clone());
        values.push(nums(n)?);
    }
    Ok((cats, series, values))
}
