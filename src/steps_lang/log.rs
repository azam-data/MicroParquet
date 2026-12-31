//! v6 E2: the step log as text, and recipe files.
//!
//! A table's steps are written under a `Data.Table("name", …)` line, which names the table the steps after it work on.
//! A recipe file (what the old JSON macros were) is one such section saved with `format = …`: its other arguments are the
//! recipe's saved fields (`control_column`, `optional_ingestion_schema`, `summary` …), so a recipe reads back exactly.
//! The project's change history is written as `//` notes, one entry per change: notes are kept for people, never run.

use super::syntax::{self, Call, Lit};
use crate::change::LogLine;
use crate::file_format::Formats;
use crate::models::{MacroRecipe, TransformStep};
use serde_json::{Map, Value};

/// The command that starts a table's section.
pub const TABLE: &str = "Data.Table";

/// The argument that carries the file format of a saved log or recipe.
pub const FORMAT: &str = "format";

/// The recipe fields a `Data.Table` line can carry besides the name, in the order they are written.
const RECIPE_FIELDS: &[&str] = &["description", "created_at", "control_column", "enforce_balance_control", "optional_ingestion_schema", "summary"];

/// The pages of the step log, in the prototype's order.
pub const PAGES: &[&str] = &["Data", "Model", "Measures", "Pivots", "Visuals", "KPIs", "Dashboard", "Report"];

/// One table's section: the recipe (its name is the table's name), and the line each part starts on.
#[derive(Clone, Debug)]
pub struct Section {
    pub recipe: MacroRecipe,
    /// The line of the `Data.Table` call.
    pub line: usize,
    /// The line of each step.
    pub step_lines: Vec<usize>,
    /// True when the line gives recipe fields besides the name and the format.
    pub has_recipe_fields: bool,
}

/// An empty recipe named `name` (the shape of a section with only a name).
pub fn bare_recipe(name: &str, steps: Vec<TransformStep>) -> MacroRecipe {
    MacroRecipe {
        name: name.to_string(),
        description: String::new(),
        created_at: String::new(),
        enforce_balance_control: false,
        control_column: None,
        optional_ingestion_schema: None,
        steps,
        summary: Default::default(),
    }
}

fn is_default(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => true,
        Value::String(s) => s.is_empty(),
        Value::Object(m) => m.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Number(_) | Value::Bool(true) => false,
    }
}

/// The `Data.Table(…)` line of a recipe; `with_format` adds `format = …` (saved files carry it).
pub fn write_header(r: &MacroRecipe, with_format: bool) -> String {
    let mut args = vec![syntax::write_value(&Value::String(r.name.clone()))];
    if with_format {
        args.push(format!("{FORMAT} = {}", crate::project::PROJECT_VERSION));
    }
    let saved = serde_json::to_value(r).unwrap_or(Value::Null);
    for f in RECIPE_FIELDS {
        if let Some(v) = saved.get(*f).filter(|v| !is_default(v)) {
            args.push(format!("{f} = {}", syntax::write_value(v)));
        }
    }
    format!("{TABLE}({})", args.join(", "))
}

/// A section's text: the `Data.Table` line, then one step per line.
pub fn write_section(r: &MacroRecipe, with_format: bool) -> String {
    format!("{}\n{}", write_header(r, with_format), super::write_steps(&r.steps))
}

/// A recipe file's text.
pub fn write_recipe(r: &MacroRecipe) -> String {
    format!(
        "// {} recipe: the steps of one table. Data ▸ Share ▸ Macros loads it; the step log editor can change it.\n{}",
        crate::edition::APP_NAME,
        write_section(r, true)
    )
}

fn format_of(call: &Call) -> Option<&Value> {
    call.args.iter().find(|a| a.name.as_deref() == Some(FORMAT)).and_then(|a| match &a.value {
        Lit::Value(v) => Some(v),
        Lit::Word(_) => None,
    })
}

fn read_header(call: &Call) -> anyhow::Result<(MacroRecipe, bool)> {
    let line = call.line;
    let name = match call.args.first() {
        Some(a) if a.name.is_none() => match &a.value {
            Lit::Value(Value::String(s)) if !s.trim().is_empty() => s.clone(),
            _ => anyhow::bail!("Line {line}: {TABLE} must start with the table's name in double quotes, e.g. {TABLE}(\"Deposits\")."),
        },
        _ => anyhow::bail!("Line {line}: {TABLE} must start with the table's name in double quotes, e.g. {TABLE}(\"Deposits\")."),
    };
    let mut saved = serde_json::to_value(bare_recipe(&name, Vec::new())).map_err(|e| anyhow::anyhow!("Line {line}: {e}"))?;
    let mut extra = false;
    for a in &call.args[1..] {
        let Some(k) = &a.name else {
            anyhow::bail!("Line {line}: {TABLE} takes only the table's name by its place; give the rest as name = value.");
        };
        if k == FORMAT {
            continue;
        }
        if !RECIPE_FIELDS.contains(&k.as_str()) {
            anyhow::bail!("Line {line}: {TABLE} has no argument {k}. It takes {FORMAT}, {}.", RECIPE_FIELDS.join(", "));
        }
        let Lit::Value(v) = &a.value else {
            anyhow::bail!("Line {line}: {TABLE}: {k} is not a value. Put text in double quotes.");
        };
        if let Some(obj) = saved.as_object_mut() {
            obj.insert(k.clone(), v.clone());
        }
        extra = true;
    }
    let recipe: MacroRecipe = serde_json::from_value(saved).map_err(|e| anyhow::anyhow!("Line {line}: {TABLE}(\"{name}\"): {e}."))?;
    Ok((recipe, extra))
}

/// One page's state for the log: the page's name and its commands (v6 G3a).
pub type PageText<'a> = (&'a str, String);

/// A log as read: the tables' sections, and the commands of each other page (by page, in their order).
#[derive(Clone, Debug, Default)]
pub struct Log {
    pub sections: Vec<Section>,
    pub pages: std::collections::BTreeMap<&'static str, Vec<Call>>,
}

fn upgrade_line(call: &mut Call, from: u32) -> anyhow::Result<()> {
    Formats::APP.upgrade_line(call, from).map_err(|e| anyhow::anyhow!("Line {}: {e:#}", call.line))
}

/// Reads a log text: the tables' sections, and the other pages' commands (v6 G3a), which may stand anywhere. With
/// `need_format`, every `Data.Table` line must carry a format this build opens (a saved file): the lines of an older one are
/// brought up to date first, and one that does not open is refused with the same words as a project. Notes are skipped. A step before any `Data.Table` line is a mistake: it would not say which
/// table it works on.
pub fn read_log(text: &str, need_format: bool) -> anyhow::Result<Log> {
    let mut out = Log::default();
    let mut from = crate::file_format::CURRENT;
    for mut call in syntax::read_calls(text)? {
        if call.command == TABLE {
            if need_format {
                let mut v = Map::new();
                if let Some(f) = format_of(&call) {
                    v.insert(FORMAT.to_string(), f.clone());
                }
                from = Formats::APP.check(&Value::Object(v), FORMAT).map_err(|e| anyhow::anyhow!("Line {}: {e}", call.line))?;
                upgrade_line(&mut call, from)?;
            }
            let (recipe, has_recipe_fields) = read_header(&call)?;
            out.sections.push(Section { recipe, line: call.line, step_lines: Vec::new(), has_recipe_fields });
            continue;
        }
        if let Some(page) = super::guide_pages::page_of(&call.command) {
            out.pages.entry(page).or_default().push(call);
            continue;
        }
        upgrade_line(&mut call, from)?;
        let step = super::read_call(&call)?;
        let Some(s) = out.sections.last_mut() else {
            anyhow::bail!("Line {}: a step must come after a {TABLE}(\"name\") line that names its table.", call.line);
        };
        s.recipe.steps.push(step);
        s.step_lines.push(call.line);
    }
    Ok(out)
}

/// The step numbers of a log text as it stands in the editor: (line, number). A table's steps count from 1 after its
/// `Data.Table` line, as the Steps panel and the messages count them; another page's commands count from 1 for that page.
pub fn step_numbers(text: &str) -> Vec<(usize, usize)> {
    let mut step = 0;
    let mut pages: std::collections::BTreeMap<&'static str, usize> = Default::default();
    let mut out = Vec::new();
    for call in syntax::read_calls_while_typing(text) {
        if call.command == TABLE {
            step = 0;
            continue;
        }
        let n = match super::guide_pages::page_of(&call.command) {
            Some(page) => pages.entry(page).or_default(),
            None => &mut step,
        };
        *n += 1;
        out.push((call.line, *n));
    }
    out
}

/// Reads the tables' sections of a log or recipe text (see `read_log`); another page's command is refused, since a recipe
/// holds only a table's steps.
pub fn read_sections(text: &str, need_format: bool) -> anyhow::Result<Vec<Section>> {
    let log = read_log(text, need_format)?;
    if let Some(c) = log.pages.values().flatten().min_by_key(|c| c.line) {
        anyhow::bail!("Line {}: {} is a command of the {} page; a recipe holds only a table's steps.", c.line, c.command, super::guide_pages::page_of(&c.command).unwrap_or(""));
    }
    Ok(log.sections)
}

/// Reads a recipe file's text: exactly one table, in a format this build opens.
pub fn read_recipe(text: &str) -> anyhow::Result<MacroRecipe> {
    let mut sections = read_sections(text, true)?;
    match sections.len() {
        1 => Ok(sections.remove(0).recipe),
        0 => anyhow::bail!("The file has no {TABLE}(\"name\") line, so it has no steps to load."),
        n => anyhow::bail!("The file holds the steps of {n} tables. Load it in the step log editor (Data ▸ View ▸ Advanced Step Editor ▸ Import log)."),
    }
}

/// Saves a recipe file.
pub fn save_recipe_file(r: &MacroRecipe, path: &std::path::Path) -> anyhow::Result<()> {
    crate::whole_file::save(path, write_recipe(r)).map_err(|e| anyhow::anyhow!("Could not write the recipe file {}: {e}", path.display()))
}

/// Reads a recipe file (see `read_recipe`). A JSON macro from before v6 E2 is refused in plain words.
pub fn load_recipe_file(path: &std::path::Path) -> anyhow::Result<MacroRecipe> {
    let text = std::fs::read_to_string(path).map_err(|e| anyhow::anyhow!("Could not read the recipe file {}: {e}", path.display()))?;
    if text.trim_start().starts_with('{') {
        anyhow::bail!("{} is a macro file of an older version (JSON). Macros are now recipe files (.{}): open the table in the older version, or make the steps again and save them as a recipe.", path.display(), crate::edition::LOG_EXT);
    }
    read_recipe(&text).map_err(|e| anyhow::anyhow!("The recipe file {}: {e}", path.display()))
}

/// The note of one change history entry (`n` from 1): `// #n · page · when · who`, then `// change`.
pub fn entry_note(n: usize, l: &LogLine) -> String {
    format!("// #{n} · {} · {} · {}\n// {}\n", l.page, l.at, l.who, l.change.replace('\n', " "))
}

/// The log as the editor shows it, for one page (`None`: all pages). The tables' sections come first (on All and Data),
/// then the other pages' states (`states`: page and its commands, v6 G3a), then one note per change on that page, numbered
/// in the whole log. `with_format` writes the format (a saved file).
pub fn write_log(tables: &[MacroRecipe], states: &[PageText<'_>], lines: &[LogLine], page: Option<&str>, with_format: bool) -> String {
    let mut out = String::new();
    if page.is_none_or(|p| p == "Data") {
        if !tables.is_empty() {
            out.push_str("// The steps of each table. Apply changes and Replay read these lines.\n");
        }
        for t in tables {
            out.push_str(&write_section(t, with_format));
            out.push('\n');
        }
    }
    // v6 G3a: the other pages as they are now, as commands
    for (p, text) in states.iter().filter(|(p, _)| page.is_none_or(|q| q == *p)) {
        out.push_str(&format!("// The {p} page as it is now. Apply changes makes the page match these lines.\n{text}"));
    }
    let picked: Vec<(usize, &LogLine)> = lines.iter().enumerate().filter(|(_, l)| page.is_none_or(|p| l.page == p)).collect();
    if !picked.is_empty() {
        out.push_str("// Every change, in order (notes: they are kept for people and never run).\n");
    }
    for (i, l) in picked {
        out.push_str(&entry_note(i + 1, l));
    }
    out
}

/// The number of changes on each page: All first, then the prototype's pages, then any other page that has changes.
pub fn page_counts(lines: &[LogLine]) -> Vec<(String, usize)> {
    let mut v = vec![("All".to_string(), lines.len())];
    for p in PAGES {
        v.push((p.to_string(), lines.iter().filter(|l| l.page == *p).count()));
    }
    let mut others: Vec<&str> = lines.iter().map(|l| l.page.as_str()).filter(|p| !PAGES.contains(p)).collect();
    others.sort_unstable();
    others.dedup();
    for p in others {
        v.push((p.to_string(), lines.iter().filter(|l| l.page == p).count()));
    }
    v
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// The change history for audit: one row per change, `No,Page,When,Who,Step`.
pub fn audit_csv(lines: &[LogLine]) -> String {
    let mut out = String::from("No,Page,When,Who,Step\n");
    for (i, l) in lines.iter().enumerate() {
        let row = [(i + 1).to_string(), l.page.clone(), l.at.clone(), l.who.clone(), l.change.clone()];
        out.push_str(&row.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out
}
