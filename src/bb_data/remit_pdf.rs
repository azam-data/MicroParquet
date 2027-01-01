//! Workers' remittance PDF (Statistics Department): page 1 by bank, for parts of the current month; page 2 by month
//! since 2019-20.

use anyhow::{bail, Context, Result};
use chrono::{Datelike, NaiveDate};

use super::grid::{find_line, number, plain, rows, Cell, Num, Row};
use super::period::{heading, month_number, Heading, Period, Span, Status};
use super::tables::{Figure, Reading, VALUE};
use crate::pdf_publications::PdfTextBox;

pub const BY_BANK: &str = "Remittance by bank";
pub const BY_GROUP: &str = "Remittance by bank group";
pub const BY_MONTH: &str = "Remittance by month";
pub const ALL_BANKS: &str = "Workers' remittance, all banks";
pub const MUSD: &str = "million US$";

/// The last day the PDF covers, from the headings over the banks.
pub fn read(boxes: &[PdfTextBox]) -> Result<Reading> {
    if find_line(boxes, "Workers' Remittance during the month of", 1, 3.0).is_none_or(|(p, _)| p != 1) {
        bail!("This is not the workers' remittance report.");
    }
    let mut out = Reading::default();
    let banks = by_bank(boxes);
    let issue = match &banks {
        Ok((issue, _)) => Some(*issue),
        Err(_) => None,
    };
    match banks {
        Ok((_, f)) => out.figures.extend(f),
        Err(e) => out.problems.push(format!("{BY_BANK}: {e}.")),
    }
    match by_month(boxes, issue) {
        Ok(f) => out.figures.extend(f),
        Err(e) => out.problems.push(format!("{BY_MONTH}: {e}.")),
    }
    if out.figures.is_empty() {
        bail!("Nothing could be read: {}", out.problems.join(" "));
    }
    Ok(out)
}

/// The cells of each column of figures, top first. Figures are printed flush right, so a column is known by its right edge.
fn columns(cells: &[&Cell]) -> Vec<(f64, Vec<(f64, f64)>)> {
    let mut cols: Vec<(f64, Vec<(f64, f64)>)> = Vec::new();
    for c in cells {
        let Some(Num::Value(v)) = number(&c.text) else { continue };
        match cols.iter_mut().find(|(x, _)| (x - c.x1).abs() <= 4.0) {
            Some((_, v2)) => v2.push((c.y, v)),
            None => cols.push((c.x1, vec![(c.y, v)])),
        }
    }
    cols.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, v) in &mut cols {
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    cols
}

fn by_bank(boxes: &[PdfTextBox]) -> Result<(NaiveDate, Vec<Figure>)> {
    let (_, top) = find_line(boxes, "In million USD", 1, 3.0).filter(|(p, _)| *p == 1).context("its unit, million USD, was not found")?;
    let all: Vec<Row> = rows(boxes, 1, top - 1.0, 0.0, 2.0);
    let cells: Vec<Cell> = all.into_iter().take_while(|r| !r.cells.iter().any(|c| c.text.starts_with("Source"))).flat_map(|r| r.cells).collect();
    let is_figure = |c: &Cell| c.text.contains('.') && matches!(number(&c.text), Some(Num::Value(_)));
    let first_row = cells.iter().filter(|c| is_figure(c)).map(|c| c.y).fold(f64::MIN, f64::max);
    let values: Vec<&Cell> = cells.iter().filter(|c| is_figure(c)).collect();
    let values_from = values.iter().map(|c| c.x0).fold(f64::MAX, f64::min) - 4.0;
    let cols = columns(&values);
    let n = cols.first().map_or(0, |(_, v)| v.len());
    if n < 10 || cols.iter().any(|(_, v)| v.len() != n) {
        bail!("its columns do not have the same number of banks");
    }
    let mut heads: Vec<Heading> = Vec::new();
    for (right, _) in &cols {
        let over: Vec<&str> = cells
            .iter()
            .filter(|c| c.y > first_row + 4.0 && c.x0 >= values_from - 20.0 && *right >= c.x0 && *right <= c.x1 + 30.0)
            .map(|c| c.text.as_str())
            .collect();
        let text = over.join(" ");
        match heading(&text) {
            Some(h) if matches!(h.period.span, Span::Month | Span::Days | Span::Day) => heads.push(h),
            _ => bail!("the heading \"{text}\" is not a date this can read"),
        }
    }
    let labels: Vec<&Cell> = cells.iter().filter(|c| c.x0 < values_from - 20.0 && c.y <= first_row + 24.0 && number(&c.text).is_none()).collect();
    let mut out: Vec<Figure> = Vec::new();
    let issue = heads.iter().map(|h| h.period.end).max().context("it has no dates")?;
    // The groups are named above their banks; the first name stands beside the headings, on two lines.
    let mut group = String::from("State owned commercial banks");
    let mut parts = vec![0.0; cols.len()];
    let mut groups = vec![0.0; cols.len()];
    let mut ended = false;
    let mut last_y = first_row;
    for i in 0..n {
        let row: Vec<(f64, f64)> = cols.iter().filter_map(|(_, v)| v.get(i).copied()).collect();
        let hi = row.iter().map(|(y, _)| *y).fold(f64::MIN, f64::max);
        let lo = row.iter().map(|(y, _)| *y).fold(f64::MAX, f64::min);
        if hi - lo > 13.0 {
            bail!("the rows of its columns do not line up");
        }
        if let Some(g) = labels.iter().find(|c| c.y < last_y - 7.0 && c.y > hi + 7.0 && plain(&c.text).ends_with("banks")) {
            group = sentence(&g.text);
        }
        last_y = lo;
        let name = labels.iter().filter(|c| c.y <= hi + 6.7 && c.y >= lo - 6.7).map(|c| c.text.as_str()).collect::<Vec<_>>().join(" ");
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches('.').to_string();
        if name.is_empty() {
            bail!("a row of figures has no bank beside it");
        }
        let whole = plain(&name);
        // 60 banks rounded to the cent may differ from their printed total by a few cents.
        let adds_up = |have: &[f64]| have.iter().zip(&row).all(|(a, (_, b))| (a - b).abs() <= 0.35);
        let (table, indicator) = match whole.as_str() {
            "subtotal" => {
                if !adds_up(&parts) {
                    bail!("the banks of \"{group}\" do not add up to their sub total");
                }
                for (g, (_, v)) in groups.iter_mut().zip(&row) {
                    *g += v;
                }
                parts.iter_mut().for_each(|p| *p = 0.0);
                (BY_GROUP, group.clone())
            }
            "grandtotal" => {
                if !adds_up(&groups) {
                    bail!("the groups do not add up to the grand total");
                }
                ended = true;
                (BY_GROUP, "All banks".to_string())
            }
            _ => {
                for (p, (_, v)) in parts.iter_mut().zip(&row) {
                    *p += v;
                }
                (BY_BANK, name)
            }
        };
        for (h, (_, v)) in heads.iter().zip(&row) {
            out.push(figure(table, &indicator, h.period, *v, issue));
        }
    }
    if !ended {
        bail!("its grand total was not found");
    }
    Ok((issue, out))
}

fn sentence(text: &str) -> String {
    let t = text.trim().to_lowercase();
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn figure(table: &str, indicator: &str, period: Period, value: f64, issue: NaiveDate) -> Figure {
    Figure { table: table.into(), indicator: indicator.into(), measure: VALUE.into(), period, value, unit: MUSD.into(), status: Status::Final, issue, decimals: None }
}

fn by_month(boxes: &[PdfTextBox], issue: Option<NaiveDate>) -> Result<Vec<Figure>> {
    find_line(boxes, "In million USD", 2, 3.0).filter(|(p, _)| *p == 2).context("its unit, million USD, was not found")?;
    let all = rows(boxes, 2, f64::MAX, 0.0, 3.0);
    let at = all.iter().position(|r| r.cells.first().is_some_and(|c| c.text == "FY")).context("its headings were not found")?;
    let Some(head) = all.get(at) else { bail!("its headings were not found") };
    let months: Vec<(f64, Option<u32>)> = head.cells.iter().skip(1).map(|c| (c.mid(), month_number(&c.text))).collect();
    let order: Vec<Option<u32>> = months.iter().map(|m| m.1).collect();
    let want: Vec<Option<u32>> = [7, 8, 9, 10, 11, 12, 1, 2, 3, 4, 5, 6].into_iter().map(Some).chain([None]).collect();
    if order != want {
        bail!("its months are not in the order this can read");
    }
    let mut found: Vec<(Period, f64)> = Vec::new();
    for r in all.iter().skip(at + 1).take_while(|r| !r.cells.iter().any(|c| c.text.starts_with("Source"))) {
        let Some(name) = r.cells.first() else { continue };
        let fy = fiscal_year(&name.text).with_context(|| format!("the row \"{}\" is not a fiscal year", name.text))?;
        let (mut sum, mut total, mut last) = (0.0, None, 0u32);
        for c in r.cells.iter().skip(1) {
            let Some(Num::Value(v)) = number(&c.text) else { bail!("\"{}\" in the row {} is not a figure", c.text, name.text) };
            let Some((_, m)) = months.iter().find(|(x, _)| (x - c.mid()).abs() <= 14.0) else { bail!("the figure {} is not under a month", c.text) };
            match m {
                Some(m) => {
                    sum += v;
                    last = *m;
                    found.push((Period::month_of_fy(fy, *m).context("a month is not a date")?, v));
                }
                None => total = Some(v),
            }
        }
        let Some(total) = total else { bail!("the year {} has no total", name.text) };
        if (sum - total).abs() > 0.2 {
            bail!("the months of {} add up to {sum:.2}, not to the printed total of {total}", name.text);
        }
        if last == 6 {
            found.push((Period::fiscal_year(fy).context("a year is not a date")?, total));
        } else if last != 7 {
            found.push((Period::months_of_fy(fy, 7, last).context("a year is not a date")?, total));
        }
    }
    let latest = found.iter().map(|(p, _)| p.end).max().context("it has no figures")?;
    let issue = issue.unwrap_or(latest);
    Ok(found.into_iter().map(|(p, v)| figure(BY_MONTH, ALL_BANKS, p, v, issue)).collect())
}

/// "2026-27" or "2026-2027": 2027.
pub fn fiscal_year(text: &str) -> Option<i32> {
    let (a, b) = text.trim().split_once('-')?;
    let (a, b): (i32, i32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    let b = if b < 100 { a / 100 * 100 + b + if b < a % 100 { 100 } else { 0 } } else { b };
    (b == a + 1 && NaiveDate::from_ymd_opt(b, 1, 1).is_some_and(|d| d.year() > 1970)).then_some(b)
}
