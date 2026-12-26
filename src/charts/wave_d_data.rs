//! The numbers of the Wave D forms (Spine, Surplus and Deficit, Lollipop, Bump, Dot Plot, Dot Strip, Beeswarm, Fan Chart, Marimekko,
//! Arc, Flow Map), each worked out by Polars over every row the table keeps. The rules are those of `extended_data`: real columns
//! only, a rate is weighted by its balance and never added, and what was left out is said in a note.

use crate::charts::extended::{Drawing, ExtractedPairs};
use crate::charts::extended_data::{groups, left_out, no_rate, other_name, pairs, timeline, Group, Timeline, Worked, NO_NUMBERS, NO_ROWS, OTHER};
use crate::charts::maps;
use crate::charts::wave_d::{Flow, FlowShape, FormD, StripDot, SwarmDot, WaveDChart};
use crate::forecast::{forecast_series, Monthly, Settings};
use crate::project::SavedExtendedChart;
use chrono::{Datelike, NaiveDate};
use polars::prelude::*;
use std::collections::BTreeMap;

/// Without a Top N, a chart with a row for each category shows this many of the largest and "Other".
pub const MAX_ROWS: usize = 25;
/// The most lines of a Bump chart, and columns of a Marimekko, without a Top N.
pub const MAX_LINES: usize = 12;
/// The parts told apart by colour (a Marimekko's bands, an Arc's groups): the last one is "Other".
pub const MAX_PARTS: usize = 8;
/// The most dots a Beeswarm can place without overlap.
pub const MAX_DOTS: usize = 500;
/// The most arrows of a Flow Map without a Top N.
pub const MAX_FLOWS: usize = 40;
/// Places along a Dot Strip's axis: dots closer than this are the same dot on any screen or page.
const STRIP_PLACES: f64 = 1000.0;
/// The dots of an Arc whose values are not small whole numbers: each is half a percent.
const ARC_DOTS: usize = 200;
/// Whole numbers up to this total get a dot for each one.
const ARC_UNITS: f64 = 400.0;
/// The month of a row, as a Fan Chart reads its dates ("2026-01").
pub const FAN_MONTH: &str = "__fan_month";

fn count(n: usize) -> String {
    crate::models::format_with_commas(n as f64, 0)
}

fn number(v: f64) -> String {
    crate::charts::wave_a::num(v)
}

fn made(c: &SavedExtendedChart, form: FormD, rows: usize, mut notes: Vec<String>) -> Worked {
    let rate = c.is_rate(&c.val_col);
    if rate && !matches!(form, FormD::Strip { .. } | FormD::DotPlot { range: true, .. }) {
        notes.push(format!("Average weighted by {}", c.weight_col));
    }
    let unit = if rate { "%" } else { "" }.to_string();
    Worked { pairs: ExtractedPairs::default(), own: Some(Drawing::D(Box::new(WaveDChart::new(c.val_col.clone(), unit, form)))), rows, notes }
}

/// Refuses a rate or a negative number where the chart shows parts of a total.
fn only_parts(c: &SavedExtendedChart, gs: &[Group]) -> Result<(), String> {
    if let Some(g) = gs.iter().find(|g| g.parts[0].num < 0.0) {
        return Err(format!("'{}' is negative for {}, and this chart can't show a negative part. Pick another value, or filter the table.", c.val_col, g.keys.join(" \u{203a} ")));
    }
    if gs.iter().all(|g| g.parts[0].num == 0.0) {
        return Err(format!("'{}' adds up to zero, so there are no parts to draw.", c.val_col));
    }
    Ok(())
}

/// Two columns drawn on one axis must be in one unit.
fn same_unit(c: &SavedExtendedChart) -> Result<(), String> {
    if !c.val2_col.is_empty() && c.is_rate(&c.val_col) != c.is_rate(&c.val2_col) {
        return Err(format!("'{}' and '{}' can't share an axis: one is a rate and the other is not. Pick two columns in the same unit.", c.val_col, c.val2_col));
    }
    Ok(())
}

/// Lollipop: a line and a dot for each category, the largest first and "Other" last.
pub(crate) fn lollipop(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let mut asked = c.clone();
    asked.top_n = c.top_n.filter(|n| *n > 0).or(Some(MAX_ROWS));
    let w = pairs(lf, &asked)?;
    let mut items: Vec<(String, f64)> = w.pairs.cats.into_iter().zip(w.pairs.v1).collect();
    // `pairs` puts "Other" at the end when it made one
    let tail = (w.pairs.other_count > 0).then(|| items.pop()).flatten();
    items.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items.extend(tail);
    Ok(made(c, FormD::Lollipop { items }, w.rows, w.notes))
}

/// Spine: each category's value split into the two values of a second column, back to back.
pub(crate) fn spine(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let (gs, rows, blank) = groups(lf, c, &[&c.cat_col, &c.level2_col], &[&c.val_col], true)?;
    only_parts(c, &gs)?;
    let mut sides: Vec<&str> = gs.iter().map(|g| g.keys[1].as_str()).collect();
    sides.sort_by_key(|s| crate::engine::natural_sort_key(s));
    sides.dedup();
    let [left, right] = sides[..] else {
        return Err(format!("A Spine shows two sides, and '{}' has {} different values. Pick a column with exactly two, or filter the table.", c.level2_col, count(sides.len())));
    };
    let (left, right) = (left.to_string(), right.to_string());
    let mut by: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for g in &gs {
        let e = by.entry(&g.keys[0]).or_default();
        *(if g.keys[1] == left { &mut e.0 } else { &mut e.1 }) += g.parts[0].num;
    }
    let mut items: Vec<(String, f64, f64)> = by.into_iter().map(|(k, (a, b))| (k.to_string(), a, b)).collect();
    items.sort_by(|a, b| (b.1 + b.2).total_cmp(&(a.1 + a.2)).then_with(|| a.0.cmp(&b.0)));
    let mut notes = Vec::new();
    let n = c.top_n.filter(|n| *n > 0).unwrap_or(MAX_ROWS);
    if items.len() > n {
        let tail = items.split_off(n);
        notes.push(format!("Top {n} + Other ({} categories combined)", count(tail.len())));
        let name = other_name(items.iter().any(|i| i.0 == OTHER));
        items.push((name, tail.iter().map(|t| t.1).sum(), tail.iter().map(|t| t.2).sum()));
    }
    left_out(&mut notes, blank, "category, side or value");
    Ok(made(c, FormD::Spine { left, right, items }, rows, notes))
}

/// Surplus and Deficit: the value over time against zero, or against a second column.
pub(crate) fn surplus(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    same_unit(c)?;
    let two = !c.val2_col.is_empty();
    let values: Vec<&str> = if two { vec![&c.val_col, &c.val2_col] } else { vec![&c.val_col] };
    let (gs, rows, blank) = groups(lf, c, &[&c.date_col], &values, true)?;
    let Timeline { periods, at, place } = timeline(gs.iter().map(|g| g.keys[0].clone()).collect(), &c.date_col, "Surplus and Deficit")?;
    let (mut value, mut base) = (vec![None; periods.len()], vec![None; periods.len()]);
    for g in &gs {
        if let Some(k) = place.get(&g.keys[0]) {
            value[*k] = g.parts[0].value(c.is_rate(&c.val_col));
            base[*k] = if two { g.parts[1].value(c.is_rate(&c.val2_col)) } else { Some(0.0) };
        }
    }
    let known = value.iter().zip(&base).filter(|(v, b)| v.is_some() && b.is_some()).count();
    if known == 0 {
        return Err(NO_NUMBERS.to_string());
    }
    let mut notes = Vec::new();
    left_out(&mut notes, blank, "period or value");
    no_rate(&mut notes, periods.len() - known, "periods");
    Ok(made(c, FormD::Surplus { base_label: c.val2_col.clone(), periods, at, value, base }, rows, notes))
}

/// Bump: each category's rank in each period, 1 for the largest. Ranks count every category, also those not drawn.
pub(crate) fn bump(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let (gs, rows, blank) = groups(lf, c, &[&c.cat_col, &c.date_col], &[&c.val_col], true)?;
    let Timeline { periods, place, .. } = timeline(gs.iter().map(|g| g.keys[1].clone()).collect(), &c.date_col, "Bump")?;
    let mut by: Vec<Vec<(&str, f64)>> = vec![Vec::new(); periods.len()];
    let mut lost = 0usize;
    for g in &gs {
        match (place.get(&g.keys[1]), g.parts[0].value(c.is_rate(&c.val_col))) {
            (Some(k), Some(v)) => by[*k].push((&g.keys[0], v)),
            _ => lost += 1,
        }
    }
    let mut lines: BTreeMap<&str, Vec<Option<(usize, f64)>>> = BTreeMap::new();
    for (k, list) in by.iter_mut().enumerate() {
        list.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        let mut rank = 0usize;
        for i in 0..list.len() {
            // equal values share a rank
            if i == 0 || list[i].1 != list[i - 1].1 {
                rank = i + 1;
            }
            lines.entry(list[i].0).or_insert_with(|| vec![None; periods.len()])[k] = Some((rank, list[i].1));
        }
    }
    if lines.is_empty() {
        return Err(NO_NUMBERS.to_string());
    }
    let all = lines.len();
    let mut lines: Vec<(String, Vec<Option<(usize, f64)>>)> = lines.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    // the best rank in the latest period first; one that has left the table by then comes after those still in it
    let end = |v: &[Option<(usize, f64)>]| v.iter().enumerate().rev().find_map(|(i, x)| x.map(|x| (periods.len() - i, x.0))).unwrap_or((usize::MAX, 0));
    lines.sort_by(|a, b| end(&a.1).cmp(&end(&b.1)).then_with(|| a.0.cmp(&b.0)));
    let n = c.top_n.filter(|n| *n > 0).unwrap_or(MAX_LINES);
    lines.truncate(n);
    let mut notes = vec!["Rank 1 is the largest".to_string()];
    if all > lines.len() {
        notes.push(format!("The first {n} of the latest period; ranks count all {} categories", count(all)));
    }
    left_out(&mut notes, blank, "category, period or value");
    no_rate(&mut notes, lost, "values");
    Ok(made(c, FormD::Bump { periods, lines }, rows, notes))
}

/// Dot Plot: two dots a category joined by a line. With a second value they are the two columns; without one, the category's lowest
/// and highest row.
pub(crate) fn dot_plot(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    same_unit(c)?;
    if !c.val2_col.is_empty() {
        let mut asked = c.clone();
        asked.top_n = c.top_n.filter(|n| *n > 0).or(Some(MAX_ROWS));
        let w = pairs(lf, &asked)?;
        let p = w.pairs;
        let mut items: Vec<(String, f64, f64)> = p.cats.into_iter().zip(p.v1.into_iter().zip(p.v2)).map(|(k, (a, b))| (k, a, b)).collect();
        let tail = (p.other_count > 0).then(|| items.pop()).flatten();
        items.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
        items.extend(tail);
        return Ok(made(c, FormD::DotPlot { first: c.val_col.clone(), second: c.val2_col.clone(), range: false, items }, w.rows, w.notes));
    }
    let r = RowValues::read(lf, c)?;
    let df = r.ask(r.lf.clone().filter(col("v").is_not_null().and(col("k").is_not_null())).group_by([col("k")]).agg([col("v").min().alias("a"), col("v").max().alias("b")]))?;
    let (k, a, b) = (texts(&df, "k"), floats(&df, "a"), floats(&df, "b"));
    let mut items: Vec<(String, f64, f64)> = k.into_iter().zip(a.into_iter().zip(b)).map(|(k, (a, b))| (k, a, b)).collect();
    items.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    let mut notes = vec!["From the lowest to the highest row of each category".to_string()];
    let n = c.top_n.filter(|n| *n > 0).unwrap_or(MAX_ROWS);
    if items.len() > n {
        let tail = items.split_off(n);
        notes.push(format!("Top {n} (highest row) + Other ({} categories combined)", count(tail.len())));
        let name = other_name(items.iter().any(|i| i.0 == OTHER));
        items.push((name, tail.iter().map(|t| t.1).fold(f64::INFINITY, f64::min), tail.iter().map(|t| t.2).fold(f64::NEG_INFINITY, f64::max)));
    }
    left_out(&mut notes, r.blank, "category or value");
    Ok(made(c, FormD::DotPlot { first: "Lowest".into(), second: "Highest".into(), range: true, items }, r.rows, notes))
}

/// The rows of a chart that draws them one by one: the category as `k` and the value as `v`.
struct RowValues {
    lf: LazyFrame,
    rows: usize,
    blank: usize,
    lo: f64,
    hi: f64,
}

impl RowValues {
    fn read(lf: LazyFrame, c: &SavedExtendedChart) -> Result<RowValues, String> {
        let schema = lf.clone().collect_schema().map_err(|e| format!("The columns of the table could not be read: {e}"))?;
        let dt = schema.get(c.cat_col.as_str()).cloned().ok_or_else(|| format!("The column '{}' is not in the table any more.", c.cat_col))?;
        let key = match dt {
            DataType::Date | DataType::Datetime(_, _) => col(c.cat_col.as_str()).cast(DataType::Date).cast(DataType::String),
            _ => crate::pivot_table::key_text_expr(&c.cat_col, &dt).str().strip_chars(lit(NULL)),
        };
        let v = col(c.val_col.as_str()).cast(DataType::Float64);
        let lf = lf.select([key.alias("k"), when(v.clone().is_finite()).then(v).otherwise(lit(NULL).cast(DataType::Float64)).alias("v")]);
        let ok = || col("v").is_not_null().and(col("k").is_not_null());
        let mut r = RowValues { lf, rows: 0, blank: 0, lo: 0.0, hi: 0.0 };
        let df = r.ask(r.lf.clone().select([
            len().cast(DataType::Float64).alias("n"),
            ok().cast(DataType::Int64).sum().cast(DataType::Float64).alias("ok"),
            col("v").filter(ok()).min().alias("lo"),
            col("v").filter(ok()).max().alias("hi"),
        ]))?;
        let one = |n: &str| floats(&df, n).first().copied().unwrap_or(0.0);
        r.rows = one("n") as usize;
        r.blank = r.rows - one("ok") as usize;
        (r.lo, r.hi) = (one("lo"), one("hi"));
        if r.rows == 0 {
            return Err(NO_ROWS.to_string());
        }
        if r.blank == r.rows {
            return Err(format!("All {} rows have a blank in the chart's columns. Pick other columns.", count(r.rows)));
        }
        Ok(r)
    }

    fn ask(&self, lf: LazyFrame) -> Result<DataFrame, String> {
        lf.with_streaming(true).collect().map_err(|e| format!("The chart's numbers could not be worked out: {e}"))
    }
}

fn floats(df: &DataFrame, name: &str) -> Vec<f64> {
    df.column(name).ok().and_then(|c| c.cast(&DataType::Float64).ok()).and_then(|c| c.f64().ok().map(|x| x.into_iter().map(|v| v.unwrap_or(0.0)).collect())).unwrap_or_default()
}

fn texts(df: &DataFrame, name: &str) -> Vec<String> {
    df.column(name).ok().and_then(|c| c.str().ok().map(|x| x.into_iter().map(|v| v.unwrap_or("").to_string()).collect())).unwrap_or_default()
}

/// Dot Strip: a dot for every row, on a line for each category. Rows at the same place are one dot that knows how many it stands for.
pub(crate) fn strip(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let r = RowValues::read(lf, c)?;
    let ok = col("v").is_not_null().and(col("k").is_not_null());
    let sizes = r.ask(r.lf.clone().filter(ok.clone()).group_by([col("k")]).agg([len().cast(DataType::Float64).alias("n")]))?;
    let mut names: Vec<(String, f64)> = texts(&sizes, "k").into_iter().zip(floats(&sizes, "n")).collect();
    names.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut notes = Vec::new();
    let mut key = col("k");
    let n = c.top_n.filter(|n| *n > 0).unwrap_or(MAX_ROWS);
    let mut other = None;
    if names.len() > n {
        let tail = names.split_off(n);
        let kept = Series::new("kept".into(), names.iter().map(|x| x.0.as_str()).collect::<Vec<_>>());
        let name = other_name(names.iter().any(|x| x.0 == OTHER));
        key = when(col("k").is_in(lit(kept))).then(col("k")).otherwise(lit(name.clone()));
        notes.push(format!("The {n} categories with most rows + Other ({} categories combined)", count(tail.len())));
        other = Some(name);
    }
    let place = if r.hi > r.lo { ((col("v") - lit(r.lo)) / lit(r.hi - r.lo) * lit(STRIP_PLACES)).round(0) } else { lit(0.0) };
    let df = r.ask(r.lf.clone().filter(ok).select([key.alias("k"), col("v"), place.alias("p")]).group_by([col("k"), col("p")]).agg([col("v").min().alias("a"), col("v").max().alias("b"), len().cast(DataType::Float64).alias("n")]))?;
    let mut by: BTreeMap<String, Vec<StripDot>> = BTreeMap::new();
    let mut merged = false;
    for (((k, a), b), n) in texts(&df, "k").into_iter().zip(floats(&df, "a")).zip(floats(&df, "b")).zip(floats(&df, "n")) {
        merged |= a != b;
        by.entry(k).or_default().push(StripDot { lowest: a, highest: b, rows: n as usize });
    }
    let mut lines: Vec<(String, Vec<StripDot>)> = by.into_iter().collect();
    lines.sort_by_key(|(k, _)| (Some(k) == other.as_ref(), crate::engine::natural_sort_key(k)));
    for l in &mut lines {
        l.1.sort_by(|a, b| a.lowest.total_cmp(&b.lowest));
    }
    notes.insert(0, format!("A dot for each of {} rows; the darker the dot, the more rows are there", count(r.rows - r.blank)));
    if merged {
        notes.push("Values too close to tell apart are one dot".to_string());
    }
    left_out(&mut notes, r.blank, "category or value");
    Ok(made(c, FormD::Strip { lines }, r.rows, notes))
}

/// Beeswarm: a dot for each category, at its value; with a second value, as large as that.
pub(crate) fn beeswarm(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let sized = !c.val2_col.is_empty();
    if sized && c.is_rate(&c.val2_col) {
        return Err(format!("'{}' is a rate, and a dot's size shows an amount. Pick an amount for Size, or none.", c.val2_col));
    }
    let values: Vec<&str> = if sized { vec![&c.val_col, &c.val2_col] } else { vec![&c.val_col] };
    let (gs, rows, blank) = groups(lf, c, &[&c.cat_col], &values, true)?;
    let all = gs.len();
    let mut dots: Vec<SwarmDot> = gs.iter().filter_map(|g| Some(SwarmDot { name: g.keys[0].clone(), value: g.parts[0].value(c.is_rate(&c.val_col))?, size: sized.then(|| g.parts[1].num) })).collect();
    let mut notes = Vec::new();
    no_rate(&mut notes, all - dots.len(), "categories");
    if dots.is_empty() {
        return Err(NO_NUMBERS.to_string());
    }
    if let Some(d) = dots.iter().find(|d| d.size.is_some_and(|s| s < 0.0)) {
        return Err(format!("'{}' is negative for {}, and a dot can't have a negative size. Pick another column for Size, or none.", c.val2_col, d.name));
    }
    let by = |d: &SwarmDot| d.size.unwrap_or(d.value);
    dots.sort_by(|a, b| by(b).total_cmp(&by(a)).then_with(|| a.name.cmp(&b.name)));
    if let Some(n) = c.top_n.filter(|n| *n > 0 && dots.len() > *n) {
        notes.push(format!("The {n} largest of {} by {}; the others are not shown", count(dots.len()), if sized { &c.val2_col } else { &c.val_col }));
        dots.truncate(n);
    } else if dots.len() > MAX_DOTS {
        return Err(format!("'{}' has {} different values, and a Beeswarm places up to {MAX_DOTS} dots. Pick a column with fewer, filter the table, or use a Dot Strip.", c.cat_col, count(dots.len())));
    }
    notes.insert(0, format!("A dot for each {}{}", c.cat_col, if sized { format!(", its size is {}", c.val2_col) } else { String::new() }));
    left_out(&mut notes, blank, "category or value");
    Ok(made(c, FormD::Beeswarm { size_label: c.val2_col.clone(), dots }, rows, notes))
}

/// The table with the month of each row's date, for a Fan Chart.
pub(crate) fn with_month(lf: LazyFrame, c: &SavedExtendedChart) -> LazyFrame {
    lf.with_column(col(c.date_col.as_str()).cast(DataType::Date).dt().strftime("%Y-%m").alias(FAN_MONTH))
}

/// Fan Chart: the months of the table, then the app's own forecast with the ranges it expects 80% and 95% of the time.
pub(crate) fn fan(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let ahead = c.months_ahead.unwrap_or(6);
    if !(3..=12).contains(&ahead) {
        return Err("A Fan Chart looks 3 to 12 months ahead.".to_string());
    }
    let last = lf.clone().select([col(c.date_col.as_str()).cast(DataType::Date).max().cast(DataType::String).alias("d")]).collect().map_err(|e| format!("The dates of '{}' could not be read: {e}", c.date_col))?;
    let (gs, rows, blank) = groups(with_month(lf, c), c, &[FAN_MONTH], &[&c.val_col], true)?;
    let rate = c.is_rate(&c.val_col);
    let mut months: Vec<(NaiveDate, f64)> = Vec::new();
    for g in &gs {
        let m = NaiveDate::parse_from_str(&format!("{}-01", g.keys[0]), "%Y-%m-%d").map_err(|_| format!("'{}' has a date the calendar does not know ({}).", c.date_col, g.keys[0]))?;
        let v = g.parts[0].value(rate).ok_or_else(|| format!("'{}' has no average rate for {}: its balances are zero, or of both signs.", c.val_col, m.format("%b %Y")))?;
        months.push((m, v));
    }
    months.sort_by_key(|m| m.0);
    let index = |d: NaiveDate| d.year() * 12 + d.month0() as i32;
    if let Some(w) = months.windows(2).find(|w| index(w[1].0) != index(w[0].0) + 1) {
        return Err(format!("'{}' has no month between {} and {}. A forecast needs every month: filter the table to a run of months.", c.date_col, w[0].0.format("%b %Y"), w[1].0.format("%b %Y")));
    }
    let first = months.first().map(|m| m.0).ok_or(NO_ROWS)?;
    let actual: Vec<f64> = months.iter().map(|m| m.1).collect();
    let history = Monthly::new(first.year(), first.month(), actual.clone());
    let f = forecast_series(&c.val_col, &history, &Settings { horizon: ahead, ..Default::default() }).map_err(|e| e.to_string())?;
    let periods = (0..actual.len() + ahead).map(|i| history.label(i)).collect();
    let mut notes = vec![format!("After {} an estimate from past months ({}), with the ranges expected 80% and 95% of the time", history.label(actual.len() - 1), f.kind.label())];
    let day = last.column("d").ok().and_then(|c| c.str().ok().and_then(|c| c.get(0).map(str::to_string))).and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok());
    if let Some(d) = day.filter(|d| d.succ_opt().is_some_and(|n| n.month() == d.month())) {
        notes.push(format!("The last month has dates up to {} only", d.format("%-d %b %Y")));
    }
    notes.extend(f.notes.iter().cloned());
    left_out(&mut notes, blank, "date or value");
    Ok(made(c, FormD::Fan { periods, actual, point: f.point, bands: f.bands }, rows, notes))
}

/// Marimekko: a column for each category as wide as its share of the total, cut into the shares of a second column.
pub(crate) fn marimekko(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let (gs, rows, blank) = groups(lf, c, &[&c.cat_col, &c.level2_col], &[&c.val_col], true)?;
    only_parts(c, &gs)?;
    let mut notes = Vec::new();
    // the names kept on each side, the largest first, and the name of what is combined
    let mut side = |key: usize, most: usize, what: &str| -> (Vec<String>, Option<String>) {
        let mut sums: BTreeMap<&str, f64> = BTreeMap::new();
        for g in &gs {
            *sums.entry(&g.keys[key]).or_default() += g.parts[0].num;
        }
        let mut v: Vec<(&str, f64)> = sums.into_iter().filter(|x| x.1 > 0.0).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        let cut = v.len().saturating_sub(most);
        let mut names: Vec<String> = v.iter().take(if cut > 0 { most } else { v.len() }).map(|x| x.0.to_string()).collect();
        let other = (cut > 0).then(|| other_name(names.iter().any(|n| n == OTHER)));
        if let Some(o) = &other {
            notes.push(format!("{what}: top {most} + Other ({} combined)", count(cut)));
            names.push(o.clone());
        }
        (names, other)
    };
    let (cats, cat_other) = side(0, c.top_n.filter(|n| *n > 0).unwrap_or(MAX_LINES), &c.cat_col);
    let (parts, part_other) = side(1, MAX_PARTS - 1, &c.level2_col);
    let mut grid = vec![vec![0.0_f64; parts.len()]; cats.len()];
    let find = |names: &[String], other: &Option<String>, k: &str| names.iter().position(|n| n == k).or_else(|| other.as_ref().and_then(|o| names.iter().position(|n| n == o)));
    for g in &gs {
        if let (Some(i), Some(j)) = (find(&cats, &cat_other, &g.keys[0]), find(&parts, &part_other, &g.keys[1])) {
            grid[i][j] += g.parts[0].num;
        }
    }
    left_out(&mut notes, blank, "category or value");
    Ok(made(c, FormD::Marimekko { parts, columns: cats.into_iter().zip(grid).collect() }, rows, notes))
}

/// Arc: a half circle of dots, each category as many as its share of the total.
pub(crate) fn arc(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let (gs, rows, blank) = groups(lf, c, &[&c.cat_col], &[&c.val_col], true)?;
    only_parts(c, &gs)?;
    let mut items: Vec<(String, f64)> = gs.into_iter().map(|g| (g.keys[0].clone(), g.parts[0].num)).collect();
    items.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut notes = Vec::new();
    let n = c.top_n.filter(|n| *n > 0).unwrap_or(MAX_PARTS - 1).min(MAX_PARTS - 1);
    if items.len() > n + 1 || (c.top_n.is_some() && items.len() > n) {
        let tail = items.split_off(n);
        notes.push(format!("Top {n} + Other ({} categories combined)", count(tail.len())));
        let name = other_name(items.iter().any(|i| i.0 == OTHER));
        items.push((name, tail.iter().map(|t| t.1).sum()));
    }
    let total: f64 = items.iter().map(|i| i.1).sum();
    let whole = total <= ARC_UNITS && total >= 10.0 && items.iter().all(|i| i.1.fract() == 0.0);
    let dots = if whole { total as usize } else { ARC_DOTS };
    let per_dot = total / dots as f64;
    // whole dots, the ones left over going to the largest remainders, so that they always add up
    let mut given: Vec<usize> = items.iter().map(|i| (i.1 / per_dot + 1e-9).floor() as usize).collect();
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|a, b| (items[*b].1 / per_dot).fract().total_cmp(&(items[*a].1 / per_dot).fract()));
    let left = dots.saturating_sub(given.iter().sum());
    for i in order.into_iter().cycle().take(left) {
        given[i] += 1;
    }
    notes.insert(0, if whole { format!("One dot = 1 {}", c.val_col) } else { format!("One dot = {}% of the total ({})", number(100.0 / dots as f64), number(per_dot)) });
    let small = items.iter().zip(&given).filter(|(i, g)| i.1 > 0.0 && **g == 0).count();
    if small > 0 {
        notes.push(format!("{small} too small for a dot; the list has their numbers"));
    }
    left_out(&mut notes, blank, "category or value");
    let items = items.into_iter().zip(given).map(|((name, v), d)| (name, v, d)).collect();
    Ok(made(c, FormD::Arc { items }, rows, notes))
}

/// The part of a map to show: around the places with room at the edges, or the whole map when they lie across most of it.
fn view(map: (f64, f64, f64, f64), places: &[(f64, f64)]) -> ((f64, f64, f64, f64), bool) {
    let b = places.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)));
    let (w, h) = (map.2 - map.0, map.3 - map.1);
    let (cx, cy) = ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0);
    let share = ((b.2 - b.0) / w).max((b.3 - b.1) / h).max(0.2) * 1.5;
    if share > 0.8 {
        return (map, false);
    }
    let (dx, dy) = (w * share / 2.0, h * share / 2.0);
    ((cx - dx, cy - dy, cx + dx, cy + dy), true)
}

/// Flow Map: an arrow from each place to each other place, as wide as its value. The places are looked up on the map by name.
pub(crate) fn flow_map(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let (gs, rows, blank) = groups(lf, c, &[&c.cat_col, &c.level2_col], &[&c.val_col], true)?;
    only_parts(c, &gs)?;
    let total: f64 = gs.iter().map(|g| g.parts[0].num).sum();
    let mut names: Vec<&str> = gs.iter().flat_map(|g| [g.keys[0].as_str(), g.keys[1].as_str()]).collect();
    names.sort_unstable();
    names.dedup();
    // the map picked, or the one that knows most of the names
    let known = |geo: &maps::GeoFeatureCollection| names.iter().filter(|n| geo.features.iter().any(|f| f.is_called(n))).count();
    let geo = if c.map.trim().is_empty() {
        maps::packs().iter().filter_map(|p| maps::load_geojson_file(&p.path).ok()).map(|g| (known(&g), g)).filter(|g| g.0 > 0).fold(None::<(usize, maps::GeoFeatureCollection)>, |best, g| match best {
            Some(b) if b.0 >= g.0 => Some(b),
            _ => Some(g),
        }).map(|g| g.1)
    } else {
        Some(maps::load_pack(&c.map).map_err(|e| format!("{e:#}"))?).filter(|g| known(g) > 0)
    };
    let geo = geo.ok_or_else(|| {
        let some: Vec<&str> = names.iter().take(3).copied().collect();
        let maps: Vec<String> = maps::packs().into_iter().map(|p| maps::pack_title(&p.id)).collect();
        format!("No place in '{}' or '{}' is on the map ({}\u{2026}). The maps are: {}. Pick columns with these names, or import a map.", c.cat_col, c.level2_col, some.join(", "), maps.join(", "))
    })?;
    let spot = |n: &str| geo.features.iter().position(|f| f.is_called(n));
    let mut sums: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    let (mut unknown, mut lost, mut inside, mut stays) = (Vec::new(), 0.0, 0.0, 0usize);
    for n in &names {
        if spot(n).is_none() {
            unknown.push(n.to_string());
        }
    }
    for g in &gs {
        match (spot(&g.keys[0]), spot(&g.keys[1])) {
            (Some(a), Some(b)) if a == b => {
                inside += g.parts[0].num;
                stays += 1;
            }
            (Some(a), Some(b)) => *sums.entry((a, b)).or_default() += g.parts[0].num,
            _ => lost += g.parts[0].num,
        }
    }
    let mut flows: Vec<((usize, usize), f64)> = sums.into_iter().filter(|f| f.1 > 0.0).collect();
    if flows.is_empty() {
        return Err(format!("No row of '{}' goes from one place on the map to another. Check the From and To columns.", c.val_col));
    }
    flows.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let share = |v: f64| format!("{} ({}% of the total)", number(v), number(v / total * 100.0));
    let mut notes = Vec::new();
    if !unknown.is_empty() {
        let some: Vec<&str> = unknown.iter().take(5).map(String::as_str).collect();
        notes.push(format!("{} not on the map, left out: {}{}: {}", count(unknown.len()), some.join(", "), if unknown.len() > 5 { "\u{2026}" } else { "" }, share(lost)));
    }
    if stays > 0 {
        notes.push(format!("Not drawn: {} that stays in the same place", share(inside)));
    }
    let n = c.top_n.filter(|n| *n > 0).unwrap_or(MAX_FLOWS);
    if flows.len() > n {
        let rest: f64 = flows[n..].iter().map(|f| f.1).sum();
        notes.push(format!("The {n} largest of {} flows; the others are {}", count(flows.len()), share(rest)));
        flows.truncate(n);
    }
    left_out(&mut notes, blank, "place or value");
    // only the places an arrow touches are kept, and the outlines of the map
    let mut used: Vec<usize> = flows.iter().flat_map(|f| [f.0 .0, f.0 .1]).collect();
    used.sort_unstable();
    used.dedup();
    let at = |i: usize| used.iter().position(|u| *u == i).unwrap_or(0);
    let places = used.iter().map(|i| (geo.features[*i].name.clone(), geo.features[*i].centre())).collect();
    let flows = flows.iter().map(|((a, b), v)| Flow { from: at(*a), to: at(*b), value: *v }).collect();
    let shapes = geo.features.iter().flat_map(|f| f.polygons.iter().zip(&f.fills)).map(|(ring, fill)| FlowShape { ring: ring.clone(), fill: fill.clone() }).collect();
    let (bbox, near) = view(geo.bbox, &used.iter().map(|i| geo.features[*i].centre()).collect::<Vec<_>>());
    if near {
        notes.push("Zoomed in on the places with a flow".to_string());
    }
    Ok(made(c, FormD::FlowMap { map: geo.map_name.clone(), bbox, shapes, places, flows }, rows, notes))
}
