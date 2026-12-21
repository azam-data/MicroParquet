//! v6 G3b: the Measures page's column, ratio and plan measures (the model's own, `NamedMeasure`) as commands: `Measure.Column`,
//! `Measure.Ratio` and `Measure.Plan`. Each sets the measure of that name (adds it, or replaces it in its place); `Measure.Delete`
//! removes any measure by name. Every saved setting is an argument. See `record_page.rs` and `measure_cmds.rs`.

use super::record_page::{full, Entry, Kind, ListState};
use crate::measures::NamedMeasure;
use serde_json::{json, Map, Value};

pub const COLUMN: &str = "Measure.Column";
pub const RATIO: &str = "Measure.Ratio";
pub const PLAN: &str = "Measure.Plan";
const DELETE: &str = "Measure.Delete";

fn defaults_of(kind: &str, extra: &[(&str, Value)]) -> Map<String, Value> {
    let rec: NamedMeasure = serde_json::from_value(json!({"kind": kind, "name": "", "tab": "", "plan_tab": "", "column": ""})).unwrap_or_else(|_| NamedMeasure::Base { name: String::new(), tab: String::new(), column: String::new(), aggregation: Default::default(), filters: Vec::new(), sign: Default::default(), weight: None });
    let mut m = match serde_json::to_value(rec) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    };
    for (k, v) in extra {
        m.entry(*k).or_insert(v.clone());
    }
    m
}

fn base() -> Map<String, Value> {
    defaults_of("Base", &[("filters", json!([])), ("weight", Value::Null)])
}
fn ratio() -> Map<String, Value> {
    let mut m = defaults_of("Ratio", &[("annualise", Value::Null)]);
    m.remove("column");
    m
}
fn plan() -> Map<String, Value> {
    defaults_of("Plan", &[])
}

macro_rules! kind {
    ($name:ident, $cmd:expr, $defaults:expr, $noun:literal, $skip:expr, $keys:expr, $notes:expr, $example:literal) => {
        pub static $name: Kind = Kind {
            page: "Measures",
            add: $cmd,
            edit: $cmd,
            delete: DELETE,
            name_arg: "name",
            group_arg: "table",
            group_about: "The data table the measure belongs to (its tab name).",
            group_is_table: true,
            skip: $skip,
            key_paths: $keys,
            defaults: $defaults,
            upsert: true,
            noun: $noun,
            notes: $notes,
            example_add: $example,
            example_edit: $example,
            example_delete: r#"Measure.Delete("Closing balance")"#,
            errors: &["No open table has that name, or two do.", "A column is not in the table.", "The name is taken by another measure."],
        };
    };
}

kind!(
    COLUMN_KIND,
    COLUMN,
    base,
    "a column measure (a column of the table, added up over time)",
    &["kind", "name", "tab"],
    &[],
    &[("column", "column", "The column it works on."), ("aggregation", "time aggregation name", "ClosingBalance, AverageBalance, TotalFlow, PeriodAmount, WAvgAtClosing, Count and the others the Measures dialog lists."), ("sign", "\"Plus\" or \"Minus\"", "Minus subtracts it in a ratio.")],
    r#"Measure.Column("Closing balance", "Deposits", column = "Balance", aggregation = "ClosingBalance")"#
);
kind!(
    RATIO_KIND,
    RATIO,
    ratio,
    "a ratio measure (one measure over others)",
    &["kind", "name", "tab"],
    &[],
    &[("numerator", "list of records {measure, sign}", "The measures added or subtracted on top."), ("denominator", "list of records {measure, sign}", "The measures added or subtracted below."), ("annualise", "\"Actual/365\", \"Actual/360\", \"Actual/Actual\" or none", "Annualise a flow ratio with this day count.")],
    r#"Measure.Ratio("Cost of funds", "Deposits", numerator = [{measure = "Interest paid", sign = "Plus"}], denominator = [{measure = "Closing balance", sign = "Plus"}])"#
);
kind!(
    PLAN_KIND,
    PLAN,
    plan,
    "a plan measure (a budget or target of a linked plan table)",
    &["kind", "name", "tab"],
    &[&["plan_tab"]],
    &[("plan_tab", "table name", "The plan table (its tab name), linked in the Model."), ("column", "column", "The plan table's amount column."), ("show", "\"Plan\", \"Variance\" or \"PercentAchieved\"", "What it shows."), ("actual", "text", "The measure the plan is set against (blank: the plan alone).")],
    r#"Measure.Plan("Budget", "Deposits", plan_tab = "Budget", column = "Amount", show = "Plan")"#
);

/// The three kinds, in the order the page keeps its model measures (columns, ratios, then plans).
pub fn kinds() -> [&'static Kind; 3] {
    [&COLUMN_KIND, &RATIO_KIND, &PLAN_KIND]
}

/// The kind of a model measure's command, if `command` is one.
pub fn kind_of_command(command: &str) -> Option<&'static Kind> {
    kinds().into_iter().find(|k| k.add == command)
}

fn variant(m: &NamedMeasure) -> usize {
    match m {
        NamedMeasure::Base { .. } => 0,
        NamedMeasure::Ratio { .. } => 1,
        NamedMeasure::Plan { .. } => 2,
    }
}

/// The measures in the order the page keeps them: column measures, ratio measures, plan measures, each in its own order.
pub fn sorted(mut v: Vec<NamedMeasure>) -> Vec<NamedMeasure> {
    v.sort_by_key(variant);
    v
}

/// The items of the model measures of kind `i` (0, 1 or 2).
pub fn entries(measures: &[NamedMeasure], i: usize) -> anyhow::Result<ListState> {
    let k = kinds()[i];
    let mut items = Vec::new();
    for m in measures.iter().filter(|m| variant(m) == i) {
        let Value::Object(mut rec) = serde_json::to_value(m)? else { anyhow::bail!("A measure was saved as something that is not a record.") };
        let (name, group) = (m.name().to_string(), m.tab().to_string());
        for f in k.skip {
            rec.remove(*f);
        }
        items.push(Entry { name, group, rec: full(k, rec) });
    }
    Ok(ListState { items })
}

/// The measures the items of kind `i` stand for.
pub fn measures_of(s: &ListState, i: usize) -> anyhow::Result<Vec<NamedMeasure>> {
    let word = ["Base", "Ratio", "Plan"][i];
    s.items
        .iter()
        .map(|e| {
            let mut m = e.rec.clone();
            m.insert("kind".into(), json!(word));
            m.insert("name".into(), json!(e.name));
            m.insert("tab".into(), json!(e.group));
            serde_json::from_value(Value::Object(m)).map_err(|er| anyhow::anyhow!("The measure [{}]: {er}. The guide lists each setting's values.", e.name))
        })
        .collect()
}
