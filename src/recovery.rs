//! The recovery copy: while work is not saved, an ordinary project file of it is kept in the `recovery` folder, so that a crash or a
//! power cut loses a minute or so and not the day. It holds steps, pages and layouts, no rows of data. It is never written over the
//! person's own project file.
//!
//! As in `fast_copies`, each run of the app has a folder of its own with a file it keeps locked. A folder whose lock is free was left
//! by a run that did not close.

use crate::edition::PROJECT_EXT;
use crate::project::{file_stamp, HashCache, Project, TabSnapshot};
use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Local, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const FOLDER: &str = "recovery";
const LOCK: &str = "in_use";
const ABOUT: &str = "about.json";
/// On a drive without locks nobody can say whether a folder is in use, so one is taken for left when it is this old.
const IN_USE_FOR: Duration = Duration::from_secs(24 * 3600);

/// What the window says about a copy.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct About {
    /// The project's name; empty: it had none yet.
    pub name: String,
    /// "2027-01-02 15:20:05", the clock of this computer.
    pub at: String,
    /// The tables that are not in it, because what they read is in no file of the person's.
    pub left_out: Vec<String>,
}

const CLOCK: &str = "%Y-%m-%d %H:%M:%S";

impl About {
    pub fn new(name: String, at: DateTime<Local>, left_out: Vec<String>) -> About {
        About { name, at: at.format(CLOCK).to_string(), left_out }
    }

    /// "02/01/2027 15:20"
    pub fn when(&self) -> String {
        NaiveDateTime::parse_from_str(&self.at, CLOCK).map(|t| t.format("%d/%m/%Y %H:%M").to_string()).unwrap_or_else(|_| self.at.clone())
    }
}

/// This run's folder.
#[derive(Debug)]
pub struct Place {
    folder: PathBuf,
    /// Held open, and so locked, until the app closes.
    _lock: File,
}

/// A copy an earlier run left. It is locked while it is held here, so no other window offers it too.
#[derive(Debug)]
pub struct Left {
    pub about: About,
    place: Place,
}

impl Place {
    pub fn new(root: &Path) -> Result<Place> {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let folder = root.join(FOLDER).join(format!("{}_{now:x}", std::process::id()));
        std::fs::create_dir_all(&folder).with_context(|| format!("The folder {} could not be made", folder.display()))?;
        let path = folder.join(LOCK);
        let lock = File::create(&path).with_context(|| format!("The file {} could not be made", path.display()))?;
        // (a drive without locks: the folder's age tells)
        let _ = lock.try_lock();
        Ok(Place { folder, _lock: lock })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn delete(self) {
        let Place { folder, _lock } = self;
        // Windows does not delete a file that is open
        drop(_lock);
        let _ = std::fs::remove_dir_all(folder);
    }
}

fn file_in(folder: &Path) -> PathBuf {
    folder.join(format!("work.{PROJECT_EXT}"))
}

/// Writes the copy. The folder must be there: a copy that is late for a run that closed is not written.
pub fn write(folder: &Path, project: &Project, about: &About) -> Result<()> {
    let put = |path: PathBuf, text: String| crate::whole_file::save(&path, text).with_context(|| format!("{} could not be written", path.display()));
    put(file_in(folder), project.to_json()?)?;
    put(folder.join(ABOUT), serde_json::to_string_pretty(about)?)
}

/// The hashes a copy is built with: those known, and none for the other files. Reading a file of some GB for its hash is for a real save.
pub fn no_hashing(tabs: &[TabSnapshot], known: &HashCache) -> HashCache {
    let mut cache = HashCache::new();
    for f in tabs.iter().flat_map(|t| t.source.files()) {
        let Ok((size, modified)) = file_stamp(&f) else { continue };
        let hash = known.get(&f).filter(|(s, m, _)| (*s, *m) == (size, modified)).map(|(_, _, h)| h.clone()).unwrap_or_default();
        cache.insert(f, (size, modified, hash));
    }
    cache
}

/// The copies left by runs that did not close, the newest first. Folders without a copy are deleted.
pub fn left(root: &Path) -> Vec<Left> {
    let Ok(rd) = std::fs::read_dir(root.join(FOLDER)) else { return Vec::new() };
    let mut out: Vec<Left> = Vec::new();
    for folder in rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        let Ok(lock) = File::options().write(true).open(folder.join(LOCK)) else { continue };
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => continue,
            Err(TryLockError::Error(_)) => {
                let touched = [file_in(&folder), folder.join(LOCK)].iter().filter_map(|p| p.metadata().ok()?.modified().ok()).max();
                if touched.and_then(|t| t.elapsed().ok()).is_none_or(|age| age < IN_USE_FOR) {
                    continue;
                }
            }
        }
        let place = Place { folder, _lock: lock };
        let file = file_in(&place.folder);
        let Some(written) = file.metadata().ok().and_then(|m| m.modified().ok()) else {
            place.delete();
            continue;
        };
        let about = std::fs::read_to_string(place.folder.join(ABOUT)).ok().and_then(|t| serde_json::from_str(&t).ok());
        // (the app stopped between the two files)
        let about = about.unwrap_or_else(|| About::new(String::new(), written.into(), Vec::new()));
        out.push(Left { about, place });
    }
    out.sort_by_key(|l| std::cmp::Reverse(l.about.at.clone()));
    out
}

impl Left {
    pub fn file(&self) -> PathBuf {
        file_in(&self.place.folder)
    }

    pub fn project(&self) -> Result<Project> {
        crate::project::load_project(&self.file()).map_err(|e| anyhow!("The recovery copy could not be opened. {e:#}"))
    }

    pub fn delete(self) {
        self.place.delete();
    }
}
