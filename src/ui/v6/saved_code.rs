//! The saved code beside the SQL and Python editors: the project's named queries and notebooks, and under them every query and
//! script its steps and charts use. The editor is always on one of them; what is typed is kept when the editor runs it, goes to
//! another or closes, so nothing has to be saved by hand. The code itself is `Project::saved_code`.

use super::step_editor::{Act, Kind, StepEditor};
use crate::ui::prelude::*;
use crate::ui::theme_steplog as t;
use crate::ui::v6::model::{button, button_size, caps, galley, line_h, select_popup, Look, Mc};
use crate::ui::v6::words::savedcode as w;
use micro_parquet::saved_code::{self as code, CodeCell, CodeKind, SavedCode};

/// Where a piece of code is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UsedAt {
    /// Step `1` (from 0) of table tab `0`.
    Step(u64, usize),
    /// A Python chart (its tab).
    Chart(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CodeAct {
    New,
    Open(String),
    /// Open a copy of what a step or chart runs.
    Copy(UsedAt),
    Duplicate(String),
    Rename(String, String),
    Delete(String),
}

/// What the list shows this frame.
pub(crate) struct CodeList {
    saved: Vec<String>,
    used: Vec<(String, UsedAt)>,
    in_project: bool,
}

fn kind_of(k: Kind) -> CodeKind {
    if k == Kind::Sql { CodeKind::Sql } else { CodeKind::Python }
}

fn cells_of(kind: CodeKind, text: &str) -> Vec<CodeCell> {
    match kind {
        CodeKind::Sql => vec![CodeCell::code(text)],
        CodeKind::Python => code::cells_of(text),
    }
}

fn starter(kind: CodeKind) -> String {
    match kind {
        CodeKind::Sql => crate::ui::v6::words::sqleditor::STARTER.to_string(),
        CodeKind::Python => micro_parquet::python::syntax::STARTER.to_string(),
    }
}

/// Says which code a notebook's cells and running Python belong to.
fn session(ed: &StepEditor) -> String {
    format!("{:?} {} {:?}", ed.note, ed.table.0, ed.py_chart)
}

impl MicroParquetApp {
    pub(crate) fn code_list(&self, kind: Kind) -> CodeList {
        let k = kind_of(kind);
        let mut used = Vec::new();
        for tab in self.tabs.iter().filter(|t| !self.chart_tabs.contains_key(&t.id)) {
            for (i, s) in tab.steps.iter().enumerate() {
                let is = match s.inner() {
                    TransformStep::SqlQuery { .. } => k == CodeKind::Sql,
                    TransformStep::PythonScript { .. } => k == CodeKind::Python,
                    _ => false,
                };
                if is {
                    used.push((w::step(&tab.title, i + 1), UsedAt::Step(tab.id, i)));
                }
            }
        }
        if k == CodeKind::Python {
            for tab in self.tabs.iter().filter(|t| self.visual_spec(t.id).is_some_and(|s| s.python.is_some())) {
                used.push((tab.title.clone(), UsedAt::Chart(tab.id)));
            }
        }
        CodeList { saved: self.project.saved_code.iter().filter(|c| c.kind == k).map(|c| c.name.clone()).collect(), used, in_project: self.project.active }
    }

    fn code_at(&self, at: UsedAt) -> Option<String> {
        match at {
            UsedAt::Step(tab, i) => match self.tabs.iter().find(|t| t.id == tab)?.steps.get(i)?.inner() {
                TransformStep::SqlQuery { query, .. } => Some(query.clone()),
                TransformStep::PythonScript { script, .. } => Some(script.clone()),
                _ => None,
            },
            UsedAt::Chart(id) => self.visual_spec(id)?.python.map(|p| p.script),
        }
    }

    fn saved(&self, kind: CodeKind, name: &str) -> Option<&SavedCode> {
        self.project.saved_code.iter().find(|c| c.kind == kind && c.name == name)
    }

    /// Opens the editor `ed` on table tab `id`: on the code last used on it, else as it comes. A chart's script is kept by the
    /// chart (Save Chart), not in the list.
    pub(crate) fn code_begin(&mut self, mut ed: StepEditor, id: u64, title: &str) {
        let k = kind_of(ed.kind);
        ed.table = (id, title.to_string());
        ed.draft = w::draft(title, k == CodeKind::Sql);
        ed.first_pane = ed.pane.clone();
        if ed.py_chart.is_none() {
            let last = self.shell6.code_last.get(&(k == CodeKind::Sql, id)).and_then(|n| self.saved(k, n)).or_else(|| self.project.saved_code.iter().rev().find(|c| c.kind == k && c.table == title));
            if let Some(c) = last {
                ed.text = code::script_of(&c.cells);
                ed.note = Some(c.name.clone());
            }
            ed.shown = ed.text.clone();
        }
        self.code_session(&ed, false);
        self.shell6.step_editor = Some(ed);
        self.notebook_check_table();
    }

    /// Keeps the notebook that is open when it is this code's (reopened as it was, Python still running), else starts a new one.
    /// `same`: it is the same code under another name.
    fn code_session(&mut self, ed: &StepEditor, same: bool) {
        if ed.kind != Kind::Python {
            return;
        }
        let key = session(ed);
        match self.shell6.notebook.as_mut() {
            Some(nb) if same || nb.session == key => nb.session = key,
            _ => self.shell6.notebook = Some(super::notebook::Notebook::new(key)),
        }
    }

    /// Keeps what is in the editor under its name. New code gets its name the first time it differs from what it started as.
    pub(crate) fn code_keep(&mut self) {
        let Some(mut ed) = self.shell6.step_editor.take() else { return };
        if ed.kind != Kind::Steps && ed.py_chart.is_none() {
            let k = kind_of(ed.kind);
            let cells = cells_of(k, &ed.text);
            let what = w::what(k == CodeKind::Sql);
            match &ed.note {
                Some(name) => {
                    if let Some(c) = self.project.saved_code.iter_mut().find(|c| c.kind == k && c.name == *name) {
                        let changed = c.cells != cells;
                        if changed || c.table != ed.table.1 {
                            c.cells = cells;
                            c.table = ed.table.1.clone();
                        }
                        if changed {
                            self.code_log(format!("Changed the {what} '{name}'"));
                        }
                    }
                }
                None if ed.text != ed.shown && !ed.text.trim().is_empty() => {
                    let name = self.code_add(k, &ed.draft.clone(), &ed.table.1.clone(), cells);
                    ed.note = Some(name);
                    self.code_session(&ed, true);
                }
                None => {}
            }
            if let Some(n) = &ed.note {
                self.shell6.code_last.insert((k == CodeKind::Sql, ed.table.0), n.clone());
            }
        }
        self.shell6.step_editor = Some(ed);
    }

    fn code_log(&mut self, line: String) {
        self.apply(crate::ui::change::Change::no_undo(micro_parquet::shell6::Panel6::Data, line));
    }

    /// Adds code to the archive; gives the name it got.
    fn code_add(&mut self, kind: CodeKind, wanted: &str, table: &str, cells: Vec<CodeCell>) -> String {
        let name = code::free_name(&self.project.saved_code, kind, wanted);
        self.project.saved_code.push(SavedCode { name: name.clone(), kind, table: table.to_string(), cells });
        self.code_log(format!("Saved the {} '{name}'", w::what(kind == CodeKind::Sql)));
        name
    }

    /// Puts other code in the open editor. What was there is kept first by the caller.
    fn code_show(&mut self, note: Option<String>, draft: String, text: String) {
        let Some(mut ed) = self.shell6.step_editor.take() else { return };
        if let Some(id) = ed.job.take() {
            self.jobs.cancel(id);
        }
        ed.note = note;
        ed.draft = draft;
        ed.shown = text.clone();
        ed.text = text;
        ed.pane = ed.first_pane.clone();
        (ed.renaming, ed.deleting, ed.ac) = (None, None, None);
        if let Some(n) = &ed.note {
            self.shell6.code_last.insert((ed.kind == Kind::Sql, ed.table.0), n.clone());
        }
        self.code_session(&ed, false);
        self.shell6.step_editor = Some(ed);
    }

    /// Code read from a file: saved under the file's name and opened. On a chart it takes the script's place.
    pub(crate) fn code_import(&mut self, path: &std::path::Path, text: String) {
        let Some((kind, chart, table)) = self.shell6.step_editor.as_ref().map(|e| (kind_of(e.kind), e.py_chart.is_some(), e.table.1.clone())) else { return };
        if chart {
            if let Some(e) = self.shell6.step_editor.as_mut() {
                e.text = text;
            }
            return;
        }
        self.code_keep();
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| w::draft(&table, kind == CodeKind::Sql));
        let name = self.code_add(kind, &stem, &table, cells_of(kind, &text));
        self.code_show(Some(name.clone()), name, text);
    }

    pub(crate) fn code_act(&mut self, act: CodeAct) {
        let Some((kind, table)) = self.shell6.step_editor.as_ref().map(|e| (kind_of(e.kind), e.table.1.clone())) else { return };
        self.code_keep();
        let draft = w::draft(&table, kind == CodeKind::Sql);
        match act {
            CodeAct::New => self.code_show(None, draft, starter(kind)),
            CodeAct::Open(name) => {
                if let Some(text) = self.saved(kind, &name).map(|c| code::script_of(&c.cells)) {
                    self.code_show(Some(name), draft, text);
                }
            }
            CodeAct::Copy(at) => {
                let label = match at {
                    UsedAt::Step(id, i) => self.tabs.iter().find(|t| t.id == id).map(|t| w::step(&t.title, i + 1)),
                    UsedAt::Chart(id) => self.tabs.iter().find(|t| t.id == id).map(|t| t.title.clone()),
                };
                if let (Some(label), Some(text)) = (label, self.code_at(at)) {
                    self.code_show(None, label, text);
                }
            }
            CodeAct::Duplicate(name) => {
                if let Some(c) = self.saved(kind, &name).cloned() {
                    let text = code::script_of(&c.cells);
                    let new = self.code_add(kind, &w::copy_of(&name), &c.table, c.cells);
                    self.code_show(Some(new), draft, text);
                }
            }
            CodeAct::Rename(old, new) => {
                let new = new.trim().to_string();
                if let Err(why) = code::check_name(&self.project.saved_code, kind, &old, &new) {
                    return self.step_editor_say(false, why);
                }
                let Some(c) = self.project.saved_code.iter_mut().find(|c| c.kind == kind && c.name == old) else { return };
                c.name = new.clone();
                for (key, name) in self.shell6.code_last.iter_mut() {
                    if key.0 == (kind == CodeKind::Sql) && *name == old {
                        *name = new.clone();
                    }
                }
                if old != new {
                    self.code_log(format!("Renamed the {} '{old}' to '{new}'", w::what(kind == CodeKind::Sql)));
                }
                let Some(mut ed) = self.shell6.step_editor.take() else { return };
                ed.renaming = None;
                if ed.note.as_ref() == Some(&old) {
                    ed.note = Some(new);
                    self.code_session(&ed, true);
                }
                self.shell6.step_editor = Some(ed);
            }
            CodeAct::Delete(name) => {
                self.project.saved_code.retain(|c| !(c.kind == kind && c.name == name));
                self.shell6.code_last.retain(|key, n| !(key.0 == (kind == CodeKind::Sql) && *n == name));
                self.code_log(format!("Deleted the {} '{name}'", w::what(kind == CodeKind::Sql)));
                if self.shell6.step_editor.as_ref().is_some_and(|e| e.note.as_ref() == Some(&name)) {
                    self.code_show(None, draft, starter(kind));
                } else if let Some(e) = self.shell6.step_editor.as_mut() {
                    e.deleting = None;
                }
            }
        }
    }
}

/// The list, drawn as the step log's pages list.
pub(super) fn side(ui: &mut egui::Ui, side: egui::Rect, ed: &mut StepEditor, list: &CodeList, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let c = &m.c;
    // the note at the foot
    let note = if list.in_project { w::NOTE } else { w::NOTE_NO_PROJECT };
    let ng = galley_wrapped(ui, note, t::SLOG_SIDE_NOTE, c.muted, side.width() - 2.0 * t::SLOG_SIDE_NOTE_PAD);
    let foot = side.bottom() - t::SLOG_SIDE_PAD_Y - ng.size().y;
    ui.painter().galley(egui::pos2(side.left() + t::SLOG_SIDE_NOTE_PAD, foot), ng, c.muted);
    let area = egui::Rect::from_min_max(side.min, egui::pos2(side.right() - 1.0, foot - t::SLOG_SIDE_PAD_Y));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    child.set_clip_rect(area.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt("code_list").auto_shrink([false, false]).show(&mut child, |ui| {
        let o = ui.cursor().min;
        let mut y = o.y + t::SLOG_SIDE_PAD_Y;
        let label = |ui: &egui::Ui, y: &mut f32, s: &str| {
            let g = caps(ui, s, t::SLOG_SIDE_LABEL, c.muted);
            ui.painter().galley(egui::pos2(o.x + t::SLOG_SIDE_LABEL_PAD.x, *y), g.clone(), c.muted);
            *y += g.size().y + t::SLOG_SIDE_LABEL_PAD.y;
        };
        let top = y;
        label(ui, &mut y, w::TITLE);
        let s = button_size(ui, w::NEW, true);
        let new = egui::Rect::from_min_size(egui::pos2(area.right() - t::SLOG_ROW_MX - s.x, top - (s.y - (y - top - t::SLOG_SIDE_LABEL_PAD.y)) * 0.5), s);
        if button(ui, new, w::NEW, Look::Plain, true, None, m).clicked() {
            acts.push(Act::Code(CodeAct::New));
        }
        rects.push((w::NEW.to_string(), new));
        y = y.max(new.bottom() + t::SLOG_SIDE_LABEL_PAD.y);
        if ed.note.is_none() {
            let r = row(ui, area, &mut y, &ed.draft, true, m);
            r.on_hover_text(w::NOT_SAVED);
        }
        for name in &list.saved {
            if ed.renaming.as_ref().is_some_and(|(old, _)| old == name) {
                rename_row(ui, area, &mut y, ed, m, acts, rects);
                continue;
            }
            let on = ed.note.as_ref() == Some(name);
            let resp = row(ui, area, &mut y, name, on, m);
            let r = resp.rect;
            rects.push((format!("code:{name}"), r));
            // the row's menu
            let more = egui::Rect::from_center_size(egui::pos2(r.right() - r.height() * 0.5, r.center().y), egui::Vec2::splat(r.height()));
            let id = ui.scope_id().with(("code_more", name.as_str()));
            if on || ui.rect_contains_pointer(r) || egui::Popup::is_id_open(ui, id) {
                let mr = ui.interact(more, id.with("btn"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(w::MORE);
                let ink = if mr.hovered() { c.text } else { c.muted };
                ui.painter().text(more.center(), egui::Align2::CENTER_CENTER, theme::ph::DOTS_THREE_VERTICAL, egui::FontId::proportional(t::NB_TOOL_TEXT), ink);
                match select_popup(ui, &mr, id, &[(1u8, w::RENAME.to_string()), (2, w::DUPLICATE.to_string()), (3, w::DELETE.to_string())], &0) {
                    Some(1) => ed.renaming = Some((name.clone(), name.clone())),
                    Some(2) => acts.push(Act::Code(CodeAct::Duplicate(name.clone()))),
                    Some(3) => ed.deleting = Some(name.clone()),
                    _ => {}
                }
                rects.push((format!("more:{name}"), more));
            }
            if resp.clicked() && !on {
                acts.push(Act::Code(CodeAct::Open(name.clone())));
            }
            if ed.deleting.as_ref() == Some(name) {
                let mut x = r.left() + t::SLOG_ROW_PAD.x;
                for (word, look) in [(w::DELETE_NOW, Look::Danger), (w::KEEP, Look::Plain)] {
                    let s = button_size(ui, word, true);
                    let b = egui::Rect::from_min_size(egui::pos2(x, y + t::SLOG_ROW_PAD.y), s);
                    if button(ui, b, word, look, true, None, m).clicked() {
                        if look == Look::Danger {
                            acts.push(Act::Code(CodeAct::Delete(name.clone())));
                        }
                        ed.deleting = None;
                    }
                    rects.push((format!("{word}:{name}"), b));
                    x = b.right() + t::SLOG_BTN_GAP;
                }
                y += line_h(theme::XS_BTN_TEXT) + 2.0 * theme::XS_BTN_PAD.y + 2.0 + 2.0 * t::SLOG_ROW_PAD.y;
            }
        }
        if !list.used.is_empty() {
            y += t::CODE_GROUP_GAP;
            label(ui, &mut y, w::USED);
            for (name, at) in &list.used {
                let resp = row(ui, area, &mut y, name, false, m);
                rects.push((format!("used:{name}"), resp.rect));
                if resp.on_hover_text(w::USED_TIP).clicked() {
                    acts.push(Act::Code(CodeAct::Copy(*at)));
                }
            }
        }
        ui.allocate_exact_size(egui::vec2(area.width(), y - o.y), egui::Sense::hover());
    });
}

/// The row with the new name being typed: Enter or a click elsewhere keeps it, Escape leaves the old one.
fn rename_row(ui: &mut egui::Ui, area: egui::Rect, y: &mut f32, ed: &mut StepEditor, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let Some((old, new)) = ed.renaming.as_mut() else { return };
    let h = line_h(t::SLOG_SIDE_TEXT) + 2.0 * t::SLOG_ROW_PAD.y;
    let r = egui::Rect::from_min_max(egui::pos2(area.left() + t::SLOG_ROW_MX, *y), egui::pos2(area.right() - t::SLOG_ROW_MX, *y + h));
    *y = r.bottom();
    ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(t::SLOG_ROW_RADIUS), m.c.surface, egui::Stroke::new(1.0_f32, m.c.accent), egui::StrokeKind::Middle);
    let id = egui::Id::unique("code_rename");
    let first = ui.data_mut(|d| {
        let was: Option<String> = d.get_temp(id);
        d.insert_temp(id, old.clone());
        was.as_ref() != Some(old)
    });
    // Escape is taken here, so it does not close the editor
    let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let resp = ui.put(r.shrink2(t::SLOG_ROW_PAD), egui::TextEdit::singleline(new).id(id).frame(egui::Frame::NONE).font(egui::FontId::proportional(t::SLOG_SIDE_TEXT)));
    if first {
        resp.request_focus();
    }
    rects.push(("rename".to_string(), r));
    if escape || (resp.lost_focus() && !first) {
        if !escape && new.trim() != old.as_str() {
            acts.push(Act::Code(CodeAct::Rename(old.clone(), new.clone())));
        }
        ui.data_mut(|d| d.remove::<String>(id));
        ed.renaming = None;
    }
}

fn row(ui: &mut egui::Ui, area: egui::Rect, y: &mut f32, name: &str, on: bool, m: &Mc) -> egui::Response {
    let c = &m.c;
    let h = line_h(t::SLOG_SIDE_TEXT) + 2.0 * t::SLOG_ROW_PAD.y;
    let r = egui::Rect::from_min_max(egui::pos2(area.left() + t::SLOG_ROW_MX, *y), egui::pos2(area.right() - t::SLOG_ROW_MX, *y + h));
    let resp = ui.interact(r, ui.scope_id().with(("code_row", name, r.top() as i32)), egui::Sense::click());
    if on || resp.hovered() {
        ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(t::SLOG_ROW_RADIUS), if on { c.accent_soft } else { c.elevated });
    }
    let ink = if on { c.accent } else { c.text };
    let room = r.width() - 2.0 * t::SLOG_ROW_PAD.x - h;
    let g = galley(ui, name, t::SLOG_SIDE_TEXT, if on { theme::family_semibold() } else { egui::FontFamily::Proportional }, ink, Some(room));
    let cut = g.elided;
    ui.painter().galley(egui::pos2(r.left() + t::SLOG_ROW_PAD.x, r.center().y - g.size().y * 0.5), g, ink);
    *y = r.bottom();
    if cut { resp.on_hover_text(name) } else { resp }
}

fn galley_wrapped(ui: &egui::Ui, s: &str, size: f32, colour: egui::Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), egui::FontId::proportional(size), colour, width.max(1.0));
    for sec in &mut job.sections {
        sec.format.line_height = Some(size * t::SLOG_SNUG);
    }
    ui.fonts_mut(|f| f.layout_job(job))
}
