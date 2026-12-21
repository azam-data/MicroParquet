//! v6 G3b: the KPIs page's commands: `Kpi.Add`, `Kpi.Edit`, `Kpi.Delete`. A card is a KPI item of the dashboard: its name is its title
//! and its group the dashboard page it is on. Every saved setting of the card (`KpiSpec`) is an argument. See `record_page.rs`.

use super::record_page::{full, Entry, Kind};
use crate::kpi::KpiSpec;
use serde_json::{json, Map, Value};

pub const ADD: &str = "Kpi.Add";
pub const EDIT: &str = "Kpi.Edit";
pub const DELETE: &str = "Kpi.Delete";

/// The settings of a new card, as the project writes them (a setting that is left out of the file is added here).
pub fn defaults() -> Map<String, Value> {
    let spec: KpiSpec = serde_json::from_value(json!({})).unwrap_or_default();
    let mut m = match serde_json::to_value(spec) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    };
    m.entry("closing_on").or_insert(Value::Null);
    m
}

pub static KIND: Kind = Kind {
    page: "KPIs",
    add: ADD,
    edit: EDIT,
    delete: DELETE,
    name_arg: "title",
    group_arg: "page",
    group_about: "The dashboard page the card is on (its title). The dashboard and its first page are made when there are none.",
    group_is_table: false,
    skip: &["title"],
    key_paths: &[&["source", "Value", "tab"]],
    defaults,
    upsert: false,
    noun: "a KPI card",
    notes: &[
        ("source", "{Measure = \"name\"} or {Value = {tab, value}}", "What the card shows: a measure of the model, or a time value of a column of a table (tab is its tab name)."),
        ("unit", "\"Auto\", \"Crore\", \"Lakh\", \"Million\", \"Absolute\", \"Percent\", \"Thousand\", \"Billion\", \"Pp\" or \"AsIs\"", "The unit the number is shown in."),
        ("decimals", "whole number", "Decimal places shown."),
        ("compare", "\"None\" or a comparison", "What the change line compares with."),
        ("target", "record or none", "A target with red / amber / green bands."),
    ],
    example_add: r#"Kpi.Add("Total deposits", "Page 1", source = {Measure = "Closing balance"}, unit = "Crore", decimals = 1)"#,
    example_edit: r#"Kpi.Edit("Total deposits", "Page 1", source = {Measure = "Closing balance"}, unit = "Lakh")"#,
    example_delete: r#"Kpi.Delete("Total deposits")"#,
    errors: &["The dashboard page has no such title.", "The measure is not in the model.", "There is already a card by that title (Add), or none (Edit, Delete)."],
};

/// The item for the card titled `title` on dashboard page `page`.
pub fn entry(title: &str, page: &str, spec: &KpiSpec) -> anyhow::Result<Entry> {
    match serde_json::to_value(spec)? {
        Value::Object(m) => Ok(Entry { name: title.to_string(), group: page.to_string(), rec: full(&KIND, m) }),
        other => anyhow::bail!("A card was saved as {other}, not a record."),
    }
}

/// The card's settings an item stands for.
pub fn spec(e: &Entry) -> anyhow::Result<KpiSpec> {
    let mut m = e.rec.clone();
    m.insert("title".into(), Value::String(e.name.clone()));
    serde_json::from_value(Value::Object(m)).map_err(|er| anyhow::anyhow!("The card \"{}\": {er}. The guide lists each setting's values.", e.name))
}
