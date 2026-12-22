//! v6 E1: the step language. Every Data step has a written form, `Page.Command(Prev, …)`, that reads back to exactly the
//! same step (`read_steps(&write_steps(s)) == s`). The commands, their arguments and defaults come from the guide
//! (`guide.rs`, and `guide_bank.rs` in MicroParquet), so the guide cannot fall behind the language.
//!
//! The language is a view of the saved step: an argument is a field of the step as the project file saves it, under the
//! same name. Values that the language leaves out are filled from the guide's defaults, never guessed.

pub mod complete;
pub mod complete_code;
pub mod polars_names;
pub mod dashboard_cmds;
pub mod guide;
#[cfg(feature = "banking")]
pub mod guide_bank;
pub mod guide_pages;
pub mod log;
pub mod measure_cmds;
pub mod kpi_cmds;
pub mod model_cmds;
pub mod model_measure_cmds;
pub mod pages;
pub mod pivot_cmds;
pub mod report_cmds;
pub mod record_page;
pub mod syntax;
pub mod visual_cmds;

use crate::models::TransformStep;
use guide::CommandGuide;
use serde_json::{Map, Value};
use syntax::{Call, Lit};

/// The banking step kinds and their commands. Both editions know these names, so a banking step that Pivotry keeps
/// untouched (it cannot run it) is written and read back as itself.
pub const BANK_STEPS: &[(&str, &str)] = &[
    ("MaturityBucket", "Bank.MaturityBucket"),
    ("RateBand", "Bank.RateBand"),
    ("RateShockSim", "Bank.RateShock"),
    ("FtpCurveMap", "Bank.FtpCurve"),
    ("BankingHygieneAudit", "Bank.HygieneAudit"),
    ("DurationAnalysis", "Bank.Duration"),
    ("LoanClassificationProvision", "Bank.ClassifyProvision"),
    ("LoanLimitUtilization", "Bank.LimitUtilisation"),
    ("IfrsEcl", "Bank.Ecl"),
    ("ClassifyOverdue", "Bank.ClassifyOverdue"),
];

/// The command for a step this app cannot read (saved by a newer version): it is kept as it was saved.
pub const UNAVAILABLE: &str = "Step.Unavailable";

/// The argument every command takes for a step that is turned off.
pub const OFF: &str = "off";

/// The table of the step before: the first argument of every command.
pub const PREV: &str = "Prev";

/// Every command of this edition.
pub fn commands() -> impl Iterator<Item = &'static CommandGuide> {
    let bank: &'static [CommandGuide] = {
        #[cfg(feature = "banking")]
        {
            guide_bank::BANK_COMMANDS
        }
        #[cfg(not(feature = "banking"))]
        {
            &[]
        }
    };
    guide::COMMANDS.iter().chain(bank.iter())
}

/// The command written `name` (`Table.Round`), if this edition has it.
pub fn command(name: &str) -> Option<&'static CommandGuide> {
    commands().find(|c| c.name == name)
}

fn literal(text: &str) -> Value {
    // The guide's defaults and fixed values are checked by the coverage test; a broken one reads as none.
    syntax::read_value(text).unwrap_or(Value::Null)
}

fn call_text(name: &str, args: &[String]) -> String {
    let mut all = vec![PREV.to_string()];
    all.extend(args.iter().cloned());
    format!("{name}({})", all.join(", "))
}

fn named(fields: &Map<String, Value>) -> Vec<String> {
    fields.iter().map(|(k, v)| format!("{k} = {}", syntax::write_value(v))).collect()
}

/// The written form of one step, on one line.
pub fn write_step(step: &TransformStep) -> String {
    let (inner, off) = match step {
        TransformStep::Skipped { step } => (step.inner(), true),
        s => (s, false),
    };
    let mut text = write_on(inner);
    if off {
        text.insert_str(text.len() - 1, &format!(", {OFF} = true"));
    }
    text
}

fn write_on(step: &TransformStep) -> String {
    if let TransformStep::Unavailable { kind, raw } = step {
        let bank = BANK_STEPS.iter().find(|(k, _)| k == kind).map(|(_, c)| *c);
        return match (bank, raw.get(kind.as_str()).and_then(Value::as_object)) {
            (Some(cmd), Some(fields)) => call_text(cmd, &named(fields)),
            _ => call_text(UNAVAILABLE, &[format!("kind = {}", syntax::write_value(&Value::String(kind.clone()))), format!("raw = {}", syntax::write_value(raw))]),
        };
    }
    let value = match serde_json::to_value(step) {
        Ok(v) => v,
        Err(e) => return format!("// This step could not be written: {e}"),
    };
    let Some((kind, Value::Object(fields))) = value.as_object().and_then(|m| m.iter().next()) else {
        return format!("// This step could not be written: {value}");
    };
    let Some(cmd) = commands().find(|c| c.kind == kind && c.fixed.iter().all(|(f, v)| fields.get(*f) == Some(&literal(v)))) else {
        return call_text(&format!("Table.{kind}"), &named(fields));
    };
    let mut args = Vec::new();
    let mut by_place = true;
    for (i, a) in cmd.args.iter().enumerate() {
        let default = a.default.map(literal);
        let value = fields.get(a.name);
        let left_out = match (&default, value) {
            (Some(_), None) => true,
            (Some(d), Some(v)) => d == v,
            (None, _) => false,
        };
        if left_out {
            by_place = false;
            continue;
        }
        let v = syntax::write_value(value.unwrap_or(&Value::Null));
        if by_place && i < cmd.by_place {
            args.push(v);
        } else {
            by_place = false;
            args.push(format!("{} = {v}", a.name));
        }
    }
    // a field the guide does not know is still written, so nothing is lost (the coverage test keeps this empty)
    for (k, v) in fields {
        if !cmd.args.iter().any(|a| a.name == k) && !cmd.fixed.iter().any(|(f, _)| f == k) {
            args.push(format!("{k} = {}", syntax::write_value(v)));
        }
    }
    call_text(cmd.name, &args)
}

/// The written form of steps, one per line.
pub fn write_steps(steps: &[TransformStep]) -> String {
    steps.iter().map(|s| write_step(s) + "\n").collect()
}

/// Reads written steps back. Stops at the first mistake, naming its line.
pub fn read_steps(text: &str) -> anyhow::Result<Vec<TransformStep>> {
    syntax::read_calls(text)?.iter().map(read_call).collect()
}

/// Reads exactly one written step.
pub fn read_step(text: &str) -> anyhow::Result<TransformStep> {
    let mut steps = read_steps(text)?;
    match steps.len() {
        1 => Ok(steps.remove(0)),
        0 => anyhow::bail!("There is no step in the text."),
        n => anyhow::bail!("There are {n} steps in the text; one was expected."),
    }
}

fn value_of(call: &Call, name: &str, lit: &Lit) -> anyhow::Result<Value> {
    match lit {
        Lit::Value(v) => Ok(v.clone()),
        Lit::Word(w) => anyhow::bail!("Line {}: {}: {name} = {w} is not a value. Put text in double quotes (\"{w}\").", call.line, call.command),
    }
}

pub(crate) fn read_call(call: &Call) -> anyhow::Result<TransformStep> {
    let (line, name) = (call.line, call.command.as_str());
    match call.args.first() {
        Some(a) if a.name.is_none() && a.value == Lit::Word(PREV.to_string()) => {}
        _ => anyhow::bail!("Line {line}: {name} must start with {PREV} (the table of the step before), e.g. {name}({PREV}, …)."),
    }
    let rest = &call.args[1..];
    let mut off = false;
    let mut given: Map<String, Value> = Map::new();
    let guide = command(name);
    let bank = BANK_STEPS.iter().find(|(_, c)| *c == name).map(|(k, _)| *k);
    if guide.is_none() && bank.is_none() && name != UNAVAILABLE {
        let near: Vec<&str> = commands().map(|c| c.name).filter(|c| c.eq_ignore_ascii_case(name)).collect();
        match near.first() {
            Some(n) => anyhow::bail!("Line {line}: there is no command {name}. Did you mean {n}?"),
            None => anyhow::bail!("Line {line}: there is no command {name}. The guide lists every command."),
        }
    }
    let arg_names: Vec<&str> = guide.map_or_else(Vec::new, |g| g.args.iter().map(|a| a.name).collect());
    let mut place = 0;
    let mut seen_named = false;
    for a in rest {
        seen_named |= a.name.is_some();
        let key = match &a.name {
            Some(n) => n.clone(),
            None => {
                if seen_named {
                    anyhow::bail!("Line {line}: {name}: values given by their place come before name = value.");
                }
                if guide.is_none() {
                    anyhow::bail!("Line {line}: {name} keeps a step this edition cannot run: give every argument as name = value.");
                }
                let Some(k) = arg_names.get(place) else {
                    anyhow::bail!("Line {line}: {name} has too many values given by their place. Give the rest as name = value.");
                };
                place += 1;
                k.to_string()
            }
        };
        if key == OFF {
            match value_of(call, OFF, &a.value)? {
                Value::Bool(b) => off = b,
                _ => anyhow::bail!("Line {line}: {name}: off is true or false."),
            }
            continue;
        }
        let v = value_of(call, &key, &a.value)?;
        if given.insert(key.clone(), v).is_some() {
            anyhow::bail!("Line {line}: {name}: {key} is given twice.");
        }
    }
    let step = match guide {
        Some(g) => {
            for k in given.keys() {
                if !g.args.iter().any(|a| a.name == k) {
                    let list: Vec<&str> = g.args.iter().map(|a| a.name).collect();
                    anyhow::bail!("Line {line}: {name} has no argument '{k}'. Its arguments: {}.", list.join(", "));
                }
            }
            for a in g.args {
                if !given.contains_key(a.name) {
                    match a.default {
                        Some(d) => {
                            given.insert(a.name.to_string(), literal(d));
                        }
                        None => anyhow::bail!("Line {line}: {name} needs {} ({}).", a.name, a.kind),
                    }
                }
            }
            for (f, v) in g.fixed {
                given.insert(f.to_string(), literal(v));
            }
            let mut wrapped = Map::new();
            wrapped.insert(g.kind.to_string(), Value::Object(given));
            let step: TransformStep = serde_json::from_value(Value::Object(wrapped)).map_err(|e| anyhow::anyhow!("Line {line}: {name}: {e}."))?;
            if step.is_unavailable() {
                anyhow::bail!("Line {line}: {name} cannot be read in this edition.");
            }
            step
        }
        None if name == UNAVAILABLE => {
            let kind = given.get("kind").and_then(Value::as_str).map(str::to_string);
            match (kind, given.get("raw")) {
                (Some(kind), Some(raw)) if given.len() == 2 => TransformStep::Unavailable { kind, raw: raw.clone() },
                _ => anyhow::bail!("Line {line}: {UNAVAILABLE} needs exactly kind = \"…\" and raw = … (it keeps a step saved by a newer version)."),
            }
        }
        None => {
            let kind = bank.unwrap_or_default();
            let mut raw = Map::new();
            raw.insert(kind.to_string(), Value::Object(given));
            TransformStep::Unavailable { kind: kind.to_string(), raw: Value::Object(raw) }
        }
    };
    Ok(if off { TransformStep::Skipped { step: Box::new(step) } } else { step })
}

/// The whole guide as plain text: the shared rules, then every command of this edition.
pub fn guide_text() -> String {
    let mut out = format!("{}\n\n", guide::GENERAL);
    for c in commands() {
        out.push_str(&guide::command_text(c));
        out.push('\n');
    }
    out.push_str(guide::PAGES_GENERAL);
    out.push_str("\n\n");
    for c in guide_pages::all_commands() {
        out.push_str(&guide::command_text(c));
        out.push('\n');
    }
    out
}
