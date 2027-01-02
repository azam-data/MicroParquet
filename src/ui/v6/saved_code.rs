//! The saved code beside the SQL and Python editors: the project's named queries, notebooks or scripts, and under them every query and
//! script its steps and charts use. The editor is always on one of them; what is typed is kept when the editor runs it, goes to
//! another or closes, and when Save is pressed; New saves at once. The code itself is `Project::saved_code`.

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
    Save,
    /// Type a new name for the open code.
    StartRename,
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

fn kind_of(ed: &StepEditor) -> CodeKind {
    match ed.kind {
        Kind::Sql => CodeKind::Sql,
        _ if ed.notebook => CodeKind::Notebook,
        _ => CodeKind::Script,
    }
}

fn cells_of(kind: CodeKind, text: &str) -> Vec<CodeCell> {
    match kind {
        CodeKind::Notebook => code::cells_of(text),
        CodeKind::Sql | CodeKind::Script => vec![CodeCell::code(text)],
    }
}

fn starter(kind: CodeKind) -> String {
    match kind {
        CodeKind::Sql => crate::ui::v6::words::sqleditor::STARTER.to_string(),
        CodeKind::Notebook | CodeKind::Script => micro_parquet::python::syntax::STARTER.to_string(),
    }
}

/// Says which code a notebook's cells and running Python belong to.
fn session(ed: &StepEditor) -> String {
    format!("{:?} {} {:?}", ed.note, ed.table.0, ed.py_chart)
}

impl MicroParquetApp {
    pub(crate) fn code_list(&self, ed: &StepEditor) -> CodeList {
        let k = kind_of(ed);
        let mut used = Vec::new();
        for tab in self.tabs.iter().filter(|t| !self.chart_tabs.contains_key(&t.id)) {
            for (i, s) in tab.steps.iter().enumerate() {
                let is = match s.inner() {
                    TransformStep::SqlQuery { .. } => k == CodeKind::Sql,
                    TransformStep::PythonScript { .. } => k != CodeKind::Sql,
                    _ => false,
                };
                if is {
                    used.push((w::step(&tab.title, i + 1), UsedAt::Step(tab.id, i)));
                }
            }
        }
        if k != CodeKind::Sql {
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
        // a chart is one script
        ed.notebook = ed.kind == Kind::Python && ed.py_chart.is_none() && self.shell6.notebook_style;
        let k = kind_of(&ed);
        ed.table = (id, title.to_string());
        ed.draft = w::draft(title, k);
        ed.first_pane = ed.pane.clone();
        ed.show = *self.editor_panels(ed.kind);
        // why Python can't run is said at once
        ed.show.result |= matches!(ed.pane, super::step_editor::Pane::Message { .. });
        if ed.py_chart.is_none() {
            if let Some(c) = self.code_last_on(k, id, title) {
                ed.text = code::script_of(&c.cells);
                ed.note = Some(c.name.clone());
            }
            ed.shown = ed.text.clone();
        }
        self.code_session(&ed, false);
        self.shell6.step_editor = Some(ed);
        self.notebook_check_table();
    }

    /// The code of this kind last used on table tab `id`.
    fn code_last_on(&self, k: CodeKind, id: u64, title: &str) -> Option<&SavedCode> {
        self.shell6.code_last.get(&(k, id)).and_then(|n| self.saved(k, n)).or_else(|| self.project.saved_code.iter().rev().find(|c| c.kind == k && c.table == title))
    }

    /// Keeps the notebook that is open when it is this code's (reopened as it was, Python still running), else starts a new one.
    /// `same`: it is the same code under another name.
    fn code_session(&mut self, ed: &StepEditor, same: bool) {
        if !ed.notebook {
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
        self.code_store(false);
    }

    /// The saved code with what is typed in the open editor, as `code_keep` would keep it; nothing in the app changes.
    pub(crate) fn code_as_typed(&self) -> Vec<SavedCode> {
        let mut out = self.project.saved_code.clone();
        let Some(ed) = self.shell6.step_editor.as_ref().filter(|ed| ed.kind != Kind::Steps && ed.py_chart.is_none()) else { return out };
        let kind = kind_of(ed);
        match &ed.note {
            Some(name) => out.iter_mut().filter(|c| c.kind == kind && c.name == *name).for_each(|c| c.cells = cells_of(kind, &ed.text)),
            None if ed.text != ed.shown && !ed.text.trim().is_empty() => {
                let name = code::free_name(&out, kind, &ed.draft);
                out.push(SavedCode { name, kind, table: ed.table.1.clone(), cells: cells_of(kind, &ed.text) });
            }
            None => {}
        }
        out
    }

    /// `code_keep`, where `all` also names and keeps new code that was not changed.
    fn code_store(&mut self, all: bool) {
        let Some(mut ed) = self.shell6.step_editor.take() else { return };
        if ed.kind != Kind::Steps && ed.py_chart.is_none() {
            let k = kind_of(&ed);
            let cells = cells_of(k, &ed.text);
            let what = w::what(k);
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
                None if all || (ed.text != ed.shown && !ed.text.trim().is_empty()) => {
                    let name = self.code_add(k, &ed.draft.clone(), &ed.table.1.clone(), cells);
                    ed.note = Some(name);
                    self.code_session(&ed, true);
                }
                None => {}
            }
            if let Some(n) = &ed.note {
                self.shell6.code_last.insert((k, ed.table.0), n.clone());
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
        self.code_log(format!("Saved the {} '{name}'", w::what(kind)));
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
        (ed.said, ed.sent) = (None, None);
        if let Some(n) = &ed.note {
            self.shell6.code_last.insert((kind_of(&ed), ed.table.0), n.clone());
        }
        self.code_session(&ed, false);
        self.shell6.step_editor = Some(ed);
    }

    /// Script or Notebook was chosen: the code last used on this table in that style, else new code. The other style's code is
    /// kept, and its Python stays open.
    pub(crate) fn code_style(&mut self, notebook: bool) {
        self.code_keep();
        let Some(ed) = self.shell6.step_editor.as_mut().filter(|e| e.kind == Kind::Python && e.py_chart.is_none()) else { return };
        ed.notebook = notebook;
        self.shell6.notebook_style = notebook;
        let (k, (id, title)) = (kind_of(ed), ed.table.clone());
        let (note, text) = self.code_last_on(k, id, &title).map_or_else(|| (None, starter(k)), |c| (Some(c.name.clone()), code::script_of(&c.cells)));
        self.code_show(note, w::draft(&title, k), text);
        self.notebook_check_table();
    }

    /// The notebook's code cells, copied into a new script that is opened. The notebook stays as it is.
    pub(crate) fn code_to_script(&mut self) {
        use crate::ui::v6::words::pyeditor as y;
        self.code_store(true);
        let Some((name, table, text)) = self.shell6.step_editor.as_ref().filter(|e| e.notebook).map(|e| (e.note.clone().unwrap_or_else(|| e.draft.clone()), e.table.1.clone(), code::code_only(&code::cells_of(&e.text)))) else { return };
        if text.is_empty() {
            return self.step_editor_say(false, y::NO_CODE);
        }
        let new = self.code_add(CodeKind::Script, &w::script_of(&name), &table, cells_of(CodeKind::Script, &text));
        if let Some(ed) = self.shell6.step_editor.as_mut() {
            ed.notebook = false;
        }
        self.shell6.notebook_style = false;
        self.code_show(Some(new.clone()), new.clone(), text);
        self.step_editor_say(true, y::to_script(&new));
    }

    /// Code read from a file: saved under the file's name and opened, a Jupyter file always as a notebook. On a chart it takes the
    /// script's place.
    pub(crate) fn code_import(&mut self, path: &std::path::Path, text: String, jupyter: bool) {
        let Some((chart, table)) = self.shell6.step_editor.as_ref().map(|e| (e.py_chart.is_some(), e.table.1.clone())) else { return };
        if chart {
            if let Some(e) = self.shell6.step_editor.as_mut() {
                e.text = text;
            }
            return;
        }
        self.code_keep();
        if jupyter {
            self.shell6.notebook_style = true;
        }
        let Some(kind) = self.shell6.step_editor.as_mut().map(|e| {
            e.notebook |= jupyter;
            kind_of(e)
        }) else {
            return;
        };
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| w::draft(&table, kind));
        let name = self.code_add(kind, &stem, &table, cells_of(kind, &text));
        self.code_show(Some(name.clone()), name, text);
    }

    fn code_rename_box(&mut self, name: String) {
        if let Some(e) = self.shell6.step_editor.as_mut() {
            e.deleting = None;
            e.renaming = Some((name.clone(), name));
        }
    }

    pub(crate) fn code_act(&mut self, act: CodeAct) {
        let Some((kind, table)) = self.shell6.step_editor.as_ref().map(|e| (kind_of(e), e.table.1.clone())) else { return };
        self.code_keep();
        let draft = w::draft(&table, kind);
        match act {
            CodeAct::New => {
                let text = starter(kind);
                let name = self.code_add(kind, &draft, &table, cells_of(kind, &text));
                self.code_show(Some(name.clone()), draft, text);
                self.code_rename_box(name);
            }
            CodeAct::Save => {
                self.code_store(true);
                let in_project = self.project.active;
                if let Some(e) = self.shell6.step_editor.as_mut() {
                    e.said = e.note.as_ref().map(|n| (w::saved(n, in_project), e.text.clone()));
                }
            }
            CodeAct::StartRename => {
                self.code_store(true);
                if let Some(name) = self.shell6.step_editor.as_ref().and_then(|e| e.note.clone()) {
                    self.code_rename_box(name);
                }
            }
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
                    if key.0 == kind && *name == old {
                        *name = new.clone();
                    }
                }
                if old != new {
                    self.code_log(format!("Renamed the {} '{old}' to '{new}'", w::what(kind)));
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
                self.shell6.code_last.retain(|key, n| !(key.0 == kind && *n == name));
                self.code_log(format!("Deleted the {} '{name}'", w::what(kind)));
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
    let said = ed.said.as_ref().filter(|(_, text)| *text == ed.text).map(|(s, _)| s.as_str());
    let note = said.unwrap_or(if list.in_project { w::NOTE } else { w::NOTE_NO_PROJECT });
    let note_ink = if said.is_some() { c.accent } else { c.muted };
    let ng = galley_wrapped(ui, note, t::SLOG_SIDE_NOTE, note_ink, side.width() - 2.0 * t::SLOG_SIDE_NOTE_PAD);
    let foot = side.bottom() - t::SLOG_SIDE_PAD_Y - ng.size().y;
    ui.painter().galley(egui::pos2(side.left() + t::SLOG_SIDE_NOTE_PAD, foot), ng, note_ink);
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
        label(ui, &mut y, w::TITLE);
        // the buttons, two by two and equally wide
        let left = o.x + t::SLOG_ROW_MX;
        let wide = (area.right() - t::SLOG_ROW_MX - left - t::CODE_BTN_GAP) * 0.5;
        let top = y;
        let no_code = ed.note.is_none().then_some(w::NOTHING_TO_DELETE);
        for (n, (word, tip, off, act)) in [(w::NEW, w::NEW_TIP, None, CodeAct::New), (w::SAVE, w::SAVE_TIP, None, CodeAct::Save), (w::RENAME, "", None, CodeAct::StartRename), (w::DELETE_BUTTON, "", no_code, CodeAct::Delete(String::new()))].into_iter().enumerate() {
            let s = egui::vec2(wide, button_size(ui, word, true).y);
            let r = egui::Rect::from_min_size(egui::pos2(left, top) + egui::vec2((n % 2) as f32, (n / 2) as f32) * (s + egui::Vec2::splat(t::CODE_BTN_GAP)), s);
            let mut resp = button(ui, r, word, Look::Plain, true, off, m);
            if !tip.is_empty() {
                resp = resp.on_hover_text(tip);
            }
            if resp.clicked() {
                match act {
                    // asked first, under its row
                    CodeAct::Delete(_) => ed.deleting = ed.note.clone(),
                    act => acts.push(Act::Code(act)),
                }
            }
            rects.push((word.to_string(), r));
            y = r.bottom();
        }
        y += t::SLOG_SIDE_LABEL_PAD.y;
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
        // the whole name is chosen, so typing replaces it
        let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(new.chars().count()));
        state.cursor.set_char_range(Some(all));
        egui::TextEdit::store_state(ui.ctx(), id, state);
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
