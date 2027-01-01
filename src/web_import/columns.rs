//! Turns the words of a page's table into columns of numbers, dates and text. A column is a number or a date column only when every
//! filled cell of it is one; otherwise it stays text and the note says which cell was in the way. The kind of each column is kept, so
//! that an update either fits it or stops.

use super::html::{short, Cell, Grid};
use anyhow::{bail, Result};
use chrono::{Datelike, NaiveDate};
use polars::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How the page writes numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    /// 1,234.56
    #[default]
    Point,
    /// 1.234,56
    Comma,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Text,
    /// A figure, with the sign every cell of the column has ("%", "$"), or none.
    Number(String),
    /// A date, with the way it is written.
    Date(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Column {
    /// The heading on the page.
    pub heading: String,
    /// The column's name in the table: the heading, with the sign of its figures.
    pub name: String,
    pub kind: Kind,
}

/// A table with its headings settled, its cells still words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub headings: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
    pub notes: Vec<String>,
}

const DATES: [&str; 13] =
    ["%Y-%m-%d", "%Y/%m/%d", "%d %b %Y", "%d %B %Y", "%d-%b-%Y", "%d-%b-%y", "%b %d, %Y", "%B %d, %Y", "%d/%m/%Y", "%m/%d/%Y", "%d-%m-%Y", "%m-%d-%Y", "%d.%m.%Y"];
/// Day first and month first look the same until a day is above 12.
const EITHER_WAY: [(&str, &str); 2] = [("%d/%m/%Y", "%m/%d/%Y"), ("%d-%m-%Y", "%m-%d-%Y")];

/// The column the group lines go to.
pub const GROUP: &str = "Group";

/// The words of row `i` when only its first cell has any, and it stands above other rows: "2026-2027" over that year's months.
fn group_line(g: &Grid, i: usize) -> Option<&str> {
    let r = g.rows.get(i)?;
    let first = r.first().filter(|c| !c.text.is_empty())?;
    (r.len() > 1 && r.iter().skip(1).all(|c| c.text.is_empty() && !c.covered)).then_some(first.text.as_str())
}

/// Whether the table has lines that name the rows under them.
pub fn has_groups(g: &Grid, heads: usize) -> bool {
    // (a last line with nothing under it is a note)
    g.across.iter().any(|(at, _)| *at >= heads && *at < g.rows.len()) || (heads..g.rows.len().saturating_sub(1)).any(|i| group_line(g, i).is_some())
}

impl Sheet {
    /// The table with its first `heads` rows as headings. Several heading rows are joined ("Bids received Face value").
    pub fn of(g: &Grid, heads: usize, groups: bool) -> Sheet {
        let heads = heads.min(g.rows.len());
        let width = g.rows.first().map_or(0, Vec::len);
        // a column with neither a heading nor a value is only there for the page's looks
        let columns: Vec<usize> = (0..width).filter(|c| g.rows.iter().any(|r| r.get(*c).is_some_and(|x| !x.text.is_empty()))).collect();
        let mut used: HashMap<String, usize> = HashMap::new();
        let mut headings = Vec::with_capacity(columns.len() + 1);
        if groups {
            headings.push(unique(GROUP.to_string(), &mut used));
        }
        headings.extend(columns.iter().map(|&c| {
            let mut parts: Vec<&str> = Vec::new();
            for r in g.rows.iter().take(heads) {
                let t = r.get(c).map_or("", |x| x.text.as_str());
                if !t.is_empty() && parts.last() != Some(&t) {
                    parts.push(t);
                }
            }
            let base = if parts.is_empty() { format!("Column_{}", c + 1) } else { parts.join(" ") };
            unique(base, &mut used)
        }));
        let mut notes = g.notes.clone();
        let mut lines = g.across.iter().filter(|(at, _)| *at >= heads).peekable();
        let mut left: Vec<&str> = Vec::new();
        // the group line in force, and whether a row stands under it
        let mut group: Option<(&str, bool)> = None;
        let mut rows = Vec::with_capacity(g.rows.len() - heads);
        for (i, r) in g.rows.iter().enumerate().skip(heads) {
            while let Some((_, words)) = lines.next_if(|(at, _)| *at <= i) {
                if groups { group = Some((words, false)) } else { left.push(words) }
            }
            if let Some(words) = group_line(g, i).filter(|_| groups) {
                group = Some((words, false));
                continue;
            }
            let mut row = Vec::with_capacity(columns.len() + 1);
            if groups {
                row.push(Cell { text: group.map(|(w, _)| w.to_string()).unwrap_or_default(), covered: false });
                group = group.map(|(w, _)| (w, true));
            }
            row.extend(columns.iter().filter_map(|c| r.get(*c).cloned()));
            rows.push(row);
        }
        left.extend(lines.map(|(_, w)| w.as_str()));
        if let Some(first) = left.first() {
            notes.push(format!("{} across the whole width {} left out (\"{}\").", if left.len() == 1 { "1 line".into() } else { format!("{} lines", left.len()) }, if left.len() == 1 { "is" } else { "are" }, short(first)));
        }
        Sheet { name: g.name.clone(), headings, rows, notes }
    }

    fn filled(&self, c: usize) -> impl Iterator<Item = (usize, &str)> {
        self.rows.iter().enumerate().filter_map(move |(i, r)| r.get(c).map(|x| (i, x.text.as_str()))).filter(|(_, t)| !t.is_empty())
    }

    /// The way this table writes its numbers, as far as its cells say so.
    pub fn style(&self) -> Style {
        let (point, comma, _) = self.ways();
        if comma > point { Style::Comma } else { Style::Point }
    }

    /// 1.234 and no cell that tells whether the point stands before decimals or between thousands.
    pub fn either_way(&self) -> bool {
        matches!(self.ways(), (0, 0, n) if n > 0)
    }

    /// How many cells are numbers only with a decimal point, only with a decimal comma, and with a point either way.
    fn ways(&self) -> (usize, usize, usize) {
        let (mut point, mut comma, mut both) = (0usize, 0usize, 0usize);
        for c in 0..self.headings.len() {
            for (_, t) in self.filled(c) {
                let (_, body) = without_sign(t);
                match (number(&body, Style::Point), number(&body, Style::Comma)) {
                    (Some(_), None) => point += 1,
                    (None, Some(_)) => comma += 1,
                    (Some(_), Some(_)) if body.contains('.') => both += 1,
                    _ => {}
                }
            }
        }
        (point, comma, both)
    }

    /// The kind of every column, with what a person should know about them.
    pub fn columns(&self, style: Style) -> (Vec<Column>, Vec<String>) {
        let mut notes = self.notes.clone();
        let mut used = HashMap::new();
        let mut blanks = 0;
        let columns = self
            .headings
            .iter()
            .enumerate()
            .map(|(c, heading)| {
                let kind = self.kind(c, style, &mut notes, &mut blanks);
                let name = match &kind {
                    Kind::Number(sign) if !sign.is_empty() && !heading.contains(sign.as_str()) => format!("{heading} ({sign})"),
                    _ => heading.clone(),
                };
                Column { heading: heading.clone(), name: unique(name, &mut used), kind }
            })
            .collect();
        if blanks > 0 {
            notes.push(format!("{blanks} {} only a dash or \"N/A\" in a column of numbers and {} blank.", if blanks == 1 { "cell has" } else { "cells have" }, if blanks == 1 { "is" } else { "are" }));
        }
        if let Some(r) = self.rows.iter().find_map(|r| r.iter().map(|x| x.text.as_str()).find(|t| !t.is_empty()).filter(|t| is_total(t))) {
            notes.push(format!("The table has a row \"{}\". Filter it out before you add the column up.", short(r)));
        }
        (columns, notes)
    }

    fn kind(&self, c: usize, style: Style, notes: &mut Vec<String>, blanks: &mut usize) -> Kind {
        let heading = self.headings.get(c).map(|h| short(h)).unwrap_or_default();
        let (mut figures, mut none) = (0usize, 0usize);
        let mut sign: Option<String> = None;
        let mut odd: Option<(usize, &str)> = None;
        for (i, t) in self.filled(c) {
            if is_none(t) {
                none += 1;
                continue;
            }
            let (s, body) = without_sign(t);
            match number(&body, style) {
                Some(_) if sign.as_ref().is_none_or(|had| *had == s) => {
                    figures += 1;
                    sign = Some(s);
                }
                _ => odd = odd.or(Some((i, t))),
            }
        }
        if figures > 0 && odd.is_none() {
            *blanks += none;
            return Kind::Number(sign.unwrap_or_default());
        }
        if let Some((i, t)) = odd.filter(|_| figures > 0) {
            // mostly figures: a person expects a column of numbers
            if figures * 2 > self.filled(c).count() {
                notes.push(format!("\"{heading}\" stays text: \"{}\" in row {} is not written like its other figures.", short(t), i + 1));
            }
            return Kind::Text;
        }
        let dates: Vec<&str> = DATES.into_iter().filter(|f| self.filled(c).any(|(_, t)| !is_none(t)) && self.filled(c).all(|(_, t)| is_none(t) || date(t, f).is_some())).collect();
        if EITHER_WAY.iter().any(|(a, b)| dates.contains(a) && dates.contains(b)) {
            notes.push(format!("\"{heading}\" stays text: its dates can be read day first or month first."));
            return Kind::Text;
        }
        match dates.first() {
            Some(f) => {
                *blanks += none;
                Kind::Date(f.to_string())
            }
            None => Kind::Text,
        }
    }

    /// The table with its columns as `columns` has them. A cell that does not fit its column stops it.
    pub fn frame(&self, columns: &[Column], style: Style) -> Result<DataFrame> {
        let mut out: Vec<Series> = Vec::with_capacity(columns.len());
        for col in columns {
            let Some(c) = self.headings.iter().position(|h| *h == col.heading) else {
                bail!("The column \"{}\" is not in the table any more.", col.heading);
            };
            let cell = |r: &'_ Vec<Cell>| r.get(c).map(|x| x.text.clone()).filter(|t| !t.is_empty());
            let wrong = |t: &str, i: usize, what: &str| anyhow::anyhow!("\"{}\" in the column \"{}\", row {}, is not {what} like the rest of that column.", short(t), col.heading, i + 1);
            let name: PlSmallStr = col.name.as_str().into();
            out.push(match &col.kind {
                Kind::Text => Series::new(name, self.rows.iter().map(cell).collect::<Vec<_>>()),
                Kind::Number(sign) => {
                    let mut v: Vec<Option<f64>> = Vec::with_capacity(self.rows.len());
                    for (i, r) in self.rows.iter().enumerate() {
                        v.push(match cell(r).filter(|t| !is_none(t)) {
                            None => None,
                            Some(t) => {
                                let (s, body) = without_sign(&t);
                                let n = number(&body, style).filter(|_| s == *sign);
                                Some(n.ok_or_else(|| wrong(&t, i, &if sign.is_empty() { "a plain number".to_string() } else { format!("a number with {sign}") }))?)
                            }
                        });
                    }
                    Series::new(name, v)
                }
                Kind::Date(f) => {
                    let mut v: Vec<Option<NaiveDate>> = Vec::with_capacity(self.rows.len());
                    for (i, r) in self.rows.iter().enumerate() {
                        v.push(match cell(r).filter(|t| !is_none(t)) {
                            None => None,
                            Some(t) => Some(date(&t, f).ok_or_else(|| wrong(&t, i, "a date"))?),
                        });
                    }
                    DateChunked::from_naive_date_options(name, v).into_series()
                }
            });
        }
        Ok(DataFrame::new(out)?)
    }
}

fn unique(base: String, used: &mut HashMap<String, usize>) -> String {
    let n = used.entry(base.clone()).or_insert(0);
    *n += 1;
    if *n == 1 {
        return base;
    }
    let mut k = *n;
    loop {
        let name = format!("{base}_{k}");
        if !used.contains_key(&name) {
            used.insert(name.clone(), 1);
            return name;
        }
        k += 1;
    }
}

fn is_total(t: &str) -> bool {
    let t = t.to_lowercase();
    t.trim_end_matches(':') == "total" || t.starts_with("grand total") || t.starts_with("sub-total") || t.starts_with("subtotal") || t.starts_with("total ")
}

/// The ways a page writes "no figure".
fn is_none(t: &str) -> bool {
    matches!(t, "-" | "--" | "\u{2013}" | "\u{2014}" | "\u{2212}" | "..." | ".." | "\u{2026}") || ["n/a", "na", "n.a.", "nil"].iter().any(|w| t.eq_ignore_ascii_case(w))
}

/// "12.5 %" is "%" and "12.5"; "-$3" is "$" and "-3".
fn without_sign(t: &str) -> (String, String) {
    let sign = |c: char| matches!(c, '%' | '$' | '\u{20ac}' | '\u{a3}' | '\u{a5}' | '\u{20b9}' | '\u{9f3}');
    let mut found = t.chars().filter(|c| sign(*c));
    match (found.next(), found.next()) {
        (Some(s), None) => (s.to_string(), t.chars().filter(|c| *c != s).collect::<String>().trim().to_string()),
        _ => (String::new(), t.to_string()),
    }
}

/// The figure a cell holds. (1,234) and −1,234 are negative. What could be a code, such as 00123 or 1,2, is none.
fn number(t: &str, style: Style) -> Option<f64> {
    let t = t.trim();
    let (negative, body) = match t.strip_prefix('(').and_then(|b| b.strip_suffix(')')) {
        Some(b) if b.trim().starts_with(|c: char| c.is_ascii_digit() || c == '.') => (true, b.trim()),
        Some(_) => return None,
        None => (false, t),
    };
    let mut plain = String::with_capacity(body.len());
    let chars: Vec<char> = body.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        match c {
            '\u{2212}' | '\u{2013}' if i == 0 => plain.push('-'),
            // 1 234 567
            ' ' if i > 0 && grouped(&chars, i) => {}
            // - 5
            ' ' if i == 1 && plain == "-" => {}
            '.' | ',' if style == Style::Comma => plain.push(if *c == '.' { ',' } else { '.' }),
            c => plain.push(*c),
        }
    }
    let v = crate::connectors::plain_number(&plain)?;
    Some(if negative { -v } else { v })
}

/// The space at `i` stands before exactly three digits.
fn grouped(c: &[char], i: usize) -> bool {
    let digit = |k: usize| c.get(k).is_some_and(char::is_ascii_digit);
    digit(i - 1) && digit(i + 1) && digit(i + 2) && digit(i + 3) && !digit(i + 4)
}

fn date(t: &str, format: &str) -> Option<NaiveDate> {
    let d = NaiveDate::parse_from_str(t, format).ok()?;
    // "%Y" also takes the 26 of 31/12/26
    (format.ends_with("%y") || (1000..=9999).contains(&d.year())).then_some(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_as_pages_write_them() {
        let p = |t: &str| number(&without_sign(t).1, Style::Point);
        for (t, v) in [("1,234.50", 1234.5), ("12,34,567", 1_234_567.0), ("(1,200)", -1200.0), ("\u{2212}5.5", -5.5), ("1 234 567", 1_234_567.0), ("-$3", -3.0), ("8.25 %", 8.25), ("- 5", -5.0)] {
            assert_eq!(p(t), Some(v), "{t}");
        }
        for t in ["00123", "1,2", "12 34", "1E5", "nan", "1.234,5", "(abc)", "1234567890123456", "2026-01-01", "()"] {
            assert_eq!(p(t), None, "{t}");
        }
        assert_eq!(number("1.234,5", Style::Comma), Some(1234.5));
        assert_eq!(number("1,234.5", Style::Comma), None);
    }
}
