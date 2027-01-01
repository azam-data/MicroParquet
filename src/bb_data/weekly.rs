//! Weekly Selected Economic Indicators (Chief Economist's Unit): all 19 items of the two-page PDF.

use anyhow::{bail, Result};
use chrono::NaiveDate;

use super::grid::{find_line, rows, Row};
use super::period::{heading, Span};
use super::tables::{line, optional, read_lines, skipped, yearly, Across, Line, LinesTable, Reading};
use crate::pdf_publications::PdfTextBox;

const USD: &str = "billion US$";
const CRORE: &str = "BDT crore";

/// An item of the report: the words its first line starts with, and its lines in order.
struct Item {
    name: &'static str,
    starts: &'static str,
    lines: &'static [Line],
    /// Two columns stand under one date, so a heading may be further from its column.
    shared: bool,
}

const ITEMS: &[Item] = &[
    Item { name: "Reserves, exchange rate and call money", starts: "", shared: true, lines: &[
        line("Foreign Exchange Reserve", "Foreign exchange reserve", USD),
        line("Interbank Taka-USD", "Interbank exchange rate, average", "BDT per US$"),
        line("Weighted Average Overnight Call Money|Weighted Average Rate", "Overnight call money rate, weighted average", "%"),
    ] },
    Item { name: "Share price indices", starts: "Broad/Overall Share Price Index", shared: false, lines: &[
        line("a) DSE Broad Index|Dhaka Stock Exchange (DSE)", "DSE broad index (DSEX)", "Index"),
        line("b) CSE All Share|Chittagong Stock Exchange", "CSE all share price index (CASPI)", "Index"),
    ] },
    Item { name: "Wage earners' remittances", starts: "a) Wage Earners", shared: false, lines: &[
        line("a) Wage Earners", "Wage earners' remittances", USD),
        yearly("b) Annual Percentage", "Wage earners' remittances"),
    ] },
    Item { name: "Imports", starts: "a) Import", shared: false, lines: &[
        line("a) Import (C&F)", "Imports (C&F)", USD),
        yearly("Annual Percentage", "Imports (C&F)"),
        line("b) Import(f.o.b)", "Imports (f.o.b.)", USD),
        yearly("Annual Percentage", "Imports (f.o.b.)"),
    ] },
    Item { name: "Exports", starts: "a) Export", shared: false, lines: &[
        line("a) Export (f.o.b)", "Exports (f.o.b.)", USD),
        yearly("b) Annual Percentage", "Exports (f.o.b.)"),
    ] },
    Item { name: "Current account balance", starts: "Current Account Balance", shared: false, lines: &[
        line("Current Account Balance (in million US$)", "Current account balance", "million US$"),
    ] },
    Item { name: "Tax revenue (NBR)", starts: "a) Tax Revenue", shared: false, lines: &[
        line("a) Tax Revenue (NBR)", "Tax revenue (NBR)", CRORE),
        yearly("b) Annual Percentage", "Tax revenue (NBR)"),
    ] },
    Item { name: "National savings certificates", starts: "Investment in National Savings", shared: false, lines: &[
        line("a) Net Sale", "National savings certificates, net sale", CRORE),
        line("b) Total Outstanding", "National savings certificates, outstanding", CRORE),
    ] },
    Item { name: "Money and credit", starts: "a) Reserve Money", shared: false, lines: &[
        line("a) Reserve Money", "Reserve money", CRORE),
        line("b) Broad Money", "Broad money (M2)", CRORE),
        line("Total Domestic Credit", "Total domestic credit", CRORE),
        line("a) Net Credit to the Govt", "Net credit to the government", CRORE),
        line("b) Credit to the Other Public", "Credit to the other public sector", CRORE),
        line("c) Credit to the Private", "Credit to the private sector", CRORE),
    ] },
    Item { name: "L/C opening and settlement", starts: "L/C Opening and Settlement", shared: true, lines: &[
        line("a) Consumer Goods", "L/C, consumer goods", USD),
        line("b) Capital Machinery", "L/C, capital machinery", USD),
        line("c) Intermediate Goods", "L/C, intermediate goods", USD),
        line("d) Petroleum", "L/C, petroleum", USD),
        line("e) Industrial Raw", "L/C, industrial raw materials", USD),
        optional("f) Machinery for Misc", "L/C, machinery for miscellaneous industries", USD),
        line("g) Others", "L/C, others", USD),
        optional("i) Commercial Sector", "L/C, others: commercial sector", USD),
        optional("ii) Industrial Sector", "L/C, others: industrial sector", USD),
        line("Total", "L/C, total", USD),
        skipped("Back to Back"),
    ] },
    Item { name: "Inflation", starts: "Inflation Rate for National", shared: false, lines: &[
        line("a) Twelve Month", "Inflation, twelve-month average", "%"),
        line("b) Point to Point", "Inflation, point to point", "%"),
        line("a) Twelve Month", "Inflation, twelve-month average", "%"),
        line("b) Point to Point", "Inflation, point to point", "%"),
    ] },
    Item { name: "Classified loans", starts: "Classified Loan", shared: false, lines: &[
        line("a) % of Classified Loan", "Classified loans to total outstanding", "%"),
        line("b) % of Net Classified", "Net classified loans to net outstanding", "%"),
    ] },
    Item { name: "Agricultural and rural credit", starts: "Agricultural and Non-farm", shared: false, lines: &[
        line("a) Disbursement", "Agricultural credit, disbursement", CRORE),
        yearly("Annual Percentage", "Agricultural credit, disbursement"),
        line("b) Recovery", "Agricultural credit, recovery", CRORE),
        yearly("Annual Percentage", "Agricultural credit, recovery"),
        line("c) Outstanding", "Agricultural credit, outstanding", CRORE),
        yearly("Annual Percentage", "Agricultural credit, outstanding"),
    ] },
    Item { name: "SME loans", starts: "SME Loan", shared: false, lines: &[
        line("a) Disbursement", "SME loans, disbursement", CRORE),
        yearly("Annual Percentage", "SME loans, disbursement"),
        line("b) Outstanding", "SME loans, outstanding", CRORE),
        yearly("Annual Percentage", "SME loans, outstanding"),
    ] },
    Item { name: "Industrial term loans", starts: "Industrial Term Loan", shared: false, lines: &[
        line("a) Disbursement", "Industrial term loans, disbursement", CRORE),
        yearly("Annual Percentage", "Industrial term loans, disbursement"),
        line("b) Recovery", "Industrial term loans, recovery", CRORE),
        yearly("Annual Percentage", "Industrial term loans, recovery"),
        line("c) Outstanding", "Industrial term loans, outstanding", CRORE),
        yearly("Annual Percentage", "Industrial term loans, outstanding"),
    ] },
    Item { name: "GDP growth", starts: "GDP Growth Rate", shared: false, lines: &[
        line("GDP Growth Rate", "GDP growth rate (base 2015-16)", "%"),
    ] },
];

/// Where the columns sit on a page whose printed date ends at 679 points. Pages of other sizes are brought to this one first.
const AT: Across = Across { label_from: 24.0, values_from: 180.0, values_to: 672.0 };
const DATE_ENDS_AT: f64 = 679.0;
const TITLE: &str = "Weekly Selected Economic Indicators";

/// The date printed at the top right of the first page, and where it ends.
fn printed_date(boxes: &[PdfTextBox]) -> Option<(NaiveDate, f64)> {
    let (_, top) = find_line(boxes, TITLE, 1, 4.0)?;
    let wide = boxes.iter().filter(|b| b.page == 1).map(|b| b.x + b.w).fold(0.0, f64::max);
    rows(boxes, 1, top, top - 0.07 * wide, 3.0).iter().flat_map(|r| &r.cells).find_map(|c| heading(&c.text).filter(|h| h.period.span == Span::Day && c.x0 > 0.7 * wide).map(|h| (h.period.end, c.x1)))
}

pub fn read(boxes: &[PdfTextBox]) -> Result<Reading> {
    let Some((issue, date_ends)) = printed_date(boxes) else {
        bail!("This is not a Weekly Selected Economic Indicators report, or its date was not found.")
    };
    let k = DATE_ENDS_AT / date_ends;
    let boxes: Vec<PdfTextBox> = boxes
        .iter()
        .map(|b| PdfTextBox { x: b.x * k, y: b.y * k, w: b.w * k, ..b.clone() })
        // The item numbers stand between two lines and would pull them together.
        .filter(|b| b.x > 44.0 || !is_serial(&b.text))
        .collect();
    let boxes = boxes.as_slice();
    let at = AT;
    let mut all: Vec<Row> = Vec::new();
    for page in 1..=2 {
        let top = find_line(boxes, TITLE, page, 4.0).filter(|(p, _)| *p == page).map(|(_, y)| y);
        let Some(top) = top else { bail!("Page {page} of the weekly report is missing.") };
        for mut r in rows(boxes, page, top - 30.0, 20.0, 4.0) {
            // Words left behind a white cell: not seen on the page, but in its text.
            r.cells.retain(|c| !c.text.starts_with("Total L/C during") && c.text != ")");
            let first = r.cells.first().map_or("", |c| c.text.as_str());
            if first.starts_with("Note") {
                break;
            }
            // The printed date itself is not a heading.
            if r.cells.len() == 1 && r.cells[0].x0 > 580.0 && heading(first).is_some() {
                continue;
            }
            all.push(r);
        }
    }
    let mut out = Reading::default();
    // Each item runs from its headings to the line before the next item's headings, so one changed item leaves the rest readable.
    let starts: Vec<Option<usize>> = ITEMS.iter().map(|it| item_start(&all, it, at)).collect();
    for (k, it) in ITEMS.iter().enumerate() {
        let Some(from) = starts[k] else {
            out.problems.push(format!("{}: not found in this issue.", it.name));
            continue;
        };
        let to = starts[k + 1..].iter().flatten().next().copied().unwrap_or(all.len());
        let t = LinesTable { table: it.name, lines: it.lines, at, reach: if it.shared { 60.0 } else { 36.0 }, shared_dates: it.shared, issue, brackets_yearly: false, flows_from: f64::MAX };
        match read_lines(&t, &all[from..to.max(from)]) {
            Ok(r) => {
                out.figures.extend(r.figures);
                out.problems.extend(r.problems);
            }
            Err(e) => out.problems.push(format!("{}: {e}.", it.name)),
        }
    }
    if out.figures.is_empty() {
        bail!("The layout of this issue is different and nothing could be read.");
    }
    Ok(out)
}

fn is_serial(text: &str) -> bool {
    let t = text.trim().trim_end_matches('.');
    (1..=2).contains(&t.len()) && t.chars().all(|c| c.is_ascii_digit())
}

/// The first row of an item: its named line, moved up over the headings that stand above it.
fn item_start(all: &[Row], it: &Item, across: Across) -> Option<usize> {
    if it.starts.is_empty() {
        return Some(0);
    }
    let want = super::grid::plain(it.starts);
    let at = all.iter().position(|r| {
        let label: String = r.cells.iter().filter(|c| c.x0 >= across.label_from && c.x0 < across.values_from).map(|c| super::grid::plain(&c.text)).collect();
        let label = label.trim_start_matches(|c: char| c.is_ascii_digit());
        label.starts_with(&want)
    })?;
    let mut i = at;
    while i > 0 {
        let r = &all[i - 1];
        let right: Vec<_> = r.cells.iter().filter(|c| c.x0 >= across.values_from).collect();
        let has_figures = right.iter().any(|c| super::grid::number(&c.text).is_some() || c.text.contains("(BPM6)") || c.text.starts_with("#V"));
        let has_label = r.cells.iter().any(|c| c.x0 >= across.label_from && c.x0 < across.values_from && c.text.chars().filter(|c| c.is_alphabetic()).count() > 2);
        if has_figures || (has_label && !right.is_empty() && right.iter().all(|c| heading(&c.text).is_some())) {
            break;
        }
        i -= 1;
    }
    Some(i)
}
