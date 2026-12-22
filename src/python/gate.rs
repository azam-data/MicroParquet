//! v6 P5: asking before Python runs in a project that came from someone else.
//!
//! A project that holds Python (a step or a chart) is opened with Python switched off until the person says yes. The scripts
//! are fingerprinted; once allowed, the same scripts are not asked about again on this PC (the fingerprints are kept in
//! `<data folder>/python_trusted.txt`, never in the project). Any changed script asks again. While Python is off, a Python step
//! stops its table with the plain message below (it is never skipped) and a Python chart shows its last saved picture. The
//! editor's Run button is a person's own click on a script they can see, so it is not held back.

use std::sync::atomic::{AtomicBool, Ordering};

static OFF: AtomicBool = AtomicBool::new(false);

/// What a held-back step or chart says.
pub const OFF_MESSAGE: &str = "Python is switched off for this project. It came with Python scripts and was opened without allowing them. Open the project again and choose Allow Python to run them.";

/// Switches Python off (`true`) or on (`false`) for the project in the app.
pub fn set_off(off: bool) {
    OFF.store(off, Ordering::SeqCst);
}

/// True while the open project's Python is switched off.
pub fn is_off() -> bool {
    OFF.load(Ordering::SeqCst)
}

/// The error text of a held-back run, or `None` when Python may run.
pub fn held_back() -> Option<&'static str> {
    is_off().then_some(OFF_MESSAGE)
}

/// The plain text for a recipe that was not used because its Python was not allowed.
pub fn refused_text(name: &str) -> String {
    format!("The recipe \"{name}\" was not used: its Python scripts were not allowed.")
}

/// Every Python script in a project, found in its JSON (steps and chart scripts are fields named `script`).
pub fn scripts_in(project: &serde_json::Value) -> Vec<String> {
    fn walk(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::Object(m) => {
                for (k, x) in m {
                    match x {
                        serde_json::Value::String(s) if k == "script" && !s.trim().is_empty() => out.push(s.clone()),
                        _ => walk(x, out),
                    }
                }
            }
            serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(project, &mut out);
    out
}

/// One fingerprint for a set of scripts (order does not matter).
pub fn fingerprint(scripts: &[String]) -> String {
    let mut hashes: Vec<String> = scripts.iter().map(|s| blake3::hash(s.as_bytes()).to_hex().to_string()).collect();
    hashes.sort();
    blake3::hash(hashes.join("\n").as_bytes()).to_hex().to_string()
}

fn trust_file() -> std::path::PathBuf {
    crate::paths::data_dir().join("python_trusted.txt")
}

/// True when these scripts were allowed before on this PC.
pub fn is_trusted(fingerprint: &str) -> bool {
    std::fs::read_to_string(trust_file()).map(|t| t.lines().any(|l| l.trim() == fingerprint)).unwrap_or(false)
}

/// Keeps `fingerprint` as allowed. A file that cannot be written is not an error: the question is just asked again next time.
pub fn remember(fingerprint: &str) {
    if is_trusted(fingerprint) {
        return;
    }
    let path = trust_file();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(fingerprint);
    text.push('\n');
    let _ = std::fs::write(&path, text);
}

/// The same for the steps of a recipe file: the scripts of its Python steps and their fingerprint, when not allowed before.
pub fn needs_asking_steps(steps: &[crate::models::TransformStep]) -> Option<(usize, String)> {
    let scripts: Vec<String> = steps.iter().filter_map(|s| if let crate::models::TransformStep::PythonScript { script, .. } = s.inner() { Some(script.clone()) } else { None }).collect();
    if scripts.is_empty() {
        return None;
    }
    let fp = fingerprint(&scripts);
    (!is_trusted(&fp)).then_some((scripts.len(), fp))
}

/// What opening a project needs to ask: the scripts it holds and their fingerprint, or `None` when it holds none or they
/// were allowed before.
pub fn needs_asking(project: &serde_json::Value) -> Option<(usize, String)> {
    let scripts = scripts_in(project);
    if scripts.is_empty() {
        return None;
    }
    let fp = fingerprint(&scripts);
    (!is_trusted(&fp)).then_some((scripts.len(), fp))
}
