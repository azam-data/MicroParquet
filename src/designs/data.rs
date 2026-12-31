//! The numbers a design is given, by the same rules as every other chart: a rate is averaged weighted by its amount, a balance is read on
//! its last date and never added across dates, and what is left out is said.
//!
//! A design gets one row for each combination of the columns that make its groups. A column that has to be read (a due date as a time
//! bucket, "5 years" as a length, a district by its other name) is read here, once the table is grouped.

use super::draw::DesignDrawing;
use super::{spoken, Design, DesignUse, OnlyRows, Part, Role};
use crate::charts::closing;
use crate::charts::extended::{Drawing, ExtractedPairs};
use crate::charts::extended_data::{left_out, Worked, NO_ROWS};
use crate::models::format_with_commas;
use crate::numfmt::Unit;
use crate::project::SavedExtendedChart;
use crate::treat_as::Roles;
use polars::prelude::*;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// The most groups a design is given, and a chart keeps for its table of numbers.
const MAX_ROWS: usize = 20_000;
/// The dots, circles or bubbles a design is given one by one; the smaller ones are put together, so that its totals stay whole.
const ONE_BY_ONE: usize = 1_500;
/// The points of the curve of "Few hold most".
const CURVE: usize = 400;

pub(crate) fn is_date(t: &DataType) -> bool {
    matches!(t, DataType::Date | DataType::Datetime(_, _))
}

/// Whether a part can read a column of this type.
pub fn fits(kind: Part, t: &DataType) -> bool {
    match kind {
        Part::Name | Part::Side | Part::Parent => !t.is_nested(),
        Part::Tenor | Part::Place | Part::Rule => t.is_string() || t.is_categorical(),
        Part::Bucket | Part::DaysLeft => is_date(t) || t.is_numeric() || (kind == Part::Bucket && t.is_string()),
        Part::DueMonth => is_date(t) || t.is_string(),
        Part::Month | Part::Day => is_date(t),
        Part::Weekday => is_date(t) || t.is_string(),
        Part::Hour => t.is_numeric() || matches!(t, DataType::Datetime(_, _)),
        Part::Number | Part::RateKey | Part::Amount | Part::Rate | Part::Money | Part::Plain | Part::Score => t.is_numeric(),
    }
}

/// Whether a column of these holds percentages.
fn percent(column: &str, kind: Part, roles: &Roles) -> bool {
    let words: Vec<String> = column.to_lowercase().split(|c: char| !(c.is_alphanumeric() || c == '%')).map(str::to_string).collect();
    let has = |w: &[&str]| words.iter().any(|x| w.contains(&x.as_str()));
    if kind.is_amount() || has(&["bp", "bps"]) {
        return false;
    }
    matches!(kind, Part::Rate | Part::RateKey) || column.contains('%') || has(&["pct", "percent"]) || roles.is_rate(column)
}

fn text_of(name: &str, t: &DataType) -> Expr {
    if is_date(t) {
        col(name).cast(DataType::Date).cast(DataType::String)
    } else {
        crate::pivot_table::key_text_expr(name, t).str().strip_chars(lit(NULL))
    }
}

/// The rows where the column is that value.
pub(crate) fn only_rows(lf: LazyFrame, schema: &Schema, only: &OnlyRows) -> Result<LazyFrame, String> {
    let t = schema.get(&only.column).ok_or_else(|| format!("The column '{}' of the design's row filter is not in the table any more.", only.column))?;
    Ok(lf.filter(text_of(&only.column, t).eq(lit(only.value.trim()))))
}

/// A group: its keys in the order of the design's parts, and what is needed for each value.
#[derive(Clone, Debug)]
struct Group {
    keys: Vec<String>,
    /// For each value: the sum (times the weight for a rate), and the weight.
    parts: Vec<(f64, f64, bool)>,
    first: u64,
    rows: u64,
    /// How many groups were put together in this one; 0 for a group of its own.
    small: usize,
}

/// The numbers of the design over `lf` (the tab after its steps and the page's filters).
/// `whole` is the table before those filters, when they pick rows: its last date is the one a balance is read on.
pub(crate) fn compute(lf: LazyFrame, whole: Option<LazyFrame>, chart: &SavedExtendedChart, roles: &Roles) -> Result<Worked, String> {
    let u = chart.design.as_ref().ok_or_else(|| super::fit::NO_DESIGN.to_string())?;
    let mut gone = None;
    let work = || -> Result<(DesignDrawing, usize, Vec<String>), String> {
        let made = numbers(lf, whole, u, roles, &chart.weight_col, &mut gone)?;
        Ok((DesignDrawing::new(chart.title.clone(), u.look, made.ask, made.columns, made.values)?, made.rows, made.notes))
    };
    let made = work();
    let (drawing, rows, notes) = made.map_err(|e| match &gone {
        // why there is nothing to draw: the filters leave no row on the date the balances are read on
        Some(why) => format!("{} {why}", if e == NO_ROWS { "No row of the table is left for this design." } else { &e }),
        None => e,
    })?;
    Ok(Worked { pairs: ExtractedPairs::default(), own: Some(Drawing::G(Box::new(drawing))), rows, notes })
}

pub(crate) struct Made {
    /// The engine's question, without the size and the colours.
    pub ask: Value,
    pub columns: Vec<String>,
    pub values: Vec<Vec<Value>>,
    pub rows: usize,
    pub notes: Vec<String>,
}

pub(crate) fn numbers(lf: LazyFrame, whole: Option<LazyFrame>, u: &DesignUse, roles: &Roles, weight: &str, gone: &mut Option<String>) -> Result<Made, String> {
    let d = u.design()?;
    let no = |e: PolarsError| format!("The columns of the design's table could not be read: {e}");
    let schema = lf.clone().collect_schema().map_err(no)?;
    let mut picks: Vec<(&Role, String, DataType)> = Vec::new();
    for r in &d.roles {
        let c = u.column(&r.key).ok_or_else(|| format!("The design '{}' needs a column for {}. Pick it in the design gallery.", d.name(), r.label))?;
        let t = schema.get(c).ok_or_else(|| format!("The column '{c}' of the design '{}' is not in the table any more. Pick another in the design gallery.", d.name()))?;
        if !fits(r.kind, t) {
            return Err(format!("'{c}' can't be used for {}: it needs {}. Pick another column, or set its type under Columns and types.", r.label, super::needs(r.kind)));
        }
        if r.kind == Part::Amount && roles.is_rate(c) {
            return Err(format!("'{c}' is a rate, and rates don't add up. Pick an amount for {}.", r.label));
        }
        picks.push((r, c.to_string(), t.clone()));
    }
    let only = u.only.as_ref().filter(|o| !o.column.trim().is_empty());
    let (mut lf, mut whole) = match only {
        // the design's own row filter picks rows, unless it is on the date itself
        Some(o) if closing::date_of(&schema).is_some_and(|d| d != o.column) => (only_rows(lf.clone(), &schema, o)?, Some(whole.unwrap_or(lf))),
        Some(o) => (only_rows(lf, &schema, o)?, whole.map(|w| only_rows(w, &schema, o)).transpose()?),
        None => (lf, whole),
    };
    let mut notes: Vec<String> = only.iter().map(|o| format!("Only the rows where {} is {}.", o.column, o.value)).collect();

    // a rate is weighted by the design's own amount, else by the table's balance
    let own_weight = picks.iter().find(|p| p.0.kind == Part::Amount).map(|p| p.1.clone());
    let weight = own_weight.or_else(|| Some(weight.to_string()).filter(|w| schema.get(w).is_some_and(|t| t.is_numeric()))).filter(|_| picks.iter().any(|p| p.0.kind == Part::Rate));

    // each balance on its last date, or on the last date of each month
    let mut read: Vec<String> = picks.iter().filter(|p| p.0.kind == Part::Amount).map(|p| p.1.clone()).collect();
    read.extend(weight.iter().cloned());
    let amounts = read.clone();
    let balances = closing::columns_of(&schema, roles, read);
    if let Some(date) = balances.first().map(|b| b.date.clone()) {
        let by = picks.iter().find(|p| p.1 == date && matches!(p.0.kind, Part::Day | Part::Month | Part::DueMonth));
        if by.is_none_or(|p| p.0.kind != Part::Day) {
            let periods = if by.is_some() { vec![(MONTH.to_string(), "month".to_string())] } else { Vec::new() };
            let month = |lf: LazyFrame| if by.is_some() { lf.with_column(col(date.as_str()).cast(DataType::Date).dt().strftime("%Y-%m").alias(MONTH)) } else { lf };
            lf = month(lf);
            whole = whole.map(month);
            if let Some(last) = closing::last_days(whole.as_ref().unwrap_or(&lf), whole.as_ref().map(|_| &lf), &balances, &periods).map_err(|e| format!("{e:#}"))? {
                let values = || picks.iter().filter(|p| p.0.kind.is_value());
                let all = amounts.iter().all(|a| balances.iter().any(|b| b.column == *a));
                // groups that only add up a balance: one with no row on the date is 0. A place in time counted from the date has no past.
                let totals = values().all(|p| p.0.kind == Part::Amount) && !picks.iter().any(|p| matches!(p.0.kind, Part::Bucket | Part::DaysLeft | Part::DueMonth));
                lf = match (all, totals) {
                    (true, true) => last.zero_others(lf, &balances),
                    (true, false) => last.only(lf),
                    _ => last.blank_others(lf, &balances),
                };
                *gone = last.notes.get(1).cloned();
                notes.extend(last.notes);
            }
        }
    }

    // days are counted from the table's own date
    let counted = picks.iter().any(|p| matches!(p.0.kind, Part::Bucket | Part::DaysLeft) && is_date(&p.2));
    let from = if counted { Some(as_of(whole.as_ref().unwrap_or(&lf), &schema, &picks)?) } else { None };
    if let Some(day) = from {
        notes.push(format!("Days are counted from {}.", day.format("%-d %b %Y")));
    }

    let keys: Vec<&(&Role, String, DataType)> = picks.iter().filter(|p| !p.0.kind.is_value()).collect();
    let values: Vec<&(&Role, String, DataType)> = picks.iter().filter(|p| p.0.kind.is_value()).collect();
    let (groups, months, rows, blank) = grouped(lf, &keys, &values, weight.as_deref(), from)?;
    if groups.is_empty() {
        return Err(NO_ROWS.to_string());
    }
    let (mut groups, later) = read_keys(groups, &keys, &months)?;
    if let Some(l) = later {
        notes.push(l);
    }
    if groups.is_empty() {
        return Err(NO_ROWS.to_string());
    }
    single(&groups, &keys, &values, weight.is_some())?;
    in_order(&mut groups, &keys);
    left_out(&mut notes, blank, &keys.iter().map(|k| k.1.as_str()).collect::<Vec<_>>().join(" or "));

    let value = |g: &Group, i: usize| -> Option<f64> {
        let (n, w, any) = g.parts[i];
        match values[i].0.kind {
            Part::Rate => (w != 0.0).then(|| n / w).filter(|v| v.is_finite()),
            Part::Amount => Some(n),
            _ => any.then_some(n),
        }
    };
    // the chart's table of numbers: every group, unrounded
    let columns: Vec<String> = picks.iter().map(|p| p.1.clone()).collect();
    let cells = |g: &Group| -> Vec<Value> {
        let (mut k, mut v) = (0usize, 0usize);
        picks
            .iter()
            .map(|p| {
                if p.0.kind.is_value() {
                    v += 1;
                    number(value(g, v - 1))
                } else {
                    k += 1;
                    key_value(p.0.kind, &g.keys[k - 1])
                }
            })
            .collect()
    };
    let table: Vec<Vec<Value>> = groups.iter().take(MAX_ROWS).map(cells).collect();
    if groups.len() > MAX_ROWS && matches!(d.id.as_str(), "share" | "packed" | "swarm" | "radar") {
        notes.push(format!("The table of numbers holds the first {} of {} groups; the drawing counts them all.", format_with_commas(MAX_ROWS as f64, 0), format_with_commas(groups.len() as f64, 0)));
    }
    let more = if d.id == "share" { curve(&groups)? } else { json!({}) };
    let groups = if d.id == "share" { Vec::new() } else { together(d, groups, &keys, &values) };
    if groups.len() > MAX_ROWS {
        return Err(format!("This design would have {} groups, and {} at most can be drawn. Pick columns with fewer different values, or filter the table.", format_with_commas(groups.len() as f64, 0), format_with_commas(MAX_ROWS as f64, 0)));
    }
    let most = groups.iter().flat_map(|g| values.iter().enumerate().filter(|(_, p)| p.0.kind.is_amount()).filter_map(|(i, _)| value(g, i)).collect::<Vec<_>>()).map(f64::abs).fold(0.0, f64::max);
    let steps: &[(f64, Unit)] = if crate::edition::HAS_BANKING { &[(1e7, Unit::Cr)] } else { &[(1e9, Unit::B), (1e6, Unit::M), (1e4, Unit::K)] };
    let unit = steps.iter().find(|s| most >= s.0).map(|s| s.1).unwrap_or(Unit::Plain);
    let rows_given: Vec<Value> = groups
        .iter()
        .map(|g| {
            let mut o = Map::new();
            for (i, k) in keys.iter().enumerate() {
                o.insert(k.0.key.clone(), key_value(k.0.kind, &g.keys[i]));
            }
            for (i, v) in values.iter().enumerate() {
                let k = if v.0.kind.is_amount() { unit.divisor() } else { 1.0 };
                o.insert(v.0.key.clone(), number(value(g, i).map(|x| x / k)));
            }
            if super::is_figure(&d.id) {
                o.insert("_r".into(), g.rows.into());
            }
            if g.small > 0 {
                o.insert("_n".into(), g.small.into());
            }
            Value::Object(o)
        })
        .collect();
    let names: Map<String, Value> = picks.iter().map(|p| (p.0.key.clone(), spoken(&p.1).into())).collect();
    let shares: Map<String, Value> = picks.iter().map(|p| (p.0.key.clone(), percent(&p.1, p.0.kind, roles).into())).collect();
    let suffix = crate::numfmt::chart_suffix(unit.divisor()).trim().to_string();
    Ok(Made { ask: json!({ "id": d.id, "unit": suffix, "names": names, "percent": shares, "rows": rows_given, "more": more }), columns, values: table, rows, notes })
}

/// The month of a balance's date, while the table is read.
const MONTH: &str = "__design_month";

fn number(v: Option<f64>) -> Value {
    v.and_then(serde_json::Number::from_f64).map_or(Value::Null, Value::Number)
}

/// A key as the design reads it: a number where it measures, text elsewhere.
fn key_value(kind: Part, key: &str) -> Value {
    match kind {
        Part::Number | Part::RateKey | Part::DaysLeft | Part::Hour => number(key.parse::<f64>().ok()),
        _ => Value::String(key.to_string()),
    }
}

/// The day the table is about: the last of its own dates, else today.
fn as_of(lf: &LazyFrame, schema: &Schema, picks: &[(&Role, String, DataType)]) -> Result<chrono::NaiveDate, String> {
    let today = chrono::Local::now().date_naive();
    let Some(date) = closing::date_of(schema).filter(|d| !picks.iter().any(|p| p.1 == *d && matches!(p.0.kind, Part::Bucket | Part::DaysLeft))) else { return Ok(today) };
    let odd = |e: PolarsError| format!("The dates of '{date}' could not be read: {e}");
    let df = lf.clone().select([col(date.as_str()).cast(DataType::Date).max().dt().strftime("%Y-%m-%d").alias("d")]).collect().map_err(odd)?;
    let text = df.column("d").and_then(|c| c.str().map(|s| s.get(0).map(str::to_string))).map_err(odd)?;
    Ok(text.and_then(|t| t.parse().ok()).unwrap_or(today))
}

type Read = (Vec<Group>, HashMap<String, String>, usize, usize);

/// The groups of the rows, the last date of each month, the rows read and those left out for a blank.
fn grouped(lf: LazyFrame, keys: &[&(&Role, String, DataType)], values: &[&(&Role, String, DataType)], weight: Option<&str>, from: Option<chrono::NaiveDate>) -> Result<Read, String> {
    let as_number = |name: &str| {
        let v = col(name).cast(DataType::Float64);
        when(v.clone().is_finite()).then(v).otherwise(lit(NULL).cast(DataType::Float64))
    };
    let days = |name: &str| {
        let day = from.unwrap_or_default();
        (col(name).cast(DataType::Date).cast(DataType::Int32).cast(DataType::Int64) - lit(day.signed_duration_since(chrono::NaiveDate::default()).num_days())).cast(DataType::String)
    };
    let mut select: Vec<Expr> = Vec::new();
    let mut keep = lit(true);
    let mut month = None;
    for (i, (r, c, t)) in keys.iter().enumerate() {
        let name = c.as_str();
        let e = match r.kind {
            Part::Bucket | Part::DaysLeft if is_date(t) => days(name),
            Part::Month => {
                month = Some(i);
                select.push(col(name).cast(DataType::Date).dt().strftime("%Y-%m-%d").alias("__day"));
                col(name).cast(DataType::Date).dt().strftime("%Y-%m")
            }
            Part::DueMonth if is_date(t) => col(name).cast(DataType::Date).dt().strftime("%Y-%m-01"),
            Part::Weekday if is_date(t) => col(name).cast(DataType::Date).dt().strftime("%a"),
            Part::Hour if is_date(t) => col(name).dt().hour().cast(DataType::String),
            Part::RateKey => (as_number(name) * lit(100.0)).round(0).cast(DataType::Int64).cast(DataType::String),
            Part::Parent => text_of(name, t).fill_null(lit("")),
            _ => text_of(name, t),
        };
        select.push(e.alias(format!("__k{i}")));
        keep = keep.and(col(format!("__k{i}")).is_not_null());
    }
    for (i, v) in values.iter().enumerate() {
        select.push(as_number(&v.1).alias(format!("__v{i}")));
    }
    if let Some(w) = weight {
        select.push(as_number(w).alias("__w"));
    }
    let merged = crate::merged_rows::of(&lf);
    select.extend(crate::merged_rows::carried(merged));
    let mut aggs = vec![crate::merged_rows::count(merged).alias("__rows"), col("__i").min().alias("__first")];
    for (i, v) in values.iter().enumerate() {
        let x = || col(format!("__v{i}"));
        if v.0.kind == Part::Rate && weight.is_some() {
            let both = || x().is_not_null().and(col("__w").is_not_null());
            aggs.push((x() * col("__w")).filter(both()).sum().alias(format!("__n{i}")));
            aggs.push(col("__w").filter(both()).sum().alias(format!("__d{i}")));
        } else {
            aggs.push(x().sum().alias(format!("__n{i}")));
            aggs.push(crate::merged_rows::count_where(merged, x().is_not_null()).cast(DataType::Float64).alias(format!("__d{i}")));
        }
        aggs.push(x().count().gt(lit(0)).cast(DataType::Float64).alias(format!("__a{i}")));
    }
    if month.is_some() {
        aggs.push(col("__day").max().alias("__last"));
    }
    let by: Vec<Expr> = (0..keys.len()).map(|i| col(format!("__k{i}"))).chain(std::iter::once(col("__keep"))).collect();
    let df = lf.select(select).with_column(keep.alias("__keep")).with_row_index("__i", None).group_by(by).agg(aggs).collect().map_err(|e| format!("The design's numbers could not be worked out: {e}"))?;
    let odd = |e: PolarsError| format!("The design's numbers could not be read: {e}");
    let nums = |name: String| -> Result<Vec<f64>, String> { Ok(df.column(&name).and_then(|c| c.cast(&DataType::Float64)).map_err(odd)?.f64().map_err(odd)?.into_iter().map(|v| v.unwrap_or(0.0)).collect()) };
    let texts = |name: String| -> Result<StringChunked, String> { df.column(&name).and_then(|c| c.str().cloned()).map_err(odd) };
    let (rows, first, kept) = (nums("__rows".into())?, nums("__first".into())?, nums("__keep".into())?);
    let key_cols = (0..keys.len()).map(|i| texts(format!("__k{i}"))).collect::<Result<Vec<_>, _>>()?;
    let parts = (0..values.len()).map(|i| Ok((nums(format!("__n{i}"))?, nums(format!("__d{i}"))?, nums(format!("__a{i}"))?))).collect::<Result<Vec<_>, String>>()?;
    let last = if month.is_some() { Some(texts("__last".into())?) } else { None };
    let (mut out, mut months, mut all, mut blank) = (Vec::new(), HashMap::<String, String>::new(), 0usize, 0usize);
    for r in 0..df.height() {
        let n = rows[r] as usize;
        all += n;
        if kept[r] == 0.0 {
            blank += n;
            continue;
        }
        let keys: Vec<String> = key_cols.iter().map(|k| k.get(r).unwrap_or("").to_string()).collect();
        if let (Some(m), Some(day)) = (month, last.as_ref().and_then(|l| l.get(r))) {
            let e = months.entry(keys[m].clone()).or_default();
            if day > e.as_str() {
                *e = day.to_string();
            }
        }
        out.push(Group { keys, parts: parts.iter().map(|p| (p.0[r], p.1[r], p.2[r] != 0.0)).collect(), first: first[r] as u64, rows: n as u64, small: 0 });
    }
    Ok((out, months, all, blank))
}

/// The keys as the design knows them; groups that turn out to be the same become one. Rows due "later" have no month and are left out,
/// which the note says.
fn read_keys(groups: Vec<Group>, keys: &[&(&Role, String, DataType)], months: &HashMap<String, String>) -> Result<(Vec<Group>, Option<String>), String> {
    let mut later: Option<(String, u64)> = None;
    let places = if keys.iter().any(|k| k.0.kind == Part::Place) { Some(crate::charts::maps::load_pack("bangladesh_districts").map_err(|e| format!("{e:#}"))?) } else { None };
    let mut at: HashMap<Vec<String>, usize> = HashMap::new();
    let mut out: Vec<Group> = Vec::new();
    'groups: for mut g in groups {
        for (i, (r, c, t)) in keys.iter().enumerate() {
            let text = std::mem::take(&mut g.keys[i]);
            g.keys[i] = match r.kind {
                Part::Month => months.get(&text).cloned().unwrap_or(text),
                Part::DueMonth if !is_date(t) => match month_of(&text) {
                    Some(m) => m,
                    None if ["later", "beyond", "after", "over"].iter().any(|w| text.to_lowercase().starts_with(w)) => {
                        let e = later.get_or_insert((text, 0));
                        e.1 += g.rows;
                        continue 'groups;
                    }
                    None => return Err(format!("'{text}' in '{c}' is not a month. Write months as Jan 2027 or 2027-01, or pick a date column.")),
                },
                Part::Bucket if !t.is_string() => bucket_of(text.parse().unwrap_or(0.0)).to_string(),
                Part::RateKey => text.parse::<f64>().map(|v| (v / 100.0).to_string()).unwrap_or(text),
                Part::Place => places.as_ref().and_then(|p| district(p, &text)).unwrap_or(text),
                _ => text,
            };
        }
        match at.get(&g.keys) {
            Some(k) => join(&mut out[*k], &g),
            None => {
                at.insert(g.keys.clone(), out.len());
                out.push(g);
            }
        }
    }
    Ok((out, later.map(|(word, n)| format!("{} row(s) marked '{word}' have no month and are left out.", format_with_commas(n as f64, 0)))))
}

fn join(a: &mut Group, b: &Group) {
    for (p, q) in a.parts.iter_mut().zip(&b.parts) {
        *p = (p.0 + q.0, p.1 + q.1, p.2 || q.2);
    }
    a.first = a.first.min(b.first);
    a.rows += b.rows;
}

/// A district by its own name or by another it goes by, with or without "district" after it.
pub(crate) fn district(places: &crate::charts::maps::GeoFeatureCollection, text: &str) -> Option<String> {
    let low = text.trim().to_lowercase();
    let bare = ["district", "zila", "zilla"].iter().find_map(|w| low.strip_suffix(w)).unwrap_or(&low).trim_end_matches([' ', ',', '-']);
    places.features.iter().find(|f| f.is_called(bare)).map(|f| f.name.clone())
}

/// "Jan 2027", "January 2027", "Jan-27", "2027-01" and "2027-01-31" as 2027-01-01.
pub(crate) fn month_of(text: &str) -> Option<String> {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let words: Vec<String> = text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect();
    let named = words.iter().find_map(|w| MONTHS.iter().position(|m| w.starts_with(m) && w.chars().all(|c| c.is_alphabetic())));
    let numbers: Vec<u32> = words.iter().filter_map(|w| w.parse().ok()).collect();
    let (year, month) = match (named, numbers.as_slice()) {
        (Some(m), [.., y]) => (if *y < 100 { 2000 + y } else { *y }, m as u32 + 1),
        (None, [y, m] | [y, m, _]) if *y > 1900 => (*y, *m),
        (None, [m, y]) if *y > 1900 => (*y, *m),
        _ => return None,
    };
    ((1..=12).contains(&month) && (1900..2200).contains(&year)).then(|| format!("{year}-{month:02}-01"))
}

/// The time bucket of a number of days.
fn bucket_of(days: f64) -> &'static str {
    match days {
        d if d < 0.0 => "Past due",
        d if d <= 30.0 => "Up to 1 month",
        d if d <= 90.0 => "1\u{2013}3 months",
        d if d <= 180.0 => "3\u{2013}6 months",
        d if d <= 365.0 => "6\u{2013}12 months",
        d if d <= 1095.0 => "1\u{2013}3 years",
        _ => "Over 3 years",
    }
}

/// A length of time in days, from words such as "91 days", "3-6 months", "5Y", "Over 3 years" or "Overnight".
pub(crate) fn length_of(text: &str) -> Option<f64> {
    let low = text.to_lowercase();
    let starts = |w: &[&str]| w.iter().any(|x| low.trim_start().starts_with(x));
    if starts(&["past", "overdue", "matured"]) {
        return Some(-1.0);
    }
    if starts(&["overnight", "o/n", "call", "on demand", "demand", "at sight", "sight"]) {
        return Some(0.0);
    }
    let from = low.find(|c: char| c.is_ascii_digit())?;
    let rest = &low[from..];
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
    let n: f64 = rest[..end].parse().ok()?;
    let unit = match rest[end..].chars().find(|c| c.is_alphabetic() && !matches!(c, 't' | 'o'))? {
        'd' => 1.0,
        'w' => 7.0,
        'm' => 30.4375,
        'y' => 365.25,
        _ => return None,
    };
    let nudge = if starts(&["over", "above", "more", ">", "after"]) || low.trim_end().ends_with('+') || low.contains("above") || low.contains("and over") {
        0.5
    } else if starts(&["up to", "upto", "under", "less", "below", "within", "<", "0"]) {
        -0.5
    } else {
        0.0
    };
    Some(n * unit + nudge)
}

/// A column read as it stands has one row for each thing, or a number would be made up.
fn single(groups: &[Group], keys: &[&(&Role, String, DataType)], values: &[&(&Role, String, DataType)], weighted: bool) -> Result<(), String> {
    let stands = values.iter().find(|v| v.0.kind.as_it_stands());
    let rate = values.iter().find(|v| v.0.kind == Part::Rate && !weighted);
    let Some(v) = stands.or(rate) else { return Ok(()) };
    let Some(g) = groups.iter().find(|g| g.rows > 1) else { return Ok(()) };
    let name = g.keys.iter().filter(|k| !k.is_empty()).cloned().collect::<Vec<_>>().join(", ");
    let each = keys.iter().map(|k| k.1.as_str()).collect::<Vec<_>>().join(" and ");
    Err(if stands.is_some() {
        format!("'{name}' has {} rows, and this design reads '{}' as it stands, so it needs one row for each {each}. Filter the table, or group it first.", g.rows, v.1)
    } else {
        format!("'{name}' has {} rows, and '{}' is a rate: it can only be averaged with an amount to weigh it by. Mark the balance column under Columns and types, or give one row for each {each}.", g.rows, v.1)
    })
}

/// In time where a part is a time, otherwise in the table's own order.
fn in_order(groups: &mut [Group], keys: &[&(&Role, String, DataType)]) {
    let place = |kind: Part, text: &str| -> Option<f64> {
        match kind {
            Part::Bucket | Part::Tenor => length_of(text),
            Part::Weekday => ["sun", "mon", "tue", "wed", "thu", "fri", "sat"].iter().position(|d| text.to_lowercase().starts_with(d)).map(|i| i as f64),
            Part::Number | Part::RateKey | Part::DaysLeft | Part::Hour => text.parse().ok(),
            _ => None,
        }
    };
    let ordered: Vec<bool> = keys.iter().enumerate().map(|(i, k)| groups.iter().all(|g| place(k.0.kind, &g.keys[i]).is_some())).collect();
    groups.sort_by(|a, b| {
        for (i, k) in keys.iter().enumerate() {
            let o = match k.0.kind {
                Part::Month | Part::Day | Part::DueMonth => a.keys[i].cmp(&b.keys[i]),
                kind if ordered[i] => place(kind, &a.keys[i]).unwrap_or(0.0).total_cmp(&place(kind, &b.keys[i]).unwrap_or(0.0)),
                _ => std::cmp::Ordering::Equal,
            };
            if o.is_ne() {
                return o;
            }
        }
        a.first.cmp(&b.first)
    });
}

/// "Few hold most": the share the first names hold, from the largest on.
fn curve(groups: &[Group]) -> Result<Value, String> {
    let mut v: Vec<f64> = groups.iter().map(|g| g.parts[0].0).collect();
    v.sort_by(|a, b| b.total_cmp(a));
    let total: f64 = v.iter().sum();
    if v.last().is_some_and(|x| *x < 0.0) {
        return Err("Some names have an amount below zero, so they have no share of the total. Filter the table first.".to_string());
    }
    if total <= 0.0 {
        return Err("The amounts add up to zero, so there are no shares to show.".to_string());
    }
    let n = v.len();
    let step = n.div_ceil(CURVE);
    let mut sum = 0.0;
    let mut half = false;
    let mut out = vec![[0.0, 0.0]];
    for (i, x) in v.iter().enumerate() {
        sum += x;
        let point = [(i + 1) as f64 / n as f64 * 100.0, sum / total * 100.0];
        // the names on both sides of the first tenth, and the one that makes the half, are always there
        let tenth = (point[0] - 10.0).abs() <= 100.0 / n as f64;
        let makes_half = !half && point[1] >= 50.0;
        half |= makes_half;
        if i % step == 0 || i + 1 == n || tenth || makes_half {
            out.push(point);
        }
    }
    Ok(json!({ "curve": out, "count": n }))
}

/// A design with a dot for each name gets the largest ones; the others are put together by what the design adds up.
fn together(d: &Design, mut groups: Vec<Group>, keys: &[&(&Role, String, DataType)], values: &[&(&Role, String, DataType)]) -> Vec<Group> {
    if groups.len() <= ONE_BY_ONE || !matches!(d.id.as_str(), "packed" | "f-top" | "swarm" | "radar") {
        return groups;
    }
    let Some(size) = values.iter().position(|v| v.0.kind == Part::Amount) else { return groups };
    groups.sort_by(|a, b| b.parts[size].0.total_cmp(&a.parts[size].0).then(a.first.cmp(&b.first)));
    let small = groups.split_off(ONE_BY_ONE);
    let mut at: HashMap<Vec<String>, usize> = HashMap::new();
    for mut g in small {
        for (i, k) in keys.iter().enumerate() {
            let text = std::mem::take(&mut g.keys[i]);
            g.keys[i] = match (d.id.as_str(), k.0.key.as_str()) {
                ("swarm", "c") | ("radar", "g") => text,
                // the radar adds up what is past, within 30 days, within the year, and later
                ("radar", "t") => match text.parse::<f64>().unwrap_or(0.0) {
                    d if d < 0.0 => "-1",
                    d if d <= 30.0 => "15",
                    d if d <= 365.0 => "200",
                    _ => "400",
                }
                .to_string(),
                _ => "Others".to_string(),
            };
        }
        g.small = 1;
        match at.get(&g.keys) {
            Some(k) => {
                join(&mut groups[*k], &g);
                groups[*k].small += 1;
            }
            None => {
                at.insert(g.keys.clone(), groups.len());
                groups.push(g);
            }
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_and_lengths_are_read_from_words() {
        for t in ["Jan 2027", "January 2027", "Jan-27", "2027-01", "2027-01-31", "01/2027"] {
            assert_eq!(month_of(t).as_deref(), Some("2027-01-01"), "{t}");
        }
        assert_eq!(month_of("Later"), None);
        let order = ["Overnight", "Up to 1 month", "1\u{2013}3 months", "91 days", "3-6 months", "6\u{2013}12 months", "364 days", "1Y", "2 years", "5 years", "Over 5 years"];
        let days: Vec<f64> = order.iter().map(|t| length_of(t).unwrap_or_else(|| panic!("{t}"))).collect();
        assert!(days.windows(2).all(|w| w[0] < w[1]), "{days:?}");
        assert_eq!(length_of("Later"), None);
    }

    #[test]
    fn the_curve_keeps_the_exact_tenth_and_half() {
        let g = |v: f64| Group { keys: vec![], parts: vec![(v, 0.0, true)], first: 0, rows: 1, small: 0 };
        let groups: Vec<Group> = (0..10_000).map(|i| g(if i < 100 { 100.0 } else { 1.0 })).collect();
        let c = curve(&groups).expect("a curve");
        let p: Vec<[f64; 2]> = serde_json::from_value(c["curve"].clone()).expect("points");
        assert!(p.len() < 450 && c["count"] == 10_000);
        let total = 10_000.0 + 9_900.0;
        assert!(p.iter().any(|x| x[0] == 10.0 && (x[1] - 10_900.0 / total * 100.0).abs() < 1e-9), "the first tenth");
        // 100 names hold 10,000; the half (9,950) is made by name 100
        assert_eq!(p.iter().find(|x| x[1] >= 50.0).map(|x| x[0]), Some(1.0));
    }
}
