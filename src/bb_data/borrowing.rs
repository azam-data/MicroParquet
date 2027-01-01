//! Government Domestic Borrowing (Research Department): Table 1, outstanding and flow of net borrowing by source. The annexes are
//! in `borrowing_annexes`.

use anyhow::{bail, Context, Result};
use chrono::{Datelike, NaiveDate};

use super::grid::{find_line, number, plain, rows, Cell, Num};
use super::period::{heading, month_end, Period, Span, Status};
use super::tables::{Figure, Reading, VALUE};
use crate::pdf_publications::PdfTextBox;

const TABLE: &str = "Net government domestic borrowing";
const CRORE: &str = "BDT crore";
/// The sources, in the order of the rows.
const SOURCES: [(&str, &str); 3] = [("Banks", "Banks"), ("Non-banking sources", "Non-bank sources"), ("Total", "Total")];
/// Where the six columns of figures end, in points.
const ENDS: [f64; 6] = [225.0, 282.0, 342.0, 400.0, 458.0, 516.0];

/// The month on the cover, as its last day.
pub fn issue_date(boxes: &[PdfTextBox]) -> Option<NaiveDate> {
    find_line(boxes, "Government Domestic Borrowing", 1, 3.0).filter(|(p, _)| *p == 1)?;
    boxes.iter().filter(|b| b.page == 1).find_map(|b| heading(&b.text).filter(|h| h.period.span == Span::Month).map(|h| h.period.end))
}

pub fn read(boxes: &[PdfTextBox]) -> Result<Reading> {
    let Some(issue) = issue_date(boxes) else {
        bail!("This is not a Government Domestic Borrowing report, or the month on its cover was not found.")
    };
    let mut out = super::borrowing_annexes::read(boxes, issue);
    match table_1(boxes, issue) {
        Ok(f) => out.figures.extend(f),
        Err(e) => out.problems.push(format!("Table 1: {e}.")),
    }
    if out.figures.is_empty() {
        bail!("The layout of this issue is different and nothing could be read. {}", out.problems.join(" "));
    }
    Ok(out)
}

fn table_1(boxes: &[PdfTextBox], issue: NaiveDate) -> Result<Vec<Figure>> {
    let (page, top) = find_line(boxes, "Table 1: Source-wise Outstanding and Flow of Net Government", 1, 3.0).context("it was not found")?;
    let all = rows(boxes, page, top - 1.0, 0.0, 2.0);
    let cells: Vec<Cell> = all.into_iter().take_while(|r| !r.cells.iter().any(|c| c.text.starts_with("Notes"))).flat_map(|r| r.cells).collect();
    // The labels give the heights of the three rows; a figure may stand a little above or below its label.
    let mut at = [0.0; 3];
    for (k, (label, _)) in SOURCES.iter().enumerate() {
        let want = plain(label);
        at[k] = cells.iter().find(|c| c.x0 < 170.0 && plain(&c.text) == want).with_context(|| format!("the row \"{label}\" was not found"))?.y;
    }
    let (_, prior) = (issue, month_end(issue.year() - 1, issue.month()).context("the month on the cover is not a date")?);
    let mut grid: Vec<[f64; 6]> = Vec::new();
    for (k, (label, _)) in SOURCES.iter().enumerate() {
        let mut row = [f64::NAN; 6];
        for c in cells.iter().filter(|c| c.x0 >= 170.0 && (c.y - at[k]).abs() <= 9.0) {
            let Some(Num::Value(v)) = number(&c.text) else { bail!("\"{}\" in the row \"{label}\" is not a figure", c.text) };
            let Some(j) = ENDS.iter().position(|e| c.mid() < *e) else { bail!("the figure {} is not under a known column", c.text) };
            if !row[j].is_nan() {
                bail!("two figures of the row \"{label}\" fall in one column");
            }
            row[j] = v;
        }
        if row.iter().any(|v| v.is_nan()) {
            bail!("a figure of the row \"{label}\" is missing");
        }
        grid.push(row);
    }
    check_headings(&cells, at[0], issue, prior)?;
    // The report's own sums must hold, or a figure was read in the wrong place.
    for j in 0..4 {
        if (grid[0][j] + grid[1][j] - grid[2][j]).abs() > 0.25 {
            bail!("the banks and non-bank figures do not add up to the total ({} + {} is not {})", grid[0][j], grid[1][j], grid[2][j]);
        }
    }
    let mut out = Vec::new();
    for (row, (_, name)) in grid.iter().zip(SOURCES) {
        for (outstanding, flow, change, end) in [(row[0], row[1], row[4], issue), (row[2], row[3], row[5], prior)] {
            // The flow is counted from the end of June, and so is the printed percentage.
            let june = outstanding - flow;
            if june <= 0.0 || (flow / june * 100.0 - change).abs() > 0.06 {
                bail!("{name}: the printed change of {change}% does not fit the flow of {flow}");
            }
            let fy = if end.month() >= 7 { end.year() + 1 } else { end.year() };
            let month = Period::month(end.year(), end.month()).context("the month on the cover is not a date")?;
            let so_far = if end.month() == 7 { Some(month) } else { Period::months_of_fy(fy, 7, end.month()) }.context("the month on the cover is not a date")?;
            let june = Period::month(fy - 1, 6).context("the month on the cover is not a date")?;
            let one = |indicator: String, measure: String, period: Period, value: f64, unit: &str| Figure {
                table: TABLE.into(), indicator, measure, period, value, unit: unit.into(), status: Status::Final, issue, decimals: None,
            };
            out.push(one(format!("Outstanding borrowing, {}", name.to_lowercase()), VALUE.into(), month, outstanding, CRORE));
            out.push(one(format!("Net borrowing since July, {}", name.to_lowercase()), VALUE.into(), so_far, flow, CRORE));
            out.push(one(format!("Outstanding borrowing, {}", name.to_lowercase()), format!("% change over {}", june.label()), month, change, "%"));
        }
    }
    Ok(out)
}

/// The outstanding columns must name this month of this year, and the same month a year before.
fn check_headings(cells: &[Cell], first_row: f64, issue: NaiveDate, prior: NaiveDate) -> Result<()> {
    let over = |from: f64, to: f64| plain(&cells.iter().filter(|c| c.y > first_row + 5.0 && c.mid() >= from && c.mid() < to).map(|c| c.text.as_str()).collect::<Vec<_>>().join(" "));
    let month = plain(&issue.format("%B").to_string());
    for (from, to, year) in [(170.0, ENDS[0], issue.year()), (ENDS[1], ENDS[2], prior.year())] {
        let text = over(from, to);
        if !text.contains("outstanding") || !text.contains(&month) || !text.contains(&year.to_string()) {
            bail!("the column for {} {year} is not where it was", issue.format("%B"));
        }
    }
    if !over(ENDS[0], ENDS[1]).contains("fy") || !over(ENDS[2], ENDS[3]).contains("fy") || !over(ENDS[3], ENDS[5]).contains("changes") {
        bail!("its columns have changed");
    }
    Ok(())
}
