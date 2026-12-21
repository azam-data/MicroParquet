//! v6 G2: the tables of the project's model that an SQL or Python step reads by name.
//!
//! The open table is always `self` (SQL) or `table()` / `df` (Python). Every other table linked in the Model (a data
//! table, a lookup, a plan table or the calendar) is read by its tab name: `SELECT … FROM "Branch master"` in SQL,
//! `pivotry.table("Branch master")` in Python. The step keeps the names it read and the columns each had when it was
//! saved (`StepTable`); it never keeps a file path. Where each table comes from stays in the tab's own source, the one
//! place a "next month" change of file goes, so the steps follow it on the next run.
//!
//! On every run each saved name is looked up again in the open project's model. A table that is gone, is called the
//! same as another, has lost a saved column, or reads itself in a loop stops the step with a plain message; a step
//! never reads a different table quietly.

use crate::model::{scope, ModelTab};
use anyhow::{anyhow, bail, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};

/// A model table a step reads: its tab name and the columns it had when the step was saved.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct StepTable {
    pub name: String,
    pub columns: Vec<String>,
}

/// The name of the open table in SQL and Python.
pub const SELF_NAME: &str = "self";

thread_local! {
    /// The tables being read on this thread right now, to stop a table that reads itself through other tables.
    static READING: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Every table of the open project's model, by tab name, in model order (none outside a project).
pub fn model_tables() -> Vec<ModelTab> {
    scope().map(|c| c.tables.clone()).unwrap_or_default()
}

/// The names of the model's tables a query uses: a word or a "quoted" name of the query that is a table's tab name.
pub fn names_in_sql(query: &str, tables: &[ModelTab]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    for (s, e, tok) in crate::sql_run::tokens(query) {
        let raw = &query[s..e];
        match tok {
            crate::sql_run::Tok::Plain => words.extend(raw.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).map(str::to_string)),
            crate::sql_run::Tok::Text if raw.starts_with('"') => words.push(raw.trim_start_matches('"').trim_end_matches('"').to_string()),
            _ => {}
        }
    }
    for word in words {
        if word != SELF_NAME && tables.iter().any(|t| t.title == word) && !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

/// The names a script asks for with `table("…")` (or `table('…')`), apart from `self`, in the order they appear.
pub fn names_in_python(script: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = script;
    while let Some(at) = rest.find("table(") {
        let before_ok = rest[..at].chars().last().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        rest = &rest[at + "table(".len()..];
        let arg = rest.trim_start();
        let Some(q) = arg.chars().next().filter(|c| *c == '"' || *c == '\'') else { continue };
        let inner = &arg[1..];
        let Some(end) = inner.find(q) else { continue };
        let name = inner[..end].to_string();
        if before_ok && name != SELF_NAME && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The tables `names` name in the open model, with their columns now: what a step saves. A name that is not a model
/// table is refused with the names that are.
pub fn record(names: &[String], what: &str) -> Result<Vec<StepTable>> {
    let tables = model_tables();
    names
        .iter()
        .map(|n| {
            let t = find(&tables, n, what)?;
            let mut lf = read_guarded(t, what)?;
            let schema = lf.collect_schema().map_err(|e| anyhow!("{what}: the table '{}' could not be read: {e}", t.title))?;
            Ok(StepTable { name: n.clone(), columns: schema.iter_names().map(|c| c.to_string()).collect() })
        })
        .collect()
}

/// The saved tables of a step, read again from the open model: each name with its table. Refuses, in words, a table
/// that is gone, two tables with the name, a saved column that is gone, and a table that reads itself.
pub fn resolve(saved: &[StepTable], what: &str) -> Result<Vec<(String, LazyFrame)>> {
    if saved.is_empty() {
        return Ok(Vec::new());
    }
    if scope().is_none() {
        bail!("{what}: this step reads the table '{}' of a project's model. Open the project to run it.", saved[0].name);
    }
    let tables = model_tables();
    let mut out = Vec::with_capacity(saved.len());
    for s in saved {
        let t = find(&tables, &s.name, what)?;
        let mut lf = read_guarded(t, what)?;
        let schema = lf.collect_schema().map_err(|e| anyhow!("{what}: the table '{}' could not be read: {e}", s.name))?;
        if let Some(gone) = s.columns.iter().find(|c| schema.get(c.as_str()).is_none()) {
            bail!(
                "{what}: the table '{}' has changed since this step was saved: it has no column '{gone}' now. Check that '{}' reads the right file, or open the step and save it again.",
                s.name,
                s.name
            );
        }
        out.push((s.name.clone(), lf));
    }
    Ok(out)
}

fn find<'a>(tables: &'a [ModelTab], name: &str, what: &str) -> Result<&'a ModelTab> {
    if name == SELF_NAME {
        bail!("{what}: 'self' is the open table; it is not read by name.");
    }
    let found: Vec<&ModelTab> = tables.iter().filter(|t| t.title == name).collect();
    match found.as_slice() {
        [one] => Ok(one),
        [] => {
            let names: Vec<String> = tables.iter().map(|t| format!("'{}'", t.title)).collect();
            let list = if names.is_empty() { "The model links no tables yet.".to_string() } else { format!("Tables in the model: {}.", names.join(", ")) };
            bail!("{what}: there is no table called '{name}' in this project's model. Link it in Model, or rename the tab back. {list}")
        }
        _ => bail!("{what}: two tables of the model are called '{name}'. Rename one of them so each name is used once."),
    }
}

/// The table made from its file and steps, refusing a table that is already being read on this thread (a loop).
fn read_guarded(t: &ModelTab, what: &str) -> Result<LazyFrame> {
    if READING.with(|r| r.borrow().iter().any(|k| *k == t.key)) {
        bail!("{what}: the table '{}' reads itself (through an SQL or Python step). Use self for the open table, and take the loop out.", t.title);
    }
    READING.with(|r| r.borrow_mut().push(t.key.clone()));
    let temp = scope().map(|c| c.temp_dir.clone()).unwrap_or_else(std::env::temp_dir);
    let r = crate::engine::compile_tab_lazy(&t.source, &t.steps, &temp);
    READING.with(|r| {
        r.borrow_mut().pop();
    });
    r.map_err(|e| anyhow!("{what}: the table '{}' could not be made: {}", t.title, crate::engine::friendly_step_error(&e)))
}

/// What the step's one-line summary adds: " · reads Branch master, Rates" (empty when it reads only the open table).
pub fn summary(saved: &[StepTable]) -> String {
    if saved.is_empty() {
        String::new()
    } else {
        format!(" \u{b7} reads {}", saved.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", "))
    }
}

/// True for an SQL or Python step that reads another table of the model by name (it is worked out again when the model's
/// tables change).
pub fn step_reads_tables(step: &crate::models::TransformStep) -> bool {
    use crate::models::TransformStep as S;
    matches!(step.inner(), S::SqlQuery { tables, .. } | S::PythonScript { tables, .. } if !tables.is_empty())
}
