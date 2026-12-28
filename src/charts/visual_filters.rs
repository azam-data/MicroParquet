//! The rules of the Visuals page's Filters box: what a tick list or a typed limit becomes as one of the chart's own filters
//! (`ChartSpec::filters`), so the page only draws and calls these.
//!
//! A filter tests each row of the table before the rows are added up. It is never a test of a bar's total.

use super::spec::ChartSpec;
use crate::models::{CondOp, FilterCondition};

/// What a tick list lists: its values, whether there is a "(blank)" line, and whether every value is listed (`more` false).
pub struct Listing<'a> {
    pub values: &'a [String],
    pub blank: bool,
    pub complete: bool,
}

/// What a set of ticks asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Ticked {
    /// Every value is shown: no filter is needed.
    NoFilter,
    Filter(FilterCondition),
    /// No row would be left: the chart stays as it is, and this says what to do.
    Wait(&'static str),
}

pub const TICK_ONE: &str = "Tick at least one value. Until then the chart does not change.";
pub const LEAVE_ONE: &str = "Leave at least one value unticked. Until then the chart does not change.";

/// The filter that keeps (or, with `NotInList`, leaves out) the ticked values of `base`'s field.
pub fn from_ticks(base: &FilterCondition, op: CondOp, values: &[String], blank: bool, list: &Listing) -> Ticked {
    let every = list.complete && list.values.iter().all(|v| values.contains(v)) && (blank || !list.blank);
    let none = values.is_empty() && !blank;
    let out = op == CondOp::NotInList;
    match (none, every, out) {
        (true, _, true) | (_, true, false) => return Ticked::NoFilter,
        (true, _, false) => return Ticked::Wait(TICK_ONE),
        (_, true, true) => return Ticked::Wait(LEAVE_ONE),
        _ => {}
    }
    let mut c = FilterCondition { column: base.column.clone(), part: base.part.clone(), lookup: base.lookup.clone(), op, or_blank: blank, ..Default::default() };
    c.set_picked(values.to_vec());
    c.value = c.values.join(", ");
    Ticked::Filter(c)
}

/// The ticks that show the same rows after a change between "keep" and "leave out"; nothing ticked when the list is cut short.
pub fn flipped(values: &[String], blank: bool, list: &Listing) -> (Vec<String>, bool) {
    if !list.complete {
        return (Vec::new(), false);
    }
    (list.values.iter().filter(|v| !values.contains(v)).cloned().collect(), list.blank && !blank)
}

/// A limit typed for a number column, as plain digits: "10,000,000" is 10000000. Units are refused, never guessed.
pub fn number_limit(text: &str) -> Result<String, String> {
    let t = text.trim();
    if t.is_empty() {
        return Err("Enter a number.".to_string());
    }
    let plain = t.replace(',', "");
    let digits = plain.strip_prefix('-').unwrap_or(&plain);
    let ok = digits.chars().all(|c| c.is_ascii_digit() || c == '.') && digits.chars().any(|c| c.is_ascii_digit()) && digits.matches('.').count() <= 1;
    if !ok {
        return Err(format!("'{t}' is not a plain number. Type the full figure, such as 10,000,000."));
    }
    Ok(plain)
}

/// Why a range is the wrong way round.
pub fn range_problem(lo: &str, hi: &str) -> Option<String> {
    match (lo.parse::<f64>(), hi.parse::<f64>()) {
        (Ok(a), Ok(b)) if a > b => Some("The first number is larger than the second. Swap them.".to_string()),
        _ => None,
    }
}

/// Puts `c` in place of filter `at`, or adds it. Returns its place, or `None` when nothing changed.
pub fn put(spec: &mut ChartSpec, at: Option<usize>, c: FilterCondition) -> Option<usize> {
    match at.and_then(|i| spec.filters.get_mut(i).map(|f| (i, f))) {
        Some((_, f)) if *f == c => None,
        Some((i, f)) => {
            *f = c;
            Some(i)
        }
        None => {
            spec.filters.push(c);
            Some(spec.filters.len() - 1)
        }
    }
}

/// Takes filter `at` off; false when it is not there.
pub fn remove(spec: &mut ChartSpec, at: usize) -> bool {
    let there = at < spec.filters.len();
    if there {
        spec.filters.remove(at);
    }
    there
}

/// A filter in the few words of its chip: "Region = Dhaka", "Region: 4 kept", "Region: 2 left out", "Balance ≥ 10,000,000".
pub fn chip_text(c: &FilterCondition) -> String {
    let n = c.values.len() + usize::from(c.or_blank) + usize::from(c.no_match) + usize::from(c.blank_key);
    if n < 2 || !matches!(c.op, CondOp::InList | CondOp::NotInList) {
        return ChartSpec::filter_text(c);
    }
    let one = ChartSpec::filter_text(&FilterCondition { values: vec![String::new()], or_blank: false, no_match: false, blank_key: false, op: CondOp::InList, ..c.clone() });
    let field = one.trim_end().trim_end_matches('=').trim_end();
    format!("{field}: {n} {}", if c.op == CondOp::InList { "kept" } else { "left out" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn ticks_become_a_filter_and_never_one_that_leaves_no_rows() {
        let base = FilterCondition { column: "Region".into(), ..Default::default() };
        let all = s(&["A", "B", "C"]);
        let list = Listing { values: &all, blank: true, complete: true };
        assert_eq!(from_ticks(&base, CondOp::InList, &all, true, &list), Ticked::NoFilter);
        assert!(matches!(from_ticks(&base, CondOp::InList, &all, false, &list), Ticked::Filter(c) if !c.or_blank && c.values == all), "the blanks are left out");
        assert_eq!(from_ticks(&base, CondOp::InList, &[], false, &list), Ticked::Wait(TICK_ONE));
        assert_eq!(from_ticks(&base, CondOp::NotInList, &[], false, &list), Ticked::NoFilter);
        assert_eq!(from_ticks(&base, CondOp::NotInList, &all, true, &list), Ticked::Wait(LEAVE_ONE));
        assert_eq!(flipped(&s(&["A"]), false, &list), (s(&["B", "C"]), true));
        // a list cut short can't say that every value is ticked
        let cut = Listing { complete: false, ..list };
        assert!(matches!(from_ticks(&base, CondOp::InList, &all, true, &cut), Ticked::Filter(_)));
        assert_eq!(flipped(&s(&["A"]), false, &cut), (vec![], false));
    }

    #[test]
    fn a_limit_is_plain_digits_and_a_unit_is_refused() {
        assert_eq!(number_limit(" 10,000,000 ").as_deref(), Ok("10000000"));
        assert_eq!(number_limit("-1.5").as_deref(), Ok("-1.5"));
        for bad in ["", "1 Cr", "1e7", "inf", ".", "1.2.3", "10%"] {
            assert!(number_limit(bad).is_err(), "{bad}");
        }
        assert!(range_problem("10", "9").is_some() && range_problem("9", "10").is_none());
    }

    #[test]
    fn a_chip_says_the_filter_in_few_words() {
        let mut c = FilterCondition { column: "Region".into(), op: CondOp::InList, values: s(&["A", "B", "C"]), ..Default::default() };
        assert_eq!(chip_text(&c), "Region: 3 kept");
        c.op = CondOp::NotInList;
        assert_eq!(chip_text(&c), "Region: 3 left out");
        c.values.truncate(1);
        assert_eq!(chip_text(&c), "Region \u{2260} A");
        let n = FilterCondition { column: "Balance".into(), op: CondOp::Gte, value: "10000000.5".into(), ..Default::default() };
        assert_eq!(chip_text(&n), "Balance \u{2265} 10,000,000.5");
        let y = FilterCondition { value: "2026".into(), part: Some(crate::dates::DateFieldRef::new("Open Date", crate::dates::DatePart::Year, Default::default())), ..n };
        assert!(chip_text(&y).ends_with("\u{2265} 2026"), "a year has no comma: {}", chip_text(&y));
    }
}
