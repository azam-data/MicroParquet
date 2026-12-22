//! v6 P4: the Python packages dialog's engine. Lists what the pack holds, adds wheels (`.whl` files, or a folder of them
//! downloaded on another PC) with no internet, and removes what was added. The pack has no pip, so a wheel is unpacked into
//! `Lib/site-packages` the same way the pack's build script does it. Nothing here starts Python.

use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};

use super::pack::PYTHON_MAJOR_MINOR;

/// One installed package.
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub name: String,
    pub version: String,
    /// `true` when it came with the pack (it cannot be removed here).
    pub in_pack: bool,
}

/// What the dialog says about the wheels that fit.
pub fn fit_text() -> String {
    format!("Wheels must be for Python {PYTHON_MAJOR_MINOR} on Windows 64-bit (file names ending cp{}-cp{}-win_amd64.whl, py3-none-any.whl or abi3). Download them on a PC with internet, together with everything they need.", PYTHON_MAJOR_MINOR.replace('.', ""), PYTHON_MAJOR_MINOR.replace('.', ""))
}

fn site(folder: &Path) -> PathBuf {
    folder.join("Lib").join("site-packages")
}

/// Pip's name rule: lower case, `_` `.` `-` all the same.
pub fn norm(name: &str) -> String {
    name.trim().to_lowercase().replace(['_', '.'], "-")
}

/// name -> (version, dist-info folder name) of everything in site-packages.
fn installed(folder: &Path) -> BTreeMap<String, (String, String)> {
    let mut out = BTreeMap::new();
    if let Ok(rd) = std::fs::read_dir(site(folder)) {
        for e in rd.flatten() {
            let f = e.file_name().to_string_lossy().to_string();
            if let Some(stem) = f.strip_suffix(".dist-info") {
                if let Some((n, v)) = stem.rsplit_once('-') {
                    out.insert(norm(n), (v.to_string(), f.clone()));
                }
            }
        }
    }
    out
}

/// The names the pack shipped: `all_packages` of its `pack.json`, else its `libraries`.
fn shipped(folder: &Path) -> BTreeSet<String> {
    let v: serde_json::Value = std::fs::read_to_string(folder.join("pack.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(serde_json::Value::Null);
    let mut set = BTreeSet::new();
    for key in ["libraries", "all_packages"] {
        if let Some(o) = v.get(key).and_then(|x| x.as_object()) {
            set.extend(o.keys().map(|k| norm(k)));
        }
    }
    set
}

/// Every package in the pack folder, by name.
pub fn list(folder: &Path) -> Vec<Package> {
    let base = shipped(folder);
    installed(folder).into_iter().map(|(name, (version, _))| Package { in_pack: base.contains(&name), name, version }).collect()
}

/// The `Name-version` part and tags of a wheel's file name.
struct WheelName {
    name: String,
    version: String,
}

/// Checks the file name fits Python 3.12 on Windows 64-bit; says why not.
fn check_name(file: &str) -> Result<WheelName> {
    let stem = file.strip_suffix(".whl").with_context(|| format!("{file} is not a wheel (.whl) file."))?;
    let parts: Vec<&str> = stem.split('-').collect();
    if parts.len() < 5 {
        bail!("{file} does not look like a wheel: its name should be name-version-python-abi-platform.whl.");
    }
    let n = parts.len();
    let (py, abi, plat) = (parts[n - 3], parts[n - 2], parts[n - 1]);
    let tag = PYTHON_MAJOR_MINOR.replace('.', "");
    let minor: u32 = PYTHON_MAJOR_MINOR.split('.').nth(1).and_then(|m| m.parse().ok()).unwrap_or(0);
    let py_ok = py.split('.').any(|p| {
        p == "py3" || p == format!("py{tag}") || p == format!("cp{tag}") || (abi.split('.').any(|a| a == "abi3") && p.strip_prefix("cp3").and_then(|m| m.parse::<u32>().ok()).map_or(false, |m| m <= minor))
    });
    let abi_ok = abi.split('.').any(|a| a == "none" || a == "abi3" || a == format!("cp{tag}"));
    let plat_ok = plat.split('.').any(|p| p == "any" || p == "win_amd64");
    if !(py_ok && abi_ok && plat_ok) {
        bail!("{file} is not for Python {PYTHON_MAJOR_MINOR} on Windows 64-bit (it is {py}-{abi}-{plat}). Download the cp{tag} win_amd64 wheel instead.");
    }
    Ok(WheelName { name: norm(parts[0]), version: parts[1].to_string() })
}

/// The `.whl` files for a pick: the files themselves, and the wheels inside any folder (not its sub-folders).
pub fn collect_wheels(picks: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for p in picks {
        if p.is_dir() {
            let mut inner: Vec<PathBuf> = std::fs::read_dir(p).with_context(|| format!("Could not read the folder {}.", p.display()))?.flatten().map(|e| e.path()).filter(|f| f.extension().map_or(false, |x| x.eq_ignore_ascii_case("whl"))).collect();
            inner.sort();
            if inner.is_empty() {
                bail!("The folder {} has no .whl files in it.", p.display());
            }
            out.extend(inner);
        } else {
            out.push(p.clone());
        }
    }
    if out.is_empty() {
        bail!("Pick one or more .whl files, or a folder of them.");
    }
    Ok(out)
}

/// A wheel's requirement lines that apply here (extras and other systems' lines left out): `(name, original line)`.
fn requirements(metadata: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in metadata.lines() {
        let Some(req) = line.strip_prefix("Requires-Dist:") else { continue };
        let req = req.trim();
        let (spec, marker) = match req.split_once(';') {
            Some((s, m)) => (s.trim(), m.trim()),
            None => (req, ""),
        };
        if !marker.is_empty() && !marker_holds(marker) {
            continue;
        }
        let name: String = spec.chars().take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.')).collect();
        if !name.is_empty() {
            out.push((norm(&name), spec.to_string()));
        }
    }
    out
}

/// Whether a marker holds for Python 3.12 on Windows. Anything not understood counts as holding (the wheel is then asked
/// for, rather than a missing one passing silently); an `extra` never holds.
fn marker_holds(marker: &str) -> bool {
    marker.split(" or ").any(|alt| alt.split(" and ").all(|c| clause_holds(c.trim().trim_matches(|ch| ch == '(' || ch == ')').trim())))
}

fn clause_holds(c: &str) -> bool {
    if c.contains("extra") {
        return false;
    }
    let Some((lhs, rest)) = ["==", "!=", ">=", "<=", "<", ">"].iter().find_map(|op| c.split_once(op).map(|(l, r)| (l.trim(), (*op, r.trim().trim_matches(|ch| ch == '"' || ch == '\'')))))
    else {
        return true;
    };
    let (op, rhs) = rest;
    let text = |actual: &str| match op {
        "==" => actual == rhs,
        "!=" => actual != rhs,
        _ => true,
    };
    match lhs {
        "sys_platform" => text("win32"),
        "platform_system" => text("Windows"),
        "os_name" => text("nt"),
        "implementation_name" | "platform_python_implementation" => text(if lhs == "implementation_name" { "cpython" } else { "CPython" }),
        "python_version" => {
            let parse = |s: &str| s.split('.').filter_map(|p| p.parse::<u32>().ok()).collect::<Vec<_>>();
            let (a, b) = (parse(PYTHON_MAJOR_MINOR), parse(rhs));
            match op {
                "==" => a == b,
                "!=" => a != b,
                ">=" => a >= b,
                "<=" => a <= b,
                "<" => a < b,
                ">" => a > b,
                _ => true,
            }
        }
        _ => true,
    }
}

fn read_member(z: &mut zip::ZipArchive<std::fs::File>, suffix: &str) -> Option<String> {
    let idx = (0..z.len()).find(|&i| z.by_index(i).map(|f| f.name().ends_with(suffix) && f.name().matches('/').count() == 1).unwrap_or(false))?;
    let mut s = String::new();
    z.by_index(idx).ok()?.read_to_string(&mut s).ok()?;
    Some(s)
}

/// What `add` did.
#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    pub installed: Vec<String>,
}

/// Installs the wheels (all or none). Refuses a wheel for another Python or system, and names every wheel that is needed and
/// neither installed nor among those picked.
pub fn add(folder: &Path, wheels: &[PathBuf]) -> Result<Added> {
    let site_dir = site(folder);
    if !site_dir.is_dir() {
        bail!("The Python pack in {} has no Lib\\site-packages folder, so nothing can be added. Unpack the Python pack again, or ask IT.", folder.display());
    }
    let mut picked: BTreeMap<String, (WheelName, PathBuf, Vec<(String, String)>)> = BTreeMap::new();
    for w in wheels {
        let file = w.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
        let wn = check_name(&file)?;
        let f = std::fs::File::open(w).with_context(|| format!("Could not open {file}. Check it is still there and not open elsewhere."))?;
        let mut z = zip::ZipArchive::new(f).map_err(|_| anyhow::anyhow!("{file} is damaged or is not a wheel. Download it again."))?;
        let meta = read_member(&mut z, ".dist-info/METADATA").with_context(|| format!("{file} has no METADATA, so it is not a complete wheel. Download it again."))?;
        let reqs = requirements(&meta);
        picked.insert(wn.name.clone(), (wn, w.clone(), reqs));
    }
    let have = installed(folder);
    let mut missing: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, (_, _, reqs)) in &picked {
        for (req, spec) in reqs {
            if !picked.contains_key(req) && !have.contains_key(req) {
                missing.entry(req.clone()).or_default().push(format!("{name} needs {spec}"));
            }
        }
    }
    if !missing.is_empty() {
        let lines: Vec<String> = missing.iter().map(|(n, by)| format!("{n} ({})", by.join("; "))).collect();
        bail!("Nothing was installed: {} {} missing. Download {} on a PC with internet (pip download <package> --only-binary=:all: --platform win_amd64 --python-version {PYTHON_MAJOR_MINOR}) and add {} with these.", lines.join(", "), if lines.len() == 1 { "wheel is" } else { "wheels are" }, if lines.len() == 1 { "it" } else { "them" }, if lines.len() == 1 { "it" } else { "them" });
    }
    let base = shipped(folder);
    for name in picked.keys() {
        if base.contains(name) {
            bail!("{name} is already part of the Python pack and cannot be replaced here. Nothing was installed.");
        }
    }
    let mut done = Vec::new();
    for (name, (wn, path, _)) in &picked {
        if have.contains_key(name) {
            remove_files(folder, name)?;
        }
        extract(path, &site_dir).with_context(|| format!("Could not install {name}. Check the pack folder can be written to; the package may be half unpacked, so remove it and add it again."))?;
        done.push(format!("{} {}", wn.name, wn.version));
    }
    Ok(Added { installed: done })
}

fn extract(wheel: &Path, site_dir: &Path) -> Result<()> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(wheel)?)?;
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let Some(rel) = f.enclosed_name() else { bail!("the wheel holds an unsafe path ({})", f.name()) };
        // `name.data/purelib|platlib/...` goes to site-packages; scripts, headers and data are not needed
        let mut comps = rel.components();
        let first = comps.next().map(|c| c.as_os_str().to_string_lossy().to_string()).unwrap_or_default();
        let target = if first.ends_with(".data") {
            let kind = comps.next().map(|c| c.as_os_str().to_string_lossy().to_string()).unwrap_or_default();
            if kind != "purelib" && kind != "platlib" {
                continue;
            }
            comps.as_path().to_path_buf()
        } else {
            rel.clone()
        };
        let out = site_dir.join(target);
        if f.is_dir() {
            std::fs::create_dir_all(&out)?;
        } else {
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mut o = std::fs::File::create(&out)?;
            std::io::copy(&mut f, &mut o)?;
        }
    }
    Ok(())
}

/// Packages (not `name`) that need `name`.
fn needed_by(folder: &Path, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (other, (_, dist)) in installed(folder) {
        if other == name {
            continue;
        }
        if let Ok(meta) = std::fs::read_to_string(site(folder).join(&dist).join("METADATA")) {
            if requirements(&meta).iter().any(|(r, _)| r == name) {
                out.push(other);
            }
        }
    }
    out
}

/// Takes a package away. Refused for what came with the pack and for what another package needs.
pub fn remove(folder: &Path, name: &str) -> Result<()> {
    let name = norm(name);
    if shipped(folder).contains(&name) {
        bail!("{name} came with the Python pack and cannot be removed here. Only packages you added can be removed.");
    }
    if !installed(folder).contains_key(&name) {
        bail!("{name} is not installed.");
    }
    let users = needed_by(folder, &name);
    if !users.is_empty() {
        bail!("{name} cannot be removed: {} still need{} it. Remove {} first.", users.join(", "), if users.len() == 1 { "s" } else { "" }, if users.len() == 1 { "that one" } else { "those" });
    }
    remove_files(folder, &name)
}

/// Deletes the files in the package's RECORD, then its dist-info and any empty folders left.
fn remove_files(folder: &Path, name: &str) -> Result<()> {
    let site_dir = site(folder);
    let Some((_, dist)) = installed(folder).get(name).cloned() else { return Ok(()) };
    let record = std::fs::read_to_string(site_dir.join(&dist).join("RECORD")).with_context(|| format!("{name} has no RECORD file, so it cannot be removed safely. Unpack the Python pack again."))?;
    let mut dirs = BTreeSet::new();
    for line in record.lines() {
        let path = line.split(',').next().unwrap_or("");
        if path.is_empty() || path.contains("..") || Path::new(path).is_absolute() {
            continue;
        }
        let full = site_dir.join(path);
        if full.is_file() {
            std::fs::remove_file(&full).with_context(|| format!("Could not delete {}. Close anything using Python and try again.", full.display()))?;
        }
        let mut p = full.parent().map(|p| p.to_path_buf());
        while let Some(d) = p {
            if d == site_dir || !d.starts_with(&site_dir) {
                break;
            }
            dirs.insert(d.clone());
            p = d.parent().map(|x| x.to_path_buf());
        }
    }
    let mut dirs: Vec<PathBuf> = dirs.into_iter().collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        let _ = std::fs::remove_dir(&d); // only if empty
    }
    let _ = std::fs::remove_dir_all(site_dir.join(&dist));
    Ok(())
}
