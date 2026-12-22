//! v6 E3/E5: what the step editor offers while you type (the prototype's `updateIdeAutocomplete`) and the guide's pages
//! (which commands belong to which page). The lists come from the guide, so a new command is offered without more work.

use super::guide::CommandGuide;
use super::{commands, log, PREV};

/// Suggestions are at most this many (prototype: `slice(0, 6)`).
pub const MAX_SUGGESTIONS: usize = 6;
/// A word is offered from this many letters (prototype: `{1,}` after the first letter).
pub const MIN_WORD: usize = 2;

/// What to offer for the word that ends at the cursor.
#[derive(Clone, Debug, PartialEq)]
pub struct Completion {
    /// Char index where the typed word starts: the suggestion replaces `start..cursor`.
    pub start: usize,
    /// The text each suggestion puts in.
    pub items: Vec<String>,
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.'
}

/// The word (command, `Prev` or name) around char index `at`, if there is one.
pub fn word_at(text: &str, at: usize) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let at = at.min(chars.len());
    let mut s = at;
    while s > 0 && word_char(chars[s - 1]) {
        s -= 1;
    }
    let mut e = at;
    while e < chars.len() && word_char(chars[e]) {
        e += 1;
    }
    let w: String = chars[s..e].iter().collect();
    let w = w.trim_matches('.').to_string();
    (!w.is_empty()).then_some(w)
}

/// Offers names for the word before `cursor` (a char index). In a note (after `//`) nothing is offered; inside a
/// "quoted" text only the open tables' column names are (without quotes); elsewhere the commands, `Prev` and the column
/// names (with quotes).
pub fn complete(text: &str, cursor: usize, columns: &[String]) -> Option<Completion> {
    complete_with_tables(text, cursor, columns, &[])
}

/// Like `complete`, and inside a "quoted" text the open tables' names are offered too (first after `Table(`, v6 G4).
pub fn complete_with_tables(text: &str, cursor: usize, columns: &[String], tables: &[String]) -> Option<Completion> {
    let chars: Vec<char> = text.chars().collect();
    let cursor = cursor.min(chars.len());
    let line_start = chars[..cursor].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
    // is the cursor in a note, or inside a quoted text? (a backslash escapes the next character)
    let (mut in_str, mut str_start) = (false, 0usize);
    let mut i = line_start;
    while i < cursor {
        match chars[i] {
            '\\' if in_str => i += 1,
            '"' => {
                in_str = !in_str;
                str_start = i + 1;
            }
            '/' if !in_str && chars.get(i + 1) == Some(&'/') => return None,
            _ => {}
        }
        i += 1;
    }
    let (start, typed, quoted) = if in_str {
        (str_start, chars[str_start..cursor].iter().collect::<String>(), true)
    } else {
        let mut s = cursor;
        while s > line_start && word_char(chars[s - 1]) {
            s -= 1;
        }
        while s < cursor && !(chars[s].is_alphabetic() || chars[s] == '_') {
            s += 1;
        }
        (s, chars[s..cursor].iter().collect::<String>(), false)
    };
    if typed.chars().count() < MIN_WORD {
        return None;
    }
    let low = typed.to_lowercase();
    let mut items: Vec<String> = Vec::new();
    let mut add = |s: String| {
        if s.to_lowercase() != low && !items.contains(&s) && items.len() < MAX_SUGGESTIONS {
            items.push(s);
        }
    };
    // at the start of a line a command is the likely word; further along it is a column name
    let at_line_start = !quoted && chars[line_start..start].iter().all(|c| c.is_whitespace());
    let by_name = |items_add: &mut dyn FnMut(String)| {
        let after_dot = |n: &str| n.split_once('.').map_or(n.to_lowercase(), |(_, r)| r.to_lowercase());
        let names = std::iter::once(log::TABLE).chain(commands().map(|c| c.name)).chain(super::guide_pages::all_commands().iter().map(|c| c.name));
        for n in names {
            if n.to_lowercase().starts_with(&low) || after_dot(n).starts_with(&low) {
                items_add(n.to_string());
            }
        }
        if PREV.to_lowercase().starts_with(&low) {
            items_add(PREV.to_string());
        }
    };
    let by_column = |items_add: &mut dyn FnMut(String)| {
        for c in columns {
            if c.to_lowercase().starts_with(&low) {
                items_add(if quoted { c.clone() } else { format!("\"{c}\"") });
            }
        }
    };
    if quoted {
        let after_table = chars[line_start..start.saturating_sub(1)].iter().collect::<String>().trim_end().ends_with("Table(");
        let by_table = |items_add: &mut dyn FnMut(String)| {
            for n in tables {
                if n.to_lowercase().starts_with(&low) {
                    items_add(n.clone());
                }
            }
        };
        if after_table {
            by_table(&mut add);
            by_column(&mut add);
        } else {
            by_column(&mut add);
            by_table(&mut add);
        }
    } else if at_line_start {
        by_name(&mut add);
        by_column(&mut add);
    } else {
        by_column(&mut add);
        by_name(&mut add);
    }
    (!items.is_empty()).then_some(Completion { start, items })
}

/// The commands the guide lists for a page of the log's list: the Data steps on Data, the page's own commands on Model and
/// Measures (v6 G3a), every command on All. The other pages save their changes as notes (until G3b and G3c), so they have none.
pub fn page_commands(page: &str) -> Vec<&'static CommandGuide> {
    let own = super::guide_pages::all_commands().iter().filter(move |c| page == "All" || c.kind == page);
    if page == "All" || page == "Data" {
        commands().chain(own).collect()
    } else {
        own.collect()
    }
}

/// A command's name as a title: `Table.RoundUp` is "Round up".
pub fn title(c: &CommandGuide) -> String {
    let (prefix, short) = c.name.split_once('.').unwrap_or(("", c.name));
    // the page commands Add, Edit and Delete say what they work on ("Add pivot"), so the list of All is not full of "Add"
    if matches!(short, "Add" | "Edit" | "Delete") && !prefix.is_empty() {
        return format!("{short} {}", prefix.to_lowercase());
    }
    let mut out = String::new();
    for (i, ch) in short.chars().enumerate() {
        if ch.is_uppercase() && i > 0 {
            out.push(' ');
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// The snippets of a page: a title and one line that reads back to the same step.
pub fn snippets(page: &str) -> Vec<(String, &'static str)> {
    page_commands(page).into_iter().map(|c| (title(c), c.example)).collect()
}
