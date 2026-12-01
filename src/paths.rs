//! File names and data-folder location (Phase 3 L5).

use std::path::{Path, PathBuf};

/// The longest default export file name (with its extension).
pub const MAX_FILE_NAME_CHARS: usize = 120;

/// Characters Windows does not allow in a file name.
const FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// A file-name stem that is safe on Windows: `<>:"/\|?*` and control characters become `_`,
/// trailing dots and spaces go (Windows drops them), and an empty result is "export".
pub fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if FORBIDDEN.contains(&c) || c.is_control() { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        "export".to_string()
    } else {
        trimmed.to_string()
    }
}

/// `<sanitised stem>.<ext>`, at most 120 characters in total; the extension is always kept.
pub fn default_export_file_name(stem: &str, ext: &str) -> String {
    let ext = ext.trim_start_matches('.');
    let room = MAX_FILE_NAME_CHARS.saturating_sub(ext.chars().count() + 1).max(1);
    let mut s: String = sanitize_file_name(stem).chars().take(room).collect();
    // cutting may leave a trailing dot or space
    while s.ends_with(['.', ' ']) {
        s.pop();
    }
    if s.is_empty() {
        s = "export".to_string();
    }
    if ext.is_empty() {
        s
    } else {
        format!("{}.{}", s, ext)
    }
}

/// True when files can be created in `dir` (it is created if missing, and a probe file is written
/// and removed).
pub fn dir_is_writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".mp_write_test_{}", std::process::id()));
    match std::fs::write(&probe, b"x") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Where `portable_data` lives.
/// * Windows and Linux: next to the executable.
/// * macOS, inside `Name.app`: next to the `.app` bundle (never inside it, where updates and code
///   signing would wipe it); when that folder is not writable,
///   `~/Library/Application Support/MicroParquet`.
/// * macOS, a bare binary: next to the executable.
pub fn choose_portable_root(
    exe: &Path,
    macos: bool,
    home: Option<&Path>,
    writable: &dyn Fn(&Path) -> bool,
) -> PathBuf {
    let exe_dir = exe.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    if !macos {
        return exe_dir.join(crate::edition::PORTABLE_DIR_NAME);
    }
    let bundle = exe.ancestors().find(|a| {
        a.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))
    });
    let Some(bundle) = bundle else {
        return exe_dir.join(crate::edition::PORTABLE_DIR_NAME);
    };
    let beside = bundle.parent().unwrap_or(Path::new(".")).join(crate::edition::PORTABLE_DIR_NAME);
    if writable(&beside) {
        return beside;
    }
    match home {
        Some(h) => h.join("Library").join("Application Support").join(crate::edition::MACOS_APP_SUPPORT_DIR),
        None => beside,
    }
}

thread_local! {
    static RULES_DIR_OVERRIDE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Makes this thread read `portable_data/rules/<kind>` and `portable_data/behaviour` from `dir`
/// instead (tests, headless runs). `dir` plays the role of `portable_data`.
pub fn set_data_dir_override(dir: Option<PathBuf>) {
    RULES_DIR_OVERRIDE.with(|d| *d.borrow_mut() = dir);
    // the house colours are read from this folder too (Phase 8 W7)
    crate::charts::colours::house::invalidate();
}

/// A rule, curve, profile or parameter file a run read (Phase 6 P2: the report pack's cover lists them).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct UsedFile {
    /// What it is ("Rule file", "Behaviour profile", ...).
    pub kind: String,
    /// The file as the output names it (`irrbb_shocks/2021-04-13.json`).
    pub file: String,
    pub as_of: String,
    pub source: String,
    /// A sample the owner must confirm before the numbers go into a return.
    pub sample: bool,
}

thread_local! {
    static USED_FILES: std::cell::RefCell<Option<Vec<UsedFile>>> = const { std::cell::RefCell::new(None) };
}

/// Records that this thread's run read a file (a no-op unless [`track_used_files`] is active).
pub fn note_used_file(kind: &str, file: &str, as_of: &str, source: &str, sample: bool) {
    USED_FILES.with(|u| {
        if let Some(v) = u.borrow_mut().as_mut() {
            let f = UsedFile { kind: kind.to_string(), file: file.to_string(), as_of: as_of.to_string(), source: source.to_string(), sample };
            if !v.contains(&f) {
                v.push(f);
            }
        }
    });
}

/// Runs `work` and returns what it gave with the files it read on this thread, in the order first read.
pub fn track_used_files<R>(work: impl FnOnce() -> R) -> (R, Vec<UsedFile>) {
    let before = USED_FILES.with(|u| u.borrow_mut().replace(Vec::new()));
    let r = work();
    let used = USED_FILES.with(|u| std::mem::replace(&mut *u.borrow_mut(), before)).unwrap_or_default();
    (r, used)
}

/// `portable_data` (or the folder a test or headless run put in its place).
pub fn data_dir() -> PathBuf {
    data_root()
}

pub(crate) fn data_root() -> PathBuf {
    RULES_DIR_OVERRIDE.with(|d| d.borrow().clone()).unwrap_or_else(crate::models::portable_root_dir)
}

/// Writes `text` to `path` when there is no file there (the folder is made); an existing file is
/// never touched. A failed write is not an error.
pub fn write_text_if_missing(path: &Path, text: &str) {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().write(true).create_new(true).open(path) {
        let _ = f.write_all(text.as_bytes());
    }
}

