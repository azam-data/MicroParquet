//! v6 E4: runs a SQL query of the SQL editor on a tab's table (Polars SQL, the table is called `self`) and gives back the
//! first rows as text for the result pane, with the count of all rows and the time it took. The same query, added as a
//! step, is `TransformStep::SqlQuery`, so what the pane shows is what the step will make. v6 G2: the query also reads every
//! table linked in the project's Model by its tab name (`linked_tables`).

use crate::engine::{apply_single_step, compile_tab_lazy, friendly_step_error};
use crate::linked_tables::{self, StepTable, SELF_NAME};
use crate::models::{TabSource, TransformStep};
use polars::sql::SQLContext;
use anyhow::{anyhow, Result};
use polars::prelude::*;
use std::path::Path;
use std::time::Instant;

/// How many rows the result pane shows (the count of all rows is given beside them).
pub const PREVIEW_ROWS: usize = 200;

/// The first rows of a query's result, as text.
#[derive(Clone, Debug, PartialEq)]
pub struct SqlPreview {
    pub columns: Vec<String>,
    /// Per column: numbers are shown on the right.
    pub numeric: Vec<bool>,
    pub rows: Vec<Vec<String>>,
    /// Every row the query returns (more than `rows` when the result is longer than `PREVIEW_ROWS`).
    pub total_rows: usize,
    pub millis: u128,
}

/// The SQL step in the pipeline: `query` on the table so far (`self`) and on each model table the step saved, by its name
/// (v6 G2, `linked_tables::resolve`, which refuses a table that is gone or has changed).
pub fn run_step(lf: LazyFrame, query: &str, tables: &[StepTable]) -> Result<LazyFrame> {
    let mut ctx = SQLContext::new();
    for own in tables.iter().filter(|t| t.own) {
        ctx.register(&own.name, lf.clone());
    }
    ctx.register(SELF_NAME, lf);
    for (name, t) in linked_tables::resolve(tables, "SQL")? {
        ctx.register(&name, t);
    }
    ctx.execute(query).map_err(|e| {
        let text = e.to_string();
        if text.contains("relation") && text.contains("not found") {
            anyhow!("SQL: {text}. The open table is self; another table is read by its nickname, or by its tab name in double quotes when the Model links it, for example \"Branch master\".")
        } else {
            anyhow!("SQL execution failed (use table name 'self'): {text}")
        }
    })
}

/// The step the SQL editor makes of `query`: the query with the model tables it reads, and their columns now. Runs on the
/// worker, which sees the open project's model. `own` is the nickname of the open table.
pub fn step_for(query: &str, own: Option<&str>) -> Result<TransformStep> {
    let names = linked_tables::names_in_sql(query, &linked_tables::model_tables());
    Ok(TransformStep::SqlQuery { query: query.to_string(), tables: linked_tables::record(&names, own, "SQL")? })
}

/// Runs `query` on the table made by `steps` of `source`. A query that cannot run says why, in one plain line.
pub fn run_sql_preview(source: &TabSource, steps: &[TransformStep], query: &str, own: Option<&str>, temp_dir: &Path) -> Result<SqlPreview> {
    let query = query.trim();
    if query.is_empty() {
        return Err(anyhow!("Type a query first. The table is called self, for example SELECT * FROM self LIMIT 100."));
    }
    let started = Instant::now();
    let base = compile_tab_lazy(source, steps, temp_dir)?;
    let result = apply_single_step(base, &step_for(query, own)?).map_err(|e| anyhow!("{}", friendly_step_error(&e)))?;
    let total = result.clone().select([len().alias("n")]).collect().map_err(|e| anyhow!("{}", friendly_step_error(&e.into())))?;
    let total_rows = total.column("n").ok().and_then(|c| c.get(0).ok()).and_then(|v| v.try_extract::<u64>().ok()).ok_or_else(|| anyhow!("The number of rows could not be counted."))? as usize;
    let df = result.limit(PREVIEW_ROWS as u32).collect().map_err(|e| anyhow!("{}", friendly_step_error(&e.into())))?;
    preview_of(&df, total_rows, started.elapsed().as_millis())
}

/// The first `PREVIEW_ROWS` rows of `df` as text for the result pane (v6 P2: the Python editor uses it too).
pub fn preview_of(df: &DataFrame, total_rows: usize, millis: u128) -> Result<SqlPreview> {
    let df = df.head(Some(PREVIEW_ROWS));
    let columns: Vec<String> = df.get_column_names().iter().map(|c| c.to_string()).collect();
    let numeric: Vec<bool> = df.get_columns().iter().map(|c| c.dtype().is_numeric()).collect();
    let mut rows = Vec::with_capacity(df.height());
    for i in 0..df.height() {
        let mut row = Vec::with_capacity(columns.len());
        for c in df.get_columns() {
            row.push(cell_text(c, i)?);
        }
        rows.push(row);
    }
    Ok(SqlPreview { columns, numeric, rows, total_rows, millis })
}

/// Row `i` of a column as the result pane shows it: whole numbers and amounts with thousands commas (never a silent 0.00
/// for a value that is not zero), blanks for missing values, text as it is.
pub fn cell_text(c: &Series, i: usize) -> Result<String> {
    let v = c.get(i).map_err(|e| anyhow!("Row {} could not be read: {e}", i + 1))?;
    if matches!(v, AnyValue::Null) {
        return Ok(String::new());
    }
    let dtype = c.dtype();
    if dtype.is_float() {
        if let Ok(x) = v.try_extract::<f64>() {
            return Ok(match x {
                x if x.is_nan() => "NaN".to_string(),
                x if x.is_infinite() => if x > 0.0 { "inf".to_string() } else { "-inf".to_string() },
                x if x != 0.0 && x.abs() < 0.005 => format!("{x}"),
                x => crate::models::format_with_commas(x, 2),
            });
        }
    } else if dtype.is_integer() {
        if let Ok(x) = v.try_extract::<i128>() {
            return Ok(group_digits(&x.to_string()));
        }
    }
    Ok(c.str_value(i).map_err(|e| anyhow!("Row {} could not be read: {e}", i + 1))?.to_string())
}

/// "-1234567" as "-1,234,567".
fn group_digits(s: &str) -> String {
    let (sign, digits) = match s.strip_prefix('-') {
        Some(d) => ("-", d),
        None => ("", s),
    };
    let n = digits.len();
    let mut out = String::from(sign);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}


// ------------------------------------------------------------------------------------------ the text of a query

/// What a piece of query text is, for the editor's colours (prototype `.tok-*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tok {
    Plain,
    Keyword,
    Function,
    Text,
    Number,
    Comment,
}

pub(crate) const KEYWORDS: &[&str] = &[
    "SELECT", "FROM", "LEFT", "RIGHT", "INNER", "FULL", "OUTER", "CROSS", "JOIN", "ON", "WHERE", "GROUP", "BY", "ORDER", "HAVING", "DESC", "ASC", "AS", "LIMIT", "OFFSET", "CASE", "WHEN", "THEN", "ELSE",
    "END", "AND", "OR", "NOT", "IN", "IS", "NULL", "LIKE", "BETWEEN", "DISTINCT", "UNION", "ALL", "WITH", "OVER", "PARTITION", "USING",
];
pub(crate) const FUNCTIONS: &[&str] = &["SUM", "COUNT", "AVG", "ROUND", "MIN", "MAX", "COALESCE", "ABS", "CAST", "LOWER", "UPPER", "LENGTH", "SUBSTR", "TRIM", "CONCAT", "FLOOR", "CEIL"];
/// The keywords the Tidy button writes in capitals (the prototype's list; "LEFT JOIN" and the like come out of the words).
const TIDY_WORDS: &[&str] = &["SELECT", "FROM", "LEFT", "INNER", "JOIN", "WHERE", "GROUP", "BY", "ORDER", "LIMIT"];

/// Cuts `text` into pieces `(from, to, kind)` that together cover it. A `--` note, a 'text' and a "column name" are one
/// piece each, so nothing inside them is taken for a keyword.
pub fn tokens(text: &str) -> Vec<(usize, usize, Tok)> {
    let b = text.as_bytes();
    let mut out: Vec<(usize, usize, Tok)> = Vec::new();
    let mut push = |from: usize, to: usize, k: Tok| {
        if to > from {
            out.push((from, to, k));
        }
    };
    let (mut i, mut plain) = (0, 0);
    while i < b.len() {
        let c = b[i];
        let prev_word = i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
        let found = if c == b'-' && b.get(i + 1) == Some(&b'-') {
            Some((text[i..].find('\n').map_or(b.len(), |n| i + n), Tok::Comment))
        } else if c == b'\'' || c == b'"' {
            let mut j = i + 1;
            while j < b.len() && b[j] != c {
                j += 1;
            }
            Some(((j + 1).min(b.len()), Tok::Text))
        } else if c.is_ascii_digit() && !prev_word {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_digit() || b[j] == b'.') {
                j += 1;
            }
            Some((j, Tok::Number))
        } else if (c.is_ascii_alphabetic() || c == b'_') && !prev_word {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            let w = text[i..j].to_ascii_uppercase();
            if KEYWORDS.contains(&w.as_str()) {
                Some((j, Tok::Keyword))
            } else if FUNCTIONS.contains(&w.as_str()) && text[j..].trim_start().starts_with('(') {
                Some((j, Tok::Function))
            } else {
                i = j;
                continue;
            }
        } else {
            i += 1;
            continue;
        };
        if let Some((end, kind)) = found {
            push(plain, i, Tok::Plain);
            push(i, end, kind);
            i = end;
            plain = end;
        }
    }
    push(plain, b.len(), Tok::Plain);
    out
}

/// The Tidy button: no spaces at the end of a line, no run of blank lines, the main keywords in capitals (never inside a
/// 'text', a "column name" or a `--` note), one new line at the end.
pub fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (from, to, kind) in tokens(text) {
        let piece = &text[from..to];
        if kind == Tok::Keyword && TIDY_WORDS.contains(&piece.to_ascii_uppercase().as_str()) {
            out.push_str(&piece.to_ascii_uppercase());
        } else {
            out.push_str(piece);
        }
    }
    let lines: Vec<&str> = out.lines().map(|l| l.trim_end()).collect();
    let mut joined = String::new();
    let mut blanks = 0;
    for l in lines {
        if l.is_empty() {
            blanks += 1;
            if blanks > 1 {
                continue;
            }
        } else {
            blanks = 0;
        }
        joined.push_str(l);
        joined.push('\n');
    }
    format!("{}\n", joined.trim())
}

/// The join kinds' names in the join dialog (kept here so `models.rs` stays under its size cap).
impl crate::models::SqlJoinKind {
    pub fn label(&self) -> &'static str {
        match self {
            crate::models::SqlJoinKind::Left => "LEFT JOIN (All Left + Matching Right)",
            crate::models::SqlJoinKind::Inner => "INNER JOIN (Matching Rows Only)",
            crate::models::SqlJoinKind::Full => "FULL OUTER JOIN (All Rows Both Sides)",
            crate::models::SqlJoinKind::Anti => "ANTI JOIN (Rows in Left MISSING in Right)",
            crate::models::SqlJoinKind::Semi => "SEMI JOIN (Rows in Left PRESENT in Right)",
            crate::models::SqlJoinKind::Append => "APPEND (Second Tab's Rows Under the First's)",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_numbers_get_commas() {
        assert_eq!(group_digits("1234567"), "1,234,567");
        assert_eq!(group_digits("-999"), "-999");
        assert_eq!(group_digits("-1000"), "-1,000");
        assert_eq!(group_digits("0"), "0");
    }

    #[test]
    fn a_small_value_is_never_shown_as_zero() {
        let s = Series::new("x".into(), &[0.0004_f64, 1234.5, f64::NAN]);
        assert_eq!(cell_text(&s, 0).unwrap(), "0.0004");
        assert_eq!(cell_text(&s, 1).unwrap(), "1,234.50");
        assert_eq!(cell_text(&s, 2).unwrap(), "NaN");
        let n = Series::new("n".into(), &[Some(1_234_567_i64), None]);
        assert_eq!(cell_text(&n, 0).unwrap(), "1,234,567");
        assert_eq!(cell_text(&n, 1).unwrap(), "");
    }

    #[test]
    fn tidy_writes_keywords_in_capitals_but_leaves_text_and_notes_alone() {
        let t = tidy("select \"from\", 'where x'   from self -- group by it  \n\n\n\nlimit 5");
        assert_eq!(t, "SELECT \"from\", 'where x'   FROM self -- group by it\n\nLIMIT 5\n");
    }

    #[test]
    fn tokens_cover_the_text_and_find_the_pieces() {
        let q = "SELECT SUM(Balance) -- total\nFROM self WHERE x = 'a' AND y > 12.5";
        let toks = tokens(q);
        assert_eq!(toks.iter().map(|(a, b, _)| &q[*a..*b]).collect::<String>(), q);
        let of = |w: &str| toks.iter().find(|(a, b, _)| &q[*a..*b] == w).map(|t| t.2);
        assert_eq!(of("SELECT"), Some(Tok::Keyword));
        assert_eq!(of("SUM"), Some(Tok::Function));
        assert_eq!(of("-- total"), Some(Tok::Comment));
        assert_eq!(of("'a'"), Some(Tok::Text));
        assert_eq!(of("12.5"), Some(Tok::Number));
        assert_eq!(of("Balance"), None);
    }
}

