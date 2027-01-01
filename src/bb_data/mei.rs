//! Major Economic Indicators: Monthly Update. The tables this app knows, in the layout used since the August 2026 issue.
//! Each table is read on its own, so one that changed leaves the others readable.

use anyhow::{bail, Result};
use chrono::NaiveDate;

use super::grid::{plain, rows, Row};
use super::period::{heading, Span};
use super::tables::{col, line, read_lines, read_months, Across, Col, Line, LinesTable, MonthsTable, Reading};
use crate::pdf_publications::PdfTextBox;

const CRORE: &str = "BDT crore";
const MUSD: &str = "million US$";

enum Shape {
    Lines { lines: &'static [Line], flows_from: f64, brackets_yearly: bool },
    /// The columns, in each of the ways they have been printed.
    Months { cols: &'static [&'static [Col]], year_over_column: bool },
}

struct Table {
    /// How its title starts, with its number.
    title: &'static str,
    name: &'static str,
    /// Where its columns sit, in each of the ways it has been printed.
    at: &'static [Across],
    shape: Shape,
}

const fn across(label_from: f64, values_from: f64) -> Across {
    Across { label_from, values_from, values_to: 600.0 }
}

const TABLES: &[Table] = &[
    Table { title: "1. Money and Credit Developments", name: "Money and credit", at: &[across(30.0, 160.0)], shape: Shape::Lines { flows_from: 415.0, brackets_yearly: true, lines: &[
        line("Net Foreign Assets", "Net foreign assets", CRORE),
        line("Net Domestic Assets", "Net domestic assets", CRORE),
        line("Domestic Credit", "Domestic credit", CRORE),
        line("Public Sector", "Credit to the public sector", CRORE),
        line("Government (net)", "Net credit to the government", CRORE),
        line("Other Public", "Credit to the other public sector", CRORE),
        line("Private Sector", "Credit to the private sector", CRORE),
        line("Other Items (net)", "Other items (net)", CRORE),
        line("Broad money", "Broad money (M2)", CRORE),
        line("Currency Outside Banks", "Currency outside banks", CRORE),
        line("Deposits", "Deposits", CRORE),
        line("Demand Deposits", "Demand deposits", CRORE),
        line("Time Deposits", "Time deposits", CRORE),
    ] } },
    Table { title: "2. Reserve Money Developments", name: "Reserve money", at: &[across(30.0, 172.0)], shape: Shape::Lines { flows_from: 408.0, brackets_yearly: true, lines: &[
        line("Net Foreign Assets of", "Net foreign assets of Bangladesh Bank", CRORE),
        line("Net Domestic Assets of", "Net domestic assets of Bangladesh Bank", CRORE),
        line("Claims on Govt", "Claims on the government (net)", CRORE),
        line("Claims on Other public", "Claims on the other public sector", CRORE),
        line("Claims on DMBs", "Claims on banks (DMBs)", CRORE),
        line("Other Items (net)", "Other items (net), Bangladesh Bank", CRORE),
        line("Reserve Money", "Reserve money", CRORE),
        line("Currency in Circulation", "Currency in circulation", CRORE),
        line("Currency Outside Banks", "Currency outside banks", CRORE),
        line("Cash in Tills", "Cash in tills", CRORE),
        line("Deposits Held with BB", "Banks' deposits with Bangladesh Bank", CRORE),
        line("Money Multiplier", "Money multiplier", "Times"),
    ] } },
    Table { title: "3.2. Liquidity Indicators of the Scheduled Banks", name: "Liquidity ratios", at: &[across(30.0, 200.0)], shape: Shape::Months { year_over_column: false, cols: &[&[
        col("Advance/investment-deposit ratio (ADR/IDR)", "%", "ADR/IDR"),
        col("Liquidity coverage ratio (LCR)", "%", "LCR"),
        col("Net stable funding ratio (NSFR)", "%", "NSFR"),
    ]] } },
    Table { title: "4.1. Monthly Weighted Average Yields/Rates", name: "Yields and policy rates", at: &[across(30.0, 86.0)], shape: Shape::Months { year_over_column: false, cols: &[
        &[
            col("Treasury bill, 14-day", "%", "14-Day"),
            col("Treasury bill, 91-day", "%", "91-Day"),
            col("Treasury bill, 182-day", "%", "182-Day"),
            col("Treasury bill, 364-day", "%", "364-Day"),
            col("Treasury bond (BGTB), 2-year", "%", "2-Year"),
            col("Treasury bond (BGTB), 5-year", "%", "5-Year"),
            col("Treasury bond (BGTB), 10-year", "%", "10-Year"),
            col("Treasury bond (BGTB), 15-year", "%", "15-Year"),
            col("Treasury bond (BGTB), 20-year", "%", "20-Year"),
            col("Floating rate treasury bond (FRTB), 3-year", "%", "FRTB|3-Year"),
            col("Policy rate (repo)", "%", "Policy"),
            col("Standing lending facility rate (SLF)", "%", "SLF"),
            col("Standing deposit facility rate (SDF)", "%", "SDF"),
            col("Call money rate", "%", "Call"),
        ],
        &[
            col("Treasury bill, 14-day", "%", "14-Day"),
            col("Treasury bill, 91-day", "%", "91-Day"),
            col("Treasury bill, 182-day", "%", "182-Day"),
            col("Treasury bill, 364-day", "%", "364-Day"),
            col("Treasury bond (BGTB), 2-year", "%", "2-Year"),
            col("Treasury bond (BGTB), 5-year", "%", "5-Year"),
            col("Treasury bond (BGTB), 10-year", "%", "10-Year"),
            col("Treasury bond (BGTB), 15-year", "%", "15-Year"),
            col("Treasury bond (BGTB), 20-year", "%", "20-Year"),
            col("Floating rate treasury bond (FRTB), 3-year", "%", "FRTB|3-Year"),
            col("Bangladesh Bank bill, 90-day", "%", "BB Bills|90-Day"),
            col("Policy rate (repo)", "%", "Policy"),
            col("Standing lending facility rate (SLF)", "%", "SLF"),
            col("Standing deposit facility rate (SDF)", "%", "SDF"),
            col("Call money rate", "%", "Call"),
        ],
        &[
            col("Treasury bill, 91-day", "%", "91-Day"),
            col("Treasury bill, 182-day", "%", "182-Day"),
            col("Treasury bill, 364-day", "%", "364-Day"),
            col("Treasury bond (BGTB), 2-year", "%", "2-Year"),
            col("Treasury bond (BGTB), 5-year", "%", "5-Year"),
            col("Treasury bond (BGTB), 10-year", "%", "10-Year"),
            col("Treasury bond (BGTB), 15-year", "%", "15-Year"),
            col("Treasury bond (BGTB), 20-year", "%", "20-Year"),
            col("Floating rate treasury bond (FRTB), 3-year", "%", "FRTB|3-Year"),
            col("Policy rate (repo)", "%", "Policy"),
            col("Standing lending facility rate (SLF)", "%", "SLF"),
            col("Standing deposit facility rate (SDF)", "%", "SDF"),
            col("Call money rate", "%", "Call"),
        ],
    ] } },
    Table { title: "4.2. Interest Rate Spread", name: "Interest rate spread", at: &[across(30.0, 100.0)], shape: Shape::Months { year_over_column: false, cols: &[&[
        col("All banks, deposit rate", "%", "Deposits"),
        col("All banks, advance rate", "%", "Advances"),
        col("All banks, spread", "%", "Spread"),
        col("All banks, advance rate excluding credit card", "%", "Excluding Credit|Advances"),
        col("All banks, spread excluding credit card", "%", "Spread"),
        col("All banks, advance rate excluding consumer finance and credit card", "%", "Excluding Consumer|Advances"),
        col("All banks, spread excluding consumer finance and credit card", "%", "Spread"),
        col("NBFCs, deposit rate", "%", "Deposits"),
        col("NBFCs, advance rate", "%", "Advances"),
        col("NBFCs, spread", "%", "Spread"),
    ]] } },
    Table { title: "5. Capital Market Developments", name: "Capital market (DSE)", at: &[across(28.0, 112.0)], shape: Shape::Months { year_over_column: false, cols: &[&[
        col("DSE listed securities", "Number", "No. of Listed"),
        col("DSE issued capital and debentures", CRORE, "Issued"),
        col("DSE market capitalisation", CRORE, "Market Capitalisation"),
        col("DSE traded value", CRORE, "Traded"),
        col("DSE broad index (DSEX)", "Index", "DSEX"),
        col("DSE market capitalisation to GDP", "%", "as % GDP"),
    ], &[
        col("DSE listed securities", "Number", "Enlisted issues"),
        col("DSE issued capital and debentures", CRORE, "Issued"),
        col("DSE market capitalisation", CRORE, "Market|capitalisation"),
        col("DSE traded value", CRORE, "traded"),
        col("DSE broad index (DSEX)", "Index", "DSEX"),
        col("DSE market capitalisation to GDP", "%", "as % GDP"),
    ]] } },
    Table { title: "6.3. Government Deficit Financing", name: "Government deficit financing", at: &[across(28.0, 120.0), across(28.0, 104.0)], shape: Shape::Months { year_over_column: false, cols: &[&[
        col("Net borrowing from the banking system", CRORE, "Banking System"),
        col("Net non-bank borrowing", CRORE, "Net Non-bank"),
        col("Total net domestic financing", CRORE, "Domestic|Financing"),
        col("Net foreign financing", CRORE, "Net Foreign"),
        col("Total net financing", CRORE, "Total Net|Financing"),
        col("Total net financing to GDP", "%", "Financing as"),
        col("Outstanding domestic debt", CRORE, "Outstanding"),
        col("Outstanding domestic debt to GDP", "%", "Outstanding|as %"),
    ]] } },
    Table { title: "7.1. Consumer Price Index", name: "Consumer prices", at: &[across(30.0, 86.0)], shape: Shape::Months { year_over_column: false, cols: &[&[
        col("CPI general, twelve-month average", "Index, FY22 = 100", "General|Index"),
        col("Inflation general, twelve-month average", "%", "General|Inflation"),
        col("CPI food, twelve-month average", "Index, FY22 = 100", "Food|Index"),
        col("Inflation food, twelve-month average", "%", "Food|Inflation"),
        col("CPI non-food, twelve-month average", "Index, FY22 = 100", "Non-food|Index"),
        col("Inflation non-food, twelve-month average", "%", "Non-food|Inflation"),
        col("CPI general, point to point", "Index, FY22 = 100", "General|Index"),
        col("Inflation general, point to point", "%", "General|Inflation"),
        col("CPI food, point to point", "Index, FY22 = 100", "Food|Index"),
        col("Inflation food, point to point", "%", "Food|Inflation"),
        col("CPI non-food, point to point", "Index, FY22 = 100", "Non-food|Index"),
        col("Inflation non-food, point to point", "%", "Non-food|Inflation"),
    ]] } },
    Table { title: "7.2. Wage Rate Index", name: "Wage rates", at: &[across(30.0, 105.0)], shape: Shape::Months { year_over_column: false, cols: &[&[
        col("Wage rate index, general", "Index, FY22 = 100", "General|Index"),
        col("Wage growth, general", "%", "General|Growth"),
        col("Wage rate index, agriculture", "Index, FY22 = 100", "Agriculture|Index"),
        col("Wage growth, agriculture", "%", "Agriculture|Growth"),
        col("Wage rate index, industry", "Index, FY22 = 100", "Industry|Index"),
        col("Wage growth, industry", "%", "Industry|Growth"),
        col("Wage rate index, service", "Index, FY22 = 100", "Service|Index"),
        col("Wage growth, service", "%", "Service|Growth"),
    ]] } },
    Table { title: "12.1. Month-wise Exports|12.1. Monthly Exports", name: "Exports", at: &[across(90.0, 210.0)], shape: Shape::Months { year_over_column: true, cols: &[
        &[col("Exports", MUSD, "FY"), col("Exports", MUSD, "FY")],
        &[col("Exports", MUSD, "FY"), col("Exports", MUSD, "FY"), col("Exports", MUSD, "FY")],
    ] } },
    Table { title: "13.1. Custom-based Import", name: "Imports and import L/Cs", at: &[across(30.0, 130.0)], shape: Shape::Months { year_over_column: true, cols: &[&[
        col("Imports, customs-based (C&F)", MUSD, "Custom Based Import"),
        col("Imports, customs-based (C&F)", MUSD, "Custom Based Import"),
        col("Import L/Cs, opening", MUSD, "Opening"),
        col("Import L/Cs, settlement", MUSD, "Settlement"),
    ]] } },
    Table { title: "14.1. Inward Workers", name: "Workers' remittances", at: &[across(90.0, 170.0), across(90.0, 130.0)], shape: Shape::Months { year_over_column: true, cols: &[&[
        col("Workers' remittances", MUSD, "FY"),
        col("Workers' remittances", MUSD, "FY"),
        col("Workers' remittances", MUSD, "FY"),
    ]] } },
    Table { title: "15.1. Gross Foreign Exchange Reserves of Bangladesh Bank", name: "Foreign exchange reserves", at: &[across(140.0, 212.0)], shape: Shape::Months { year_over_column: true, cols: &[&[
        col("Gross foreign exchange reserves", MUSD, "FY"),
        col("Gross foreign exchange reserves (BPM6)", MUSD, "BPM6"),
        col("Gross foreign exchange reserves", MUSD, "FY"),
        col("Gross foreign exchange reserves (BPM6)", MUSD, "BPM6"),
    ]] } },
    Table { title: "16. Exchange Rate", name: "Exchange rates", at: &[across(30.0, 104.0)], shape: Shape::Months { year_over_column: true, cols: &[&[
        col("US dollar, month average", "BDT per US$", "Month Avg"),
        col("US dollar, month end", "BDT per US$", "Month End"),
        col("US dollar, month average", "BDT per US$", "Month Avg"),
        col("US dollar, month end", "BDT per US$", "Month End"),
        col("Indian rupee per US dollar, month end", "INR per US$", "Rupee/USD|Month End"),
        col("Indian rupee per US dollar, month end", "INR per US$", "Rupee/USD|Month End"),
    ]] } },
    Table { title: "17. Balance of Payments", name: "Balance of payments", at: &[across(30.0, 240.0)], shape: Shape::Lines { flows_from: f64::MAX, brackets_yearly: false, lines: &[
        line("Trade balance", "Trade balance", MUSD),
        line("Exports f.o.b", "Exports f.o.b. (including EPZ)", MUSD),
        line("Imports f.o.b", "Imports f.o.b. (including EPZ)", MUSD),
        line("Services", "Services", MUSD),
        line("Credit", "Services, credit", MUSD),
        line("Debit", "Services, debit", MUSD),
        line("Primary income", "Primary income", MUSD),
        line("Credit", "Primary income, credit", MUSD),
        line("Debit", "Primary income, debit", MUSD),
        line("Of which:Official interest", "Official interest payment", MUSD),
        line("Secondary income", "Secondary income", MUSD),
        line("Official transfers", "Official transfers", MUSD),
        line("Private transfers", "Private transfers", MUSD),
        line("of which : Workers", "Workers' remittances inflows", MUSD),
        line("Current account balance", "Current account balance", MUSD),
        line("Capital account", "Capital account", MUSD),
        line("Capital transfers", "Capital transfers", MUSD),
        line("Financial account", "Financial account", MUSD),
        line("Foreign direct investment", "Foreign direct investment (net)", MUSD),
        line("Portfolio investment", "Portfolio investment (net)", MUSD),
        line("Other investment", "Other investment (net)", MUSD),
        line("Medium and long-term", "Medium and long-term loans", MUSD),
        line("MLT amortization", "Medium and long-term loans, amortization", MUSD),
        line("Other long-term loans", "Other long-term loans (net)", MUSD),
        line("Other short-term loans", "Other short-term loans (net)", MUSD),
        line("Trade credit", "Trade credit (net)", MUSD),
        line("DMBs & NBDCs", "DMBs and NBDCs (net)", MUSD),
        line("Assets", "DMBs and NBDCs, assets", MUSD),
        line("Liabilities", "DMBs and NBDCs, liabilities", MUSD),
        line("Errors and omissions", "Errors and omissions", MUSD),
        line("Overall balance", "Overall balance", MUSD),
        line("Reserve assets", "Reserve assets", MUSD),
        line("Bangladesh Bank", "Bangladesh Bank (net)", MUSD),
        line("Assets", "Bangladesh Bank, assets", MUSD),
        line("Liabilities", "Bangladesh Bank, liabilities", MUSD),
        line("Gross official reserves (as per BPM6)", "Gross official reserves (BPM6)", MUSD),
        line("Gross official reserves", "Gross official reserves", MUSD),
        line("In months of imports of goods and services", "Reserves in months of imports of goods and services", "Months"),
        line("In months of imports of goods", "Reserves in months of imports of goods", "Months"),
    ] } },
];

/// The lines of a table in the order the report prints them; empty for a table that is not read line by line.
pub fn printed_order(table: &str) -> Vec<String> {
    TABLES.iter().filter(|t| t.name == table).find_map(|t| match &t.shape {
        Shape::Lines { lines, .. } => Some(lines.iter().map(|l| l.name.to_string()).collect()),
        _ => None,
    }).unwrap_or_default()
}

/// The month on the cover, as its last day.
pub fn issue_date(boxes: &[PdfTextBox]) -> Option<NaiveDate> {
    let mut pages: Vec<usize> = boxes.iter().map(|b| b.page).filter(|p| *p <= 4).collect();
    pages.sort_unstable();
    pages.dedup();
    pages.iter().find_map(|p| {
        // "Volume: 11/2026" and "November 2026" stand on one line.
        let all = rows(boxes, *p, f64::MAX, f64::MIN, 3.0);
        all.iter().flat_map(|r| &r.cells).find_map(|c| heading(&c.text).filter(|h| h.period.span == Span::Month).map(|h| h.period.end))
    })
}

pub fn read(boxes: &[PdfTextBox]) -> Result<Reading> {
    let Some(issue) = issue_date(boxes) else {
        bail!("This is not a Major Economic Indicators report, or the month on its cover was not found.")
    };
    let mut out = Reading::default();
    for t in TABLES {
        let Some(rows) = table_rows(boxes, t.title) else {
            out.problems.push(format!("{}: not found in this issue.", t.name));
            continue;
        };
        match read_table(t, &rows, issue) {
            Ok(r) => {
                out.figures.extend(r.figures);
                out.problems.extend(r.problems);
            }
            Err(e) => out.problems.push(format!("{}: {e}.", t.name)),
        }
    }
    for t in super::mei_more::MORE {
        let Some(rows) = nth_table(boxes, t.title, t.nth) else {
            out.problems.push(format!("{}: not found in this issue.", t.name));
            continue;
        };
        match (t.read)(t.name, &rows, issue) {
            Ok(r) => {
                out.figures.extend(r.figures);
                out.problems.extend(r.problems);
            }
            Err(e) => out.problems.push(format!("{}: {e}.", t.name)),
        }
    }
    // Issues up to July 2026 have an older layout: one line names what could not be read, not one for each table.
    if NaiveDate::from_ymd_opt(2026, 8, 1).is_some_and(|d| issue < d) && !out.problems.is_empty() {
        let mut names: Vec<&str> = Vec::new();
        for n in out.problems.iter().filter_map(|p| p.split(": ").next()) {
            if !names.contains(&n) {
                names.push(n);
            }
        }
        out.problems = vec![format!("older layout, so these tables were read only in part or not at all: {}.", names.join(", "))];
    }
    if out.figures.is_empty() {
        bail!("The layout of this issue is different and nothing could be read.");
    }
    Ok(out)
}

/// Reads a table in the first of its known layouts that fits. None fits: the first one's reason is told.
fn read_table(t: &Table, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    let mut first = None;
    for at in t.at {
        let tries: Vec<Result<Reading>> = match &t.shape {
            Shape::Lines { lines, flows_from, brackets_yearly } => vec![read_lines(
                &LinesTable { table: t.name, lines, at: *at, reach: 30.0, shared_dates: false, issue, brackets_yearly: *brackets_yearly, flows_from: *flows_from },
                rows,
            )],
            Shape::Months { cols, year_over_column } => {
                cols.iter().map(|c| read_months(&MonthsTable { table: t.name, cols: c, at: *at, issue, year_over_column: *year_over_column }, rows)).collect()
            }
        };
        for r in tries {
            match r {
                Ok(r) => return Ok(r),
                Err(e) => first = first.or(Some(e)),
            }
        }
    }
    Err(first.unwrap_or_else(|| anyhow::anyhow!("no layout is known for it")))
}

/// The rows of a table: from under its title to its "Source" line. The contents page names the same titles, so it is passed over.
fn table_rows(boxes: &[PdfTextBox], titles: &str) -> Option<Vec<Row>> {
    nth_table(boxes, titles, 0)
}

/// What the same tables were called up to the issue of July 2026.
const OLD_TITLES: &[(&str, &str)] = &[
    ("3.1.", "A. Bank group-wise liquid assets"),
    ("3.2.", "B. Liquidity indicators of the scheduled banks"),
    ("4.1.", "A. Monthly weighted average yields on bills"),
    ("4.2.", "B. Interest rate spread of banks"),
    ("4.3.", "C. Sector-wise breakdown of interest rate spread"),
    ("6. Public", "A. Government tax revenue collections"),
    ("6.2.", "B. Sale and repayments of national savings certificate"),
    ("6.3.", "C. Government deficit financing"),
    ("7.1.", "Consumer price index (CPI) and rate of inflation"),
    ("7.1.", "A. Consumer price index (CPI) and rate of inflation"),
    ("7.2.", "B. Wage Rate Index (WRI)"),
    ("7.2.", "A. Wage Rate Index (WRI)"),
    ("8.1.", "A. Industrial production of manufacturing industry"),
    ("10.1.", "A. Agricultural credit"),
    ("11.1.", "A. Industrial term loans"),
    ("11.2.", "B. Disbursement, recovery and outstanding situation of CMSME"),
    ("12.1.", "A. Monthly Exports"),
    ("12.1.", "12. a. Monthly exports"),
    ("13.1.", "A. Custom-based import"),
    ("13.2.", "B. Category-wise breakdown of custom-based import"),
    ("13.3.", "C. Item-wise fresh opening"),
    ("14.1.", "Monthly workers' remittances"),
    ("14.1.", "A. Monthly workers' remittances"),
    ("14.2.", "B. Remittance inflow from top ten"),
    ("15.1.", "A. Gross foreign exchange reserves of Bangladesh Bank"),
];

/// The same, for a title that stands over each page of a long table.
fn nth_table(boxes: &[PdfTextBox], titles: &str, nth: usize) -> Option<Vec<Row>> {
    let last = boxes.iter().map(|b| b.page).max()?;
    let old = OLD_TITLES.iter().filter(|(new, _)| titles.starts_with(new)).map(|(_, old)| *old);
    let wants: Vec<String> = titles.split('|').chain(old).map(plain).collect();
    (4..=last).filter_map(|p| {
        let mut all = rows(boxes, p, f64::MAX, f64::MIN, 4.0);
        // "(Crore Taka)" at the right edge is no part of the heading under it.
        for r in &mut all {
            r.cells.retain(|c| !(["croretaka", "bdtincrore", "usdinmillion", "percent"].contains(&plain(&c.text).as_str()) || (c.text.trim_start().starts_with('(') && plain(&c.text) == "millionusd")));
        }
        let at = all.iter().position(|r| {
            // "12.2." and its name may be two pieces.
            let text: String = r.cells.iter().map(|c| plain(&c.text)).collect();
            wants.iter().any(|w| text.starts_with(w))
        })?;
        let body: Vec<Row> = all.into_iter().skip(at + 1).take_while(|r| !r.cells.iter().any(|c| c.text.starts_with("Source"))).collect();
        (!body.is_empty()).then_some(body)
    }).nth(nth)
}
