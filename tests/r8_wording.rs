//! R8: no internal project name reaches the screen. The string literals of every non-test file under `src/` are searched for the
//! codes the plan and design documents use (phase and wave names, the design-system and OB3 phase codes, the old "Fail Loudly"
//! slogan). Comments may keep them; text a user can see may not.

use std::fs;
use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).expect("read src dir") {
        let p = e.expect("dir entry").path();
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Test code and the developer-only benchmark harness (which writes design notes, not screens).
fn skipped(p: &Path) -> bool {
    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    n.starts_with("render_tests") || n.ends_with("_tests.rs") || n == "tests.rs" || n.starts_with("ds0_")
}

/// The string literals on one line (plain `"..."` only; escapes are skipped over).
fn literals(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    let mut prev = ' ';
    while let Some(c) = chars.next() {
        if c == '/' && chars.peek() == Some(&'/') {
            break;
        }
        // a char literal such as '"' is not the start of a string
        if c == '"' && prev != '\'' {
            let mut lit = String::new();
            let mut esc = false;
            for d in chars.by_ref() {
                if esc {
                    esc = false;
                    lit.push(d);
                    continue;
                }
                if d == '\\' {
                    esc = true;
                    continue;
                }
                if d == '"' {
                    break;
                }
                lit.push(d);
            }
            out.push(lit);
            prev = '"';
            continue;
        }
        prev = c;
    }
    out
}

/// The internal code in `s`, if any.
fn internal_code(s: &str) -> Option<String> {
    for fixed in ["Fail Loudly", "Wave A", "Wave B", "Wave C", "Wave ABC", "Wave A/B/C"] {
        if s.contains(fixed) {
            return Some(fixed.to_string());
        }
    }
    let words: Vec<&str> = s.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    for (i, w) in words.iter().enumerate() {
        // OB3, OB3a, OB3d, DS1, DS8 ...
        for pre in ["OB", "DS"] {
            if let Some(rest) = w.strip_prefix(pre) {
                if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) && rest.chars().all(|c| c.is_ascii_alphanumeric()) && rest.len() <= 3 {
                    return Some(w.to_string());
                }
            }
        }
        // "Phase 8"
        if *w == "Phase" && words.get(i + 1).is_some_and(|n| n.chars().all(|c| c.is_ascii_digit())) {
            return Some(format!("Phase {}", words[i + 1]));
        }
    }
    None
}

#[test]
fn r8_no_phase_or_wave_codes_in_text_users_can_see() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut all = Vec::new();
    files(&root, &mut all);
    all.sort();
    let mut found = Vec::new();
    for f in all.iter().filter(|f| !skipped(f)) {
        let text = fs::read_to_string(f).expect("read source");
        let mut in_tests = false;
        for (n, line) in text.lines().enumerate() {
            let t = line.trim_start();
            if t.starts_with("#[cfg(test)]") {
                // the test module at the end of a file
                in_tests = true;
            }
            if in_tests || t.starts_with("//") || t.contains("env::var") || t.contains(".expect(") || t.contains("panic!(") || t.contains("assert") {
                continue;
            }
            for lit in literals(line) {
                if let Some(code) = internal_code(&lit) {
                    found.push(format!("{}:{}: \"{}\" ({code})", f.strip_prefix(&root).unwrap_or(f).display(), n + 1, lit));
                }
            }
        }
    }
    assert!(found.is_empty(), "internal names in user-visible text:\n{}", found.join("\n"));
}

#[test]
fn r8_the_search_finds_what_it_must() {
    assert_eq!(internal_code("Formula Measure Editor (OB3d)").as_deref(), Some("OB3d"));
    assert_eq!(internal_code("100% Offline · Fail Loudly").as_deref(), Some("Fail Loudly"));
    assert_eq!(internal_code("as before Phase 8, so").as_deref(), Some("Phase 8"));
    assert_eq!(internal_code("(DS1 derives)").as_deref(), Some("DS1"));
    assert_eq!(internal_code("Wave A chart").as_deref(), Some("Wave A"));
    assert_eq!(internal_code("Open DSN source"), None);
    assert_eq!(internal_code("Phase in the rate"), None);
    assert_eq!(literals(r#"x("a \"b\" c", 'x'); // "d""#), vec!["a \"b\" c".to_string()]);
}
