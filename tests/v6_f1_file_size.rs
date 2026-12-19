//! v6 F1: no source file grows too big to read and maintain.
//!
//! Every `.rs` file under `src/` and `tests/` is measured in lines:
//!  - over `WARN_LINES`: a warning is printed (the test still passes); split the file when you next work in it;
//!  - over `FAIL_LINES`: the test fails, unless the file is in `GRANDFATHERED` (files that were already that big
//!    when the rule came in, 19 Dec 2026). A grandfathered file may not grow past its recorded size, and once it is
//!    split below `FAIL_LINES` it must come off the list.

use std::fs;
use std::path::{Path, PathBuf};

const WARN_LINES: usize = 1_500;
const FAIL_LINES: usize = 2_500;

/// Files over `FAIL_LINES` when the rule came in, with their size then. Lower a size when a file shrinks; never raise
/// one, and never add a file.
const GRANDFATHERED: &[(&str, usize)] = &[
    ("src/app.rs", 2766),
    ("src/banking.rs", 2612),
    ("src/charts/layout.rs", 2737),
    ("src/engine.rs", 4517),
    ("src/models.rs", 3455),
    ("src/pdf_publications.rs", 3071),
    ("src/ui/render_tests_p6.rs", 2824),
    ("src/ui/render_tests_p8.rs", 3579),
    ("src/ui/render_tests_p9.rs", 4176),
    ("tests/review.rs", 2807),
];

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn no_source_file_is_too_big() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = Vec::new();
    files(&root.join("src"), &mut all);
    files(&root.join("tests"), &mut all);
    all.sort();
    assert!(!all.is_empty(), "no source files found under {}", root.display());

    let mut failures = Vec::new();
    for p in &all {
        let rel = p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/");
        let text = fs::read_to_string(p).unwrap_or_default();
        let lines = text.lines().count();
        let grand = GRANDFATHERED.iter().find(|(f, _)| *f == rel).map(|(_, n)| *n);
        match grand {
            Some(cap) if lines > cap => failures.push(format!("{rel}: {lines} lines, more than its recorded {cap}. Move code out instead of adding to it.")),
            Some(_) if lines <= FAIL_LINES => failures.push(format!("{rel}: now {lines} lines, under {FAIL_LINES}. Take it off GRANDFATHERED.")),
            Some(_) => eprintln!("warning: {rel} has {lines} lines (grandfathered; split it when you next work in it)"),
            None if lines > FAIL_LINES => failures.push(format!("{rel}: {lines} lines, over {FAIL_LINES}. Split it into smaller modules.")),
            None if lines > WARN_LINES => eprintln!("warning: {rel} has {lines} lines (over {WARN_LINES}); split it when you next work in it"),
            None => {}
        }
    }
    for (f, _) in GRANDFATHERED {
        assert!(root.join(f).exists(), "{f} is on GRANDFATHERED but no longer exists; take it off the list");
    }
    assert!(failures.is_empty(), "file size rule (CLAUDE.md, Clean code):\n{}", failures.join("\n"));
}
