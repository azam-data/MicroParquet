//! The file itself: a zip in memory with one page of settings and the tables, locked with the password. It is never written unlocked.

use super::crypt::{self, LockError};
use super::held::{HeldItem, SavedItem};
use crate::dashboard::Dashboard;
use anyhow::{anyhow, bail, Context, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::Arc;

/// Raised when what is inside changes. A newer file is refused with "Update the app".
pub const FORMAT: u32 = 1;

/// The endings: MicroParquet's and Pivotry's. Each app opens both.
pub const ENDINGS: [&str; 2] = ["mpview", "pvview"];

pub fn ending() -> &'static str {
    if crate::edition::HAS_BANKING { ENDINGS[0] } else { ENDINGS[1] }
}

pub fn is_viewer_file(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| ENDINGS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

const MANIFEST: &str = "manifest.json";
/// The most a file may unpack to: a damaged one can't fill the memory.
const MOST_BYTES: u64 = 4 << 30;

/// The values of a page filter.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct FilterValues {
    pub values: Vec<String>,
    pub truncated: bool,
}

/// How the author's app shows numbers.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub currency: String,
    pub decimals: usize,
}

/// `format` alone, which every version of the app can read.
#[derive(Deserialize)]
struct Which {
    format: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Manifest {
    pub format: u32,
    /// The app and version that saved it.
    pub app: String,
    pub title: String,
    pub saved_at: String,
    /// The author lets the reader export.
    pub exports: bool,
    pub shown: Shown,
    pub dashboard: Dashboard,
    /// By page and item (`key`): the item, or why it is not in the file.
    pub items: BTreeMap<String, std::result::Result<SavedItem, String>>,
    /// By page and filter (`key`).
    pub filters: BTreeMap<String, FilterValues>,
    /// The names of the tables, in the order of their files.
    pub tables: Vec<String>,
}

/// The name of an item or a filter of a page.
pub fn key(page: &str, id: &str) -> String {
    format!("{page}/{id}")
}

/// What is in a file, made or opened.
#[derive(Clone, Debug)]
pub struct Pack {
    pub manifest: Manifest,
    pub tables: BTreeMap<String, DataFrame>,
}

impl Pack {
    /// The items ready to be worked out.
    pub fn items(&self) -> BTreeMap<String, std::result::Result<Arc<HeldItem>, String>> {
        let tables = Arc::new(self.tables.clone());
        self.manifest.items.iter().map(|(k, i)| (k.clone(), i.clone().map(|saved| Arc::new(HeldItem { mark: format!("{}|{k}", self.manifest.saved_at), saved, tables: tables.clone() })))).collect()
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut zip = ::zip::ZipWriter::new(Cursor::new(Vec::new()));
        let packed = ::zip::write::SimpleFileOptions::default().compression_method(::zip::CompressionMethod::Deflated);
        let stored = ::zip::write::SimpleFileOptions::default().compression_method(::zip::CompressionMethod::Stored);
        let mut manifest = self.manifest.clone();
        manifest.tables = self.tables.keys().cloned().collect();
        zip.start_file(MANIFEST, packed)?;
        zip.write_all(&serde_json::to_vec(&manifest)?)?;
        for (i, t) in self.tables.values().enumerate() {
            let mut bytes = Vec::new();
            let mut t = own_text(t)?;
            ParquetWriter::new(&mut bytes).with_compression(ParquetCompression::Zstd(None)).finish(&mut t).context("The totals could not be written")?;
            zip.start_file(format!("t{i}.parquet"), stored)?;
            zip.write_all(&bytes)?;
        }
        Ok(zip.finish()?.into_inner())
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Pack> {
        let damaged = || anyhow!(LockError::Damaged);
        let mut zip = ::zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| damaged())?;
        let mut left = MOST_BYTES;
        let mut read = |name: &str| -> Result<Vec<u8>> {
            let f = zip.by_name(name).map_err(|_| damaged())?;
            let mut out = Vec::new();
            f.take(left + 1).read_to_end(&mut out).map_err(|_| damaged())?;
            left = left.checked_sub(out.len() as u64).ok_or_else(damaged)?;
            Ok(out)
        };
        let text = read(MANIFEST)?;
        let which: Which = serde_json::from_slice(&text).map_err(|_| damaged())?;
        if which.format > FORMAT {
            bail!("This viewer file was made by a newer version of the app. Update the app, then open it again.");
        }
        let manifest: Manifest = serde_json::from_slice(&text).map_err(|_| damaged())?;
        let mut tables = BTreeMap::new();
        for (i, name) in manifest.tables.iter().enumerate() {
            let t = ParquetReader::new(Cursor::new(read(&format!("t{i}.parquet"))?)).finish().map_err(|_| damaged())?;
            tables.insert(name.clone(), t);
        }
        Ok(Pack { manifest, tables })
    }
}

/// The table with its texts copied out: a column made by grouping still points into the author's rows, under its blanks as well.
fn own_text(t: &DataFrame) -> Result<DataFrame> {
    let mut out = t.clone();
    for c in t.get_columns().iter().filter(|c| *c.dtype() == DataType::String) {
        let text: Vec<Option<&str>> = c.str()?.into_iter().collect();
        out.with_column(Series::new(c.name().clone(), text))?;
    }
    Ok(out)
}

/// Writes `inside` (a [`Pack::to_bytes`]) to `path`, locked. A file already there is replaced only when the new one is complete.
pub fn save(path: &Path, inside: &[u8], password: &str, ctx: &crate::jobs::JobCtx) -> Result<u64> {
    let locked = crypt::lock(inside, password)?;
    let write = |p: &Path| crate::whole_file::write_through(p, &locked).with_context(|| format!("'{}' could not be written. Check that the folder is there and that you may save in it.", path.display()));
    crate::jobs::write_atomic(path, ctx, write)?;
    Ok(locked.len() as u64)
}

/// Opens a file. A wrong password is a [`LockError::WrongPassword`] inside the error, so that the window can ask again.
pub fn open(path: &Path, password: &str) -> Result<Pack> {
    let bytes = std::fs::read(path).with_context(|| format!("'{}' could not be read. Check that the file is still there.", path.display()))?;
    if !crypt::is_locked(&bytes) {
        bail!(LockError::Damaged);
    }
    Pack::from_bytes(&crypt::unlock(&bytes, password)?)
}
