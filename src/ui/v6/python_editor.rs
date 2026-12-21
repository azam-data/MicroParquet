//! v6 P2: the full-screen Python editor (Data ▸ View ▸ Python Editor, Ctrl+K). It is the step editor's dialog with the
//! Python pieces, as the prototype's `openIdeEditor('python')`: the Python toolbar, Python colours, snippets made from the
//! open table, and the live result with what the script printed. The script runs in the Python pack's own Python, in a
//! separate process (`micro_parquet::python`); Python is looked for only when this editor opens. Save as Step adds a
//! `PythonScript` step through the one change path, so undo, the step log and replay see it like any other step.

use super::step_editor::{Act, Kind, Pane, StepEditor};
use crate::ui::prelude::*;
use crate::ui::theme_steplog as t;
use crate::ui::v6::model::{galley, Mc};
use crate::ui::v6::words::pyeditor as w;
use micro_parquet::python::runner::PythonPreview;
use micro_parquet::python::{self, syntax, RunError};
use micro_parquet::step_replay::StepLogDone;

/// What the result pane holds after a run: the result, or why the script stopped, and what it printed.
#[derive(Clone, Debug)]
pub(crate) struct PyPane {
    pub result: Result<PythonPreview, RunError>,
}

/// A text as a Python string (JSON's quoting is valid Python).
fn quoted(name: &str) -> String {
    serde_json::to_string(name).unwrap_or_else(|_| format!("\"{name}\""))
}

/// The snippets: the prototype's three (a new column, a total by group, a top-5 share) made from the open table's own
/// columns, and the pandas way in and out.
pub(crate) fn snippets(cols: &[(String, bool, bool)]) -> Vec<(String, String)> {
    let mut v = Vec::new();
    let group = cols.iter().find(|c| !c.1 && !c.2).map(|c| c.0.clone());
    let number = cols.iter().find(|c| c.1).map(|c| c.0.clone());
    if let Some(n) = &number {
        let new = quoted(&format!("{n}_x100"));
        v.push((format!("New column from {n}"), format!("df = df.with_columns((pl.col({}) * 100).alias({new}))", quoted(n))));
    }
    if let (Some(g), Some(n)) = (&group, &number) {
        v.push((
            format!("Total {n} by {g}"),
            format!("df = (\n    df.group_by({})\n    .agg(pl.len().alias(\"Rows\"), pl.col({}).sum().alias(\"Total\"))\n    .sort(\"Total\", descending=True)\n)", quoted(g), quoted(n)),
        ));
    }
    if let Some(n) = &number {
        let q = quoted(n);
        v.push((format!("Top-5 share of {n}"), format!("top5_pct = df.sort({q}, descending=True).head(5)[{q}].sum() / df[{q}].sum() * 100\nprint(f\"Top 5 share: {{top5_pct:.2f}}%\")")));
    }
    v.push(("Work in pandas".to_string(), "pdf = df.to_pandas()\n# ... pandas code on pdf ...\ndf = pl.from_pandas(pdf)".to_string()));
    v
}

/// The editor's colours (`.tok-*`), from the Python tokens.
pub(super) fn highlight(text: &str, dark: bool, ink: egui::Color32) -> egui::text::LayoutJob {
    super::sql_editor::highlight_tokens(text, &syntax::tokens(text), dark, ink)
}

impl MicroParquetApp {
    fn py_columns(&self) -> Vec<(String, bool, bool)> {
        let Some(tab) = self.tabs.get(self.active_tab).filter(|t| !self.chart_tabs.contains_key(&t.id)) else { return Vec::new() };
        tab.cached_slice.get_columns().iter().map(|c| (c.name().to_string(), c.dtype().is_numeric(), c.dtype().is_temporal())).collect()
    }

    /// Opens the editor on the script kept from last time. Python is looked for now (files only, nothing is started);
    /// when it cannot be used the pane says what failed and what to ask IT, and the rest of the app carries on.
    pub(crate) fn open_python_editor(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab).filter(|t| !self.chart_tabs.contains_key(&t.id)) else {
            self.status_message = w::NO_TABLE.to_string();
            return;
        };
        let rows = format_with_commas(tab.cached_slice.height() as f64, 0);
        let ready = w::ready(&tab.title, &rows);
        let mut ed = StepEditor::new(Kind::Python, self.shell6.python_script.clone());
        ed.pane = match python::message(&python::check()) {
            None => Pane::Ready(ready),
            Some(why) => Pane::Message { ok: false, text: why },
        };
        ed.snippets = snippets(&self.py_columns());
        if let Some((name, _)) = self.linked_tables_for_editor().first() {
            ed.snippets.push((super::words::sqleditor::read_linked(name), format!("other = pivotry.table({})\nprint(other.head())", quoted(name))));
        }
        self.shell6.step_editor = Some(ed);
    }

    /// The script is kept when the editor closes, so nothing typed is lost.
    pub(crate) fn python_editor_keep(&mut self, text: &str) {
        self.shell6.python_script = text.to_string();
    }

    pub(crate) fn python_editor_act(&mut self, ctx: &egui::Context, act: &Act, text: &str) {
        match act {
            Act::Run => self.python_run(text, false),
            Act::SaveStep => self.python_run(text, true),
            Act::Cancel => {
                if let Some(id) = self.shell6.step_editor.as_mut().and_then(|e| e.job.take()) {
                    self.jobs.cancel(id);
                }
            }
            Act::ImportSql => self.python_import(),
            Act::ExportSql => self.python_export(text),
            Act::Tidy => {
                if let Some(e) = self.shell6.step_editor.as_mut() {
                    e.text = syntax::tidy(text);
                }
            }
            Act::Copy => {
                ctx.copy_text(text.to_string());
                self.status_message = "Copied the script.".to_string();
            }
            _ => {}
        }
    }

    /// Run Script, or Save as Step (which runs it first, so a script that stops is never added).
    fn python_run(&mut self, text: &str, save: bool) {
        let Some(tab) = self.tabs.get(self.active_tab).filter(|t| !self.chart_tabs.contains_key(&t.id)) else {
            return self.step_editor_say(false, w::NO_TABLE);
        };
        if self.shell6.step_editor.as_ref().is_some_and(|e| e.job.is_some()) {
            return;
        }
        let (tab_id, source, steps, script, temp) = (tab.id, tab.source.clone(), tab.steps.clone(), text.to_string(), self.paths.temp_dir.clone());
        self.python_editor_keep(text);
        self.step_editor_busy(w::BUSY);
        let id = self.jobs.submit(micro_parquet::jobs::JobKey::unique(micro_parquet::jobs::JobKind::StepLog), "Running the Python script", true, move |ctx| {
            let result = python::runner::preview_on_tab(&source, &steps, &script, &temp, &|| ctx.is_cancelled());
            Ok(micro_parquet::tab_jobs::JobOutput::StepLog(Box::new(StepLogDone::Python { tab_id, script, save, result })))
        });
        if let Some(e) = self.shell6.step_editor.as_mut() {
            e.job = Some(id);
        }
    }

    /// The run came back: show it, and for Save as Step add the step to the table it ran on.
    pub(crate) fn python_editor_done(&mut self, tab_id: u64, script: String, save: bool, result: Result<PythonPreview, RunError>) {
        if let Some(e) = self.shell6.step_editor.as_mut() {
            e.job = None;
        }
        let good = result.is_ok();
        let tables = result.as_ref().map(|r| r.tables.clone()).unwrap_or_default();
        self.step_editor_set_pane(Pane::Python(Box::new(PyPane { result })));
        if !(save && good) {
            return;
        }
        let Some(idx) = self.tab_position(tab_id) else { return };
        let title = self.tabs.get(idx).map(|t| t.title.clone()).unwrap_or_default();
        self.active_tab = idx;
        self.push_step_to_active_tab(micro_parquet::models::TransformStep::PythonScript { script, tables }, false);
        self.status_message = w::step_added(&title);
    }

    fn python_import(&mut self) {
        let Some(path) = self.pick_file("Python", &["py", "txt"]) else { return };
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                if let Some(e) = self.shell6.step_editor.as_mut() {
                    e.text = text;
                }
                self.step_editor_say(true, w::imported(&path.display().to_string()));
            }
            Err(e) => self.step_editor_say(false, format!("Could not read {}: {e}", path.display())),
        }
    }

    fn python_export(&mut self, text: &str) {
        let name = format!("{}_transform.py", micro_parquet::edition::APP_NAME.to_lowercase());
        let spec = crate::ui::save_dialog::SaveSpec::new("Python (*.py)", "py", &name);
        if let Some(p) = crate::ui::save_dialog::choose_save_path(&spec) {
            match std::fs::write(&p, text) {
                Ok(()) => self.step_editor_say(true, w::exported(&p.display().to_string())),
                Err(e) => self.step_editor_say(false, format!("Could not write {}: {e}", p.display())),
            }
        }
    }
}

/// The text above the result.
pub(super) fn pane_meta(pane: &Pane) -> String {
    match pane {
        Pane::Python(p) => match &p.result {
            Ok(r) => w::meta(r.table.millis, r.table.total_rows, r.table.rows.len(), r.reused),
            Err(_) => String::new(),
        },
        Pane::Busy(_) => String::new(),
        _ => crate::ui::v6::words::sqleditor::RES_META.to_string(),
    }
}

/// The result: why it stopped (red box), the table (as the SQL editor's), and under it what the script printed.
pub(super) fn result(ui: &mut egui::Ui, inner: egui::Rect, p: &PyPane, m: &Mc, say: impl Fn(&egui::Ui, egui::Rect, &mut f32, &str)) {
    let c = &m.c;
    let mut y = inner.top();
    let printed = match &p.result {
        Ok(r) => r.printed.as_str(),
        Err(e) => {
            say(ui, inner, &mut y, &e.message);
            e.printed.as_str()
        }
    };
    let out_h = if printed.trim().is_empty() { 0.0 } else if p.result.is_ok() { (inner.height() * t::PY_OUT_FRAC).max(t::PY_OUT_MIN_H) } else { (inner.bottom() - y).max(0.0) };
    if let Ok(r) = &p.result {
        let table = egui::Rect::from_min_max(egui::pos2(inner.left(), y), egui::pos2(inner.right(), (inner.bottom() - out_h - if out_h > 0.0 { t::PY_OUT_GAP } else { 0.0 }).max(y)));
        super::sql_editor::result_table(ui, table, &r.table, m);
    }
    if out_h <= 0.0 {
        return;
    }
    let area = egui::Rect::from_min_max(egui::pos2(inner.left(), inner.bottom() - out_h), inner.max);
    let lg = galley(ui, w::PRINTED, t::SLOG_RES_TABLE_TEXT, theme::family_semibold(), c.muted, None);
    ui.painter().galley(area.min, lg.clone(), c.muted);
    let body = egui::Rect::from_min_max(egui::pos2(area.left(), area.top() + lg.size().y + t::PY_OUT_LABEL_GAP), area.max);
    ui.painter().rect(body, egui::Rounding::same(t::SLOG_SNIP_RADIUS), c.surface, egui::Stroke::new(1.0_f32, c.border));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink(t::PY_OUT_PAD)));
    child.set_clip_rect(body.shrink(t::PY_OUT_PAD).intersect(ui.clip_rect()));
    egui::ScrollArea::both().id_salt("py_printed").auto_shrink([false, false]).stick_to_bottom(true).show(&mut child, |ui| {
        ui.label(egui::RichText::new(printed).font(egui::FontId::new(t::SLOG_SNIP_CODE, egui::FontFamily::Monospace)).color(c.text2));
    });
}
