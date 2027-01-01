//! The tables a fetch keeps: ordinary Parquet files that grow with each fetch. New periods are added and old ones kept. A
//! figure the bank has changed since takes its new value, and the change is written to a list of its own.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{bail, Context, Result};
use chrono::{Datelike, NaiveDate};
use polars::prelude::*;

use super::period::{Period, Span, Status};
use super::tables::Figure;
use super::web::Auction;
use crate::jobs::{write_atomic, JobCtx};

/// A figure that differs from what was saved before.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub report: String,
    pub table: String,
    pub indicator: String,
    pub measure: String,
    pub period: String,
    pub old: Option<f64>,
    pub new: Option<f64>,
    pub old_issue: NaiveDate,
    pub new_issue: NaiveDate,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Merged {
    pub added: usize,
    pub changes: Vec<Change>,
}

/// Puts new figures into the saved ones. The newest issue decides; an older issue fetched later only fills what is missing.
pub fn merge_figures(report: &str, saved: &mut Vec<Figure>, new: Vec<Figure>) -> Merged {
    let key = |f: &Figure| (f.table.clone(), f.indicator.clone(), f.measure.clone(), f.period);
    let mut at: HashMap<_, usize> = saved.iter().enumerate().map(|(i, f)| (key(f), i)).collect();
    let mut out = Merged::default();
    for f in new {
        let k = key(&f);
        let Some(old) = at.get(&k).and_then(|i| saved.get_mut(*i)) else {
            at.insert(k, saved.len());
            saved.push(f);
            out.added += 1;
            continue;
        };
        if f.issue < old.issue {
            continue;
        }
        if f.unit == old.unit && f.same_but_rounded(old) {
            // the same figure printed shorter or longer is no change: the longer one stays
            let longer = if old.decimals > f.decimals { (old.value, old.decimals) } else { (f.value, f.decimals) };
            *old = Figure { value: longer.0, decimals: longer.1, ..f };
            continue;
        }
        out.changes.push(Change {
            report: report.into(), table: f.table.clone(), indicator: f.indicator.clone(), measure: f.measure.clone(), period: f.period.label(),
            old: Some(old.value), new: Some(f.value), old_issue: old.issue, new_issue: f.issue,
        });
        *old = f;
    }
    saved.sort_by(|a, b| {
        (&a.table, &a.indicator, &a.measure, a.period.end, a.period.start).cmp(&(&b.table, &b.indicator, &b.measure, b.period.end, b.period.start))
    });
    out
}

/// The figures of an auction that may be corrected later, with their names.
type Part = (&'static str, fn(&Auction) -> Option<f64>);
const AUCTION_NUMBERS: [Part; 15] = [
    ("Years left when sold again", |a| a.reissue_years),
    ("Bids received", |a| a.bids_received),
    ("Received, face value (BDT crore)", |a| a.received_crore),
    ("Received, lowest yield %", |a| a.received_low),
    ("Received, highest yield %", |a| a.received_high),
    ("Bids accepted", |a| a.bids_accepted),
    ("Accepted, face value (BDT crore)", |a| a.accepted_crore),
    ("Accepted, sale value (BDT crore)", |a| a.sale_crore),
    ("Accepted, lowest yield %", |a| a.accepted_low),
    ("Accepted, highest yield %", |a| a.accepted_high),
    ("Weighted average price (BDT)", |a| a.average_price),
    ("Cut-off yield %", |a| a.cut_off_yield),
    ("Standard tenor yield %", |a| a.standard_yield),
    ("Devolved on Bangladesh Bank (BDT crore)", |a| a.devolved_bb_crore),
    ("Devolved on primary dealers (BDT crore)", |a| a.devolved_pd_crore),
];
const AUCTION_WORDS: [&str; 4] = ["ISIN", "Type", "Security", "Time to maturity"];

pub fn merge_auctions(report: &str, saved: &mut Vec<Auction>, new: Vec<Auction>, today: NaiveDate) -> Merged {
    let mut out = Merged::default();
    let mut at: HashMap<(NaiveDate, String), usize> = saved.iter().enumerate().map(|(i, a)| ((a.issue_date, a.isin.clone()), i)).collect();
    for a in new {
        let k = (a.issue_date, a.isin.clone());
        let Some(old) = at.get(&k).and_then(|i| saved.get_mut(*i)) else {
            at.insert(k, saved.len());
            saved.push(a);
            out.added += 1;
            continue;
        };
        for (name, get) in AUCTION_NUMBERS {
            if get(old) != get(&a) {
                out.changes.push(Change {
                    report: report.into(), table: a.security.clone(), indicator: a.isin.clone(), measure: name.into(), period: a.issue_date.format("%d %b %Y").to_string(),
                    old: get(old), new: get(&a), old_issue: a.issue_date, new_issue: today,
                });
            }
        }
        *old = a;
    }
    saved.sort_by(|a, b| (a.issue_date, &a.isin).cmp(&(b.issue_date, &b.isin)));
    out
}

fn dates(name: &str, v: impl Iterator<Item = NaiveDate>) -> Series {
    DateChunked::from_naive_date(name.into(), v).into_series()
}
fn words(name: &str, v: impl Iterator<Item = String>) -> Series {
    Series::new(name.into(), v.collect::<Vec<_>>())
}

/// A figure of the master file: with the report it is from and, for an auction, the ISIN.
#[derive(Debug, Clone, PartialEq)]
pub struct Filed {
    pub report: String,
    pub detail: String,
    pub figure: Figure,
}

/// An auction's figures with the names of their columns.
pub fn auction_numbers(a: &Auction) -> Vec<(&'static str, Option<f64>)> {
    AUCTION_NUMBERS.iter().map(|(name, get)| (*name, get(a))).collect()
}

/// The line's name without what all lines of its table share ("Saudi Arabia", not "Workers' remittances, Saudi Arabia"), for a chart or a
/// pivot of that one table, whose title says the rest.
pub const ITEM: &str = "Item";

/// The tables whose lines are all named "<this>, <line>".
pub(super) const SHARED_NAMES: [(&str, &str); 3] = [("Exports by category", "Exports"), ("Imports by category", "Imports, customs-based"), ("Workers' remittances by country", "Workers' remittances")];

fn item(f: &Figure) -> String {
    let shared = SHARED_NAMES.iter().find(|(table, _)| *table == f.table);
    let Some(own) = shared.and_then(|(_, name)| f.indicator.strip_prefix(name)?.strip_prefix(", ")) else { return f.indicator.clone() };
    let mut letters = own.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// How many months before the newest month of the table a line is, so that a chart can keep to the last years as the table grows.
pub const MONTHS_BACK: &str = "Months back";

fn months_back(days: &[NaiveDate], newest: Option<NaiveDate>) -> Series {
    let month = |d: &NaiveDate| d.year() * 12 + d.month() as i32;
    let last = newest.as_ref().map_or(0, month);
    Series::new(MONTHS_BACK.into(), days.iter().map(|d| last - month(d)).collect::<Vec<_>>())
}

pub fn save_filed(path: &Path, all: &[Filed], ctx: &JobCtx) -> Result<()> {
    let f: Vec<&Figure> = all.iter().map(|f| &f.figure).collect();
    let mut cols = vec![words("Report", all.iter().map(|f| f.report.clone()))];
    cols.extend(figure_columns(&f));
    cols.push(words("Detail", all.iter().map(|f| f.detail.clone())));
    cols.push(words(ITEM, f.iter().map(|f| item(f))));
    // for a chart or a pivot of the newest figures only, which then moves on by itself
    let mut newest: HashMap<(&str, &str, &str, Span), NaiveDate> = HashMap::new();
    for f in all {
        let end = f.figure.period.end;
        newest.entry((&f.report, &f.figure.table, &f.figure.measure, f.figure.period.span)).and_modify(|d| *d = end.max(*d)).or_insert(end);
    }
    let is_new = |f: &Filed| newest.get(&(f.report.as_str(), f.figure.table.as_str(), f.figure.measure.as_str(), f.figure.period.span)) == Some(&f.figure.period.end);
    cols.push(words("Newest", all.iter().map(|f| if is_new(f) { "Yes" } else { "No" }.to_string())));
    // what is still to come (a projection, a fiscal year under way) does not count as the newest month
    let ends: Vec<NaiveDate> = f.iter().map(|f| f.period.end).collect();
    let newest = f.iter().filter(|f| f.period.end <= f.issue).map(|f| f.period.end).max();
    cols.push(months_back(&ends, newest));
    write(path, DataFrame::new(cols)?, ctx)
}

pub fn load_filed(path: &Path) -> Result<Vec<Filed>> {
    let Some(df) = open(path)? else { return Ok(Vec::new()) };
    let t = Table(&df, path);
    let (report, detail) = (t.words("Report")?, t.words("Detail")?);
    Ok(figures_of(&t)?.into_iter().zip(report).zip(detail).map(|((figure, report), detail)| Filed { report, detail, figure }).collect())
}

pub fn save_figures(path: &Path, f: &[Figure], ctx: &JobCtx) -> Result<()> {
    write(path, DataFrame::new(figure_columns(&f.iter().collect::<Vec<_>>()))?, ctx)
}

fn figure_columns(f: &[&Figure]) -> Vec<Series> {
    vec![
        words("Table", f.iter().map(|f| f.table.clone())),
        words("Indicator", f.iter().map(|f| f.indicator.clone())),
        words("Measure", f.iter().map(|f| f.measure.clone())),
        words("Period", f.iter().map(|f| f.period.label())),
        words("Period type", f.iter().map(|f| f.period.span.words().to_string())),
        dates("Period start", f.iter().map(|f| f.period.start)),
        dates("Period end", f.iter().map(|f| f.period.end)),
        Series::new("Value".into(), f.iter().map(|f| f.value).collect::<Vec<_>>()),
        words("Unit", f.iter().map(|f| f.unit.clone())),
        words("Mark", f.iter().map(|f| f.status.words().to_string())),
        dates("Issue", f.iter().map(|f| f.issue)),
        Series::new("Decimals".into(), f.iter().map(|f| f.decimals).collect::<Vec<_>>()),
    ]
}

pub(super) fn write(path: &Path, mut df: DataFrame, ctx: &JobCtx) -> Result<()> {
    write_atomic(path, ctx, |p| Ok(ParquetWriter::new(std::fs::File::create(p)?).finish(&mut df)?))
        .with_context(|| format!("{} could not be written. Close any other program that has it open, and fetch again", path.display()))?;
    Ok(())
}

/// A saved table, or `None` when there is none yet.
fn open(path: &Path) -> Result<Option<DataFrame>> {
    if !path.exists() {
        return Ok(None);
    }
    let read = std::fs::File::open(path).map_err(anyhow::Error::from).and_then(|f| Ok(ParquetReader::new(f).finish()?));
    read.map(Some).with_context(|| format!("{} could not be read", path.display()))
}

struct Table<'a>(&'a DataFrame, &'a Path);

impl Table<'_> {
    fn bad(&self, name: &str) -> String {
        format!("{} is not a table this app saved: its column \"{name}\" is missing or different. Move it away, or choose another folder", self.1.display())
    }
    fn words(&self, name: &str) -> Result<Vec<String>> {
        let c = self.0.column(name).with_context(|| self.bad(name))?.str().with_context(|| self.bad(name))?;
        c.into_iter().map(|v| v.map(str::to_string).with_context(|| self.bad(name))).collect()
    }
    fn dates(&self, name: &str) -> Result<Vec<NaiveDate>> {
        let c = self.0.column(name).with_context(|| self.bad(name))?.date().with_context(|| self.bad(name))?;
        c.as_date_iter().map(|v| v.with_context(|| self.bad(name))).collect()
    }
    fn numbers(&self, name: &str) -> Result<Vec<Option<f64>>> {
        Ok(self.0.column(name).with_context(|| self.bad(name))?.f64().with_context(|| self.bad(name))?.into_iter().collect())
    }
}

pub fn load_figures(path: &Path) -> Result<Vec<Figure>> {
    let Some(df) = open(path)? else { return Ok(Vec::new()) };
    figures_of(&Table(&df, path))
}

fn figures_of(t: &Table) -> Result<Vec<Figure>> {
    let df = t.0;
    let (table, indicator, measure, kind, unit, mark) = (t.words("Table")?, t.words("Indicator")?, t.words("Measure")?, t.words("Period type")?, t.words("Unit")?, t.words("Mark")?);
    let (start, end, issue, value) = (t.dates("Period start")?, t.dates("Period end")?, t.dates("Issue")?, t.numbers("Value")?);
    let decimals: Vec<Option<i32>> = df.column("Decimals").with_context(|| t.bad("Decimals"))?.i32().with_context(|| t.bad("Decimals"))?.into_iter().collect();
    let mut out = Vec::with_capacity(df.height());
    let texts = table.into_iter().zip(indicator).zip(measure).zip(kind).zip(unit).zip(mark);
    for ((((((((((table, indicator), measure), kind), unit), mark), start), end), issue), value), decimals) in texts.zip(start).zip(end).zip(issue).zip(value).zip(decimals) {
        let span = [Span::Day, Span::Month, Span::Months, Span::FiscalYear, Span::CalendarYear, Span::Days].into_iter().find(|s| s.words() == kind).with_context(|| t.bad("Period type"))?;
        let status = [Status::Final, Status::Provisional, Status::Revised].into_iter().find(|s| s.words() == mark).with_context(|| t.bad("Mark"))?;
        let value = value.with_context(|| t.bad("Value"))?;
        out.push(Figure { table, indicator, measure, period: Period { start, end, span }, value, unit, status, issue, decimals });
    }
    Ok(out)
}

pub fn save_auctions(path: &Path, a: &[Auction], ctx: &JobCtx) -> Result<()> {
    let text: [fn(&Auction) -> &String; 4] = [|a| &a.isin, |a| &a.kind, |a| &a.security, |a| &a.maturity];
    let mut cols = vec![dates("Issue date", a.iter().map(|a| a.issue_date))];
    cols.extend(AUCTION_WORDS.iter().zip(text).map(|(n, get)| words(n, a.iter().map(|a| get(a).clone()))));
    cols.extend(AUCTION_NUMBERS.iter().map(|(n, get)| Series::new((*n).into(), a.iter().map(get).collect::<Vec<_>>())));
    let days: Vec<NaiveDate> = a.iter().map(|a| a.issue_date).collect();
    cols.push(months_back(&days, days.iter().max().copied()));
    write(path, DataFrame::new(cols)?, ctx)
}

pub fn load_auctions(path: &Path) -> Result<Vec<Auction>> {
    let Some(df) = open(path)? else { return Ok(Vec::new()) };
    let t = Table(&df, path);
    let day = t.dates("Issue date")?;
    let text = AUCTION_WORDS.iter().map(|n| t.words(n)).collect::<Result<Vec<_>>>()?;
    let num = AUCTION_NUMBERS.iter().map(|(n, _)| t.numbers(n)).collect::<Result<Vec<_>>>()?;
    day.into_iter()
        .enumerate()
        .map(|(i, issue_date)| {
            let w = |k: usize| text.get(k).and_then(|c| c.get(i)).cloned().unwrap_or_default();
            let n = |k: usize| num.get(k).and_then(|c| c.get(i)).copied().flatten();
            if w(0).is_empty() {
                bail!("{}", t.bad("ISIN"));
            }
            Ok(Auction {
                issue_date, isin: w(0), kind: w(1), security: w(2).trim_start_matches('0').to_string(), maturity: w(3), reissue_years: n(0), bids_received: n(1), received_crore: n(2), received_low: n(3),
                received_high: n(4), bids_accepted: n(5), accepted_crore: n(6), sale_crore: n(7), accepted_low: n(8), accepted_high: n(9), average_price: n(10),
                cut_off_yield: n(11), standard_yield: n(12), devolved_bb_crore: n(13), devolved_pd_crore: n(14),
            })
        })
        .collect()
}

/// Adds the changes to their list. One that is on it already (a fetch that was broken off and run again) is not added twice.
pub fn add_changes(path: &Path, new: &[Change], today: NaiveDate, ctx: &JobCtx) -> Result<()> {
    if new.is_empty() {
        return Ok(());
    }
    let mut all: Vec<(NaiveDate, Change)> = Vec::new();
    if let Some(df) = open(path)? {
        let t = Table(&df, path);
        let day = t.dates("Found on")?;
        let text = ["Report", "Table", "Indicator", "Measure", "Period"].iter().map(|n| t.words(n)).collect::<Result<Vec<_>>>()?;
        let (old, new, oi, ni) = (t.numbers("Old value")?, t.numbers("New value")?, t.dates("Old issue")?, t.dates("New issue")?);
        for (i, ((((day, old), new), old_issue), new_issue)) in day.into_iter().zip(old).zip(new).zip(oi).zip(ni).enumerate() {
            let w = |k: usize| text.get(k).and_then(|c| c.get(i)).cloned().unwrap_or_default();
            all.push((day, Change { report: w(0), table: w(1), indicator: w(2), measure: w(3), period: w(4), old, new, old_issue, new_issue }));
        }
    }
    for c in new {
        if !all.iter().any(|(_, a)| a == c) {
            all.push((today, c.clone()));
        }
    }
    let df = DataFrame::new(vec![
        dates("Found on", all.iter().map(|(d, _)| *d)),
        words("Report", all.iter().map(|(_, c)| c.report.clone())),
        words("Table", all.iter().map(|(_, c)| c.table.clone())),
        words("Indicator", all.iter().map(|(_, c)| c.indicator.clone())),
        words("Measure", all.iter().map(|(_, c)| c.measure.clone())),
        words("Period", all.iter().map(|(_, c)| c.period.clone())),
        Series::new("Old value".into(), all.iter().map(|(_, c)| c.old).collect::<Vec<_>>()),
        Series::new("New value".into(), all.iter().map(|(_, c)| c.new).collect::<Vec<_>>()),
        dates("Old issue", all.iter().map(|(_, c)| c.old_issue)),
        dates("New issue", all.iter().map(|(_, c)| c.new_issue)),
    ])?;
    write(path, df, ctx)
}
