//! One fetch: for each report chosen, finds its issues, reads them and puts their figures into the saved tables. A report that
//! fails leaves its table as it was and the others go on.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use chrono::{Datelike, NaiveDate};

use super::net::{check, Source, Unreachable, Want};
use super::store::{add_changes, load_auctions, load_figures, merge_auctions, merge_figures, save_auctions, save_figures, Merged};
use super::tables::{Figure, Reading};
use super::web::{self, Issue};
use super::{borrowing, mei, remit_pdf, weekly};
use crate::jobs::{write_atomic, JobCtx};
use crate::pdf_publications::{extract_pdf_text_boxes, PdfTextBox};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Report {
    Auctions,
    Remittance,
    Weekly,
    Major,
    Borrowing,
}

impl Report {
    pub const ALL: [Report; 5] = [Report::Auctions, Report::Remittance, Report::Weekly, Report::Major, Report::Borrowing];

    pub const fn name(self) -> &'static str {
        match self {
            Report::Auctions => "Government securities auctions",
            Report::Remittance => "Workers' remittance",
            Report::Weekly => "Weekly Selected Economic Indicators",
            Report::Major => "Major Economic Indicators",
            Report::Borrowing => "Government domestic borrowing",
        }
    }

    /// The name of its table in the folder.
    pub fn file(self) -> &'static str {
        match self {
            Report::Auctions => "BB securities auctions.parquet",
            Report::Remittance => "BB remittance.parquet",
            Report::Weekly => "BB weekly indicators.parquet",
            Report::Major => "BB major indicators.parquet",
            Report::Borrowing => "BB government borrowing.parquet",
        }
    }

    /// The first issue laid out as the readers know it: older ones would be fetched only to be refused. Checked on real issues.
    fn readable_from(self) -> Option<NaiveDate> {
        let (y, m, d) = match self {
            Report::Auctions | Report::Remittance => return None,
            Report::Weekly => (2026, 3, 1),
            Report::Major => (2026, 1, 1),
            Report::Borrowing => (2025, 7, 1),
        };
        NaiveDate::from_ymd_opt(y, m, d)
    }
}

/// The first month of the bank's auction pages that was checked: how far back "everything" goes.
pub fn first_month() -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(2015, 1, 1)
}

pub const CHANGES_FILE: &str = "BB changed figures.parquet";
pub const NOTES_FILE: &str = "BB notes of the last fetch.txt";
pub const PDF_FOLDER: &str = "Downloaded reports";

const AUCTIONS: &str = "/en/index.php/monetaryactivity/treasury";
const REMITTANCE: &str = "/en/index.php/econdata/wageremitance";
const REMITTANCE_PDF: &str = "/econdata/provisionalwrem/premittances.pdf";
const WEEKLY: &str = "/en/index.php/publication/publictn/5/27";
const MAJOR: &str = "/en/index.php/publication/publictn/3/11";
const BORROWING: &str = "/en/index.php/publication/publictn/3/58";

#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub reports: Vec<Report>,
    /// Issues from this day on; `None`: only the newest.
    pub since: Option<NaiveDate>,
    pub folder: PathBuf,
}

/// The files made from the reports' tables.
const MADE: [&str; 4] = [CHANGES_FILE, super::master::MASTER_FILE, super::master::LATEST_FILE, super::master::HEADLINE_FILE];

/// The names of those of `files` that are made from the reports' tables while none of these is beside them (a project saved with its
/// data holds only the files it reads), so nothing can bring them up to date.
pub fn without_reports(files: &[PathBuf]) -> Vec<String> {
    let alone = |f: &&PathBuf| f.parent().is_some_and(|d| !Report::ALL.into_iter().any(|r| d.join(r.file()).is_file()));
    let name = |f: &PathBuf| f.file_name().and_then(|n| n.to_str()).filter(|n| MADE.contains(n)).map(|_| f.file_stem().unwrap_or_default().to_string_lossy().into_owned());
    files.iter().filter(alone).filter_map(name).collect()
}

/// What has to be fetched to bring `files` up to date, one fetch for each folder they are in; files of other kinds are passed over.
/// A file made from several reports needs every report whose table is there. Issues are looked for from two months before the oldest
/// of those tables was written, so that none that came out meanwhile is missed.
pub fn asks_for(files: &[PathBuf]) -> Vec<Ask> {
    let made = MADE;
    let mut out: Vec<Ask> = Vec::new();
    for f in files {
        let (Some(folder), Some(name)) = (f.parent(), f.file_name().and_then(|n| n.to_str())) else { continue };
        let reports: Vec<Report> = Report::ALL.into_iter().filter(|r| name == r.file() || (made.contains(&name) && folder.join(r.file()).is_file())).collect();
        if reports.is_empty() {
            continue;
        }
        match out.iter_mut().find(|a| a.folder == folder) {
            Some(a) => a.reports.extend(reports),
            None => out.push(Ask { reports, since: None, folder: folder.to_path_buf() }),
        }
    }
    for a in &mut out {
        a.reports = Report::ALL.into_iter().filter(|r| a.reports.contains(r)).collect();
        let written = a.reports.iter().filter_map(|r| std::fs::metadata(a.folder.join(r.file())).and_then(|m| m.modified()).ok()).min();
        a.since = written.and_then(|t| chrono::DateTime::<chrono::Local>::from(t).date_naive().checked_sub_months(chrono::Months::new(2)));
    }
    out
}

/// What came of one report.
#[derive(Debug, Clone, PartialEq)]
pub struct Done {
    pub report: Report,
    /// Its table; `None` when nothing was saved.
    pub file: Option<PathBuf>,
    /// The name of the newest issue read.
    pub newest: String,
    pub issues: usize,
    pub added: usize,
    pub changed: usize,
    pub rows: usize,
    /// What was left out, in plain words.
    pub problems: Vec<String>,
    /// Why nothing was saved.
    pub error: Option<String>,
}

/// Runs a fetch. Only a cancel is an error; everything else is told per report.
pub fn fetch(site: &dyn Source, ask: &Ask, today: NaiveDate, ctx: &JobCtx) -> Result<Vec<Done>> {
    std::fs::create_dir_all(&ask.folder).with_context(|| format!("The folder {} could not be made", ask.folder.display()))?;
    let mut out: Vec<Done> = Vec::new();
    let mut unreachable: Option<String> = None;
    for (k, report) in ask.reports.iter().enumerate() {
        let step = Step { site, ask, today, ctx, report: *report, k, n: ask.reports.len() };
        let done = match &unreachable {
            Some(why) => Err(anyhow!("{why}")),
            None => step.run(),
        };
        ctx.check()?;
        out.push(match done {
            Ok(d) => d,
            Err(e) => {
                let why = format!("{e:#}");
                if e.is::<Unreachable>() {
                    unreachable = Some(why.clone());
                }
                Done { report: *report, file: None, newest: String::new(), issues: 0, added: 0, changed: 0, rows: 0, problems: Vec::new(), error: Some(why) }
            }
        });
    }
    write_atomic(&ask.folder.join(NOTES_FILE), ctx, |p| Ok(std::fs::write(p, notes(&out, today))?))?;
    Ok(out)
}

/// A fetch with what came after it: the ready project over the master file, or why it could not be made.
#[derive(Debug, Clone)]
pub struct Fetched {
    pub done: Vec<Done>,
    pub analysis: Option<std::result::Result<PathBuf, String>>,
}

/// `fetch`, then the master file and the project, when any report came in.
pub fn fetch_and_renew(site: &dyn Source, ask: &Ask, today: NaiveDate, ctx: &JobCtx) -> Result<Fetched> {
    let done = fetch(site, ask, today, ctx)?;
    let analysis = if done.iter().any(|d| d.file.is_some()) { super::suite::renew(&ask.folder, ctx).map_err(|e| format!("{e:#}")).transpose() } else { None };
    Ok(Fetched { done, analysis })
}

fn notes(all: &[Done], today: NaiveDate) -> String {
    let mut t = format!("Bangladesh Bank data, fetched on {}\r\n", today.format("%d %B %Y"));
    for d in all {
        t.push_str(&format!("\r\n{}\r\n", d.report.name()));
        match &d.error {
            Some(e) => t.push_str(&format!("  Not fetched: {e}\r\n")),
            None => t.push_str(&format!("  Issues read: {}. New figures: {}. Changed figures: {}. Figures in the table: {}.\r\n", d.issues, d.added, d.changed, d.rows)),
        }
        for p in &d.problems {
            t.push_str(&format!("  Left out: {p}\r\n"));
        }
    }
    t
}

struct Step<'a> {
    site: &'a dyn Source,
    ask: &'a Ask,
    today: NaiveDate,
    ctx: &'a JobCtx,
    report: Report,
    k: usize,
    n: usize,
}

impl Step<'_> {
    fn run(&self) -> Result<Done> {
        match self.report {
            Report::Auctions => self.auctions(),
            Report::Remittance => self.remittance(),
            Report::Weekly => self.issues(WEEKLY, weekly::read),
            Report::Major => self.issues(MAJOR, mei::read),
            Report::Borrowing => self.issues(BORROWING, borrowing::read),
        }
    }

    /// Progress: this report's share of the whole.
    fn tell(&self, what: &str, done: usize, of: usize) {
        let part = (self.k as f32 + done as f32 / of.max(1) as f32) / self.n.max(1) as f32;
        self.ctx.set_progress(format!("{}: {what}", self.report.name()), Some(part));
    }

    fn page(&self, url: &str, form: Option<(&str, &str)>) -> Result<String> {
        let data = self.site.get(url, form, Want::Page, &|| self.ctx.is_cancelled())?;
        Ok(String::from_utf8_lossy(&data).into_owned())
    }

    /// A PDF: the copy kept from an earlier fetch when `name` is given, else from the site. It is kept next to the tables.
    fn pdf(&self, url: &str, name: Option<String>) -> Result<Vec<PdfTextBox>> {
        let folder = self.ask.folder.join(PDF_FOLDER).join(self.report.name().replace('\'', ""));
        let kept = name.as_ref().map(|n| folder.join(n)).filter(|p| p.is_file()).and_then(|p| std::fs::read(p).ok()).filter(|d| check(d, Want::Pdf).is_ok());
        let data = match kept {
            Some(d) => d,
            None => {
                let d = self.site.get(url, None, Want::Pdf, &|| self.ctx.is_cancelled())?;
                std::fs::create_dir_all(&folder).with_context(|| format!("The folder {} could not be made", folder.display()))?;
                let file = name.unwrap_or_else(|| format!("{} {}", self.today, file_name(url)));
                write_atomic(&folder.join(file), self.ctx, |p| Ok(std::fs::write(p, &d)?))?;
                d
            }
        };
        extract_pdf_text_boxes(&data).context("The PDF could not be read")
    }

    fn path(&self) -> PathBuf {
        self.ask.folder.join(self.report.file())
    }

    fn auctions(&self) -> Result<Done> {
        // The first page has the newest auction of each kind; each month has its own page.
        let mut pages: Vec<Option<NaiveDate>> = vec![None];
        let first = self.today.with_day(1).context("today is not a date")?;
        let from = match self.ask.since {
            Some(d) => d.with_day(1).context("the first month is not a date")?,
            None => first - chrono::Months::new(1),
        };
        let mut month = from;
        while month <= first {
            pages.push(Some(month));
            month = month.checked_add_months(chrono::Months::new(1)).context("the month is not a date")?;
        }
        let mut found = Vec::new();
        let mut problems = Vec::new();
        for (i, m) in pages.iter().enumerate() {
            let name = m.map_or("the newest auctions".to_string(), |m| m.format("%B %Y").to_string());
            self.tell(&name, i, pages.len());
            let form = m.map(|m| m.format("%B, %Y").to_string());
            let html = self.page(AUCTIONS, form.as_deref().map(|f| ("date_picker", f)))?;
            match web::auctions(&html) {
                Ok((a, left)) => {
                    // an auction of the first page is on its month's page as well
                    for p in left {
                        if !problems.iter().any(|q: &String| q.ends_with(&p)) {
                            problems.push(format!("{name}: {p}"));
                        }
                    }
                    found.push(a);
                }
                Err(e) => problems.push(format!("{name}: {e:#}.")),
            }
        }
        if found.is_empty() {
            bail!("{}", problems.join(" "));
        }
        let path = self.path();
        let mut saved = load_auctions(&path)?;
        let mut merged = Merged::default();
        for a in found.iter().rev().cloned() {
            let m = merge_auctions(self.report.name(), &mut saved, a, self.today);
            merged.added += m.added;
            merged.changes.extend(m.changes);
        }
        let newest = saved.iter().map(|a| a.issue_date).max().map_or(String::new(), |d| d.format("%d %B %Y").to_string());
        add_changes(&self.ask.folder.join(CHANGES_FILE), &merged.changes, self.today, self.ctx)?;
        save_auctions(&path, &saved, self.ctx)?;
        Ok(self.done(path, newest, found.len(), merged, saved.len(), problems))
    }

    fn remittance(&self) -> Result<Done> {
        self.tell("by bank", 0, 2);
        let mut problems = Vec::new();
        // The PDF first: where both have a month, the web page is the newer of the two.
        let pdf = self.pdf(REMITTANCE_PDF, None).and_then(|b| remit_pdf::read(&b));
        self.tell("by month", 1, 2);
        let web = self.page(REMITTANCE, None).and_then(|h| web::remittance(&h, self.today));
        let mut batches = Vec::new();
        for (what, r) in [("by bank", pdf), ("by month", web.map(|figures| Reading { figures, problems: Vec::new() }))] {
            match r {
                Ok(r) => {
                    problems.extend(r.problems);
                    batches.push(r.figures);
                }
                Err(e) if e.is::<Unreachable>() => return Err(e),
                Err(e) => problems.push(format!("Remittance {what}: {e:#}")),
            }
        }
        if batches.is_empty() {
            bail!("{}", problems.join(" "));
        }
        let newest = batches.iter().flatten().filter(|f| f.table == remit_pdf::BY_BANK).map(|f| f.issue).max();
        let newest = newest.map_or(String::new(), |d| d.format("%d %B %Y").to_string());
        self.keep(batches, newest, problems)
    }

    fn issues(&self, list: &str, read: fn(&[PdfTextBox]) -> Result<Reading>) -> Result<Done> {
        self.tell("the list of issues", 0, 1);
        let (all, undated) = web::issues(&self.page(list, None)?)?;
        let mut problems = Vec::new();
        let since = match (self.ask.since, self.report.readable_from()) {
            (Some(s), Some(first)) if s < first => {
                if all.iter().any(|i| i.date >= s && i.date < first) {
                    problems.push(format!("Issues before {} are laid out differently and were not fetched.", first.format("%B %Y")));
                }
                Some(first)
            }
            (s, _) => s,
        };
        let wanted: Vec<&Issue> = match since {
            // A report that comes out late may have nothing that new: its newest issue then
            Some(since) if all.first().is_some_and(|i| i.date >= since) => all.iter().filter(|i| i.date >= since).collect(),
            _ => all.iter().take(1).collect(),
        };
        if since.is_some() && undated > 0 {
            problems.push(format!("{undated} entry on the bank's list has no date and was not fetched."));
        }
        let mut batches = Vec::new();
        let mut left: Vec<(String, String)> = Vec::new();
        // Oldest first, so that each newer issue has the last word.
        for (k, i) in wanted.iter().rev().enumerate() {
            self.tell(&i.name, k, wanted.len());
            let boxes = self.pdf(&i.url, Some(format!("{} {}", i.date, file_name(&i.url))));
            match boxes.and_then(|b| read(&b)) {
                Ok(r) => {
                    for p in r.problems {
                        left.push((p, i.name.clone()));
                    }
                    batches.push(r.figures);
                }
                Err(e) if e.is::<Unreachable>() => return Err(e),
                Err(e) => left.push((format!("{e:#}"), i.name.clone())),
            }
            self.ctx.check()?;
        }
        problems.extend(said_once(left));
        if batches.is_empty() {
            bail!("{}", if problems.is_empty() { "No issue was found in that time.".to_string() } else { problems.join(" ") });
        }
        let newest = wanted.first().map_or(String::new(), |i| i.name.clone());
        self.keep(batches, newest, problems)
    }

    fn keep(&self, batches: Vec<Vec<Figure>>, newest: String, problems: Vec<String>) -> Result<Done> {
        let path = self.path();
        let mut saved = load_figures(&path)?;
        let mut merged = Merged::default();
        let n = batches.len();
        for b in batches {
            let m = merge_figures(self.report.name(), &mut saved, b);
            merged.added += m.added;
            merged.changes.extend(m.changes);
        }
        add_changes(&self.ask.folder.join(CHANGES_FILE), &merged.changes, self.today, self.ctx)?;
        save_figures(&path, &saved, self.ctx)?;
        Ok(self.done(path, newest, n, merged, saved.len(), problems))
    }

    fn done(&self, path: PathBuf, newest: String, issues: usize, m: Merged, rows: usize, problems: Vec<String>) -> Done {
        Done { report: self.report, file: Some(path), newest, issues, added: m.added, changed: m.changes.len(), rows, problems, error: None }
    }
}

/// What was left out of several issues for the same reason, said once.
fn said_once(left: Vec<(String, String)>) -> Vec<String> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for (why, issue) in left {
        match out.iter_mut().find(|(w, _)| *w == why) {
            Some((_, issues)) => issues.push(issue),
            None => out.push((why, vec![issue])),
        }
    }
    let name = |issues: &[String]| match issues {
        [one] => one.clone(),
        [first, .., last] => format!("{} issues, {first} to {last}", issues.len()),
        [] => String::new(),
    };
    out.into_iter().map(|(why, issues)| format!("{}: {why}", name(&issues))).collect()
}

/// The last part of an address as a safe file name.
fn file_name(url: &str) -> String {
    let last = url.rsplit('/').next().unwrap_or("report.pdf").replace("%20", " ");
    let safe: String = last.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') { c } else { '_' }).collect();
    let safe: String = safe.chars().rev().take(90).collect::<Vec<_>>().into_iter().rev().collect();
    if Path::new(&safe).extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) { safe } else { format!("{safe}.pdf") }
}
