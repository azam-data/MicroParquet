//! v6 P2: the Python editor's colours and Tidy, worked out from the text only (nothing is run).

pub use crate::sql_run::Tok;

/// The prototype's keyword list (`highlightCode` for 'python') with the rest of Python's own words.
pub(crate) const KEYWORDS: &[&str] = &[
    "import", "as", "def", "return", "for", "in", "if", "elif", "else", "from", "with", "True", "False", "None", "and", "or", "not", "is", "while", "try", "except",
    "finally", "raise", "lambda", "class", "pass", "break", "continue", "yield", "global", "assert", "del",
];
/// The prototype's function list.
pub(crate) const FUNCTIONS: &[&str] = &["pl", "col", "sum", "round", "alias", "group_by", "agg", "sort", "with_columns", "len", "output", "table"];

/// The pieces of `text` with what each one is, in order, covering the whole text.
pub fn tokens(text: &str) -> Vec<(usize, usize, Tok)> {
    let b = text.as_bytes();
    let mut out: Vec<(usize, usize, Tok)> = Vec::new();
    let mut push = |from: usize, to: usize, k: Tok| {
        if from >= to {
            return;
        }
        match out.last_mut() {
            Some(last) if last.2 == k && last.1 == from => last.1 = to,
            _ => out.push((from, to, k)),
        }
    };
    let mut i = 0;
    while i < b.len() {
        let ch = b[i];
        if ch == b'#' {
            let end = text[i..].find('\n').map_or(b.len(), |n| i + n);
            push(i, end, Tok::Comment);
            i = end;
        } else if ch == b'"' || ch == b'\'' {
            let triple = b.len() >= i + 3 && b[i + 1] == ch && b[i + 2] == ch;
            let end = if triple {
                let close: String = std::iter::repeat(ch as char).take(3).collect();
                text[i + 3..].find(close.as_str()).map_or(b.len(), |n| i + 3 + n + 3)
            } else {
                let mut j = i + 1;
                while j < b.len() && b[j] != ch && b[j] != b'\n' {
                    j += if b[j] == b'\\' { 2 } else { 1 };
                }
                (j + 1).min(b.len())
            };
            push(i, end, Tok::Text);
            i = end;
        } else if ch.is_ascii_alphabetic() || ch == b'_' {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            let w = &text[i..j];
            let k = if KEYWORDS.contains(&w) {
                Tok::Keyword
            } else if FUNCTIONS.contains(&w) {
                Tok::Function
            } else {
                Tok::Plain
            };
            push(i, j, k);
            i = j;
        } else if ch.is_ascii_digit() {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_digit() || b[j] == b'.' || b[j] == b'_') {
                j += 1;
            }
            push(i, j, Tok::Number);
            i = j;
        } else {
            let len = text[i..].chars().next().map_or(1, char::len_utf8);
            push(i, i + len, Tok::Plain);
            i += len;
        }
    }
    out
}

/// The prototype's Tidy: no spaces at line ends, at most one blank line in a row, one newline at the end. Tabs at a
/// line start become four spaces (Python refuses a mix).
pub fn tidy(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let body = line.trim_start_matches('\t');
        let tabs = line.len() - body.len();
        let l = format!("{}{}", "    ".repeat(tabs), body).trim_end().to_string();
        if l.is_empty() && lines.last().is_some_and(|p| p.is_empty()) {
            continue;
        }
        lines.push(l);
    }
    format!("{}\n", lines.join("\n").trim())
}

/// The script a new Python editor starts with: the prototype's example made for any table.
pub const STARTER: &str = "# Python step: df is the open table (a Polars DataFrame).\n# Change it, then hand it back with pivotry.output(df).\nimport polars as pl\n\ndf = pivotry.table()\nprint(df.shape)\npivotry.output(df)\n";
