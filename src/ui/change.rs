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

/// v6 M1: the model as the Model page changes it: the links, the as-of date and the calendar's settings.
pub(crate) type ModelUndoState = (Vec<micro_parquet::model::Link>, micro_parquet::model::AsOf, Option<micro_parquet::dates::CalendarSettings>, Vec<micro_parquet::model::PlanLink>, Vec<micro_parquet::measures::ColumnKind>);

/// What a change touched, as it was before it.
#[derive(Debug)]
pub(crate) enum Before {
    /// A data tab (by tab id): its steps, control column, summary choices and formats.
    Tab { id: u64, snap: TabSnapshot },
    /// The other pages: the shelves, the report, and the dashboard or the measures when the change touched them.
    Pages(Box<Shell6UndoSnapshot>),
    /// v6 S1: a change Undo does not take back (a tab closed, a setting): it is only written to the step log.
    NoUndo,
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

    /// v6 S1: a change that is logged but not undone (a tab closed, a setting changed).
    pub(crate) fn no_undo(page: Panel6, label: impl Into<String>) -> Self {
        Self { page, label: label.into(), before: Before::NoUndo }
    }
}

/// v6 S1: the settings whose changes go in the step log, because they change what the numbers and tables show. The theme, the
/// zoom and reduced motion are how one person likes to look at the app, so they are not logged.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LoggedSettings {
    pub units: NumberDisplayFormat,
    pub decimals: usize,
    pub summary_row: bool,
    pub calendar: micro_parquet::dates::CalendarSettings,
    pub toolbar_hidden: Vec<String>,
}

impl LoggedSettings {
    /// One log line per setting that differs in `after`.
    pub(crate) fn lines(&self, after: &Self) -> Vec<String> {
        let mut v = Vec::new();
        if self.units != after.units {
            v.push(format!("Set units to {}", crate::ui::v6::words::unit_short(after.units)));
        }
        if self.decimals != after.decimals {
            v.push(format!("Set decimal places to {}", after.decimals));
        }
        if self.summary_row != after.summary_row {
            v.push(if after.summary_row { "Show the summary row" } else { "Hide the summary row" }.to_string());
        }
        if self.calendar != after.calendar {
            v.push(format!("Set the calendar: {}", after.calendar.status_line()));
        }
        if self.toolbar_hidden != after.toolbar_hidden {
            v.push("Change the toolbar buttons".to_string());
        }
        v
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
            Before::NoUndo => label,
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

    /// v6 S1: the logged settings as they are now.
    pub(crate) fn logged_settings(&self) -> LoggedSettings {
        LoggedSettings {
            units: self.num_format,
            decimals: self.global_decimals,
            summary_row: self.show_summary_row,
            calendar: self.settings.calendar,
            toolbar_hidden: self.settings.toolbar_hidden.clone(),
        }
    }

    /// v6 S1: writes one log line per setting changed since `before` (on the page that is open).
    pub(crate) fn log_settings_changes(&mut self, before: LoggedSettings) {
        let page = self.shell6.active_panel;
        for line in before.lines(&self.logged_settings()) {
            self.apply(Change::no_undo(page, line));
        }
    }

    /// v6 S1: sets the unit money is shown in (the status bar's units menu and the Units commands).
    pub(crate) fn set_units(&mut self, f: NumberDisplayFormat) {
        let before = self.logged_settings();
        self.num_format = f;
        self.refresh_chart_scales();
        self.log_settings_changes(before);
    }

    /// Shows `text` as the currency beside units and headings (empty = none) and keeps it for next time.
    pub(crate) fn set_currency(&mut self, text: &str) {
        micro_parquet::numfmt::set_currency(text);
        self.settings.currency = micro_parquet::numfmt::currency();
        self.refresh_chart_scales();
        self.save_settings();
    }

    /// The step log's line for the currency, written once the box is left (not for every letter).
    pub(crate) fn log_currency(&mut self) {
        let line = match micro_parquet::numfmt::currency() {
            c if c.is_empty() => "Cleared the currency".to_string(),
            c => format!("Set currency to {c}"),
        };
        self.apply(Change::no_undo(self.shell6.active_panel, line));
    }

    /// v6 S1: renames tab `id` (an empty name is no change). Undo takes the old name back.
    pub(crate) fn rename_tab(&mut self, id: u64, name: &str) -> bool {
        let name = name.trim();
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return false;
        };
        let old = self.tabs.get(idx).map(|t| t.title.clone()).unwrap_or_default();
        let label = format!("Rename tab from '{old}'");
        let changed = self.edit_tab(idx, label, |t| {
            if name.is_empty() || t.title == name {
                return false;
            }
            t.title = name.to_string();
            true
        });
        changed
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

    /// A change to the decks (`before`: as they were).
    pub(crate) fn apply_slides_change(&mut self, label: impl Into<String>, before: micro_parquet::slides::SlideBook) {
        let mut snap = self.shell6.capture_undo_snapshot();
        snap.slides = Some(before);
        self.project.dirty = true;
        self.apply(Change::pages(Panel6::Slides, label, snap));
    }

    /// v6 M1: the model's links, as-of date and calendar settings as they are now.
    pub(crate) fn model_undo_state(&self) -> ModelUndoState {
        let m = &self.project.model;
        (m.links.clone(), m.as_of.clone(), m.calendar.as_ref().map(|c| c.settings), m.plans.clone(), micro_parquet::steps_lang::model_cmds::sorted_kinds(m.column_kinds.clone()))
    }

    /// v6 M1: a change to the model's links, as-of date or calendar settings (`before`: as they were).
    pub(crate) fn apply_model_change(&mut self, label: impl Into<String>, before: ModelUndoState) {
        let mut snap = self.shell6.capture_undo_snapshot();
        snap.model = Some(before);
        self.project.dirty = true;
        self.apply(Change::pages(Panel6::Model, label, snap));
    }

    /// v6 M1: puts the model back as it was (Undo, Redo). A link that changed is checked again; the calendar is rebuilt when its
    /// settings changed.
    pub(crate) fn restore_model_undo_state(&mut self, (links, as_of, settings, plans, kinds): ModelUndoState) {
        if plans != self.project.model.plans {
            self.project.model.plans = plans;
            self.project.dirty = true;
        }
        if kinds != micro_parquet::steps_lang::model_cmds::sorted_kinds(self.project.model.column_kinds.clone()) {
            self.project.model.column_kinds = kinds;
            self.project.dirty = true;
        }
        if links != self.project.model.links {
            self.project.model.links = links;
            self.project.model_ui.selected = None;
            self.project.dirty = true;
        }
        if as_of != self.project.model.as_of {
            self.project.model.as_of = as_of;
            self.project.dirty = true;
        }
        if let Some(s) = settings {
            if self.project.model.calendar.as_ref().is_some_and(|c| c.settings != s) {
                self.model_calendar_set_settings(s);
                self.project.dirty = true;
            }
        }
    }
}
