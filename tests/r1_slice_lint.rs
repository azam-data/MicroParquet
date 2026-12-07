//! R1: no total, chart, formula, report or Auto-Explore may compute from `TabState.cached_slice`
//! (the ~100 rows on screen). Every other number comes from the full data engine.
//!
//! The rule, applied to every non-test file under `src/`:
//!  1. Library modules (everything outside `src/ui/`, `app.rs`, `models.rs`, `tab_jobs.rs`) never name
//!     `cached_slice`, except to set it.
//!  2. Elsewhere a use must be one of: setting the field; reading only the schema (columns, types, width,
//!     height); or carry `// slice-ok: <why it is only for display>` on the same or the previous line.
//!  3. A use that really does compute from the rows carries `// slice-debt: <what>`. Debt is counted and may
//!     not grow (`MAX_DEBT`); lower it when one is fixed.

use std::fs;
use std::path::{Path, PathBuf};

/// Known computations from the on-screen rows. Lower this when one is fixed; never raise it.
const MAX_DEBT: usize = 2;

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

fn is_test_file(p: &Path) -> bool {
    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    n.starts_with("render_tests") || n.ends_with("_tests.rs") || n == "tests.rs"
}

fn is_setter(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("cached_slice:") || t.contains("cached_slice = ") || t.contains(".cached_slice = ")
}

/// What follows `cached_slice` (the rest of the line plus the next two, whitespace removed) only asks for the schema.
fn schema_only(rest: &str) -> bool {
    let r: String = rest.chars().filter(|c| !c.is_whitespace()).collect();
    ["get_columns()", "get_column_names()", "width()", "height()", "is_empty()"].iter().any(|m| r.starts_with(&format!(".{m}")))
        || (r.starts_with(".column(") && r.contains(".dtype()"))
}

#[test]
fn nothing_computes_from_the_rows_on_screen() {
    let mut all = Vec::new();
    files(Path::new("src"), &mut all);
    all.sort();
    let (mut problems, mut debt) = (Vec::new(), Vec::new());
    for p in all.iter().filter(|p| !is_test_file(p)) {
        let text = fs::read_to_string(p).expect("read source");
        let lines: Vec<&str> = text.lines().collect();
        let path = p.to_string_lossy().replace('\\', "/");
        let allowed_here = path.starts_with("src/ui/") || ["src/app.rs", "src/models.rs", "src/tab_jobs.rs"].contains(&path.as_str());
        for (i, line) in lines.iter().enumerate() {
            let Some(at) = line.find("cached_slice") else { continue };
            if line.trim_start().starts_with("//") || line.contains("pub cached_slice") {
                continue;
            }
            let at_line = format!("{path}:{}", i + 1);
            if is_setter(line) {
                continue;
            }
            if !allowed_here {
                problems.push(format!("{at_line}: library code reads cached_slice; use the data engine"));
                continue;
            }
            let near = |m: &str| line.contains(m) || (i > 0 && lines[i - 1].contains(m));
            if near("// slice-debt:") {
                debt.push(at_line);
                continue;
            }
            if near("// slice-ok:") {
                continue;
            }
            let rest = format!("{} {} {}", &line[at + "cached_slice".len()..], lines.get(i + 1).unwrap_or(&""), lines.get(i + 2).unwrap_or(&""));
            if !schema_only(&rest) {
                problems.push(format!("{at_line}: reads the rows of cached_slice. Compute from the data engine (the tab's LazyFrame), or mark `// slice-ok: <display only>`"));
            }
        }
    }
    assert!(problems.is_empty(), "cached_slice is the ~100 rows on screen, never a source for numbers:\n{}", problems.join("\n"));
    assert!(debt.len() <= MAX_DEBT, "slice-debt grew to {} (max {MAX_DEBT}): {debt:?}", debt.len());
    assert!(debt.len() == MAX_DEBT, "slice-debt is {} now: lower MAX_DEBT in tests/r1_slice_lint.rs to {}", debt.len(), debt.len());
}

/// The lint itself works: a line that sums the slice is caught.
#[test]
fn the_lint_rule_catches_a_sum_over_the_slice() {
    assert!(!schema_only(".column(\"Balance\").unwrap().sum::<f64>()"));
    assert!(!schema_only(".clone() .group_by"));
    assert!(schema_only(".get_columns().iter().map(|c| c.name())"));
    assert!(schema_only("\n.get_columns()"));
    assert!(schema_only(".column(c).map(|s| s.dtype().clone())"));
}
