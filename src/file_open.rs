//! Reading a file that has no reader of its own in the engine (Excel, JSON, web page, a folder of tables) into the app's copy, on the
//! worker: a big workbook takes many seconds, and the window has to go on working meanwhile.

use crate::connectors::{self, ImportWarning, XlsxSheetInfo};
use crate::jobs::JobCtx;
use anyhow::{anyhow, Context, Result};
use polars::prelude::{DataFrame, ParquetWriter};
use std::path::{Path, PathBuf};

/// What is to be opened.
#[derive(Clone, Debug)]
pub enum OpenAsk {
    /// A workbook: its only sheet, or the list of its sheets to choose from.
    Workbook(PathBuf),
    /// One sheet, with the nickname given to it.
    Sheet { path: PathBuf, sheet: Option<String>, nick: Option<String> },
    /// JSON (also one record per line) or a web page, by the file's ending.
    Table(PathBuf),
    /// Every table of a folder, one under the other.
    Folder(PathBuf),
    /// Sheets read again into the copies the tabs already have.
    Again(AgainAsk),
}

/// A Refresh of the tab `tab`, whose sheets have to be read first.
#[derive(Clone, Debug, Default)]
pub struct AgainAsk {
    pub tab: u64,
    pub title: String,
    pub sheets: Vec<SheetCopy>,
    /// Refresh all: the sheets of every table, not only those of `tab`.
    pub all: bool,
}

#[derive(Clone, Debug)]
pub struct SheetCopy {
    pub origin: PathBuf,
    pub sheet: Option<String>,
    pub copy: PathBuf,
}

/// A table that was read and copied, ready to be shown.
#[derive(Clone, Debug)]
pub struct OpenedTable {
    pub label: String,
    pub copy: PathBuf,
    pub origin: Option<PathBuf>,
    pub sheet: Option<String>,
    pub nick: Option<String>,
    /// "Loaded '...'", without the full stop.
    pub message: String,
    pub warnings: Vec<ImportWarning>,
}

#[derive(Debug)]
pub enum OpenedFile {
    Choose(PathBuf, Vec<XlsxSheetInfo>),
    Table(OpenedTable),
    Again(AgainAsk),
}

impl OpenAsk {
    /// The job's name in the status bar.
    pub fn title(&self) -> String {
        let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match self {
            OpenAsk::Workbook(p) | OpenAsk::Table(p) | OpenAsk::Folder(p) | OpenAsk::Sheet { path: p, .. } => format!("Opening {}", name(p)),
            OpenAsk::Again(a) => format!("Refreshing {}", a.title),
        }
    }
}

/// Reads what is asked for. An error is a whole sentence for the status bar.
pub fn read(ask: OpenAsk, temp_dir: &Path, ctx: &JobCtx) -> Result<OpenedFile> {
    match ask {
        OpenAsk::Workbook(path) => {
            let mut sheets = connectors::list_xlsx_sheets(&path).map_err(excel_failed)?;
            if sheets.len() > 1 {
                return Ok(OpenedFile::Choose(path, sheets));
            }
            let sheet = sheets.pop().map(|s| s.name);
            read_sheet(path, sheet, None, temp_dir, ctx)
        }
        OpenAsk::Sheet { path, sheet, nick } => read_sheet(path, sheet, nick, temp_dir, ctx),
        OpenAsk::Table(path) => read_table(path, temp_dir, ctx),
        OpenAsk::Folder(dir) => read_folder(&dir, temp_dir, ctx),
        OpenAsk::Again(again) => {
            for s in &again.sheets {
                read_again(s, ctx).map_err(|e| told(e, |e| format!("Could not refresh '{}': {e:#}", again.title)))?;
            }
            Ok(OpenedFile::Again(again))
        }
    }
}

/// The error in the app's words; "stopped by the person" stays what it is.
fn told(e: anyhow::Error, say: impl FnOnce(&anyhow::Error) -> String) -> anyhow::Error {
    if e.downcast_ref::<crate::jobs::Cancelled>().is_some() {
        e
    } else {
        anyhow!(say(&e))
    }
}

fn excel_failed(e: anyhow::Error) -> anyhow::Error {
    told(e, |e| format!("Excel import failed: {e:#}"))
}

fn stem(p: &Path, otherwise: &str) -> String {
    p.file_stem().and_then(|s| s.to_str()).unwrap_or(otherwise).to_string()
}

fn with_warnings(message: String, warnings: &[ImportWarning]) -> String {
    if warnings.is_empty() {
        message
    } else {
        format!("{message} ({} warning(s))", warnings.len())
    }
}

fn read_sheet(path: PathBuf, sheet: Option<String>, nick: Option<String>, temp_dir: &Path, ctx: &JobCtx) -> Result<OpenedFile> {
    let table = connectors::read_xlsx_sheet_ctx(&path, sheet.as_deref(), ctx).map_err(excel_failed)?;
    let stem = stem(&path, "excel_sheet");
    let label = match sheet.as_deref() {
        Some(s) if !s.is_empty() && !s.eq_ignore_ascii_case("Sheet1") => format!("{stem} — {s}"),
        _ => stem,
    };
    ctx.set_progress(format!("Keeping {label}…"), None);
    let copy = write_copy(&label, table.df, temp_dir)?;
    let message = with_warnings(format!("Loaded Excel '{label}'"), &table.warnings);
    Ok(OpenedFile::Table(OpenedTable { label, copy, origin: Some(path), sheet: Some(table.name), nick, message, warnings: table.warnings }))
}

fn read_table(path: PathBuf, temp_dir: &Path, ctx: &JobCtx) -> Result<OpenedFile> {
    let ending = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mut of_tables = 1;
    let read = match ending.as_str() {
        "json" => connectors::read_json_file(&path),
        "ndjson" | "jsonl" => connectors::read_ndjson_file(&path),
        _ => std::fs::read_to_string(&path).map_err(|e| anyhow!(e)).and_then(|html| connectors::read_html_tables(&html)).and_then(|v| {
            let (table, n) = connectors::largest_table(v).context("there is no table in this web page")?;
            of_tables = n;
            Ok(table)
        }),
    };
    let table = read.map_err(|e| anyhow!("Could not import {}: {e:#}", path.display()))?;
    ctx.check()?;
    let label = stem(&path, "imported_table");
    let copy = write_copy(&label, table.df, temp_dir)?;
    let said = if of_tables > 1 { format!("Loaded '{label}', the largest of {of_tables} tables") } else { format!("Loaded '{label}'") };
    let message = with_warnings(said, &table.warnings);
    Ok(OpenedFile::Table(OpenedTable { label, copy, origin: Some(path), sheet: None, nick: None, message, warnings: table.warnings }))
}

fn read_folder(dir: &Path, temp_dir: &Path, ctx: &JobCtx) -> Result<OpenedFile> {
    let done = connectors::append_folder_tables(dir).map_err(|e| anyhow!("Folder append failed: {e:#}"))?;
    ctx.check()?;
    let label = dir.file_name().and_then(|s| s.to_str()).unwrap_or("folder_append").to_string();
    let copy = write_copy(&label, done.df, temp_dir)?;
    let message = format!("Appended {} file(s) from {}", done.files_loaded.len(), dir.display());
    Ok(OpenedFile::Table(OpenedTable { label, copy, origin: None, sheet: None, nick: None, message, warnings: done.warnings }))
}

/// Reads the sheet again and puts it in the place of the copy. The old copy stays if anything fails.
fn read_again(s: &SheetCopy, ctx: &JobCtx) -> Result<()> {
    let table = connectors::read_xlsx_sheet_ctx(&s.origin, s.sheet.as_deref(), ctx)?;
    let next = s.copy.with_extension("parquet.new");
    write_rows(table.df, &next)
        .and_then(|_| std::fs::rename(&next, &s.copy).map_err(anyhow::Error::from))
        .map_err(|e| {
            let _ = std::fs::remove_file(&next);
            anyhow!("The new rows of {} could not be saved: {e:#}", s.origin.display())
        })
}

/// Writes a table that came from no file the engine reads into the app's own folder, under a name made from `name`.
pub fn write_copy(name: &str, mut df: DataFrame, temp_dir: &Path) -> Result<PathBuf> {
    let slug: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    let slug = match slug.trim_matches('_') {
        "" => "table",
        s => s,
    };
    crate::fast_copies::write_table(temp_dir, slug, &mut df)
}

fn write_rows(mut df: DataFrame, path: &Path) -> Result<()> {
    ParquetWriter::new(std::fs::File::create(path)?).finish(&mut df)?;
    Ok(())
}
