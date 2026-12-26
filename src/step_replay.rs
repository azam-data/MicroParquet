//! v6 E2: checking a step log against the tables it names, and replaying a table's steps on another file.
//!
//! Both stop at the first step that cannot run and name it (its place, its line in the text and its command), so a recipe
//! never half-runs. The control total (rows and the control column's sum) is worked out by the engine, before and after
//! the steps, so the person can see the steps kept the money they expect.

use crate::engine::{auto_detect_smart_schema, compile_tab_lazy, compute_control_totals_for, validate_steps};
use crate::models::{IngestionConfig, TabSource, TransformStep};
use crate::steps_lang::log::Section;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// The first step that cannot run.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    /// Its place among the table's steps, from 1.
    pub step: usize,
    /// Its line in the text (0 when the steps did not come from a text).
    pub line: usize,
    /// Its command (`Table.Filter`).
    pub command: String,
    /// Why, in words that name the column.
    pub reason: String,
}

impl Stop {
    /// "Stopped at step 3 (line 14, Table.Filter): Column 'X' does not exist at this step."
    pub fn text(&self) -> String {
        let at = if self.line > 0 { format!("line {}, ", self.line) } else { String::new() };
        format!("Stopped at step {} ({at}{}): {}", self.step, self.command, self.reason)
    }
}

/// Rows and the control column's sum.
#[derive(Clone, Debug, PartialEq)]
pub struct Totals {
    pub rows: usize,
    pub sum: Option<f64>,
}

/// One table's check.
#[derive(Clone, Debug, PartialEq)]
pub struct TableCheck {
    pub name: String,
    pub steps: usize,
    pub stop: Option<Stop>,
    pub control: Option<String>,
    /// The file before the steps, and the table after them (only when every step runs).
    pub before: Option<Totals>,
    pub after: Option<Totals>,
}

/// What the step log editor's job found.
#[derive(Clone, Debug)]
pub enum StepLogDone {
    /// Check: one result per table.
    Check(Vec<TableCheck>),
    /// Replay of table `table`'s steps on the file at `path`: the new file's source, or the first step that cannot run.
    Replay { table: String, path: PathBuf, steps: Vec<TransformStep>, result: std::result::Result<TabSource, Stop> },
    /// E4: a SQL query run on the open table: its first rows, or why it cannot run.
    Sql(std::result::Result<crate::sql_run::SqlPreview, String>),
    /// v6 P2: a Python script run on table `tab_id`: its result, or why it stopped. `save` says what a good run is kept as.
    Python { tab_id: u64, script: String, save: PySave, result: std::result::Result<crate::python::runner::PythonPreview, crate::python::RunError> },
}

/// What the Python editor keeps a good run as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PySave {
    /// Run Script: nothing is kept.
    No,
    /// Save as Step: the next step of the table.
    Step,
    /// v6 P3, Save as Chart: a new Python chart (a visual) of the table.
    NewChart,
    /// v6 P3, Save Chart: the script of the Python chart (visual) with this tab id.
    Chart(u64),
    /// A notebook cell's table, sent on: a new table made with the script as its last step.
    NewTable(SendTo),
}

/// Where a notebook cell's table goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendTo {
    Table,
    /// The new table, and a new pivot of it.
    Pivot,
    /// The new table, and a new chart of it.
    Chart,
}

/// The command a step is written with.
pub fn command_of(step: &TransformStep) -> String {
    let w = crate::steps_lang::write_step(step);
    w.split('(').next().unwrap_or_default().to_string()
}

/// The first step of `steps` that cannot run on `source`, if any. `lines` are the steps' lines in the text (may be empty).
pub fn first_stop(source: &TabSource, steps: &[TransformStep], lines: &[usize], temp_dir: &Path) -> Result<Option<Stop>> {
    let issues = validate_steps(source, steps, temp_dir)?;
    Ok(issues.into_iter().next().map(|i| Stop {
        step: i.index + 1,
        line: lines.get(i.index).copied().unwrap_or(0),
        command: steps.get(i.index).map(command_of).unwrap_or_default(),
        reason: i.reason,
    }))
}

fn totals(source: &TabSource, steps: &[TransformStep], control: Option<&str>, temp_dir: &Path) -> Result<Totals> {
    let mut lf = compile_tab_lazy(source, steps, temp_dir)?;
    let schema = lf.collect_schema().map_err(anyhow::Error::from)?;
    // a control column the steps removed has no sum: the rows are still counted
    let control = control.filter(|c| schema.get(c).is_some_and(|d| d.is_numeric()));
    let (rows, sum) = compute_control_totals_for(lf, control, steps)?;
    Ok(Totals { rows, sum })
}

/// Checks one table's section against the table's source: the first step that cannot run, or the totals before and after.
pub fn check_table(source: &TabSource, control: Option<&str>, section: &Section, temp_dir: &Path) -> Result<TableCheck> {
    let steps = &section.recipe.steps;
    let stop = first_stop(source, steps, &section.step_lines, temp_dir)?;
    let (before, after) = if stop.is_none() {
        (Some(totals(source, &[], control, temp_dir)?), Some(totals(source, steps, control, temp_dir)?))
    } else {
        (None, None)
    };
    Ok(TableCheck { name: section.recipe.name.clone(), steps: steps.len(), stop, control: control.map(str::to_string), before, after })
}

/// The source of another file to replay a table's steps on. A CSV is read with the table's own settings when the table
/// is a CSV too (next month's file has the same columns), else its types are found the way opening a file finds them.
pub fn replay_source(path: &Path, like: Option<&TabSource>) -> Result<TabSource> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    let is_parquet = ext == "parquet";
    if !is_parquet && ext != "csv" && ext != "txt" {
        anyhow::bail!("Replay takes a CSV or Parquet file; {} is neither.", path.display());
    }
    let config = if is_parquet {
        IngestionConfig::default()
    } else {
        match like {
            Some(TabSource::SingleFile { is_parquet: false, config, .. }) => config.clone(),
            _ => auto_detect_smart_schema(path)?,
        }
    };
    Ok(TabSource::SingleFile { path: PathBuf::from(path), is_parquet, config })
}

/// A table's steps checked on another file: `Ok(Err(stop))` when a step cannot run there.
pub fn check_replay(path: &Path, like: Option<&TabSource>, steps: &[TransformStep], lines: &[usize], temp_dir: &Path) -> Result<std::result::Result<TabSource, Stop>> {
    let source = replay_source(path, like)?;
    Ok(match first_stop(&source, steps, lines, temp_dir)? {
        Some(stop) => Err(stop),
        None => Ok(source),
    })
}
