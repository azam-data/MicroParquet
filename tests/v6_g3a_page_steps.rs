//! v6 G3a: the Model and Measures pages as written commands, and the Data steps Upper / Lower, Trim, AddColumn (formula)
//! and Check.Total. The rules: a page's state written and read back is the same state; the commands of a change, run on the
//! state before, give exactly the state after; every guide example reads; mistakes are refused with their line.

use micro_parquet::dates::{CalendarSettings, Weekday};
use micro_parquet::measures::{MeasureKind, MeasureMeta, RagBand, ScaleUnit, ValueFormat};
use micro_parquet::model::{AsOf, KeyPair, Link, SavedFormulaMeasure};
use micro_parquet::models::TransformStep;
use micro_parquet::steps_lang::guide_pages::{self as gp, PAGE_COMMANDS};
use micro_parquet::steps_lang::measure_cmds::{self as mc, MeasuresState};
use micro_parquet::steps_lang::model_cmds::{self as mo, ModelState};
use micro_parquet::steps_lang::pages::{pending_id, Names};
use micro_parquet::steps_lang::{log, syntax};
use micro_parquet::text_steps::TextCase;
use polars::prelude::*;

fn names() -> Names {
    Names::new(vec![("Deposits".into(), Some("t1".into()), 1), ("Branches".into(), Some("t2".into()), 2), ("Products".into(), Some("t3".into()), 3), ("Loans".into(), None, 4)])
}

fn link(d: &str, l: &str, key: &str) -> Link {
    Link { data_tab: d.into(), lookup_tab: l.into(), keys: vec![KeyPair { data: key.into(), lookup: format!("{key}_Code") }], unmatched_value: None }
}

fn model(links: Vec<Link>, as_of: AsOf, calendar: Option<CalendarSettings>) -> ModelState {
    ModelState { links, as_of, calendar, plans: Vec::new(), column_kinds: Vec::new() }
}

fn run_model(before: &ModelState, lines: &[String]) -> ModelState {
    let mut s = before.clone();
    for c in syntax::read_calls(&lines.join("\n")).expect("reads") {
        mo::apply(&mut s, &c, &names()).unwrap_or_else(|e| panic!("{e:#}\n{lines:?}"));
    }
    s
}

fn exact_model(before: &ModelState, after: &ModelState) {
    let lines = mo::diff(before, after, &names()).expect("written");
    assert_eq!(&run_model(before, &lines), after, "the commands {lines:?} do not give the state after");
    let text = mo::write_state(after, &names()).expect("written");
    let calls = syntax::read_calls(&text).expect("reads");
    assert_eq!(&mo::read_state(&calls, after.calendar, &names()).expect("reads"), after, "{text}");
}

#[test]
fn g3a_model_changes_are_written_as_commands_that_give_exactly_the_change() {
    let cal = Some(CalendarSettings::default());
    let a = model(vec![link("t1", "t2", "Branch"), link("t1", "t3", "Product")], AsOf::Latest, cal);
    let mut edited = a.clone();
    edited.links[0].keys.push(KeyPair { data: "Region".into(), lookup: "Region".into() });
    edited.links[0].unmatched_value = Some("Balance".into());
    let lines = mo::diff(&a, &edited, &names()).expect("written");
    assert_eq!(lines, [r#"Model.EditLink("Deposits", "Branches", keys = [{data = "Branch", lookup = "Branch_Code"}, {data = "Region", lookup = "Region"}], unmatched_value = "Balance")"#]);
    exact_model(&a, &edited);
    // added first, removed, moved to other tables in its place, and the as-of date and the fiscal year
    let mut b = model(vec![link("t3", "t2", "Branch"), link("t1", "t3", "Product")], AsOf::Date("2026-12-31".into()), Some(CalendarSettings { fy_start_month: 7, week_start: Weekday::Sun }));
    exact_model(&a, &b);
    let lines = mo::diff(&a, &b, &names()).expect("written");
    assert!(lines.contains(&r#"Model.AsOf("31/12/2026")"#.to_string()) && lines.contains(&r#"Model.Calendar(year_starts = "July", week_starts = "Sunday")"#.to_string()), "{lines:?}");
    b.links.insert(0, link("t1", "t2", "Branch"));
    exact_model(&a, &b);
    exact_model(&b, &a);
    exact_model(&a, &model(vec![], AsOf::Latest, cal));
    exact_model(&model(vec![], AsOf::Latest, cal), &a);
    // links in another order: every link is removed and added again, so the order is still exact
    let swapped = model(vec![a.links[1].clone(), a.links[0].clone()], AsOf::Latest, cal);
    exact_model(&a, &swapped);
    // a table with no project key yet is named by its tab name and gets a stand-in key until the app gives it one
    let s = run_model(&model(vec![], AsOf::Latest, None), &[r#"Model.Link("Loans", "Branches", keys = [{data = "Branch", lookup = "Branch_Code"}])"#.to_string()]);
    assert_eq!(pending_id(&s.links[0].data_tab), Some(4));
    // the calendar is turned on and off in its dialog, never by a command
    let e = mo::diff(&model(vec![], AsOf::Latest, None), &model(vec![], AsOf::Latest, cal), &names()).expect_err("refused");
    assert!(format!("{e:#}").contains("Calendar set-up"), "{e:#}");
}

#[test]
fn g3a_model_mistakes_are_refused_with_their_line() {
    let base = model(vec![link("t1", "t2", "Branch")], AsOf::Latest, None);
    for (line, want) in [
        (r#"Model.Link("Deposits", "Branches", keys = [{data = "A", lookup = "B"}])"#, "already linked"),
        (r#"Model.Link("Deposits", "Nowhere", keys = [{data = "A", lookup = "B"}])"#, "no open table is named \"Nowhere\""),
        (r#"Model.RemoveLink("Deposits", "Products")"#, "not linked"),
        (r#"Model.Link("Deposits", "Products")"#, "needs keys"),
        (r#"Model.Link("Deposits", "Products", keys = ["Branch"])"#, "keys must be a list of records"),
        (r#"Model.AsOf("31st of May")"#, "Model.AsOf"),
        (r#"Model.Calendar(year_starts = "July")"#, "no calendar yet"),
        (r#"Model.Link("Deposits", "Products", keys = [{data = "A", lookup = "B"}], colour = "red")"#, "has no argument colour"),
    ] {
        let calls = syntax::read_calls(&format!("// a note\n{line}")).expect("reads");
        let mut s = base.clone();
        let e = format!("{:#}", mo::apply(&mut s, &calls[0], &names()).expect_err(line));
        assert!(e.contains(want) && e.starts_with("Line 2"), "{line}: {e}");
    }
    let cal = model(vec![], AsOf::Latest, Some(CalendarSettings::default()));
    for (line, want) in [(r#"Model.Calendar(year_starts = "Julember")"#, "not a month"), (r#"Model.Calendar(week_starts = "Funday")"#, "not a day")] {
        let calls = syntax::read_calls(line).expect("reads");
        let e = format!("{:#}", mo::apply(&mut cal.clone(), &calls[0], &names()).expect_err(line));
        assert!(e.contains(want), "{e}");
    }
}

fn measure(name: &str, formula: &str, meta: MeasureMeta) -> SavedFormulaMeasure {
    SavedFormulaMeasure { name: name.into(), formula: formula.into(), meta }
}

fn exact_measures(before: &MeasuresState, after: &MeasuresState) {
    let lines = mc::diff(before, after, &names()).expect("written");
    let mut s = before.clone();
    for c in syntax::read_calls(&lines.join("\n")).expect("reads") {
        mc::apply(&mut s, &c, &names()).unwrap_or_else(|e| panic!("{e:#}\n{lines:?}"));
    }
    assert_eq!(&s, after, "the commands {lines:?} do not give the state after");
    let text = mc::write_state(after, &names()).expect("written");
    assert_eq!(&mc::read_state(&syntax::read_calls(&text).expect("reads"), &names()).expect("reads"), after, "{text}");
}

#[test]
fn g3a_measures_changes_are_written_as_commands_that_give_exactly_the_change() {
    let stock = MeasureMeta { kind: MeasureKind::Stock, format: ValueFormat::Currency, scale: ScaleUnit::Auto, folder: Some("Balances".into()), date_column: Some("Report_Date".into()), ..MeasureMeta::default() };
    let a = MeasuresState { model: Vec::new(), formulas: vec![measure("Closing balance", "SUM(Deposits[Balance])", stock.clone()), measure("Accounts", "COUNTROWS(Deposits)", MeasureMeta::default())], meta: Default::default() };
    let text = mc::write_state(&a, &names()).expect("written");
    assert!(text.starts_with(r#"Measure.Add("Closing balance", "SUM(Deposits[Balance])", folder = "Balances", kind = "Stock", date_column = "Report_Date", format = "Currency", scale = "Auto")"#), "{text}");
    assert!(text.contains("Measure.Add(\"Accounts\", \"COUNTROWS(Deposits)\")\n"), "defaults are left out: {text}");
    exact_measures(&MeasuresState::default(), &a);
    // a rename in place, with a new formula and settings
    let mut b = a.clone();
    b.formulas[0] = measure("Balance (closing)", "SUM(Deposits[Balance]) / 1", MeasureMeta { decimals: 0, target_band: Some(RagBand { red_threshold: 1.0, green_threshold: 2.5, higher_is_better: true }), ..stock.clone() });
    let lines = mc::diff(&a, &b, &names()).expect("written");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with(r#"Measure.Edit("Closing balance", "SUM(Deposits[Balance]) / 1", new_name = "Balance (closing)""#), "{}", lines[0]);
    exact_measures(&a, &b);
    // a delete in the middle, an add at the front, settings of a model measure set and taken off, a new order
    let mut c = a.clone();
    c.formulas.remove(0);
    c.formulas.insert(0, measure("Average rate", "AVERAGE(Deposits[Rate])", MeasureMeta { kind: MeasureKind::Ratio, time_presets: vec![micro_parquet::measures::TimePreset::Ytd], ..MeasureMeta::default() }));
    c.meta.insert("Total balance".into(), MeasureMeta { folder: Some("Model".into()), format: ValueFormat::Percent, ..MeasureMeta::default() });
    exact_measures(&a, &c);
    exact_measures(&c, &a);
    let swapped = MeasuresState { model: Vec::new(), formulas: vec![a.formulas[1].clone(), a.formulas[0].clone()], meta: Default::default() };
    exact_measures(&a, &swapped);
    let lines = mc::diff(&c, &a, &names()).expect("written");
    assert!(lines.contains(&r#"Measure.Meta("Total balance")"#.to_string()), "all left out takes the settings off: {lines:?}");
}

#[test]
fn g3a_measures_check_names_the_first_mistake() {
    let ok = MeasuresState { model: Vec::new(), formulas: vec![measure("Total", "SUM(Deposits[Balance])", MeasureMeta::default()), measure("Twice", "[Total] * 2", MeasureMeta::default())], meta: Default::default() };
    assert_eq!(mc::check(&ok), Ok(()));
    let mut bad = ok.clone();
    bad.formulas[1].formula = "[Total] *".into();
    assert!(mc::check(&bad).expect_err("refused").contains("syntax error"));
    bad.formulas[1].formula = "[Nope] * 2".into();
    assert!(mc::check(&bad).expect_err("refused").contains("no measure by that name"));
    bad.formulas[1].formula = "[Twice] * 2".into();
    assert!(mc::check(&bad).expect_err("refused").contains("uses itself"));
    let mut meta = ok.clone();
    meta.meta.insert("Ghost".into(), MeasureMeta { folder: Some("X".into()), ..MeasureMeta::default() });
    assert!(mc::check(&meta).expect_err("refused").contains("Measure.Meta(\"Ghost\")"));
    let mut with_ghost = meta.clone();
    with_ghost.model.push(micro_parquet::measures::NamedMeasure::Base { name: "Ghost".into(), tab: "t1".into(), column: "Balance".into(), aggregation: micro_parquet::models::TimeAgg::ClosingBalance, filters: Vec::new(), sign: Default::default(), weight: None });
    assert_eq!(mc::check(&with_ghost), Ok(()));
    let mut twice = ok.clone();
    twice.formulas[1].name = "Total".into();
    assert!(mc::check(&twice).is_err(), "a name taken twice");
}

#[test]
fn g3a_every_page_command_example_reads_and_its_defaults_are_the_saved_defaults() {
    let start = model(vec![link("t1", "t2", "Branch")], AsOf::Latest, Some(CalendarSettings::default()));
    for c in PAGE_COMMANDS {
        if [gp::MODEL_PLAN, gp::MODEL_EDIT_PLAN, gp::MODEL_REMOVE_PLAN, gp::MODEL_COLUMN_KIND].contains(&c.name) {
            continue; // G3b: tests/v6_g3b_page_steps.rs
        }
        let calls = syntax::read_calls(c.example).expect(c.name);
        assert_eq!((calls.len(), calls[0].command.as_str()), (1, c.name), "{}", c.example);
        match c.kind {
            "Model" => {
                let mut s = if c.name == gp::MODEL_LINK { model(vec![], AsOf::Latest, None) } else { start.clone() };
                mo::apply(&mut s, &calls[0], &names()).unwrap_or_else(|e| panic!("{}: {e:#}", c.example));
            }
            "Measures" => {
                let mut s = MeasuresState { model: Vec::new(), formulas: vec![measure("Closing balance", "SUM(X[Y])", MeasureMeta::default())], meta: Default::default() };
                if c.name == gp::MEASURE_ADD {
                    s.formulas.clear();
                }
                mc::apply(&mut s, &calls[0], &names()).unwrap_or_else(|e| panic!("{}: {e:#}", c.example));
            }
            other => panic!("{other} has no reader"),
        }
    }
    // a measure's settings: every saved field is an argument of Add and Edit, with the new measure's value as its default
    let saved = serde_json::to_value(MeasureMeta { date_column: Some("D".into()), ..MeasureMeta::default() }).expect("json");
    let defaults = serde_json::to_value(MeasureMeta::default()).expect("json");
    for name in [gp::MEASURE_ADD, gp::MEASURE_EDIT, gp::MEASURE_META] {
        let g = gp::page_command(name).expect(name);
        for (field, _) in saved.as_object().expect("record") {
            let Some(a) = g.args.iter().find(|a| a.name == field) else {
                assert!(name == gp::MEASURE_META && ["kind", "date_column", "across_dates"].contains(&field.as_str()), "{name} lacks {field}");
                continue;
            };
            let d = syntax::read_value(a.default.expect("a default")).expect("reads");
            assert_eq!(&d, defaults.get(field).unwrap_or(&serde_json::Value::Null), "{name}: {field}");
        }
    }
}

#[test]
fn g3a_the_log_reads_page_commands_anywhere_and_a_recipe_refuses_them() {
    let text = "Model.AsOf(\"latest\")\nData.Table(\"Deposits\")\nTable.Round(Prev, \"Balance\", 2)\nMeasure.Delete(\"X\")\n";
    let l = log::read_log(text, false).expect("reads");
    assert_eq!(l.sections.len(), 1);
    assert_eq!(l.sections[0].recipe.steps.len(), 1);
    assert_eq!((l.pages["Model"].len(), l.pages["Measures"].len()), (1, 1));
    let e = format!("{:#}", log::read_sections(text, false).expect_err("a recipe holds only steps"));
    assert!(e.starts_with("Line 1: Model.AsOf is a command of the Model page"), "{e}");
    let shown = log::write_log(&[], &[("Model", "Model.AsOf(\"latest\")\n".to_string()), ("Measures", String::new())], &[], Some("Model"), false);
    assert_eq!(shown, "// The Model page as it is now. Apply changes makes the page match these lines.\nModel.AsOf(\"latest\")\n");
}

fn frame() -> LazyFrame {
    df!(
        "Counterparty" => &["  acme   ltd ", "Beta\tCorp", "gamma"],
        "Rate_Pct" => &[9.5, 8.0, 7.25],
        "Cost_Of_Funds" => &[6.0, 6.5, 5.0],
        "Balance" => &[1_000.25, 2_000.5, 3_000.0]
    )
    .expect("frame")
    .lazy()
}

fn run(steps: &[TransformStep]) -> anyhow::Result<DataFrame> {
    Ok(micro_parquet::engine::apply_steps_to(frame(), steps)?.collect()?)
}

#[test]
fn g3a_upper_trim_formula_column_and_check_total_run_as_the_guide_says() {
    let steps = micro_parquet::steps_lang::read_steps(
        "Table.Trim(Prev, [\"Counterparty\"])\nText.Upper(Prev, [\"Counterparty\"])\nTable.AddColumn(Prev, \"Spread_Bps\", \"(Rate_Pct - Cost_Of_Funds) * 100\")\nCheck.Total(Prev, \"Balance\", 6000.75)\n",
    )
    .expect("reads");
    assert!(matches!(&steps[1], TransformStep::ChangeCase { case: TextCase::Upper, .. }));
    assert!(matches!(&steps[3], TransformStep::CheckTotal { tolerance, .. } if *tolerance == micro_parquet::text_steps::DEFAULT_TOLERANCE));
    let df = run(&steps).expect("runs");
    let names: Vec<Option<&str>> = df.column("Counterparty").unwrap().str().unwrap().into_iter().collect();
    assert_eq!(names, [Some("ACME LTD"), Some("BETA CORP"), Some("GAMMA")]);
    let spread: Vec<Option<f64>> = df.column("Spread_Bps").unwrap().f64().unwrap().into_iter().collect();
    assert_eq!(spread, [Some(350.0), Some(150.0), Some(225.0)]);
    assert_eq!(df.height(), 3, "Check.Total passes the table on unchanged");
    // the total is off by more than the allowed difference: the steps stop and say by how much
    let e = format!("{:#}", run(&[TransformStep::CheckTotal { column: "Balance".into(), expected: 6000.0, tolerance: 0.005 }]).expect_err("stops"));
    assert!(e.contains("the total of 'Balance' is 6,000.75, not 6,000.00 (a difference of 0.75)"), "{e}");
    for (step, want) in [
        (TransformStep::ChangeCase { columns: vec!["Balance".into()], case: TextCase::Lower }, "not text"),
        (TransformStep::TrimText { columns: vec!["Nope".into()] }, "does not exist"),
        (TransformStep::FormulaColumn { new_col: "Balance".into(), formula: "1".into() }, "already has a column 'Balance'"),
        (TransformStep::FormulaColumn { new_col: "X".into(), formula: "Nope * 2".into() }, "not in the table at this step"),
        (TransformStep::CheckTotal { column: "Counterparty".into(), expected: 0.0, tolerance: 0.005 }, "not numbers"),
    ] {
        let e = format!("{:#}", run(&[step]).expect_err(want));
        assert!(e.contains(want), "{want}: {e}");
    }
    // every text column when none is listed
    let df = run(&[TransformStep::ChangeCase { columns: vec![], case: TextCase::Lower }]).expect("runs");
    assert_eq!(df.column("Counterparty").unwrap().str().unwrap().get(1), Some("beta\tcorp"));
}
