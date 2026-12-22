//! v6 G4: what the SQL and Python editors offer while you type: the language's words, the open table and every table linked
//! in the Model by name, and their column names. Same box and keys as the step editor's (see `complete`).

use super::complete::{Completion, MAX_SUGGESTIONS, MIN_WORD};

/// Which language is being typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Sql,
    Python,
}

/// The Polars and helper words a script is offered besides Python's own (the prototype's list, and the common methods).
const PY_WORDS: &[&str] = &[
    "pl", "col", "lit", "when", "otherwise", "sum", "mean", "min", "max", "count", "len", "round", "alias", "cast", "over", "filter", "select", "group_by", "agg", "sort", "with_columns",
    "join", "unique", "drop", "rename", "head", "tail", "describe", "columns", "shape", "print", "output", "table", "pivotry.table", "pivotry.output", "df",
];

fn ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn simple(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !name.starts_with(|c: char| c.is_ascii_digit())
}

/// A table as the editor knows it: the text that names it in code (`shown`) and its column names.
fn raw_name(lang: Lang, shown: &str) -> String {
    match lang {
        Lang::Python => shown.strip_prefix("pivotry.table(\"").and_then(|s| s.strip_suffix("\")")).unwrap_or(shown).to_string(),
        Lang::Sql => shown.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(shown).to_string(),
    }
}

/// Offers words for the one before `cursor` (a char index). `tables` is `(how code names it, its columns)`, the open table first.
pub fn complete_code(lang: Lang, text: &str, cursor: usize, tables: &[(String, Vec<String>)]) -> Option<Completion> {
    let chars: Vec<char> = text.chars().collect();
    let cursor = cursor.min(chars.len());
    let line_start = chars[..cursor].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
    // inside a quoted text or a note? (SQL: "name" holds names, 'text' holds none, `--` is a note; Python: `#` is a note)
    let (mut quote, mut q_start) = (None::<char>, 0usize);
    let mut i = line_start;
    while i < cursor {
        let c = chars[i];
        match quote {
            Some(_) if c == '\\' && lang == Lang::Python => i += 1,
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                q_start = i + 1;
            }
            None if lang == Lang::Python && c == '#' => return None,
            None if lang == Lang::Sql && c == '-' && chars.get(i + 1) == Some(&'-') => return None,
            None => {}
        }
        i += 1;
    }
    let mut out: Vec<String> = Vec::new();
    if let Some(q) = quote {
        // a SQL 'text' is data, not a name
        if lang == Lang::Sql && q == '\'' {
            return None;
        }
        let start = q_start;
        let typed: String = chars[start..cursor].iter().collect();
        let low = typed.to_lowercase();
        let before: String = chars[line_start..q_start - 1].iter().collect();
        let names_tables = lang == Lang::Python && before.trim_end().ends_with("table(") || (lang == Lang::Sql && matches!(prev_word(&chars, q_start - 1).as_deref(), Some("FROM" | "JOIN")));
        let t_names = || tables.iter().map(|(s, _)| raw_name(lang, s));
        let c_names = || tables.iter().flat_map(|(_, c)| c.iter().cloned());
        let all: Vec<String> = if names_tables { t_names().collect() } else { c_names().chain(t_names()).collect() };
        for n in all {
            if n.to_lowercase().starts_with(&low) && n.to_lowercase() != low && !out.contains(&n) {
                out.push(n);
            }
        }
        out.truncate(MAX_SUGGESTIONS);
        return (typed.chars().count() >= 1 && !out.is_empty()).then_some(Completion { start, items: out });
    }
    let mut s = cursor;
    while s > line_start && ident(chars[s - 1]) {
        s -= 1;
    }
    let typed: String = chars[s..cursor].iter().collect();
    // after a dot (`t.` in SQL, `pl.` in Python) one letter is enough and the word belongs to what is before the dot
    let dot = s > line_start && chars[s - 1] == '.';
    if typed.chars().count() < if dot { 1 } else { MIN_WORD } {
        return None;
    }
    let start = s;
    let low = typed.to_lowercase();
    let mut add = |s: String, out: &mut Vec<String>| {
        // a name offered with quotes is matched without them
        let key = s.trim_start_matches('"').to_lowercase();
        if key.starts_with(&low) && key.trim_end_matches('"') != low && !out.contains(&s) && out.len() < MAX_SUGGESTIONS {
            out.push(s);
        }
    };
    let col = |c: &str| if lang == Lang::Python || !simple(c) { format!("\"{c}\"") } else { c.to_string() };
    if dot {
        // SQL `table.col`: that table's columns
        if lang == Lang::Sql {
            let mut e = s - 1;
            let b = e;
            while e > line_start && ident(chars[e - 1]) {
                e -= 1;
            }
            let owner: String = chars[e..b].iter().collect();
            for (shown, cols) in tables {
                if raw_name(lang, shown).eq_ignore_ascii_case(&owner) {
                    for c in cols {
                        add(if simple(c) { c.clone() } else { format!("\"{c}\"") }, &mut out);
                    }
                }
            }
        } else {
            for w in PY_WORDS.iter().filter(|w| !w.contains('.')) {
                add(w.to_string(), &mut out);
            }
        }
        return (!out.is_empty()).then_some(Completion { start, items: out });
    }
    let after_from = lang == Lang::Sql && matches!(prev_word(&chars, s).as_deref(), Some("FROM" | "JOIN"));
    let tables_first = |out: &mut Vec<String>, add: &mut dyn FnMut(String, &mut Vec<String>)| {
        for (shown, _) in tables {
            add(shown.clone(), out);
        }
    };
    let cols_of = |out: &mut Vec<String>, add: &mut dyn FnMut(String, &mut Vec<String>)| {
        for (_, cols) in tables {
            for c in cols {
                add(col(c), out);
            }
        }
    };
    let words = |out: &mut Vec<String>, add: &mut dyn FnMut(String, &mut Vec<String>)| match lang {
        Lang::Sql => {
            for w in crate::sql_run::KEYWORDS.iter().chain(crate::sql_run::FUNCTIONS) {
                add(w.to_string(), out);
            }
        }
        Lang::Python => {
            for w in crate::python::syntax::KEYWORDS.iter().chain(PY_WORDS) {
                add(w.to_string(), out);
            }
        }
    };
    if after_from {
        tables_first(&mut out, &mut add);
        words(&mut out, &mut add);
    } else if lang == Lang::Sql {
        cols_of(&mut out, &mut add);
        words(&mut out, &mut add);
        tables_first(&mut out, &mut add);
    } else {
        words(&mut out, &mut add);
        cols_of(&mut out, &mut add);
    }
    (!out.is_empty()).then_some(Completion { start, items: out })
}

/// The SQL word before char index `at` (capitals), skipping spaces, on any line.
fn prev_word(chars: &[char], at: usize) -> Option<String> {
    let mut e = at.min(chars.len());
    while e > 0 && chars[e - 1].is_whitespace() {
        e -= 1;
    }
    let end = e;
    while e > 0 && ident(chars[e - 1]) {
        e -= 1;
    }
    (e < end).then(|| chars[e..end].iter().collect::<String>().to_uppercase())
}
