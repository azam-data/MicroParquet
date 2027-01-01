//! The two shapes of table the PDF reports use, each read against a written list of what must be there:
//! - **lines**: one named line per row, one dated column per period (`read_lines`);
//! - **months**: one month or year per row, one known figure per column (`read_months`).
//!
//! A line, a heading or a column that is not as expected stops that table with a reason. Nothing is filled in.

use anyhow::{bail, Result};
use chrono::{Datelike, NaiveDate};

use super::grid::{number, plain, Cell, Num, Row};
use super::period::{heading, month_number, Heading, Period, Span, Status};

/// One published figure.
#[derive(Debug, Clone, PartialEq)]
pub struct Figure {
    /// The table in the report ("Interest Rate Spread").
    pub table: String,
    pub indicator: String,
    /// "Value", or the percentage the report prints beside it.
    pub measure: String,
    pub period: Period,
    pub value: f64,
    pub unit: String,
    pub status: Status,
    /// The date of the issue it was read from.
    pub issue: NaiveDate,
    /// How many decimals it was printed with, where reports are known to print it with more one time and fewer the next.
    pub decimals: Option<i32>,
}

impl Figure {
    /// True when both are the same figure and one is only rounded further ("5,905.3" and "5,905").
    pub fn same_but_rounded(&self, other: &Figure) -> bool {
        let (Some(a), Some(b)) = (self.decimals, other.decimals) else { return self.value == other.value };
        let half = 0.5 * 10f64.powi(-a.min(b));
        if a == b { self.value == other.value } else { (self.value - other.value).abs() <= half * (1.0 + 1e-6) }
    }
}

/// The decimals of a printed figure. Thousands that end in ".00" count as whole: the bank rounds money tables in some months and
/// still prints the two zeros ("27,100.7", then "27,101.00").
fn decimals(text: &str, value: f64) -> Option<i32> {
    let after = text.trim_end_matches(['.', ' ']).rsplit_once('.').map_or("", |(_, d)| d);
    if value.abs() >= 1000.0 && after.chars().filter(char::is_ascii_digit).all(|c| c == '0') {
        return Some(0);
    }
    i32::try_from(after.chars().filter(char::is_ascii_digit).count()).ok()
}

pub const VALUE: &str = "Value";
pub const YEARLY: &str = "Yearly % change";
pub const FLOW: &str = "Change in the period";

/// A line that must be in the table: how its label starts (`|` between the ways it has been printed), the name it gets, and its unit.
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub label: &'static str,
    pub name: &'static str,
    pub unit: &'static str,
    /// The line holds the yearly change of `name`, not a value.
    pub yearly: bool,
    /// The figures are known to be misprinted in the PDF and are not read.
    pub skip: bool,
    /// Some issues do not have the line.
    pub optional: bool,
}

pub const fn line(label: &'static str, name: &'static str, unit: &'static str) -> Line {
    Line { label, name, unit, yearly: false, skip: false, optional: false }
}
pub const fn yearly(label: &'static str, name: &'static str) -> Line {
    Line { label, name, unit: "%", yearly: true, skip: false, optional: false }
}
pub const fn optional(label: &'static str, name: &'static str, unit: &'static str) -> Line {
    Line { label, name, unit, yearly: false, skip: false, optional: true }
}
pub const fn skipped(label: &'static str) -> Line {
    Line { label, name: "", unit: "", yearly: false, skip: true, optional: true }
}

/// Where the parts of a table sit, in points from the left of the page.
#[derive(Debug, Clone, Copy)]
pub struct Across {
    pub label_from: f64,
    pub values_from: f64,
    pub values_to: f64,
}

/// The heading pieces over the columns, collected row by row until figures start.
#[derive(Default)]
struct Heads {
    rows: Vec<Vec<Cell>>,
    used: bool,
}

pub(super) fn is_status(text: &str) -> bool {
    matches!(text.trim(), "P" | "p" | "R" | "r") || matches!(text.trim(), "R1" | "R2" | "P1" | "P2")
}

pub(super) fn is_year(text: &str) -> bool {
    text.len() == 4 && (text.starts_with("20") || text.starts_with("19")) && text.chars().all(|c| c.is_ascii_digit())
}

impl Heads {
    fn add(&mut self, cells: Vec<Cell>) {
        if self.used {
            self.rows.clear();
            self.used = false;
        }
        self.rows.push(cells);
    }

    /// The heading over a column: from each heading row, the piece whose middle is nearest, within `reach`.
    fn over(&self, mid: f64, reach: f64) -> String {
        self.over_at(mid, reach).0
    }

    /// The same, with where its pieces stand: two columns with the same places share one heading.
    fn over_at(&self, mid: f64, reach: f64) -> (String, Vec<i64>) {
        let mut words: Vec<String> = Vec::new();
        let mut marks: Vec<&Cell> = Vec::new();
        let mut spans: Vec<(f64, f64)> = Vec::new();
        for row in &self.rows {
            marks.extend(row.iter().filter(|c| is_status(&c.text)));
            let near = row
                .iter()
                .filter(|c| !is_status(&c.text))
                .map(|c| (c, if mid >= c.x0 && mid <= c.x1 { 0.0 } else { (c.mid() - mid).abs() }))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((c, d)) = near {
                if d <= reach {
                    words.push(c.text.clone());
                    spans.push((c.x0, c.x1));
                }
            }
        }
        // A small raised P or R belongs to the heading it stands right after.
        if let Some(m) = marks.iter().find(|m| spans.iter().any(|(_, x1)| m.x0 >= x1 - 2.0 && m.x0 <= x1 + 7.0)) {
            words.push(m.text.trim().chars().take(1).collect());
        }
        (words.join(" "), spans.iter().map(|(x0, _)| *x0 as i64).collect())
    }
}

/// Splits a row into its label and its figures. `None` for the figures: the row holds headings or words only.
fn parts(row: &Row, at: Across) -> (String, Vec<Cell>, Option<Vec<(Cell, Num)>>) {
    let label: Vec<&str> = row.cells.iter().filter(|c| c.x0 >= at.label_from && c.x0 < at.values_from).map(|c| c.text.as_str()).collect();
    let label = label.join(" ").trim().to_string();
    let right: Vec<Cell> = row.cells.iter().filter(|c| c.x0 >= at.values_from && c.x0 <= at.values_to).cloned().collect();
    let figures: Vec<(Cell, Num)> = right.iter().filter_map(|c| number(&c.text).map(|n| (c.clone(), n))).collect();
    let words = right.len() - figures.len();
    let only_years = figures.iter().all(|(c, _)| is_year(&c.text));
    // Percentages in brackets beside the figures of a named row ("July 4729 (-1.06)") are a growth column of its own,
    // which is not read. A row with no name is the percentages under the row above, some of them without brackets.
    let beside = !label.is_empty() && figures.iter().any(|(_, n)| matches!(n, Num::Value(_)));
    let figures: Vec<(Cell, Num)> = figures.into_iter().filter(|(_, n)| !(beside && matches!(n, Num::Bracket(_)))).collect();
    let is_data = !figures.is_empty() && words == 0 && !(only_years && (label.is_empty() || plain(&label) == "particulars"));
    (label, right, is_data.then_some(figures))
}

/// A label without its serial number ("15. a) % of ..." and "2 Interbank ...").
pub(super) fn without_serial(label: &str) -> &str {
    let t = label.trim_start();
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 || digits > 2 {
        return t;
    }
    let rest = &t[digits..];
    if rest.starts_with(['.', ' ']) { rest.trim_start_matches(['.', ' ']) } else { t }
}

/// A label without its letter ("b) Annual ...", "ii) Private ..."), which comes and goes between issues.
fn without_letter(label: &str) -> &str {
    let t = label.trim_start();
    match t.split_once([')', '.']) {
        Some((l, rest)) if (1..=3).contains(&l.len()) && l.chars().all(|c| c.is_ascii_alphabetic()) => rest.trim_start(),
        _ => t,
    }
}

pub struct LinesTable<'a> {
    pub table: &'a str,
    pub lines: &'a [Line],
    pub at: Across,
    /// How far a heading's middle may be from its column's.
    pub reach: f64,
    /// Two columns may stand under one date (a figure and its BPM6 basis, opening and settlement).
    pub shared_dates: bool,
    pub issue: NaiveDate,
    /// The percentages in brackets under a line are its yearly change (only under columns that are not themselves a change).
    pub brackets_yearly: bool,
    /// From this place to the right the columns are the change during their period, not the amount at its end.
    pub flows_from: f64,
}

/// What came of reading: the figures, and in plain words what was left out.
#[derive(Debug, Default)]
pub struct Reading {
    pub figures: Vec<Figure>,
    pub problems: Vec<String>,
}

/// Reads rows of named lines under dated columns.
pub fn read_lines(t: &LinesTable, rows: &[Row]) -> Result<Reading> {
    let mut out = Reading::default();
    let mut heads = Heads::default();
    let mut next = 0usize;
    let mut last: Option<Line> = None;
    // A name printed on two lines, with its figures between them.
    let mut above: Option<(f64, String)> = None;
    for row in rows {
        // The row of column numbers ("1 2 3 6=3-2") under the headings is neither.
        if row.cells.iter().any(|c| c.text.contains("=") && c.text.chars().next().is_some_and(|c| c.is_ascii_digit())) {
            continue;
        }
        // A figure followed by its basis ("29.23 (BPM6)") is read as a second indicator.
        let (row, bpm6) = take_bpm6(row);
        let (label, right, figures) = parts(&row, t.at);
        let Some(figures) = figures else {
            let garbled = right.iter().any(|c| c.text.starts_with('#') && c.text.len() > 1);
            if garbled {
                let Some(i) = find(&t.lines[next..], without_serial(&label)) else {
                    out.problems.push(format!("{}: the line \"{label}\" has errors in the PDF and was left out.", t.table));
                    continue;
                };
                next += i + 1;
                last = None;
                continue;
            }
            if !right.is_empty() {
                heads.add(right);
            } else if !label.is_empty() {
                above = Some((row.y, label));
            }
            continue;
        };
        heads.used = true;
        let wrapped = above.take().filter(|(y, _)| label.is_empty() && y - row.y < 9.0);
        let label = wrapped.map_or(label, |(_, l)| l);
        let name = without_serial(&label);
        let all_brackets = figures.iter().any(|(_, n)| matches!(n, Num::Bracket(_)));
        if all_brackets {
            if let (true, Some(l)) = (t.brackets_yearly, last) {
                for (c, n) in &figures {
                    let Num::Bracket(v) = n else { continue };
                    // Under the change columns the brackets mix signs and bases, so only those under amounts are read.
                    if c.mid() < t.flows_from {
                        let h = head(&heads, c, t)?;
                        out.figures.push(figure(t.table, l.name, YEARLY, h, *v, "%", t.issue, &c.text));
                    }
                }
            }
            continue;
        }
        if name.is_empty() {
            bail!("the row of figures {} has no name beside it", figures.iter().map(|(c, _)| c.text.as_str()).collect::<Vec<_>>().join(" "));
        }
        let Some(i) = find(&t.lines[next..], name) else {
            bail!("the line \"{name}\" is new or has moved");
        };
        if let Some(missing) = t.lines[next..next + i].iter().find(|l| !l.optional) {
            bail!("the line \"{}\" is missing", missing.name);
        }
        let l = t.lines[next + i];
        next += i + 1;
        last = (!l.yearly).then_some(l);
        if l.skip {
            continue;
        }
        let mut seen: Vec<Vec<i64>> = Vec::new();
        let mut changes_from = f64::MAX;
        for (c, n) in &figures {
            let Num::Value(v) = n else { continue };
            let is_bpm6 = bpm6.iter().any(|x| (x - c.mid()).abs() < 1.0);
            let h = head(&heads, c, t)?;
            let place = heads.over_at(c.mid(), t.reach).1;
            if !t.shared_dates && seen.contains(&place) {
                bail!("two figures of \"{}\" fall under the heading {}", l.name, h.period.label());
            }
            seen.push(place);
            // The change columns stand last: one among them headed only "FY26" is that year's own change, not a level.
            if h.over.is_some() {
                changes_from = changes_from.min(c.mid());
            }
            let (measure, unit) = match (l.yearly || (h.over.is_none() && c.mid() > changes_from), h.over) {
                (true, _) => (YEARLY.to_string(), "%"),
                (false, Some(o)) => (format!("% change over {}", o.label()), "%"),
                (false, None) if c.mid() >= t.flows_from => (FLOW.to_string(), l.unit),
                (false, None) => (VALUE.to_string(), l.unit),
            };
            let name = if is_bpm6 { format!("{} (BPM6)", l.name) } else { l.name.to_string() };
            let side = heads.over(c.mid(), t.reach);
            let name = match ["Opening", "Settlement"].iter().find(|w| side.contains(**w)) {
                Some(w) => format!("{name}, {}", w.to_lowercase()),
                None => name,
            };
            let f = figure(t.table, &name, &measure, h, *v, unit, t.issue, &c.text);
            add_once(&mut out, f);
        }
    }
    if let Some(l) = t.lines[next..].iter().find(|l| !l.optional) {
        bail!("the line \"{}\" is missing", l.name);
    }
    out.figures.retain(|f| !f.value.is_nan());
    Ok(out)
}

/// Adds a figure. The same one printed twice with two values (a misprinted heading, usually) is left out and told:
/// which of the two is right cannot be known from the page.
pub(super) fn add_once(out: &mut Reading, f: Figure) {
    let same = |o: &Figure| (&o.indicator, &o.measure, o.period) == (&f.indicator, &f.measure, f.period);
    let Some(i) = out.figures.iter().position(same) else {
        out.figures.push(f);
        return;
    };
    let old = out.figures[i].value;
    if !old.is_nan() && out.figures[i].same_but_rounded(&f) {
        if f.decimals > out.figures[i].decimals {
            out.figures[i] = f;
        }
    } else if !old.is_nan() {
        out.problems.push(format!("{}: \"{}\" for {} is printed twice, as {old} and {}, and was left out.", f.table, f.indicator, f.period.label(), f.value));
        // Kept as an empty mark until the table is done, so a third printing is not taken as the right one.
        out.figures[i].value = f64::NAN;
    }
}

fn take_bpm6(row: &Row) -> (Row, Vec<f64>) {
    let mut at = Vec::new();
    let mut r = row.clone();
    for c in &mut r.cells {
        if let Some(n) = c.text.strip_suffix("(BPM6)").filter(|n| number(n).is_some()) {
            c.text = n.trim().to_string();
            at.push(c.mid());
        }
    }
    (r, at)
}

pub(super) fn find(lines: &[Line], label: &str) -> Option<usize> {
    let have = plain(without_letter(label));
    lines.iter().position(|l| l.label.split('|').any(|a| have.starts_with(&plain(without_letter(a)))))
}

fn head(heads: &Heads, c: &Cell, t: &LinesTable) -> Result<Heading> {
    let text = heads.over(c.mid(), t.reach);
    let clean = ["Opening", "Settlement", "Percentage change"].iter().fold(text.clone(), |s, w| s.replace(w, ""));
    match heading(clean.trim()) {
        Some(h) => Ok(h),
        None => bail!("the heading \"{text}\" over {} is not a date this can read", c.text),
    }
}

pub(super) fn figure(table: &str, indicator: &str, measure: &str, h: Heading, value: f64, unit: &str, issue: NaiveDate, printed: &str) -> Figure {
    Figure { table: table.into(), indicator: indicator.into(), measure: measure.into(), period: h.period, value, unit: unit.into(), status: h.status, issue, decimals: decimals(printed, value) }
}

/// A column of a months table: its name, its unit, and words its heading must have (`|` between several).
#[derive(Debug, Clone, Copy)]
pub struct Col {
    pub name: &'static str,
    pub unit: &'static str,
    pub head: &'static str,
}

pub const fn col(name: &'static str, unit: &'static str, head: &'static str) -> Col {
    Col { name, unit, head }
}

pub struct MonthsTable<'a> {
    pub table: &'a str,
    pub cols: &'a [Col],
    pub at: Across,
    pub issue: NaiveDate,
    /// The fiscal year stands over each column ("FY26 | FY27") instead of on a line above the months.
    pub year_over_column: bool,
}

/// Reads rows of months (or years) under known columns.
pub fn read_months(t: &MonthsTable, rows: &[Row]) -> Result<Reading> {
    let mut out = Reading::default();
    let mut heads = Heads::default();
    let mut fy: Option<(i32, Status)> = None;
    let mut mids: Option<Vec<f64>> = None;
    let mut last: Option<Vec<(usize, Heading)>> = None;
    let mut checked = false;
    let mut i = 0;
    while i < rows.len() {
        let row = &rows[i];
        i += 1;
        if row.cells.iter().any(|c| c.text.contains('=') && c.text.chars().next().is_some_and(|c| c.is_ascii_digit())) {
            continue;
        }
        let (mut label, right, figures) = parts(row, t.at);
        let Some(figures) = figures else {
            if let (true, Some(h)) = (right.is_empty(), heading(&label)) {
                // "FY27" on a line of its own: the year of the months below it.
                if h.period.span == Span::FiscalYear {
                    fy = Some((year_of(&h.period), h.status));
                }
            } else if let (false, true, [year], Some(h)) = (t.year_over_column, label.is_empty(), right.as_slice(), right.first().and_then(|c| heading(&c.text)).filter(|h| h.period.span == Span::FiscalYear)) {
                // The same, printed in the middle of the page (not a heading over one column: it is over none of its own).
                if checked {
                    fy = Some((year_of(&h.period), h.status));
                } else {
                    heads.add(vec![year.clone()]);
                }
            } else if !right.is_empty() {
                // A month among figures: the row's name stands where figures were expected, and must not pass for a heading.
                let has_value = right.iter().any(|c| matches!(number(&c.text), Some(Num::Value(_))) && !is_year(&c.text));
                if has_value && right.iter().any(|c| in_year(&c.text, 2000).is_some()) {
                    bail!("its columns have moved");
                }
                heads.add(right);
            }
            continue;
        };
        if figures.iter().any(|(_, n)| matches!(n, Num::Bracket(_))) {
            if let (Some(done), Some(m)) = (&last, &mids) {
                for (c, n) in &figures {
                    let Num::Bracket(v) = n else { continue };
                    let k = nearest(m, c.mid(), t, &c.text)?;
                    if let Some((_, h)) = done.iter().find(|(d, _)| *d == k) {
                        out.figures.push(figure(t.table, t.cols[k].name, YEARLY, *h, *v, "%", t.issue, &c.text));
                    }
                }
            }
            continue;
        }
        if label.is_empty() {
            // The name of a two-line row is printed a little lower than its figures.
            if let Some((l, _, None)) = rows.get(i).filter(|n| row.y - n.y < 11.0).map(|n| parts(n, t.at)) {
                label = l;
            }
            if figures.iter().all(|(_, n)| *n == Num::Blank) {
                continue;
            }
            // Only the first row under the headings may have no name: the whole years.
            if label.is_empty() && !(t.year_over_column && !heads.used) {
                bail!("the row of figures starting {} has no name beside it", figures.first().map_or("", |(c, _)| c.text.as_str()));
            }
        }
        // Columns are placed by the first full row; the headings over them must be the known ones.
        if mids.is_none() {
            if figures.len() != t.cols.len() {
                bail!("it has {} columns, not the {} this app knows", figures.len(), t.cols.len());
            }
            mids = Some(figures.iter().map(|(c, _)| c.mid()).collect());
        }
        let m = mids.clone().unwrap_or_default();
        if !checked {
            for (k, c) in t.cols.iter().enumerate() {
                let text = plain(&heads.rows.iter().flatten().filter(|h| m[k] >= h.x0 - 14.0 && m[k] <= h.x1 + 14.0).map(|h| h.text.as_str()).collect::<String>());
                if !c.head.split('|').all(|w| text.contains(&plain(w))) {
                    bail!("the column \"{}\" is not where it was", c.name);
                }
            }
            checked = true;
        }
        heads.used = true;
        let mut done = Vec::new();
        for (c, n) in &figures {
            let k = nearest(&m, c.mid(), t, &c.text)?;
            let Some(h) = row_period(&label, t, &heads, m[k], fy)? else {
                bail!("the row \"{label}\" is not a month or a year this can read");
            };
            if done.iter().any(|(d, _)| *d == k) {
                bail!("two figures of the row \"{label}\" fall in one column");
            }
            done.push((k, h));
            if let Num::Value(v) = n {
                out.figures.push(figure(t.table, t.cols[k].name, VALUE, h, *v, t.cols[k].unit, t.issue, &c.text));
            }
        }
        // The bank has printed "FY27" beside "FY25" over figures of FY26.
        if t.year_over_column {
            let mut fy: Vec<i32> = done.iter().map(|(_, h)| fiscal_year_of(h.period.end)).collect();
            fy.sort_unstable();
            if let Some([a, b]) = fy.windows(2).find(|w| w[1] - w[0] > 1) {
                bail!("the years over its columns skip one (FY{:02} and FY{:02})", a % 100, b % 100);
            }
        }
        last = Some(done);
    }
    if out.figures.is_empty() {
        bail!("no figures were found in it");
    }
    Ok(out)
}

fn fiscal_year_of(d: NaiveDate) -> i32 {
    if d.month() >= 7 { d.year() + 1 } else { d.year() }
}

pub(super) fn year_of(p: &Period) -> i32 {
    use chrono::Datelike;
    p.end.year()
}

fn nearest(mids: &[f64], x: f64, t: &MonthsTable, text: &str) -> Result<usize> {
    let (k, d) = mids.iter().enumerate().map(|(k, m)| (k, (m - x).abs())).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, f64::MAX));
    if d > 13.0 {
        bail!("the figure {text} is not under a column of \"{}\"", t.table);
    }
    Ok(k)
}

/// The period of one cell: the row's own, or the row's month in the year over the column or above the rows.
fn row_period(label: &str, t: &MonthsTable, heads: &Heads, x: f64, fy: Option<(i32, Status)>) -> Result<Option<Heading>> {
    if t.year_over_column {
        // Only the piece with the year: the heading rows above it name the columns.
        let year = heads
            .rows
            .iter()
            .rev()
            .find_map(|r| {
                let c = r.iter().filter(|c| c.text.trim_start().starts_with("FY")).min_by(|a, b| (a.mid() - x).abs().total_cmp(&(b.mid() - x).abs()))?;
                ((c.mid() - x).abs() <= 60.0).then(|| c.clone())
            })
            .and_then(|c| {
                let text = c.text.split('(').next().unwrap_or("").trim().to_string();
                let mut h = heading(&text)?;
                // The mark that stands right after this year, on any heading row.
                if let Some(s) = heads.rows.iter().flatten().filter(|m| is_status(&m.text)).find(|m| m.x0 >= c.x1 - 2.0 && m.x0 <= c.x1 + 8.0) {
                    h.status = if s.text.trim().to_uppercase().starts_with('P') { Status::Provisional } else { Status::Revised };
                }
                Some(h)
            });
        let Some(y) = year else { bail!("no year was found over a column of \"{}\"", t.table) };
        if label.is_empty() {
            return Ok(Some(y));
        }
        return Ok(in_year(label, year_of(&y.period)).map(|p| Heading { period: p, over: None, status: y.status }));
    }
    if let Some(h) = heading(label) {
        return Ok(Some(h));
    }
    Ok(fy.and_then(|(y, s)| in_year(label, y).map(|p| Heading { period: p, over: None, status: s })))
}

/// "September" or "July-November" in a fiscal year.
pub(super) fn in_year(label: &str, fy: i32) -> Option<Period> {
    let parts: Vec<&str> = label.split(['-', '\u{2013}']).map(str::trim).filter(|s| !s.is_empty()).collect();
    match parts.as_slice() {
        [m] => Period::month_of_fy(fy, month_number(m)?),
        [a, b] => Period::months_of_fy(fy, month_number(a)?, month_number(b)?),
        _ => None,
    }
}
