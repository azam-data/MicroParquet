//! Which columns of a table a design can take: the best one for each part by its type, its name and what it holds, and a plain list of
//! what the table does not have.

use super::data::{district, fits, is_date, length_of, month_of};
use super::{needs, Design, DesignPick, DesignUse, OnlyRows, Part, Role};
use crate::project::SavedExtendedChart;
use crate::treat_as::{Roles, TreatAs};
use polars::prelude::*;
use std::collections::BTreeMap;

pub(crate) const NO_DESIGN: &str = "Pick a design first.";
/// The different values of a text column that are looked at.
const LOOKED_AT: usize = 200;

/// A column of the table, and for text its different values (at most `LOOKED_AT`, and whether there are more).
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub name: String,
    pub kind: DataType,
    pub values: Vec<String>,
    pub more: bool,
    /// Every row has its own value.
    pub each_row: bool,
}

/// What is known of a table before a design is put on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub columns: Vec<Seen>,
    pub rows: usize,
}

/// Looks through the table once: the types, and the different values of its text columns.
pub fn profile(lf: LazyFrame) -> Result<Profile, String> {
    let odd = |e: PolarsError| format!("The columns of the table could not be read: {e}");
    let schema = lf.clone().collect_schema().map_err(odd)?;
    let texts: Vec<String> = schema.iter().filter(|(_, t)| t.is_string() || t.is_categorical()).map(|(n, _)| n.to_string()).collect();
    let mut select = vec![len().alias("__rows")];
    for (i, n) in texts.iter().enumerate() {
        let c = || col(n.as_str()).cast(DataType::String).drop_nulls();
        select.push(c().unique_stable().head(Some(LOOKED_AT + 1)).implode().alias(format!("__v{i}")));
        select.push(c().n_unique().alias(format!("__n{i}")));
    }
    let df = lf.select(select).collect().map_err(odd)?;
    let count = |name: &str| df.column(name).ok().and_then(|c| c.cast(&DataType::UInt64).ok()).and_then(|c| c.u64().ok().and_then(|x| x.get(0))).unwrap_or(0) as usize;
    let rows = count("__rows");
    let values = |i: usize| -> Vec<String> {
        let list = df.column(&format!("__v{i}")).ok().and_then(|c| c.list().ok().and_then(|l| l.get_as_series(0)));
        list.and_then(|s| s.str().ok().map(|s| s.into_iter().flatten().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect())).unwrap_or_default()
    };
    let columns = schema
        .iter()
        .map(|(n, t)| {
            let at = texts.iter().position(|x| x == n.as_str());
            let mut v = at.map(values).unwrap_or_default();
            let more = v.len() > LOOKED_AT;
            v.truncate(LOOKED_AT);
            Seen { name: n.to_string(), kind: t.clone(), values: v, more, each_row: at.is_some_and(|i| rows > 1 && count(&format!("__n{i}")) == rows) }
        })
        .collect();
    Ok(Profile { columns, rows })
}

fn words_of(name: &str) -> Vec<String> {
    name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Whether one of the part's words is in the column's name: a short word must be a word of its own, a longer one can start one.
fn speaks(role: &Role, column: &str) -> bool {
    let words = words_of(column);
    role.words.split('|').filter(|w| !w.is_empty()).any(|w| {
        let own: Vec<String> = words_of(w);
        own.len() > 1 && words.windows(own.len()).any(|x| x == own) || own.len() == 1 && words.iter().any(|x| if w.len() < 4 { x == w } else { x.starts_with(w) })
    })
}

fn is_out(v: &str) -> bool {
    ["deposit", "liabilit"].iter().any(|w| v.to_lowercase().contains(w))
}

/// Whether a column can be picked for a part. The gallery offers these; anything else would only fail.
pub fn can_take(role: &Role, c: &Seen, roles: &Roles) -> bool {
    if !fits(role.kind, &c.kind) {
        return false;
    }
    let text = c.kind.is_string() || c.kind.is_categorical();
    let most = |ok: &dyn Fn(&str) -> bool| !c.values.is_empty() && c.values.iter().filter(|v| ok(v)).count() * 10 >= c.values.len() * 8;
    match role.kind {
        Part::Side => text && c.values.len() == 2,
        Part::Tenor => most(&|v| length_of(v).is_some()),
        Part::Bucket if text => c.values.len() < 40 && most(&|v| length_of(v).is_some()),
        Part::DueMonth if text => most(&|v| month_of(v).is_some()),
        Part::Place => crate::charts::maps::load_pack("bangladesh_districts").is_ok_and(|p| most(&|v| district(&p, v).is_some())),
        Part::Rule => c.values.iter().all(|v| ["least", "most", "min", "max", "\u{2265}", "\u{2264}", ">", "<"].iter().any(|w| v.to_lowercase().contains(w))) && !c.values.is_empty(),
        Part::Weekday if text => most(&|v| ["sun", "mon", "tue", "wed", "thu", "fri", "sat"].iter().any(|d| v.to_lowercase().starts_with(d))),
        Part::Amount | Part::Money => !roles.is_rate(&c.name),
        _ => true,
    }
}

/// How well a column that can be taken suits the part; the first of the best is picked.
fn suits(role: &Role, c: &Seen, roles: &Roles) -> i32 {
    let mut n = 0;
    if c.name == role.sample {
        n += 40;
    }
    if speaks(role, &c.name) {
        n += 20;
    }
    let id = roles.chosen(&c.name) == Some(TreatAs::Id) || words_of(&c.name).iter().any(|w| matches!(w.as_str(), "id" | "no" | "code" | "number" | "key"));
    if id {
        n -= 15;
    }
    match role.kind {
        Part::Name => {
            n += if c.kind.is_string() { 6 } else { -10 };
            // names to group by: a few, not one for each row
            n += if c.values.len() >= 3 && c.values.len() <= 40 && !c.more { 4 } else { 0 };
        }
        Part::Amount | Part::Money => n += if roles.is_balance(&c.name) { 8 } else { 0 },
        Part::Rate | Part::RateKey => n += if roles.is_rate(&c.name) { 10 } else { 0 },
        Part::Bucket | Part::DaysLeft | Part::DueMonth => n += if c.kind.is_string() { 2 } else { 0 },
        Part::Month | Part::Day => n += if crate::measures::snapshot_column(std::slice::from_ref(&c.name), None).is_some() { 4 } else { 0 },
        _ => {}
    }
    n
}

/// A column for every part of the design, or what the table does not have, in words.
pub fn pick(d: &Design, p: &Profile, roles: &Roles) -> Result<DesignUse, Vec<String>> {
    pick_with(d, p, roles, &DesignUse { id: d.id.clone(), ..Default::default() })
}

/// The same, keeping the columns already picked that the table has.
pub fn pick_with(d: &Design, p: &Profile, roles: &Roles, now: &DesignUse) -> Result<DesignUse, Vec<String>> {
    let mut picks: BTreeMap<&str, String> = BTreeMap::new();
    for r in &d.roles {
        if let Some(c) = now.column(&r.key).filter(|c| p.columns.iter().any(|s| s.name == *c && can_take(r, s, roles))) {
            picks.insert(&r.key, c.to_string());
        }
    }
    let mut missing = Vec::new();
    // the parts that are hardest to fill choose first
    let mut order: Vec<&Role> = d.roles.iter().filter(|r| !picks.contains_key(r.key.as_str())).collect();
    order.sort_by_key(|r| p.columns.iter().filter(|c| can_take(r, c, roles) && allowed(r, c, roles)).count());
    for r in order {
        let free = p.columns.iter().filter(|c| !picks.values().any(|x| *x == c.name) && can_take(r, c, roles) && allowed(r, c, roles));
        let mut best: Option<(i32, &Seen)> = None;
        for c in free {
            let s = suits(r, c, roles);
            if best.is_none_or(|b| s > b.0) {
                best = Some((s, c));
            }
        }
        match best {
            Some((_, c)) => {
                picks.insert(&r.key, c.name.clone());
            }
            None => {
                let what = if r.named || r.kind == Part::Plain { format!("a column for \u{201c}{}\u{201d}", r.label) } else { needs(r.kind) };
                if !missing.contains(&what) {
                    missing.push(what);
                }
            }
        }
    }
    if !missing.is_empty() {
        return Err(missing);
    }
    let picks = d.roles.iter().filter_map(|r| picks.get(r.key.as_str()).map(|c| DesignPick { role: r.key.clone(), column: c.clone() })).collect();
    let only = now.only.clone().filter(|o| o.column.is_empty() || p.columns.iter().any(|c| c.name == o.column)).or_else(|| one_side(d, p, now));
    Ok(DesignUse { id: d.id.clone(), picks, only, look: now.look })
}

/// A part that is never guessed takes only a column whose name says so; a rate only one that is a rate.
fn allowed(r: &Role, c: &Seen, roles: &Roles) -> bool {
    let known = c.name == r.sample || speaks(r, &c.name);
    match r.kind {
        _ if r.named && !matches!(r.kind, Part::Rule) => known,
        Part::Rate | Part::RateKey => known || roles.is_rate(&c.name),
        Part::Amount | Part::Money | Part::Number => known || roles.chosen(&c.name) != Some(TreatAs::Id) && !words_of(&c.name).iter().any(|w| matches!(w.as_str(), "id" | "no" | "code" | "number" | "key" | "days")),
        Part::Name => !is_date(&c.kind) && (known || c.kind.is_string() || c.kind.is_categorical()),
        Part::Plain | Part::Score | Part::Hour => known,
        _ => true,
    }
}

/// A design about one side of the balance sheet starts with the deposits of a table that holds both.
fn one_side(d: &Design, p: &Profile, now: &DesignUse) -> Option<OnlyRows> {
    if d.only.is_none() || now.only.is_some() || !now.picks.is_empty() {
        return None;
    }
    p.columns.iter().find_map(|c| {
        let out = c.values.iter().find(|v| is_out(v))?;
        (c.values.len() == 2 && c.kind.is_string()).then(|| OnlyRows { column: c.name.clone(), value: out.clone() })
    })
}

/// Why the chart can't be worked out yet: no design, or a part with no column.
pub fn missing(chart: &SavedExtendedChart) -> Option<String> {
    let Some(u) = &chart.design else { return Some(NO_DESIGN.to_string()) };
    let d = match u.design() {
        Ok(d) => d,
        Err(e) => return Some(e),
    };
    let r = d.roles.iter().find(|r| u.column(&r.key).is_none())?;
    Some(format!("The design '{}' needs a column for {}. Pick it in the design gallery.", d.name(), r.label))
}

/// The chart with a column for every part (by type and name alone: the table is not read here), and the balance that weighs its rates.
pub fn resolve(chart: &SavedExtendedChart, cols: &[(String, DataType)], roles: &Roles, control: Option<&str>) -> Result<SavedExtendedChart, String> {
    let u = chart.design.as_ref().ok_or_else(|| NO_DESIGN.to_string())?;
    let d = u.design()?;
    if let Some(why) = missing(chart) {
        return Err(why);
    }
    for r in &d.roles {
        let c = u.column(&r.key).unwrap_or_default();
        match cols.iter().find(|(n, _)| n == c) {
            None => return Err(format!("This table has no column '{c}', which the design '{}' takes for {}. Pick another in the design gallery.", d.name(), r.label)),
            Some((_, t)) if !fits(r.kind, t) => return Err(format!("'{c}' can't be used for {}: it needs {}. Pick another column, or set its type under Columns and types.", r.label, needs(r.kind))),
            _ => {}
        }
    }
    let numeric: Vec<String> = cols.iter().filter(|(_, t)| t.is_numeric()).map(|(n, _)| n.clone()).collect();
    let rate_cols: Vec<String> = d.roles.iter().filter(|r| r.kind == Part::Rate).filter_map(|r| u.column(&r.key)).map(str::to_string).collect();
    let own = d.roles.iter().find(|r| r.kind == Part::Amount).and_then(|r| u.column(&r.key)).map(str::to_string);
    let weight_col = if rate_cols.is_empty() { None } else { own.or_else(|| rate_cols.first().and_then(|c| crate::measures::rate_weight_column(&numeric, control, c, roles))) };
    Ok(SavedExtendedChart { id: chart.id.clone(), title: chart.title.clone(), kind: chart.kind.clone(), tab: chart.tab.clone(), design: Some(u.clone()), rate_cols, weight_col: weight_col.unwrap_or_default(), ..Default::default() })
}
