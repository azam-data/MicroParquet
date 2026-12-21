//! v6 G3a: the Measures page's commands: formula measures (add, edit, rename, delete) with their folder, kind, target and
//! display settings, and the folder, target and display of the model's column, ratio and plan measures. See `pages.rs`.

use super::guide_pages::{self as gp, page_command};
use super::pages::{self, list_diff, ListOp};
use super::syntax::Call;
use crate::measures::MeasureMeta;
use crate::model::SavedFormulaMeasure;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The Measures page's state: the formula measures in their order, and the settings of the model measures by name.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct MeasuresState {
    pub formulas: Vec<SavedFormulaMeasure>,
    pub meta: BTreeMap<String, MeasureMeta>,
}

fn guide(name: &str) -> anyhow::Result<&'static super::guide::CommandGuide> {
    page_command(name).ok_or_else(|| anyhow::anyhow!("The guide has no command {name}."))
}

/// The settings a model measure keeps (`Measure.Meta`): its kind, closing date column and across-dates follow its calculation.
pub fn model_meta(meta: MeasureMeta) -> MeasureMeta {
    MeasureMeta { kind: Default::default(), date_column: None, across_dates: Default::default(), ..meta }
}

fn meta_fields(meta: &MeasureMeta) -> anyhow::Result<Map<String, Value>> {
    match serde_json::to_value(meta)? {
        Value::Object(m) => Ok(m),
        v => anyhow::bail!("A measure's settings were saved as {v}, not a record."),
    }
}

fn write_formula(cmd: &str, f: &SavedFormulaMeasure, old_name: Option<&str>, at: Option<usize>) -> anyhow::Result<String> {
    let mut m = meta_fields(&f.meta)?;
    m.insert("name".into(), Value::String(old_name.unwrap_or(&f.name).to_string()));
    m.insert("formula".into(), Value::String(f.formula.clone()));
    match cmd {
        gp::MEASURE_ADD => {
            m.insert("at".into(), at.map_or(Value::Null, |i| Value::from(i + 1)));
        }
        gp::MEASURE_EDIT => {
            m.insert("new_name".into(), old_name.filter(|o| *o != f.name).map_or(Value::Null, |_| Value::String(f.name.clone())));
        }
        _ => {}
    }
    Ok(pages::write_call(guide(cmd)?, &m))
}

fn write_delete(name: &str) -> anyhow::Result<String> {
    let mut m = Map::new();
    m.insert("name".into(), Value::String(name.to_string()));
    Ok(pages::write_call(guide(gp::MEASURE_DELETE)?, &m))
}

fn write_meta(name: &str, meta: &MeasureMeta) -> anyhow::Result<String> {
    let mut m = meta_fields(&model_meta(meta.clone()))?;
    m.insert("name".into(), Value::String(name.to_string()));
    Ok(pages::write_call(guide(gp::MEASURE_META)?, &m))
}

/// The whole state as commands: every formula measure, then the settings of each model measure that has some.
pub fn write_state(s: &MeasuresState) -> anyhow::Result<String> {
    let mut lines = Vec::new();
    for f in &s.formulas {
        lines.push(write_formula(gp::MEASURE_ADD, f, None, None)?);
    }
    for (name, meta) in &s.meta {
        lines.push(write_meta(name, meta)?);
    }
    Ok(lines.iter().map(|l| format!("{l}\n")).collect())
}

/// The commands that turn `before` into `after`.
pub fn diff(before: &MeasuresState, after: &MeasuresState) -> anyhow::Result<Vec<String>> {
    let mut out = Vec::new();
    for op in list_diff(&before.formulas, &after.formulas, |f| f.name.clone()) {
        out.push(match op {
            ListOp::Remove(f) => write_delete(&f.name)?,
            ListOp::Edit { old, new } => write_formula(gp::MEASURE_EDIT, new, Some(&old.name), None)?,
            ListOp::Add { item, at } => write_formula(gp::MEASURE_ADD, item, None, at)?,
        });
    }
    let names: std::collections::BTreeSet<&String> = before.meta.keys().chain(after.meta.keys()).collect();
    for n in names {
        if before.meta.get(n) != after.meta.get(n) {
            out.push(write_meta(n, &after.meta.get(n).cloned().unwrap_or_default())?);
        }
    }
    Ok(out)
}

fn read_meta(call: &Call, f: &Map<String, Value>, keep: &[&str]) -> anyhow::Result<MeasureMeta> {
    let mut m = meta_fields(&MeasureMeta::default())?;
    for (k, v) in f {
        if m.contains_key(k) || (k == "date_column" && keep.contains(&"date_column")) {
            m.insert(k.clone(), v.clone());
        }
    }
    if m.get("date_column") == Some(&Value::Null) {
        m.remove("date_column");
    }
    serde_json::from_value(Value::Object(m)).map_err(|e| anyhow::anyhow!("Line {}: {}: a setting is not one the app knows ({e}). The guide lists each setting's values.", call.line, call.command))
}

/// Runs one Measures command on `s`. It checks only what the lines say; `check` looks at the formulas.
pub fn apply(s: &mut MeasuresState, call: &Call) -> anyhow::Result<()> {
    let g = guide(&call.command).map_err(|_| anyhow::anyhow!("Line {}: there is no command {}. The guide lists every command.", call.line, call.command))?;
    let f = pages::read_args(call, g)?;
    let line = call.line;
    let name = pages::text(call, &f, "name")?;
    let at = s.formulas.iter().position(|m| m.name == name);
    match g.name {
        gp::MEASURE_ADD => {
            if at.is_some() {
                anyhow::bail!("Line {line}: there is already a measure [{name}]. Use {} to change it.", gp::MEASURE_EDIT);
            }
            let rec = SavedFormulaMeasure { name, formula: pages::text(call, &f, "formula")?, meta: read_meta(call, &f, &["date_column"])? };
            let i = pages::at_index(call, &f, s.formulas.len())?;
            s.formulas.insert(i, rec);
        }
        gp::MEASURE_EDIT => {
            let Some(i) = at else {
                anyhow::bail!("Line {line}: there is no formula measure [{name}]. Use {} to add it.", gp::MEASURE_ADD);
            };
            let new_name = pages::opt_text(call, &f, "new_name")?.unwrap_or(name);
            s.formulas[i] = SavedFormulaMeasure { name: new_name, formula: pages::text(call, &f, "formula")?, meta: read_meta(call, &f, &["date_column"])? };
        }
        gp::MEASURE_DELETE => {
            let Some(i) = at else {
                anyhow::bail!("Line {line}: there is no formula measure [{name}] to delete.");
            };
            s.formulas.remove(i);
        }
        gp::MEASURE_META => {
            let meta = model_meta(read_meta(call, &f, &[])?);
            if meta == MeasureMeta::default() {
                s.meta.remove(&name);
            } else {
                s.meta.insert(name, meta);
            }
        }
        other => anyhow::bail!("Line {line}: {other} is not a Measures command."),
    }
    Ok(())
}

/// Reads the Measures page's state from its commands, starting from none.
pub fn read_state(calls: &[Call]) -> anyhow::Result<MeasuresState> {
    let mut s = MeasuresState::default();
    for c in calls {
        apply(&mut s, c)?;
    }
    Ok(s)
}

/// The mistakes a state has that the lines alone do not show, with the model's own measures (`model_measures`): a name that
/// is not allowed or is taken twice, a formula that cannot be read, uses itself or a measure that is not there, and settings
/// for a model measure that does not exist. The first one, in the Measures page's words.
pub fn check(s: &MeasuresState, model_measures: &[String]) -> Result<(), String> {
    let mut engine = crate::formula_measures::FormulaEngine::new();
    for (i, f) in s.formulas.iter().enumerate() {
        let others: Vec<String> = model_measures.iter().cloned().chain(s.formulas.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, g)| g.name.clone())).collect();
        if let Some(why) = crate::measures::formula_name_refusal(&f.name, &others) {
            return Err(format!("[{}]: {why}", f.name));
        }
        let ast = crate::formula_measures::parse_formula(&f.formula).map_err(|e| format!("[{}]: syntax error: {e}", f.name))?;
        engine.measures.insert(f.name.clone(), ast);
    }
    for f in &s.formulas {
        let Some(ast) = engine.measures.get(&f.name) else { continue };
        let uses = crate::formula_measures::referenced_measures(&engine, ast);
        if uses.contains(&f.name) {
            return Err(format!("[{}] uses itself. A measure can't be worked out from itself.", f.name));
        }
        if let Some(missing) = uses.iter().find(|u| !engine.measures.contains_key(*u)) {
            return Err(if model_measures.contains(missing) {
                format!("[{}] uses [{missing}], a column, ratio or plan measure, which a formula can't use yet.", f.name)
            } else {
                format!("[{}] uses [{missing}], and there is no measure by that name.", f.name)
            });
        }
    }
    if let Some(n) = s.meta.keys().find(|n| !model_measures.contains(n)) {
        return Err(format!("{}(\"{n}\"): the model has no column, ratio or plan measure by that name.", gp::MEASURE_META));
    }
    Ok(())
}
