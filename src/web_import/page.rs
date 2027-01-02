//! What an address has to offer: the tables of a page, or the table in a CSV, JSON or Excel file that stands there.

use super::browser::Browser;
use super::columns::{Column, Kind, Sheet, Style};
use super::html::{self, Cell, Grid};
use super::net::{Answer, Source};
use crate::jobs::JobCtx;
use anyhow::{bail, Context, Result};
use polars::prelude::{AnyValue, DataFrame};
use serde_json::Value;

/// How a page is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum How {
    /// As it is sent; the browser only when there is no table in that.
    #[default]
    Plain,
    /// In the computer's own browser, out of sight, after the page's scripts have run.
    Browser,
}

#[derive(Clone, Debug)]
pub struct Found {
    pub url: String,
    pub title: String,
    pub tables: Vec<Grid>,
    /// How the tables were found in the end.
    pub how: How,
}

/// Reads an address and lists its tables. An error says in plain words what stood in the way.
pub fn look(url: &str, how: How, source: &dyn Source, browser: &dyn Browser, ctx: &JobCtx) -> Result<Found> {
    let url = super::net::Address::parse(url)?.full();
    if how == How::Browser {
        return rendered(&url, browser, ctx);
    }
    ctx.set_progress("Loading the page\u{2026}", None);
    let a = source.get(&url, ctx)?;
    ctx.check()?;
    let found = |title: String, tables: Vec<Grid>| Found { url: url.clone(), title, tables, how: How::Plain };
    match what(&a) {
        What::Excel => Ok(found(file_name(&url), workbook(&a.data, ctx)?)),
        What::Json => {
            let v: Value = serde_json::from_slice(text_of(&a)?.trim_start_matches('\u{feff}').as_bytes()).context("The JSON at this address is damaged")?;
            let tables = json_tables(&v)?;
            if tables.is_empty() {
                bail!("The JSON at this address has no list of records.");
            }
            Ok(found(file_name(&url), tables))
        }
        What::Csv => Ok(found(file_name(&url), vec![csv(&text_of(&a)?, &file_name(&url))?])),
        What::Pdf => bail!("This is a PDF. Save it from your browser, then use \"PDF publication\" on Home."),
        What::Other => bail!("This address is neither a web page nor a CSV, JSON or Excel file."),
        What::Page => {
            let page = text_of(&a)?;
            if page.contains("<title>Request Rejected</title>") || page.contains("The requested URL was rejected") {
                bail!("The website refused to send this page.");
            }
            let tables = html::tables(&page);
            if !tables.is_empty() {
                return Ok(found(html::title(&page).unwrap_or_default(), tables));
            }
            if !html::has_scripts(&page) {
                bail!("There is no table on this page.");
            }
            rendered(&url, browser, ctx)
        }
    }
}

/// The page after its scripts have built it.
fn rendered(url: &str, browser: &dyn Browser, ctx: &JobCtx) -> Result<Found> {
    ctx.set_progress("Opening the page in the browser, out of sight\u{2026}", None);
    let page = browser.page(url, ctx).map_err(|e| {
        if e.downcast_ref::<crate::jobs::Cancelled>().is_some() {
            return e;
        }
        anyhow::anyhow!("This page builds its tables with scripts, and it could not be read through the browser. {e:#}")
    })?;
    ctx.check()?;
    let tables = html::tables(&page);
    if tables.is_empty() {
        bail!("No table was found on this page, also after opening it in the browser. What looks like a table may be a picture or a chart, or the page may ask for a sign-in.");
    }
    Ok(Found { url: url.to_string(), title: html::title(&page).unwrap_or_default(), tables, how: How::Browser })
}

enum What {
    Page,
    Csv,
    Json,
    Excel,
    Pdf,
    Other,
}

/// By what came, then by what the website calls it.
fn what(a: &Answer) -> What {
    let kind = a.kind.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    let start = String::from_utf8_lossy(a.data.get(..a.data.len().min(1024)).unwrap_or(&[])).trim_start_matches('\u{feff}').trim_start().to_ascii_lowercase();
    if a.data.starts_with(b"%PDF") {
        What::Pdf
    } else if a.data.starts_with(b"PK\x03\x04") {
        What::Excel
    } else if start.starts_with("<!doctype html") || start.starts_with("<html") || kind.contains("html") {
        What::Page
    } else if kind.contains("json") || start.starts_with('{') || start.starts_with("[{") {
        What::Json
    } else if kind.contains("csv") || kind.contains("tab-separated") || ends(&a.url, &[".csv", ".tsv", ".txt"]) {
        What::Csv
    } else if start.contains("<table") || start.contains("<body") || start.starts_with("<!--") {
        What::Page
    } else {
        What::Other
    }
}

fn ends(url: &str, endings: &[&str]) -> bool {
    let path = url.split('?').next().unwrap_or("").to_ascii_lowercase();
    endings.iter().any(|e| path.ends_with(e))
}

fn file_name(url: &str) -> String {
    let path = url.split('?').next().unwrap_or("");
    let last = path.rsplit('/').find(|p| !p.is_empty()).unwrap_or("");
    last.rsplit_once('.').map_or(last, |(s, _)| s).to_string()
}

/// The words of a page, by the encoding it names.
fn text_of(a: &Answer) -> Result<String> {
    let d = &a.data;
    if let Some(wide) = d.strip_prefix(b"\xff\xfe").map(|b| (b, false)).or(d.strip_prefix(b"\xfe\xff").map(|b| (b, true))) {
        let units: Vec<u16> = wide.0.chunks_exact(2).map(|p| if wide.1 { u16::from_be_bytes([p[0], p[1]]) } else { u16::from_le_bytes([p[0], p[1]]) }).collect();
        return Ok(String::from_utf16_lossy(&units));
    }
    if let Ok(t) = std::str::from_utf8(d) {
        return Ok(t.to_string());
    }
    let head = format!("{} {}", a.kind, String::from_utf8_lossy(d.get(..d.len().min(2048)).unwrap_or(&[]))).to_ascii_lowercase();
    let named: String = head.find("charset=").map(|p| head[p + 8..].trim_start_matches(['"', '\'', ' ']).chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect()).unwrap_or_default();
    match named.as_str() {
        "" | "windows-1252" | "cp1252" | "iso-8859-1" | "latin1" | "us-ascii" | "ascii" => Ok(crate::engine::decode_windows_1252(d)),
        // a few damaged letters in a page that is otherwise fine
        "utf-8" | "utf8" => Ok(String::from_utf8_lossy(d).into_owned()),
        other => bail!("This page is written in an encoding the app does not know ({other}). Tick \"Read it through the browser\" and load it again."),
    }
}

fn cell(text: String) -> Cell {
    Cell { text, covered: false }
}

fn csv(text: &str, name: &str) -> Result<Grid> {
    let text = text.trim_start_matches('\u{feff}');
    let Some(first) = text.lines().find(|l| !l.trim().is_empty()) else { bail!("The file at this address is empty.") };
    let delim = ['\t', ',', ';', '|'].into_iter().rev().max_by_key(|d| first.matches(*d).count()).unwrap_or(',');
    let mut rows: Vec<Vec<Cell>> = crate::connectors::split_pasted(text, delim).into_iter().map(|r| r.into_iter().map(|c| cell(c.split_whitespace().collect::<Vec<_>>().join(" "))).collect()).collect();
    // blank lines at the top are not the headings
    let blank = rows.iter().take_while(|r| r.iter().all(|c| c.text.is_empty())).count();
    rows.drain(..blank);
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    rows.iter_mut().for_each(|r| r.resize(width, Cell::default()));
    Ok(Grid { name: name.to_string(), rows, heads: 1, ..Default::default() })
}

/// Every list of records in the JSON, the longest first.
fn json_tables(v: &Value) -> Result<Vec<Grid>> {
    fn walk(v: &Value, name: &str, deep: usize, out: &mut Vec<Grid>) -> Result<()> {
        match v {
            Value::Array(a) if a.iter().any(Value::is_object) => {
                let records: Vec<Value> = a.iter().filter(|r| r.is_object()).cloned().collect();
                out.push(grid_of(if name.is_empty() { "Records" } else { name }, &crate::connectors::json_records_to_table(name, &records)?.df));
            }
            Value::Object(m) if deep < 6 => {
                for (k, v) in m {
                    walk(v, &if name.is_empty() { k.clone() } else { format!("{name} {k}") }, deep + 1, out)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(v, "", 0, &mut out)?;
    out.sort_by_key(|g| std::cmp::Reverse(g.rows.len()));
    Ok(out)
}

fn workbook(data: &[u8], ctx: &JobCtx) -> Result<Vec<Grid>> {
    let at = std::env::temp_dir().join(format!("web_{}_{:x}.xlsx", std::process::id(), chrono::Utc::now().timestamp_micros()));
    std::fs::write(&at, data).with_context(|| format!("The downloaded file could not be kept in {}", at.display()))?;
    let read = || -> Result<Vec<Grid>> {
        let sheets = crate::connectors::list_xlsx_sheets(&at).map_err(|_| anyhow::anyhow!("The file at this address is not an Excel workbook (.xlsx)."))?;
        let mut out = Vec::new();
        for s in sheets {
            ctx.check()?;
            // a sheet with only a chart or nothing on it is no table
            if let Ok(t) = crate::connectors::read_xlsx_sheet_ctx(&at, Some(&s.name), ctx) {
                if t.df.width() > 0 {
                    out.push(grid_of(&s.name, &t.df));
                }
            }
        }
        if out.is_empty() {
            bail!("The workbook at this address has no table.");
        }
        Ok(out)
    };
    let done = read();
    let _ = std::fs::remove_file(&at);
    done
}

/// A table that is read already, as words again: every table of this window is treated the same way.
fn grid_of(name: &str, df: &DataFrame) -> Grid {
    let mut rows = vec![df.get_column_names().iter().map(|n| cell(n.to_string())).collect::<Vec<_>>()];
    for i in 0..df.height() {
        rows.push(
            df.get_columns()
                .iter()
                .map(|c| {
                    cell(match c.get(i) {
                        Ok(AnyValue::Null) | Err(_) => String::new(),
                        Ok(AnyValue::String(s)) => s.split_whitespace().collect::<Vec<_>>().join(" "),
                        Ok(AnyValue::StringOwned(s)) => s.to_string(),
                        Ok(AnyValue::Float64(v)) => format!("{v}"),
                        Ok(v) => v.to_string(),
                    })
                })
                .collect(),
        );
    }
    Grid { name: name.to_string(), rows, heads: 1, ..Default::default() }
}

/// A table of the page, ready to be shown and kept.
#[derive(Clone, Debug)]
pub struct Ready {
    pub columns: Vec<Column>,
    pub style: Style,
    pub frame: DataFrame,
    pub notes: Vec<String>,
}

/// Settles the columns of one table. `style`: how its numbers are written, or `None` to see from its cells.
/// `groups`: lines that name the rows under them become a column.
pub fn ready(g: &Grid, heads: usize, groups: bool, style: Option<Style>) -> Result<Ready> {
    let sheet = Sheet::of(g, heads, groups);
    let seen = sheet.style();
    let (columns, mut notes) = sheet.columns(style.unwrap_or(seen));
    if style.is_none() && sheet.either_way() {
        notes.push("Its numbers can be read two ways: 1.234 is taken as a little over one. If the page means one thousand, change \"Numbers on the page\".".into());
    }
    let style = style.unwrap_or(seen);
    let frame = sheet.frame(&columns, style)?;
    Ok(Ready { columns, style, frame, notes })
}

impl Column {
    /// What the column holds, for the window.
    pub fn says(&self) -> &'static str {
        match self.kind {
            Kind::Text => "text",
            Kind::Number(_) => "number",
            Kind::Date(_) => "date",
        }
    }
}
