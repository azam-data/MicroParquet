//! v6 F2: the one change path. Every edit on every page is a [`Change`] that goes through [`MicroParquetApp::apply`], which
//! keeps the state before it for Undo, and writes one step-log line (page, time, who, change) that is saved in the project.
//! Undo and Redo write their own lines, so the log, the undo stacks and (from E2) replay never drift apart.
//!
//! Nothing else pushes to an undo stack or writes the log: `tests/v6_f2_change_path.rs` checks the source for it.
//! Screen code that has no access to the app (the Visuals shelves, the report widgets) hands its change to
//! `Shell6Ui::propose`; the app applies it at the end of the same frame.

use crate::ui::prelude::*;
use crate::ui::shell6::Shell6UndoSnapshot;
use micro_parquet::change::{line_now, redo_text, undo_text};
use micro_parquet::shell6::Panel6;
use micro_parquet::steps_edit::TabSnapshot;

/// The measures as they are (formula measures, and the model measures' folders and targets).
pub(crate) type MeasuresState = (Vec<micro_parquet::model::SavedFormulaMeasure>, std::collections::BTreeMap<String, micro_parquet::measures::MeasureMeta>);

/// What a change touched, as it was before it.
#[derive(Debug)]
pub(crate) enum Before {
    /// A data tab (by tab id): its steps, control column, summary choices and formats.
    Tab { id: u64, snap: TabSnapshot },
    /// The other pages: the shelves, the report, and the dashboard or the measures when the change touched them.
    Pages(Box<Shell6UndoSnapshot>),
}

/// One edit: the page it was made on, its plain label, and the state before it.
#[derive(Debug)]
pub(crate) struct Change {
    pub page: Panel6,
    pub label: String,
    pub before: Before,
}

impl Change {
    /// A change to the steps (or formats) of data tab `id`; `before` is the tab's state before it.
    pub(crate) fn tab(id: u64, before: TabSnapshot, label: impl Into<String>) -> Self {
        Self { page: Panel6::Data, label: label.into(), before: Before::Tab { id, snap: before } }
    }

    /// A change on another page; `before` is the pages' state before it.
    pub(crate) fn pages(page: Panel6, label: impl Into<String>, before: Shell6UndoSnapshot) -> Self {
        Self { page, label: label.into(), before: Before::Pages(Box::new(before)) }
    }
}

impl MicroParquetApp {
    /// The one change path: keeps the state before the change for Undo and writes the step-log line.
    pub(crate) fn apply(&mut self, change: Change) {
        let Change { page, label, before } = change;
        let text = match before {
            Before::Tab { id, snap } => {
                let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
                    return;
                };
                let text = format!("{label} (table '{}')", tab.title);
                tab.history.push(text.clone(), snap);
                text
            }
            Before::Pages(snap) => {
                self.shell6.undo_stack.push(label.clone(), *snap);
                label
            }
        };
        self.project.step_log.push(line_now(page.label(), &text));
    }

    /// Applies the changes screen code proposed this frame, in order.
    pub(crate) fn apply_pending_changes(&mut self) {
        for c in std::mem::take(&mut self.shell6.proposed) {
            self.apply(c);
        }
    }

    /// Writes the log line of an undo (`redo` false) or redo of `label`, made on `page`.
    pub(crate) fn log_undo(&mut self, page: Panel6, label: &str, redo: bool) {
        let text = if redo { redo_text(label) } else { undo_text(label) };
        self.project.step_log.push(line_now(page.label(), &text));
    }

    /// A change to data tab `idx`'s steps or formats: `edit` changes the tab and returns whether it changed anything; only
    /// then is the change applied. Returns what `edit` returned.
    pub(crate) fn edit_tab(&mut self, idx: usize, label: impl Into<String>, edit: impl FnOnce(&mut TabState) -> bool) -> bool {
        let Some(tab) = self.tabs.get_mut(idx) else {
            return false;
        };
        let (id, before) = (tab.id, tab.snapshot());
        if !edit(tab) {
            return false;
        }
        self.apply(Change::tab(id, before, label));
        true
    }

    /// The measures as they are, for the state before a change.
    pub(crate) fn measures_state(&self) -> MeasuresState {
        (self.project.model.formula_measures.clone(), self.project.model.measure_meta.clone())
    }

    /// A change to the measures (`before`: as they were).
    pub(crate) fn apply_measures_change(&mut self, label: String, before: MeasuresState) {
        let mut snap = self.shell6.capture_undo_snapshot();
        snap.measures = Some(before);
        self.apply(Change::pages(Panel6::Measures, label, snap));
    }

    /// A change to the dashboard (`before`: as it was).
    pub(crate) fn apply_dashboard_change(&mut self, label: impl Into<String>, before: &micro_parquet::dashboard::Dashboard) {
        let mut snap = self.shell6.capture_undo_snapshot();
        snap.dashboard = Some(Some(before.clone()));
        self.apply(Change::pages(Panel6::DashboardStudio, label, snap));
    }
}
