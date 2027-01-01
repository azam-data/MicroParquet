//! The master file: every figure of every report in one long table, and two small ones made from it (the latest figures, and the
//! same as one row for the cards of a dashboard). It is put together again after each fetch from the reports' own tables, which only
//! grow; a report whose table is no longer in the folder keeps the rows the master has.

use std::path::Path;

use anyhow::{Context, Result};
use chrono::{Datelike, Months, NaiveDate};
use polars::prelude::*;

use super::run::Report;
use super::store::{self, load_auctions, load_figures, Filed};
use super::period::{Period, Span, Status};
use super::tables::{Figure, VALUE, YEARLY};
use super::web::Auction;
use crate::jobs::JobCtx;

pub const MASTER_FILE: &str = "BB master.parquet";
pub const LATEST_FILE: &str = "BB latest figures.parquet";
pub const HEADLINE_FILE: &str = "BB headline figures.parquet";
/// The table of the master that holds the auctions.
pub const AUCTIONS: &str = "Securities auctions";

/// Makes the three files again from the tables in `folder`. Returns how many figures the master has.
pub fn rebuild(folder: &Path, ctx: &JobCtx) -> Result<usize> {
    let path = folder.join(MASTER_FILE);
    let before = store::load_filed(&path)?;
    let mut all: Vec<Filed> = Vec::new();
    for r in Report::ALL {
        let file = folder.join(r.file());
        if !file.is_file() {
            all.extend(before.iter().filter(|f| f.report == r.name()).cloned());
            continue;
        }
        if r == Report::Auctions {
            let auctions = load_auctions(&file)?;
            // an older build wrote the table without "Months back"
            store::save_auctions(&file, &auctions, ctx)?;
            all.extend(auctions.iter().flat_map(auction));
        } else {
            all.extend(load_figures(&file)?.into_iter().map(|figure| Filed { report: r.name().into(), detail: String::new(), figure }));
        }
        ctx.check()?;
    }
    if all.is_empty() {
        return Ok(0);
    }
    for f in &mut all {
        on_the_year(&mut f.figure);
    }
    store::save_filed(&path, &all, ctx)?;
    let latest = latest(&all);
    save_latest(&folder.join(LATEST_FILE), &latest, ctx)?;
    save_headline(&folder.join(HEADLINE_FILE), &latest, ctx)?;
    Ok(all.len())
}

/// A change over the same month a year before has one name in the master, whatever the report calls it: each month's is then one more
/// point of a series.
fn on_the_year(f: &mut Figure) {
    let Some(over) = f.measure.strip_prefix(OVER).and_then(super::period::heading) else { return };
    let (a, b) = (over.period, f.period);
    if a.span == b.span && b.span != Span::Days && b.span != Span::Day && b.end.year() - a.end.year() == 1 && b.end.month() == a.end.month() {
        f.measure = YEARLY.into();
    }
}

const OVER: &str = "% change over ";

/// The security's name in one form ("91-day bill", "10-year bond", "3-year floating rate bond").
pub fn security(a: &Auction) -> String {
    let n: String = a.security.trim_start().chars().take_while(char::is_ascii_digit).collect();
    let n = n.trim_start_matches('0');
    if n.is_empty() {
        return a.security.clone();
    }
    match a.kind.as_str() {
        "Treasury bill" => format!("{n}-day bill"),
        "Treasury bond" => format!("{n}-year bond"),
        k if k.starts_with("Floating") => format!("{n}-year floating rate bond"),
        _ => a.security.clone(),
    }
}

fn auction(a: &Auction) -> Vec<Filed> {
    let name = security(a);
    let day = Period { start: a.issue_date, end: a.issue_date, span: Span::Day };
    store::auction_numbers(a)
        .into_iter()
        .filter_map(|(measure, v)| Some((measure, v?)))
        .map(|(measure, value)| {
            let unit = if measure.contains("yield") {
                "%"
            } else if measure.contains("BDT crore") {
                "BDT crore"
            } else if measure.contains("price") {
                "BDT"
            } else if measure.starts_with("Years") {
                "Years"
            } else {
                "Number"
            };
            Filed {
                report: Report::Auctions.name().into(),
                detail: a.isin.clone(),
                figure: Figure { table: AUCTIONS.into(), indicator: name.clone(), measure: measure.into(), period: day, value, unit: unit.into(), status: Status::Final, issue: a.issue_date, decimals: None },
            }
        })
        .collect()
}

/// A figure that stands on the first page of the analysis, and where the master has it: the newest of the places is taken.
struct Key {
    group: &'static str,
    name: &'static str,
    unit: &'static str,
    decimals: i32,
    at: &'static [At],
}

/// Table, indicator, measure, and what its figures are multiplied with to come to the key's unit.
type At = (&'static str, &'static str, &'static str, f64);

const EXTERNAL: &str = "External sector";
const PRICES: &str = "Money, prices and rates";
const GOVERNMENT: &str = "Government finance";
const BANKS: &str = "Banks and markets";
const WEEK: &str = "Reserves, exchange rate and call money";

const fn key(group: &'static str, name: &'static str, unit: &'static str, decimals: i32, at: &'static [At]) -> Key {
    Key { group, name, unit, decimals, at }
}

const KEYS: &[Key] = &[
    key(EXTERNAL, "Gross reserves", "million US$", 0, &[(WEEK, "Foreign exchange reserve", VALUE, 1000.0), ("Foreign exchange reserves", "Gross foreign exchange reserves", VALUE, 1.0)]),
    key(EXTERNAL, "Reserves (BPM6)", "million US$", 0, &[(WEEK, "Foreign exchange reserve (BPM6)", VALUE, 1000.0), ("Foreign exchange reserves", "Gross foreign exchange reserves (BPM6)", VALUE, 1.0)]),
    key(EXTERNAL, "Remittance, month", "million US$", 0, &[("Remittance by month", "Workers' remittance, all banks", VALUE, 1.0), ("Workers' remittances", "Workers' remittances", VALUE, 1.0)]),
    key(EXTERNAL, "Exports, month", "million US$", 0, &[("Exports", "Exports", VALUE, 1.0), ("Exports", "Exports (f.o.b.)", VALUE, 1000.0)]),
    key(EXTERNAL, "Imports, month", "million US$", 0, &[("Imports and import L/Cs", "Imports, customs-based (C&F)", VALUE, 1.0), ("Imports", "Imports (C&F)", VALUE, 1000.0)]),
    key(EXTERNAL, "US dollar rate", "BDT per US$", 2, &[(WEEK, "Interbank exchange rate, average", VALUE, 1.0), ("Exchange rates", "US dollar, month end", VALUE, 1.0)]),
    key(PRICES, "Inflation, point to point", "%", 2, &[("Consumer prices", "Inflation general, point to point", VALUE, 1.0), ("Inflation", "Inflation, point to point", VALUE, 1.0)]),
    key(PRICES, "Inflation, twelve-month average", "%", 2, &[("Consumer prices", "Inflation general, twelve-month average", VALUE, 1.0), ("Inflation", "Inflation, twelve-month average", VALUE, 1.0)]),
    key(PRICES, "Policy rate (repo)", "%", 2, &[("Yields and policy rates", "Policy rate (repo)", VALUE, 1.0)]),
    key(PRICES, "Call money rate", "%", 2, &[(WEEK, "Overnight call money rate, weighted average", VALUE, 1.0), ("Yields and policy rates", "Call money rate", VALUE, 1.0)]),
    key(PRICES, "Broad money (M2)", "BDT crore", 0, &[("Money and credit", "Broad money (M2)", VALUE, 1.0)]),
    key(PRICES, "Credit to the private sector", "BDT crore", 0, &[("Money and credit", "Credit to the private sector", VALUE, 1.0)]),
    key(GOVERNMENT, "91-day bill, cut-off yield", "%", 2, &[(AUCTIONS, "91-day bill", CUT_OFF, 1.0)]),
    key(GOVERNMENT, "364-day bill, cut-off yield", "%", 2, &[(AUCTIONS, "364-day bill", CUT_OFF, 1.0)]),
    key(GOVERNMENT, "10-year bond, cut-off yield", "%", 2, &[(AUCTIONS, "10-year bond", CUT_OFF, 1.0)]),
    key(GOVERNMENT, "Government debt to banks", "BDT crore", 0, &[("Net government domestic borrowing", "Outstanding borrowing, banks", VALUE, 1.0)]),
    key(GOVERNMENT, "Government debt outside banks", "BDT crore", 0, &[("Net government domestic borrowing", "Outstanding borrowing, non-bank sources", VALUE, 1.0)]),
    key(GOVERNMENT, "Savings certificates, net sale", "BDT crore", 0, &[("National savings certificates", "National savings certificates, net sale", VALUE, 1.0)]),
    key(GOVERNMENT, "Tax revenue (NBR), month", "BDT crore", 0, &[("Tax revenue (NBR)", "Tax revenue (NBR)", VALUE, 1.0), ("Tax revenue", "Tax revenue, NBR", VALUE, 1.0)]),
    key(BANKS, "Deposit rate, all banks", "%", 2, &[("Interest rate spread", "All banks, deposit rate", VALUE, 1.0)]),
    key(BANKS, "Lending rate, all banks", "%", 2, &[("Interest rate spread", "All banks, advance rate", VALUE, 1.0)]),
    key(BANKS, "Interest rate spread", "%", 2, &[("Interest rate spread", "All banks, spread", VALUE, 1.0)]),
    key(BANKS, "Classified loans", "% of loans", 2, &[("Classified loans", "Classified loans to total outstanding", VALUE, 1.0)]),
    key(BANKS, "Advance-deposit ratio", "%", 2, &[("Liquidity ratios", "Advance/investment-deposit ratio (ADR/IDR)", VALUE, 1.0)]),
    key(BANKS, "Share index (DSEX)", "Index", 0, &[("Share price indices", "DSE broad index (DSEX)", VALUE, 1.0), ("Capital market (DSE)", "DSE broad index (DSEX)", VALUE, 1.0)]),
];

pub const CUT_OFF: &str = "Cut-off yield %";

/// The newest value of a key figure, the one before it and the one of a year before.
#[derive(Debug, Clone, PartialEq)]
pub struct Latest {
    pub group: &'static str,
    pub name: &'static str,
    pub unit: &'static str,
    pub decimals: i32,
    /// `None`: nothing fetched so far has it.
    pub now: Option<(Period, f64)>,
    pub before: Option<(Period, f64)>,
    pub year_ago: Option<(Period, f64)>,
}

pub fn latest(all: &[Filed]) -> Vec<Latest> {
    KEYS.iter()
        .map(|k| {
            let mut out = Latest { group: k.group, name: k.name, unit: k.unit, decimals: k.decimals, now: None, before: None, year_ago: None };
            for (table, indicator, measure, times) in k.at {
                let mut v: Vec<(Period, f64, NaiveDate)> = all
                    .iter()
                    .map(|f| &f.figure)
                    .filter(|f| matches!(f.period.span, Span::Month | Span::Day) && f.table == *table && f.indicator == *indicator && f.measure == *measure)
                    .map(|f| (f.period, round(f.value * times, f.decimals.map_or(6, |d| k.decimals.max(d - times.log10() as i32))), f.issue))
                    .collect();
                // Printed in two reports: the one from the newer issue stands.
                v.sort_by_key(|(p, _, issue)| (p.end, *issue));
                v.dedup_by(|a, b| {
                    let same = a.0 == b.0;
                    if same {
                        *b = *a;
                    }
                    same
                });
                let Some(&(p, now, _)) = v.last() else { continue };
                if out.now.is_some_and(|(o, _)| o.end >= p.end) {
                    continue;
                }
                let at = |want: NaiveDate| v.iter().rev().find(|(q, _, _)| q.end.year() == want.year() && q.end.month() == want.month() && (p.span == Span::Month || q.end <= want)).map(|(q, x, _)| (*q, *x));
                out.now = Some((p, now));
                out.before = v.len().checked_sub(2).and_then(|i| v.get(i)).map(|(q, x, _)| (*q, *x));
                out.year_ago = p.end.checked_sub_months(Months::new(12)).and_then(at);
            }
            out
        })
        .collect()
}

fn round(v: f64, decimals: i32) -> f64 {
    let m = 10f64.powi(decimals.clamp(0, 9));
    (v * m).round() / m
}

fn save_latest(path: &Path, all: &[Latest], ctx: &JobCtx) -> Result<()> {
    let has: Vec<(usize, &Latest, Period, f64)> = all.iter().enumerate().filter_map(|(i, l)| l.now.map(|(p, v)| (i, l, p, v))).collect();
    let num = |name: &str, f: &dyn Fn(&Latest, f64) -> Option<f64>| Series::new(name.into(), has.iter().map(|(_, l, _, v)| f(l, *v)).collect::<Vec<_>>());
    let word = |name: &str, f: &dyn Fn(&Latest, &Period) -> String| Series::new(name.into(), has.iter().map(|(_, l, p, _)| f(l, p)).collect::<Vec<_>>());
    let change = |new: f64, old: f64| round(new - old, 6);
    // A rate moves in points; anything else also in percent.
    let pct = |l: &Latest, new: f64, old: f64| (!l.unit.starts_with('%') && old > 0.0 && new >= 0.0).then(|| round((new / old - 1.0) * 100.0, 2));
    let df = DataFrame::new(vec![
        Series::new("Order".into(), has.iter().map(|(i, ..)| *i as i32 + 1).collect::<Vec<_>>()),
        word("Group", &|l, _| l.group.into()),
        word("Key figure", &|l, _| l.name.into()),
        word("Unit", &|l, _| l.unit.into()),
        word("Latest period", &|_, p| p.label()),
        num("Latest", &|_, v| Some(v)),
        word("Period before", &|l, _| l.before.map_or(String::new(), |(p, _)| p.label())),
        num("Before", &|l, _| l.before.map(|(_, v)| v)),
        num("Change", &|l, v| l.before.map(|(_, b)| change(v, b))),
        num("Change %", &|l, v| l.before.and_then(|(_, b)| pct(l, v, b))),
        word("Year-ago period", &|l, _| l.year_ago.map_or(String::new(), |(p, _)| p.label())),
        num("A year ago", &|l, _| l.year_ago.map(|(_, v)| v)),
        num("Change in a year", &|l, v| l.year_ago.map(|(_, b)| change(v, b))),
        num("Change in a year %", &|l, v| l.year_ago.and_then(|(_, b)| pct(l, v, b))),
        DateChunked::from_naive_date("As of".into(), has.iter().map(|(_, _, p, _)| p.end)).into_series(),
    ])
    .context("The latest figures could not be put together")?;
    store::write(path, df, ctx)
}

/// What a headline column is called: the key figure and its unit.
pub fn headline_column(name: &str, unit: &str) -> String {
    format!("{name} ({unit})")
}

fn save_headline(path: &Path, all: &[Latest], ctx: &JobCtx) -> Result<()> {
    let cols = all
        .iter()
        .flat_map(|l| {
            let name = headline_column(l.name, l.unit);
            let period = Series::new(crate::kpi::period_column(&name).into(), [l.now.map_or(String::new(), |(p, _)| p.label())]);
            [Series::new(name.into(), [l.now.map(|(_, v)| v)]), period]
        })
        .collect();
    store::write(path, DataFrame::new(cols).context("The headline figures could not be put together")?, ctx)
}
