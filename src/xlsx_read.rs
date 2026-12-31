//! Reads one worksheet of an Excel workbook.
//!
//! A sheet's text is many times bigger than the workbook, so it is read a piece at a time: only its cells are kept, 16 bytes each, and
//! each different text once. The window stays free meanwhile: the app runs this on the worker, with progress and Cancel.

use crate::connectors::*;
use crate::jobs::JobCtx;
use anyhow::{anyhow, bail, Context, Result};
use polars::prelude::DataFrame;
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::io::Read;
use std::path::Path;

/// How much of the sheet is read in one go.
const PIECE: usize = 1 << 20;
/// A sheet wider than this is cut after its last column with something in it: formatting a whole row makes 16,384 blank cells, and
/// each would become a column.
const WIDE: usize = 1000;

#[derive(Clone, Copy)]
enum Cell {
    Empty,
    Number(f64),
    /// Its place in `Texts`.
    Text(u32),
    Bool(bool),
}

/// The different texts of the sheet, each once.
#[derive(Default)]
struct Texts {
    all: Vec<String>,
    places: HashMap<u64, u32>,
    hash: RandomState,
}

impl Texts {
    fn add(&mut self, text: String) -> Cell {
        let h = self.hash.hash_one(text.as_str());
        if let Some(&at) = self.places.get(&h) {
            if self.all.get(at as usize) == Some(&text) {
                return Cell::Text(at);
            }
        }
        let at = self.all.len() as u32;
        self.places.insert(h, at);
        self.all.push(text);
        Cell::Text(at)
    }
}

/// The rows with something in them, one after the other.
#[derive(Default)]
struct Rows {
    cells: Vec<Cell>,
    /// Each row's number in Excel and where its cells start.
    starts: Vec<(usize, usize)>,
    /// The column after the last cell, and after the last one with something in it.
    width: usize,
    used: usize,
    /// Formulas saved without their result: how many, and the first one.
    no_result: (usize, String),
}

impl Rows {
    fn row(&self, i: usize) -> &[Cell] {
        let from = self.starts.get(i).map_or(self.cells.len(), |s| s.1);
        let to = self.starts.get(i + 1).map_or(self.cells.len(), |s| s.1);
        &self.cells[from..to]
    }
}

struct Book<'a> {
    sheet: &'a str,
    shared: usize,
    styles: HashMap<usize, ExcelTemporalKind>,
    use_1904: bool,
}

/// Where the next `<name …>` starts, after `from`; not a longer name that begins the same.
fn next_tag(xml: &str, name: &str, from: usize) -> Option<usize> {
    xml.get(from..)?.match_indices(name).map(|(i, _)| from + i).find(|i| matches!(xml.as_bytes().get(i + name.len()), Some(b' ' | b'>' | b'/' | b'\n' | b'\r' | b'\t')))
}

/// The rows of a piece of the sheet, which ends where a row ends.
fn read_rows(xml: &str, book: &Book, texts: &mut Texts, blank: &mut Vec<bool>, out: &mut Rows) -> Result<()> {
    let damaged = || anyhow!("The sheet '{}' is damaged or incomplete. Open the workbook in Excel, save it again and import it then.", book.sheet);
    let mut at = 0;
    while let Some(start) = next_tag(xml, "<row", at) {
        let open = start + xml[start..].find('>').ok_or_else(damaged)?;
        at = open + 1;
        if xml[..open].ends_with('/') {
            continue;
        }
        let end = open + xml[open..].find("</row>").ok_or_else(damaged)?;
        let number = attr_val(&xml[start..=open], "r").and_then(|v| v.parse::<usize>().ok()).unwrap_or(out.starts.len() + 1);
        let from = out.cells.len();
        let (width, used) = read_cells(&xml[open + 1..end], book, texts, out)?;
        // a text of spaces only is as good as nothing
        for t in texts.all.iter().skip(blank.len()) {
            blank.push(t.trim().is_empty());
        }
        let used = used.filter(|_| out.cells[from..].iter().any(|c| !matches!(c, Cell::Empty) && !matches!(c, Cell::Text(t) if blank[*t as usize])));
        out.width = out.width.max(width);
        match used {
            Some(used) => {
                out.used = out.used.max(used);
                out.starts.push((number, from));
            }
            None => out.cells.truncate(from),
        }
        at = end + "</row>".len();
    }
    Ok(())
}

/// Adds a row's cells to `out`. Gives the row's width and, when it has anything in it, the width up to the last such cell.
fn read_cells(row: &str, book: &Book, texts: &mut Texts, out: &mut Rows) -> Result<(usize, Option<usize>)> {
    let from = out.cells.len();
    let (mut at, mut used) = (0, None);
    while let Some(start) = next_tag(row, "<c", at) {
        let Some(open) = row[start..].find('>').map(|i| start + i) else { break };
        let tag = &row[start..=open];
        let (body, next) = if tag.ends_with("/>") {
            ("", open + 1)
        } else {
            match row[open + 1..].find("</c>") {
                Some(n) => (&row[open + 1..open + 1 + n], open + 1 + n + "</c>".len()),
                None => ("", open + 1),
            }
        };
        at = next;
        let cell_ref = attr_val(tag, "r").unwrap_or("?");
        // (Excel has 16,384 columns)
        let col = col_letters_to_index(cell_ref).filter(|c| *c < 1 << 14).unwrap_or(out.cells.len() - from);
        if from + col >= out.cells.len() {
            out.cells.resize(from + col + 1, Cell::Empty);
        }
        let cell = read_cell(tag, body, cell_ref, book, texts, &mut out.no_result)?;
        if !matches!(cell, Cell::Empty) {
            used = used.max(Some(col + 1));
        }
        out.cells[from + col] = cell;
    }
    Ok((out.cells.len() - from, used))
}

fn read_cell(tag: &str, body: &str, cell_ref: &str, book: &Book, texts: &mut Texts, no_result: &mut (usize, String)) -> Result<Cell> {
    let kind = attr_val(tag, "t").unwrap_or("");
    if kind == "inlineStr" {
        return Ok(texts.add(xml_texts(body)));
    }
    let value = body.find("<v>").map(|i| &body[i + 3..]).map(|v| v.find("</v>").map_or("", |e| &v[..e]));
    if value.is_none_or(str::is_empty) && kind != "str" && next_tag(body, "<f", 0).is_some() {
        if no_result.0 == 0 {
            no_result.1 = cell_ref.to_string();
        }
        no_result.0 += 1;
    }
    let Some(value) = value else { return Ok(Cell::Empty) };
    Ok(match kind {
        "s" => match value.trim().parse::<usize>().ok().filter(|i| *i < book.shared) {
            Some(i) => Cell::Text(i as u32),
            None => bail!("The text of cell {cell_ref} in sheet '{}' is missing from the workbook. Open it in Excel, save it again and import it then.", book.sheet),
        },
        "str" => texts.add(unescape_xml(value)),
        "b" => Cell::Bool(value == "1"),
        "e" => bail!("Excel error cell {cell_ref} in sheet '{}' contains {} — fix the workbook before importing", book.sheet, unescape_xml(value)),
        _ => match value.parse::<f64>() {
            Ok(v) => {
                let when = attr_val(tag, "s").and_then(|s| s.parse::<usize>().ok()).and_then(|s| book.styles.get(&s));
                when.and_then(|k| excel_serial_to_iso_temporal(v, *k, book.use_1904)).map_or(Cell::Number(v), |t| texts.add(t))
            }
            Err(_) => texts.add(unescape_xml(value)),
        },
    })
}

fn merged_cells(tail: &str) -> Option<ImportWarning> {
    let start = tail.find("<mergeCells")?;
    let block = &tail[start..start + tail[start..].find("</mergeCells>")?];
    let mut ranges = block.split("<mergeCell ").skip(1).filter_map(|m| attr_val(&m[..m.find('>')?], "ref"));
    let sample = ranges.next()?.to_string();
    Some(ImportWarning::MergedCells { count: 1 + ranges.count(), sample })
}

/// Reads an Excel `.xlsx` worksheet (the first one when no name is given), finding the header row and reporting merged cells, numbers
/// stored as text and formulas without a result in `warnings`.
pub fn read_xlsx_sheet(path: &Path, sheet_name: Option<&str>) -> Result<ImportTable> {
    read_xlsx_sheet_ctx(path, sheet_name, &JobCtx::inert())
}

/// [`read_xlsx_sheet`] with progress and cancel.
pub fn read_xlsx_sheet_ctx(path: &Path, sheet_name: Option<&str>, ctx: &JobCtx) -> Result<ImportTable> {
    let sheets = list_xlsx_sheets(path)?;
    let chosen = match sheet_name {
        Some(want) => sheets.iter().find(|s| s.name == want).ok_or_else(|| anyhow!("Sheet '{}' not found in {}", want, path.display()))?,
        None => sheets.first().ok_or_else(|| anyhow!("No worksheets found in {}", path.display()))?,
    };
    let mut zip = ::zip::ZipArchive::new(std::fs::File::open(path)?)?;
    let shared = read_zip_text(&mut zip, "xl/sharedStrings.xml")?.map(|x| parse_shared_strings(&x)).unwrap_or_default();
    let styles = read_zip_text(&mut zip, "xl/styles.xml")?.map(|x| parse_temporal_style_indices(&x)).unwrap_or_default();
    let use_1904 = read_zip_text(&mut zip, "xl/workbook.xml")?.map(|x| detect_xlsx_1904_system(&x)).unwrap_or(false);
    let book = Book { sheet: &chosen.name, shared: shared.len(), styles, use_1904 };
    let mut texts = Texts { all: shared, ..Default::default() };
    let mut blank: Vec<bool> = Vec::new();
    let mut rows = Rows::default();

    let unreadable = || format!("The sheet '{}' could not be read. Open the workbook in Excel, save it again and import it then", chosen.name);
    let mut from = zip.by_name(&chosen.target_xml).map_err(|_| anyhow!("Worksheet XML '{}' missing", chosen.target_xml))?;
    let total = from.size();
    let (mut piece, mut done) = (Vec::with_capacity(2 * PIECE), 0u64);
    loop {
        ctx.check()?;
        let n = (&mut from).take(PIECE as u64).read_to_end(&mut piece).with_context(unreadable)?;
        if n == 0 {
            break;
        }
        done += n as u64;
        ctx.set_bytes("Reading the sheet", done, total);
        // the last row that ends in what is new
        let look = piece.len().saturating_sub(n + 6);
        let Some(end) = piece[look..].windows(6).rposition(|w| w == b"</row>").map(|i| look + i + 6) else { continue };
        read_rows(std::str::from_utf8(&piece[..end]).with_context(unreadable)?, &book, &mut texts, &mut blank, &mut rows)?;
        piece.drain(..end);
    }
    ctx.set_bytes("", 0, 0);
    let tail = std::str::from_utf8(&piece).with_context(unreadable)?;
    // rows without cells, and one that never ends
    read_rows(&tail[..tail.find("</sheetData>").unwrap_or(0)], &book, &mut texts, &mut blank, &mut rows)?;

    let mut warnings: Vec<ImportWarning> = merged_cells(tail).into_iter().collect();
    if rows.no_result.0 > 0 {
        warnings.push(ImportWarning::FormulasWithoutResult { count: rows.no_result.0, sample: rows.no_result.1.clone() });
    }
    let width = if rows.width > WIDE { rows.used } else { rows.width };
    if rows.starts.is_empty() || width == 0 {
        return Ok(ImportTable { name: chosen.name.clone(), df: DataFrame::empty(), header_row_1based: 1, warnings });
    }

    let is_blank = |c: &Cell| match c {
        Cell::Empty => true,
        Cell::Text(t) => blank[*t as usize],
        _ => false,
    };
    // the header: the first row with two or more filled cells, at least half of them text
    let header = (0..rows.starts.len())
        .find(|&i| {
            let filled: Vec<&Cell> = rows.row(i).iter().filter(|c| !is_blank(c)).collect();
            filled.len() >= 2 && filled.iter().filter(|c| matches!(c, Cell::Text(_))).count() * 2 >= filled.len()
        })
        .unwrap_or(0);
    let read = |row: usize, col: usize| match rows.row(row).get(col).copied().unwrap_or(Cell::Empty) {
        Cell::Empty => CellRef::Empty,
        Cell::Number(v) => CellRef::Number(v),
        Cell::Text(t) => CellRef::Text(&texts.all[t as usize]),
        Cell::Bool(b) => CellRef::Bool(b),
    };
    let headers: Vec<String> = (0..width).map(|c| read(header, c).as_text().into_owned()).collect();
    ctx.check()?;
    let df = build_dataframe(&headers, rows.starts.len() - header - 1, &|r, c| read(header + 1 + r, c), &mut warnings)?;
    Ok(ImportTable { name: chosen.name.clone(), df, header_row_1based: rows.starts[header].0, warnings })
}
