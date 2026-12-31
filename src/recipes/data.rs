//! The numbers a recipe is given, by the same rules as every other chart: a rate is averaged weighted by its balance, a balance is read
//! on its last date and never added across dates, and nothing is cut off or sampled in silence.
//!
//! A recipe that only draws gets one row for each combination of the columns that make its groups, with their totals. A recipe that
//! counts, bins or averages by itself gets the table's rows as they are.

use super::draw::{RecipeColumn, RecipeDrawing};
use super::{RecipeField, RecipePick, RecipeUse, Takes};
use crate::charts::closing;
use crate::charts::extended::{Drawing, ExtractedPairs};
use crate::charts::extended_data::{groups, left_out, no_rate, Worked, NO_ROWS};
use crate::project::SavedExtendedChart;
use crate::treat_as::{Roles, TreatAs};
use polars::prelude::*;
use serde_json::Value;
use std::collections::BTreeMap;

/// The most rows a recipe is given.
pub const MAX_ROWS: usize = 10_000;

/// A recipe draws rows, and the filters leave none on the date.
const NONE_LEFT: &str = "No row of the table is left for this chart.";

fn is_date(t: &DataType) -> bool {
    matches!(t, DataType::Date | DataType::Datetime(_, _))
}

/// Whether a field takes a column of this type.
pub fn fits(takes: Takes, t: &DataType) -> bool {
    match takes {
        Takes::Any => true,
        Takes::Number => t.is_numeric(),
        Takes::Date => is_date(t),
    }
}

/// Why the chart cannot be worked out yet: no recipe, or a field with no column.
pub fn missing(chart: &SavedExtendedChart) -> Option<String> {
    let Some(r) = &chart.recipe else { return Some("Pick a recipe first.".to_string()) };
    let f = r.fields.iter().find(|f| !f.optional && r.pick(&f.key).is_none())?;
    Some(format!("The recipe '{}' needs a column for {}. Pick it under More charts on the Visuals page.", r.name, f.label))
}

/// The chart with a column for every field that needs one: the ones picked, and for a blank one the first column that fits.
pub fn resolve(chart: &SavedExtendedChart, cols: &[(String, DataType)], roles: &Roles, control: Option<&str>) -> Result<SavedExtendedChart, String> {
    let Some(r) = &chart.recipe else { return Err("Pick a recipe first.".to_string()) };
    let numeric: Vec<String> = cols.iter().filter(|(_, t)| t.is_numeric()).map(|(n, _)| n.clone()).collect();
    let weight = |c: &str| crate::measures::rate_weight_column(&numeric, control, c, roles);
    let mut picks: Vec<RecipePick> = Vec::new();
    for f in &r.fields {
        let picked = r.pick(&f.key).and_then(|p| cols.iter().find(|(n, _)| *n == p.column).map(|c| (c, p.total)));
        let (name, total) = match picked {
            Some(((n, t), total)) if fits(f.takes, t) => (n.clone(), total && t.is_numeric()),
            Some(((n, _), _)) => return Err(format!("Pick a {} column for {} ('{n}' is not one)", if f.takes == Takes::Date { "date" } else { "numeric" }, f.label)),
            None if f.optional => continue,
            None => {
                let Some(n) = first_fit(f, cols, &picks, roles, &|c| weight(c).is_some()) else {
                    let what = match f.takes {
                        Takes::Any => "any",
                        Takes::Number => "another numeric",
                        Takes::Date => "another date",
                    };
                    return Err(format!("This table does not have {what} column for {}. Pick one, or another recipe.", f.label));
                };
                let number = cols.iter().any(|(c, t)| *c == n && t.is_numeric());
                (n, f.total && number)
            }
        };
        picks.push(RecipePick { field: f.key.clone(), column: name, total });
    }
    let mut out = SavedExtendedChart { id: chart.id.clone(), title: chart.title.clone(), kind: chart.kind.clone(), tab: chart.tab.clone(), recipe: Some(RecipeUse { picks, ..r.clone() }), ..Default::default() };
    let shown: Vec<(String, bool)> = out.recipe.as_ref().map(|r| r.picks.iter().map(|p| (p.column.clone(), p.total)).collect()).unwrap_or_default();
    for (c, total) in shown {
        if !roles.is_rate(&c) || out.rate_cols.contains(&c) {
            continue;
        }
        if total && !r.every_row {
            // the same refusal as the Visuals page: a rate is never added, and never averaged without its balance
            crate::charts::visual::measure_for(&c, true, weight(&c))?;
        }
        if let Some(w) = weight(&c) {
            out.weight_col = w;
        }
        out.rate_cols.push(c);
    }
    Ok(out)
}

fn first_fit(f: &RecipeField, cols: &[(String, DataType)], picks: &[RecipePick], roles: &Roles, weighs: &dyn Fn(&str) -> bool) -> Option<String> {
    let free = |n: &str| !picks.iter().any(|p| p.column == n);
    let same = |n: &str| {
        let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
        !plain(n).is_empty() && (plain(n) == plain(&f.label) || plain(n) == plain(&f.key))
    };
    let first = |ok: &dyn Fn(&str, &DataType) -> bool| cols.iter().find(|(n, t)| fits(f.takes, t) && ok(n, t)).map(|(n, _)| n.clone());
    let number = |n: &str, t: &DataType| t.is_numeric() && roles.chosen(n) != Some(TreatAs::Id);
    // a column of the recipe's own name, then one of the kind the field is for
    first(&|n, _| free(n) && same(n)).or_else(|| match (f.takes, f.total) {
        (Takes::Number, _) | (_, true) => first(&|n, t| free(n) && number(n, t) && (!roles.is_rate(n) || weighs(n))).or_else(|| first(&|n, t| free(n) && number(n, t))).or_else(|| first(&|n, t| free(n) && t.is_numeric())),
        (Takes::Date, _) => first(&|n, _| free(n)),
        (Takes::Any, false) => first(&|n, t| free(n) && t.is_string()).or_else(|| first(&|n, t| free(n) && !t.is_numeric())).or_else(|| first(&|n, _| free(n))),
    })
}

/// A name a recipe can use inside its own expressions.
fn plain_name(s: &str) -> String {
    s.chars().map(|c| if matches!(c, '.' | '[' | ']' | '\'' | '"' | '\\' | '`') { '_' } else { c }).collect()
}

/// The numbers of the recipe over `lf` (the tab after its steps and the page's filters). `whole` is the table before those filters, when
/// they pick rows: its last date is the one a balance is read on.
pub(crate) fn compute(lf: LazyFrame, whole: Option<LazyFrame>, chart: &SavedExtendedChart, roles: &Roles) -> Result<Worked, String> {
    let Some(r) = &chart.recipe else { return Err("Pick a recipe first.".to_string()) };
    let schema = lf.clone().collect_schema().map_err(|e| format!("The columns of the chart's table could not be read: {e}"))?;
    for f in &r.fields {
        let Some(p) = r.pick(&f.key) else { continue };
        let t = schema.get(&p.column).ok_or_else(|| format!("The column '{}' of the chart '{}' is not in the table any more. Pick another under More charts on the Visuals page.", p.column, chart.title))?;
        if !fits(f.takes, t) || (p.total && !t.is_numeric()) {
            return Err(format!("'{}' of the chart '{}' is not a {} any more. Change its type back, or pick another column.", p.column, chart.title, if f.takes == Takes::Date { "date" } else { "number" }));
        }
    }
    // one column of the recipe's table for each different use
    let mut uses: Vec<(String, bool)> = Vec::new();
    let mut map: BTreeMap<String, usize> = BTreeMap::new();
    for f in &r.fields {
        if let Some(p) = r.pick(&f.key) {
            let this = (p.column.clone(), p.total && !r.every_row);
            let at = uses.iter().position(|u| *u == this).unwrap_or_else(|| {
                uses.push(this);
                uses.len() - 1
            });
            map.insert(f.key.clone(), at);
        }
    }
    let mut names: Vec<String> = Vec::new();
    for (c, total) in &uses {
        let base = plain_name(c);
        let mut n = base.clone();
        let mut k = 1;
        while names.contains(&n) {
            k += 1;
            n = if *total && k == 2 { format!("{base} total") } else { format!("{base} {k}") };
        }
        names.push(n);
    }
    let made = if r.every_row { rows_as_they_are(lf, whole, &schema, roles, &uses)? } else { totals(lf, whole, &schema, chart, roles, &uses)? };
    if made.count > MAX_ROWS {
        return Err(format!(
            "This chart would have {} {}, and a recipe is given {} at most. {}",
            crate::models::format_with_commas(made.count as f64, 0),
            if r.every_row { "rows" } else { "groups" },
            crate::models::format_with_commas(MAX_ROWS as f64, 0),
            if r.every_row { "Filter the table, group it first, or switch to one row for each group." } else { "Pick columns with fewer different values, or filter the table." }
        ));
    }
    let columns = uses.iter().zip(names).zip(made.values).map(|((u, name), (kind, values))| RecipeColumn { name, column: u.0.clone(), kind, rate: chart.is_rate(&u.0), balance: roles.is_balance(&u.0) && !chart.is_rate(&u.0), values }).collect();
    let map = map.into_iter().filter_map(|(k, i)| Some((k, i))).collect::<BTreeMap<_, _>>();
    let mut notes = made.notes;
    let drawing = RecipeDrawing::new(chart.title.clone(), r.text.clone(), map, columns, made.count);
    // drawn once here, so that a recipe that fails says so in every place the chart is used
    let gone = notes.iter().find(|n| n.starts_with(closing::NO_ROWS_ON_DATE)).cloned();
    notes.extend(super::draw::trial(&drawing).map_err(|e| gone.map_or(e.clone(), |why| format!("{e} {why}")))?);
    Ok(Worked { pairs: ExtractedPairs::default(), own: Some(Drawing::R(Box::new(drawing))), rows: made.rows, notes })
}

struct Made {
    values: Vec<(Takes, Vec<Value>)>,
    count: usize,
    rows: usize,
    notes: Vec<String>,
}

fn number(v: Option<f64>) -> Value {
    v.and_then(serde_json::Number::from_f64).map_or(Value::Null, Value::Number)
}

fn count_of(lf: &LazyFrame) -> Result<usize, String> {
    let no = |e: PolarsError| format!("The rows of the chart's table could not be counted: {e}");
    let seen = lf.clone().select([crate::merged_rows::count(crate::merged_rows::of(lf)).alias("n")]).collect().map_err(no)?;
    Ok(seen.column("n").and_then(|c| c.cast(&DataType::UInt64)).map_err(no)?.u64().map_err(no)?.get(0).unwrap_or(0) as usize)
}

/// One row for each combination of the columns that are not totals.
fn totals(lf: LazyFrame, whole: Option<LazyFrame>, schema: &Schema, chart: &SavedExtendedChart, roles: &Roles, uses: &[(String, bool)]) -> Result<Made, String> {
    let keys: Vec<&str> = uses.iter().filter(|u| !u.1).map(|u| u.0.as_str()).collect();
    let values: Vec<&str> = uses.iter().filter(|u| u.1).map(|u| u.0.as_str()).collect();
    let mut read: Vec<String> = values.iter().map(|v| v.to_string()).collect();
    if !chart.weight_col.is_empty() && values.iter().any(|c| chart.is_rate(c)) {
        if schema.get(&chart.weight_col).is_none() {
            return Err(format!("The column '{}' of the chart '{}' is not in the table any more. Pick another under More charts on the Visuals page.", chart.weight_col, chart.title));
        }
        read.push(chart.weight_col.clone());
    }
    let balances = closing::columns_of(schema, roles, read);
    let by_date = balances.first().is_some_and(|b| keys.contains(&b.date.as_str()));
    let (mut lf, mut notes, mut all_rows) = (lf, Vec::new(), None);
    if !balances.is_empty() && !by_date {
        if let Some(last) = closing::last_days(whole.as_ref().unwrap_or(&lf), whole.as_ref().map(|_| &lf), &balances, &[]).map_err(|e| format!("{e:#}"))? {
            let balance = |v: &&str| balances.iter().any(|b| b.column == **v);
            lf = if values.iter().all(balance) {
                // a group with no row on the date is 0
                last.zero_others(lf, &balances)
            } else if values.iter().all(|v| chart.is_rate(v) || balance(v)) {
                all_rows = Some(count_of(&lf)?);
                let on = last.only(lf);
                if last.notes.len() > 1 {
                    return Err(last.no_rows(NONE_LEFT.to_string()));
                }
                on
            } else {
                last.blank_others(lf, &balances)
            };
            notes = last.notes;
        }
    }
    let (mut gs, rows, blank) = groups(lf, chart, &keys, &values, false)?;
    // in the order of the table's own values: numbers and dates as such, text by its letters
    let typed = |k: usize, text: &str| -> Option<f64> { schema.get(keys[k]).filter(|t| t.is_numeric()).and_then(|_| text.parse::<f64>().ok()) };
    gs.sort_by(|a, b| {
        (0..keys.len())
            .map(|k| match (typed(k, &a.keys[k]), typed(k, &b.keys[k])) {
                (Some(x), Some(y)) => x.total_cmp(&y),
                _ => a.keys[k].cmp(&b.keys[k]),
            })
            .find(|o| o.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    left_out(&mut notes, blank, &keys.join(" or "));
    let mut no_average = 0usize;
    let (mut k, mut v) = (0usize, 0usize);
    let mut out = Vec::with_capacity(uses.len());
    for (name, total) in uses {
        if *total {
            let rate = chart.is_rate(name);
            let col: Vec<Option<f64>> = gs.iter().map(|g| g.parts.get(v).and_then(|p| p.value(rate))).collect();
            no_average += col.iter().filter(|x| x.is_none()).count();
            out.push((Takes::Number, col.into_iter().map(number).collect()));
            v += 1;
        } else {
            let kind = kind_of(schema.get(name));
            out.push((kind, gs.iter().map(|g| if kind == Takes::Number { number(typed(k, &g.keys[k])) } else { Value::String(g.keys[k].clone()) }).collect()));
            k += 1;
        }
    }
    no_rate(&mut notes, no_average, "averages");
    Ok(Made { values: out, count: gs.len(), rows: all_rows.unwrap_or(rows), notes })
}

fn kind_of(t: Option<&DataType>) -> Takes {
    match t {
        Some(t) if t.is_numeric() => Takes::Number,
        Some(t) if is_date(t) => Takes::Date,
        _ => Takes::Any,
    }
}

/// The table's own rows. With a balance and no date among the columns, only the rows of the last date: added up by the recipe, the
/// others would count each account again.
fn rows_as_they_are(lf: LazyFrame, whole: Option<LazyFrame>, schema: &Schema, roles: &Roles, uses: &[(String, bool)]) -> Result<Made, String> {
    let balances = closing::columns_of(schema, roles, uses.iter().map(|u| u.0.clone()));
    let by_date = balances.first().is_some_and(|b| uses.iter().any(|u| u.0 == b.date));
    let (mut lf, mut notes) = (lf, Vec::new());
    let rows = count_of(&lf)?;
    if rows == 0 {
        return Err(NO_ROWS.to_string());
    }
    if !balances.is_empty() && !by_date {
        if let Some(last) = closing::last_days(whole.as_ref().unwrap_or(&lf), whole.as_ref().map(|_| &lf), &balances, &[]).map_err(|e| format!("{e:#}"))? {
            if last.notes.len() > 1 {
                return Err(last.no_rows(NONE_LEFT.to_string()));
            }
            lf = last.only(lf);
            notes = last.notes;
        }
    }
    let select: Vec<Expr> = uses
        .iter()
        .enumerate()
        .map(|(i, (c, _))| {
            let e = match schema.get(c) {
                Some(t) if t.is_numeric() => {
                    let v = col(c.as_str()).cast(DataType::Float64);
                    when(v.clone().is_finite()).then(v).otherwise(lit(NULL).cast(DataType::Float64))
                }
                Some(DataType::Date) => col(c.as_str()).cast(DataType::String),
                Some(DataType::Datetime(_, _)) => col(c.as_str()).dt().strftime("%Y-%m-%dT%H:%M:%S"),
                Some(t) => crate::pivot_table::key_text_expr(c, t).str().strip_chars(lit(NULL)),
                None => lit(NULL),
            };
            e.alias(format!("c{i}"))
        })
        .collect();
    let mut keep = lit(false);
    for i in 0..uses.len() {
        keep = keep.or(col(format!("c{i}")).is_not_null());
    }
    let no = |e: PolarsError| format!("The chart's numbers could not be worked out: {e}");
    let lf = lf.select(select).filter(keep);
    let count = count_of(&lf)?;
    if count > MAX_ROWS {
        return Ok(Made { values: Vec::new(), count, rows, notes });
    }
    if count == 0 {
        return Err("Every row has blanks in the chart's columns. Pick other columns.".to_string());
    }
    let df = lf.with_streaming(true).collect().map_err(no)?;
    let mut out = Vec::with_capacity(uses.len());
    for (i, (name, _)) in uses.iter().enumerate() {
        let kind = kind_of(schema.get(name));
        let c = df.column(&format!("c{i}")).map_err(no)?;
        let values: Vec<Value> = if kind == Takes::Number {
            c.f64().map_err(no)?.into_iter().map(number).collect()
        } else {
            c.str().map_err(no)?.into_iter().map(|v| v.map_or(Value::Null, |v| Value::String(v.to_string()))).collect()
        };
        let blank = values.iter().filter(|v| v.is_null()).count();
        if blank > 0 {
            notes.push(format!("{} row(s) have no {name}", crate::models::format_with_commas(blank as f64, 0)));
        }
        out.push((kind, values));
    }
    Ok(Made { values: out, count: df.height(), rows, notes })
}
