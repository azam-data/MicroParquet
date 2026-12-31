//! v6 T6: the numbers of the extended chart forms, each worked out by Polars over every row the table keeps.
//!
//! Every form reads real columns. A rate is averaged weighted by the balance (never added), also in "Other". What was left out is
//! counted in a note, and a table that cannot fill the form is refused with what to pick.

use crate::charts::extended::{Drawing, ExtractedPairs};
use crate::charts::wave_a::WaveAChart;
use crate::charts::wave_b::{day, day_text, CandlestickPoint, GanttTask, SunburstNode, WaveBChart};
use crate::project::SavedExtendedChart;
use chrono::{Datelike, Duration, NaiveDate};
use polars::prelude::*;
use std::collections::BTreeMap;

/// The message when the table has no rows (a dashboard tile words it for the page's filters).
pub const NO_ROWS: &str = "Active table has 0 rows.";
/// The tail of a Top N.
pub const OTHER: &str = "Other";
/// More periods than this do not fit a small panel; the table must be filtered or read by month.
pub const MAX_PERIODS: usize = 400;
/// Without a Top N, more categories than this are shown as the largest ones and "Other".
pub const MAX_PANELS: usize = 12;
/// The most tasks a timeline draws, the earliest first.
pub const MAX_TASKS: usize = 40;

/// One value of one group, kept so that groups can be added together later: a sum, or a weighted average as its two sums.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Part {
    pub(super) num: f64,
    den: f64,
    pos: i64,
    neg: i64,
}

impl Part {
    pub(super) fn plus(self, o: Part) -> Part {
        Part { num: self.num + o.num, den: self.den + o.den, pos: self.pos + o.pos, neg: self.neg + o.neg }
    }

    /// The number, or `None` for a rate whose balances add to zero or have both signs (as `summary::weighted_rate_exprs`).
    pub(crate) fn value(self, rate: bool) -> Option<f64> {
        if !rate {
            return Some(self.num);
        }
        (self.den != 0.0 && !(self.pos > 0 && self.neg > 0)).then(|| self.num / self.den)
    }
}

pub(crate) struct Group {
    pub(crate) keys: Vec<String>,
    pub(crate) parts: Vec<Part>,
}

/// The groups of `lf` by `keys` (text; a date as YYYY-MM-DD) with the parts of each value column. Rows with a blank key, or with a
/// blank first value when `first_needed`, are left out and counted: `(groups, rows read, rows left out)`.
pub(crate) fn groups(lf: LazyFrame, c: &SavedExtendedChart, keys: &[&str], values: &[&str], first_needed: bool) -> Result<(Vec<Group>, usize, usize), String> {
    let schema = lf.clone().collect_schema().map_err(|e| format!("The columns of the table could not be read: {e}"))?;
    let number = |name: &str| {
        let v = col(name).cast(DataType::Float64);
        when(v.clone().is_finite()).then(v).otherwise(lit(NULL).cast(DataType::Float64))
    };
    let mut select: Vec<Expr> = Vec::new();
    let mut keep = lit(true);
    for (i, k) in keys.iter().enumerate() {
        let dt = schema.get(k).ok_or_else(|| format!("The column '{k}' is not in the table any more."))?;
        let text = match dt {
            DataType::Date | DataType::Datetime(_, _) => col(*k).cast(DataType::Date).cast(DataType::String),
            _ => crate::pivot_table::key_text_expr(k, dt).str().strip_chars(lit(NULL)),
        };
        select.push(text.alias(format!("__k{i}")));
        keep = keep.and(col(format!("__k{i}")).is_not_null());
    }
    for (i, v) in values.iter().enumerate() {
        select.push(number(v).alias(format!("__v{i}")));
    }
    let any_rate = values.iter().any(|v| c.is_rate(v));
    if any_rate {
        select.push(number(&c.weight_col).alias("__w"));
    }
    if first_needed && !values.is_empty() {
        keep = keep.and(col("__v0").is_not_null());
    }
    let merged = crate::merged_rows::is_merged(&schema);
    select.extend(crate::merged_rows::carried(merged));
    let count = |e: Expr| crate::merged_rows::count_where(merged, e);
    let mut aggs: Vec<Expr> = vec![count(col("__keep")).alias("__rows")];
    for (i, v) in values.iter().enumerate() {
        let x = || col(format!("__v{i}")).filter(col("__keep"));
        if c.is_rate(v) {
            let both = || col("__keep").and(col(format!("__v{i}")).is_not_null()).and(col("__w").is_not_null());
            aggs.push((col(format!("__v{i}")) * col("__w")).filter(both()).sum().alias(format!("__n{i}")));
            aggs.push(col("__w").filter(both()).sum().alias(format!("__d{i}")));
            aggs.push(count(both().and(col("__w").gt(lit(0.0)))).alias(format!("__p{i}")));
            aggs.push(count(both().and(col("__w").lt(lit(0.0)))).alias(format!("__g{i}")));
        } else {
            aggs.push(x().sum().alias(format!("__n{i}")));
        }
    }
    aggs.push(crate::merged_rows::count(merged).alias("__all"));
    let by: Vec<Expr> = if keys.is_empty() { vec![lit("all").alias("__one")] } else { (0..keys.len()).map(|i| col(format!("__k{i}"))).collect() };
    let df = lf
        .select(select)
        .with_column(keep.alias("__keep"))
        .group_by(by)
        .agg(aggs)
        .with_streaming(true)
        .collect()
        .map_err(|e| format!("The chart's numbers could not be worked out: {e}"))?;
    let (mut out, mut all, mut kept) = (Vec::new(), 0usize, 0usize);
    let nums = |name: &str| -> Vec<i64> { df.column(name).ok().and_then(|c| c.cast(&DataType::Int64).ok()).and_then(|c| c.i64().ok().map(|x| x.into_iter().map(|v| v.unwrap_or(0)).collect())).unwrap_or_default() };
    let (rows, alls) = (nums("__rows"), nums("__all"));
    let key_cols: Vec<StringChunked> = (0..keys.len()).filter_map(|i| df.column(&format!("__k{i}")).ok().and_then(|c| c.str().ok().cloned())).collect();
    // one cast per value column, not one per group
    let mut parts: Vec<Vec<Part>> = Vec::new();
    for (i, v) in values.iter().enumerate() {
        let read = |p: &str| -> Vec<f64> { df.column(&format!("{p}{i}")).ok().and_then(|c| c.cast(&DataType::Float64).ok()).and_then(|c| c.f64().ok().map(|x| x.into_iter().map(|v| v.unwrap_or(0.0)).collect())).unwrap_or_default() };
        let n = read("__n");
        parts.push(if c.is_rate(v) {
            let (d, p, g) = (read("__d"), read("__p"), read("__g"));
            (0..n.len()).map(|r| Part { num: n[r], den: d[r], pos: p[r] as i64, neg: g[r] as i64 }).collect()
        } else {
            n.into_iter().map(|num| Part { num, ..Default::default() }).collect()
        });
    }
    for r in 0..df.height() {
        all += alls.get(r).copied().unwrap_or(0) as usize;
        let n = rows.get(r).copied().unwrap_or(0) as usize;
        if n == 0 {
            continue;
        }
        kept += n;
        out.push(Group { keys: key_cols.iter().map(|k| k.get(r).unwrap_or("").to_string()).collect(), parts: parts.iter().filter_map(|p| p.get(r).copied()).collect() });
    }
    if all == 0 {
        return Err(NO_ROWS.to_string());
    }
    if out.is_empty() {
        return Err(format!("All {} rows have a blank in the chart's columns. Pick other columns.", crate::models::format_with_commas(all as f64, 0)));
    }
    Ok((out, all, all - kept))
}

/// What a form's numbers come with: the rows read and what the reader must know.
pub(crate) struct Worked {
    pub pairs: ExtractedPairs,
    pub own: Option<Drawing>,
    pub rows: usize,
    pub notes: Vec<String>,
}

pub(crate) fn left_out(notes: &mut Vec<String>, n: usize, what: &str) {
    if n > 0 {
        notes.push(format!("{} rows with a blank {what} left out", crate::models::format_with_commas(n as f64, 0)));
    }
}

pub(crate) fn no_rate(notes: &mut Vec<String>, n: usize, what: &str) {
    if n > 0 {
        notes.push(format!("{n} {what} left out: no average rate (their balances are zero, or of both signs)"));
    }
}

pub(super) const NO_NUMBERS: &str = "No category has a number to draw: every average rate is missing (the balances are zero, or of both signs).";

/// The category forms (Combo, Funnel, Radar, Pareto, Slope, and the map's regions): one or two values per category.
pub(crate) fn pairs(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let two = !c.val2_col.is_empty();
    let values: Vec<&str> = if two { vec![&c.val_col, &c.val2_col] } else { vec![&c.val_col] };
    let (mut gs, rows, blank) = groups(lf, c, &[&c.cat_col], &values, true)?;
    let rate = [c.is_rate(&c.val_col), two && c.is_rate(&c.val2_col)];
    let mut notes = Vec::new();
    let known = |g: &Group| g.parts.iter().enumerate().all(|(i, p)| p.value(rate[i]).is_some());
    let first = |g: &Group| g.parts[0].value(rate[0]).unwrap_or(0.0);
    let mut other = 0usize;
    if let Some(n) = c.top_n.filter(|&n| n > 0 && gs.len() > n) {
        gs.sort_by(|a, b| first(b).total_cmp(&first(a)).then_with(|| a.keys.cmp(&b.keys)));
        let tail = gs.split_off(n);
        other = tail.len();
        let parts = (0..values.len()).map(|i| tail.iter().fold(Part::default(), |s, g| s.plus(g.parts[i]))).collect();
        let name = other_name(gs.iter().any(|g| g.keys[0] == OTHER));
        gs.push(Group { keys: vec![name], parts });
        notes.push(format!("Top {n} + Other ({other} categories combined)"));
    } else {
        gs.sort_by(|a, b| a.keys.cmp(&b.keys));
    }
    left_out(&mut notes, blank, "category or value");
    let before = gs.len();
    gs.retain(known);
    no_rate(&mut notes, before - gs.len(), "categories");
    if gs.is_empty() {
        return Err(NO_NUMBERS.to_string());
    }
    let take = |i: usize| -> Vec<f64> { gs.iter().filter_map(|g| g.parts.get(i).and_then(|p| p.value(rate[i]))).collect() };
    let v1 = take(0);
    let v2 = if two { take(1) } else { Vec::new() };
    let pairs = ExtractedPairs { cats: gs.iter().map(|g| g.keys[0].clone()).collect(), v1, v2, blank_count: blank, other_count: other };
    Ok(Worked { pairs, own: None, rows, notes })
}

/// Gauge: the whole table's value against the whole table's target column, or against the target typed.
pub(crate) fn gauge(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let column = !c.target_col.is_empty();
    if column && c.is_rate(&c.val_col) != c.is_rate(&c.target_col) {
        return Err(format!("'{}' and '{}' can't be compared: one is a rate and the other is not. Pick a target in the same unit.", c.val_col, c.target_col));
    }
    let values: Vec<&str> = if column { vec![&c.val_col, &c.target_col] } else { vec![&c.val_col] };
    let (gs, rows, _) = groups(lf, c, &[], &values, false)?;
    let read = |i: usize, name: &str| gs.first().and_then(|g| g.parts.get(i)).and_then(|p| p.value(c.is_rate(name))).ok_or_else(|| format!("'{name}' has no average rate: its balances are zero, or of both signs."));
    let value = read(0, &c.val_col)?;
    let (target, target_label) = match (column, c.target) {
        (true, _) => (read(1, &c.target_col)?, c.target_col.clone()),
        (false, Some(t)) if t.is_finite() => (t, "Target".to_string()),
        _ => return Err(NO_TARGET.to_string()),
    };
    // the scale runs from zero (or below, for a negative number) past the larger of the two
    let (lo, hi) = (value.min(target).min(0.0), value.max(target).max(0.0));
    let step = crate::charts::axis::nice_step((hi - lo).max(1e-9) * 1.1, 5);
    let (min, max) = ((lo / step).floor() * step, ((hi * 1.02) / step).ceil() * step);
    let unit = if c.is_rate(&c.val_col) { "%" } else { "" }.to_string();
    let notes = if c.is_rate(&c.val_col) { vec![format!("Average weighted by {}", c.weight_col)] } else { Vec::new() };
    let own = WaveAChart::Gauge { title: String::new(), value_label: c.val_col.clone(), value, target_label, target, unit, min, max };
    Ok(Worked { pairs: Default::default(), own: Some(Drawing::A(own)), rows, notes })
}

/// What a gauge without a target says.
pub const NO_TARGET: &str = "A gauge needs a target: pick the target column, or type the target.";

/// A period written as a month ("Jan-2026", "January 2026", "2026-01", "01/2026"), as its first day.
fn month_of(s: &str) -> Option<NaiveDate> {
    ["%d %b-%Y", "%d %b %Y", "%d %B %Y", "%d %B-%Y", "%d %b-%y", "%d %b %y", "%d %Y-%m", "%d %m/%Y"].iter().find_map(|f| NaiveDate::parse_from_str(&format!("01 {s}"), f).ok())
}

/// The periods of a chart, in time order.
pub(super) struct Timeline {
    pub periods: Vec<String>,
    /// Where each period sits, 0 to 1 (dates by their real distance).
    pub at: Vec<f64>,
    /// The place of each period, by its text in the table.
    pub place: BTreeMap<String, usize>,
}

/// Puts the values of a period column in time order: dates and months by the calendar, anything else by its text.
pub(super) fn timeline(mut names: Vec<String>, column: &str, form: &str) -> Result<Timeline, String> {
    names.sort();
    names.dedup();
    if names.len() > MAX_PERIODS {
        return Err(format!("'{column}' has {} different values, and a {form} chart draws up to {MAX_PERIODS}. Filter the table, or pick a month column.", crate::models::format_with_commas(names.len() as f64, 0)));
    }
    if names.len() < 2 {
        return Err(format!("'{column}' has one value only ({}). {form} needs at least two periods.", names.first().map(String::as_str).unwrap_or("")));
    }
    let dates: Option<Vec<NaiveDate>> = names.iter().map(|n| day(n).or_else(|| month_of(n))).collect();
    let mut order: Vec<usize> = (0..names.len()).collect();
    match &dates {
        Some(d) => order.sort_by_key(|i| d[*i]),
        None => order.sort_by_key(|i| crate::engine::natural_sort_key(&names[*i])),
    }
    let last = (names.len() - 1) as f64;
    let at: Vec<f64> = match &dates {
        Some(d) => {
            let (a, b) = (d[order[0]], d[order[names.len() - 1]]);
            order.iter().map(|i| (d[*i] - a).num_days() as f64 / ((b - a).num_days() as f64).max(1.0)).collect()
        }
        None => (0..names.len()).map(|i| i as f64 / last).collect(),
    };
    let periods = order.iter().map(|i| day(&names[*i]).map(day_text).unwrap_or_else(|| names[*i].clone())).collect();
    let place = order.iter().enumerate().map(|(k, i)| (names[*i].clone(), k)).collect();
    Ok(Timeline { periods, at, place })
}

/// Small Multiples: one panel per category, one point per period of the period column. Nothing is added up across periods.
pub(crate) fn panels(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let (gs, rows, blank) = groups(lf, c, &[&c.cat_col, &c.date_col], &[&c.val_col], true)?;
    let rate = c.is_rate(&c.val_col);
    let Timeline { periods, at, place } = timeline(gs.iter().map(|g| g.keys[1].clone()).collect(), &c.date_col, "Small Multiples")?;
    let mut by: BTreeMap<String, Vec<Option<Part>>> = BTreeMap::new();
    for g in &gs {
        if let Some(k) = place.get(g.keys[1].as_str()) {
            by.entry(g.keys[0].clone()).or_insert_with(|| vec![None; periods.len()])[*k] = Some(g.parts[0]);
        }
    }
    let mut list: Vec<(String, Vec<Option<Part>>)> = by.into_iter().collect();
    let mut notes = Vec::new();
    let n = c.top_n.filter(|n| *n > 0).or((list.len() > MAX_PANELS).then_some(MAX_PANELS - 1));
    if let Some(n) = n.filter(|n| list.len() > *n) {
        // the largest at the last period they have
        let size = |v: &[Option<Part>]| v.iter().rev().flatten().next().and_then(|p| p.value(rate)).unwrap_or(0.0);
        list.sort_by(|a, b| size(&b.1).total_cmp(&size(&a.1)).then_with(|| a.0.cmp(&b.0)));
        let tail = list.split_off(n);
        let sum = (0..periods.len()).map(|k| tail.iter().filter_map(|t| t.1[k]).reduce(Part::plus)).collect();
        let name = other_name(list.iter().any(|l| l.0 == OTHER));
        list.push((name, sum));
        notes.push(format!("Top {n} (latest period) + Other ({} categories combined)", tail.len()));
    }
    left_out(&mut notes, blank, "category, period or value");
    let panels: Vec<(String, Vec<Option<f64>>)> = list.into_iter().map(|(k, v)| (k, v.into_iter().map(|p| p.and_then(|p| p.value(rate))).collect())).collect();
    if panels.iter().all(|(_, v)| v.iter().all(Option::is_none)) {
        return Err(NO_NUMBERS.to_string());
    }
    let cols = (panels.len() as f64).sqrt().ceil() as usize;
    let own = WaveAChart::SmallMultiples { title: String::new(), periods, at, panels, cols };
    Ok(Worked { pairs: Default::default(), own: Some(Drawing::A(own)), rows, notes })
}

/// The name of the combined tail: a table with its own category "Other" keeps the two apart.
pub(super) fn other_name(taken: bool) -> String {
    if taken { format!("{OTHER} (combined)") } else { OTHER.to_string() }
}

/// Keeps the `n` largest of a list and adds the others up as "Other": `(list, how many went into Other)`.
fn largest(mut v: Vec<(String, f64)>, n: usize) -> (Vec<(String, f64)>, usize) {
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    if v.len() <= n + 1 {
        return (v, 0);
    }
    let tail = v.split_off(n);
    v.push((OTHER.to_string(), tail.iter().map(|t| t.1).sum()));
    (v, tail.len())
}

/// Sunburst: the value by the first level, and inside each by the second level.
pub(crate) fn sunburst(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let (gs, rows, blank) = groups(lf, c, &[&c.cat_col, &c.level2_col], &[&c.val_col], true)?;
    if let Some(g) = gs.iter().find(|g| g.parts[0].num < 0.0) {
        return Err(format!("'{}' is negative for {} \u{203a} {}, and a ring can't show a negative share. Pick another value, or filter the table.", c.val_col, g.keys[0], g.keys[1]));
    }
    let mut by: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    for g in gs {
        *by.entry(g.keys[0].clone()).or_default().entry(g.keys[1].clone()).or_default() += g.parts[0].num;
    }
    let mut notes = Vec::new();
    let totals: Vec<(String, f64)> = by.iter().map(|(k, v)| (k.clone(), v.values().sum())).collect();
    if totals.iter().all(|t| t.1 == 0.0) {
        return Err(format!("'{}' adds up to zero, so there are no shares to draw.", c.val_col));
    }
    let n = c.top_n.filter(|n| *n > 0).unwrap_or(MAX_PANELS);
    let (mut first, cut) = largest(totals, n);
    if cut > 0 {
        notes.push(format!("Top {n} + Other ({cut} categories combined)"));
        let name = other_name(by.contains_key(OTHER));
        let kept: Vec<&String> = first.iter().take(n).map(|f| &f.0).collect();
        let mut rest: BTreeMap<String, f64> = BTreeMap::new();
        for (_, kids) in by.iter().filter(|(k, _)| !kept.contains(k)) {
            for (k, v) in kids {
                *rest.entry(k.clone()).or_default() += v;
            }
        }
        by.insert(name.clone(), rest);
        if let Some(l) = first.last_mut() {
            l.0 = name;
        }
    }
    let mut small = 0usize;
    let roots = first
        .into_iter()
        .map(|(name, _)| {
            let (kids, k) = largest(by.get(&name).map(|m| m.iter().map(|(a, b)| (a.clone(), *b)).collect()).unwrap_or_default(), MAX_PANELS);
            small += k;
            SunburstNode { name, value: None, children: kids.into_iter().map(|(name, v)| SunburstNode { name, value: Some(v), children: Vec::new() }).collect() }
        })
        .collect();
    if small > 0 {
        notes.push(format!("Second ring: the {MAX_PANELS} largest of each, the other {small} combined as Other"));
    }
    left_out(&mut notes, blank, "level or value");
    Ok(Worked { pairs: Default::default(), own: Some(Drawing::B(WaveBChart::Sunburst { title: String::new(), roots })), rows, notes })
}

/// The value of each date, earliest first, with what was read.
fn by_date(lf: LazyFrame, c: &SavedExtendedChart) -> Result<(Vec<(NaiveDate, f64)>, usize, Vec<String>), String> {
    let (gs, rows, blank) = groups(lf, c, &[&c.date_col], &[&c.val_col], true)?;
    let rate = c.is_rate(&c.val_col);
    let all = gs.len();
    let mut v: Vec<(NaiveDate, f64)> = gs.iter().filter_map(|g| Some((day(&g.keys[0])?, g.parts[0].value(rate)?))).collect();
    v.sort_by_key(|x| x.0);
    let mut notes = Vec::new();
    left_out(&mut notes, blank, "date or value");
    no_rate(&mut notes, all - v.len(), "dates");
    if v.is_empty() {
        return Err(NO_NUMBERS.to_string());
    }
    Ok((v, rows, notes))
}

/// Calendar: each date of the latest year at its own place.
pub(crate) fn calendar(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let (v, rows, mut notes) = by_date(lf, c)?;
    let year = v.last().map(|x| x.0.year()).unwrap_or_default();
    let entries: Vec<(String, f64)> = v.iter().filter(|x| x.0.year() == year).map(|(d, x)| (d.format("%Y-%m-%d").to_string(), *x)).collect();
    if entries.len() < v.len() {
        notes.insert(0, format!("{year} only, the latest year; {} earlier dates are not shown", v.len() - entries.len()));
    }
    Ok(Worked { pairs: Default::default(), own: Some(Drawing::B(WaveBChart::CalendarHeatmap { title: String::new(), year, entries })), rows, notes })
}

/// Candlestick: the daily totals, summed up per week, month or year: open = the first date, close = the last, high and low = the
/// largest and smallest day. The shortest period with enough dates in a candle is used.
pub(crate) fn candles(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let (v, rows, mut notes) = by_date(lf, c)?;
    let span = v.last().zip(v.first()).map(|(b, a)| (b.0 - a.0).num_days()).unwrap_or(0);
    type Start = fn(NaiveDate) -> Option<NaiveDate>;
    let week: Start = |d| d.checked_sub_signed(Duration::days(d.weekday().num_days_from_sunday() as i64));
    let month: Start = |d| d.with_day(1);
    let year: Start = |d| NaiveDate::from_ymd_opt(d.year(), 1, 1);
    let sizes: [(&str, Start, &str, bool); 3] = [("week, from Sunday", week, "%d %b %y", span <= 210), ("month", month, "%b %Y", span <= 366 * 5), ("year", year, "%Y", true)];
    // three dates a candle on average, or else two
    for (need, (word, start, label, fits)) in [3, 2].into_iter().flat_map(|n| sizes.map(|s| (n, s))) {
        if !fits {
            continue;
        }
        let mut by: BTreeMap<NaiveDate, Vec<f64>> = BTreeMap::new();
        for (d, x) in &v {
            by.entry(start(*d).unwrap_or(*d)).or_default().push(*x);
        }
        if v.len() < need * by.len() {
            continue;
        }
        let points = by
            .iter()
            .map(|(d, x)| CandlestickPoint {
                label: d.format(label).to_string(),
                open: x.first().copied().unwrap_or(0.0),
                close: x.last().copied().unwrap_or(0.0),
                low: x.iter().copied().fold(f64::INFINITY, f64::min),
                high: x.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            })
            .collect();
        notes.insert(0, format!("One candle per {word}: first, highest, lowest and last day of {}", c.val_col));
        return Ok(Worked { pairs: Default::default(), own: Some(Drawing::B(WaveBChart::Candlestick { title: String::new(), points })), rows, notes });
    }
    Err(format!("'{}' has too few dates for a Candlestick: a week, a month or a year needs at least two dates. A line chart suits this table.", c.date_col))
}

/// Gantt: one bar per task, from its earliest start date to its latest end date.
pub(crate) fn gantt(lf: LazyFrame, c: &SavedExtendedChart) -> Result<Worked, String> {
    let schema = lf.clone().collect_schema().map_err(|e| format!("The columns of the table could not be read: {e}"))?;
    let dt = schema.get(c.cat_col.as_str()).cloned().unwrap_or(DataType::String);
    let days = |n: &str| col(n).cast(DataType::Date).cast(DataType::Int32).cast(DataType::Int64);
    let ok = || col("k").is_not_null().and(col("a").is_not_null()).and(col("b").is_not_null()).fill_null(lit(false));
    let good = || ok().and(col("b").gt_eq(col("a"))).fill_null(lit(false));
    let df = lf
        .select([crate::pivot_table::key_text_expr(&c.cat_col, &dt).str().strip_chars(lit(NULL)).alias("k"), days(&c.date_col).alias("a"), days(&c.end_col).alias("b")])
        .with_columns([ok().alias("ok"), good().alias("good")])
        .group_by([col("k")])
        .agg([
            col("a").filter(col("good")).min().alias("a"),
            col("b").filter(col("good")).max().alias("b"),
            col("ok").cast(DataType::Int64).sum().alias("ok"),
            col("good").cast(DataType::Int64).sum().alias("good"),
            len().cast(DataType::Int64).alias("n"),
        ])
        .with_streaming(true)
        .collect()
        .map_err(|e| format!("The chart's dates could not be read: {e}"))?;
    let ints = |n: &str| -> Vec<Option<i64>> { df.column(n).ok().and_then(|c| c.i64().ok().map(|x| x.into_iter().collect())).unwrap_or_default() };
    let sum = |v: &[Option<i64>]| v.iter().flatten().sum::<i64>() as usize;
    let (rows, ok, good) = (sum(&ints("n")), sum(&ints("ok")), sum(&ints("good")));
    if rows == 0 {
        return Err(NO_ROWS.to_string());
    }
    let mut tasks: Vec<(String, i64, i64)> = Vec::new();
    if let Ok(k) = df.column("k").and_then(|c| c.str()) {
        for ((k, a), b) in k.into_iter().zip(ints("a")).zip(ints("b")) {
            if let (Some(k), Some(a), Some(b)) = (k, a, b) {
                tasks.push((k.to_string(), a, b));
            }
        }
    }
    tasks.sort_by(|x, y| (x.1, x.2, &x.0).cmp(&(y.1, y.2, &y.0)));
    let first = tasks.first().map(|t| t.1).ok_or_else(|| format!("No row has a task with '{}' on or after '{}'. Check the two date columns.", c.end_col, c.date_col))?;
    let mut notes = Vec::new();
    let most = c.top_n.filter(|n| *n > 0).unwrap_or(MAX_TASKS);
    if tasks.len() > most {
        notes.push(format!("The first {most} of {} tasks by start date", crate::models::format_with_commas(tasks.len() as f64, 0)));
        tasks.truncate(most);
    }
    left_out(&mut notes, rows - ok, "task or date");
    if ok > good {
        notes.push(format!("{} rows left out: they end before they start", crate::models::format_with_commas((ok - good) as f64, 0)));
    }
    let first_day = NaiveDate::from_ymd_opt(1970, 1, 1).and_then(|d| d.checked_add_signed(Duration::days(first))).ok_or("The start dates are outside the calendar.")?.format("%Y-%m-%d").to_string();
    let tasks = tasks.into_iter().map(|(name, a, b)| GanttTask { name, start_day: a - first, end_day: b - first }).collect();
    Ok(Worked { pairs: Default::default(), own: Some(Drawing::B(WaveBChart::GanttTimeline { title: String::new(), first_day, tasks })), rows, notes })
}
