//! v6 G3b: the Pivots page's commands: `Pivot.Add`, `Pivot.Edit`, `Pivot.Delete`. A pivot is a tab; its name is the tab's name and
//! its table is the data table it was made on. Every saved setting of the pivot (`PivotSpec`) is an argument. See `record_page.rs`.

use super::record_page::{full, Entry, Kind};
use crate::models::PivotSpec;
use serde_json::{json, Map, Value};

pub const ADD: &str = "Pivot.Add";
pub const EDIT: &str = "Pivot.Edit";
pub const DELETE: &str = "Pivot.Delete";

/// The settings of a new pivot, as the project writes them (a setting that is left out of the file is added here).
pub fn defaults() -> Map<String, Value> {
    let spec: PivotSpec = serde_json::from_value(json!({})).unwrap_or_default();
    let mut m = match serde_json::to_value(spec) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    };
    m.insert("model_fields".into(), json!([]));
    m.insert("layout".into(), json!("SideBySide"));
    m.insert("display".into(), serde_json::to_value(crate::models::PivotDisplay::default()).unwrap_or_default());
    m
}

pub static KIND: Kind = Kind {
    page: "Pivots",
    add: ADD,
    edit: EDIT,
    delete: DELETE,
    name_arg: "name",
    group_arg: "table",
    group_about: "The data table the pivot is made on (its tab name).",
    group_is_table: true,
    skip: &["data_tab"],
    key_paths: &[],
    defaults,
    upsert: false,
    noun: "a pivot table",
    notes: &[
        ("rows", "list of fields", "The fields down the side, outer first."),
        ("columns", "list of fields", "The fields across the top."),
        ("values", "list of records {field, agg, weight_col, look}", "What is worked out: agg is \"Sum\", \"Count\", \"CountDistinct\", \"Average\", \"Min\", \"Max\", \"WeightedAvg\" (needs weight_col) or \"Formula\" (field is a formula measure). look (optional) is {show_as, scale, decimals}."),
        ("filters", "list of records {field, values}", "Only rows whose field is one of values are used (none: a blank)."),
        ("row_totals", "true or false", "The Total column."),
        ("column_totals", "true or false", "The Grand total row."),
        ("layout", "\"SideBySide\", \"Outline\" or {Nested = {blank_line_after_group = false}}", "How the pivot is shown."),
        ("display", "record {totals_top, hide_repeats, data_bars, heatmap, sparklines, spark_field, collapsed}", "What the Pivots page draws on the numbers."),
    ],
    example_add: r#"Pivot.Add("Balance by bucket", "Deposits", rows = ["Bucket"], values = [{field = "Balance", agg = "Sum", weight_col = none}])"#,
    example_edit: r#"Pivot.Edit("Balance by bucket", "Deposits", rows = ["Bucket", "Branch"], values = [{field = "Balance", agg = "Sum", weight_col = none}], new_name = "Balance by bucket and branch")"#,
    example_delete: r#"Pivot.Delete("Balance by bucket")"#,
    errors: &["No open table has that name, or two do.", "A field is not a column of the table, or a sum is asked of text.", "There is already a pivot by that name (Add), or none (Edit, Delete)."],
};

fn to_map(v: Value) -> anyhow::Result<Map<String, Value>> {
    match v {
        Value::Object(m) => Ok(m),
        other => anyhow::bail!("A pivot was saved as {other}, not a record."),
    }
}

/// The item for pivot `name` made on the table whose project key is `spec.data_tab`.
pub fn entry(name: &str, spec: &PivotSpec) -> anyhow::Result<Entry> {
    if spec.data_tab.is_empty() {
        anyhow::bail!("The pivot '{name}' has no table in the project (it was made on a file that is not a project table). Save the project first.");
    }
    Ok(Entry { name: name.to_string(), group: spec.data_tab.clone(), rec: full(&KIND, to_map(serde_json::to_value(spec)?)?) })
}

/// The pivot's settings an item stands for.
pub fn spec(e: &Entry) -> anyhow::Result<PivotSpec> {
    let mut m = e.rec.clone();
    m.insert("data_tab".into(), Value::String(e.group.clone()));
    serde_json::from_value(Value::Object(m)).map_err(|er| anyhow::anyhow!("The pivot \"{}\": {er}. The guide lists each setting's values.", e.name))
}
