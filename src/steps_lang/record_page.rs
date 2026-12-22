//! v6 G3b: pages whose state is a list of named records (Pivots, Visuals, KPIs): one `Add`, `Edit` and `Delete` command each.
//!
//! A record's settings are the saved settings of the thing itself (`PivotSpec`, `ChartSpec`, `KpiSpec`), so every saved setting
//! is an argument under its saved name with the new item's value as its default (the guide entry is built from the default
//! settings, so the guide and the project file cannot drift apart; a test pins it). The shape is the one of `pages.rs`:
//! `write_state`, `diff` and `apply`, with `apply(before, diff(before, after)) == after`.
//!
//! An item is named (a pivot's or visual's tab name, a card's title) and belongs to a group: a table (named by its tab name,
//! kept as its project key) for pivots and visuals, a dashboard page (by its title) for KPI cards.

use super::guide::{ArgGuide, CommandGuide};
use super::pages::{self, list_diff, ListOp, Names};
use super::syntax::{self, Call};
use serde_json::{Map, Value};

/// What differs between the three pages.
pub struct Kind {
    pub page: &'static str,
    pub add: &'static str,
    pub edit: &'static str,
    pub delete: &'static str,
    /// The first argument ("name", or "title" for a card) and the group's ("table", or "page").
    pub name_arg: &'static str,
    pub group_arg: &'static str,
    pub group_about: &'static str,
    /// The group is an open table (named by its tab name, kept as its project key).
    pub group_is_table: bool,
    /// Saved settings that are not arguments (the name or group, kept in the record's head).
    pub skip: &'static [&'static str],
    /// Paths to text values in the settings that hold a table's project key (written as its tab name).
    pub key_paths: &'static [&'static [&'static str]],
    /// The saved settings of a new item, as the project writes them.
    pub defaults: fn() -> Map<String, Value>,
    /// `Add` also replaces an item of that name in place, and there are no Edit and Delete commands of its own (`delete` names a
    /// command of the page that deletes by name; the model measures share `Measure.Delete` with the formula measures).
    pub upsert: bool,
    /// What the item is, for the guide ("a pivot", "a visual", "a KPI card").
    pub noun: &'static str,
    /// A word for each setting that needs one (the rest say where to find it).
    pub notes: &'static [(&'static str, &'static str, &'static str)],
    pub example_add: &'static str,
    pub example_edit: &'static str,
    pub example_delete: &'static str,
    pub errors: &'static [&'static str],
}

/// One item of the page: its name, its group (a table's project key, or a page title) and its settings (every saved setting
/// but the ones the head carries, all filled in).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub group: String,
    pub rec: Map<String, Value>,
}

/// The page's items in their order.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ListState {
    pub items: Vec<Entry>,
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// The three guide entries of a page (Add, Edit, Delete), built from its default settings.
pub fn guides(k: &Kind) -> Vec<CommandGuide> {
    let defaults = (k.defaults)();
    let has_group = !k.group_arg.is_empty();
    let mut fields: Vec<ArgGuide> = Vec::new();
    // the settings the notes name come first, in the notes' order; the rest follow in their saved (alphabetical) order
    let mut order: Vec<&String> = k.notes.iter().filter_map(|(n, _, _)| defaults.keys().find(|f| f.as_str() == *n)).collect();
    let rest: Vec<&String> = defaults.keys().filter(|f| !order.contains(f)).collect();
    order.extend(rest);
    for f in order {
        let v = &defaults[f];
        if k.skip.contains(&f.as_str()) {
            continue;
        }
        let (kind, about) = k.notes.iter().find(|(n, _, _)| n == f).map_or(("a saved setting".to_string(), format!("The setting {f} of {}; Add takes the new one's value.", k.noun)), |(_, kd, ab)| (kd.to_string(), ab.to_string()));
        fields.push(ArgGuide { name: leak(f.clone()), kind: leak(kind), default: Some(leak(syntax::write_value(v))), about: leak(about) });
    }
    let mk = |name: &'static str, tail: Option<ArgGuide>, only_head: bool, about: String, example: &'static str| -> CommandGuide {
        let mut args = vec![
            ArgGuide { name: k.name_arg, kind: "text", default: None, about: leak(format!("The name of {}.", k.noun)) },
        ];
        if !only_head {
            if has_group {
                args.push(ArgGuide { name: k.group_arg, kind: "text", default: None, about: k.group_about });
            }
            for f in &fields {
                args.push(ArgGuide { name: f.name, kind: f.kind, default: f.default, about: f.about });
            }
            args.extend(tail);
        }
        let by_place = if only_head || !has_group { 1 } else { 2 };
        CommandGuide { name, kind: k.page, fixed: &[], by_place, args: Box::leak(args.into_boxed_slice()), about: leak(about), example, errors: k.errors }
    };
    let at = ArgGuide { name: "at", kind: "whole number or none", default: Some("none"), about: "Its place in the list (1 = first); none: last." };
    let new_name = ArgGuide { name: "new_name", kind: "text or none", default: Some("none"), about: "A new name for it; none: the name stays." };
    if k.upsert {
        return vec![mk(k.add, Some(at), false, format!("Sets {}: adds it, or replaces the one of that name in its place.", k.noun), k.example_add)];
    }
    vec![
        mk(k.add, Some(at), false, format!("Adds {}.", k.noun), k.example_add),
        mk(k.edit, Some(new_name), false, format!("Replaces the group and every setting of {}; a setting left out goes back to its default.", k.noun), k.example_edit),
        mk(k.delete, None, true, format!("Deletes {}.", k.noun), k.example_delete),
    ]
}

fn find_guide(name: &str) -> anyhow::Result<&'static CommandGuide> {
    super::guide_pages::page_command(name).ok_or_else(|| anyhow::anyhow!("The guide has no command {name}."))
}

/// Runs `f` on the text at `path` in `v`; a `"*"` step goes through every item of a list.
pub fn walk_path(v: &mut Value, path: &[&str], f: &mut dyn FnMut(&str) -> anyhow::Result<String>) -> anyhow::Result<()> {
    let Some((first, rest)) = path.split_first() else {
        if let Value::String(s) = v {
            if !s.is_empty() {
                *s = f(s)?;
            }
        }
        return Ok(());
    };
    match (*first, v) {
        ("*", Value::Array(items)) => items.iter_mut().try_for_each(|i| walk_path(i, rest, f)),
        (key, Value::Object(m)) => m.get_mut(key).map_or(Ok(()), |c| walk_path(c, rest, f)),
        _ => Ok(()),
    }
}

/// Runs `f` on every table key the settings hold (at the kind's key paths; an empty key is left as it is).
fn map_keys(k: &Kind, rec: &mut Map<String, Value>, mut f: impl FnMut(&str) -> anyhow::Result<String>) -> anyhow::Result<()> {
    let mut v = Value::Object(std::mem::take(rec));
    for p in k.key_paths {
        walk_path(&mut v, p, &mut f)?;
    }
    if let Value::Object(m) = v {
        *rec = m;
    }
    Ok(())
}

/// A saved record's settings with every setting filled in (the new item's value for one that was left out).
pub fn full(k: &Kind, mut rec: Map<String, Value>) -> Map<String, Value> {
    rec.retain(|f, _| !k.skip.contains(&f.as_str()));
    let mut out = (k.defaults)();
    out.retain(|f, _| !k.skip.contains(&f.as_str()));
    out.extend(rec);
    out
}

fn fields_of(k: &Kind, e: &Entry, names: &Names) -> anyhow::Result<Map<String, Value>> {
    let mut m = e.rec.clone();
    map_keys(k, &mut m, |key| names.name(key))?;
    m.insert(k.name_arg.into(), Value::String(e.name.clone()));
    if !k.group_arg.is_empty() {
        let group = if k.group_is_table { names.name(&e.group)? } else { e.group.clone() };
        m.insert(k.group_arg.into(), Value::String(group));
    }
    Ok(m)
}

fn write_one(k: &Kind, cmd: &str, e: &Entry, names: &Names, old_name: Option<&str>, at: Option<usize>) -> anyhow::Result<String> {
    let mut m = fields_of(k, e, names)?;
    if cmd == k.add {
        m.insert("at".into(), at.map_or(Value::Null, |i| Value::from(i + 1)));
    } else {
        m.insert("new_name".into(), old_name.filter(|o| *o != e.name).map_or(Value::Null, |_| Value::String(e.name.clone())));
        if let Some(o) = old_name {
            m.insert(k.name_arg.into(), Value::String(o.to_string()));
        }
    }
    Ok(pages::write_call(find_guide(cmd)?, &m))
}

fn write_delete(k: &Kind, name: &str) -> anyhow::Result<String> {
    let mut m = Map::new();
    m.insert(k.name_arg.into(), Value::String(name.to_string()));
    Ok(pages::write_call(find_guide(k.delete)?, &m))
}

/// A state's name must be given once: a name two items have cannot be written so it reads back.
pub fn check_names(k: &Kind, s: &ListState) -> anyhow::Result<()> {
    for (i, e) in s.items.iter().enumerate() {
        if e.name.trim().is_empty() {
            anyhow::bail!("One of the {} on the page has no name, so it cannot be written. Give it one first.", k.page);
        }
        if s.items[..i].iter().any(|o| o.name == e.name) {
            anyhow::bail!("Two of the {} are named \"{}\". Rename one, so the written lines can say which one they mean.", k.page, e.name);
        }
    }
    Ok(())
}

/// The whole state as commands, one per line.
pub fn write_state(k: &Kind, s: &ListState, names: &Names) -> anyhow::Result<String> {
    check_names(k, s)?;
    let mut out = String::new();
    for e in &s.items {
        out.push_str(&write_one(k, k.add, e, names, None, None)?);
        out.push('\n');
    }
    Ok(out)
}

/// The commands that turn `before` into `after`.
pub fn diff(k: &Kind, before: &ListState, after: &ListState, names: &Names) -> anyhow::Result<Vec<String>> {
    check_names(k, before)?;
    check_names(k, after)?;
    let mut out = Vec::new();
    for op in list_diff(&before.items, &after.items, |e| e.name.clone()) {
        match op {
            ListOp::Remove(e) => out.push(write_delete(k, &e.name)?),
            ListOp::Edit { old, new } if k.upsert && old.name != new.name => {
                out.push(write_delete(k, &old.name)?);
                let at = after.items.iter().position(|e| std::ptr::eq(e, new));
                out.push(write_one(k, k.add, new, names, None, at.filter(|i| *i + 1 < after.items.len()))?);
            }
            ListOp::Edit { new, .. } if k.upsert => out.push(write_one(k, k.add, new, names, None, None)?),
            ListOp::Edit { old, new } => out.push(write_one(k, k.edit, new, names, Some(&old.name), None)?),
            ListOp::Add { item, at } => out.push(write_one(k, k.add, item, names, None, at)?),
        }
    }
    Ok(out)
}

/// Runs one command of the page on `s`. It checks only what the line says; the app checks the rest (a table that is open,
/// settings the engine accepts).
pub fn apply(k: &Kind, s: &mut ListState, call: &Call, names: &Names) -> anyhow::Result<()> {
    let line = call.line;
    let g = find_guide(&call.command).map_err(|_| anyhow::anyhow!("Line {line}: there is no command {}. The guide lists every command.", call.command))?;
    let mut f = pages::read_args(call, g)?;
    let name = pages::text(call, &f, k.name_arg)?;
    let at = s.items.iter().position(|e| e.name == name);
    if call.command == k.delete && !k.upsert {
        let Some(i) = at else { anyhow::bail!("Line {line}: there is no item named \"{name}\" to delete.") };
        s.items.remove(i);
        return Ok(());
    }
    if name.trim().is_empty() {
        anyhow::bail!("Line {line}: {}: {} must not be empty.", call.command, k.name_arg);
    }
    let group_text = if k.group_arg.is_empty() { String::new() } else { pages::text(call, &f, k.group_arg)? };
    let group = if k.group_is_table { names.key(&group_text, line)? } else { group_text };
    let place = if call.command == k.add { Some(pages::at_index(call, &f, s.items.len())?) } else { None };
    let new_name = pages::opt_text(call, &f, "new_name")?;
    for h in [k.name_arg, k.group_arg, "at", "new_name"] {
        f.remove(h);
    }
    let mut rec = f;
    map_keys(k, &mut rec, |t| names.key(t, line))?;
    if call.command == k.add {
        if let (Some(i), true) = (at, k.upsert) {
            s.items[i] = Entry { name, group, rec };
            return Ok(());
        }
        if at.is_some() {
            anyhow::bail!("Line {line}: there is already one named \"{name}\". Use {} to change it.", k.edit);
        }
        s.items.insert(place.unwrap_or(s.items.len()), Entry { name, group, rec });
    } else {
        let Some(i) = at else { anyhow::bail!("Line {line}: there is no item named \"{name}\". Use {} to add it.", k.add) };
        let renamed = new_name.unwrap_or(name);
        if renamed != s.items[i].name && s.items.iter().any(|e| e.name == renamed) {
            anyhow::bail!("Line {line}: there is already one named \"{renamed}\".");
        }
        s.items[i] = Entry { name: renamed, group, rec };
    }
    Ok(())
}

/// Reads the page's state from its commands, starting from none.
pub fn read_state(k: &Kind, calls: &[Call], names: &Names) -> anyhow::Result<ListState> {
    let mut s = ListState::default();
    for c in calls {
        apply(k, &mut s, c, names)?;
    }
    Ok(s)
}

/// v6 G3e: the renames an `Edit` line with `new_name` makes in `calls`, as (name it was added under, name it ends with). An item
/// renamed back to its first name, or deleted, is not a rename.
pub fn renames(k: &Kind, calls: &[Call]) -> Vec<(String, String)> {
    // (name now, name it was added under)
    let mut names: Vec<(String, String)> = Vec::new();
    for c in calls {
        let Ok(g) = find_guide(&c.command) else { continue };
        let Ok(f) = pages::read_args(c, g) else { continue };
        let Ok(name) = pages::text(c, &f, k.name_arg) else { continue };
        if c.command == k.add {
            if !names.iter().any(|(now, _)| *now == name) {
                names.push((name.clone(), name));
            }
        } else if c.command == k.delete {
            names.retain(|(now, _)| *now != name);
        } else if c.command == k.edit {
            if let (Ok(Some(new)), Some(n)) = (pages::opt_text(c, &f, "new_name"), names.iter_mut().find(|(now, _)| *now == name)) {
                n.0 = new;
            }
        }
    }
    names.into_iter().filter(|(now, first)| now != first).map(|(now, first)| (first, now)).collect()
}

/// v6 G3e: which items of `now` are renamed (not deleted and made again) to reach `want`, as (old name, new name). An item is
/// renamed when an `Edit` line says so (`said`, from [`renames`]), or when it is gone and exactly one new item has its group and
/// every setting (and no other gone item has them). Each name is in at most one pair.
pub fn pair_renames(now: &ListState, want: &ListState, said: &[(String, String)]) -> Vec<(String, String)> {
    let gone: Vec<&Entry> = now.items.iter().filter(|e| !want.items.iter().any(|w| w.name == e.name)).collect();
    let added: Vec<&Entry> = want.items.iter().filter(|w| !now.items.iter().any(|e| e.name == w.name)).collect();
    let mut out: Vec<(String, String)> = Vec::new();
    let free = |out: &[(String, String)], old: &str, new: &str| !out.iter().any(|(o, n)| o == old || n == new);
    for (old, new) in said {
        if gone.iter().any(|e| e.name == *old) && added.iter().any(|e| e.name == *new) && free(&out, old, new) {
            out.push((old.clone(), new.clone()));
        }
    }
    let same = |a: &Entry, b: &Entry| a.group == b.group && a.rec == b.rec;
    for g in &gone {
        let like: Vec<&&Entry> = added.iter().filter(|a| same(g, a)).collect();
        let [a] = like.as_slice() else { continue };
        if gone.iter().filter(|o| same(o, a)).count() == 1 && free(&out, &g.name, &a.name) {
            out.push((g.name.clone(), a.name.clone()));
        }
    }
    out
}
