//! The project's saved code: named SQL queries, Python notebooks and Python scripts, kept in the project file as an archive of the code
//! behind its tables and charts. A Python notebook is a list of cells (code or text). As one script its cells are parted by
//! `# %%` lines, the mark other Python tools use too, so a step, a chart or a `.py` file opens again with its cells.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodeKind {
    Sql,
    /// Python in cells, each with its own result.
    Notebook,
    /// One Python text, run from the top.
    Script,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellKind {
    Code,
    /// Notes in Markdown; never run.
    Text,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CodeCell {
    pub kind: CellKind,
    pub text: String,
}

impl CodeCell {
    pub fn code(text: impl Into<String>) -> Self {
        CodeCell { kind: CellKind::Code, text: text.into() }
    }
    pub fn note(text: impl Into<String>) -> Self {
        CodeCell { kind: CellKind::Text, text: text.into() }
    }
}

/// One saved query, notebook or script. The name is its key: no two of one kind share it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SavedCode {
    pub name: String,
    pub kind: CodeKind,
    /// The name of the table it was last used on: that table's editor opens on it.
    pub table: String,
    /// A query or script has one code cell with its whole text.
    pub cells: Vec<CodeCell>,
}

const CODE_MARK: &str = "# %%";
const TEXT_MARK: &str = "# %% [markdown]";

fn mark_of(line: &str) -> Option<CellKind> {
    let rest = line.trim_end().strip_prefix(CODE_MARK)?;
    match rest.trim() {
        r if r.starts_with("[markdown]") || r.starts_with("[md]") => Some(CellKind::Text),
        _ if rest.is_empty() || rest.starts_with(' ') => Some(CellKind::Code),
        _ => None,
    }
}

/// The cells as one script. A single code cell is the script itself, letter for letter.
pub fn script_of(cells: &[CodeCell]) -> String {
    if let [CodeCell { kind: CellKind::Code, text }] = cells {
        return text.clone();
    }
    let mut out = String::new();
    for c in cells {
        let text = c.text.trim_end();
        match c.kind {
            CellKind::Code => out.push_str(&format!("{CODE_MARK}\n{text}\n\n")),
            CellKind::Text => {
                out.push_str(&format!("{TEXT_MARK}\n"));
                for l in text.lines() {
                    out.push_str(format!("# {l}").trim_end());
                    out.push('\n');
                }
                out.push('\n');
            }
        }
    }
    let end = out.trim_end().len();
    out.truncate(end);
    out.push('\n');
    out
}

/// The cells of a script: parted at its `# %%` lines; without one the whole script is one code cell.
pub fn cells_of(script: &str) -> Vec<CodeCell> {
    if !script.lines().any(|l| mark_of(l).is_some()) {
        return vec![CodeCell::code(script)];
    }
    let mut parts: Vec<(CellKind, Vec<&str>)> = vec![(CellKind::Code, Vec::new())];
    let mut marked = false;
    for l in script.lines() {
        match mark_of(l) {
            Some(k) => {
                // nothing but blank lines before the first mark is not a cell
                if !marked && parts.iter().all(|p| p.1.iter().all(|x| x.trim().is_empty())) {
                    parts.clear();
                }
                marked = true;
                parts.push((k, Vec::new()));
            }
            None => {
                if let Some(p) = parts.last_mut() {
                    p.1.push(l);
                }
            }
        }
    }
    parts
        .into_iter()
        .map(|(kind, lines)| {
            let lines: Vec<&str> = match kind {
                CellKind::Code => lines,
                CellKind::Text => lines.into_iter().map(|l| l.strip_prefix("# ").or(l.strip_prefix('#')).unwrap_or(l)).collect(),
            };
            CodeCell { kind, text: lines.join("\n").trim_end().to_string() }
        })
        .collect()
}

/// The code cells alone as one plain script, a blank line between them: no text cells and no `# %%` lines.
pub fn code_only(cells: &[CodeCell]) -> String {
    let parts: Vec<&str> = cells.iter().filter(|c| c.kind == CellKind::Code).map(|c| c.text.trim_matches('\n').trim_end()).filter(|t| !t.trim().is_empty()).collect();
    if parts.is_empty() { String::new() } else { parts.join("\n\n") + "\n" }
}

/// Which cell line `line` (from 1) of `script` is in, and its line in that cell, both from 1; `None` for a script of one cell.
pub fn locate(script: &str, line: usize) -> Option<(usize, usize)> {
    let (mut cell, mut at, mut seen, mut any) = (1usize, 0usize, false, false);
    for (i, l) in script.lines().enumerate() {
        if mark_of(l).is_some() {
            if any || seen {
                cell += 1;
            }
            any = true;
            at = 0;
        } else {
            at += 1;
            seen |= !any && !l.trim().is_empty();
        }
        if i + 1 == line {
            return (script.lines().any(|l| mark_of(l).is_some())).then_some((cell, at));
        }
    }
    None
}

/// A name not taken by another of its kind: `wanted`, else "wanted 2", "wanted 3"…
pub fn free_name(all: &[SavedCode], kind: CodeKind, wanted: &str) -> String {
    let taken = |n: &str| all.iter().any(|c| c.kind == kind && c.name.eq_ignore_ascii_case(n));
    let wanted = wanted.trim();
    if !taken(wanted) {
        return wanted.to_string();
    }
    (2..).map(|i| format!("{wanted} {i}")).find(|n| !taken(n)).unwrap_or_default()
}

/// Why `new` can't be the name of `old`; `Ok` when it can (or is the same).
pub fn check_name(all: &[SavedCode], kind: CodeKind, old: &str, new: &str) -> Result<(), String> {
    let new = new.trim();
    if new.is_empty() {
        return Err("Type a name.".to_string());
    }
    if all.iter().any(|c| c.kind == kind && c.name != old && c.name.eq_ignore_ascii_case(new)) {
        return Err(format!("There is already saved code named \"{new}\". Choose another name."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_become_a_script_and_come_back() {
        let cells = vec![CodeCell::note("# Balance check\n\nRead on the last date"), CodeCell::code("x = 1\n\nprint(x)"), CodeCell::code("df.head()")];
        let s = script_of(&cells);
        assert_eq!(s, "# %% [markdown]\n# # Balance check\n#\n# Read on the last date\n\n# %%\nx = 1\n\nprint(x)\n\n# %%\ndf.head()\n");
        assert_eq!(cells_of(&s), cells);
        assert_eq!(locate(&s, 9), Some((2, 3)), "print(x) is line 3 of cell 2");
        // one code cell is the script itself
        let one = "a = 1\n# 100 %% sure\n\n";
        assert_eq!(cells_of(one), vec![CodeCell::code(one)]);
        assert_eq!(script_of(&cells_of(one)), one);
        assert_eq!(locate(one, 1), None);
        // code before the first mark is a cell of its own
        let s = "import x\n# %%\ny = 2\n";
        assert_eq!(cells_of(s), vec![CodeCell::code("import x"), CodeCell::code("y = 2")]);
        assert_eq!(locate(s, 3), Some((2, 1)));
    }

    #[test]
    fn code_cells_become_a_plain_script() {
        let cells = vec![CodeCell::note("# Notes"), CodeCell::code("x = 1\n\n"), CodeCell::code("  \n"), CodeCell::code("\nfor i in df:\n    print(i)")];
        assert_eq!(code_only(&cells), "x = 1\n\nfor i in df:\n    print(i)\n");
        assert_eq!(code_only(&cells[..1]), "");
    }

    #[test]
    fn names_stay_apart() {
        let all = vec![SavedCode { name: "Loans query".into(), kind: CodeKind::Sql, table: String::new(), cells: vec![] }];
        assert_eq!(free_name(&all, CodeKind::Sql, "loans query"), "loans query 2");
        assert_eq!(free_name(&all, CodeKind::Script, "Loans query"), "Loans query");
        assert!(check_name(&all, CodeKind::Sql, "Other", "LOANS QUERY").is_err());
        assert!(check_name(&all, CodeKind::Sql, "Loans query", "Loans Query").is_ok());
        assert!(check_name(&all, CodeKind::Sql, "Loans query", " ").is_err());
    }
}
