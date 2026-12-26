//! Compares what the model's commands did with what the right answer does. It compares results, not wording: any commands that
//! give the same rows, or the same pivot, chart, card or measure, are right.

use crate::tasks::{Rows, Task};
use crate::world::{cell, plain, Outcome, Pages, World};
use micro_parquet::steps_lang::record_page::{Kind, ListState};
use micro_parquet::steps_lang::{kpi_cmds, pivot_cmds, visual_cmds};
use polars::prelude::DataFrame;
use serde_json::Value;

/// Settings that change only how something looks. A model that adds one nobody asked for is not marked wrong.
const LOOKS: &[&str] = &["title", "subtitle", "footnote", "takeaway", "style", "labels", "text_size", "display", "decimals", "size", "top_n", "sort_by_value", "field_orders", "order", "by_value", "sort_ascending", "category_part", "time", "sparkline", "layout"];

/// The frame as text rows, columns in name order.
fn rows(df: &DataFrame, ordered: bool) -> anyhow::Result<(Vec<String>, Vec<String>)> {
    let mut names: Vec<String> = df.get_column_names().iter().map(|c| c.to_string()).collect();
    names.sort();
    let cols = names.iter().map(|n| df.column(n)).collect::<Result<Vec<_>, _>>()?;
    let mut out = Vec::with_capacity(df.height());
    for i in 0..df.height() {
        let mut line = Vec::with_capacity(cols.len());
        for c in &cols {
            line.push(cell(&c.get(i)?));
        }
        out.push(line.join("\u{1f}"));
    }
    if !ordered {
        out.sort();
    }
    Ok((names, out))
}

fn frames(got: &DataFrame, want: &DataFrame, how: Rows) -> anyhow::Result<Option<String>> {
    let ordered = how == Rows::InOrder;
    let ((gn, gr), (wn, wr)) = (rows(got, ordered)?, rows(want, ordered)?);
    if gn != wn {
        return Ok(Some(format!("the columns are {} instead of {}", gn.join(", "), wn.join(", "))));
    }
    if how == Rows::ColumnsInOrder && got.get_column_names() != want.get_column_names() {
        return Ok(Some("the columns are in another order".into()));
    }
    if gr.len() != wr.len() {
        return Ok(Some(format!("{} rows instead of {}", gr.len(), wr.len())));
    }
    if gr != wr {
        let n = gr.iter().zip(&wr).filter(|(a, b)| a != b).count();
        return Ok(Some(format!("{n} of {} rows differ", wr.len())));
    }
    Ok(None)
}

/// The lists inside `v` put in one order.
fn sorted(v: &Value) -> Value {
    match v {
        Value::Array(a) => {
            let mut a: Vec<Value> = a.iter().map(sorted).collect();
            a.sort_by_key(Value::to_string);
            Value::Array(a)
        }
        Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), sorted(v))).collect()),
        other => other.clone(),
    }
}

fn list(k: &Kind, got: &ListState, want: &ListState) -> Option<String> {
    let names = |s: &ListState| {
        let mut v: Vec<String> = s.items.iter().map(|e| e.name.clone()).collect();
        v.sort();
        v
    };
    if names(got) != names(want) {
        return Some(format!("{}: has [{}] instead of [{}]", k.page, names(got).join(", "), names(want).join(", ")));
    }
    let defaults = (k.defaults)();
    for w in &want.items {
        let g = got.items.iter().find(|e| e.name == w.name)?;
        if g.group != w.group {
            return Some(format!("\"{}\" is on another table or page", w.name));
        }
        for (key, want_v) in &w.rec {
            let got_v = g.rec.get(key).cloned().unwrap_or_default();
            if plain(&got_v) == plain(want_v) {
                continue;
            }
            // filters and their values may come in any order
            if key == "filters" && sorted(&plain(&got_v)) == sorted(&plain(want_v)) {
                continue;
            }
            if LOOKS.contains(&key.as_str()) && defaults.get(key).is_some_and(|d| plain(d) == plain(want_v)) {
                continue;
            }
            return Some(format!("\"{}\": {key} is {} instead of {}", w.name, got_v, want_v));
        }
    }
    None
}

fn measures(world: &World, got: &Pages, want: &Pages) -> anyhow::Result<Option<String>> {
    let (g, w) = (&got.measures, &want.measures);
    let names = |p: &micro_parquet::steps_lang::measure_cmds::MeasuresState| {
        let mut v: Vec<String> = p.formulas.iter().map(|f| f.name.clone()).collect();
        v.sort();
        v
    };
    if names(g) != names(w) {
        return Ok(Some(format!("the measures are [{}] instead of [{}]", names(g).join(", "), names(w).join(", "))));
    }
    if g.model != w.model {
        return Ok(Some("the column or ratio measures differ".into()));
    }
    for f in &w.formulas {
        let Some(m) = g.formulas.iter().find(|x| x.name == f.name) else { continue };
        if (m.meta.kind, m.meta.across_dates, &m.meta.target_band) != (f.meta.kind, f.meta.across_dates, &f.meta.target_band) {
            return Ok(Some(format!("[{}] has another kind, date rule or target", f.name)));
        }
        let default = micro_parquet::measures::MeasureMeta::default();
        if f.meta.format != default.format && m.meta.format != f.meta.format {
            return Ok(Some(format!("[{}] is not shown in the format asked for", f.name)));
        }
        let (a, b) = (world.measure_values(g, &f.name)?, world.measure_values(w, &f.name)?);
        let same = a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| match (x, y) {
            (Some(x), Some(y)) => (x - y).abs() <= 1e-6 * y.abs().max(1.0),
            (None, None) => true,
            _ => false,
        });
        if !same {
            return Ok(Some(format!("[{}] gives {:?} instead of {:?} on the whole table", f.name, a.first().copied().flatten(), b.first().copied().flatten())));
        }
    }
    Ok(None)
}

/// `None` when the submission did what was asked, else what is different.
pub fn difference(world: &World, task: &Task, got: &Outcome, want: &Outcome) -> anyhow::Result<Option<String>> {
    if want.steps == 0 && got.steps > 0 {
        return Ok(Some("it changed the table, which nobody asked for".into()));
    }
    if want.checks.iter().any(|c| !got.checks.contains(c)) {
        return Ok(Some("the check asked for is not there".into()));
    }
    if let Some(d) = frames(&got.frame, &want.frame, task.rows)? {
        return Ok(Some(d));
    }
    if got.pages.model != want.pages.model {
        return Ok(Some("the Model page is not as asked".into()));
    }
    if let Some(d) = measures(world, &got.pages, &want.pages)? {
        return Ok(Some(d));
    }
    Ok(list(&pivot_cmds::KIND, &got.pages.pivots, &want.pages.pivots)
        .or_else(|| list(&visual_cmds::KIND, &got.pages.visuals, &want.pages.visuals))
        .or_else(|| list(&kpi_cmds::KIND, &got.pages.kpis, &want.pages.kpis)))
}
