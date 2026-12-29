//! v6 G3b: the Visuals page's commands: `Visual.Add`, `Visual.Edit`, `Visual.Delete`. A visual is a chart tab; its name is the tab's
//! name and its table is the table the chart reads. Every saved setting of the chart (`ChartSpec`) is an argument. See `record_page.rs`.

use super::record_page::{full, Entry, Kind};
use crate::charts::spec::ChartSpec;
use serde_json::{json, Map, Value};

pub const ADD: &str = "Visual.Add";
pub const EDIT: &str = "Visual.Edit";
pub const DELETE: &str = "Visual.Delete";

/// The settings of a new chart, as the project writes them (a setting that is left out of the file is added here).
pub fn defaults() -> Map<String, Value> {
    let spec: ChartSpec = serde_json::from_value(json!({})).unwrap_or_default();
    let mut m = match serde_json::to_value(spec) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    };
    for f in ["time", "category_model", "series_model", "facet_model", "forecast", "target", "python", "style"] {
        m.entry(f).or_insert(Value::Null);
    }
    for f in ["annotations", "value_models"] {
        m.entry(f).or_insert(json!([]));
    }
    for f in ["sort_ascending", "order_descending", "average_line", "trend", "bullet", "drill_expand"] {
        m.entry(f).or_insert(json!(false));
    }
    m
}

pub static KIND: Kind = Kind {
    page: "Visuals",
    add: ADD,
    edit: EDIT,
    delete: DELETE,
    name_arg: "name",
    group_arg: "table",
    group_about: "The table the chart reads (its tab name).",
    group_is_table: true,
    skip: &[],
    key_paths: &[],
    defaults,
    upsert: false,
    noun: "a visual (a chart)",
    notes: &[
        ("category", "column", "The column on the X axis (the groups)."),
        ("series", "column or none", "A second column that splits each group into series."),
        ("value", "column or none", "The column that is added up (none with agg = \"Count\")."),
        ("weight", "column or none", "The weight column of a weighted average."),
        ("agg", "\"Sum\", \"Count\", \"Average\", \"WeightedAvg\", \"Min\" or \"Max\"", "How the value is worked out for each group."),
        ("kind", "chart kind", "\"Bar\", \"Line\", \"Area\", \"Scatter\", \"Bubble\" and the others of the chart gallery."),
        ("order", "sort order", "The order of the groups by name: Natural, Tenor, Calendar, Ranges or a sort list. Not used with by_value."),
        ("order_descending", "true or false", "The order of the groups turned round: Z to A, or the end of the sort list first."),
        ("by_value", "true or false", "The groups by their value, largest first (smallest first with sort_ascending)."),
        ("top_n", "whole number", "How many groups are drawn (0: all)."),
        ("title", "text", "The chart's title; empty: the automatic one."),
        ("style", "\"ExecutiveClean\", \"DenseAnalytical\", \"EditorialMinimal\" or none", "v6 Q3: the Style Preset; the Visuals page draws the chart as the prototype does. None: the chart studio's look."),
        ("bullet", "true or false", "v6 Q3: a horizontal bar chart drawn as a bullet chart (a target tick on each bar: the second measure; without one the target or average line; without those the average of the bars)."),
        ("drill", "list of records", "The levels of the X axis, top first."),
        ("drill_path", "list of [level, value]", "The levels left behind: the value picked in each, or none for every value (Next level)."),
        ("drill_expand", "true or false", "v6 T6: Expand all: the level and the one below together, one bar per pair."),
        ("value_models", "list of records", "v6 T4: the values read from linked tables, as the Model page links them. Empty: all from the chart's own table."),
        ("python", "record or none", "v6 P3: a Python chart: {script = \"...\", tables = []}. The script draws with matplotlib or seaborn and ends with pivotry.show(fig); the settings above are then not used. Its last picture is kept in the project, not written here."),
    ],
    example_add: r#"Visual.Add("Balance by bucket", "Deposits", category = "Bucket", value = "Balance", agg = "Sum")"#,
    example_edit: r#"Visual.Edit("Balance by bucket", "Deposits", category = "Bucket", value = "Balance", agg = "Sum", horizontal = true)"#,
    example_delete: r#"Visual.Delete("Balance by bucket")"#,
    errors: &["No open table has that name, or two do.", "A column is not in the table, or a sum is asked of text.", "There is already a visual by that name (Add), or none (Edit, Delete)."],
};

/// The item for visual `name` that reads the table whose project key is `table_key`.
pub fn entry(name: &str, table_key: &str, spec: &ChartSpec) -> anyhow::Result<Entry> {
    if table_key.is_empty() {
        anyhow::bail!("The visual '{name}' has no table in the project (its table was closed). Reopen it first.");
    }
    match serde_json::to_value(spec)? {
        Value::Object(mut m) => {
            // v6 P3: a Python chart's last picture is the project's copy of what Python drew, not a setting
            if let Some(Value::Object(p)) = m.get_mut("python") {
                p.remove("last");
            }
            Ok(Entry { name: name.to_string(), group: table_key.to_string(), rec: full(&KIND, m) })
        }
        other => anyhow::bail!("A chart was saved as {other}, not a record."),
    }
}

/// The chart's settings an item stands for.
pub fn spec(e: &Entry) -> anyhow::Result<ChartSpec> {
    serde_json::from_value(Value::Object(e.rec.clone())).map_err(|er| anyhow::anyhow!("The visual \"{}\": {er}. The guide lists each setting's values.", e.name))
}
