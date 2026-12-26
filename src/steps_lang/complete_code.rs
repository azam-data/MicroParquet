//! v6 G4: what the SQL and Python editors offer while you type: the language's words, the open table and every table linked
//! in the Model by name, and their column names. Same box and keys as the step editor's (see `complete`).

use super::complete::{Completion, MAX_SUGGESTIONS, MIN_WORD};
use super::polars_names::{DATAFRAME_NAMES, EXPR_NAMES, PL_NAMES};
use std::collections::HashMap;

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
            // `b.` after `FROM x AS b` means x; a name used for two tables, or for none that is open, offers nothing
            let owner = match sql_aliases(&chars).get(&owner.to_lowercase()) {
                Some(Some(table)) => table.clone(),
                Some(None) => return None,
                None => owner,
            };
            for (shown, cols) in tables {
                if raw_name(lang, shown).eq_ignore_ascii_case(&owner) {
                    for c in cols {
                        add(if simple(c) { c.clone() } else { format!("\"{c}\"") }, &mut out);
                    }
                }
            }
        } else {
            // the real methods of what is before the dot; when that can't be told, nothing
            let names: &[&str] = match receiver(&chars, line_start, s - 1) {
                Some(Recv::Module) => PL_NAMES,
                Some(Recv::Frame) => DATAFRAME_NAMES,
                Some(Recv::Expr) => EXPR_NAMES,
                Some(Recv::Helper) => &["table", "output"],
                _ => &[],
            };
            for w in names {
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
        // a table's nickname is a word of its own in a script
        for (shown, _) in tables.iter().filter(|(s, _)| simple(s)) {
            add(shown.clone(), &mut out);
        }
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

/// What stands before a dot in Python.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Recv {
    /// `pl`
    Module,
    /// `df`, `pivotry.table("x")`, or a frame method's result
    Frame,
    /// `pl.col("x")` and the like
    Expr,
    /// `str`, `dt`, `list`... after an expression
    Namespace,
    /// `pivotry`
    Helper,
}

/// `pl` functions that give an expression (`pl.when` and `pl.struct` are left out: `when` gives a builder).
const PL_EXPR_FUNCS: &[&str] = &["col", "lit", "all", "first", "last", "len", "count", "sum", "mean", "min", "max", "median", "std", "var", "n_unique", "coalesce", "concat_str", "format"];
/// DataFrame methods that give a DataFrame again.
const FRAME_FUNCS: &[&str] =
    &["select", "filter", "with_columns", "sort", "head", "tail", "unique", "drop", "rename", "join", "drop_nulls", "fill_null", "limit", "slice", "reverse", "with_row_index", "clone"];
const NAMESPACES: &[&str] = &["str", "dt", "list", "arr", "struct", "cat", "bin", "name"];

/// What the text before the dot at char index `dot` is, read from the same line; None when it can't be told.
fn receiver(chars: &[char], line_start: usize, dot: usize) -> Option<Recv> {
    let mut e = dot;
    if e > line_start && chars[e - 1] == ')' {
        // a call: find its `(` (skipping quoted text), then the name before it
        let (mut depth, mut quote) = (0i32, None::<char>);
        let mut p = e;
        loop {
            if p <= line_start {
                return None;
            }
            p -= 1;
            let c = chars[p];
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == '"' || c == '\'' => quote = Some(c),
                None if c == ')' => depth += 1,
                None if c == '(' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                None => {}
            }
        }
        e = p;
        let name_end = e;
        while e > line_start && ident(chars[e - 1]) {
            e -= 1;
        }
        let name: String = chars[e..name_end].iter().collect();
        if name.is_empty() || e == line_start || chars[e - 1] != '.' {
            return None;
        }
        let owner = receiver(chars, line_start, e - 1)?;
        let name = name.as_str();
        return match owner {
            Recv::Module if PL_EXPR_FUNCS.contains(&name) => Some(Recv::Expr),
            Recv::Helper if name == "table" => Some(Recv::Frame),
            Recv::Frame if FRAME_FUNCS.contains(&name) => Some(Recv::Frame),
            Recv::Expr if EXPR_NAMES.contains(&name) => Some(Recv::Expr),
            Recv::Namespace if name != "meta" => Some(Recv::Expr),
            _ => None,
        };
    }
    let end = e;
    while e > line_start && ident(chars[e - 1]) {
        e -= 1;
    }
    let word: String = chars[e..end].iter().collect();
    if e > line_start && chars[e - 1] == '.' {
        // an attribute: only the namespaces of an expression are known
        let owner = receiver(chars, line_start, e - 1)?;
        return (owner == Recv::Expr && NAMESPACES.contains(&word.as_str())).then_some(Recv::Namespace);
    }
    match word.as_str() {
        "pl" => Some(Recv::Module),
        "df" => Some(Recv::Frame),
        "pivotry" => Some(Recv::Helper),
        _ => None,
    }
}

/// Table names the SQL gives another name: `FROM x AS b`, `FROM x b`, `JOIN y AS c`, read from the whole text. Keys are the
/// alias in lower case; the value is the table's name, or None when the same alias names two different tables.
fn sql_aliases(chars: &[char]) -> HashMap<String, Option<String>> {
    // words, "quoted names", and everything else, with notes and 'texts' left out
    let mut toks: Vec<(String, bool)> = Vec::new(); // (text, quoted)
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '-' && chars.get(i + 1) == Some(&'-') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '\'' {
            i += 1;
            while i < chars.len() && chars[i] != '\'' {
                i += 1;
            }
            i += 1;
            toks.push((String::new(), false));
        } else if c == '"' {
            let s = i + 1;
            i = s;
            while i < chars.len() && chars[i] != '"' {
                i += 1;
            }
            toks.push((chars[s..i.min(chars.len())].iter().collect(), true));
            i += 1;
        } else if ident(c) {
            let s = i;
            while i < chars.len() && ident(chars[i]) {
                i += 1;
            }
            toks.push((chars[s..i].iter().collect(), false));
        } else {
            if !c.is_whitespace() {
                toks.push((c.to_string(), false));
            }
            i += 1;
        }
    }
    let is_word = |t: &(String, bool)| t.1 || t.0.chars().next().is_some_and(|c| ident(c) && !c.is_ascii_digit());
    let is_kw = |t: &(String, bool)| !t.1 && crate::sql_run::KEYWORDS.iter().any(|k| k.eq_ignore_ascii_case(&t.0));
    let mut out: HashMap<String, Option<String>> = HashMap::new();
    for (n, t) in toks.iter().enumerate() {
        if t.1 || !(t.0.eq_ignore_ascii_case("FROM") || t.0.eq_ignore_ascii_case("JOIN")) {
            continue;
        }
        let Some(table) = toks.get(n + 1).filter(|t| is_word(t) && !is_kw(t)) else { continue };
        let mut a = n + 2;
        if toks.get(a).is_some_and(|t| !t.1 && t.0.eq_ignore_ascii_case("AS")) {
            a += 1;
        }
        let Some(alias) = toks.get(a).filter(|t| is_word(t) && !is_kw(t)) else { continue };
        let key = alias.0.to_lowercase();
        match out.get(&key) {
            Some(Some(prev)) if !prev.eq_ignore_ascii_case(&table.0) => {
                out.insert(key, None);
            }
            Some(_) => {}
            None => {
                out.insert(key, Some(table.0.clone()));
            }
        }
    }
    out
}
