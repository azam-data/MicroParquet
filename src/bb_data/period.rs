//! The dates Bangladesh Bank prints over its columns ("July-October, FY27P", "24 December 2026", "October,'26"), read as
//! real dates. A heading that is not one of the known forms is refused, never guessed.

use chrono::{Datelike, NaiveDate};

/// How long a period is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Span {
    Day,
    Month,
    /// Several months of one fiscal year, added up ("July-October, FY27"), or a quarter.
    Months,
    FiscalYear,
    CalendarYear,
    /// Some days of one month ("01-26 December 2026").
    Days,
}

impl Span {
    pub fn words(self) -> &'static str {
        match self {
            Span::Day => "Day",
            Span::Month => "Month",
            Span::Months => "Several months",
            Span::FiscalYear => "Fiscal year",
            Span::CalendarYear => "Calendar year",
            Span::Days => "Part of a month",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Period {
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub span: Span,
}

/// The mark beside a figure: `P` (provisional), `R` (revised), or none. None does not mean that it will not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Final,
    Provisional,
    Revised,
}

impl Status {
    pub fn words(self) -> &'static str {
        match self {
            Status::Final => "As printed",
            Status::Provisional => "Provisional",
            Status::Revised => "Revised",
        }
    }
}

const SHORT: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const LONG: [&str; 12] =
    ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/// "Nov", "Sept", "November": 1 to 12.
pub fn month_number(word: &str) -> Option<u32> {
    let w = word.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase();
    if w.len() < 3 {
        return None;
    }
    let letters = |s: &str| {
        let mut v: Vec<char> = s.chars().collect();
        v.sort_unstable();
        v
    };
    if w == "febuary" || w == "feburary" {
        return Some(2);
    }
    // Two slips seen in real issues: letters swapped ("Janaury") and an ending typed twice ("Decemberber").
    LONG.iter().position(|m| m.starts_with(&w) || (m.len() > 3 && w.starts_with(m)) || (w.as_bytes()[0] == m.as_bytes()[0] && letters(m) == letters(&w))).map(|i| i as u32 + 1)
}

pub fn month_end(year: i32, month: u32) -> Option<NaiveDate> {
    let (y, m) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    NaiveDate::from_ymd_opt(y, m, 1)?.pred_opt()
}

/// The calendar year a month of a fiscal year falls in (FY27 is July 2026 to June 2027).
fn year_in_fy(fy: i32, month: u32) -> i32 {
    if month >= 7 { fy - 1 } else { fy }
}

impl Period {
    pub fn day(d: NaiveDate) -> Self {
        Period { start: d, end: d, span: Span::Day }
    }
    pub fn month(year: i32, month: u32) -> Option<Self> {
        Some(Period { start: NaiveDate::from_ymd_opt(year, month, 1)?, end: month_end(year, month)?, span: Span::Month })
    }
    pub fn month_of_fy(fy: i32, month: u32) -> Option<Self> {
        Self::month(year_in_fy(fy, month), month)
    }
    /// Months `a` to `b` of a fiscal year. July to June is the year itself.
    pub fn months_of_fy(fy: i32, a: u32, b: u32) -> Option<Self> {
        if (a, b) == (7, 6) {
            return Self::fiscal_year(fy);
        }
        let start = NaiveDate::from_ymd_opt(year_in_fy(fy, a), a, 1)?;
        let end = month_end(year_in_fy(fy, b), b)?;
        (start < end).then_some(Period { start, end, span: Span::Months })
    }
    pub fn fiscal_year(fy: i32) -> Option<Self> {
        Some(Period { start: NaiveDate::from_ymd_opt(fy - 1, 7, 1)?, end: NaiveDate::from_ymd_opt(fy, 6, 30)?, span: Span::FiscalYear })
    }
    pub fn calendar_year(y: i32) -> Option<Self> {
        Some(Period { start: NaiveDate::from_ymd_opt(y, 1, 1)?, end: NaiveDate::from_ymd_opt(y, 12, 31)?, span: Span::CalendarYear })
    }

    /// One way of writing each period, whatever the issue printed.
    pub fn label(&self) -> String {
        let m = |d: NaiveDate| SHORT[d.month0() as usize];
        let fy = |d: NaiveDate| if d.month() >= 7 { d.year() + 1 } else { d.year() };
        match self.span {
            Span::Day => format!("{:02} {} {}", self.end.day(), m(self.end), self.end.year()),
            Span::Month => format!("{} {}", m(self.end), self.end.year()),
            Span::Months => format!("{}-{} FY{:02}", m(self.start), m(self.end), fy(self.end) % 100),
            Span::FiscalYear => format!("FY{:02}", self.end.year() % 100),
            Span::CalendarYear => self.end.year().to_string(),
            Span::Days => format!("{:02}-{:02} {} {}", self.start.day(), self.end.day(), m(self.end), self.end.year()),
        }
    }
}

fn two_digit(y: i32) -> i32 {
    if y < 100 { 2000 + y } else { y }
}

/// What a column heading says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heading {
    pub period: Period,
    /// Set for a "% change" column: the period it is compared with.
    pub over: Option<Period>,
    pub status: Status,
}

/// Reads a heading. `None` when it is not a period, or has words this does not know.
pub fn heading(text: &str) -> Option<Heading> {
    let lower = without_of(&text.replace(['\u{2019}', '\u{2018}', '`'], "'"));
    if let Some((a, b)) = split_over(&lower) {
        let (pa, sa) = one(&a)?;
        let (pb, _) = one(&b)?;
        return Some(Heading { period: pa, over: Some(pb), status: sa });
    }
    let (period, status) = one(&lower)?;
    Some(Heading { period, over: None, status })
}

/// "Flow of July-April, Flow of July-April, FY25": headings side by side run together, each saying the same months.
fn without_of(text: &str) -> String {
    let text = text.replace("Flow of", " of ");
    let mut out: Vec<&str> = Vec::new();
    for part in text.split(" of ").map(|p| p.trim().trim_end_matches(',').trim_end()).filter(|p| !p.is_empty()) {
        if out.last().is_some_and(|o| part.replace(' ', "").starts_with(&o.replace(' ', ""))) {
            out.pop();
        }
        out.push(part);
    }
    out.join(" ")
}

fn split_over(text: &str) -> Option<(String, String)> {
    // "26 Feb.25 overJun 24": the space after it is sometimes missing. No month's name holds the word.
    let at = text.to_ascii_lowercase().find(" over")?;
    Some((text[..at].to_string(), text[at + 5..].to_string()))
}

#[derive(Debug, PartialEq)]
enum Tok {
    Month(u32),
    Fy(i32),
    Num(i32),
    Dash,
}

fn one(text: &str) -> Option<(Period, Status)> {
    let mut status = Status::Final;
    let mut toks: Vec<Tok> = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let s = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            toks.push(Tok::Num(chars[s..i].iter().collect::<String>().parse().ok()?));
        } else if c.is_alphabetic() {
            let s = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            let w: String = chars[s..i].iter().collect();
            match w.as_str() {
                "P" | "p" => status = Status::Provisional,
                "R" | "r" => status = Status::Revised,
                "FY" | "Fy" | "fy" => {
                    while i < chars.len() && (chars[i] == ' ' || chars[i] == '\'') {
                        i += 1;
                    }
                    let s = i;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                    toks.push(Tok::Fy(two_digit(chars[s..i].iter().collect::<String>().parse().ok()?)));
                }
                "End" | "end" | "of" => {}
                _ => toks.push(Tok::Month(month_number(&w)?)),
            }
        } else {
            match c {
                '-' | '\u{2013}' | '/' => toks.push(Tok::Dash),
                ' ' | ',' | '.' | '\'' | '(' | ')' | '*' | '#' | '@' => {}
                _ => return None,
            }
            i += 1;
        }
    }
    use Tok::*;
    let p = match toks.as_slice() {
        [Num(d), Month(m), Num(y)] if (1..=31).contains(d) => Period::day(NaiveDate::from_ymd_opt(two_digit(*y), *m, *d as u32)?),
        [Month(m), Num(y)] | [Month(m), Dash, Num(y)] => Period::month(two_digit(*y), *m)?,
        [Month(a), Dash, Month(b), Fy(y)] => Period::months_of_fy(*y, *a, *b)?,
        // "July'2025 - October'2025": months of one fiscal year, each with its own.
        [Month(a), Num(ya), Dash, Month(b), Num(yb)] => {
            let (a, b) = (Period::month(two_digit(*ya), *a)?, Period::month(two_digit(*yb), *b)?);
            let fy = |p: &Period| if p.end.month() >= 7 { p.end.year() + 1 } else { p.end.year() };
            (fy(&a) == fy(&b)).then(|| Period::months_of_fy(fy(&a), a.end.month(), b.end.month())).flatten()?
        }
        [Month(m), Fy(y)] => Period::month_of_fy(*y, *m)?,
        [Fy(y)] => Period::fiscal_year(*y)?,
        // "2026-27": a fiscal year written in full.
        [Num(a), Dash, Num(b)] if *a >= 1970 && (*a + 1) % 100 == *b % 100 => Period::fiscal_year(*a + 1)?,
        [Num(y)] if (1970..=2100).contains(y) => Period::calendar_year(*y)?,
        [Num(a), Dash, Num(b), Month(m), Num(y)] if a <= b => Period {
            start: NaiveDate::from_ymd_opt(two_digit(*y), *m, *a as u32)?,
            end: NaiveDate::from_ymd_opt(two_digit(*y), *m, *b as u32)?,
            span: Span::Days,
        },
        _ => return None,
    };
    // "11 August, 201": a year with a figure missing.
    (1970..=2100).contains(&p.end.year()).then_some((p, status))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(text: &str) -> String {
        heading(text).map_or("?".into(), |h| {
            format!("{}|{}|{}", h.period.label(), h.over.map_or(String::new(), |o| o.label()), h.status.words())
        })
    }

    #[test]
    fn every_form_the_reports_print_is_read() {
        for (text, want) in [
            ("24 December 2026", "24 Dec 2026||As printed"),
            ("November, 2026", "Nov 2026||As printed"),
            ("October, 2026 P", "Oct 2026||Provisional"),
            ("July-October, FY27 P", "Jul-Oct FY27||Provisional"),
            ("October,'25", "Oct 2025||As printed"),
            ("FY25 R", "FY25||Revised"),
            ("Flow of July-April, Flow of July-April, FY25 R", "Jul-Apr FY25||Revised"),
            ("Flow of July- December, FY25 R", "Jul-Dec FY25||Revised"),
            ("July-December of July-December of FY25 R", "Jul-Dec FY25||Revised"),
            ("FY 26", "FY26||As printed"),
            ("Apr.-Jun., FY26", "Apr-Jun FY26||As printed"),
            ("July-June FY26", "FY26||As printed"),
            ("24 Dec 26 over Jun 26", "24 Dec 2026|Jun 2026|As printed"),
            ("Oct'26 over June'26", "Oct 2026|Jun 2026|As printed"),
            ("End September 2024", "Sep 2024||As printed"),
            ("Aug-26", "Aug 2026||As printed"),
            ("2026-27", "FY27||As printed"),
            ("01-26, December, 2026", "01-26 Dec 2026||As printed"),
            ("July-Janaury, FY25", "Jul-Jan FY25||As printed"),
            ("Decemberber, 2025", "Dec 2025||As printed"),
            ("26 Feb.25 overJun 24", "26 Feb 2025|Jun 2024|As printed"),
            ("Percentage change", "?"),
            ("31 June 2026", "?"),
            ("11 August, 201", "?"),
            ("2026-29", "?"),
            ("July'2025 - October'2025", "Jul-Oct FY26||As printed"),
            ("Nov 26 - Jan 27", "Nov-Jan FY27||As printed"),
            ("May 26 - Aug 26", "?"),
        ] {
            assert_eq!(says(text), want, "{text}");
        }
        let p = heading("July-October, FY27").map(|h| h.period);
        assert_eq!(p.map(|p| (p.start.to_string(), p.end.to_string())), Some(("2026-07-01".into(), "2026-10-31".into())));
        assert_eq!(heading("Jan-Mar, FY25").map(|h| h.period.end.to_string()), Some("2025-03-31".into()));
    }
}
