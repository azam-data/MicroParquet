//! The group-bys of a pivot over kept rows (`fast_rows`): the same frames `pivot_table` and `pivot_time` get from a query over the
//! file, with the same column names, so everything after them (order, totals, layout, notes) is one piece of code.

use crate::fast_group::{group, Level, QuickMap, Want};
use crate::fast_rows::{Coded, KeptTable};
use crate::measures::{DayStats, TimeAgg};
use crate::models::*;
use crate::pivot_time::DaySeries;
use anyhow::{Context, Result};
use polars::prelude::*;
use std::sync::Arc;

fn frame(columns: Vec<Series>) -> Result<DataFrame> {
    DataFrame::new(columns).context("Could not calculate the pivot table")
}

fn fields(spec: &PivotSpec) -> Vec<&String> {
    spec.rows.iter().chain(spec.columns.iter()).collect()
}

/// Reads every column the pivot needs in one go.
fn load(t: &KeptTable, spec: &PivotSpec, texts: &[&str], numbers: &[&str]) -> Result<()> {
    let made = |n: &str| spec.date_fields.iter().any(|f| f.name == n) || spec.model_fields.iter().any(|f| f.name == n);
    let mut labels: Vec<String> = fields(spec).into_iter().cloned().collect();
    labels.extend(spec.filters.iter().filter(|f| !f.values.is_empty()).map(|f| f.field.clone()));
    labels.extend(texts.iter().map(|s| s.to_string()));
    let from: Vec<String> = spec.date_fields.iter().filter(|f| labels.contains(&f.name)).map(|f| f.column.clone()).collect();
    labels.extend(from);
    labels.retain(|n| !made(n));
    let numbers: Vec<String> = numbers.iter().filter(|n| !made(n)).map(|s| s.to_string()).collect();
    t.load(&labels, &numbers)
}

fn weight_of(v: &PivotValue) -> Option<&str> {
    v.weight_col.as_deref().map(str::trim).filter(|w| !w.is_empty())
}

fn key_column(i: usize, k: &Coded, codes: &[u32]) -> Series {
    let texts: StringChunked = codes.iter().map(|&c| k.labels[c as usize].as_deref()).collect();
    texts.with_name(format!("__k{i}").as_str().into()).into_series()
}

/// One frame for each level of the pivot: `__k{i}` its labels, `__o{i}` their order (first level only), `__a{j}` the values and
/// `__m{j}` whether a weighted average has weights of both signs. `None` when this pivot has to be grouped the usual way.
pub fn levels(t: &KeptTable, spec: &PivotSpec, schema: &Schema, levels: &[Vec<usize>], order_keys: &[usize]) -> Result<Option<Vec<DataFrame>>> {
    let plain = |v: &&PivotValue| v.time.is_none() && v.agg != PivotAgg::Formula;
    let counted = |v: &PivotValue| matches!(v.agg, PivotAgg::Count | PivotAgg::CountDistinct);
    let texts: Vec<&str> = spec.values.iter().filter(plain).filter(|v| counted(v)).map(|v| v.field.as_str()).collect();
    let mut numbers: Vec<&str> = spec.values.iter().filter(plain).filter(|v| !counted(v)).map(|v| v.field.as_str()).collect();
    numbers.extend(spec.values.iter().filter(plain).filter(|v| v.agg == PivotAgg::WeightedAvg).filter_map(weight_of));
    load(t, spec, &texts, &numbers)?;
    let keys: Vec<Arc<Coded>> = fields(spec).into_iter().map(|f| t.coded(f, spec, schema)).collect::<Result<_>>()?;
    let keep = t.filtered(spec, schema)?;
    let mut wants = Vec::new();
    for v in &spec.values {
        if !plain(&v) {
            // worked out later, cell by cell; this only keeps the cell alive
            wants.push(Want::Rows);
            continue;
        }
        wants.push(match v.agg {
            PivotAgg::Count => Want::Count(t.coded(&v.field, spec, schema)?),
            PivotAgg::CountDistinct => {
                let c = t.coded(&v.field, spec, schema)?;
                let order = t.order(&v.field, spec, &c);
                Want::Distinct(c, order)
            }
            PivotAgg::Average => Want::Average(t.nums(&v.field, spec)?),
            PivotAgg::Min => Want::Min(t.nums(&v.field, spec)?),
            PivotAgg::Max => Want::Max(t.nums(&v.field, spec)?),
            PivotAgg::WeightedAvg => {
                let Some(w) = weight_of(v) else { return Ok(None) };
                Want::Weighted(t.nums(&v.field, spec)?, t.nums(w, spec)?)
            }
            PivotAgg::Sum | PivotAgg::Formula => Want::Sum(t.nums(&v.field, spec)?),
        });
    }
    let Some(done) = group(t.rows(), &keys, keep.as_ref().map(|k| k.as_slice()), &wants, levels) else {
        return Ok(None);
    };
    // too many rows is said before their labels are written out
    let on_rows: Vec<usize> = (0..spec.rows.len()).collect();
    if let Some(at) = levels.iter().position(|l| *l == on_rows) {
        crate::pivot_table::check_row_count(done[at].groups)?;
    }
    let mut out = Vec::with_capacity(done.len());
    for (n, (level, on)) in done.into_iter().zip(levels).enumerate() {
        let Level { codes, columns, .. } = level;
        let mut s: Vec<Series> = Vec::new();
        for (&i, codes) in on.iter().zip(&codes) {
            s.push(key_column(i, &keys[i], codes));
            if n == 0 && order_keys.contains(&i) {
                let places: Vec<Option<f64>> = codes.iter().map(|&c| keys[i].orders[c as usize]).collect();
                s.push(Series::new(format!("__o{i}").as_str().into(), places));
            }
        }
        for (j, c) in columns.into_iter().enumerate() {
            s.push(Series::new(format!("__a{j}").as_str().into(), c.values));
            if !c.mixed.is_empty() {
                s.push(Series::new(format!("__m{j}").as_str().into(), c.mixed.into_iter().map(i64::from).collect::<Vec<_>>()));
            }
        }
        out.push(frame(s)?);
    }
    Ok(Some(out))
}

/// One value of a daily series: what `pivot_time` reads of a column.
pub struct DayWant<'a> {
    pub column: &'a str,
    pub agg: TimeAgg,
    pub weight: Option<&'a str>,
}

/// The daily figures behind the time values, one series for each set of keys in `wanted`: for each key, date and
/// value its sum, count, distinct count, sum of value x weight and sum of the weight. `conditions` are a named measure's filters.
pub(crate) fn days(t: &KeptTable, spec: &PivotSpec, schema: &Schema, date_column: &str, conditions: &[FilterCondition], values: &[DayWant], wanted: &[Vec<usize>]) -> Result<Option<Vec<DaySeries>>> {
    let mut texts: Vec<&str> = values.iter().filter(|v| !v.agg.needs_number()).map(|v| v.column).collect();
    texts.push(date_column);
    let mut numbers: Vec<&str> = values.iter().filter(|v| v.agg.needs_number()).map(|v| v.column).collect();
    numbers.extend(values.iter().filter(|v| v.agg == TimeAgg::WAvgAtClosing).filter_map(|v| v.weight));
    load(t, spec, &texts, &numbers)?;
    let day = t.days(date_column)?;
    let mut keep = t.filtered(spec, schema)?.map(|k| k.as_ref().clone());
    if !conditions.is_empty() {
        let meets = t.meeting(conditions, spec)?;
        match keep.as_mut() {
            Some(k) => k.iter_mut().zip(meets.iter()).for_each(|(k, m)| *k &= m),
            None => keep = Some(meets.as_ref().clone()),
        }
    }
    if let Some(blank) = day.blank {
        let k = keep.get_or_insert_with(|| vec![true; t.rows()]);
        k.iter_mut().zip(day.codes.iter()).for_each(|(k, c)| *k &= *c != blank);
    }
    // only the keys some level uses are grouped by; the day is the last key
    let fields = fields(spec);
    let used: Vec<usize> = (0..fields.len()).filter(|i| wanted.iter().any(|w| w.contains(i))).collect();
    let mut keys: Vec<Arc<Coded>> = used.iter().map(|&i| t.coded(fields[i], spec, schema)).collect::<Result<_>>()?;
    keys.push(day.clone());
    let at = |i: &usize| used.iter().position(|u| u == i);
    let levels: Vec<Vec<usize>> = wanted.iter().map(|w| w.iter().filter_map(at).chain(std::iter::once(used.len())).collect()).collect();
    // each value has the figures its aggregation reads (`measures::Measured`); the others stay 0
    let mut wants = Vec::new();
    let mut goes: Vec<(usize, Put)> = Vec::new();
    let mut add = |want: Want, n: usize, put: Put| {
        wants.push(want);
        goes.push((n, put));
    };
    for (n, v) in values.iter().enumerate() {
        match v.agg {
            TimeAgg::CountAtClosing => add(Want::Count(t.coded(v.column, spec, schema)?), n, |s, x| s.count = x),
            TimeAgg::DistinctCountAtClosing => {
                let c = t.coded(v.column, spec, schema)?;
                let order = t.order(v.column, spec, &c);
                add(Want::Distinct(c, order), n, |s, x| s.distinct = x);
            }
            TimeAgg::WAvgAtClosing => {
                let Some(w) = v.weight else { return Ok(None) };
                let (x, w) = (t.nums(v.column, spec)?, t.nums(w, spec)?);
                add(Want::SumProduct(x, w.clone()), n, |s, x| s.weighted = x);
                add(Want::Sum(w), n, |s, x| s.weight = x);
            }
            _ => add(Want::Sum(t.nums(v.column, spec)?), n, |s, x| s.sum = x),
        }
    }
    let Some(done) = group(t.rows(), &keys, keep.as_deref(), &wants, &levels) else {
        return Ok(None);
    };
    Ok(Some(done.into_iter().zip(wanted).map(|(level, on)| day_series(level, on.iter().filter_map(at).map(|k| &keys[k]).collect(), &day, &goes, values.len())).collect()))
}

/// Puts a figure in its place.
type Put = fn(&mut DayStats, f64);

fn day_series(level: Level, keys: Vec<&Arc<Coded>>, day: &Coded, goes: &[(usize, Put)], width: usize) -> DaySeries {
    let mut stats = vec![DayStats::default(); level.groups * width];
    for ((n, put), column) in goes.iter().zip(&level.columns) {
        for (line, v) in column.values.iter().enumerate() {
            // a total that is not a number counts as 0, as in the query over the file
            put(&mut stats[line * width + n], v.filter(|x| x.is_finite()).unwrap_or(0.0));
        }
    }
    let mut out = DaySeries { keys: Default::default(), days: Vec::new(), stats, width };
    // the keys are told apart by their codes; the label texts are copied once for each key
    let mut known: QuickMap<u64, usize> = QuickMap::default();
    let sizes: Vec<u64> = keys.iter().map(|k| k.labels.len().max(1) as u64).collect();
    let Some((dates, codes)) = level.codes.split_last() else { return out };
    for (line, date) in dates.iter().enumerate() {
        let Some(date) = day.orders[*date as usize].and_then(|d| crate::dates::date_from_days(d as i32)) else { continue };
        let place = codes.iter().zip(&sizes).fold(0u64, |p, (c, size)| p * size + c[line] as u64);
        let at = *known.entry(place).or_insert(out.days.len());
        if at == out.days.len() {
            out.days.push(Vec::new());
            out.keys.insert(keys.iter().zip(codes).map(|(k, c)| k.labels[c[line] as usize].clone()).collect(), at);
        }
        out.days[at].push((date, line));
    }
    out
}
