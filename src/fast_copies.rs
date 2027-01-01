//! Where the working copies of the opened files (`source_copy`) and of the pivots' tables (`fast_rows`) are on disk. They hold the user's data, so they last only as long as the app is open.
//!
//! Each run of the app has a folder of its own in the temp folder, with a file it keeps locked. Closing the app deletes the folder.
//! After a crash the system lets the lock go, so the next start knows that nobody uses that folder and deletes it. The folder of
//! another open window, or of the other app, is still locked and is left alone.

use anyhow::{bail, Context, Result};
use polars::prelude::{DataFrame, ParquetWriter};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

const NAME: &str = "pivotrows_";
const LOCK: &str = "in_use";
const TABLES: &str = "tables";
/// The most copies one run keeps.
const COPIES_MAX: usize = 12;
/// A folder that cannot be told to be free (no lock file yet, or a drive without locks) goes when it is this old.
const KEEP_FOR: Duration = Duration::from_secs(7 * 24 * 3600);

struct Run {
    temp_dir: PathBuf,
    folder: PathBuf,
    /// Held open, and so locked, until the app closes.
    _lock: File,
}

#[derive(Default)]
struct Runs {
    open: Vec<Run>,
    /// The app is closing: no copy is made any more.
    closed: Vec<PathBuf>,
}

static RUNS: Mutex<Runs> = Mutex::new(Runs { open: Vec::new(), closed: Vec::new() });

fn runs() -> MutexGuard<'static, Runs> {
    RUNS.lock().unwrap_or_else(|e| e.into_inner())
}

/// This run's folder, made now when there is none.
pub fn folder(temp_dir: &Path) -> Result<PathBuf> {
    let mut runs = runs();
    if runs.closed.iter().any(|d| d == temp_dir) {
        bail!("The app is closing.");
    }
    if let Some(r) = runs.open.iter().find(|r| r.temp_dir == temp_dir && r.folder.is_dir()) {
        return Ok(r.folder.clone());
    }
    runs.open.retain(|r| r.temp_dir != temp_dir);
    let run = new_run(temp_dir)?;
    let folder = run.folder.clone();
    runs.open.push(run);
    Ok(folder)
}

fn new_run(temp_dir: &Path) -> Result<Run> {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos();
    for n in 0..5 {
        let folder = temp_dir.join(format!("{NAME}{}_{now:x}_{n}", std::process::id()));
        std::fs::create_dir(&folder).with_context(|| format!("The folder {} could not be made", folder.display()))?;
        let path = folder.join(LOCK);
        let lock = File::create(&path).with_context(|| format!("The file {} could not be made", path.display()))?;
        // another window that is starting may have taken the new folder for a left one: then the next name is tried
        if !matches!(lock.try_lock(), Err(TryLockError::WouldBlock)) && path.is_file() {
            return Ok(Run { temp_dir: temp_dir.to_path_buf(), folder, _lock: lock });
        }
    }
    bail!("A folder for the working copies could not be made in {}", temp_dir.display())
}

/// Writes a table that is in no file the engine reads (an Excel sheet, a chart's numbers, a list of rows) for a tab to read, as
/// `<stem>_<process>_<number>.parquet` in this run's folder. Like the working copies it goes when the app closes.
pub fn write_table(temp_dir: &Path, stem: &str, df: &mut DataFrame) -> Result<PathBuf> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    std::fs::create_dir_all(temp_dir).with_context(|| format!("The folder {} could not be made", temp_dir.display()))?;
    // not among the working copies, which make room for each other
    let folder = folder(temp_dir)?.join(TABLES);
    let path = folder.join(format!("{stem}_{}_{}.parquet", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let written = std::fs::create_dir_all(&folder).map_err(anyhow::Error::from).and_then(|_| Ok(ParquetWriter::new(File::create(&path)?).finish(df)?));
    if written.is_err() {
        let _ = std::fs::remove_file(&path);
    }
    written.with_context(|| format!("The table could not be written to {}", path.display()))?;
    Ok(path)
}

/// Leaves room for one more copy: the ones read longest ago go, but none of `in_use`.
pub fn make_room(folder: &Path, in_use: &[PathBuf]) {
    let Ok(rd) = std::fs::read_dir(folder) else { return };
    let mut copies: Vec<(SystemTime, PathBuf)> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "parquet"))
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), e.path()))
        .collect();
    copies.sort();
    let extra = (copies.len() + 1).saturating_sub(COPIES_MAX);
    for (_, p) in copies.into_iter().take(extra).filter(|(_, p)| !in_use.contains(p)) {
        let _ = std::fs::remove_file(p);
    }
}

/// When the app closes: deletes this run's copies and makes no new ones. A copy still being written cannot be deleted on Windows; the
/// next start deletes it.
pub fn close(temp_dir: &Path) {
    let mut runs = runs();
    runs.closed.push(temp_dir.to_path_buf());
    let (mine, others) = std::mem::take(&mut runs.open).into_iter().partition(|r| r.temp_dir == temp_dir);
    runs.open = others;
    let mine: Vec<Run> = mine;
    for Run { folder, _lock, .. } in mine {
        // Windows does not delete a file that is open
        drop(_lock);
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// When the app starts: deletes what runs that ended without closing have left.
pub fn clean_left(temp_dir: &Path) {
    let Ok(rd) = std::fs::read_dir(temp_dir) else { return };
    let entries: Vec<_> = rd.flatten().collect();
    // versions up to 1.15 kept the tables of `write_table` in the temp folder itself, and never deleted them
    for e in entries.iter().filter(|e| is_old_table(&e.file_name().to_string_lossy()) && is_old(&e.path())) {
        let _ = std::fs::remove_file(e.path());
    }
    for e in entries.iter().filter(|e| e.file_name().to_string_lossy().starts_with(NAME)) {
        let p = e.path();
        if !p.is_dir() {
            // a copy of a test version, which kept them side by side
            let _ = std::fs::remove_file(&p);
        } else if is_left(&p) {
            let _ = std::fs::remove_dir_all(&p);
        }
    }
}

fn is_left(folder: &Path) -> bool {
    match File::options().write(true).open(folder.join(LOCK)).map(|f| f.try_lock()) {
        Ok(Ok(())) => true,
        Ok(Err(TryLockError::WouldBlock)) => false,
        _ => is_old(folder),
    }
}

fn is_old(p: &Path) -> bool {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > KEEP_FOR)
}

/// `<name>_<process>_<number>.parquet`
fn is_old_table(name: &str) -> bool {
    let mut parts = name.strip_suffix(".parquet").unwrap_or("").rsplitn(3, '_');
    let mut number = || parts.next().is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    number() && number() && parts.next().is_some_and(|n| !n.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_of_the_app_goes_when_the_app_closes_and_an_old_one_at_the_next_start() {
        let t = std::env::temp_dir().join(format!("mp_tables_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let mut df = polars::df!["a" => [1, 2]].expect("table");
        let at = write_table(&t, "deposits", &mut df).expect("written");
        assert!(at.starts_with(&t) && at.is_file());
        // many working copies do not push it out
        for i in 0..COPIES_MAX + 3 {
            std::fs::write(folder(&t).expect("folder").join(format!("{i}.parquet")), b"x").expect("copy");
        }
        make_room(&folder(&t).expect("folder"), &[]);
        assert!(at.is_file());
        close(&t);
        assert!(!at.exists());

        let old = SystemTime::now() - KEEP_FOR - Duration::from_secs(60);
        for (name, age, stays) in [("sales_12_3.parquet", old, false), ("sales_12_4.parquet", SystemTime::now(), true), ("my_table.parquet", old, true), ("sales_12_3.csv", old, true)] {
            File::create(t.join(name)).and_then(|f| f.set_modified(age)).expect("file");
            clean_left(&t);
            assert_eq!(t.join(name).exists(), stays, "{name}");
        }
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn a_left_folder_goes_and_one_in_use_stays() {
        let t = std::env::temp_dir().join(format!("mp_fast_copies_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).expect("temp dir");
        // another open window
        let other = new_run(&t).expect("a run");
        std::fs::write(other.folder.join("a.parquet"), b"x").expect("copy");
        let mine = folder(&t).expect("my folder");
        assert_ne!(mine, other.folder);
        clean_left(&t);
        assert!(other.folder.join("a.parquet").is_file() && mine.is_dir(), "both are in use");
        // the other one crashes: its lock goes, its folder stays
        let left = other.folder.clone();
        drop(other);
        assert!(left.is_dir());
        clean_left(&t);
        assert!(!left.exists(), "the left folder goes");
        assert!(mine.is_dir(), "mine stays");
        // the app closes: nothing is left, and a job still running makes no new copy
        std::fs::write(mine.join("b.parquet"), b"x").expect("copy");
        close(&t);
        assert_eq!(std::fs::read_dir(&t).expect("dir").count(), 0);
        assert!(folder(&t).is_err());
        let _ = std::fs::remove_dir_all(&t);
    }
}
