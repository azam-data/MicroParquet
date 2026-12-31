//! The merged table of an item: the rows of its table added up to the groups its page can show (`Needs`), so that any level and any
//! pick is worked out from it by the app's own calculation, as from the rows themselves. No row of the author's table is in it, unless
//! a group happens to be one row.

use super::needs::{flag_name, Needs, RowTest, Table, Use, KEEP};
use crate::dashboard::PageFilter;
use crate::merged_rows::ROWS;
use crate::model::{KeyPair, Link, LookupAs, LookupWant, ModelFieldRef};
use crate::models::FilterCondition;
use anyhow::{anyhow, Context, Result};
use polars::prelude::*;
use std::collections::BTreeSet;

const IX: &str = "__mp_ix";
/// The key of a stored lookup.
const LOOKUP_KEY: &str = "__mp_key";
/// A key that no lookup row has: "(no match)".
const NO_MATCH: i64 = -1;

/// A lookup as the file keeps it: only the values of the used fields, once each.
pub struct HeldLookup {
    pub link: Link,
    pub table: DataFrame,
}

pub struct Merged {
    pub table: DataFrame,
    pub lookups: Vec<HeldLookup>,
    /// A pick that is always on: the rows the author's own filters keep.
    pub always: Option<PageFilter>,
}

/// Which rows pass, by their place.
fn passing(rows: &LazyFrame, height: usize, test: &RowTest, schema: &Schema) -> Result<Vec<bool>> {
    let left = match test {
        RowTest::Conditions(c) => crate::engine::filter_by_conditions(rows.clone(), c)?,
        RowTest::Pivot(s) => crate::engine::filter_by_conditions(rows.clone(), &crate::pivot_table::filter_conditions(s))?,
        RowTest::Only(o) => crate::designs::data::only_rows(rows.clone(), schema, o).map_err(|e| anyhow!(e))?,
    };
    let left = left.select([col(IX)]).collect().context("The filters of the item could not be applied")?;
    let mut out = vec![false; height];
    for i in left.column(IX)?.u32()?.into_iter().flatten() {
        if let Some(x) = out.get_mut(i as usize) {
            *x = true;
        }
    }
    Ok(out)
}

fn flag(name: &str, on: &[bool]) -> Series {
    Series::new(name.into(), on.iter().map(|x| if *x { "1" } else { "0" }).collect::<Vec<_>>())
}

/// The day of a date or date and time, in the column's own type.
fn day_of(c: &str, t: &DataType) -> Expr {
    col(c).cast(DataType::Date).cast(t.clone())
}

/// `rows` (the columns of `Needs::columns`) added up.
pub fn build(rows: &DataFrame, t: &Table, needs: &Needs) -> Result<Merged> {
    let height = rows.height();
    let mut rows = rows.clone();
    let indexed = rows.clone().lazy().with_row_index(IX, None);
    let schema = rows.schema();
    let mut keep = vec![true; height];
    for test in &needs.tests {
        for (k, p) in keep.iter_mut().zip(passing(&indexed, height, test, &schema)?) {
            *k &= p;
        }
    }
    let flags = needs.flags.iter().map(|c: &Vec<FilterCondition>| passing(&indexed, height, &RowTest::Conditions(c.clone()), &schema)).collect::<Result<Vec<_>>>()?;
    let marks = flags.iter().enumerate().map(|(i, f)| flag(&flag_name(i), &f.iter().zip(&keep).map(|(a, b)| *a && *b).collect::<Vec<_>>())).chain([flag(KEEP, &keep)]);
    for s in marks {
        rows.with_column(s)?;
    }
    let kept = || col(KEEP).eq(lit("1"));
    let mut lf = rows.lazy().with_row_index(IX, None);

    // the lookups: each combination of the used fields gets a number, which takes the place of the link's own key
    let mut links: Vec<(String, Vec<&ModelFieldRef>)> = Vec::new();
    for m in &needs.lookups {
        match links.iter_mut().find(|l| l.0 == m.lookup_tab) {
            Some(l) if l.1.iter().any(|x| x.column == m.column) => {}
            Some(l) => l.1.push(m),
            None => links.push((m.lookup_tab.clone(), vec![m])),
        }
    }
    let mut lookups: Vec<HeldLookup> = Vec::new();
    let mut key_columns: Vec<String> = Vec::new();
    for (n, (tab, fields)) in links.iter().enumerate() {
        let out = |j: usize| format!("__mp_l{n}_{j}");
        let (missed, blank) = (format!("__mp_u{n}"), format!("__mp_b{n}"));
        let wants: Vec<LookupWant> = fields.iter().enumerate().map(|(j, f)| LookupWant { field: (*f).clone(), out: out(j), as_: LookupAs::Raw, unmatched_out: (j == 0).then(|| missed.clone()), blank_key_out: (j == 0).then(|| blank.clone()) }).collect();
        lf = crate::model::with_lookup_columns(lf, &wants, "Viewer file")?;
        let columns: Vec<Expr> = (0..fields.len()).map(|j| col(out(j))).collect();
        let found = lf.clone().filter(kept().and(col(&missed).not()).and(col(&blank).not())).group_by(columns.clone()).agg([col(IX).min()]).sort([IX], Default::default()).drop([IX]).with_row_index(LOOKUP_KEY, None).with_column(col(LOOKUP_KEY).cast(DataType::Int64)).collect().context("The values of a lookup could not be read")?;
        let key = format!("__mp_key_{n}");
        let mut how = JoinArgs::new(JoinType::Left);
        how.join_nulls = true;
        lf = lf
            .join(found.clone().lazy(), columns.clone(), columns, how)
            .with_column(when(col(&blank)).then(lit(NULL)).when(col(&missed)).then(lit(NO_MATCH)).otherwise(col(LOOKUP_KEY)).cast(DataType::Int64).alias(&key))
            .drop([LOOKUP_KEY.to_string(), missed, blank]);
        let table = found.lazy().rename((0..fields.len()).map(out).collect::<Vec<_>>(), fields.iter().map(|f| f.column.as_str()).collect::<Vec<_>>()).collect()?;
        lookups.push(HeldLookup { link: Link { data_tab: t.data_tab.to_string(), lookup_tab: tab.clone(), keys: vec![KeyPair { data: key.clone(), lookup: LOOKUP_KEY.to_string() }], unmatched_value: None }, table });
        key_columns.push(key);
    }

    // a row the author's own filters drop only says that its date is in the table
    let blanked: Vec<Expr> = schema.iter().filter(|(c, _)| !needs.clock.contains(c.as_str())).map(|(c, d)| when(kept()).then(col(c.clone())).otherwise(lit(NULL)).cast(d.clone()).alias(c.clone())).chain(key_columns.iter().map(|k| when(kept()).then(col(k)).otherwise(lit(NULL)).cast(DataType::Int64).alias(k))).collect();
    if !needs.tests.is_empty() {
        lf = lf.with_columns(blanked);
    }

    let as_is = |c: &str| needs.dims.contains(c);
    let by_day = |c: &str| needs.days.contains(c) && !as_is(c);
    let mut keys: Vec<Expr> = Vec::new();
    let mut add = |e: Expr| {
        let name = format!("__g{}", keys.len());
        keys.push(e.alias(&name));
        name
    };
    let mut held: Vec<(String, String)> = Vec::new();
    for (c, d) in schema.iter() {
        if as_is(c) {
            held.push((c.to_string(), add(col(c.clone()))));
        } else if by_day(c) {
            held.push((c.to_string(), add(day_of(c, d))));
        }
    }
    for p in needs.parts.iter().filter(|p| !as_is(&p.column) && !by_day(&p.column)) {
        add(p.part.expr(&p.column, p.calendar));
    }
    for c in key_columns.iter().cloned().chain((0..needs.flags.len()).map(flag_name)).chain([KEEP.to_string()]) {
        let g = add(col(&c));
        held.push((c, g));
    }
    // a sum of rows with a number and a sum of rows without one are told apart, as are weights above and below zero
    for c in needs.values.keys().chain(needs.counted.iter().filter(|c| !needs.values.contains_key(*c))).filter(|c| !as_is(c) && !by_day(c)) {
        add(col(c).is_null());
    }
    for w in needs.values.values().filter_map(|u| if let Use::Weighted(w) = u { Some(w) } else { None }).collect::<BTreeSet<_>>() {
        add(when(col(w).gt(lit(0))).then(lit(1)).when(col(w).lt(lit(0))).then(lit(-1)).otherwise(lit(0)));
    }

    let part_dates: BTreeSet<&str> = needs.parts.iter().map(|p| p.column.as_str()).collect();
    let mut aggs: Vec<Expr> = vec![col(IX).min(), len().cast(DataType::Int64).alias(ROWS)];
    let mut names: Vec<Expr> = Vec::new();
    let blank_or = |c: &str, e: Expr| when(col(c.to_string()).is_null().all(true)).then(lit(NULL)).otherwise(e);
    for (c, d) in schema.iter() {
        let c = c.as_str();
        if let Some((_, g)) = held.iter().find(|h| h.0 == c) {
            names.push(col(g).cast(d.clone()).alias(c));
            continue;
        }
        let e = if part_dates.contains(c) {
            day_of(c, d).min()
        } else if let Some(u) = needs.values.get(c) {
            let whole = if d.is_integer() { DataType::Int64 } else { DataType::Float64 };
            match u {
                Use::Sum => blank_or(c, col(c).cast(whole.clone()).sum()).cast(whole),
                Use::Min => col(c).min(),
                Use::Max => col(c).max(),
                Use::Weighted(w) => {
                    let (v, w) = (col(c).cast(DataType::Float64), col(w).cast(DataType::Float64));
                    let total = w.clone().sum();
                    blank_or(c, when(total.clone().neq(lit(0.0))).then((v.clone() * w).sum() / total).otherwise(v.mean())).cast(DataType::Float64)
                }
            }
        } else if needs.counted.contains(c) {
            // only whether it is filled is kept
            let any = match d {
                DataType::Date | DataType::Datetime(_, _) => day_of(c, d).min(),
                DataType::Boolean => lit(true),
                n if n.is_numeric() => lit(1).cast(d.clone()),
                _ => lit("x"),
            };
            blank_or(c, any).cast(d.clone())
        } else if matches!(d, DataType::Date | DataType::Datetime(_, _)) {
            // the table keeps its dates, by which the app tells the date of a balance; this one is read by nothing
            lit(NULL).cast(d.clone())
        } else {
            continue;
        };
        aggs.push(e.alias(c));
        names.push(col(c));
    }
    let always = !needs.tests.is_empty();
    for (c, g) in held.iter().filter(|h| h.0.starts_with("__mp_") && (always || h.0 != KEEP)) {
        names.push(col(g).alias(c));
    }
    names.push(col(ROWS));
    // in the order the groups are first met: some charts keep it
    let table = lf.group_by(keys).agg(aggs).sort([IX], Default::default()).select(names).collect().context("The totals of the item could not be made")?;
    Ok(Merged { table, lookups, always: always.then(|| PageFilter { id: KEEP.into(), label: KEEP.into(), tab: t.data_tab.to_string(), field: KEEP.into(), ..Default::default() }) })
}
