//! Slicers: what a page filter keeps, in one place, so the screen, the exports and the viewer file read it the same way.
//!
//! A slicer is a page filter (`DashPage::filters[i]`) with the reader's pick (`DashPage::state.filter_picks[i]`). It may also have a card on
//! the page: an item of the kind `DashItemKind::Slicer`, which names the filter by its id and says how it looks. The card holds no pick
//! of its own, so the pill in the top bar, the card and a saved view can never disagree.
//!
//! What a pick holds, by the filter's `kind`:
//! - `Values`: the values ticked, as text. None ticked is "All".
//! - `NumberRange`: `[from, to]`, plain digits. An empty text is an open end; both ends count.
//! - `DateRange`: `[from, to]`, `YYYY-MM-DD`. The same.

use crate::dashboard::PageFilter;
use crate::models::{CondOp, FilterCondition};
use crate::sort_lists::{order_sort_keys, SortOrder};
use anyhow::{bail, Context, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// What a page filter asks the reader for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlicerKind {
    #[default]
    Values,
    NumberRange,
    DateRange,
}

impl SlicerKind {
    pub fn is_range(self) -> bool {
        self != SlicerKind::Values
    }

    /// The range a column of this type can have, if any.
    pub fn range_of(dt: &DataType) -> Option<SlicerKind> {
        match dt {
            DataType::Date | DataType::Datetime(_, _) => Some(SlicerKind::DateRange),
            t if t.is_numeric() => Some(SlicerKind::NumberRange),
            _ => None,
        }
    }
}

/// How the card of a value slicer looks. A range has one look: its two ends and a slider.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlicerLook {
    #[default]
    List,
    Dropdown,
    Buttons,
}

impl SlicerLook {
    pub const ALL: [SlicerLook; 3] = [SlicerLook::List, SlicerLook::Dropdown, SlicerLook::Buttons];

    pub fn label(self) -> &'static str {
        match self {
            SlicerLook::List => "List",
            SlicerLook::Dropdown => "Dropdown",
            SlicerLook::Buttons => "Buttons",
        }
    }
}

/// A slicer's card: the page filter it shows (by id, on the same page) and how.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SlicerSpec {
    pub filter: String,
    pub look: SlicerLook,
}

/// Both ends of a range's pick; an open end is `None`.
pub fn ends(picks: &[String]) -> (Option<&str>, Option<&str>) {
    let at = |i: usize| picks.get(i).map(|s| s.trim()).filter(|s| !s.is_empty());
    (at(0), at(1))
}

/// Whether a pick filters anything.
pub fn is_active(f: &PageFilter, picks: &[String]) -> bool {
    if f.kind.is_range() {
        ends(picks) != (None, None)
    } else {
        !picks.is_empty()
    }
}

/// The pick as a condition on the rows, or `None` when it keeps every row.
pub fn condition(f: &PageFilter, picks: &[String]) -> Option<FilterCondition> {
    if !is_active(f, picks) {
        return None;
    }
    let base = FilterCondition { column: f.field.clone(), lookup: f.model.clone(), ..Default::default() };
    Some(if f.kind.is_range() {
        match ends(picks) {
            (Some(a), Some(b)) => FilterCondition { op: CondOp::Between, value: a.to_string(), value2: b.to_string(), ..base },
            (Some(a), None) => FilterCondition { op: CondOp::Gte, value: a.to_string(), ..base },
            (None, b) => FilterCondition { op: CondOp::Lte, value: b.unwrap_or_default().to_string(), ..base },
        }
    } else {
        FilterCondition { op: CondOp::InList, values: picks.to_vec(), ..base }
    })
}

/// One end of a range as it is read: "10,000,000" or "31 Oct 2026".
pub fn end_text(kind: SlicerKind, v: &str) -> String {
    match kind {
        SlicerKind::DateRange => crate::model_calendar::parse_date(v).map(crate::model_calendar::long_date).unwrap_or_else(|_| v.to_string()),
        _ => crate::charts::spec::grouped(v),
    }
}

/// What the pick says: "North, South", "10 to 1,000", "10 or more", "up to 31 Oct 2026".
pub fn pick_words(kind: SlicerKind, picks: &[String]) -> String {
    if !kind.is_range() {
        return picks.join(", ");
    }
    let t = |v: &str| end_text(kind, v);
    let date = kind == SlicerKind::DateRange;
    match ends(picks) {
        (Some(a), Some(b)) if a == b => t(a),
        (Some(a), Some(b)) => format!("{} to {}", t(a), t(b)),
        (Some(a), None) if date => format!("from {}", t(a)),
        (Some(a), None) => format!("{} or more", t(a)),
        (None, Some(b)) => format!("up to {}", t(b)),
        (None, None) => String::new(),
    }
}

/// The filter in force, for a footnote: "Region = North, South", "Balance: 10 or more".
pub fn filter_line(f: &PageFilter, picks: &[String]) -> String {
    format!("{}{} {}", f.label, if f.kind.is_range() { ":" } else { " =" }, pick_words(f.kind, picks))
}

/// What the reader typed as an end of a range, as the pick keeps it: plain digits, or `YYYY-MM-DD`. Nothing typed is an open end.
pub fn typed_end(kind: SlicerKind, text: &str) -> Result<String, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(String::new());
    }
    match kind {
        SlicerKind::DateRange => typed_date(t).map(|d| d.format("%Y-%m-%d").to_string()).ok_or_else(|| format!("'{t}' is not a date. Type it as 31/10/2026 (day first).")),
        _ => crate::charts::visual_filters::number_limit(t),
    }
}

/// A date typed day first (31/10/2026, 31 Oct 2026) or as 2026-10-31.
fn typed_date(t: &str) -> Option<chrono::NaiveDate> {
    ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y", "%d %b %Y", "%d %B %Y"].iter().find_map(|f| chrono::NaiveDate::parse_from_str(t, f).ok()).filter(|d| (1900..=2200).contains(&chrono::Datelike::year(d)))
}

/// Why two ends can't be used together.
pub fn range_problem(kind: SlicerKind, lo: &str, hi: &str) -> Option<String> {
    if lo.is_empty() || hi.is_empty() {
        return None;
    }
    match kind {
        SlicerKind::DateRange => (lo > hi).then(|| "The first date is after the second. Swap them.".to_string()),
        _ => crate::charts::visual_filters::range_problem(lo, hi),
    }
}

/// A place `t` (0 to 1) on a slider between two ends of the data, as an end of the range. Numbers are rounded to a hundredth of the
/// range's size, so the slider gives round figures; the very ends give the data's own ends.
pub fn slider_value(kind: SlicerKind, lo: &str, hi: &str, t: f64) -> Option<String> {
    if t <= 0.0 {
        return Some(lo.to_string());
    }
    if t >= 1.0 {
        return Some(hi.to_string());
    }
    if kind == SlicerKind::DateRange {
        let (a, b) = (crate::model_calendar::parse_date(lo).ok()?, crate::model_calendar::parse_date(hi).ok()?);
        let days = ((b - a).num_days() as f64 * t).round() as i64;
        return a.checked_add_signed(chrono::Duration::days(days)).map(|d| d.format("%Y-%m-%d").to_string());
    }
    let (a, b) = (lo.parse::<f64>().ok()?, hi.parse::<f64>().ok()?);
    let step = 10f64.powf(((b - a) / 100.0).log10().floor());
    if !step.is_finite() || step <= 0.0 {
        return Some(lo.to_string());
    }
    let decimals = (-step.log10()).ceil().max(0.0) as usize;
    let v = (((a + (b - a) * t) / step).round() * step).clamp(a, b);
    Some(format!("{v:.decimals$}"))
}

/// Where a value sits between two ends of the data, 0 to 1.
pub fn slider_place(kind: SlicerKind, lo: &str, hi: &str, v: &str) -> Option<f64> {
    let n = |s: &str| -> Option<f64> {
        if kind == SlicerKind::DateRange {
            crate::model_calendar::parse_date(s).ok().map(|d| chrono::Datelike::num_days_from_ce(&d) as f64)
        } else {
            s.parse().ok()
        }
    };
    let (a, b, v) = (n(lo)?, n(hi)?, n(v)?);
    (b > a).then(|| ((v - a) / (b - a)).clamp(0.0, 1.0))
}

/// The column a field reads, joined from its lookup when it has one.
pub(crate) fn with_field(lf: LazyFrame, f: &PageFilter, raw: bool) -> Result<LazyFrame> {
    match &f.model {
        Some(m) => crate::model::with_lookup_columns(lf, &[crate::model::LookupWant { out: f.field.clone(), field: m.clone(), as_: if raw { crate::model::LookupAs::Raw } else { crate::model::LookupAs::Text }, unmatched_out: None, blank_key_out: None }], "Page filter"),
        None => Ok(lf),
    }
}

/// The smallest and largest value of a range's column, as a pick holds them; nothing when the column is empty.
pub(crate) fn bounds(lf: LazyFrame, f: &PageFilter) -> Result<Vec<String>> {
    let mut lf = with_field(lf, f, true)?;
    let schema = lf.collect_schema().context("Could not read the column types of the slicer's table")?;
    let Some(dt) = schema.get(f.field.as_str()) else {
        bail!("The column '{}' of the slicer '{}' is not in the table any more. Remove the slicer and add it again.", f.field, f.label);
    };
    if SlicerKind::range_of(dt) != Some(f.kind) {
        bail!("The slicer '{}' needs a {} column, but '{}' is not one any more. Set the column's type again, or remove the slicer.", f.label, if f.kind == SlicerKind::DateRange { "date" } else { "number" }, f.field);
    }
    let c = col(f.field.as_str());
    let c = match f.kind {
        SlicerKind::DateRange => c.cast(DataType::Date),
        _ if dt.is_integer() => c,
        _ => c.cast(DataType::Float64),
    };
    let c = if dt.is_float() { when(c.clone().is_finite()).then(c).otherwise(lit(NULL)) } else { c };
    let df = lf.select([c.clone().min().alias("lo"), c.max().alias("hi")]).collect().with_context(|| format!("The range of '{}' could not be read", f.field))?;
    let mut out = Vec::new();
    for name in ["lo", "hi"] {
        let s = df.column(name)?;
        let v = match s.dtype() {
            DataType::Float64 => s.f64()?.get(0).map(|v| format!("{v}")),
            _ => s.cast(&DataType::String)?.str()?.get(0).map(str::to_string),
        };
        out.extend(v);
    }
    Ok(if out.len() == 2 { out } else { Vec::new() })
}

/// A range that a pivot was given as a list of values, and the condition it stands for.
#[derive(Clone, Debug)]
pub struct Swapped {
    field: String,
    values: Vec<String>,
    condition: FilterCondition,
}

/// Page picks as a pivot can take them: a pivot's own filters are lists of values, so a range becomes one. A date range becomes the
/// dates of the table it keeps, so every rule for a chosen date (a balance closes on the last one left) holds for it. A number range
/// becomes a column that says of each row whether it is in the range, named in words ("Balance: 10 or more").
pub fn for_pivot(lf: LazyFrame, picks: &[(PageFilter, Vec<String>)]) -> Result<(LazyFrame, Vec<(PageFilter, Vec<String>)>, Vec<Swapped>)> {
    let mut frame = lf.clone();
    let (mut out, mut swapped) = (Vec::new(), Vec::new());
    for (f, v) in picks {
        let Some(c) = condition(f, v) else { continue };
        let (field, values, model) = match f.kind {
            SlicerKind::Values => {
                out.push((f.clone(), v.clone()));
                continue;
            }
            SlicerKind::DateRange => {
                let kept = with_field(crate::engine::filter_by_conditions(lf.clone(), std::slice::from_ref(&c)).with_context(|| format!("The slicer '{}' could not be applied", f.label))?, f, false)?;
                let mut days = distinct(kept, f, &SortOrder::Natural, None)?;
                if days.is_empty() {
                    // no date of the table is in the range: a date that is not there keeps no rows, an empty list would keep them all
                    days.push(format!("no date {}", pick_words(f.kind, v)));
                }
                (f.field.clone(), days, f.model.clone())
            }
            SlicerKind::NumberRange => {
                let name = filter_line(f, v);
                frame = marked(frame, &c, &name).with_context(|| format!("The slicer '{}' could not be applied", f.label))?;
                (name, vec!["true".to_string()], None)
            }
        };
        swapped.push(Swapped { field: field.clone(), values: values.clone(), condition: c });
        out.push((PageFilter { kind: SlicerKind::Values, field, model, ..f.clone() }, values));
    }
    Ok((frame, out, swapped))
}

/// The conditions of a "Show rows" tab with each swapped range put back as the range it was.
pub fn put_back(conditions: &mut [FilterCondition], swapped: &[Swapped]) {
    for c in conditions {
        if let Some(s) = swapped.iter().find(|s| c.values == s.values && c.column == s.field) {
            *c = s.condition.clone();
        }
    }
}

/// `lf` with the text column `name`: "true" for a row the condition keeps (a blank is neither true nor false, so it is not kept).
fn marked(lf: LazyFrame, c: &FilterCondition, name: &str) -> Result<LazyFrame> {
    let mut lf = lf;
    let schema = lf.collect_schema().context("Could not read the column types for this slicer")?;
    let (conditions, temps, _) = crate::engine::with_condition_lookups(&mut lf, std::slice::from_ref(c), &schema)?;
    let schema = lf.collect_schema().context("Could not read the column types for this slicer")?;
    let test = crate::engine::build_condition_expr(conditions.first().unwrap_or(c), &schema)?;
    let lf = lf.with_column(test.cast(DataType::String).alias(name));
    Ok(if temps.is_empty() { lf } else { lf.drop(temps) })
}

/// The distinct values of a field as text: numbers and dates by value, text in `order` (numbers inside it by value too).
fn distinct(mut lf: LazyFrame, f: &PageFilter, order: &SortOrder, limit: Option<u32>) -> Result<Vec<String>> {
    let schema = lf.collect_schema().context("Could not read the column types of the slicer's table")?;
    let is_text = matches!(schema.get(f.field.as_str()), Some(DataType::String) | None);
    let lf = lf.select([col(f.field.as_str()).alias("__o")]).filter(col("__o").is_not_null()).unique(None, UniqueKeepStrategy::First).with_column(col("__o").cast(DataType::String).alias("__v"));
    let (by, down): (Vec<Expr>, Vec<bool>) = if is_text { order_sort_keys("__v", order, false).into_iter().unzip() } else { (vec![col("__o")], vec![false]) };
    let lf = lf.sort_by_exprs(by, SortMultipleOptions::default().with_order_descending_multi(down).with_nulls_last(true)).select([col("__v")]);
    let lf = match limit {
        Some(n) => lf.limit(n),
        None => lf,
    };
    let df = lf.collect().with_context(|| format!("The values of '{}' could not be read", f.field))?;
    Ok(df.column("__v")?.str()?.into_iter().flatten().map(|s| s.to_string()).collect())
}

/// What a slicer offers: the values of its field (and whether the list was cut), or a range's smallest and largest value.
pub(crate) fn offered(base: &crate::models::TabSource, steps: &[crate::models::TransformStep], f: &PageFilter, most: usize, temp_dir: &Path) -> Result<(Vec<String>, bool)> {
    let lf = crate::engine::compile_tab_lazy(base, steps, temp_dir)?;
    if f.kind.is_range() {
        return Ok((bounds(lf, f)?, false));
    }
    // a table's own column in the order its steps give it (bins from the lowest edge, months in time)
    let order = f.model.is_none().then(|| crate::stack::column_orders(steps).remove(&f.field)).flatten().unwrap_or_default();
    let mut values = distinct(with_field(lf, f, false)?, f, &order, Some(most as u32 + 1))?;
    let cut = values.len() > most;
    values.truncate(most);
    Ok((values, cut))
}

/// The as-of date a card reads when the reader chose dates: the last date of the table those picks leave, up to `as_of`. With no such
/// pick, or none that leaves a date, `as_of` itself.
pub(crate) fn as_of_left(lf: &LazyFrame, picks: &[(PageFilter, Vec<String>)], on_date: &dyn Fn(&PageFilter) -> bool, date: &str, as_of: chrono::NaiveDate) -> Result<chrono::NaiveDate> {
    let dates: Vec<FilterCondition> = picks.iter().filter(|(f, _)| on_date(f)).filter_map(|(f, v)| condition(f, v)).collect();
    if dates.is_empty() {
        return Ok(as_of);
    }
    let left = crate::engine::filter_by_conditions(lf.clone(), &dates).context("The slicer on the date could not be applied")?;
    let counts = crate::model_calendar::snapshot_counts(left, date)?;
    Ok(counts.into_iter().map(|(d, _)| d).filter(|d| *d <= as_of).max().unwrap_or(as_of))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(kind: SlicerKind) -> PageFilter {
        PageFilter { id: "f".into(), label: "Balance".into(), field: "Balance".into(), kind, ..Default::default() }
    }

    fn p(a: &str, b: &str) -> Vec<String> {
        vec![a.into(), b.into()]
    }

    /// Numbers and dates are listed by value, text with the numbers inside it by value, bins from their lowest edge.
    #[test]
    fn the_values_are_listed_in_their_own_order() {
        let t = df!("Balance" => [10i64, 2, 1, 2, 30], "Term" => ["10 Days", "2 Days", "1 Day", "", "30 Days"]).expect("a table");
        let of = |field: &str, order: &SortOrder, n| distinct(t.clone().lazy(), &PageFilter { field: field.into(), ..f(SlicerKind::Values) }, order, n).expect("values");
        assert_eq!(of("Balance", &SortOrder::Natural, None), ["1", "2", "10", "30"]);
        assert_eq!(of("Balance", &SortOrder::Natural, Some(3)), ["1", "2", "10"], "a cut list keeps the first ones");
        assert_eq!(of("Term", &SortOrder::Natural, None), ["1 Day", "2 Days", "10 Days", "30 Days", ""]);
        let own = SortOrder::List { name: "Bins".into(), values: vec!["30 Days".into(), "2 Days".into()], case_insensitive: false };
        assert_eq!(of("Term", &own, None), ["30 Days", "2 Days", "1 Day", "10 Days", ""]);
    }

    #[test]
    fn a_range_says_what_it_keeps_and_an_open_range_filters_nothing() {
        let n = f(SlicerKind::NumberRange);
        assert_eq!(filter_line(&n, &p("10", "1000")), "Balance: 10 to 1,000");
        assert_eq!(filter_line(&n, &p("10000000", "")), "Balance: 10,000,000 or more");
        assert_eq!(filter_line(&n, &p("", "5")), "Balance: up to 5");
        let d = f(SlicerKind::DateRange);
        assert_eq!(pick_words(d.kind, &p("2026-10-31", "")), "from 31 Oct 2026");
        assert_eq!(pick_words(d.kind, &p("2026-10-31", "2026-10-31")), "31 Oct 2026");
        assert!(condition(&n, &p("", " ")).is_none() && !is_active(&n, &p("", "")));
        assert!(condition(&f(SlicerKind::Values), &[]).is_none());
        assert_eq!(filter_line(&f(SlicerKind::Values), &p("A", "B")), "Balance = A, B");
        assert!(matches!(condition(&n, &p("1", "2")), Some(c) if c.op == CondOp::Between && c.value2 == "2"));
        assert!(matches!(condition(&n, &p("", "2")), Some(c) if c.op == CondOp::Lte && c.value == "2"));
    }

    #[test]
    fn a_typed_end_is_plain_figures_or_a_day_first_date() {
        use SlicerKind::*;
        assert_eq!(typed_end(NumberRange, " 10,000 ").as_deref(), Ok("10000"));
        assert!(typed_end(NumberRange, "1 Cr").is_err());
        for t in ["31/10/2026", "2026-10-31", "31 Oct 2026", "31-10-2026"] {
            assert_eq!(typed_end(DateRange, t).as_deref(), Ok("2026-10-31"), "{t}");
        }
        assert_eq!(typed_end(DateRange, "03/04/2026").as_deref(), Ok("2026-04-03"), "day first");
        assert!(typed_end(DateRange, "31/10/26").is_err() && typed_end(DateRange, "10/31/2026").is_err());
        assert_eq!(typed_end(DateRange, "").as_deref(), Ok(""));
        assert!(range_problem(DateRange, "2026-11-01", "2026-10-31").is_some() && range_problem(DateRange, "", "2026-10-31").is_none());
        assert!(range_problem(NumberRange, "10", "9").is_some());
    }

    #[test]
    fn the_slider_gives_round_figures_and_the_datas_own_ends() {
        use SlicerKind::*;
        assert_eq!(slider_value(NumberRange, "3", "98765432.17", 0.0).as_deref(), Some("3"));
        assert_eq!(slider_value(NumberRange, "3", "98765432.17", 1.0).as_deref(), Some("98765432.17"));
        assert_eq!(slider_value(NumberRange, "3", "98765432.17", 0.5).as_deref(), Some("49400000"));
        assert_eq!(slider_value(NumberRange, "0", "1", 0.333).as_deref(), Some("0.33"));
        assert_eq!(slider_value(DateRange, "2026-01-01", "2026-01-11", 0.5).as_deref(), Some("2026-01-06"));
        assert_eq!(slider_place(DateRange, "2026-01-01", "2026-01-11", "2026-01-06"), Some(0.5));
        assert_eq!(slider_place(NumberRange, "5", "5", "5"), None, "one value has no slider");
    }
}
