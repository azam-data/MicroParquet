//! A notebook cell's result, sent on: its table becomes a new table (with a pivot or a chart started from it), its picture a
//! Python chart. What is kept is code, not the rows on the screen: the notebook's cells from the top down to that result, as
//! one script that runs in a fresh Python. So the new table stays live, like any table made with a Python step.

use super::notebook::NbAct;
use super::step_editor::{Act, Pane};
use crate::ui::prelude::*;
use crate::ui::theme_steplog as t;
use crate::ui::v6::model::{button, button_size, galley, Look, Mc};
use crate::ui::v6::words::{notebook as w, pyeditor};
use micro_parquet::python::kernel::Output;
use micro_parquet::python::runner::PythonPreview;
use micro_parquet::saved_code::{script_of, CodeCell};
use micro_parquet::sql_run::{SqlPreview, PREVIEW_ROWS};
use micro_parquet::step_replay::{PySave, SendTo};

/// True when the table made again is the one the cell showed: the same columns and count, and the same rows when all of them
/// were shown (in any order: a group-by gives no fixed one).
fn same_table(shown: &SqlPreview, now: &SqlPreview) -> bool {
    if shown.columns != now.columns || shown.total_rows != now.total_rows {
        return false;
    }
    if shown.total_rows > PREVIEW_ROWS {
        return true;
    }
    let sorted = |p: &SqlPreview| {
        let mut rows = p.rows.clone();
        rows.sort();
        rows
    };
    sorted(shown) == sorted(now)
}

impl MicroParquetApp {
    /// Runs the notebook down to output `n` of cell `cell` and keeps that result as `save` says.
    pub(crate) fn notebook_send(&mut self, cell: u64, n: usize, save: PySave) {
        let Some(nb) = self.shell6.notebook.as_ref() else { return };
        let Some(i) = nb.cells.iter().position(|c| c.id == cell) else { return };
        let (keep, shown) = match nb.cells.get(i).and_then(|c| c.outputs.get(n)) {
            Some(Output::Table { table, keep }) => (keep.clone(), Some(table.clone())),
            Some(Output::Picture { keep, .. }) => (keep.clone(), None),
            _ => return,
        };
        let Some(keep) = keep else { return self.step_editor_say(false, w::NOT_ALONE) };
        let mut cells: Vec<CodeCell> = nb.cells.iter().take(i).map(|c| c.cell.clone()).collect();
        cells.push(CodeCell::code(keep));
        if let Some(e) = self.shell6.step_editor.as_mut().filter(|e| e.job.is_none()) {
            e.sent = shown;
        }
        self.python_run(&script_of(&cells), save);
    }

    /// The script gave its table: the notebook's table and steps, and the script as the last step, open as a new table.
    pub(super) fn notebook_sent(&mut self, tab_id: u64, step: TransformStep, now: &PythonPreview, to: SendTo) {
        let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id).cloned() else { return self.step_editor_say(false, pyeditor::NO_TABLE) };
        let shown = self.shell6.step_editor.as_mut().and_then(|e| e.sent.take());
        let title = crate::ui::tabs::unique_tab_title(&self.tabs, &w::sent_title(&tab.title));
        let mut steps = tab.steps.clone();
        steps.push(step);
        let id = self.create_tab_from_source_with(title.clone(), tab.source.clone(), steps, tab.col_formats.clone(), None);
        let line = w::sent(&title);
        self.apply(crate::ui::change::Change::no_undo(micro_parquet::shell6::Panel6::Data, line.clone()));
        let same = shown.is_none_or(|s| same_table(&s, &now.table));
        // nothing is built on a table that came out different: the person looks at it first
        if same && to != SendTo::Table {
            self.shell6.sent_tables.insert(id, to);
        }
        self.step_editor_say(same, if same { line } else { format!("{line} {}", w::DIFFERENT) });
    }

    /// A table is ready: when a notebook sent it for a pivot or a chart, that is started from it now.
    pub(crate) fn notebook_table_ready(&mut self, tab: u64) {
        let Some(to) = self.shell6.sent_tables.remove(&tab) else { return };
        // the notebook makes way for the page; it opens again as it was
        self.code_keep();
        self.shell6.step_editor = None;
        if to == SendTo::Pivot {
            self.new_pivot();
        } else {
            self.activate_panel6(micro_parquet::shell6::Panel6::Visuals);
            self.new_visual();
        }
    }
}

/// The buttons under a result: where a table or a picture can go.
pub(super) fn row(ui: &mut egui::Ui, o: &Output, cell: u64, n: usize, busy: bool, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let (keep, table) = match o {
        Output::Table { keep, .. } => (keep, true),
        Output::Picture { keep, .. } => (keep, false),
        _ => return,
    };
    let items: &[(&str, &str, PySave)] = if table {
        &[(w::TO_TABLE, w::TO_TABLE_TIP, PySave::NewTable(SendTo::Table)), (w::TO_PIVOT, w::TO_PIVOT_TIP, PySave::NewTable(SendTo::Pivot)), (w::TO_CHART, w::TO_CHART_TIP, PySave::NewTable(SendTo::Chart))]
    } else {
        &[(pyeditor::SAVE_AS_CHART, w::PICTURE_TIP, PySave::NewChart)]
    };
    let off = if keep.is_none() { Some(w::NOT_ALONE) } else { busy.then_some(w::SENDING) };
    let h = button_size(ui, w::TO_TABLE, true).y;
    ui.add_space(t::NB_OUT_GAP);
    let (line, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
    let mut x = line.left() + t::NB_CELL_PAD.x;
    if table {
        let g = galley(ui, w::SEND, theme::XS_BTN_TEXT, egui::FontFamily::Proportional, m.c.muted, None);
        ui.painter().galley(egui::pos2(x, line.center().y - g.size().y * 0.5), g.clone(), m.c.muted);
        x += g.size().x + t::SLOG_BTN_GAP;
    }
    for (label, tip, save) in items {
        let r = egui::Rect::from_min_size(egui::pos2(x, line.top()), button_size(ui, label, true));
        let mut resp = button(ui, r, label, Look::Plain, true, off, m);
        if off.is_none() {
            resp = resp.on_hover_text(*tip);
        }
        if resp.clicked() {
            acts.push(Act::Notebook(NbAct::Send(cell, n, *save)));
        }
        rects.push((format!("send:{cell}:{n}:{label}"), r));
        x = r.right() + t::SLOG_BTN_GAP;
    }
}

/// What the app says about the notebook, over its cells: text and colours, and whether it can be closed.
pub(super) fn message<'a>(pane: &'a Pane, m: &Mc) -> Option<(&'a str, egui::Color32, egui::Color32, bool)> {
    match pane {
        Pane::Message { ok: true, text } => Some((text, m.c.accent_soft, m.c.accent, true)),
        Pane::Message { ok: false, text } => Some((text, m.bad_soft, m.bad, true)),
        Pane::Busy(text) => Some((text, m.c.accent_soft, m.c.accent, false)),
        _ => None,
    }
}
