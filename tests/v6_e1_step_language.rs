//! v6 E1: the step language reads back exactly what it writes, and the guide covers every step kind.

use micro_parquet::models::{step_kind_names, TransformStep};
use micro_parquet::steps_lang::{self, commands, guide, read_step, read_steps, write_step, write_steps};
use serde_json::Value;

/// Fields the project file leaves out while they hold their default (so an example may not show them).
const LEFT_OUT_WHEN_DEFAULT: &[(&str, &str)] = &[("PivotTable", "model_fields"), ("PivotTable", "layout"), ("PivotTable", "data_tab"), ("PivotTable", "display")];

fn saved(step: &TransformStep) -> Value {
    serde_json::to_value(step).expect("a step serialises")
}

fn round_trip(step: &TransformStep) {
    let text = write_step(step);
    assert!(!text.contains('\n'), "one line: {text}");
    let back = read_step(&text).unwrap_or_else(|e| panic!("{text}\n reads back: {e}"));
    assert_eq!(saved(&back), saved(step), "{text}");
    assert_eq!(write_step(&back), text, "written twice the same");
}

#[test]
fn e1_every_step_kind_has_a_command() {
    for kind in step_kind_names().iter().filter(|k| **k != "Skipped") {
        assert!(commands().any(|c| c.kind == *kind), "no command for the step kind {kind}: add it to the guide");
    }
    let mut names: Vec<&str> = commands().map(|c| c.name).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), commands().count(), "command names are unique");
}

#[test]
fn e1_guide_arguments_are_the_saved_fields_and_examples_read_back() {
    for c in commands() {
        assert!(!c.about.is_empty() && !c.errors.is_empty(), "{}: what it does and its errors", c.name);
        assert!(c.by_place <= c.args.len(), "{}", c.name);
        assert!(c.args.iter().all(|a| a.name != steps_lang::OFF && !a.about.is_empty() && !a.kind.is_empty()), "{}", c.name);
        for a in c.args {
            if let Some(d) = a.default {
                steps_lang::syntax::read_value(d).unwrap_or_else(|e| panic!("{}: default of {}: {e}", c.name, a.name));
            }
        }
        let step = read_step(c.example).unwrap_or_else(|e| panic!("{} example: {e}", c.name));
        assert_eq!(write_step(&step), c.example, "{}: the example is written the way the app writes it", c.name);
        let v = saved(&step);
        let fields = v.get(c.kind).and_then(Value::as_object).unwrap_or_else(|| panic!("{}: makes a {} step", c.name, c.kind));
        for k in fields.keys() {
            assert!(c.args.iter().any(|a| a.name == k) || c.fixed.iter().any(|(f, _)| f == k), "{}: saved field {k} has no argument in the guide", c.name);
        }
        for a in c.args {
            assert!(fields.contains_key(a.name) || LEFT_OUT_WHEN_DEFAULT.contains(&(c.kind, a.name)), "{}: argument {} is not a saved field", c.name, a.name);
        }
        let text = guide::command_text(c);
        assert!(text.starts_with(&format!("{}(Prev", c.name)) && text.contains(c.example), "{text}");
    }
}

fn steps_in(v: &Value, out: &mut Vec<Value>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                if let (true, Value::Array(items)) = (k == "steps", x) {
                    out.extend(items.iter().cloned());
                }
                steps_in(x, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|x| steps_in(x, out)),
        _ => {}
    }
}

#[test]
fn e1_every_saved_step_in_the_fixtures_reads_back_exactly() {
    let mut found = Vec::new();
    for entry in walkdir::WalkDir::new("tests/fixtures").into_iter().filter_map(Result::ok) {
        if entry.path().extension().is_some_and(|e| e == "pivlog") {
            let r = micro_parquet::steps_lang::log::load_recipe_file(entry.path()).unwrap_or_else(|e| panic!("{e:#}"));
            found.extend(r.steps.iter().map(|s| serde_json::to_value(s).expect("a step serialises")));
        }
        if entry.path().extension().is_some_and(|e| e == "json" || e == "mpproj") {
            if let Ok(v) = serde_json::from_str::<Value>(&std::fs::read_to_string(entry.path()).unwrap_or_default()) {
                steps_in(&v, &mut found);
            }
        }
    }
    let steps: Vec<TransformStep> = found.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
    assert!(steps.len() > 40, "fixtures give many steps: {}", steps.len());
    let mut kinds = std::collections::BTreeSet::new();
    for s in &steps {
        round_trip(s);
        kinds.insert(saved(s).as_object().and_then(|m| m.keys().next().cloned()).unwrap_or_default());
    }
    // the whole list at once, too
    let text = write_steps(&steps);
    let back = read_steps(&text).expect("the whole list reads back");
    assert_eq!(back.iter().map(saved).collect::<Vec<_>>(), steps.iter().map(saved).collect::<Vec<_>>());
    assert!(kinds.len() >= 10, "{kinds:?}");
}

#[test]
fn e1_off_steps_text_and_numbers_read_back() {
    let s = read_step(r#"Table.Sql(Prev, "SELECT \"a b\", 'x'\nFROM self -- é ✓ \t")"#).unwrap();
    round_trip(&s);
    round_trip(&TransformStep::Skipped { step: Box::new(s.clone()) });
    let off = read_step(r#"Table.Round(Prev, "Balance", 2, off = true)"#).unwrap();
    assert!(off.is_skipped());
    assert_eq!(write_step(&off), r#"Table.Round(Prev, "Balance", 2, off = true)"#);
    for n in ["0.1", "-0.5", "1e-7", "2099558191.43", "123456789012.125", "-0.0"] {
        let t = format!("Table.Pivot(Prev, values = [{{agg = \"Sum\", field = \"B\", weight_col = none}}], sort_by_value = {{descending = false, value_index = 0}}, rows = [\"{n}\"])");
        round_trip(&read_step(&t).unwrap());
    }
    let t = r#"Bank.Duration(Prev, bal_col = "Balance", rate_col = "Int Rate", mat_col = "Matdat", cutoff_date = "2026-06-30", compounding_freq = 4, shock_bps = -137.5, default_sight_years = 0.0833, side_col = none)"#;
    let d = read_step(t).unwrap();
    round_trip(&d);
    // a step saved by a newer version is kept as it was
    let u = TransformStep::Unavailable { kind: "Future".into(), raw: serde_json::json!({"Future": {"x": [1, 2.5, "a"]}}) };
    round_trip(&u);
    // places, names and defaults
    let a = read_step(r#"Table.AddMathColumn(Prev, "Cr", "Balance", "Div", "10000000")"#).unwrap();
    let b = read_step(r#"Table.AddMathColumn(Prev, op = "Div", left_col = "Balance", right_val_or_col = "10000000", new_col = "Cr", right_is_col = false)"#).unwrap();
    assert_eq!(saved(&a), saved(&b));
    // several lines with notes
    let many = read_steps("// #1 · Data\nTable.Round(Prev, \"A\", 0)\n\n// #2\nTable.RoundDown(Prev,\n  \"B\",\n  1)\n").unwrap();
    assert_eq!(many.len(), 2);
}

#[test]
fn e1_mistakes_are_named_with_their_line() {
    let err = |t: &str| read_steps(t).expect_err(t).to_string();
    assert_eq!(err("Table.Round(\"Balance\", 2)"), "Line 1: Table.Round must start with Prev (the table of the step before), e.g. Table.Round(Prev, …).");
    assert_eq!(err("\nTable.Rund(Prev, \"A\", 2)"), "Line 2: there is no command Table.Rund. The guide lists every command.");
    assert_eq!(err("table.round(Prev, \"A\", 2)"), "Line 1: there is no command table.round. Did you mean Table.Round?");
    assert_eq!(err("Table.Round(Prev, \"A\")"), "Line 1: Table.Round needs places (whole number 0 to 6).");
    assert_eq!(err("Table.Round(Prev, \"A\", 2, digits = 2)"), "Line 1: Table.Round has no argument 'digits'. Its arguments: column, places.");
    assert_eq!(err("Table.Round(Prev, \"A\", 2, 3)"), "Line 1: Table.Round has too many values given by their place. Give the rest as name = value.");
    assert_eq!(err("Table.Round(Prev, column = \"A\", 2)"), "Line 1: Table.Round: values given by their place come before name = value.");
    assert_eq!(err("Table.Round(Prev, Balance, 2)"), "Line 1: Table.Round: column = Balance is not a value. Put text in double quotes (\"Balance\").");
    assert_eq!(err("Table.Round(Prev, \"A, 2)"), "Line 1: a text is not closed: add the closing \" on the same line (write a line break inside text as \\n).");
    assert_eq!(err("Table.Round(Prev, \"A\", 2)\nTable.Round(Prev, \"A\", 1,000)"), "Line 2: '000' is not a number. Write numbers like 2, -0.5 or 2099558191.43 (no commas).");
    assert!(err("Table.Round(Prev, \"A\", \"two\")").starts_with("Line 1: Table.Round: invalid type"), "{}", err("Table.Round(Prev, \"A\", \"two\")"));
    assert!(err("Table.Filter(Prev, [{column = \"A\", op = \"Equal\"}])").contains("unknown variant `Equal`"));
    assert_eq!(err("Table.Round(Prev, \"A\", 2"), "Line 1: expected ')' to close Table.Round( … ), found the end of the text.");
}

#[test]
fn e1_banking_steps_keep_their_names_in_both_editions() {
    for (kind, cmd) in steps_lang::BANK_STEPS {
        #[cfg(feature = "banking")]
        {
            let c = steps_lang::command(cmd).unwrap_or_else(|| panic!("{cmd}"));
            assert_eq!(c.kind, *kind);
            assert!(c.by_place == 0 && c.args.iter().all(|a| a.default.is_none()), "{cmd}: written by name with no defaults, so Pivotry keeps it whole");
        }
        #[cfg(not(feature = "banking"))]
        {
            assert!(steps_lang::command(cmd).is_none() && !step_kind_names().contains(kind));
            let s = read_step(&format!("{cmd}(Prev, a = 1)")).unwrap();
            assert!(s.is_unavailable());
            round_trip(&s);
        }
    }
    #[cfg(feature = "banking")]
    assert_eq!(step_kind_names().iter().filter(|k| steps_lang::BANK_STEPS.iter().any(|(b, _)| b == *k)).count(), steps_lang::BANK_STEPS.len());
}

/// The guide is written out to docs/v6-step-guide.md from the code (MicroParquet has every command). UPDATE_GOLDEN=1 rewrites it.
#[cfg(feature = "banking")]
#[test]
fn e1_guide_file_is_current() {
    let text = format!("# Step language guide\n\nMade from the code by tests/v6_e1_step_language.rs (UPDATE_GOLDEN=1 rewrites it). Do not edit by hand.\n\n```text\n{}```\n", steps_lang::guide_text());
    let path = "docs/v6-step-guide.md";
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(path, &text).expect("write the guide");
    }
    assert_eq!(std::fs::read_to_string(path).unwrap_or_default(), text, "the guide changed: run with UPDATE_GOLDEN=1");
}
