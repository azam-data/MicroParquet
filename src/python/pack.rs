//! Finds the Python pack, checks its manifest and explains a problem in plain words.

use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Version of the `pack.json` layout this app reads.
pub const PACK_FORMAT: u32 = 1;
/// The Python the app is built for. A pack with another one is refused.
pub const PYTHON_MAJOR_MINOR: &str = "3.12";
/// Libraries the pack must carry. scipy, statsmodels and scikit-learn are the statistics add-on, to keep the pack small;
/// plotly is added with the packages dialog.
pub const REQUIRED_LIBRARIES: [&str; 8] = [
    "numpy", "pandas", "polars", "pyarrow", "matplotlib", "seaborn", "openpyxl", "xlsxwriter",
];

/// `pack.json`, written by the build script next to `python.exe`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct PackManifest {
    pub format: u32,
    /// Full version, e.g. `3.12.8`.
    pub python: String,
    /// `win_amd64` for the Windows pack.
    pub platform: String,
    /// Installed libraries: name to version.
    pub libraries: std::collections::BTreeMap<String, String>,
}

/// What the app knows about Python right now.
#[derive(Debug, Clone, PartialEq)]
pub enum PackStatus {
    /// Pack found and its manifest fits this app.
    Ready { exe: PathBuf, manifest: PackManifest },
    /// No pack folder at all.
    Missing { folder: PathBuf },
    /// The folder exists but cannot be used; `reason` is plain words.
    Broken { folder: PathBuf, reason: String },
    /// The pack is for another Python version.
    WrongVersion { found: String },
    /// This computer has no pack for its system (the pack is built for Windows).
    Unsupported,
}

/// `<data folder>/python`.
pub fn pack_dir() -> PathBuf {
    crate::paths::data_dir().join("python")
}

/// Checks the pack in the data folder. Reads two small files; starts no process.
pub fn check() -> PackStatus {
    check_in(&pack_dir())
}

fn exe_path(folder: &Path) -> PathBuf {
    if cfg!(windows) { folder.join("python.exe") } else { folder.join("bin").join("python3") }
}

/// Checks a given pack folder (tests use a made-up one).
pub fn check_in(folder: &Path) -> PackStatus {
    if !cfg!(windows) && !folder.exists() {
        return PackStatus::Unsupported;
    }
    if !folder.is_dir() {
        return PackStatus::Missing { folder: folder.to_path_buf() };
    }
    let broken = |reason: &str| PackStatus::Broken { folder: folder.to_path_buf(), reason: reason.to_string() };
    let text = match std::fs::read_to_string(folder.join("pack.json")) {
        Ok(t) => t,
        Err(_) => return broken("pack.json is missing, so the pack looks half unpacked"),
    };
    let manifest: PackManifest = match serde_json::from_str(&text) {
        Ok(m) => m,
        Err(_) => return broken("pack.json cannot be read"),
    };
    if manifest.format != PACK_FORMAT {
        return broken("this pack was made for another version of the app");
    }
    let wanted = format!("{}.", PYTHON_MAJOR_MINOR);
    if !manifest.python.starts_with(&wanted) {
        return PackStatus::WrongVersion { found: manifest.python };
    }
    let exe = exe_path(folder);
    if !exe.is_file() {
        return broken("python.exe is missing from the pack");
    }
    let missing: Vec<&str> = REQUIRED_LIBRARIES
        .iter()
        .copied()
        .filter(|req| !manifest.libraries.keys().any(|n| n.eq_ignore_ascii_case(req)))
        .collect();
    if !missing.is_empty() {
        return broken(&format!("these libraries are not in the pack: {}", missing.join(", ")));
    }
    PackStatus::Ready { exe, manifest }
}

/// A script's error as shown: when it failed for a library of the statistics add-on, how to get it.
pub fn with_addon_hint(message: String) -> String {
    let wanted = ["scipy", "statsmodels", "sklearn"].iter().any(|m| {
        message.contains(&format!("No module named '{m}'")) || message.contains(&format!("No module named '{m}."))
    });
    if !wanted {
        return message;
    }
    format!("{message}\nThis library is in the statistics add-on (Pivotry-Python-Statistics-Addon-win64.zip, on the release page). Unzip it, then Settings (gear) > Python packages > Add from folder.")
}

/// The words for the Python editor when Python cannot be used; `None` when it is ready.
/// Says what failed and what to ask IT, and nothing else.
pub fn message(status: &PackStatus) -> Option<String> {
    Some(match status {
        PackStatus::Ready { .. } => return None,
        PackStatus::Missing { folder } => format!(
            "Python is not installed. Unpack the Python pack zip into {} (the zip makes the folder python there, with python.exe in it). Ask IT for the Python pack if you do not have it. Everything else in the app works without it.",
            folder.parent().unwrap_or(folder).display()
        ),
        PackStatus::Broken { folder, reason } => format!(
            "The Python pack in {} cannot be used: {}. Unpack the Python pack zip again, or ask IT. Everything else in the app works without it.",
            folder.display(),
            reason
        ),
        PackStatus::WrongVersion { found } => format!(
            "The Python pack is Python {}, but this app needs Python {}. Ask IT for the matching Python pack. Everything else in the app works without it.",
            found, PYTHON_MAJOR_MINOR
        ),
        PackStatus::Unsupported => {
            "Python is only available on Windows in this version. Everything else in the app works without it.".to_string()
        }
    })
}

/// Starts the pack's `python.exe` once to read its own version. Call it when a Python feature is
/// opened, never at start-up. A blocked or crashing Python gives a plain message for IT.
pub fn probe_version(exe: &Path) -> anyhow::Result<String> {
    let out = std::process::Command::new(exe)
        .args(["-I", "-c", "import sys; print('%d.%d.%d' % sys.version_info[:3])"])
        .output()
        .map_err(|_| {
            anyhow::anyhow!(
                "Python could not start (it may be blocked on this computer). Ask IT to allow {}. Everything else in the app works without it.",
                exe.display()
            )
        })?;
    if !out.status.success() {
        anyhow::bail!(
            "Python started but stopped at once. Unpack the Python pack again, or ask IT. Everything else in the app works without it."
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}
