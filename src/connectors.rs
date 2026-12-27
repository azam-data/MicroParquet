//! OB2: General data connectors for Pivotry and MicroParquet (zero new crates).
//!
//! Supports:
//! - Excel `.xlsx` (sheet listing, header-row detection, merged-cell & text-number warnings)
//! - JSON & NDJSON (with recursive nested-object flattening)
//! - HTML `<table>` extraction
//! - Clipboard paste (TSV / CSV / semicolon / pipe auto-detection)
//! - Folder append with `_source_file` provenance column
//! - Locale-neutral date format detection (refuses ambiguous dates loudly)

use anyhow::{anyhow, bail, Context, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImportWarning {
    MergedCells { count: usize, sample: String },
    NumbersStoredAsText { column: String, count: usize },
    SkippedFile { file: String, reason: String },
}

impl std::fmt::Display for ImportWarning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportWarning::MergedCells { count, sample } => write!(
                f,
                "Found {count} merged cell range(s) (first: {sample}). Values appear only in the top-left cell of each merged range."
            ),
            ImportWarning::NumbersStoredAsText { column, count } => write!(
                f,
                "Column '{column}' has {count} number(s) stored as text. Check or convert before summing."
            ),
            ImportWarning::SkippedFile { file, reason } => {
                write!(f, "Skipped '{file}': {reason}")
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct ImportTable {
    pub name: String,
    pub df: DataFrame,
    pub header_row_1based: usize,
    pub warnings: Vec<ImportWarning>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XlsxSheetInfo {
    pub name: String,
    pub target_xml: String,
}

#[derive(Clone, Debug)]
pub struct FolderAppendReport {
    pub df: DataFrame,
    pub files_loaded: Vec<String>,
    pub warnings: Vec<ImportWarning>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateFormatGuess {
    IsoYmd,
    DmySlash,
    MdySlash,
    DmyDashMonth,
    Ambiguous,
    None,
}

// ----------------------------------------------------------------------------- XML / Entity helpers

fn unescape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let known = rest.find(';').filter(|e| *e <= 10).and_then(|e| {
            let c = match &rest[1..e] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                n => {
                    let n = n.strip_prefix('#')?;
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    if code == 0xA0 { ' ' } else { char::from_u32(code)? }
                }
            };
            Some((c, e + 1))
        });
        let (c, taken) = known.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[taken..];
    }
    out.push_str(rest);
    out
}

/// The number a text from outside stands for, or `None` when it has to stay text: an account number or a code with a zero in
/// front or more digits than a number keeps, a word such as "nan", a code such as "1E5", and "1,2", which is no way to write a number.
fn plain_number(text: &str) -> Option<f64> {
    let t = text.trim();
    let body = t.strip_prefix(['-', '+']).unwrap_or(t);
    let (whole, part) = body.split_once('.').unwrap_or((body, ""));
    let groups: Vec<&str> = whole.split(',').collect();
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !groups.iter().all(|g| digits(g)) || !digits(part) || (whole.is_empty() && part.is_empty()) {
        return None;
    }
    // 1,234,567 and 12,34,567
    if let [first, middle @ .., last] = groups.as_slice() {
        if !(1..=3).contains(&first.len()) || last.len() != 3 || middle.iter().any(|g| !(2..=3).contains(&g.len())) {
            return None;
        }
    }
    let whole = whole.replace(',', "");
    if (whole.len() > 1 && whole.starts_with('0')) || (part.is_empty() && whole.len() > 15) {
        return None;
    }
    t.replace(',', "").parse::<f64>().ok()
}

fn cell_of(text: &str) -> RawCell {
    match plain_number(text) {
        _ if text.trim().is_empty() => RawCell::Empty,
        Some(v) => RawCell::Number(v),
        None => RawCell::Text(text.to_string()),
    }
}

fn attr_val<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

fn col_letters_to_index(cell_ref: &str) -> Option<usize> {
    let mut idx: usize = 0;
    let mut found = false;
    for b in cell_ref.bytes() {
        if b.is_ascii_alphabetic() {
            found = true;
            idx = idx * 26 + ((b.to_ascii_uppercase() - b'A') as usize + 1);
        } else {
            break;
        }
    }
    if found && idx > 0 { Some(idx - 1) } else { None }
}

fn read_zip_text(zip: &mut ::zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

/// The text of a cell or of a shared string: all its `<t>` parts, one after the other.
fn xml_texts(block: &str) -> String {
    let mut text = String::new();
    let mut b = block;
    while let Some(at) = b.find("<t") {
        b = &b[at + 2..];
        // <t>, <t xml:space="preserve"> and <t/>, not another tag that starts with a t
        if !b.starts_with(['>', '/', ' ', '\n', '\r', '\t']) {
            continue;
        }
        let Some(gt) = b.find('>') else { break };
        let empty = b[..gt].ends_with('/');
        b = &b[gt + 1..];
        if !empty {
            let Some(end) = b.find("</t>") else { break };
            text.push_str(&unescape_xml(&b[..end]));
            b = &b[end + 4..];
        }
    }
    text.replace("_x000D_", "\r")
}

fn parse_shared_strings(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(si_start) = rest.find("<si") {
        let after_si = &rest[si_start..];
        let Some(gt) = after_si.find('>') else { break };
        // an empty text may be written <si/>: it counts, or every later text would move up by one
        if after_si[..gt].ends_with('/') {
            out.push(String::new());
            rest = &after_si[gt + 1..];
            continue;
        }
        let Some(si_end) = after_si.find("</si>") else { break };
        out.push(xml_texts(&after_si[gt + 1..si_end.max(gt + 1)]));
        rest = &after_si[si_end + 5..];
    }
    out
}

/// Lists all worksheets in an `.xlsx` workbook in workbook order.
pub fn list_xlsx_sheets(path: &Path) -> Result<Vec<XlsxSheetInfo>> {
    let file = std::fs::File::open(path).with_context(|| format!("Cannot open {}", path.display()))?;
    let mut zip = ::zip::ZipArchive::new(file).context("Not a valid .xlsx ZIP archive")?;

    let rels_xml = read_zip_text(&mut zip, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let mut rels: HashMap<String, String> = HashMap::new();
    let mut r = rels_xml.as_str();
    while let Some(pos) = r.find("<Relationship ") {
        let after = &r[pos..];
        let Some(end) = after.find('>') else { break };
        let tag = &after[..end + 1];
        if let (Some(id), Some(target)) = (attr_val(tag, "Id"), attr_val(tag, "Target")) {
            // R19: a target that starts with "/" is from the package root ("/xl/worksheets/sheet1.xml", as Python's
            // openpyxl writes it); otherwise it is relative to the xl/ folder ("worksheets/sheet1.xml").
            let norm = if let Some(abs) = target.strip_prefix('/') {
                abs.to_string()
            } else if target.starts_with("xl/") {
                target.to_string()
            } else {
                format!("xl/{}", target)
            };
            rels.insert(id.to_string(), norm);
        }
        r = &after[end + 1..];
    }

    let wb_xml = read_zip_text(&mut zip, "xl/workbook.xml")
        .ok_or_else(|| anyhow!("xl/workbook.xml missing in {}", path.display()))?;
    let mut sheets = Vec::new();
    let mut w = wb_xml.as_str();
    while let Some(pos) = w.find("<sheet ") {
        let after = &w[pos..];
        let Some(end) = after.find('>') else { break };
        let tag = &after[..end + 1];
        if let Some(name) = attr_val(tag, "name") {
            let rid = attr_val(tag, "r:id").unwrap_or("");
            let target = rels
                .get(rid)
                .cloned()
                .unwrap_or_else(|| format!("xl/worksheets/sheet{}.xml", sheets.len() + 1));
            sheets.push(XlsxSheetInfo {
                name: unescape_xml(name),
                target_xml: target,
            });
        }
        w = &after[end + 1..];
    }
    if sheets.is_empty() {
        bail!("No worksheets found in {}", path.display());
    }
    Ok(sheets)
}

#[derive(Clone, Debug)]
enum RawCell {
    Empty,
    Number(f64),
    Text(String),
    Bool(bool),
}

impl RawCell {
    fn is_empty(&self) -> bool {
        match self {
            RawCell::Empty => true,
            RawCell::Text(s) => s.trim().is_empty(),
            _ => false,
        }
    }

    fn as_text(&self) -> String {
        match self {
            RawCell::Empty => String::new(),
            RawCell::Number(v) => {
                if v.fract() == 0.0 && v.abs() < 1e15 {
                    format!("{}", *v as i64)
                } else {
                    format!("{v}")
                }
            }
            RawCell::Text(s) => s.clone(),
            RawCell::Bool(b) => if *b { "true".into() } else { "false".into() },
        }
    }
}

fn build_dataframe_from_rows(headers: &[String], data_rows: &[Vec<RawCell>], warnings: &mut Vec<ImportWarning>) -> Result<DataFrame> {
    let n_cols = headers.len();
    let n_rows = data_rows.len();
    let mut used_names: HashMap<String, usize> = HashMap::new();
    let mut cols: Vec<Series> = Vec::with_capacity(n_cols);

    for ci in 0..n_cols {
        let base = if headers[ci].trim().is_empty() {
            format!("Column_{}", ci + 1)
        } else {
            headers[ci].trim().to_string()
        };
        let count = used_names.entry(base.clone()).or_insert(0);
        *count += 1;
        let col_name = if *count == 1 { base } else { format!("{base}_{count}") };

        let mut num_count = 0usize;
        let mut text_num_count = 0usize;
        let mut pure_text_count = 0usize;
        let mut bool_count = 0usize;

        for row in data_rows {
            match row.get(ci).unwrap_or(&RawCell::Empty) {
                RawCell::Empty => {}
                RawCell::Number(_) => num_count += 1,
                RawCell::Bool(_) => bool_count += 1,
                RawCell::Text(s) => {
                    let t = s.trim();
                    if t.is_empty() {
                        continue;
                    }
                    if plain_number(t).is_some() {
                        text_num_count += 1;
                    } else {
                        pure_text_count += 1;
                    }
                }
            }
        }

        if text_num_count > 0 && (num_count > 0 || pure_text_count == 0) {
            warnings.push(ImportWarning::NumbersStoredAsText {
                column: col_name.clone(),
                count: text_num_count,
            });
        }

        if pure_text_count == 0 && bool_count == 0 && num_count > 0 && text_num_count == 0 {
            let mut vals: Vec<Option<f64>> = Vec::with_capacity(n_rows);
            for row in data_rows {
                match row.get(ci).unwrap_or(&RawCell::Empty) {
                    RawCell::Number(v) => vals.push(Some(*v)),
                    _ => vals.push(None),
                }
            }
            cols.push(Series::new(col_name.into(), vals).into());
        } else if pure_text_count == 0 && num_count == 0 && text_num_count == 0 && bool_count > 0 {
            let mut vals: Vec<Option<bool>> = Vec::with_capacity(n_rows);
            for row in data_rows {
                match row.get(ci).unwrap_or(&RawCell::Empty) {
                    RawCell::Bool(b) => vals.push(Some(*b)),
                    _ => vals.push(None),
                }
            }
            cols.push(Series::new(col_name.into(), vals).into());
        } else {
            let mut vals: Vec<Option<String>> = Vec::with_capacity(n_rows);
            for row in data_rows {
                let cell = row.get(ci).unwrap_or(&RawCell::Empty);
                if cell.is_empty() {
                    vals.push(None);
                } else {
                    vals.push(Some(cell.as_text()));
                }
            }
            cols.push(Series::new(col_name.into(), vals).into());
        }
    }

    DataFrame::new(cols).context("Failed to construct DataFrame")
}

/// Reads an Excel `.xlsx` worksheet into a Polars `DataFrame`, auto-detecting the header row
/// and reporting merged cells and numbers stored as text explicitly in `warnings`.
pub fn read_xlsx_sheet(path: &Path, sheet_name: Option<&str>) -> Result<ImportTable> {
    let sheets = list_xlsx_sheets(path)?;
    let chosen = match sheet_name {
        Some(want) => sheets
            .iter()
            .find(|s| s.name == want)
            .ok_or_else(|| anyhow!("Sheet '{}' not found in {}", want, path.display()))?,
        None => &sheets[0],
    };

    let file = std::fs::File::open(path)?;
    let mut zip = ::zip::ZipArchive::new(file)?;
    let shared = read_zip_text(&mut zip, "xl/sharedStrings.xml")
        .map(|x| parse_shared_strings(&x))
        .unwrap_or_default();
    let temporal_styles = read_zip_text(&mut zip, "xl/styles.xml")
        .map(|x| parse_temporal_style_indices(&x))
        .unwrap_or_default();
    let use_1904 = read_zip_text(&mut zip, "xl/workbook.xml")
        .map(|x| detect_xlsx_1904_system(&x))
        .unwrap_or(false);
    let sheet_xml = read_zip_text(&mut zip, &chosen.target_xml)
        .ok_or_else(|| anyhow!("Worksheet XML '{}' missing", chosen.target_xml))?;

    let mut warnings = Vec::new();
    // Detect merged cells loudly
    if let Some(mc_start) = sheet_xml.find("<mergeCells") {
        if let Some(mc_end) = sheet_xml[mc_start..].find("</mergeCells>") {
            let block = &sheet_xml[mc_start..mc_start + mc_end];
            let mut count = 0usize;
            let mut sample = String::new();
            let mut b = block;
            while let Some(p) = b.find("<mergeCell ") {
                let after = &b[p..];
                let Some(gt) = after.find('>') else { break };
                if let Some(r) = attr_val(&after[..gt + 1], "ref") {
                    if sample.is_empty() {
                        sample = r.to_string();
                    }
                    count += 1;
                }
                b = &after[gt + 1..];
            }
            if count > 0 {
                warnings.push(ImportWarning::MergedCells { count, sample });
            }
        }
    }

    // Parse rows & cells
    let mut raw_rows: Vec<(usize, Vec<RawCell>)> = Vec::new();
    let mut max_col = 0usize;
    let mut rest = sheet_xml.as_str();
    while let Some(r_start) = rest.find("<row ") {
        let after_r = &rest[r_start..];
        let Some(r_end) = after_r.find("</row>") else { break };
        let r_block = &after_r[..r_end];
        let row_num = attr_val(r_block, "r").and_then(|v| v.parse::<usize>().ok()).unwrap_or(raw_rows.len() + 1);

        let mut cells: Vec<RawCell> = Vec::new();
        let mut cr = r_block;
        while let Some(c_pos) = cr.find("<c ") {
            let after_c = &cr[c_pos..];
            let Some(tag_end) = after_c.find('>') else { break };
            let open_tag = &after_c[..tag_end + 1];
            let self_closing = open_tag.ends_with("/>");
            let cell_body = if self_closing {
                ""
            } else if let Some(c_end) = after_c[tag_end + 1..].find("</c>") {
                &after_c[tag_end + 1..tag_end + 1 + c_end]
            } else {
                ""
            };

            let cell_ref = attr_val(open_tag, "r").unwrap_or("?");
            let col_idx = col_letters_to_index(cell_ref).unwrap_or(cells.len());
            if col_idx >= cells.len() {
                cells.resize(col_idx + 1, RawCell::Empty);
            }
            max_col = max_col.max(col_idx + 1);

            let ctype = attr_val(open_tag, "t").unwrap_or("");
            let style_idx = attr_val(open_tag, "s").and_then(|v| v.parse::<usize>().ok());
            let temporal_kind = style_idx.and_then(|si| temporal_styles.get(&si).copied());
            let parsed = if ctype == "inlineStr" {
                RawCell::Text(xml_texts(cell_body))
            } else if let Some(vs) = cell_body.find("<v>") {
                let av = &cell_body[vs + 3..];
                let raw_v = av.find("</v>").map(|e| &av[..e]).unwrap_or("");
                match ctype {
                    "s" => match raw_v.trim().parse::<usize>().ok().and_then(|i| shared.get(i)) {
                        Some(s) => RawCell::Text(s.clone()),
                        None => bail!(
                            "The text of cell {cell_ref} in sheet '{}' is missing from the workbook. Open it in Excel, save it again and import it then.",
                            chosen.name
                        ),
                    },
                    "str" => RawCell::Text(unescape_xml(raw_v)),
                    "b" => RawCell::Bool(raw_v == "1"),
                    "e" => {
                        let err_tok = unescape_xml(raw_v);
                        bail!(
                            "Excel error cell {cell_ref} in sheet '{}' contains {err_tok} — fix the workbook before importing",
                            chosen.name
                        );
                    }
                    _ => match raw_v.parse::<f64>() {
                        Ok(num) => match temporal_kind {
                            Some(kind) => excel_serial_to_iso_temporal(num, kind, use_1904)
                                .map(RawCell::Text)
                                .unwrap_or(RawCell::Number(num)),
                            None => RawCell::Number(num),
                        },
                        Err(_) => RawCell::Text(unescape_xml(raw_v)),
                    },
                }
            } else {
                RawCell::Empty
            };
            cells[col_idx] = parsed;
            cr = if self_closing {
                &after_c[tag_end + 1..]
            } else if let Some(c_end) = after_c[tag_end + 1..].find("</c>") {
                &after_c[tag_end + 1 + c_end + 4..]
            } else {
                &after_c[tag_end + 1..]
            };
        }

        if cells.iter().any(|c| !c.is_empty()) {
            raw_rows.push((row_num, cells));
        }
        rest = &after_r[r_end + 6..];
    }

    if raw_rows.is_empty() || max_col == 0 {
        return Ok(ImportTable {
            name: chosen.name.clone(),
            df: DataFrame::empty(),
            header_row_1based: 1,
            warnings,
        });
    }

    // Header-row detection: first row with >= 2 non-empty cells and majority text
    let hdr_pos = raw_rows
        .iter()
        .position(|(_, cells)| {
            let non_empty: Vec<&RawCell> = cells.iter().filter(|c| !c.is_empty()).collect();
            let text_cnt = non_empty.iter().filter(|c| matches!(c, RawCell::Text(_))).count();
            non_empty.len() >= 2 && text_cnt * 2 >= non_empty.len()
        })
        .unwrap_or(0);

    let header_row_1based = raw_rows[hdr_pos].0;
    let mut headers = Vec::with_capacity(max_col);
    for ci in 0..max_col {
        let h = raw_rows[hdr_pos]
            .1
            .get(ci)
            .map(RawCell::as_text)
            .unwrap_or_default();
        headers.push(h);
    }
    let data_rows: Vec<Vec<RawCell>> = raw_rows[hdr_pos + 1..].iter().map(|(_, r)| r.clone()).collect();
    let df = build_dataframe_from_rows(&headers, &data_rows, &mut warnings)?;

    Ok(ImportTable {
        name: chosen.name.clone(),
        df,
        header_row_1based,
        warnings,
    })
}

// ----------------------------------------------------------------------------- JSON & NDJSON

fn flatten_json_value(prefix: &str, val: &JsonValue, out: &mut BTreeMap<String, RawCell>) {
    match val {
        JsonValue::Object(map) => {
            for (k, v) in map {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}_{k}")
                };
                flatten_json_value(&key, v, out);
            }
        }
        JsonValue::Null => {
            if !prefix.is_empty() {
                out.insert(prefix.to_string(), RawCell::Empty);
            }
        }
        JsonValue::Bool(b) => {
            out.insert(prefix.to_string(), RawCell::Bool(*b));
        }
        JsonValue::Number(n) => {
            // a whole number with more digits than a decimal number keeps (an account number) stays as it is written
            let exact = !(n.is_i64() || n.is_u64()) || n.to_string().trim_start_matches('-').len() <= 15;
            match n.as_f64().filter(|_| exact) {
                Some(f) => out.insert(prefix.to_string(), RawCell::Number(f)),
                None => out.insert(prefix.to_string(), RawCell::Text(n.to_string())),
            };
        }
        JsonValue::String(s) => {
            out.insert(prefix.to_string(), RawCell::Text(s.clone()));
        }
        JsonValue::Array(arr) => {
            let joined = serde_json::to_string(arr).unwrap_or_default();
            out.insert(prefix.to_string(), RawCell::Text(joined));
        }
    }
}

fn json_records_to_table(name: &str, records: &[JsonValue]) -> Result<ImportTable> {
    let mut flattened: Vec<BTreeMap<String, RawCell>> = Vec::with_capacity(records.len());
    let mut headers: Vec<String> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();

    for rec in records {
        let mut row_map = BTreeMap::new();
        flatten_json_value("", rec, &mut row_map);
        for k in row_map.keys() {
            if !seen.contains_key(k) {
                seen.insert(k.clone(), headers.len());
                headers.push(k.clone());
            }
        }
        flattened.push(row_map);
    }

    let mut rows: Vec<Vec<RawCell>> = Vec::with_capacity(flattened.len());
    for map in flattened {
        let mut r = vec![RawCell::Empty; headers.len()];
        for (k, v) in map {
            if let Some(&ci) = seen.get(&k) {
                r[ci] = v;
            }
        }
        rows.push(r);
    }

    let mut warnings = Vec::new();
    let df = build_dataframe_from_rows(&headers, &rows, &mut warnings)?;
    Ok(ImportTable {
        name: name.to_string(),
        df,
        header_row_1based: 1,
        warnings,
    })
}

/// Reads a JSON file (array of objects, object containing an array, or single object) and flattens nested keys.
pub fn read_json_file(path: &Path) -> Result<ImportTable> {
    let raw = std::fs::read_to_string(path).with_context(|| format!("Cannot read {}", path.display()))?;
    let val: JsonValue = serde_json::from_str(&raw).context("Invalid JSON syntax")?;
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("json").to_string();
    let records = match val {
        JsonValue::Array(arr) => arr,
        JsonValue::Object(ref map) => {
            if let Some((_, JsonValue::Array(arr))) = map.iter().find(|(_, v)| v.is_array()) {
                arr.clone()
            } else {
                vec![val]
            }
        }
        _ => bail!("JSON root must be an array of objects or an object"),
    };
    json_records_to_table(&name, &records)
}

/// Reads a newline-delimited JSON (`.ndjson` / `.jsonl`) file and flattens nested keys.
pub fn read_ndjson_file(path: &Path) -> Result<ImportTable> {
    let raw = std::fs::read_to_string(path).with_context(|| format!("Cannot read {}", path.display()))?;
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("ndjson").to_string();
    let mut records = Vec::new();
    for (i, line) in raw.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let v: JsonValue = serde_json::from_str(t)
            .with_context(|| format!("Invalid JSON on line {}", i + 1))?;
        records.push(v);
    }
    json_records_to_table(&name, &records)
}

// ----------------------------------------------------------------------------- HTML tables

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        if rest.get(..2).is_some_and(|t| t.eq_ignore_ascii_case("br")) {
            out.push(' ');
        }
        rest = rest.find('>').map_or("", |gt| &rest[gt + 1..]);
    }
    out.push_str(rest);
    unescape_xml(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first of `tags` in `lower` from `from` on, else its end.
fn first_tag(lower: &str, tags: &[&str], from: usize) -> usize {
    tags.iter().filter_map(|t| lower[from..].find(t)).min().map_or(lower.len(), |p| from + p)
}

/// How many columns (or rows) a cell takes: `colspan="2"`, `rowspan=2`.
fn span_of(tag: &str, key: &str) -> usize {
    let after = tag.find(key).map(|p| tag[p + key.len()..].trim_start()).and_then(|t| t.strip_prefix('='));
    let digits: String = after.unwrap_or("").trim_start().trim_start_matches(['"', '\'']).chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<usize>().unwrap_or(1).clamp(1, 1_000)
}

/// Extracts every `<table>` from an HTML document into typed `ImportTable`s. A cell over several columns or rows has its text in
/// the first one and leaves the others empty, so the cells after it stay under their own heading.
pub fn read_html_tables(html: &str) -> Result<Vec<ImportTable>> {
    // the same text with small letters, made once: the places in both are the same
    let lower = html.to_ascii_lowercase();
    let mut tables = Vec::new();
    let mut pos = 0usize;
    while let Some(ts) = lower[pos..].find("<table").map(|p| pos + p) {
        let te = first_tag(&lower, &["</table"], ts);
        let low = &lower[ts..te];
        let block = &html[ts..te];
        let mut parsed_rows: Vec<Vec<String>> = Vec::new();
        // for each column: how many more rows a cell above it covers
        let mut covered: Vec<usize> = Vec::new();
        let mut at = first_tag(low, &["<tr"], 0);
        while at < low.len() {
            // the closing tags may be left out
            let row_end = first_tag(low, &["</tr", "<tr"], at + 3);
            let row = &low[..row_end];
            let mut cells: Vec<String> = Vec::new();
            let mut c = first_tag(row, &["<td", "<th"], at + 3);
            while c < row.len() {
                let Some(gt) = row[c..].find('>').map(|p| c + p) else { break };
                let end = first_tag(row, &["</td", "</th", "<td", "<th"], gt + 1);
                while covered.get(cells.len()).is_some_and(|n| *n > 0) {
                    covered[cells.len()] -= 1;
                    cells.push(String::new());
                }
                let (wide, high) = (span_of(&row[c..gt], "colspan"), span_of(&row[c..gt], "rowspan"));
                for k in 0..wide {
                    if covered.len() <= cells.len() {
                        covered.resize(cells.len() + 1, 0);
                    }
                    covered[cells.len()] = high - 1;
                    cells.push(if k == 0 { strip_html_tags(&block[gt + 1..end]) } else { String::new() });
                }
                c = first_tag(row, &["<td", "<th"], end);
            }
            if !cells.is_empty() {
                for n in covered.iter_mut().skip(cells.len()) {
                    *n = n.saturating_sub(1);
                }
                parsed_rows.push(cells);
            }
            at = first_tag(low, &["<tr"], row_end);
        }

        if !parsed_rows.is_empty() {
            let max_c = parsed_rows.iter().map(|r| r.len()).max().unwrap_or(0);
            let mut headers = parsed_rows[0].clone();
            headers.resize(max_c, String::new());
            let data_rows: Vec<Vec<RawCell>> = parsed_rows[1..].iter().map(|r| r.iter().map(|c| cell_of(c)).collect()).collect();
            let mut warnings = Vec::new();
            let df = build_dataframe_from_rows(&headers, &data_rows, &mut warnings)?;
            tables.push(ImportTable {
                name: format!("Table {}", tables.len() + 1),
                df,
                header_row_1based: 1,
                warnings,
            });
        }
        pos = te;
        if pos < lower.len() {
            pos += "</table".len();
        }
    }
    Ok(tables)
}

// ----------------------------------------------------------------------------- Clipboard paste

/// The cells of a pasted text. Quotes hold a cell together only when they are around the whole cell, as Excel writes a cell with a
/// line break or the separator in it; a quote inside a cell (5" pipe) is part of its text.
fn split_pasted(text: &str, delim: char) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = vec![Vec::new()];
    let mut rest = text;
    loop {
        let (cell, after) = quoted_cell(rest, delim).unwrap_or_else(|| {
            let end = rest.find([delim, '\n']).unwrap_or(rest.len());
            (rest[..end].trim().to_string(), &rest[end..])
        });
        if let Some(row) = rows.last_mut() {
            row.push(cell);
        }
        let mut next = after.chars();
        match next.next() {
            None => break,
            Some('\n') => rows.push(Vec::new()),
            Some(_) => {}
        }
        rest = next.as_str();
    }
    rows.retain(|r| r.iter().any(|c| !c.is_empty()));
    rows
}

/// The cell in quotes at the start of `rest` ("" is one quote) and what follows it; `None` when the cell is not in quotes.
fn quoted_cell(rest: &str, delim: char) -> Option<(String, &str)> {
    let mut left = rest.strip_prefix('"')?;
    let mut cell = String::new();
    loop {
        let q = left.find('"')?;
        cell.push_str(&left[..q]);
        left = &left[q + 1..];
        if let Some(more) = left.strip_prefix('"') {
            cell.push('"');
            left = more;
            continue;
        }
        let left = left.trim_start_matches([' ', '\r']);
        return (left.is_empty() || left.starts_with([delim, '\n'])).then(|| (cell.trim().to_string(), left));
    }
}

/// Parses tabular text copied from Excel, Google Sheets, or a CSV/pipe table.
pub fn parse_clipboard_table(text: &str) -> Result<ImportTable> {
    let Some(first) = text.lines().find(|l| !l.trim().is_empty()) else {
        bail!("Clipboard text is empty");
    };
    let delim = ['\t', ',', ';', '|']
        .into_iter()
        .max_by_key(|&d| first.matches(d).count())
        .filter(|&d| first.matches(d).count() > 0)
        .unwrap_or('\t');

    let mut rows = split_pasted(text, delim).into_iter();
    let headers = rows.next().unwrap_or_default();
    let data_rows: Vec<Vec<RawCell>> = rows.map(|r| r.iter().map(|c| cell_of(c)).collect()).collect();
    if let Some(n) = data_rows.iter().position(|r| r.iter().skip(headers.len()).any(|c| !c.is_empty())) {
        bail!("Row {} of the pasted text has more cells than the first row, which names the columns. Copy the table again with its heading row.", n + 1);
    }

    let mut warnings = Vec::new();
    let df = build_dataframe_from_rows(&headers, &data_rows, &mut warnings)?;
    Ok(ImportTable {
        name: "Clipboard".into(),
        df,
        header_row_1based: 1,
        warnings,
    })
}

// ----------------------------------------------------------------------------- Folder append

const SOURCE_FILE: &str = "_source_file";

/// A CSV of a folder, every column as text, read with its own separator, title lines and encoding.
fn read_csv_as_text(path: &Path) -> Result<DataFrame> {
    let mut config = crate::engine::auto_detect_smart_schema(path)?;
    for c in config.columns.iter_mut() {
        c.dtype = crate::models::ColDataType::Utf8;
    }
    let temp = std::env::temp_dir().join(format!("{}_folder_{}", crate::edition::APP_NAME.to_lowercase(), std::process::id()));
    std::fs::create_dir_all(&temp).with_context(|| format!("The folder {} could not be made", temp.display()))?;
    let df = crate::engine::build_lazy_pipeline(path, false, &config, &temp).and_then(|lf| Ok(lf.collect()?));
    let _ = std::fs::remove_dir_all(&temp);
    df
}

/// Makes a column of the CSV files a number column when every value in all of them is a plain number, so that one file's account
/// numbers never lose their zeros and all files agree.
fn number_csv_columns(frames: &mut [DataFrame], from_csv: &[usize]) -> Result<()> {
    let mut names: Vec<String> = Vec::new();
    for i in from_csv {
        for n in frames[*i].get_column_names() {
            if n.as_str() != SOURCE_FILE && !names.iter().any(|m| m == n.as_str()) {
                names.push(n.to_string());
            }
        }
    }
    for name in names {
        let (mut any, mut numbers) = (false, true);
        for i in from_csv {
            let Ok(c) = frames[*i].column(&name) else { continue };
            for v in c.str()?.into_iter().flatten().filter(|v| !v.trim().is_empty()) {
                any = true;
                numbers &= plain_number(v).is_some();
            }
        }
        let others = |t: &DataType| frames.iter().enumerate().any(|(i, f)| !from_csv.contains(&i) && f.column(&name).is_ok_and(|c| c.dtype() == t));
        // a column with no value at all takes the type it has in the other files
        if (any && !numbers) || (!any && !others(&DataType::Float64)) {
            continue;
        }
        for i in from_csv {
            let Ok(c) = frames[*i].column(&name) else { continue };
            let values: Vec<Option<f64>> = c.str()?.into_iter().map(|v| v.and_then(plain_number)).collect();
            frames[*i].with_column(Series::new(name.as_str().into(), values))?;
        }
    }
    Ok(())
}

/// The table a page is opened for: the one with the most cells, and how many tables there are.
pub fn largest_table(tables: Vec<ImportTable>) -> Option<(ImportTable, usize)> {
    let n = tables.len();
    tables.into_iter().rev().max_by_key(|t| t.df.height() * t.df.width()).map(|t| (t, n))
}

/// Walks `dir` deterministically, loads supported files (`.csv`, `.parquet`, `.xlsx`, `.json`, `.ndjson`),
/// attaches a `_source_file` column, and diagonally concatenates them into one `DataFrame`.
pub fn append_folder_tables(dir: &Path) -> Result<FolderAppendReport> {
    let mut paths: Vec<PathBuf> = walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect();
    paths.sort();

    let mut frames: Vec<DataFrame> = Vec::new();
    let mut from_csv: Vec<usize> = Vec::new();
    let mut files_loaded = Vec::new();
    let mut warnings = Vec::new();

    for p in paths {
        let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let loaded: Result<DataFrame> = match ext.as_str() {
            "csv" => read_csv_as_text(&p).inspect(|_| from_csv.push(frames.len())),
            "parquet" => std::fs::File::open(&p)
                .map_err(|e| anyhow!("{e}"))
                .and_then(|f| ParquetReader::new(f).finish().map_err(|e| anyhow!("{e}"))),
            "xlsx" => read_xlsx_sheet(&p, None).map(|mut t| {
                warnings.append(&mut t.warnings);
                t.df
            }),
            "json" => read_json_file(&p).map(|mut t| {
                warnings.append(&mut t.warnings);
                t.df
            }),
            "ndjson" | "jsonl" => read_ndjson_file(&p).map(|mut t| {
                warnings.append(&mut t.warnings);
                t.df
            }),
            _ => continue,
        };

        match loaded {
            Ok(mut df) => {
                let src_col = Series::new(SOURCE_FILE.into(), vec![fname.as_str(); df.height()]);
                let _ = df.with_column(src_col);
                frames.push(df);
                files_loaded.push(fname);
            }
            Err(e) => {
                warnings.push(ImportWarning::SkippedFile {
                    file: fname,
                    reason: format!("{e}"),
                });
            }
        }
    }

    if frames.is_empty() {
        bail!("No supported data files found in {}", dir.display());
    }

    number_csv_columns(&mut frames, &from_csv)?;
    let lfs: Vec<LazyFrame> = frames.into_iter().map(|d| d.lazy()).collect();
    let combined = concat(
        lfs,
        UnionArgs {
            diagonal: true,
            ..Default::default()
        },
    )?
    .collect()?;

    Ok(FolderAppendReport {
        df: combined,
        files_loaded,
        warnings,
    })
}

// ----------------------------------------------------------------------------- Locale-neutral date detection

/// Detects ISO (`YYYY-MM-DD`), `DD-MMM-YYYY`, `DD/MM/YYYY`, or `MM/DD/YYYY` across `samples`.
/// Refuses to guess and returns `DateFormatGuess::Ambiguous` whenever slash dates never exceed 12.
pub fn detect_date_format(samples: &[&str]) -> DateFormatGuess {
    let mut iso = 0usize;
    let mut dmy_mon = 0usize;
    let mut slash = 0usize;
    let mut first_gt_12 = false;
    let mut second_gt_12 = false;

    for raw in samples {
        let s = raw.trim();
        if s.is_empty() {
            continue;
        }
        let dash: Vec<&str> = s.split('-').collect();
        if dash.len() == 3 {
            if dash[0].len() == 4 && dash[0].chars().all(|c| c.is_ascii_digit()) {
                iso += 1;
                continue;
            }
            if dash[1].len() == 3 && dash[1].chars().all(|c| c.is_ascii_alphabetic()) {
                dmy_mon += 1;
                continue;
            }
        }
        let sl: Vec<&str> = s.split('/').collect();
        if sl.len() == 3 {
            if let (Ok(a), Ok(b), Ok(y)) = (sl[0].parse::<u32>(), sl[1].parse::<u32>(), sl[2].parse::<u32>()) {
                if y >= 1900 && y <= 2200 {
                    slash += 1;
                    if a > 12 {
                        first_gt_12 = true;
                    }
                    if b > 12 {
                        second_gt_12 = true;
                    }
                }
            }
        }
    }

    if iso > 0 && slash == 0 && dmy_mon == 0 {
        DateFormatGuess::IsoYmd
    } else if dmy_mon > 0 && slash == 0 && iso == 0 {
        DateFormatGuess::DmyDashMonth
    } else if slash > 0 && iso == 0 && dmy_mon == 0 {
        match (first_gt_12, second_gt_12) {
            (true, false) => DateFormatGuess::DmySlash,
            (false, true) => DateFormatGuess::MdySlash,
            _ => DateFormatGuess::Ambiguous,
        }
    } else if iso + dmy_mon + slash == 0 {
        DateFormatGuess::None
    } else {
        DateFormatGuess::Ambiguous
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExcelTemporalKind {
    Date,
    Time,
    DateTime,
}

/// Detects whether `xl/workbook.xml` enables the 1904 date system (`<workbookPr date1904="1"/>` or `"true"`).
fn detect_xlsx_1904_system(workbook_xml: &str) -> bool {
    let mut rest = workbook_xml;
    while let Some(pos) = rest.find("<workbookPr") {
        let after = &rest[pos..];
        let Some(end) = after.find('>') else { break };
        let tag = &after[..end + 1];
        if let Some(val) = attr_val(tag, "date1904") {
            let v = val.trim();
            if v == "1" || v.eq_ignore_ascii_case("true") {
                return true;
            }
        }
        rest = &after[end + 1..];
    }
    false
}

/// Strips quoted literals (`"..."`), escaped chars (`\x`, `_x`, `*x`), and non-elapsed bracketed
/// sections (`[Red]`, `[$-409]`, `[>=100]`) from an Excel custom `formatCode` before checking
/// for temporal tokens.
fn classify_custom_numfmt(raw_code: &str) -> Option<ExcelTemporalKind> {
    let code = unescape_xml(raw_code);
    let mut cleaned = String::with_capacity(code.len());
    let mut chars = code.chars().peekable();
    let mut in_quotes = false;
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                in_quotes = false;
            }
            continue;
        }
        match ch {
            '"' => in_quotes = true,
            '\\' | '_' | '*' => {
                // Skip escaped literal, spacing char, or fill char.
                let _ = chars.next();
            }
            '[' => {
                let mut bracket = String::new();
                for bc in chars.by_ref() {
                    if bc == ']' {
                        break;
                    }
                    bracket.push(bc);
                }
                let bl = bracket.trim().to_ascii_lowercase();
                if matches!(bl.as_str(), "h" | "hh" | "m" | "mm" | "s" | "ss") {
                    cleaned.push_str(&bl);
                }
            }
            _ => cleaned.push(ch.to_ascii_lowercase()),
        }
    }

    // Formats with numeric/currency/percent placeholders outside quotes/brackets are numbers, not dates.
    if cleaned.contains('#') || cleaned.contains('?') || cleaned.contains('%') || cleaned.contains('$') {
        return None;
    }

    let has_date = cleaned.contains('y') || cleaned.contains('d');
    let has_time = cleaned.contains('h')
        || cleaned.contains('s')
        || cleaned.contains("am/pm")
        || cleaned.contains("a/p");

    match (has_date, has_time) {
        (true, true) => Some(ExcelTemporalKind::DateTime),
        (true, false) => Some(ExcelTemporalKind::Date),
        (false, true) => Some(ExcelTemporalKind::Time),
        (false, false) => None,
    }
}

/// Parses `xl/styles.xml` and returns the 0-based `<cellXfs>` indices whose number format
/// represents an Excel Date, Time, or DateTime.
fn parse_temporal_style_indices(styles_xml: &str) -> HashMap<usize, ExcelTemporalKind> {
    let mut custom_temporal_ids: HashMap<u32, ExcelTemporalKind> = HashMap::new();
    let mut rest = styles_xml;
    // the formats of conditional formatting come later in the file, with numbers of their own
    let end_of_formats = styles_xml.find("</numFmts>").unwrap_or(styles_xml.len());
    while let Some(pos) = rest.find("<numFmt ").filter(|p| styles_xml.len() - rest.len() + p < end_of_formats) {
        let after = &rest[pos..];
        let Some(end) = after.find('>') else { break };
        let tag = &after[..end + 1];
        if let (Some(id_s), Some(code)) = (attr_val(tag, "numFmtId"), attr_val(tag, "formatCode")) {
            if let Ok(id) = id_s.parse::<u32>() {
                if let Some(kind) = classify_custom_numfmt(code) {
                    custom_temporal_ids.insert(id, kind);
                }
            }
        }
        rest = &after[end + 1..];
    }

    let mut temporal_xfs = HashMap::new();
    let Some(xfs_start) = styles_xml.find("<cellXfs") else {
        return temporal_xfs;
    };
    let Some(xfs_end) = styles_xml[xfs_start..].find("</cellXfs>") else {
        return temporal_xfs;
    };
    let block = &styles_xml[xfs_start..xfs_start + xfs_end];
    let mut idx = 0usize;
    let mut cur = block;
    while let Some(pos) = cur.find("<xf ") {
        let after = &cur[pos..];
        let Some(end) = after.find('>') else { break };
        let tag = &after[..end + 1];
        if let Some(id_s) = attr_val(tag, "numFmtId") {
            if let Ok(id) = id_s.parse::<u32>() {
                let kind = match id {
                    14..=17 => Some(ExcelTemporalKind::Date),
                    18..=21 | 45..=47 => Some(ExcelTemporalKind::Time),
                    22 => Some(ExcelTemporalKind::DateTime),
                    _ => custom_temporal_ids.get(&id).copied(),
                };
                if let Some(k) = kind {
                    temporal_xfs.insert(idx, k);
                }
            }
        }
        idx += 1;
        cur = &after[end + 1..];
    }
    temporal_xfs
}

/// Converts an Excel serial value to ISO date (`YYYY-MM-DD`), time (`HH:MM:SS`), or
/// date-time (`YYYY-MM-DD HH:MM:SS`), supporting both the 1900 and 1904 date systems.
fn excel_serial_to_iso_temporal(serial: f64, kind: ExcelTemporalKind, use_1904: bool) -> Option<String> {
    if !serial.is_finite() {
        return None;
    }
    match kind {
        ExcelTemporalKind::Time => {
            if serial < 0.0 {
                return None;
            }
            let total_secs = ((serial.fract() * 86_400.0).round() as i64).rem_euclid(86_400);
            Some(format!(
                "{:02}:{:02}:{:02}",
                total_secs / 3600,
                (total_secs % 3600) / 60,
                total_secs % 60
            ))
        }
        ExcelTemporalKind::Date | ExcelTemporalKind::DateTime => {
            let min_serial = if use_1904 { 0.0 } else { 1.0 };
            if serial < min_serial || serial > 2_958_465.0 {
                return None;
            }
            let epoch = if use_1904 {
                chrono::NaiveDate::from_ymd_opt(1904, 1, 1)?
            } else {
                chrono::NaiveDate::from_ymd_opt(1899, 12, 30)?
            };
            let mut days = serial.floor() as i64;
            let mut secs = ((serial - serial.floor()) * 86_400.0).round() as i64;
            if secs >= 86_400 {
                days += 1;
                secs -= 86_400;
            }
            let date = epoch.checked_add_signed(chrono::Duration::days(days))?;
            if kind == ExcelTemporalKind::DateTime || secs > 0 {
                Some(format!(
                    "{} {:02}:{:02}:{:02}",
                    date.format("%Y-%m-%d"),
                    secs / 3600,
                    (secs % 3600) / 60,
                    secs % 60
                ))
            } else {
                Some(date.format("%Y-%m-%d").to_string())
            }
        }
    }
}

/// Converts an Excel 1900-system serial date number (e.g. `46000.0`) to ISO `YYYY-MM-DD`
/// (or `YYYY-MM-DD HH:MM:SS` if it includes a fractional time part).
pub fn excel_serial_to_iso_date(serial: f64) -> Option<String> {
    excel_serial_to_iso_temporal(serial, ExcelTemporalKind::Date, false)
}

/// Converts an Excel 1904-system serial date number to ISO `YYYY-MM-DD` (or with time).
pub fn excel_serial_to_iso_date_1904(serial: f64) -> Option<String> {
    excel_serial_to_iso_temporal(serial, ExcelTemporalKind::Date, true)
}
