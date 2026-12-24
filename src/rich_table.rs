//! "Copy rich table": a pivot as an HTML table (bold parent and total lines, indented levels, numbers to the right) with
//! tab-separated text beside it, both from the same cells. The cells are the ones the grid shows: the engine's result,
//! formatted by `models::grid_cell_text`.

use crate::models::{grid_cell_text, ColumnFormatSpec, NumberDisplayFormat};
use crate::pivot_view::NestedView;
use anyhow::{bail, Result};
use polars::prelude::*;
use std::collections::HashMap;

/// More lines than this are refused: a clipboard table this long would not paste, and a cut one would mislead.
pub const MAX_ROWS: usize = 50_000;

/// The spaces one level of a compact label column is indented by.
const INDENT: &str = "    ";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RichRow {
    pub cells: Vec<String>,
    pub level: usize,
    pub bold: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RichTable {
    /// The heading lines; a text repeated side by side is drawn as one wide cell.
    pub head: Vec<Vec<String>>,
    pub rows: Vec<RichRow>,
    /// The columns at the left that are labels (left-aligned).
    pub labels: usize,
}

struct Fmt<'a> {
    col_formats: &'a HashMap<String, ColumnFormatSpec>,
    num_format: NumberDisplayFormat,
    decimals: usize,
}

impl Fmt<'_> {
    fn cell(&self, c: &Series, r: usize) -> String {
        grid_cell_text(c, r, self.col_formats, self.num_format, self.decimals).unwrap_or_default()
    }
}

fn check_size(n: usize) -> Result<()> {
    if n > MAX_ROWS {
        bail!("This table has {n} lines; copying stops at {MAX_ROWS}. Filter it, or export it to Excel.");
    }
    Ok(())
}

/// The Nested (or Outline, Tabular) view as it is shown, blank spacing lines left out.
pub fn of_nested(view: &NestedView, col_formats: &HashMap<String, ColumnFormatSpec>, num_format: NumberDisplayFormat, decimals: usize) -> Result<RichTable> {
    check_size(view.rows.len())?;
    let f = Fmt { col_formats, num_format, decimals };
    let compact = view.layout.is_nested();
    let labels: Vec<String> = if compact { vec![view.fields.join(" / ")] } else { view.label_headers.clone() };
    let values: &[Series] = view.values.get_columns();
    let over: Vec<String> = (0..values.len()).map(|k| view.heads.get(k).map(|h| h.0.clone()).unwrap_or_default()).collect();
    let chips: Vec<String> = values.iter().enumerate().map(|(k, c)| view.heads.get(k).map(|h| h.1.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| c.name().to_string())).collect();
    let mut head = Vec::new();
    if over.iter().any(|s| !s.is_empty()) {
        head.push(std::iter::repeat_n(String::new(), labels.len()).chain(over).collect());
    }
    head.push(labels.iter().cloned().chain(chips).collect());
    let mut rows = Vec::new();
    for (i, line) in view.rows.iter().enumerate() {
        if line.is_blank() {
            continue;
        }
        let mut cells: Vec<String> = (0..labels.len()).map(|c| if compact { line.label.clone() } else { line.labels.get(c).cloned().unwrap_or_default() }).collect();
        cells.extend(values.iter().map(|c| f.cell(c, i)));
        rows.push(RichRow { cells, level: if compact { line.level } else { 0 }, bold: line.is_bold() });
    }
    Ok(RichTable { head, rows, labels: labels.len() })
}

/// A flat table. `labels` columns at the left are labels; the last line is bold when it is the Grand total.
pub fn of_flat(df: &DataFrame, labels: usize, col_formats: &HashMap<String, ColumnFormatSpec>, num_format: NumberDisplayFormat, decimals: usize) -> Result<RichTable> {
    check_size(df.height())?;
    let f = Fmt { col_formats, num_format, decimals };
    let cols: &[Series] = df.get_columns();
    let head = vec![cols.iter().map(|c| c.name().to_string()).collect()];
    let rows = (0..df.height())
        .map(|r| {
            let cells: Vec<String> = cols.iter().map(|c| f.cell(c, r)).collect();
            let bold = cells.first().is_some_and(|s| s == crate::pivot_table::GRAND_TOTAL_LABEL);
            RichRow { cells, level: 0, bold }
        })
        .collect();
    Ok(RichTable { head, rows, labels })
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A tab or line break inside a text would move the cells of a pasted table.
fn one_line(s: &str) -> String {
    s.chars().map(|c| if matches!(c, '\t' | '\n' | '\r') { ' ' } else { c }).collect()
}

impl RichTable {
    pub fn tsv(&self) -> String {
        let mut out = String::new();
        for line in &self.head {
            out.push_str(&line.iter().map(|s| one_line(s)).collect::<Vec<_>>().join("\t"));
            out.push('\n');
        }
        for row in &self.rows {
            let cells: Vec<String> = row.cells.iter().enumerate().map(|(c, s)| if c == 0 { INDENT.repeat(row.level) + &one_line(s) } else { one_line(s) }).collect();
            out.push_str(&cells.join("\t"));
            out.push('\n');
        }
        out
    }

    pub fn html(&self) -> String {
        const CELL: &str = "border:1px solid #cbd5e1;padding:3px 8px";
        let mut h = String::from("<table style=\"border-collapse:collapse;font-family:Calibri,Arial,sans-serif;font-size:11pt\">\n<thead>\n");
        for line in &self.head {
            h.push_str("<tr>");
            let mut c = 0;
            while c < line.len() {
                let mut n = 1;
                while c >= self.labels && !line[c].is_empty() && line.get(c + n) == Some(&line[c]) {
                    n += 1;
                }
                let span = if n > 1 { format!(" colspan=\"{n}\"") } else { String::new() };
                let align = if c < self.labels { "left" } else { "right" };
                h.push_str(&format!("<th{span} style=\"{CELL};background:#f1f5f9;text-align:{align}\">{}</th>", escape(&line[c])));
                c += n;
            }
            h.push_str("</tr>\n");
        }
        h.push_str("</thead>\n<tbody>\n");
        for row in &self.rows {
            h.push_str(if row.bold { "<tr style=\"font-weight:bold\">" } else { "<tr>" });
            for (c, s) in row.cells.iter().enumerate() {
                let align = if c < self.labels { "left" } else { "right" };
                let indent = if c == 0 && row.level > 0 { format!(";padding-left:{}px", 8 + 16 * row.level) } else { String::new() };
                // `\@` keeps Excel from reading a code such as "007" or a date-like label as a number
                let text = if c < self.labels { ";mso-number-format:'\\@'" } else { "" };
                h.push_str(&format!("<td style=\"{CELL};text-align:{align}{indent}{text}\">{}</td>", escape(s)));
            }
            h.push_str("</tr>\n");
        }
        h.push_str("</tbody>\n</table>\n");
        h
    }
}
