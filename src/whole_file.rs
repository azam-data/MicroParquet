//! Saving a file so that it is always whole: the new contents are written beside it and handed to the disk before they take its place.
//! A power cut, a full disk or a pulled USB stick then leaves the old file, never half of the new one.

use anyhow::Context;
use std::io::{Result, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// Writes `contents` and waits until the disk has them. For a file that is given its real name afterwards.
pub fn write_through(path: &Path, contents: impl AsRef<[u8]>) -> Result<()> {
    let mut f = std::fs::File::create(path)?;
    f.write_all(contents.as_ref())?;
    f.sync_all()
}

/// Puts `contents` in the place of the file `path`. If that fails the old file is as it was.
pub fn save(path: &Path, contents: impl AsRef<[u8]>) -> Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let beside = path.with_file_name(format!(".{name}.{}-{}.part", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let done = write_through(&beside, contents).and_then(|_| std::fs::rename(&beside, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    done
}

/// The saved entries of a list that a new one is added to. No file yet: an empty list. A file that is there but cannot be read is an
/// error, so that saving the new entry does not wipe the old ones.
pub fn read_list<T: serde::de::DeserializeOwned>(path: &Path) -> anyhow::Result<Vec<T>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let damaged = || format!("{} is there but cannot be read, so nothing was saved (saving would wipe what it holds). Put it right or move it away, then save again", path.display());
    let text = std::fs::read_to_string(path).with_context(damaged)?;
    serde_json::from_str(&text).with_context(damaged)
}
