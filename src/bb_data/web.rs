//! The web pages: lists of issues, the auctions of Treasury bills and bonds, and remittance by month.

use anyhow::{bail, Context, Result};
use chrono::NaiveDate;

use super::grid::{number, plain, Num};
use super::period::{month_end, month_number, Period, Status};
use super::remit_pdf::{fiscal_year, ALL_BANKS, BY_MONTH, MUSD};
use super::tables::{Figure, VALUE};

/// The only site this app reads.
pub const HOST: &str = "www.bb.org.bd";

/// An issue of a report, as its list page names it.
#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub name: String,
    /// The day, or the last day of the month, in its name.
    pub date: NaiveDate,
    pub url: String,
}

/// The issues on a list page, newest first, and how many entries have a name that is not a date.
pub fn issues(html: &str) -> Result<(Vec<Issue>, usize)> {
    let mut out: Vec<Issue> = Vec::new();
    let mut unnamed = 0;
    for row in between(html, "<tr", "</tr>") {
        let Some(url) = attribute(row, "pdf-link").or_else(|| attribute(row, "href")).filter(|u| u.to_lowercase().ends_with(".pdf")) else { continue };
        let name = text(row.split("<a").next().unwrap_or("").split_once('>').map_or("", |(_, t)| t));
        let Some(date) = name_date(&name) else {
            unnamed += 1;
            continue;
        };
        out.push(Issue { name, date, url: full_address(&url)? });
    }
    if out.is_empty() {
        bail!("no issues were found on its list page");
    }
    out.sort_by_key(|i| std::cmp::Reverse(i.date));
    out.dedup_by(|a, b| a.url == b.url);
    Ok((out, unnamed))
}

/// The date in the name of an issue: "27 December 2026", "January 07, 2021", "GB January, 2026", "July-May, 2017" (its last
/// month). It only chooses which issues to fetch; the date of the figures is read from the issue itself.
fn name_date(name: &str) -> Option<NaiveDate> {
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    // "09 ONovember, 2025": a stray letter in front.
    let month = words.iter().rev().find_map(|w| month_number(w).or_else(|| w.get(1..).filter(|r| r.len() > 3).and_then(month_number)))?;
    let numbers: Vec<u32> = words.iter().filter_map(|w| w.parse().ok()).collect();
    let year = *numbers.iter().find(|n| (1990..=2100).contains(*n))? as i32;
    match numbers.iter().find(|n| (1..=31).contains(*n)) {
        Some(day) => NaiveDate::from_ymd_opt(year, month, *day),
        None => month_end(year, month),
    }
}

/// A link on the site as a full address, or a refusal when it leads anywhere else.
pub fn full_address(link: &str) -> Result<String> {
    let link = link.trim().replace("&amp;", "&").replace(' ', "%20");
    let url = match link.strip_prefix('/') {
        Some(path) if !path.starts_with('/') => format!("https://{HOST}/{path}"),
        _ => link,
    };
    let rest = url.strip_prefix(&format!("https://{HOST}/")).or_else(|| url.strip_prefix(&format!("http://{HOST}/")));
    let Some(rest) = rest else { bail!("a link leads away from {HOST} and was not followed") };
    if rest.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '\\')) {
        bail!("a link on the page is not a proper address");
    }
    Ok(format!("https://{HOST}/{rest}"))
}

fn between<'a>(html: &'a str, open: &str, close: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(a) = rest.find(open) {
        let from = &rest[a..];
        let Some(b) = from.find(close) else { break };
        out.push(&from[..b]);
        rest = &from[b + close.len()..];
    }
    out
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let after = tag[tag.find(name)? + name.len()..].trim_start().strip_prefix('=')?.trim_start();
    let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    after[1..].split(quote).next().map(str::to_string)
}

/// The words of a piece of HTML, without its tags.
fn text(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                out.push(' ');
            }
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    let out = out.replace("&nbsp;", " ").replace("&amp;", "&").replace("&#39;", "'");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The rows of a table as text. A cell that spans columns is followed by empty cells.
fn table_rows(table: &str) -> Vec<Vec<String>> {
    between(table, "<tr", "</tr>")
        .into_iter()
        .map(|row| {
            let mut cells = Vec::new();
            let mut rest = row;
            while let Some(a) = rest.find("<td").into_iter().chain(rest.find("<th")).min() {
                let from = &rest[a..];
                let Some(start) = from.find('>') else { break };
                let body = &from[start + 1..];
                let end = body.find("</td>").into_iter().chain(body.find("</th>")).min().unwrap_or(body.len());
                let span: usize = attribute(&from[..start], "colspan").and_then(|s| s.trim().parse().ok()).unwrap_or(1);
                cells.push(text(&body[..end]));
                cells.extend(std::iter::repeat_n(String::new(), span.clamp(1, 20) - 1));
                rest = &body[end..];
            }
            cells
        })
        .collect()
}

/// One auction of a Treasury bill or bond.
#[derive(Debug, Clone, PartialEq)]
pub struct Auction {
    pub issue_date: NaiveDate,
    pub isin: String,
    /// "Treasury bill", "Treasury bond" or the page's own word.
    pub kind: String,
    /// The security as printed ("5yr T.Bond").
    pub security: String,
    /// The time to maturity as printed ("2yr"); empty in older months.
    pub maturity: String,
    /// Years left, for a security sold again.
    pub reissue_years: Option<f64>,
    pub bids_received: Option<f64>,
    pub received_crore: Option<f64>,
    pub received_low: Option<f64>,
    pub received_high: Option<f64>,
    pub bids_accepted: Option<f64>,
    pub accepted_crore: Option<f64>,
    pub sale_crore: Option<f64>,
    pub accepted_low: Option<f64>,
    pub accepted_high: Option<f64>,
    pub average_price: Option<f64>,
    pub cut_off_yield: Option<f64>,
    pub standard_yield: Option<f64>,
    /// Face value taken by Bangladesh Bank, and by the primary dealers, when the bids fell short (older months).
    pub devolved_bb_crore: Option<f64>,
    pub devolved_pd_crore: Option<f64>,
}

const AUCTION_HEADINGS: [&str; 16] = [
    "Issue date", "ISIN", "Remaining Maturity", "Tenor and name", "Bids received", "Bids accepted", "No of bids", "Face value (Cr.Tk.)",
    "Range of yields", "No of bids", "Face value (Cr.Tk.)", "Sale value (Cr.Tk.)", "Range of yields", "Weighted average Price", "Cut off yield",
    "Standard/ Devolvement Yield",
];

impl Auction {
    fn numbers(&mut self) -> [&mut Option<f64>; 15] {
        [
            &mut self.reissue_years, &mut self.bids_received, &mut self.received_crore, &mut self.received_low, &mut self.received_high, &mut self.bids_accepted,
            &mut self.accepted_crore, &mut self.sale_crore, &mut self.accepted_low, &mut self.accepted_high, &mut self.average_price, &mut self.cut_off_yield,
            &mut self.standard_yield, &mut self.devolved_bb_crore, &mut self.devolved_pd_crore,
        ]
    }

    /// The page prints some auctions twice, one of them without its re-issuance note: the two rows become one. Returns whether a
    /// figure differs between them; such a figure is left empty.
    fn join(&mut self, mut other: Auction) -> bool {
        let mut differs = false;
        for (a, b) in self.numbers().into_iter().zip(other.numbers()) {
            match (*a, *b) {
                (Some(x), Some(y)) if x != y => {
                    *a = None;
                    differs = true;
                }
                (None, Some(_)) => *a = *b,
                _ => {}
            }
        }
        differs
    }
}

/// The auctions on the page of one month, and what was left out of them. An empty month gives an empty list. A misprinted figure is
/// left empty and told; the rest of its row is kept.
pub fn auctions(html: &str) -> Result<(Vec<Auction>, Vec<String>)> {
    let table = between(html, "<table", "</table>").into_iter().find(|t| t.contains("ISIN")).context("the table of auctions was not found")?;
    let rows = table_rows(table);
    let heads: Vec<String> = rows.iter().take(2).flatten().filter(|c| !c.is_empty()).cloned().collect();
    if heads.len() != AUCTION_HEADINGS.len() || !heads.iter().zip(AUCTION_HEADINGS).all(|(h, w)| plain(h).starts_with(&plain(w))) {
        bail!("the columns of the table of auctions have changed");
    }
    let mut out: Vec<Auction> = Vec::new();
    let mut left: Vec<String> = Vec::new();
    for r in rows.iter().skip(2).filter(|r| r.iter().any(|c| !c.is_empty())) {
        // "No bid accepted" stands across all the columns of the accepted bids.
        let none_taken = r.get(7).is_some_and(|c| plain(c) == "nobidaccepted");
        let r = if none_taken { r.iter().take(7).cloned().chain(["0", "0", "", "", "", "", ""].map(String::from)).collect() } else { r.clone() };
        let Ok(c) = <&[String; 14]>::try_from(r.as_slice()) else {
            // A single wide cell says that there is no data.
            if r.iter().filter(|c| !c.is_empty()).count() == 1 {
                continue;
            }
            bail!("a row of the table of auctions has {} cells, not 14", r.len());
        };
        if c[0].is_empty() {
            let who = plain(&c[7]);
            let Some(a) = out.last_mut() else { bail!("a devolvement row has no auction above it") };
            let taken = told(amount(&c[8], "devolvement"), &a.isin, &mut left);
            let place = match who.as_str() {
                "devolvementonbangladeshbank" => &mut a.devolved_bb_crore,
                "devolvementonpds" => &mut a.devolved_pd_crore,
                _ => bail!("a row of the table of auctions has no date"),
            };
            match (*place, taken) {
                (Some(x), Some(y)) if x != y => bail!("the auction {} has two devolvements, {x} and {y}", a.isin),
                (None, Some(_)) => *place = taken,
                _ => {}
            }
            continue;
        }
        let issue_date = NaiveDate::parse_from_str(&c[0], "%d/%m/%Y").with_context(|| format!("\"{}\" is not a date", c[0]))?;
        // Once the ISIN itself stood in brackets.
        let id = c[1].trim_start_matches('(');
        let (isin, note) = id.split_once('(').map_or((id, ""), |(a, b)| (a, b));
        let isin = isin.trim().trim_end_matches(')').to_string();
        // An empty one is looked at below, once all rows are read.
        if !isin.chars().all(|c| c.is_ascii_alphanumeric()) {
            bail!("the auction of {} has no proper ISIN", c[0]);
        }
        let reissue_years = match note.split_once(':') {
            Some((_, y)) => told(amount(y.trim_end_matches(|c: char| !c.is_ascii_digit()).trim(), "re-issue"), &isin, &mut left),
            None => None,
        };
        let kind = match plain(&c[3]) {
            s if s.contains("frt") => "Floating rate Treasury bond",
            s if s.contains("bill") => "Treasury bill",
            s if s.contains("bond") => "Treasury bond",
            _ => c[3].as_str(),
        };
        let (received_low, received_high) = told(range(&c[6]), &isin, &mut left);
        let (accepted_low, accepted_high) = told(range(&c[10]), &isin, &mut left);
        let mut get = |k: usize, what: &str| told(amount(&c[k], what), &isin, &mut left);
        let a = Auction {
            issue_date,
            isin: isin.clone(),
            kind: kind.to_string(),
            // "05yr T.Bond" and "5yr T.Bond" are one security
            security: c[3].trim_start_matches('0').to_string(),
            maturity: c[2].clone(),
            reissue_years,
            bids_received: get(4, "bids received"),
            received_crore: get(5, "face value received"),
            received_low,
            received_high,
            bids_accepted: get(7, "bids accepted"),
            accepted_crore: get(8, "face value accepted"),
            sale_crore: get(9, "sale value"),
            accepted_low,
            accepted_high,
            average_price: get(11, "average price"),
            cut_off_yield: get(12, "cut-off yield"),
            standard_yield: get(13, "standard yield"),
            devolved_bb_crore: None,
            devolved_pd_crore: None,
        };
        out.push(a);
    }
    let mut joined: Vec<Auction> = Vec::new();
    for a in out {
        // Once the second printing of an auction had no ISIN: its bids say which auction it is.
        let same = |o: &Auction| o.issue_date == a.issue_date && if a.isin.is_empty() { (&o.security, o.bids_received, o.received_crore) == (&a.security, a.bids_received, a.received_crore) } else { o.isin == a.isin };
        match joined.iter_mut().find(|o| same(o)) {
            Some(o) => {
                if o.join(a) {
                    left.push(format!("{} of {}: it is printed twice with different figures, and those were left out.", o.isin, o.issue_date.format("%d %B %Y")));
                }
            }
            None if a.isin.is_empty() => left.push(format!("an auction of {} ({}) has no ISIN and was left out.", a.issue_date.format("%d %B %Y"), a.security)),
            None => joined.push(a),
        }
    }
    Ok((joined, left))
}

/// A figure, or nothing with the reason added to what was left out.
fn told<T: Default>(r: Result<T>, isin: &str, left: &mut Vec<String>) -> T {
    r.unwrap_or_else(|e| {
        left.push(format!("{isin}: {e}, and was left out."));
        T::default()
    })
}

/// An empty cell or a dash is no figure; anything else that is not a figure is refused.
fn amount(cell: &str, what: &str) -> Result<Option<f64>> {
    match number(cell) {
        Some(Num::Value(v)) => Ok(Some(v)),
        Some(Num::Blank) => Ok(None),
        _ if cell.trim().is_empty() => Ok(None),
        _ => bail!("\"{cell}\" under {what} is not a figure"),
    }
}

/// "8.2489-10.4994", or one yield for both ends.
fn range(cell: &str) -> Result<(Option<f64>, Option<f64>)> {
    // "0.99--1.73" has its dash typed twice.
    let t = cell.trim().replace('\u{2013}', "-").replace("--", "-");
    match t.split_once('-').filter(|(a, _)| !a.trim().is_empty()) {
        Some((a, b)) => match (amount(a.trim(), "the range of yields"), amount(b.trim(), "the range of yields")) {
            (Ok(a), Ok(b)) if a <= b => Ok((a, b)),
            _ => bail!("\"{t}\" is not a range of yields"),
        },
        None => amount(&t, "range of yields").map(|v| (v, v)),
    }
}

/// Remittance by month, in US dollars and taka.
pub fn remittance(html: &str, today: NaiveDate) -> Result<Vec<Figure>> {
    let table = between(html, "<table", "</table>").into_iter().find(|t| t.contains("Year/Month")).context("the table of remittances was not found")?;
    let rows: Vec<Vec<String>> = table_rows(table).into_iter().map(|r| r.into_iter().filter(|c| !c.is_empty()).collect()).filter(|r: &Vec<String>| !r.is_empty()).collect();
    let heads = plain(&rows.iter().take(2).flatten().cloned().collect::<String>());
    if heads != plain("Year/Month Remittances In million US dollar In billion Taka") {
        bail!("the columns of the table of remittances have changed");
    }
    let mut fy = None;
    let mut out = Vec::new();
    for r in rows.iter().skip(2) {
        match r.as_slice() {
            [year] => fy = Some(fiscal_year(year).with_context(|| format!("\"{year}\" is not a fiscal year"))?),
            [month, usd, taka] => {
                let m = month_number(month).with_context(|| format!("\"{month}\" is not a month"))?;
                let period = fy.and_then(|y| Period::month_of_fy(y, m)).with_context(|| format!("the month {month} has no year above it"))?;
                for (value, unit) in [(usd, MUSD), (taka, "billion BDT")] {
                    if let Some(value) = amount(value, "remittances")? {
                        out.push(Figure {
                            table: BY_MONTH.into(), indicator: ALL_BANKS.into(), measure: if unit == MUSD { VALUE.into() } else { "Value in taka".into() },
                            period, value, unit: unit.into(), status: Status::Final, issue: today, decimals: None,
                        });
                    }
                }
            }
            _ => bail!("a row of the table of remittances has {} cells", r.len()),
        }
    }
    if out.is_empty() {
        bail!("the table of remittances is empty");
    }
    Ok(out)
}
