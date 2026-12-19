//! v6 F2: the project's step log. Every edit on every page goes through one change path (`MicroParquetApp::apply` in the UI),
//! which feeds Undo/Redo and writes one line here: the page, when, who and what changed. The lines are saved in the project file.
//!
//! This module only knows the lines; it has no UI. The written step language (E1) and the log editor (E2) build on it.

use serde::{Deserialize, Serialize};

/// One line of the step log.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct LogLine {
    /// The page the change was made on ("Data", "Visuals", "Dashboard studio" …).
    pub page: String,
    /// Local time of the change, `YYYY-MM-DD HH:MM:SS`.
    pub at: String,
    /// The Windows (or system) user who made it.
    pub who: String,
    /// What changed, in plain words ("Add Balance to Values", "Undo: Move tile").
    pub change: String,
}

/// How many changes can be undone, on each undo stack (a data tab's, and the one of the other pages).
pub const UNDO_LEVELS: usize = 100;

/// Undo/redo: the states as they were before each change, each with its plain label. Bounded to `UNDO_LEVELS`. Only the one
/// change path pushes to it.
#[derive(Clone, Debug)]
pub struct UndoStack<T> {
    undo: std::collections::VecDeque<(String, T)>,
    redo: Vec<(String, T)>,
}

impl<T> Default for UndoStack<T> {
    fn default() -> Self {
        Self { undo: Default::default(), redo: Vec::new() }
    }
}

impl<T> UndoStack<T> {
    /// Keeps `before` (the state before the change named `label`). A new change ends the redo chain.
    pub fn push(&mut self, label: impl Into<String>, before: T) {
        self.redo.clear();
        self.undo.push_back((label.into(), before));
        while self.undo.len() > UNDO_LEVELS {
            self.undo.pop_front();
        }
    }

    /// The state to go back to, with its label; `current` is kept for redo.
    pub fn undo(&mut self, current: T) -> Option<(String, T)> {
        let (label, prev) = self.undo.pop_back()?;
        self.redo.push((label.clone(), current));
        Some((label, prev))
    }

    /// The state to go forward to, with its label; `current` is kept for undo.
    pub fn redo(&mut self, current: T) -> Option<(String, T)> {
        let (label, next) = self.redo.pop()?;
        self.undo.push_back((label.clone(), current));
        Some((label, next))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_levels(&self) -> usize {
        self.undo.len()
    }

    pub fn next_undo_label(&self) -> Option<&str> {
        self.undo.back().map(|(l, _)| l.as_str())
    }

    pub fn next_redo_label(&self) -> Option<&str> {
        self.redo.last().map(|(l, _)| l.as_str())
    }
}

/// What a log line says for an undo of `label`.
pub fn undo_text(label: &str) -> String {
    format!("Undo: {label}")
}

/// What a log line says for a redo of `label`.
pub fn redo_text(label: &str) -> String {
    format!("Redo: {label}")
}

/// The user name the system gives (`USERNAME` on Windows, `USER` elsewhere). The log never guesses a person: with neither set
/// it says so.
pub fn who_now() -> String {
    ["USERNAME", "USER"]
        .iter()
        .find_map(|k| std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()))
        .unwrap_or_else(|| "Unknown user".to_string())
}

/// The local time now, as the log writes it.
pub fn time_now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// A line for a change made now by the current user.
pub fn line_now(page: &str, change: &str) -> LogLine {
    LogLine { page: page.to_string(), at: time_now(), who: who_now(), change: change.to_string() }
}

/// The lines as plain text, one per row: `time  who  page  change` (tab-separated), for a quick look or a copy.
pub fn to_text(lines: &[LogLine]) -> String {
    lines.iter().map(|l| format!("{}\t{}\t{}\t{}\n", l.at, l.who, l.page, l.change)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_has_page_time_who_and_change() {
        let l = line_now("Data", "Add step: Filter");
        assert_eq!(l.page, "Data");
        assert_eq!(l.change, "Add step: Filter");
        assert_eq!(l.at.len(), 19, "time is YYYY-MM-DD HH:MM:SS: {}", l.at);
        assert!(!l.who.is_empty());
    }

    #[test]
    fn undo_and_redo_lines_name_the_change() {
        assert_eq!(undo_text("Move tile"), "Undo: Move tile");
        assert_eq!(redo_text("Move tile"), "Redo: Move tile");
    }

    #[test]
    fn text_form_is_one_row_per_line() {
        let a = LogLine { page: "Visuals".into(), at: "2026-12-19 10:00:00".into(), who: "azam".into(), change: "Add Balance to Values".into() };
        assert_eq!(to_text(&[a.clone(), a]).lines().count(), 2);
    }
}
