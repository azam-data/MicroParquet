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
//!
//! A table can also have a nickname (given when it is imported, or later): one plain word such as `loans`. Any open table with
//! a nickname is read by it, linked in the Model or not: `FROM loans` in SQL, just `loans` (or `pivotry.table("loans")`) in
//! Python. The open table answers to its own nickname as it does to `self`; the step keeps that as `own`.

use crate::model::{scope, ModelTab};
use anyhow::{anyhow, bail, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};

/// A model table a step reads: its tab name and the columns it had when the step was saved.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct StepTable {
    pub name: String,
    pub columns: Vec<String>,
    /// The nickname of the very table the step runs on: another name for `self`. It has no columns of its own to check.
    pub own: bool,
}

impl StepTable {
    pub fn other(name: impl Into<String>, columns: Vec<String>) -> Self {
        StepTable { name: name.into(), columns, own: false }
    }
}

/// Names a script or query already uses for something else, besides the languages' own words.
const TAKEN: &[&str] = &["self", "df", "pl", "pd", "np", "plt", "sns", "pivotry", "microparquet", "polars", "pandas", "table", "output", "show", "display", "print", "_"];

/// Why `nick` can't be a table's nickname. `others`: the title and nickname of every other open table.
pub fn check_nickname(nick: &str, others: &[(String, Option<String>)]) -> Result<(), String> {
    let start = nick.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
    if !start || !nick.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("Use one word: letters, digits and _, starting with a letter. For example: loans or branch_master.".to_string());
    }
    let word = |list: &[&str]| list.iter().any(|w| w.eq_ignore_ascii_case(nick));
    if word(TAKEN) || word(crate::sql_run::KEYWORDS) || word(crate::sql_run::FUNCTIONS) || word(crate::python::syntax::KEYWORDS) || word(crate::python::syntax::FUNCTIONS) {
        return Err(format!("\"{nick}\" already means something in SQL or Python. Choose another nickname."));
    }
    if let Some((title, _)) = others.iter().find(|(t, n)| t.eq_ignore_ascii_case(nick) || n.as_ref().is_some_and(|n| n.eq_ignore_ascii_case(nick))) {
        return Err(format!("\"{nick}\" is already a name of the table \"{title}\". Choose another nickname."));
    }
    Ok(())
}

/// A nickname made from a table's name: "Loans Sep-2026.csv" gives "loans_sep_2026".
pub fn suggest_nickname(title: &str) -> String {
    let stem = title.rsplit_once('.').filter(|(a, ext)| !a.is_empty() && ext.len() <= 7 && ext.chars().all(|c| c.is_ascii_alphanumeric())).map_or(title, |(a, _)| a);
    let mut out = String::new();
    for c in stem.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.trim_end_matches('_').to_string();
    if out.starts_with(|c: char| c.is_ascii_digit()) { format!("t_{out}") } else { out }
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

/// The names of the tables a query uses: a word or a "quoted" name of the query that is a table's nickname or tab name.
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
        if word != SELF_NAME && tables.iter().any(|t| t.is_called(&word)) && !out.contains(&word) {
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

/// Every table name a script uses: those of `table("…")`, and each nickname written as a word of its own.
pub fn names_in_script(script: &str, tables: &[ModelTab]) -> Vec<String> {
    let mut out = names_in_python(script);
    let nicks: Vec<&String> = tables.iter().filter_map(|t| t.nickname.as_ref()).collect();
    if nicks.is_empty() {
        return out;
    }
    for (from, to, tok) in crate::python::syntax::tokens(script) {
        // an f"…" text holds code too
        let code = match tok {
            crate::sql_run::Tok::Comment => false,
            crate::sql_run::Tok::Text => script[..from].ends_with(['f', 'F']),
            _ => true,
        };
        if !code {
            continue;
        }
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let piece = &script[from..to];
        let mut at = 0;
        while let Some(start) = piece[at..].find(word).map(|n| at + n) {
            let end = piece[start..].find(|c| !word(c)).map_or(piece.len(), |n| start + n);
            let name = &piece[start..end];
            // `x.loans` is a part of x, not the table
            let part = script[..from + start].trim_end().ends_with('.');
            if !part && nicks.iter().any(|n| *n == name) && !out.iter().any(|o| o == name) {
                out.push(name.to_string());
            }
            at = end;
        }
    }
    out
}

/// The tables `names` name in the open project, with their columns now: what a step saves. `own` is the nickname of the table
/// the step runs on. A name that is no table is refused with the names that are.
pub fn record(names: &[String], own: Option<&str>, what: &str) -> Result<Vec<StepTable>> {
    let tables = model_tables();
    names
        .iter()
        .map(|n| {
            if own == Some(n.as_str()) {
                return Ok(StepTable { name: n.clone(), columns: Vec::new(), own: true });
            }
            let t = find(&tables, n, what)?;
            let mut lf = read_guarded(t, what)?;
            let schema = lf.collect_schema().map_err(|e| anyhow!("{what}: the table '{}' could not be read: {e}", t.title))?;
            Ok(StepTable::other(n.clone(), schema.iter_names().map(|c| c.to_string()).collect()))
        })
        .collect()
}

/// The saved tables of a step, read again from the open model: each name with its table. Refuses, in words, a table
/// that is gone, two tables with the name, a saved column that is gone, and a table that reads itself. The step's own table
/// (`own`) is not among them: the caller has it.
pub fn resolve(saved: &[StepTable], what: &str) -> Result<Vec<(String, LazyFrame)>> {
    let saved: Vec<&StepTable> = saved.iter().filter(|s| !s.own).collect();
    let Some(first) = saved.first() else { return Ok(Vec::new()) };
    if scope().is_none() {
        bail!("{what}: this step reads the table '{}' of a project. Open the project to run it.", first.name);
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
    // a nickname belongs to one table only (`check_nickname`), so it goes before the tab names
    if let Some(t) = tables.iter().find(|t| t.nickname.as_deref() == Some(name)) {
        return Ok(t);
    }
    let found: Vec<&ModelTab> = tables.iter().filter(|t| t.title == name).collect();
    match found.as_slice() {
        [one] => Ok(one),
        [] => {
            let names: Vec<String> = tables.iter().map(|t| format!("'{}'", t.nickname.as_ref().unwrap_or(&t.title))).collect();
            let list = if names.is_empty() { "No table has a nickname, and the model links no tables yet.".to_string() } else { format!("Tables you can read: {}.", names.join(", ")) };
            bail!("{what}: there is no table called '{name}'. Give the table that nickname (right-click it on the Data page), link it in Model, or rename the tab back. {list}")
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
    let saved: Vec<&StepTable> = saved.iter().filter(|s| !s.own).collect();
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
    matches!(step.inner(), S::SqlQuery { tables, .. } | S::PythonScript { tables, .. } if tables.iter().any(|t| !t.own))
}
