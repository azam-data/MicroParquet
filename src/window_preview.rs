//! What a window's step would make, before it is added: the first rows of the result, which columns are new and how many rows the
//! table has before and after. Every figure comes from the engine, run on the worker, never from the rows on screen.

use crate::engine::{apply_steps_to, compile_tab_lazy};
use crate::jobs::JobCtx;
use crate::models::{format_with_commas, TabSource, TransformStep};
use crate::split_tables::{findings, heads, SplitSpec};
use anyhow::Result;
use polars::prelude::*;
use std::path::PathBuf;

/// The rows a window shows.
pub const PREVIEW_ROWS: IdxSize = 6;

/// What the window would make.
pub enum Outcome {
    /// A step at the end of the table's own steps.
    Step(TransformStep),
    /// A table of its own (a merge, a comparison of two files).
    Table(Box<TabSource>),
    /// A table on its own (a tool's result): none of its columns is marked as new.
    Result(Box<TabSource>),
    /// A master table of a split (`split_tables`): the full table, its steps, the split and the master's place in it.
    Master(Box<(TabSource, Vec<TransformStep>, SplitSpec, usize)>),
    /// One file for each value of a column: the values, largest first, with their rows (`exporters::split_and_export_by_column`).
    Files { column: String },
}

/// The name of a split's row count.
const FILE_ROWS: &str = "Rows in the file";

pub struct PreviewRequest {
    /// Which request this is: a result for an older one is dropped.
    pub token: u64,
    pub source: TabSource,
    pub steps: Vec<TransformStep>,
    pub outcome: Outcome,
    pub temp_dir: PathBuf,
}

/// The result: a table's first rows and its size.
#[derive(Clone, Debug)]
pub struct Shown {
    pub rows: DataFrame,
    /// The columns the table did not have before, in the result's order.
    pub new_columns: Vec<String>,
    pub rows_before: usize,
    pub rows_after: usize,
    /// What a person should look at before pressing the button.
    pub notes: Vec<String>,
}

pub struct PreviewResult {
    pub token: u64,
    pub shown: std::result::Result<Shown, String>,
}

fn count(lf: LazyFrame) -> Result<usize> {
    let df = lf.select([len().alias("n")]).collect()?;
    Ok(df.column("n")?.get(0)?.try_extract::<u64>()? as usize)
}

/// The rows a cleaning step touches come first: a preview of rows it leaves alone would show nothing.
fn touched_first(lf: LazyFrame, step: &TransformStep) -> Result<LazyFrame> {
    let TransformStep::CleanLineBreaks { columns, trim_all } = step else {
        return Ok(lf);
    };
    let schema = lf.clone().collect_schema()?;
    let texts: Vec<String> = schema.iter().filter(|(n, t)| **t == DataType::String && (columns.is_empty() || columns.iter().any(|c| c == n.as_str()))).map(|(n, _)| n.to_string()).collect();
    let pattern = if *trim_all { r"[\r\n]|^\s|\s$" } else { r"[\r\n]" };
    let hit = texts.iter().map(|c| col(c.as_str()).str().contains(lit(pattern), true).fill_null(lit(false))).reduce(|a, b| a.or(b));
    Ok(match hit {
        Some(h) => lf.filter(h),
        None => lf.limit(0),
    })
}

/// The files a split writes. Empty values and spaces are one file, as in the export itself.
fn files_of(lf: LazyFrame, column: &str) -> LazyFrame {
    let key = col(column).cast(DataType::String);
    let blank = key.clone().is_null().or(key.clone().str().strip_chars(lit(NULL)).eq(lit("")));
    lf.group_by_stable([when(blank).then(lit(NULL).cast(DataType::String)).otherwise(key).alias(column)])
        .agg([len().alias(FILE_ROWS)])
        .sort([FILE_ROWS], SortMultipleOptions::default().with_order_descending(true).with_maintain_order(true))
}

/// A master: its first rows, or the lines of its split check when there is something to look at.
fn master(base: &TabSource, steps: &[TransformStep], spec: &SplitSpec, at: usize, temp_dir: &std::path::Path) -> Result<Shown> {
    let f = findings(base, steps, spec, at, temp_dir, PREVIEW_ROWS)?;
    let n = |v: usize| format_with_commas(v as f64, 0);
    let ids = |v: usize, one: &str, many: &str| if v == 1 { format!("1 ID {one}") } else { format!("{} IDs {many}", n(v)) };
    let mut notes = Vec::new();
    if f.ids_with_two_values > 0 {
        notes.push(format!("{} different values. The value on most rows is used. The others are listed below and in the Split check table.", ids(f.ids_with_two_values, "has", "have")));
    }
    if f.blank_id_rows > 0 {
        notes.push(format!("{} with a blank ID: {} in the main table, but without the details that move to this master.", if f.blank_id_rows == 1 { "1 row".to_string() } else { format!("{} rows", n(f.blank_id_rows)) }, if f.blank_id_rows == 1 { "it stays" } else { "they stay" }));
    }
    if f.look_alike_ids > 0 {
        notes.push(format!("{} another one, such as 007 and 7. They are kept as separate IDs.", ids(f.look_alike_ids, "looks like", "look like")));
    }
    if f.ids * 2 > f.rows {
        notes.push("More than half of the rows have an ID of their own, so this master table saves little.".to_string());
    }
    let rows = if f.check.height() > 0 { f.check.drop(heads::MASTER)? } else { f.table };
    Ok(Shown { rows, new_columns: Vec::new(), rows_before: f.rows, rows_after: f.ids, notes })
}

/// Works the preview out. A step the engine refuses is said in its own words.
pub fn compute(req: PreviewRequest, ctx: &JobCtx) -> Result<PreviewResult> {
    ctx.check()?;
    let token = req.token;
    let work = || -> Result<Shown> {
        if let Outcome::Master(m) = &req.outcome {
            return master(&m.0, &m.1, &m.2, m.3, &req.temp_dir);
        }
        let before = compile_tab_lazy(&req.source, &req.steps, &req.temp_dir)?;
        let mut old = before.clone();
        let old = old.collect_schema()?;
        let (after, sample) = match &req.outcome {
            Outcome::Step(step) => {
                let one = std::slice::from_ref(step);
                (apply_steps_to(before.clone(), one)?, apply_steps_to(touched_first(before.clone(), step)?, one)?)
            }
            Outcome::Table(source) | Outcome::Result(source) => {
                let lf = compile_tab_lazy(source, &[], &req.temp_dir)?;
                (lf.clone(), lf)
            }
            Outcome::Master(_) => return Ok(Shown { rows: DataFrame::empty(), new_columns: Vec::new(), rows_before: 0, rows_after: 0, notes: Vec::new() }),
            Outcome::Files { column } => {
                let lf = files_of(before.clone(), column);
                (lf.clone(), lf)
            }
        };
        let rows = sample.limit(PREVIEW_ROWS).collect()?;
        ctx.check()?;
        let rows_before = count(before)?;
        ctx.check()?;
        let rows_after = count(after)?;
        let alone = matches!(req.outcome, Outcome::Result(_) | Outcome::Files { .. });
        let new_columns = rows.get_column_names().iter().filter(|n| !alone && old.get(n).is_none()).map(|n| n.to_string()).collect();
        Ok(Shown { rows, new_columns, rows_before, rows_after, notes: Vec::new() })
    };
    let shown = work();
    ctx.check()?;
    Ok(PreviewResult { token, shown: shown.map_err(|e| format!("{e:#}")) })
}
