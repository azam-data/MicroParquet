//! A project saved with its data: one locked file with the project and every data file it reads, so a colleague can open it without
//! those files and keep working. An ordinary project file stays as it is, small and without data.
//!
//! Inside the lock (`viewer_file::crypt`) is an ordinary zip: a page of facts, the project's text, and each data file byte for byte, in
//! pieces. The pieces let a file of any size go in and out with a few megabytes of memory. When the file is opened its data files are
//! written to this run's own temporary folder, because the engine reads files; the folder is deleted when the project closes.

use crate::jobs::JobCtx;
use crate::project::{file_stamp, locate, project_dir_of, FileRef, Project, ProjectTab, Recipe};
use crate::viewer_file::crypt::{self, LockError};
use crate::web_import::saved::recipe_path;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Raised when what is inside changes. A newer file is refused with "Update the app". The project in it has its own number.
/// 2: a data file that came from the web has its update recipe with it. A project without one is still written as 1, so that the app
/// of the earlier release opens it.
pub const FORMAT: u32 = 2;
const WITHOUT_WEB: u32 = 1;

/// The endings: MicroParquet's and Pivotry's. Each app opens both.
pub const ENDINGS: [&str; 2] = ["mpfull", "pvfull"];

pub fn ending() -> &'static str {
    if crate::edition::HAS_BANKING { ENDINGS[0] } else { ENDINGS[1] }
}

pub fn is_data_file(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| ENDINGS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

const MANIFEST: &str = "manifest.json";
const PROJECT: &str = "project.json";
/// How much of a data file is one part of the zip.
const PIECE: usize = 4 << 20;
/// The most the two pages of text may unpack to: a damaged file can't fill the memory.
const MOST_TEXT: u64 = 1 << 30;

#[derive(Deserialize)]
struct Which {
    format: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Manifest {
    format: u32,
    /// The app and version that saved it.
    app: String,
    files: Vec<Held>,
}

/// Format 2: also the update recipes of the tables from the web.
#[derive(Serialize, Deserialize, Clone, Debug)]
struct ManifestWeb {
    format: u32,
    app: String,
    files: Vec<Held>,
    web: Vec<WebRecipe>,
}

/// The small file beside a table from the web (`web_import::saved`): its page, which table, and how to update it.
#[derive(Serialize, Deserialize, Clone, Debug)]
struct WebRecipe {
    /// The data file it belongs to, as the project calls it.
    path: String,
    text: String,
}

/// A data file inside.
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Held {
    /// What the project calls it (`FileRef::path`).
    path: String,
    name: String,
    size: u64,
    modified: i64,
    pieces: usize,
}

/// The data files of an opened file, on disk. The folder goes when the last user of it does.
#[derive(Debug)]
pub struct DataFolder(PathBuf);

impl DataFolder {
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for DataFolder {
    fn drop(&mut self) {
        // (on Windows a file still being read stays; it goes with this run's folder when the app closes)
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An opened file: its project reads the data files in `folder`.
#[derive(Debug)]
pub struct Opened {
    pub project: Project,
    pub folder: Arc<DataFolder>,
}

/// What a save wrote.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub bytes: u64,
    /// The data files that were not there, by name: their tabs did not open here either.
    pub missing: Vec<String>,
}

/// Every place of a tab that names a data file: the reference, and the path in the run that reads it.
fn each_file(tab: &mut ProjectTab, on: &mut dyn FnMut(&mut FileRef)) {
    match &mut tab.recipe {
        Recipe::File(f) => on(&mut f.source.file),
        Recipe::Run(r) => {
            for sf in &mut r.stack_files {
                on(&mut sf.file);
            }
            for (f, sf) in r.run.files_mut().iter_mut().zip(&r.stack_files) {
                f.path = PathBuf::from(&sf.file.path);
            }
        }
        Recipe::Chart(_) => {}
    }
}

/// A data file that goes in: where it is, its size and its time.
struct Source {
    at: PathBuf,
    held: Held,
}

/// The project as it is written, and the files to write with it. A file read by several tabs is there once.
fn gather(project: &Project, project_dir: &Path) -> (Project, Vec<Source>, Vec<String>) {
    let mut inside = project.clone();
    let mut files: Vec<Source> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    for tab in &mut inside.tabs {
        each_file(tab, &mut |f| {
            let (at, _) = locate(f, project_dir, &BTreeMap::new());
            f.rel_path.clear();
            let held = files.iter().position(|s| s.at == at).or_else(|| {
                let (size, modified) = file_stamp(&at).ok().filter(|_| at.is_file())?;
                let path = format!("data/{}/{}", files.len() + 1, f.name);
                files.push(Source { at: at.clone(), held: Held { path, name: f.name.clone(), size, modified, pieces: 0 } });
                Some(files.len() - 1)
            });
            match held.and_then(|i| files.get(i)) {
                Some(s) => (f.path, f.size, f.modified) = (s.held.path.clone(), s.held.size, s.held.modified),
                None => {
                    if !missing.contains(&f.name) {
                        missing.push(f.name.clone());
                    }
                    f.path = f.name.clone();
                }
            }
        });
    }
    (inside, files, missing)
}

/// Writes the project and its data files to `path`, locked. A file already there is replaced only when the new one is complete.
pub fn save(path: &Path, project: &Project, password: &str, ctx: &JobCtx) -> Result<Saved> {
    let (inside, mut files, missing) = gather(project, &project_dir_of(path));
    let total: u64 = files.iter().map(|f| f.held.size).sum();
    let no_room = || format!("'{}' could not be written. Check that the folder is there, that you may save in it, and that the disk has room", path.display());
    let bytes = crate::jobs::write_atomic(path, ctx, |tmp| {
        ctx.set_progress("Locking the project\u{2026}", None);
        let out = BufWriter::new(File::create(tmp).with_context(no_room)?);
        let mut zip = ::zip::ZipWriter::new(Window::new(crypt::lock_into(out, password)?));
        // (level 3: half the time of the usual 6, and the file a tenth bigger)
        let packed = ::zip::write::SimpleFileOptions::default().compression_method(::zip::CompressionMethod::Deflated).compression_level(Some(3));
        let stored = ::zip::write::SimpleFileOptions::default().compression_method(::zip::CompressionMethod::Stored);
        let mut done = 0u64;
        let mut piece = Vec::with_capacity(PIECE);
        for (i, s) in files.iter_mut().enumerate() {
            let name = s.held.name.clone();
            let unreadable = || format!("The data file {} could not be read", s.at.display());
            let mut from = File::open(&s.at).with_context(unreadable)?;
            let as_is = starts_as_parquet(&mut from).with_context(unreadable)?;
            let mut size = 0u64;
            loop {
                ctx.check()?;
                piece.clear();
                (&mut from).take(PIECE as u64).read_to_end(&mut piece).with_context(unreadable)?;
                if piece.is_empty() {
                    break;
                }
                // (a Parquet file is packed already)
                zip.start_file(piece_name(i, s.held.pieces), if as_is { stored } else { packed }).with_context(no_room)?;
                zip.write_all(&piece).with_context(no_room)?;
                s.held.pieces += 1;
                size += piece.len() as u64;
                done += piece.len() as u64;
                let part = done as f32 / total.max(1) as f32;
                ctx.set_progress(format!("Saving {name} {:.0}%", part.min(1.0) * 100.0), Some(part.min(1.0)));
            }
            if size != s.held.size || file_stamp(&s.at).ok() != Some((s.held.size, s.held.modified)) {
                bail!("{name} changed while it was being saved. Wait until nothing writes to it, then save again.");
            }
        }
        zip.start_file(PROJECT, packed).with_context(no_room)?;
        zip.write_all(inside.to_json()?.as_bytes()).with_context(no_room)?;
        let app = format!("{} {}", crate::edition::APP_NAME, crate::edition::APP_VERSION);
        let held: Vec<Held> = files.iter().map(|f| f.held.clone()).collect();
        let web = web_recipes(&files)?;
        let manifest = if web.is_empty() { serde_json::to_vec(&Manifest { format: WITHOUT_WEB, app, files: held })? } else { serde_json::to_vec(&ManifestWeb { format: FORMAT, app, files: held, web })? };
        zip.start_file(MANIFEST, packed).with_context(no_room)?;
        zip.write_all(&manifest).with_context(no_room)?;
        let mut out = zip.finish().with_context(no_room)?.into_inner().and_then(|w| w.finish()).with_context(no_room)?;
        out.flush().with_context(no_room)?;
        let f = out.into_inner().map_err(|e| anyhow!("{}: {e}", no_room()))?;
        // on the disk before it takes the place of an older save
        f.sync_all().with_context(no_room)?;
        Ok(f.metadata().with_context(no_room)?.len())
    })?;
    Ok(Saved { bytes, missing })
}

fn web_recipes(files: &[Source]) -> Result<Vec<WebRecipe>> {
    let mut out = Vec::new();
    for f in files {
        let at = recipe_path(&f.at);
        if at.is_file() {
            let text = std::fs::read_to_string(&at).with_context(|| format!("{}, which says how to update a table from the web, could not be read", at.display()))?;
            out.push(WebRecipe { path: f.held.path.clone(), text });
        }
    }
    Ok(out)
}

fn piece_name(file: usize, piece: usize) -> String {
    format!("f{file}/{piece:06}")
}

fn starts_as_parquet(f: &mut File) -> std::io::Result<bool> {
    let mut start = Vec::new();
    f.take(4).read_to_end(&mut start)?;
    f.seek(SeekFrom::Start(0))?;
    Ok(start == b"PAR1")
}

/// Opens a file: its data files are written under `temp_dir`, and the project reads them there. A wrong password is a
/// [`LockError::WrongPassword`] inside the error, so that the window can ask again.
pub fn open(path: &Path, password: &str, temp_dir: &Path, ctx: &JobCtx) -> Result<Opened> {
    let damaged = || anyhow!(LockError::Damaged);
    let file = File::open(path).with_context(|| format!("'{}' could not be read. Check that the file is still there.", path.display()))?;
    let inside = crypt::unlock_from(BufReader::new(file), password)?;
    let mut zip = ::zip::ZipArchive::new(inside).map_err(|_| damaged())?;
    let mut text = |name: &str| -> Result<Vec<u8>> {
        let f = zip.by_name(name).map_err(|_| damaged())?;
        let mut out = Vec::new();
        f.take(MOST_TEXT + 1).read_to_end(&mut out).map_err(|_| damaged())?;
        if out.len() as u64 > MOST_TEXT { Err(damaged()) } else { Ok(out) }
    };
    let facts = text(MANIFEST)?;
    let which: Which = serde_json::from_slice(&facts).map_err(|_| damaged())?;
    if which.format > FORMAT {
        bail!("This project was saved by a newer version of the app. Update the app, then open it again.");
    }
    let (held, web) = if which.format == WITHOUT_WEB {
        (serde_json::from_slice::<Manifest>(&facts).map_err(|_| damaged())?.files, Vec::new())
    } else {
        let m: ManifestWeb = serde_json::from_slice(&facts).map_err(|_| damaged())?;
        (m.files, m.web)
    };
    let project = String::from_utf8(text(PROJECT)?).map_err(|_| damaged())?;
    let mut project = Project::from_json(&project, &path.display().to_string())?;

    let total: u64 = held.iter().map(|f| f.size).sum();
    let folder = new_folder(temp_dir)?;
    let mut places: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut done = 0u64;
    let mut names: Vec<Vec<String>> = Vec::new();
    for (i, held) in held.iter().enumerate() {
        let no_room = || format!("The data file {} could not be unpacked to {}. This project needs about {} MB of free disk space while it is open", held.name, folder.0.display(), total.div_ceil(1 << 20));
        // together, as Refresh all looks for the tables of one fetch in one folder; two files of one name in folders of their own (the
        // ending apart: the recipe of a table from the web is found by the name without it)
        let name = crate::paths::sanitize_file_name(&held.name);
        let bare = crate::web_import::saved::stem(Path::new(&name)).to_lowercase();
        let n = names.iter().position(|d| !d.contains(&bare)).unwrap_or(names.len());
        match names.get_mut(n) {
            Some(d) => d.push(bare),
            None => names.push(vec![bare]),
        }
        let dir = folder.0.join((n + 1).to_string());
        std::fs::create_dir_all(&dir).with_context(no_room)?;
        let at = dir.join(name);
        let mut out = File::create(&at).with_context(no_room)?;
        let mut size = 0u64;
        for k in 0..held.pieces {
            ctx.check()?;
            let mut piece = Vec::new();
            zip.by_name(&piece_name(i, k)).map_err(|_| damaged())?.take(PIECE as u64 + 1).read_to_end(&mut piece).map_err(|_| damaged())?;
            size += piece.len() as u64;
            if piece.len() > PIECE || size > held.size {
                return Err(damaged());
            }
            out.write_all(&piece).with_context(no_room)?;
            done += piece.len() as u64;
            let part = (done as f32 / total.max(1) as f32).min(1.0);
            ctx.set_progress(format!("Opening {} {:.0}%", held.name, part * 100.0), Some(part));
        }
        if size != held.size {
            return Err(damaged());
        }
        // its own date, so the app says when the data is from
        let _ = out.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(held.modified.max(0) as u64));
        places.insert(held.path.clone(), at);
    }
    for w in &web {
        let at = places.get(&w.path).ok_or_else(damaged)?;
        std::fs::write(recipe_path(at), &w.text).with_context(|| format!("The folder {} could not be written to", folder.0.display()))?;
    }
    for tab in &mut project.tabs {
        each_file(tab, &mut |f| {
            if let Some(at) = places.get(&f.path) {
                f.path = at.display().to_string();
            }
        });
    }
    Ok(Opened { project, folder: Arc::new(folder) })
}

fn new_folder(temp_dir: &Path) -> Result<DataFolder> {
    std::fs::create_dir_all(temp_dir).with_context(|| format!("The folder {} could not be made", temp_dir.display()))?;
    let run = crate::fast_copies::folder(temp_dir)?;
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let at = run.join(format!("project_{now:x}"));
    std::fs::create_dir(&at).with_context(|| format!("The folder {} could not be made", at.display()))?;
    Ok(DataFolder(at))
}

/// Between the zip and the lock. The zip goes back to the start of a part to fill in its size; what is locked can't be changed. So the
/// last bytes, always more than a part, wait here, and only the ones before them go on.
struct Window<W> {
    to: W,
    kept: Vec<u8>,
    /// Where `kept` starts and where the next write goes, in the whole file.
    from: u64,
    at: u64,
}

const KEEP: usize = 2 * PIECE + (1 << 20);

impl<W: Write> Window<W> {
    fn new(to: W) -> Self {
        Self { to, kept: Vec::new(), from: 0, at: 0 }
    }

    fn into_inner(mut self) -> std::io::Result<W> {
        self.to.write_all(&self.kept)?;
        Ok(self.to)
    }
}

impl<W: Write> Write for Window<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let start = (self.at - self.from) as usize;
        let over = bytes.len().min(self.kept.len() - start);
        let (change, add) = bytes.split_at(over);
        self.kept[start..start + over].copy_from_slice(change);
        self.kept.extend_from_slice(add);
        self.at += bytes.len() as u64;
        if self.kept.len() > 2 * KEEP {
            let go = self.kept.len() - KEEP;
            self.to.write_all(&self.kept[..go])?;
            self.kept.drain(..go);
            self.from += go as u64;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<W> Seek for Window<W> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let end = self.from + self.kept.len() as u64;
        let at = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(d) => self.at.checked_add_signed(d),
            SeekFrom::End(d) => end.checked_add_signed(d),
        };
        match at.filter(|n| (self.from..=end).contains(n)) {
            Some(n) => {
                self.at = n;
                Ok(n)
            }
            None => Err(std::io::Error::other("a part of the file that is already locked can't be changed")),
        }
    }
}
