//! v6 B2: the dashboard's Excel file (one sheet per tile, after a Contents sheet). Its JSON blueprint is `blueprint.rs`.
//!
//! Every number is calculated by `compute_item` (the one compute path), the same as the HTML, PowerPoint and PDF files. Numbers are
//! written as numbers in the units they are stored in (a card's display unit is not applied), and the sheet says so.

use crate::dash_export::{calculated, ExportSrc};
use crate::dashboard::ItemData;
use anyhow::{bail, Context, Result};
use polars::prelude::AnyValue;
use rust_xlsxwriter::{Format, Workbook};
use std::path::Path;

/// One cell of a sheet.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Text(String),
    Num(f64),
    Blank,
}

fn t(s: impl Into<String>) -> Cell {
    Cell::Text(s.into())
}

fn num(v: Option<f64>) -> Cell {
    match v {
        Some(x) if x.is_finite() => Cell::Num(x),
        _ => Cell::Blank,
    }
}

/// The rows of one tile's sheet, or `None` for a tile with no numbers (a picture).
pub fn tile_rows(data: &ItemData) -> Result<Option<Vec<Vec<Cell>>>> {
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    match data {
        ItemData::Chart(c) => {
            // one column for each value and series: a combo's line and a bullet's target are numbers of the chart too
            let measures: Vec<&Vec<Vec<Option<f64>>>> = std::iter::once(&c.values).chain(c.extra.iter().map(|e| &e.values)).collect();
            let mut head = vec![t("Category")];
            for m in 0..measures.len() {
                let name = c.measure_names.get(m).map(String::as_str).unwrap_or("Value");
                head.extend(c.series.iter().map(|s| match (s.is_empty(), measures.len() > 1) {
                    (true, _) => t(name),
                    (false, true) => t(format!("{s} \u{b7} {name}")),
                    (false, false) => t(s.as_str()),
                }));
            }
            rows.push(head);
            for (ci, cat) in c.categories.iter().enumerate() {
                let mut r = vec![t(cat.as_str())];
                for m in &measures {
                    r.extend((0..c.series.len()).map(|s| num(m.get(s).and_then(|v| v.get(ci)).copied().flatten())));
                }
                rows.push(r);
            }
        }
        ItemData::Table(tb) => {
            let cols = tb.df.get_columns();
            rows.push(cols.iter().map(|c| t(c.name().as_str())).collect());
            for i in 0..tb.df.height() {
                let mut r = Vec::with_capacity(cols.len());
                for c in cols {
                    let v = c.get(i).with_context(|| format!("Row {} of '{}' could not be read.", i + 1, c.name()))?;
                    r.push(match v {
                        AnyValue::Null => Cell::Blank,
                        AnyValue::Float64(x) => num(Some(x)),
                        AnyValue::Float32(x) => num(Some(x as f64)),
                        AnyValue::Int64(x) => Cell::Num(x as f64),
                        AnyValue::Int32(x) => Cell::Num(x as f64),
                        AnyValue::UInt64(x) => Cell::Num(x as f64),
                        AnyValue::UInt32(x) => Cell::Num(x as f64),
                        AnyValue::String(x) => t(x),
                        AnyValue::StringOwned(x) => t(x.to_string()),
                        other => t(other.to_string()),
                    });
                }
                rows.push(r);
            }
        }
        ItemData::Kpi(k) => {
            rows.push(vec![t("Period"), t(k.period.as_str())]);
            rows.push(vec![t("Value"), num(k.current)]);
            if let Some(why) = &k.reason {
                rows.push(vec![t("Why there is no value"), t(why.as_str())]);
            }
            rows.push(vec![t("Earlier period"), num(k.earlier)]);
            rows.push(vec![t("Target"), num(k.target)]);
            if let Some(why) = &k.target_reason {
                rows.push(vec![t("Why there is no target"), t(why.as_str())]);
            }
        }
        ItemData::Extended(e) => {
            use crate::charts::extended::Cell as C;
            let (head, list) = crate::charts::extended::table(e);
            rows.push(head.iter().map(|h| t(h.as_str())).collect());
            rows.extend(list.iter().map(|r| {
                r.iter()
                    .map(|c| match c {
                        C::Text(s) => t(s.as_str()),
                        C::Number(v) => num(*v),
                    })
                    .collect::<Vec<_>>()
            }));
        }
        ItemData::Text(x) => rows.push(vec![t(x.text.as_str())]),
        ItemData::Problem(m) => rows.push(vec![t("This tile could not be calculated"), t(m.as_str())]),
        ItemData::Image(_) => return Ok(None),
    }
    for n in data.notes() {
        rows.push(vec![Cell::Blank]);
        rows.push(vec![t("Note"), t(n.as_str())]);
    }
    Ok(Some(rows))
}

/// A sheet name Excel accepts: at most 31 letters, none of `[]:*?/\`, and not one used before (case does not matter).
pub fn sheet_name(title: &str, used: &[String]) -> String {
    let clean: String = title.chars().map(|c| if "[]:*?/\\".contains(c) { ' ' } else { c }).collect::<String>().trim().trim_matches('\'').to_string();
    let base: String = if clean.is_empty() { "Tile".to_string() } else { clean.chars().take(31).collect() };
    let taken = |n: &str| used.iter().any(|u| u.eq_ignore_ascii_case(n));
    if !taken(&base) {
        return base;
    }
    let mut n = 2;
    loop {
        let tail = format!(" ({n})");
        let keep: String = base.chars().take(31 - tail.chars().count()).collect();
        let cand = format!("{keep}{tail}");
        if !taken(&cand) {
            return cand;
        }
        n += 1;
    }
}

fn put(ws: &mut rust_xlsxwriter::Worksheet, r: u32, c: u16, cell: &Cell, bold: Option<&Format>, number: &Format) -> Result<()> {
    match (cell, bold) {
        (Cell::Text(s), Some(f)) => ws.write_string_with_format(r, c, s, f)?,
        (Cell::Text(s), None) => ws.write_string(r, c, s)?,
        (Cell::Num(x), _) => ws.write_number_with_format(r, c, *x, number)?,
        (Cell::Blank, _) => ws,
    };
    Ok(())
}

/// How many letters a cell takes as it is written.
fn cell_letters(c: &Cell) -> usize {
    match c {
        Cell::Text(s) => s.chars().count(),
        Cell::Num(x) => crate::models::format_with_commas(*x, if x.fract() == 0.0 { 0 } else { 2 }).len(),
        Cell::Blank => 0,
    }
}

/// One sheet per tile, after a "Contents" sheet that lists them. Nothing is written when the dashboard has no tiles.
pub fn export_excel(src: &ExportSrc, path: &Path) -> Result<String> {
    if src.pages.iter().all(|p| p.items.is_empty()) {
        bail!("The dashboard has no tiles to put in a workbook. Add a chart, a pivot or a card first.");
    }
    let data = calculated(src)?;
    let bold = Format::new().set_bold().set_text_wrap();
    // the file's numbers are whole; only the way they are written is rounded
    let (whole, decimal) = (Format::new().set_num_format("#,##0"), Format::new().set_num_format("#,##0.00"));
    crate::exporters::excel_temp_check()?;
    let mut wb = Workbook::new();
    let mut used = vec!["Contents".to_string()];
    let mut contents: Vec<Vec<Cell>> = vec![vec![t("Page"), t("Tile"), t("Sheet"), t("Note")]];
    let mut sheets: Vec<(String, Vec<Vec<Cell>>)> = Vec::new();
    for (p, d) in src.pages.iter().zip(&data) {
        // a slicer has no numbers of its own; what it keeps is said under the list
        for (i, item) in p.items.iter().zip(d).filter(|(i, _)| !matches!(i.source, crate::dashboard::ItemSource::Slicer { .. })) {
            match tile_rows(item)? {
                Some(rows) => {
                    let title = crate::dash_export::named(&i.title, item);
                    let name = sheet_name(&title, &used);
                    used.push(name.clone());
                    let note = if matches!(item, ItemData::Problem(_)) { "Could not be calculated" } else { "" };
                    contents.push(vec![t(p.title.as_str()), t(title.as_str()), t(name.as_str()), t(note)]);
                    sheets.push((name, rows));
                }
                None => contents.push(vec![t(p.title.as_str()), t(i.title.as_str()), t(""), t("Picture: no numbers")]),
            }
        }
    }
    contents.push(vec![Cell::Blank]);
    contents.push(vec![t(format!("As of {}. Numbers are in the units they are stored in; a tile's display unit is not applied. Filters in force on the screen are applied.", crate::dash_export::as_of_text()))]);
    for p in src.pages.iter().filter(|p| !p.filter_text.is_empty()) {
        contents.push(vec![t(format!("{}: {}", p.title, p.filter_text.join("; ")))]);
    }
    let mut all = vec![("Contents".to_string(), contents)];
    all.extend(sheets);
    for (name, rows) in &all {
        let ws = wb.add_worksheet();
        ws.set_name(name)?;
        // a column with a fraction in it is written with two decimals all the way down
        let fractions: std::collections::HashSet<usize> = rows.iter().flat_map(|r| r.iter().enumerate()).filter(|(_, c)| matches!(c, Cell::Num(x) if x.fract() != 0.0)).map(|(c, _)| c).collect();
        for (r, row) in rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                put(ws, r as u32, c as u16, cell, if r == 0 { Some(&bold) } else { None }, if fractions.contains(&c) { &decimal } else { &whole })?;
            }
        }
        // every column as wide as what it holds (a long note runs on over the empty cells beside it)
        for c in 0..rows.iter().map(Vec::len).max().unwrap_or(0) {
            let widest = rows.iter().filter(|r| r.len() > 1).filter_map(|r| r.get(c).filter(|_| r.first() != Some(&t("Note")))).map(cell_letters).max().unwrap_or(0);
            ws.set_column_width(c as u16, (widest as f64 + 2.0).clamp(if c == 0 { 28.0 } else { 12.0 }, 48.0))?;
        }
    }
    wb.save(path).with_context(|| format!("The file {} could not be written. Close it and try again.", path.display()))?;
    Ok(format!("Excel workbook with {} sheet(s) written to {}.", all.len() - 1, path.display()))
}
