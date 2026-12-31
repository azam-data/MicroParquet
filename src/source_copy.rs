//! One working copy of each opened text file (CSV), so the screen reads the file itself once.
//!
//! A CSV has to be read whole and typed again for every chart, tile, sort or summary. The first job of the screen that needs a
//! big one writes its typed rows, before any step, as a Parquet file in this run's folder (`fast_copies`, deleted when the app
//! closes); every later job reads from it only the columns it needs. The rows, their order and their types are the ones
//! `build_lazy_pipeline` gives, so the steps and the numbers after it are the same.
//!
//! Only the screen's own jobs use it (`fast_rows::on_screen`). Exports, packs and batch runs read the files. A changed file has
//! another size or time, so its old copy is never used. When a copy cannot be written the file is read as before.

use crate::models::*;
use anyhow::{Context, Result};
use polars::prelude::*;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// Files smaller than this are read as they are: that takes no longer than the eye notices.
pub const SMALL: u64 = 4 << 20;
/// The limit in force; the tests lower it to copy a small table.
#[doc(hidden)]
pub static SMALL_NOW: AtomicU64 = AtomicU64::new(SMALL);

thread_local! {
    /// Only copies that are there already are used; none is written.
    static NO_NEW: Cell<bool> = const { Cell::new(false) };
    /// The copies the job that is running reads. They are not deleted to make room for another.
    static IN_USE: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// Sources whose copy could not be written; they are read from the file.
static FAILED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Puts the setting back when it is dropped.
#[must_use]
pub struct NewCopies(bool);

impl Drop for NewCopies {
    fn drop(&mut self) {
        NO_NEW.with(|c| c.set(self.0));
    }
}

/// While a file is being opened its table is shown first; the copy is written by the job after it.
pub fn no_new_copies() -> NewCopies {
    NewCopies(NO_NEW.with(|c| c.replace(true)))
}

/// A pivot needs its rows kept, also while its project is being opened.
pub(crate) fn new_copies() -> NewCopies {
    NewCopies(NO_NEW.with(|c| c.replace(false)))
}

pub(crate) fn note_use(copy: &Path) {
    // the time says when it was last read
    let _ = std::fs::File::options().append(true).open(copy).and_then(|f| f.set_modified(std::time::SystemTime::now()));
    IN_USE.with(|u| {
        let mut u = u.borrow_mut();
        if !u.iter().any(|p| p == copy) {
            u.push(copy.to_path_buf());
        }
    });
}

/// The job has ended: its copies may go.
pub(crate) fn job_ended() {
    IN_USE.with(|u| u.borrow_mut().clear());
}

/// True for a source with a big text file in it. A Parquet file is as fast to read as a copy.
fn wants_copy(source: &TabSource) -> bool {
    let text: Vec<&PathBuf> = match source {
        TabSource::SingleFile { path, is_parquet: false, .. } => vec![path],
        TabSource::VerticalStack { files, .. } => files.iter().filter(|f| !f.1).map(|f| &f.0).collect(),
        _ => return false,
    };
    let size: u64 = text.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
    !text.is_empty() && size >= SMALL_NOW.load(Ordering::Relaxed)
}

/// The copy of a source when there is one.
pub(crate) fn existing(source: &TabSource, temp_dir: &Path) -> Option<PathBuf> {
    if !wants_copy(source) {
        return None;
    }
    let key = crate::fast_rows::key_of(source, &[]).ok()?;
    Some(crate::fast_copies::folder(temp_dir).ok()?.join(format!("{key}.parquet"))).filter(|p| p.is_file())
}

/// The rows of a source, before any step, from its copy. `None` when the file itself is to be read: the screen does not ask, the
/// file is small, or the copy could not be made (reading the file then says what is wrong with it).
pub fn rows_of(source: &TabSource, temp_dir: &Path) -> Option<LazyFrame> {
    // a table of an opened viewer file has no file of its own
    if let Some(rows) = crate::viewer_file::tables::of(source) {
        return Some(rows);
    }
    if !crate::fast_rows::is_on_screen() || !wants_copy(source) {
        return None;
    }
    let key = crate::fast_rows::key_of(source, &[]).ok()?;
    let copy = crate::fast_copies::folder(temp_dir).ok()?.join(format!("{key}.parquet"));
    if !copy.is_file() {
        let failed = || FAILED.lock().unwrap_or_else(|e| e.into_inner());
        if NO_NEW.with(|c| c.get()) || failed().contains(&key) {
            return None;
        }
        let made = {
            // the copy is made from the file
            let _file = crate::fast_rows::off_screen();
            write_as(&copy, |part| {
                let ctx = crate::jobs::JobCtx::inert();
                match crate::fast_convert::source_to_parquet(source, &[], temp_dir, ParquetDialect::PowerBiSnappy, part, &ctx)? {
                    Some(_) => Ok(()),
                    None => write_rows(crate::engine::compile_tab_lazy(source, &[], temp_dir)?, part),
                }
            })
        };
        if made.is_err() {
            failed().push(key);
            return None;
        }
    }
    note_use(&copy);
    // without the row groups' lowest and highest values: every row is looked at, as in the file
    LazyFrame::scan_parquet(&copy, ScanArgsParquet { use_statistics: false, ..Default::default() }).ok()
}

/// One copy is written at a time: two jobs that need the same table must not both write it.
static WRITING: Mutex<()> = Mutex::new(());

/// Writes rows as a copy, under another name until it is whole.
pub(crate) fn write(lf: LazyFrame, copy: &Path) -> Result<()> {
    write_as(copy, |part| write_rows(lf, part))
}

fn write_rows(lf: LazyFrame, part: &Path) -> Result<()> {
    crate::engine::export_to_parquet(lf, part, ParquetDialect::PowerBiSnappy, crate::engine::ExportMode::Auto).map(|_| ())
}

fn write_as(copy: &Path, rows_to: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    if copy.is_file() {
        return Ok(());
    }
    if let Some(folder) = copy.parent() {
        IN_USE.with(|u| crate::fast_copies::make_room(folder, &u.borrow()));
    }
    let part = copy.with_extension(format!("part{}", std::process::id()));
    let written = rows_to(&part).and_then(|_| std::fs::rename(&part, copy).context("The copy could not be named"));
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}
