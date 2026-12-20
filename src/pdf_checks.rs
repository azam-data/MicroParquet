//! v6 D4: what the PDF import page shows beside the page: the table read (as text cells, numbers as printed) and the
//! checks the reading passed ("Extraction Quality Checks" in the prototype). Everything here is worked out from what the
//! reading engine returned (`TableGrid`, `TidyObservation`): the screen only lays it out. Nothing is guessed: a check is
//! listed only when the engine did it.

use crate::pdf_publications::{period_date, TidyObservation};
use crate::pdf_table_maker::{check_cells, ColumnKind, TableGrid};

/// The table read, ready to be laid out: its headings, which columns are numbers (right-aligned, monospaced), and the
/// first rows as text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PreviewTable {
    pub headings: Vec<String>,
    pub numeric: Vec<bool>,
    pub rows: Vec<Vec<String>>,
    /// Rows in the table (`rows` holds at most the number asked for).
    pub total_rows: usize,
    /// Cells the check after reading points at: (row, column, why).
    pub flagged: Vec<(usize, usize, String)>,
}

impl PreviewTable {
    pub fn cols(&self) -> usize {
        self.headings.len()
    }
}

/// How a check line is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// ✓: the reading made sure of it.
    Ok,
    /// ⚠: something to look at; the import still runs.
    Warn,
    /// ✕: the import is refused.
    Fail,
    /// A plain note.
    Note,
}

/// One line of the checks: its text, with an optional monospaced part (a period, a count) and the words after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub mark: Mark,
    pub text: String,
    pub mono: String,
    pub after: String,
    /// More words, shown when the line is pointed at (each saved recipe's reason for refusing the file).
    pub tip: String,
}

impl Check {
    fn new(mark: Mark, text: impl Into<String>) -> Self {
        Check { mark, text: text.into(), mono: String::new(), after: String::new(), tip: String::new() }
    }
    fn with(mark: Mark, text: impl Into<String>, mono: impl Into<String>, after: impl Into<String>) -> Self {
        Check { mark, text: text.into(), mono: mono.into(), after: after.into(), tip: String::new() }
    }
    /// The whole line as one string (tests, hover text).
    pub fn line(&self) -> String {
        format!("{}{}{}", self.text, self.mono, self.after)
    }
}

/// A number as the PDF printed it: thousands separators, the decimals it had. Blank for a value printed as "---".
pub fn printed_number(v: Option<f64>) -> String {
    let Some(v) = v else { return String::new() };
    let raw = format!("{v}");
    let (sign, body) = raw.strip_prefix('-').map_or(("", raw.as_str()), |b| ("-", b));
    let (int, frac) = body.split_once('.').map_or((body, None), |(i, f)| (i, Some(f)));
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    match frac {
        Some(f) => format!("{sign}{grouped}.{f}"),
        None => format!("{sign}{grouped}"),
    }
}

/// A table read as it is printed: its headings and cells.
pub fn table_of_grid(grid: &TableGrid, max_rows: usize) -> PreviewTable {
    let flagged = check_cells(grid).into_iter().map(|n| (n.row, n.col, n.why)).collect();
    PreviewTable {
        headings: grid.headings.clone(),
        numeric: (0..grid.headings.len()).map(|c| grid.kinds.get(c) == Some(&ColumnKind::Number)).collect(),
        rows: grid.rows.iter().take(max_rows).cloned().collect(),
        total_rows: grid.rows.len(),
        flagged,
    }
}

/// Values read one by one (long format, picked values, values from sentences): a row per value with its name, the
/// breakdown when any value has one, the period, the value and the unit when any value has one.
pub fn table_of_observations(obs: &[TidyObservation], max_rows: usize) -> PreviewTable {
    let has_breakdown = obs.iter().any(|o| !o.breakdown.trim().is_empty());
    let has_unit = obs.iter().any(|o| !o.unit.trim().is_empty());
    let mut headings = vec!["Name".to_string()];
    let mut numeric = vec![false];
    if has_breakdown {
        headings.push("Breakdown".into());
        numeric.push(false);
    }
    headings.push("Period".into());
    numeric.push(false);
    headings.push("Value".into());
    numeric.push(true);
    if has_unit {
        headings.push("Unit".into());
        numeric.push(false);
    }
    let rows = obs
        .iter()
        .take(max_rows)
        .map(|o| {
            let mut r = vec![o.indicator.clone()];
            if has_breakdown {
                r.push(o.breakdown.clone());
            }
            r.push(o.period.clone());
            r.push(printed_number(o.value));
            if has_unit {
                r.push(o.unit.clone());
            }
            r
        })
        .collect();
    PreviewTable { headings, numeric, rows, total_rows: obs.len(), flagged: Vec::new() }
}

/// The period line: the period read from the page and the date it names (or why it names none).
pub fn period_check(obs: &[TidyObservation]) -> Check {
    let mut periods: Vec<&str> = Vec::new();
    for o in obs {
        let p = o.period.trim();
        if !p.is_empty() && !periods.contains(&p) {
            periods.push(p);
        }
    }
    match periods.as_slice() {
        [] => Check::new(Mark::Warn, "No period was read: the values have an empty period."),
        [one] => match period_date(one) {
            Some(d) => Check::with(Mark::Ok, "Period read from the page: ", *one, format!(" \u{2192} period_date {} (never typed into the recipe)", d.format("%d/%m/%Y"))),
            None => Check::with(Mark::Ok, "Period read from the page: ", *one, " (it names no single date, so period_date stays empty)"),
        },
        [first, .., last] => Check::with(Mark::Ok, "Periods read from the page: ", periods.len().to_string(), format!(" ({first} \u{2026} {last})")),
    }
}

/// The checks of values read one by one. `exact`: picked values and values from sentences, which are refused unless
/// each is found exactly once.
pub fn observation_checks(obs: &[TidyObservation], exact: bool) -> Vec<Check> {
    let mut out = vec![period_check(obs)];
    if exact {
        out.push(Check::new(Mark::Ok, "Every value found once; a value found twice or not at all stops the import"));
    }
    let blank = obs.iter().filter(|o| o.value.is_none()).count();
    out.push(Check::with(Mark::Ok, "", (obs.len() - blank).to_string(), " numbers read, thousands separators taken out"));
    if blank > 0 {
        out.push(Check::with(Mark::Note, "", blank.to_string(), " printed as \"---\" or \"NA\": they stay blank, never 0"));
    }
    let subtotals = obs.iter().filter(|o| o.is_subtotal).count();
    if subtotals > 0 {
        out.push(Check::with(Mark::Note, "", subtotals.to_string(), " values on Total rows are kept and marked, so they are never added in twice"));
    }
    let mut units: Vec<&str> = obs.iter().map(|o| o.unit.trim()).filter(|u| !u.is_empty()).collect();
    units.dedup();
    if let [u] = units.as_slice() {
        out.push(Check::with(Mark::Note, "Unit: ", *u, ""));
    }
    out
}

/// The checks of a table kept as it is printed.
pub fn grid_checks(grid: &TableGrid) -> Vec<Check> {
    let mut out = vec![Check::new(Mark::Note, "Kept as printed, so there is no period column. Long format and picked values read each value's period from the page.")];
    let notes = check_cells(grid).len();
    out.push(match notes {
        0 => Check::new(Mark::Ok, "Every cell reads as expected"),
        1 => Check::new(Mark::Warn, "1 cell to look at (marked \u{26A0} in the table; point at it to see why)"),
        n => Check::with(Mark::Warn, "", n.to_string(), " cells to look at (marked \u{26A0} in the table; point at one to see why)"),
    });
    let numbers = grid.kinds.iter().filter(|k| **k == ColumnKind::Number).count();
    out.push(Check::with(Mark::Ok, "", format!("{numbers} of {}", grid.headings.len()), " columns read as numbers, thousands separators taken out"));
    out
}

/// Where the column guides sit, in whole percent across the page (the prototype's "Guides at: 24% · 52%").
pub fn guide_percents(page_width: f64, dividers: &[f64]) -> Vec<i64> {
    if page_width <= 0.0 {
        return Vec::new();
    }
    dividers.iter().map(|d| (d / page_width * 100.0).round() as i64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obs(period: &str, value: Option<f64>) -> TidyObservation {
        TidyObservation {
            indicator: "Call money rate".into(),
            breakdown: String::new(),
            period: period.into(),
            value,
            unit: "Percent".into(),
            status: "final".into(),
            publication: "Weekly rates".into(),
            issue: "x".into(),
            page: 1,
            is_subtotal: false,
        }
    }

    #[test]
    fn d4_one_period_names_its_date_and_many_are_counted() {
        let c = period_check(&[obs("18 December 2026", Some(1.0))]);
        assert_eq!(c.mark, Mark::Ok);
        assert_eq!(c.mono, "18 December 2026");
        assert!(c.after.contains("period_date 18/12/2026"), "{}", c.line());
        let m = period_check(&[obs("September, 2026", Some(1.0))]);
        assert!(m.after.contains("30/09/2026"), "a month names its last day: {}", m.line());
        let none = period_check(&[obs("Sep'26 over Sep'25", Some(1.0))]);
        assert!(none.after.contains("no single date"), "{}", none.line());
        let many = period_check(&[obs("Jun 26", Some(1.0)), obs("Jul 26", Some(2.0)), obs("Jun 26", Some(3.0)), obs("Aug 26", None)]);
        assert_eq!(many.mono, "3");
        assert!(many.after.contains("Jun 26") && many.after.contains("Aug 26"));
        assert_eq!(period_check(&[obs("", Some(1.0))]).mark, Mark::Warn);
    }

    #[test]
    fn d4_blank_values_are_counted_never_read_as_zero() {
        let o = [obs("Jun 26", Some(1234567.5)), obs("Jun 26", None)];
        let checks = observation_checks(&o, true);
        let lines: Vec<String> = checks.iter().map(Check::line).collect();
        assert!(lines.iter().any(|l| l == "1 numbers read, thousands separators taken out"), "{lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("1 printed as")), "{lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("Every value found once")));
        assert!(lines.iter().any(|l| l == "Unit: Percent"));
        let t = table_of_observations(&o, 10);
        assert_eq!(t.headings, vec!["Name", "Period", "Value", "Unit"]);
        assert_eq!(t.rows[0][2], "1,234,567.5");
        assert_eq!(t.rows[1][2], "", "a blank stays blank");
        assert_eq!(t.numeric, vec![false, false, true, false]);
    }

    #[test]
    fn d4_guides_are_percent_of_the_page() {
        assert_eq!(guide_percents(595.0, &[142.8, 309.4]), vec![24, 52]);
        assert!(guide_percents(0.0, &[1.0]).is_empty());
        assert_eq!(printed_number(Some(-2099558191.43)), "-2,099,558,191.43");
    }
}
