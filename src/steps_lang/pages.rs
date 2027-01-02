//! v6 G3a: what every page's commands share. Each page (Model, Measures; Pivots, Visuals, KPIs, Dashboard and Report in
//! later sessions) keeps its state as before, and has:
//!  - `write_state`: the page's whole state as commands, one per line (what the step log editor shows, and what a future
//!    "Sources / next month" page replays on new files);
//!  - `diff`: the commands that turn one state into another (one change of the page, written out);
//!  - `apply`: one command run on a state. `apply(before, diff(before, after)) == after`, and reading `write_state(s)` from
//!    an empty state gives `s` back: the tests check both, so the written form and the saved state never mean different things.
//!
//! A command's arguments, defaults and words come from its guide entry (`guide_pages.rs`), as for Data steps. Pages name
//! tables by their tab name, never by a file path or a project key, so a replay can point them at next month's files.

use super::guide::CommandGuide;
use super::syntax::{self, Call, Lit};
use serde_json::{Map, Value};

/// The tables a page's commands can name: each open table's name, its project key (if it has one yet) and its tab id.
#[derive(Clone, Debug, Default)]
pub struct Names {
    tables: Vec<(String, Option<String>, u64)>,
    /// Pivot (false) and visual (true) tabs the same text makes: named by cards and blocks before the tabs exist.
    planned: Vec<(String, bool)>,
}

/// The stand-in key of a tab the same text makes (a pivot or visual named `name`); the app swaps it for the real key once the
/// tab exists.
pub fn planned_key(name: &str) -> String {
    format!("\u{1}plan:{name}")
}

/// The tab name behind a stand-in from `planned_key`.
pub fn planned_name(key: &str) -> Option<&str> {
    key.strip_prefix("\u{1}plan:")
}

/// What the Pivots page calls a table whose project key it did not have ("plain:3": the table with tab id 3).
pub const PLAIN_KEY: &str = "plain:";

/// The stand-in key of a table that has no project key yet: the app gives it one when the change is applied.
const PENDING: &str = "\u{1}tab";

/// The stand-in key of the table with tab id `id` (it has no project key yet).
pub fn pending_key(id: u64) -> String {
    format!("{PENDING}{id}")
}

/// The tab id behind a stand-in key (`None` for a real project key).
pub fn pending_id(key: &str) -> Option<u64> {
    key.strip_prefix(PENDING).and_then(|n| n.parse().ok())
}

impl Names {
    /// `tables`: (tab name, project key if any, tab id) of every open table.
    pub fn new(tables: Vec<(String, Option<String>, u64)>) -> Self {
        Self { tables, planned: Vec::new() }
    }

    /// The same names plus tabs that the text being read makes (name, true for a visual). A name already open is not planned twice.
    pub fn with_planned(mut self, planned: Vec<(String, bool)>) -> Self {
        self.planned = planned.into_iter().filter(|(n, _)| !self.tables.iter().any(|(t, _, _)| t == n)).collect();
        self
    }

    /// Whether the planned tab with stand-in `key` is a visual (`Some(true)`) or a pivot, or `None` when it is not planned.
    pub fn planned_is_visual(&self, key: &str) -> Option<bool> {
        let name = planned_name(key)?;
        self.planned.iter().find(|(n, _)| n == name).map(|(_, v)| *v)
    }

    /// The table name of project key `key`, for writing.
    pub fn name(&self, key: &str) -> anyhow::Result<String> {
        if let Some(n) = planned_name(key) {
            return Ok(n.to_string());
        }
        let by_id = pending_id(key).or_else(|| key.strip_prefix(PLAIN_KEY)?.parse().ok());
        let Some((name, _, _)) = self.tables.iter().find(|(_, k, id)| k.as_deref() == Some(key) || by_id == Some(*id)) else {
            anyhow::bail!("The model names a table that is not open (project key {key}). Open the project's tables first.");
        };
        if self.tables.iter().filter(|(n, _, _)| n == name).count() > 1 {
            anyhow::bail!("Two open tables are named \"{name}\". Rename one, so the written lines can say which table they mean.");
        }
        Ok(name.clone())
    }

    /// The project key of the open table named `name` (a stand-in when it has none yet), for reading line `line`.
    pub fn key(&self, name: &str, line: usize) -> anyhow::Result<String> {
        let found: Vec<&(String, Option<String>, u64)> = self.tables.iter().filter(|(n, _, _)| n == name).collect();
        match found.as_slice() {
            [(_, Some(k), _)] => Ok(k.clone()),
            [(_, None, id)] => Ok(format!("{PENDING}{id}")),
            [] if self.planned.iter().filter(|(n, _)| n == name).count() == 1 => Ok(planned_key(name)),
            [] if self.planned.iter().any(|(n, _)| n == name) => anyhow::bail!("Line {line}: the text makes two pivots or visuals named \"{name}\". Rename one so the line says which it means."),
            [] => anyhow::bail!("Line {line}: no open table is named \"{name}\". Open it, or change the name on the line."),
            many => anyhow::bail!("Line {line}: {} open tables are named \"{name}\". Rename one so the line says which table it means.", many.len()),
        }
    }
}

fn literal(text: &str) -> Value {
    syntax::read_value(text).unwrap_or(Value::Null)
}

/// The arguments of a page command as saved values: given by place, then by name; the guide's defaults fill the rest. An
/// argument the guide does not list, one given twice, or a required one left out is refused with its line.
pub fn read_args(call: &Call, g: &CommandGuide) -> anyhow::Result<Map<String, Value>> {
    let (line, name) = (call.line, g.name);
    let mut out = Map::new();
    let mut seen_named = false;
    for (i, a) in call.args.iter().enumerate() {
        let key = match &a.name {
            Some(k) => {
                seen_named = true;
                k.clone()
            }
            None if seen_named => anyhow::bail!("Line {line}: {name}: values given by their place come before name = value."),
            None => match g.args.get(i).filter(|_| i < g.by_place) {
                Some(ag) => ag.name.to_string(),
                None => anyhow::bail!("Line {line}: {name} takes {} value(s) by their place; give the rest as name = value.", g.by_place),
            },
        };
        if !g.args.iter().any(|ag| ag.name == key) {
            let all: Vec<&str> = g.args.iter().map(|ag| ag.name).collect();
            anyhow::bail!("Line {line}: {name} has no argument {key}. It takes {}.", all.join(", "));
        }
        let v = match &a.value {
            Lit::Value(v) => v.clone(),
            Lit::Word(w) => anyhow::bail!("Line {line}: {name}: {key} = {w} is not a value. Put text in double quotes (\"{w}\")."),
        };
        if out.insert(key.clone(), v).is_some() {
            anyhow::bail!("Line {line}: {name}: {key} is given twice.");
        }
    }
    for ag in g.args {
        if out.contains_key(ag.name) {
            continue;
        }
        match ag.default {
            Some(d) => {
                out.insert(ag.name.to_string(), literal(d));
            }
            None => anyhow::bail!("Line {line}: {name} needs {} ({}).", ag.name, ag.kind),
        }
    }
    Ok(out)
}

/// One command written from its values: the first `by_place` arguments by their place (while none is left out), the rest
/// as name = value; an argument equal to its default is left out.
pub fn write_call(g: &CommandGuide, fields: &Map<String, Value>) -> String {
    let mut args = Vec::new();
    let mut by_place = true;
    for (i, ag) in g.args.iter().enumerate() {
        let v = fields.get(ag.name).cloned().unwrap_or(Value::Null);
        if ag.default.is_some_and(|d| literal(d) == v) {
            by_place = false;
            continue;
        }
        let text = syntax::write_value(&v);
        if by_place && i < g.by_place {
            args.push(text);
        } else {
            by_place = false;
            args.push(format!("{} = {text}", ag.name));
        }
    }
    format!("{}({})", g.name, args.join(", "))
}

/// A text argument read by `read_args`.
pub fn text(call: &Call, fields: &Map<String, Value>, key: &str) -> anyhow::Result<String> {
    match fields.get(key) {
        Some(Value::String(s)) => Ok(s.clone()),
        _ => anyhow::bail!("Line {}: {}: {key} must be text in double quotes.", call.line, call.command),
    }
}

/// A text argument that may be `none`.
pub fn opt_text(call: &Call, fields: &Map<String, Value>, key: &str) -> anyhow::Result<Option<String>> {
    match fields.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        _ => anyhow::bail!("Line {}: {}: {key} must be text in double quotes, or none.", call.line, call.command),
    }
}

/// The place `at` (from 1) as an index into a list of `len` (the end when `none`).
pub fn at_index(call: &Call, fields: &Map<String, Value>, len: usize) -> anyhow::Result<usize> {
    match fields.get("at") {
        None | Some(Value::Null) => Ok(len),
        Some(v) => match v.as_u64() {
            Some(n) if n >= 1 && (n as usize) <= len + 1 => Ok(n as usize - 1),
            _ => anyhow::bail!("Line {}: {}: at must be a whole number from 1 to {}.", call.line, call.command, len + 1),
        },
    }
}

/// One change to a list whose items have a key (a link's two tables, a measure's name).
#[derive(Debug, PartialEq)]
pub enum ListOp<'a, T> {
    Remove(&'a T),
    /// `old` becomes `new` in its place (`new` may have another key: a rename).
    Edit { old: &'a T, new: &'a T },
    /// `item` goes in at index `at` (`None`: at the end).
    Add { item: &'a T, at: Option<usize> },
}

/// The changes that turn `before` into `after`, in the order they are run. Items in the same place whose keys are both new
/// and gone are an edit (a rename); otherwise gone keys are removed, kept ones edited, new ones added at their place. When
/// that cannot give `after`'s order (items moved), every item is removed and added again, so the result is always exact.
pub fn list_diff<'a, T: PartialEq, K: PartialEq>(before: &'a [T], after: &'a [T], key: impl Fn(&T) -> K) -> Vec<ListOp<'a, T>> {
    let in_after = |k: &K| after.iter().any(|a| key(a) == *k);
    let in_before = |k: &K| before.iter().any(|b| key(b) == *k);
    if before.len() == after.len() && before.iter().zip(after).all(|(b, a)| key(b) == key(a) || (!in_after(&key(b)) && !in_before(&key(a)))) {
        return before.iter().zip(after).filter(|(b, a)| b != a).map(|(old, new)| ListOp::Edit { old, new }).collect();
    }
    let mut ops = Vec::new();
    let mut work: Vec<&T> = Vec::new();
    for b in before {
        if in_after(&key(b)) {
            work.push(b);
        } else {
            ops.push(ListOp::Remove(b));
        }
    }
    for (j, a) in after.iter().enumerate() {
        if let Some(i) = work.iter().position(|w| key(w) == key(a)) {
            if *work[i] != *a {
                ops.push(ListOp::Edit { old: work[i], new: a });
            }
            work[i] = a;
        } else {
            let at = j.min(work.len());
            ops.push(ListOp::Add { item: a, at: (at < work.len()).then_some(at) });
            work.insert(at, a);
        }
    }
    if work.len() == after.len() && work.iter().zip(after).all(|(w, a)| std::ptr::eq(*w, a)) {
        return ops;
    }
    before.iter().map(ListOp::Remove).chain(after.iter().map(|item| ListOp::Add { item, at: None })).collect()
}
