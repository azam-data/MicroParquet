//! The Python editor's cells, as in Jupyter: code and text cells, each result under its cell, and one Python that stays open
//! between them (`python::kernel`), with Stop and Restart. A result sent on (`notebook_send`) is made again from the top in a
//! clean Python, so a kept result never depends on the order the cells were run in. What the cells showed lives only here and in an exported Jupyter file, never in the project file.

use super::step_editor::{accept_suggestion, suggestion_box, suggestion_keys, Act, StepEditor};
use crate::ui::prelude::*;
use crate::ui::theme_steplog as t;
use crate::ui::v6::model::{button, button_size, galley, line_h, Look, Mc};
use crate::ui::v6::words::notebook as w;
use micro_parquet::dashboard::ImageSpec;
use micro_parquet::python::kernel::{add_output, Event, Kernel, Output, Start};
use micro_parquet::step_replay::PySave;
use micro_parquet::python::{self, ipynb, PackStatus};
use micro_parquet::saved_code::{cells_of, script_of, CellKind, CodeCell};
use micro_parquet::steps_lang::complete::Completion;
use micro_parquet::steps_lang::complete_code::{complete_code, Lang};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Run {
    #[default]
    No,
    Waiting,
    Now,
}

#[derive(Debug)]
pub(crate) struct Cell {
    pub id: u64,
    pub cell: CodeCell,
    /// The number it ran as in the Python that is open: In [3].
    pub ran: Option<usize>,
    pub run: Run,
    pub outputs: Vec<Output>,
    /// The pictures among `outputs` as the screen draws them, by place.
    pictures: Vec<(usize, ImageSpec)>,
    pub millis: Option<u64>,
    /// A text cell that is being written (else it shows as finished text).
    editing: bool,
}

/// The state of the notebook's Python.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Python {
    #[default]
    Off,
    Starting,
    Ready,
    /// It is closed, and why.
    Closed(String),
}

#[derive(Debug, Default)]
pub(crate) struct Notebook {
    /// Which code, table and chart this is: another one starts a new notebook.
    pub session: String,
    pub cells: Vec<Cell>,
    pub active: usize,
    pub python: Python,
    kernel: Option<Kernel>,
    /// The table as Python read it, to tell when it has changed since.
    read_at: String,
    pub stale: bool,
    next_id: u64,
    counter: usize,
    /// The script when the cells were last read from or written to the editor's text.
    synced: String,
    /// The cell to put the cursor in.
    focus: Option<u64>,
    deleted: Option<(usize, Cell)>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum NbAct {
    /// Run these cells, in order.
    Run(Vec<u64>),
    RunAll,
    Stop,
    Restart,
    /// Send output `1` of cell `0` on, kept as `2` says.
    Send(u64, usize, PySave),
}

fn text_id(cell: u64) -> egui::Id {
    egui::Id::unique(("nb_cell", cell))
}

impl Notebook {
    pub(crate) fn new(session: String) -> Self {
        Notebook { session, ..Default::default() }
    }

    fn make(&mut self, cell: CodeCell) -> Cell {
        self.next_id += 1;
        Cell { id: self.next_id, cell, ran: None, run: Run::No, outputs: Vec::new(), pictures: Vec::new(), millis: None, editing: false }
    }

    /// The cells as one script.
    pub(crate) fn script(&mut self) -> String {
        self.synced = script_of(&self.cells.iter().map(|c| c.cell.clone()).collect::<Vec<_>>());
        self.synced.clone()
    }

    /// Takes the editor's text when it is not what the cells gave (another code was opened, or the text was tidied). A cell
    /// that is still in its place keeps what it showed.
    pub(crate) fn read(&mut self, text: &str) {
        if !self.cells.is_empty() && text == self.synced {
            return;
        }
        let new = cells_of(text);
        let same_count = new.len() == self.cells.len();
        let mut old: Vec<Option<Cell>> = std::mem::take(&mut self.cells).into_iter().map(Some).collect();
        for (i, c) in new.into_iter().enumerate() {
            let kept = old.get_mut(i).filter(|o| o.as_ref().is_some_and(|o| o.cell == c || (same_count && o.cell.kind == c.kind))).and_then(Option::take);
            let cell = match kept {
                Some(o) => Cell { cell: c, ..o },
                None => self.make(c),
            };
            self.cells.push(cell);
        }
        self.synced = text.to_string();
        self.active = self.active.min(self.cells.len().saturating_sub(1));
    }

    /// Puts `s` at the cursor of the chosen code cell, or in a new code cell under a text cell.
    pub(crate) fn insert(&mut self, ctx: &egui::Context, s: &str) {
        match self.cells.get_mut(self.active) {
            Some(c) if c.cell.kind == CellKind::Code => {
                let id = text_id(c.id);
                let end = c.cell.text.chars().count();
                let at = egui::TextEdit::load_state(ctx, id).and_then(|st| st.cursor.char_range()).map_or(end, |r| r.primary.index.0);
                let byte = c.cell.text.char_indices().nth(at).map_or(c.cell.text.len(), |(b, _)| b);
                c.cell.text.insert_str(byte, s);
            }
            _ => self.add(CodeCell::code(s.trim_end())),
        }
    }

    /// A new cell under the chosen one, with the cursor in it.
    fn add(&mut self, cell: CodeCell) {
        let mut c = self.make(cell);
        c.editing = c.cell.kind == CellKind::Text;
        self.focus = Some(c.id);
        let at = if self.cells.is_empty() { 0 } else { (self.active + 1).min(self.cells.len()) };
        self.cells.insert(at, c);
        self.active = at;
    }

    /// To the cell under the chosen one; a new code cell when it is the last.
    fn next(&mut self) {
        if self.active + 1 >= self.cells.len() {
            self.add(CodeCell::code(""));
        } else {
            self.active += 1;
            self.focus = self.cells.get(self.active).filter(|c| c.cell.kind == CellKind::Code).map(|c| c.id);
        }
    }

    fn delete(&mut self, i: usize) {
        if i >= self.cells.len() {
            return;
        }
        let gone = self.cells.remove(i);
        self.deleted = Some((i, gone));
        if self.cells.is_empty() {
            let c = self.make(CodeCell::code(""));
            self.cells.push(c);
        }
        self.active = self.active.min(self.cells.len() - 1);
    }

    fn undo_delete(&mut self) {
        if let Some((i, c)) = self.deleted.take() {
            let at = i.min(self.cells.len());
            self.cells.insert(at, Cell { run: Run::No, ..c });
            self.active = at;
        }
    }

    pub(crate) fn busy(&self) -> bool {
        self.cells.iter().any(|c| c.run != Run::No)
    }

    fn code_ids(&self) -> Vec<u64> {
        self.cells.iter().filter(|c| c.cell.kind == CellKind::Code && !c.cell.text.trim().is_empty()).map(|c| c.id).collect()
    }

    /// Takes in what Python said since the last frame.
    pub(crate) fn poll(&mut self) {
        let Some(k) = &self.kernel else { return };
        for e in k.poll() {
            let cell = |cells: &mut Vec<Cell>, id: u64| cells.iter().position(|c| c.id == id);
            match e {
                Event::Ready { .. } => self.python = Python::Ready,
                Event::Began(id) => {
                    self.counter += 1;
                    if let Some(c) = cell(&mut self.cells, id).and_then(|i| self.cells.get_mut(i)) {
                        c.run = Run::Now;
                        c.ran = Some(self.counter);
                        c.millis = None;
                        c.outputs.clear();
                        c.pictures.clear();
                    }
                }
                Event::Output(id, o) => {
                    if let Some(c) = cell(&mut self.cells, id).and_then(|i| self.cells.get_mut(i)) {
                        if let Output::Picture { picture, .. } = &o {
                            c.pictures.push((c.outputs.len(), micro_parquet::charts::picture::image_of(picture)));
                        }
                        add_output(&mut c.outputs, o);
                    }
                }
                Event::Done { run, millis, .. } => {
                    if let Some(c) = cell(&mut self.cells, run).and_then(|i| self.cells.get_mut(i)) {
                        c.run = Run::No;
                        c.millis = Some(millis);
                    }
                }
                Event::Skipped(id) => {
                    if let Some(c) = cell(&mut self.cells, id).and_then(|i| self.cells.get_mut(i)) {
                        c.run = Run::No;
                    }
                }
                Event::Closed(why) => {
                    self.close(Python::Closed(why));
                    return;
                }
            }
        }
    }

    /// Closes Python: no variable is left, so no cell counts as run.
    fn close(&mut self, state: Python) {
        self.kernel = None;
        self.python = state;
        self.counter = 0;
        self.stale = false;
        for c in &mut self.cells {
            c.run = Run::No;
            c.ran = None;
        }
    }

    /// The notebook as a Jupyter file, with what its cells showed.
    pub(crate) fn to_jupyter(&self, table: &str) -> anyhow::Result<String> {
        let cells: Vec<ipynb::CellOut<'_>> = self.cells.iter().map(|c| ipynb::CellOut { cell: &c.cell, ran: c.ran, outputs: &c.outputs }).collect();
        ipynb::write(&cells, table)
    }
}

impl MicroParquetApp {
    pub(crate) fn notebook_act(&mut self, ctx: &egui::Context, act: NbAct) {
        match act {
            NbAct::Run(ids) => self.notebook_run(ctx, ids),
            NbAct::RunAll => {
                let ids = self.shell6.notebook.as_ref().map(Notebook::code_ids).unwrap_or_default();
                if ids.is_empty() {
                    return self.step_editor_say(false, w::NO_CODE);
                }
                self.notebook_run(ctx, ids);
            }
            NbAct::Stop => {
                if let Some(k) = self.shell6.notebook.as_ref().and_then(|nb| nb.kernel.as_ref()) {
                    k.stop();
                }
            }
            NbAct::Send(cell, n, save) => self.notebook_send(cell, n, save),
            NbAct::Restart => {
                if let Some(nb) = self.shell6.notebook.as_mut() {
                    nb.close(Python::Off);
                }
                self.notebook_start(ctx);
            }
        }
    }

    /// Runs cells in the open Python, starting it when there is none. The code is kept in the project first.
    fn notebook_run(&mut self, ctx: &egui::Context, ids: Vec<u64>) {
        self.code_keep();
        if self.shell6.notebook.as_ref().is_some_and(|nb| nb.kernel.is_none()) && !self.notebook_start(ctx) {
            return;
        }
        let now = self.table_mark();
        let Some(nb) = self.shell6.notebook.as_mut() else { return };
        nb.stale = nb.read_at != now;
        let Some(k) = &nb.kernel else { return };
        for id in ids {
            if let Some(c) = nb.cells.iter_mut().find(|c| c.id == id && c.run == Run::No && c.cell.kind == CellKind::Code) {
                c.run = Run::Waiting;
                k.run(id, &c.cell.text);
            }
        }
    }

    /// The table the notebook reads: its tab, its file and the steps that make it.
    fn notebook_table(&self) -> Option<(u64, micro_parquet::models::TabSource, Vec<TransformStep>)> {
        let tab = self.code_tab()?;
        Some((tab.id, tab.source.clone(), tab.steps.clone()))
    }

    fn table_mark(&self) -> String {
        self.notebook_table().map(|(id, source, steps)| format!("{id} {source:?} {}", serde_json::to_string(&steps).unwrap_or_default())).unwrap_or_default()
    }

    fn notebook_start(&mut self, ctx: &egui::Context) -> bool {
        let mark = self.table_mark();
        let table = self.notebook_table();
        let temp_dir = self.paths.temp_dir.clone();
        let own = table.as_ref().and_then(|t| self.project.nicknames.get(&t.0)).cloned();
        let Some(nb) = self.shell6.notebook.as_mut() else { return false };
        let exe = match python::check() {
            PackStatus::Ready { exe, .. } => exe,
            other => {
                nb.python = Python::Closed(python::message(&other).unwrap_or_default());
                return false;
            }
        };
        let Some((_, source, steps)) = table else {
            nb.python = Python::Closed(crate::ui::v6::words::pyeditor::NO_TABLE.to_string());
            return false;
        };
        let ctx = ctx.clone();
        nb.kernel = Some(Kernel::start(Start { exe, root: python::runner::work_root(), source, steps, own, temp_dir }, Arc::new(move || ctx.request_repaint())));
        nb.python = Python::Starting;
        nb.read_at = mark;
        nb.stale = false;
        true
    }

    /// The editor opened on a notebook that was open before: say when its table has changed since.
    pub(crate) fn notebook_check_table(&mut self) {
        let now = self.table_mark();
        if let Some(nb) = self.shell6.notebook.as_mut().filter(|nb| nb.kernel.is_some()) {
            nb.stale = nb.read_at != now;
        }
    }
}

// ------------------------------------------------------------------------------------------------ drawing

/// The bar, then the cells.
#[allow(clippy::too_many_arguments)]
pub(super) fn body(ui: &mut egui::Ui, r: egui::Rect, ed: &mut StepEditor, nb: &mut Notebook, tables: &[(String, Vec<String>)], m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let bar = egui::Rect::from_min_size(r.min, egui::vec2(r.width(), t::NB_BAR_H));
    top_bar(ui, bar, nb, m, acts, rects);
    let mut top = bar.bottom();
    let say = match &nb.python {
        Python::Closed(why) => Some((why.as_str(), m.bad_soft, m.bad)),
        _ if nb.stale => Some((w::STALE, m.c.accent_soft, m.c.accent)),
        _ => None,
    };
    if let Some((text, fill, ink)) = say {
        let room = egui::Rect::from_min_max(egui::pos2(r.left() + t::NB_PAD, top + t::NB_PAD), egui::pos2(r.right() - t::NB_PAD, r.bottom()));
        top = boxed(ui, room, text, fill, ink);
    }
    if let Some((text, fill, ink, close)) = super::notebook_send::message(&ed.pane, m) {
        // what the app says about the notebook (a result kept, a file read), until it is closed
        let room = egui::Rect::from_min_max(egui::pos2(r.left() + t::NB_PAD, top + t::NB_PAD), egui::pos2(r.right() - t::NB_PAD - t::NB_TOOL, r.bottom()));
        let from = top + t::NB_PAD;
        top = boxed(ui, room, text, fill, ink);
        rects.push(("message".to_string(), egui::Rect::from_min_max(room.min, egui::pos2(room.right(), top))));
        if close {
            let x = egui::Rect::from_min_size(egui::pos2(room.right(), from), egui::Vec2::splat(t::NB_TOOL));
            if small(ui, x, theme::ph::X, w::CLOSE_MESSAGE, usize::MAX, m) {
                acts.push(Act::CloseMessage);
            }
            rects.push((w::CLOSE_MESSAGE.to_string(), x));
        }
    }
    let list = egui::Rect::from_min_max(egui::pos2(r.left(), top), r.max);
    keys(ui, nb, acts);
    let accept = suggestion_keys(ui, ed);
    if let (Some(i), Some(c)) = (accept, nb.cells.get_mut(nb.active)) {
        accept_suggestion(ui.ctx(), &mut c.cell.text, &mut ed.ac, text_id(c.id), i);
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(list.intersect(ui.clip_rect()));
    let mut offer: Option<(Completion, egui::Rect)> = None;
    let mut tool: Option<(usize, Tool)> = None;
    let sending = ed.job.is_some();
    egui::ScrollArea::vertical().id_salt(("nb_scroll", &nb.session)).auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ui.add_space(t::NB_PAD);
        for i in 0..nb.cells.len() {
            let on = i == nb.active;
            let focus = nb.cells.get(i).is_some_and(|c| nb.focus == Some(c.id));
            let count = nb.cells.len();
            let Some(c) = nb.cells.get_mut(i) else { continue };
            let seen = ui.push_id(("nb", c.id), |ui| cell(ui, i, c, on, focus, count, sending, tables, m, acts, rects)).inner;
            if focus {
                nb.focus = None;
            }
            if seen.chosen {
                nb.active = i;
            }
            offer = offer.take().or(seen.offer);
            tool = tool.or(seen.tool.map(|x| (i, x)));
            ui.add_space(t::NB_CELL_GAP);
        }
        ui.horizontal(|ui| {
            ui.add_space(t::NB_PROMPT_W);
            ui.spacing_mut().item_spacing.x = t::SLOG_BTN_GAP;
            for (label, code) in [(w::ADD_CODE, true), (w::ADD_TEXT, false)] {
                let (b, _) = ui.allocate_exact_size(button_size(ui, label, true), egui::Sense::hover());
                if button(ui, b, label, Look::Plain, true, None, m).clicked() {
                    nb.active = nb.cells.len().saturating_sub(1);
                    nb.add(if code { CodeCell::code("") } else { CodeCell::note("") });
                }
                rects.push((format!("end:{label}"), b));
            }
        });
        ui.add_space(t::NB_PAD);
    });
    // what to offer for the word being typed in the chosen cell
    let (now, word) = offer.filter(|(a, _)| ed.ac_off != Some(a.start)).unzip();
    if let Some(i) = suggestion_box(ui, ed, now, list, word, m) {
        if let Some(c) = nb.cells.get_mut(nb.active) {
            accept_suggestion(ui.ctx(), &mut c.cell.text, &mut ed.ac, text_id(c.id), i);
            nb.focus = Some(c.id);
        }
    }
    match tool {
        Some((i, Tool::Up)) if i > 0 => {
            nb.cells.swap(i, i - 1);
            nb.active = i - 1;
        }
        Some((i, Tool::Down)) if i + 1 < nb.cells.len() => {
            nb.cells.swap(i, i + 1);
            nb.active = i + 1;
        }
        Some((i, Tool::Turn)) => {
            if let Some(c) = nb.cells.get_mut(i) {
                let code = c.cell.kind == CellKind::Code;
                c.cell.kind = if code { CellKind::Text } else { CellKind::Code };
                c.editing = code;
                (c.ran, c.millis) = (None, None);
                c.outputs.clear();
                c.pictures.clear();
                nb.active = i;
                nb.focus = Some(c.id);
            }
        }
        Some((i, Tool::Delete)) => nb.delete(i),
        _ => {}
    }
}

/// Shift+Enter runs the cell and goes to the next, Ctrl+Enter stays, Alt+Enter adds a cell under it, as in Jupyter.
fn keys(ui: &mut egui::Ui, nb: &mut Notebook, acts: &mut Vec<Act>) {
    let Some(c) = nb.cells.get_mut(nb.active) else { return };
    if !ui.memory(|mem| mem.has_focus(text_id(c.id))) {
        return;
    }
    let pressed = ui.input_mut(|i| [egui::Modifiers::SHIFT, egui::Modifiers::COMMAND, egui::Modifiers::ALT].into_iter().find(|k| i.consume_key(*k, egui::Key::Enter)));
    let Some(k) = pressed else { return };
    match c.cell.kind {
        CellKind::Code => acts.push(Act::Notebook(NbAct::Run(vec![c.id]))),
        CellKind::Text => c.editing = false,
    }
    if k == egui::Modifiers::SHIFT {
        nb.next();
    } else if k == egui::Modifiers::ALT {
        nb.add(CodeCell::code(""));
    }
}

fn top_bar(ui: &mut egui::Ui, bar: egui::Rect, nb: &mut Notebook, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let c = &m.c;
    ui.painter().rect_filled(bar, 0.0, c.elevated);
    ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
    let mut x = bar.left() + t::NB_BAR_PAD_X;
    let busy = nb.busy();
    let mut place = |ui: &mut egui::Ui, label: &str, off: Option<&str>, tip: &str| -> bool {
        let s = button_size(ui, label, true);
        let r = egui::Rect::from_min_size(egui::pos2(x, bar.center().y - s.y * 0.5), s);
        x = r.right() + t::SLOG_BTN_GAP;
        rects.push((label.to_string(), r));
        let resp = button(ui, r, label, Look::Plain, true, off, m);
        let clicked = resp.clicked();
        if !tip.is_empty() && off.is_none() {
            resp.on_hover_text(tip);
        }
        clicked
    };
    if place(ui, w::ADD_CODE, None, "") {
        nb.add(CodeCell::code(""));
    }
    if place(ui, w::ADD_TEXT, None, "") {
        nb.add(CodeCell::note(""));
    }
    if place(ui, w::RUN_CELL, None, w::RUN_CELL_TIP) {
        if let Some(c) = nb.cells.get_mut(nb.active) {
            match c.cell.kind {
                CellKind::Code => acts.push(Act::Notebook(NbAct::Run(vec![c.id]))),
                CellKind::Text => c.editing = false,
            }
            nb.next();
        }
    }
    if place(ui, w::RUN_ALL, None, w::RUN_ALL_TIP) {
        acts.push(Act::Notebook(NbAct::RunAll));
    }
    if place(ui, w::STOP, (!busy).then_some(w::NOT_RUNNING), "") {
        acts.push(Act::Notebook(NbAct::Stop));
    }
    if place(ui, w::RESTART, None, w::RESTART_TIP) {
        acts.push(Act::Notebook(NbAct::Restart));
    }
    if nb.deleted.is_some() && place(ui, w::UNDO_DELETE, None, "") {
        nb.undo_delete();
    }
    let (text, ink) = match &nb.python {
        Python::Starting => (w::STARTING, c.accent),
        _ if busy => (w::RUNNING, c.accent),
        Python::Off => (w::OFF, c.muted),
        Python::Ready => (w::READY, c.muted),
        Python::Closed(_) => (w::CLOSED, m.bad),
    };
    let room = bar.right() - t::NB_BAR_PAD_X - x - t::SLOG_BTN_GAP;
    if room > 0.0 {
        let g = galley(ui, text, t::SLOG_COUNT_TEXT, egui::FontFamily::Proportional, ink, Some(room));
        ui.painter().galley(egui::pos2(bar.right() - t::NB_BAR_PAD_X - g.size().x, bar.center().y - g.size().y * 0.5), g, ink);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Up,
    Down,
    Turn,
    Delete,
}

/// What a cell noticed this frame.
#[derive(Default)]
struct Seen {
    chosen: bool,
    offer: Option<(Completion, egui::Rect)>,
    tool: Option<Tool>,
}

#[allow(clippy::too_many_arguments)]
fn cell(ui: &mut egui::Ui, i: usize, cell: &mut Cell, on: bool, focus: bool, count: usize, sending: bool, tables: &[(String, Vec<String>)], m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) -> Seen {
    let c = &m.c;
    let mut seen = Seen::default();
    let left = ui.cursor().left();
    let width = ui.available_width() - t::NB_PROMPT_W - t::NB_PAD;
    let code = cell.cell.kind == CellKind::Code;
    let top = ui.cursor().top();
    let inner = egui::Rect::from_min_size(egui::pos2(left + t::NB_PROMPT_W, top), egui::vec2(width.max(1.0), f32::INFINITY));
    let mut col = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    col.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let writing = code || cell.editing || focus;
    let frame = if writing {
        let shown = field(&mut col, cell, on, focus, tables, m);
        seen.chosen = shown.focused;
        seen.offer = shown.offer;
        if !code {
            cell.editing = shown.focused || focus;
        }
        shown.rect
    } else {
        let r = note(&mut col, &cell.cell.text, m);
        let resp = ui.interact(r, ui.scope_id().with("nb_note"), egui::Sense::click());
        seen.chosen = resp.clicked();
        if resp.double_clicked() {
            cell.editing = true;
            ui.memory_mut(|mem| mem.request_focus(text_id(cell.id)));
        }
        r
    };
    rects.push((format!("cell:{i}"), frame));
    for (n, o) in cell.outputs.iter().enumerate() {
        col.add_space(t::NB_OUT_GAP);
        let picture = cell.pictures.iter().find(|p| p.0 == n).map(|p| &p.1);
        let r = col
            .push_id(("out", n), |ui| {
                let room = ui.available_rect_before_wrap().with_min_x(ui.cursor().left() + t::NB_CELL_PAD.x);
                ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| output(ui, o, picture, m)).inner
            })
            .inner;
        rects.push((format!("out:{i}:{n}"), r));
        super::notebook_send::row(&mut col, o, cell.id, n, sending, m, acts, rects);
    }
    let bottom = col.min_rect().bottom().max(frame.bottom());
    // the prompt, and the bar that marks the chosen cell
    let prompt = match (code, cell.run) {
        (false, _) => String::new(),
        (_, Run::Now) => "In [*]".to_string(),
        (_, Run::Waiting) => "In [\u{2026}]".to_string(),
        _ => cell.ran.map_or_else(|| "In [ ]".to_string(), |n| format!("In [{n}]")),
    };
    let ink = if cell.run == Run::No { c.muted } else { c.accent };
    let pg = galley(ui, &prompt, t::NB_PROMPT_TEXT, egui::FontFamily::Monospace, ink, None);
    let right = left + t::NB_PROMPT_W - t::NB_MARK_W * 2.0;
    ui.painter().galley(egui::pos2(right - pg.size().x, top + t::NB_CELL_PAD.y + 1.0), pg.clone(), ink);
    if let Some(ms) = cell.millis.filter(|_| cell.run == Run::No && cell.ran.is_some()) {
        let time = if ms < 1000 { format!("{ms} ms") } else { format!("{:.1} s", ms as f64 / 1000.0) };
        let g = galley(ui, &time, t::NB_PROMPT_TEXT, egui::FontFamily::Proportional, c.muted, None);
        ui.painter().galley(egui::pos2(right - g.size().x, top + t::NB_CELL_PAD.y + 1.0 + pg.size().y), g, c.muted);
    }
    if on {
        ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(inner.left() - t::NB_MARK_W, top), egui::pos2(inner.left(), bottom)), 0.0, c.accent);
    }
    let whole = egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(inner.right(), bottom));
    ui.allocate_rect(whole, egui::Sense::hover());
    if on || ui.rect_contains_pointer(frame) {
        let mut x = frame.right() - t::SLOG_BTN_GAP;
        let turn = if code { (theme::ph::TEXT_T, w::TO_TEXT) } else { (theme::ph::CODE, w::TO_CODE) };
        let mut tools = vec![(theme::ph::TRASH, w::DELETE, Tool::Delete), (turn.0, turn.1, Tool::Turn)];
        if i + 1 < count {
            tools.push((theme::ph::ARROW_DOWN, w::DOWN, Tool::Down));
        }
        if i > 0 {
            tools.push((theme::ph::ARROW_UP, w::UP, Tool::Up));
        }
        for (icon, tip, tool) in tools {
            let b = egui::Rect::from_min_size(egui::pos2(x - t::NB_TOOL, frame.top() + 2.0), egui::Vec2::splat(t::NB_TOOL));
            if small(ui, b, icon, tip, i, m) {
                seen.tool = Some(tool);
            }
            rects.push((format!("{tip}:{i}"), b));
            x = b.left();
        }
        if code {
            let b = egui::Rect::from_min_size(egui::pos2(x - t::NB_TOOL, frame.top() + 2.0), egui::Vec2::splat(t::NB_TOOL));
            if small(ui, b, theme::ph::PLAY, w::RUN_CELL_TIP, i, m) {
                acts.push(Act::Notebook(NbAct::Run(vec![cell.id])));
                seen.chosen = true;
            }
            rects.push((format!("{}:{i}", w::RUN_CELL), b));
        }
    }
    seen
}

fn small(ui: &mut egui::Ui, r: egui::Rect, icon: &str, tip: &str, cell: usize, m: &Mc) -> bool {
    let resp = ui.interact(r, ui.scope_id().with(("nb_tool", cell, tip)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(t::SLOG_ROW_RADIUS), if resp.hovered() { m.c.hover } else { m.c.surface });
    let ink = if resp.hovered() { m.c.text } else { m.c.muted };
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, icon, egui::FontId::proportional(t::NB_TOOL_TEXT), ink);
    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    clicked
}

struct Shown {
    rect: egui::Rect,
    focused: bool,
    /// What can finish the word being typed, and where the word starts.
    offer: Option<(Completion, egui::Rect)>,
}

/// The box a cell is typed in: code with its line numbers and colours, or plain text that wraps.
fn field(ui: &mut egui::Ui, cell: &mut Cell, on: bool, focus: bool, tables: &[(String, Vec<String>)], m: &Mc) -> Shown {
    let c = &m.c;
    let code = cell.cell.kind == CellKind::Code;
    let id = text_id(cell.id);
    let line = t::SLOG_CODE_TEXT * t::SLOG_CODE_LINE;
    let (dark, ink) = (m.dark, c.text);
    let bad_line = cell.outputs.iter().find_map(|o| if let Output::Error { line, .. } = o { *line } else { None });
    let back = ui.painter().add(egui::Shape::Noop);
    let width = ui.available_width();
    let mut result = None;
    let left = ui.cursor().left();
    ui.allocate_ui_with_layout(egui::vec2(width, 0.0), egui::Layout::left_to_right(egui::Align::Min), |ui| {
        let gutter = if code { t::NB_LINENO_W } else { 0.0 };
        ui.add_space(gutter);
        egui::ScrollArea::horizontal().id_salt("nb_h").auto_shrink([false, true]).show(ui, |ui| {
            let mut layouter = |ui: &egui::Ui, s: &dyn egui::TextBuffer, _wrap: f32| ui.fonts_mut(|f| f.layout_job(super::python_editor::highlight(s.as_str(), dark, ink)));
            let mut edit = egui::TextEdit::multiline(&mut cell.cell.text)
                .id(id)
                .font(if code { egui::FontId::new(t::SLOG_CODE_TEXT, egui::FontFamily::Monospace) } else { egui::FontId::proportional(t::NB_NOTE_TEXT) })
                .frame(egui::Frame::NONE.inner_margin(egui::epaint::MarginF32::symmetric(t::NB_CELL_PAD.x, t::NB_CELL_PAD.y)))
                .desired_width(if code { f32::INFINITY } else { width })
                .desired_rows(1)
                .lock_focus(true);
            if code {
                edit = edit.layouter(&mut layouter);
            }
            let out = edit.show(ui);
            if focus {
                out.response.request_focus();
                ui.scroll_to_rect(out.response.rect, None);
            }
            let cursor = out.state.cursor.char_range().map(|r| r.primary.index.0).filter(|_| out.response.has_focus());
            let offer = cursor.filter(|_| code).and_then(|at| complete_code(Lang::Python, &cell.cell.text, at, tables)).map(|a| {
                let word = out.galley.pos_from_cursor(egui::text::CCursor::new(a.start)).translate(out.galley_pos.to_vec2());
                (a, word)
            });
            result = Some((out.response.rect, out.galley_pos.y, out.response.has_focus(), offer));
        });
    });
    let (r, text_top, focused, offer) = result.unwrap_or((egui::Rect::NOTHING, 0.0, false, None));
    let rect = egui::Rect::from_min_max(egui::pos2(left, r.top()), egui::pos2(left + width, r.bottom()));
    if code {
        for n in 1..=cell.cell.text.split('\n').count() {
            let y = text_top + (n as f32 - 0.5) * line;
            if !ui.is_rect_visible(egui::Rect::from_center_size(egui::pos2(rect.left(), y), egui::vec2(1.0, line))) {
                continue;
            }
            let ink = if bad_line == Some(n) { m.bad } else { c.muted };
            let g = galley(ui, &n.to_string(), t::NB_PROMPT_TEXT, egui::FontFamily::Monospace, ink, None);
            ui.painter().galley(egui::pos2(rect.left() + t::NB_LINENO_W - g.size().x, y - g.size().y * 0.5), g, ink);
        }
    }
    let edge = if focused { c.accent } else if on { c.border_strong } else { c.border };
    let fill = if code { m.canvas } else { c.surface };
    ui.painter().set(back, egui::epaint::RectShape::new(rect, egui::epaint::CornerRadiusF32::same(t::NB_RADIUS), fill, egui::Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside));
    Shown { rect, focused, offer }
}

/// A text cell as finished text: headings, bullets, **bold** and `code` of Markdown.
fn note(ui: &mut egui::Ui, text: &str, m: &Mc) -> egui::Rect {
    let c = &m.c;
    let width = ui.available_width();
    let mut job = egui::text::LayoutJob { wrap: egui::text::TextWrapping { max_width: width - 2.0 * t::NB_CELL_PAD.x, ..Default::default() }, ..Default::default() };
    let fmt = |size: f32, family: egui::FontFamily, colour| egui::TextFormat { font_id: egui::FontId::new(size, family), color: colour, line_height: Some(size * t::SLOG_RELAXED), ..Default::default() };
    if text.trim().is_empty() {
        job.append(w::EMPTY_TEXT, 0.0, fmt(t::NB_NOTE_TEXT, egui::FontFamily::Proportional, c.muted));
    }
    for (i, l) in text.trim().lines().enumerate() {
        let new = if i > 0 { "\n" } else { "" };
        let level = l.chars().take_while(|ch| *ch == '#').count();
        if level > 0 && l.chars().nth(level) == Some(' ') {
            let size = t::NB_HEADINGS.get(level - 1).or(t::NB_HEADINGS.last()).copied().unwrap_or(t::NB_NOTE_TEXT);
            job.append(&format!("{new}{}", l.trim_start_matches('#').trim()), 0.0, fmt(size, theme::family_semibold(), c.text));
            continue;
        }
        let body = l.trim_start();
        let indent = &l[..l.len() - body.len()];
        let (mark, body) = match body.strip_prefix("- ").or(body.strip_prefix("* ")) {
            Some(rest) => ("\u{2022} ", rest),
            None => ("", body),
        };
        job.append(&format!("{new}{indent}{mark}"), 0.0, fmt(t::NB_NOTE_TEXT, egui::FontFamily::Proportional, c.text));
        for (j, part) in body.split("**").enumerate() {
            for (k, piece) in part.split('`').enumerate() {
                let family = if k % 2 == 1 { egui::FontFamily::Monospace } else if j % 2 == 1 { theme::family_semibold() } else { egui::FontFamily::Proportional };
                job.append(piece, 0.0, fmt(t::NB_NOTE_TEXT, family, c.text));
            }
        }
    }
    let g = ui.fonts_mut(|f| f.layout_job(job));
    let (r, _) = ui.allocate_exact_size(egui::vec2(width, g.size().y + 2.0 * t::NB_CELL_PAD.y), egui::Sense::hover());
    ui.painter().galley(r.min + t::NB_CELL_PAD, g, c.text);
    r
}

/// One result under a cell.
fn output(ui: &mut egui::Ui, o: &Output, picture: Option<&ImageSpec>, m: &Mc) -> egui::Rect {
    let c = &m.c;
    let width = ui.available_width();
    match o {
        Output::Text(s) => printed(ui, s, c.text2),
        Output::Table { table: p, .. } => {
            let row = line_h(t::SQL_TABLE_TEXT) + 2.0 * t::SQL_CELL_PAD;
            let bar = ui.spacing().scroll.bar_width + ui.spacing().scroll.bar_inner_margin;
            let (r, _) = ui.allocate_exact_size(egui::vec2(width, row * (p.rows.len().min(t::NB_TABLE_ROWS) + 1) as f32 + bar), egui::Sense::hover());
            super::sql_editor::result_table(ui, r, p, m);
            let g = galley(ui, &w::table_meta(p.rows.len(), p.total_rows, p.columns.len()), t::SLOG_COUNT_TEXT, egui::FontFamily::Proportional, c.muted, None);
            let (line, _) = ui.allocate_exact_size(egui::vec2(width, g.size().y + t::PY_OUT_LABEL_GAP), egui::Sense::hover());
            ui.painter().galley(egui::pos2(line.left(), line.bottom() - g.size().y), g, c.muted);
            r
        }
        Output::Picture { .. } => {
            let Some(spec) = picture else { return egui::Rect::NOTHING };
            // drawn at twice its size, so it is sharp; never wider than the cell
            let (pw, ph) = (spec.w as f32 * 0.5, spec.h as f32 * 0.5);
            let k = (width / pw.max(1.0)).min(1.0);
            let (r, _) = ui.allocate_exact_size(egui::vec2(pw * k, ph * k), egui::Sense::hover());
            let l = micro_parquet::charts::picture::place(micro_parquet::charts::layout::ChartLayout::blank(r, c.surface), spec, r);
            crate::ui::chart_render::paint_layout(ui.painter(), &l);
            r
        }
        Output::Error { line, message, trace } => {
            let top = ui.cursor().min;
            let text = line.map_or_else(|| message.clone(), |l| w::error_at(l, message));
            let bottom = boxed(ui, egui::Rect::from_min_size(top, egui::vec2(width, f32::INFINITY)), &text, m.bad_soft, m.bad);
            let r = egui::Rect::from_min_max(top, egui::pos2(top.x + width, bottom));
            ui.allocate_rect(r, egui::Sense::hover());
            if !trace.is_empty() {
                ui.add_space(t::NB_OUT_GAP);
                printed(ui, trace, c.muted);
            }
            r
        }
    }
}

/// Text as Python printed it; a long one scrolls.
fn printed(ui: &mut egui::Ui, s: &str, ink: egui::Color32) -> egui::Rect {
    egui::ScrollArea::vertical()
        .max_height(t::NB_TEXT_MAX_H)
        .auto_shrink([false, true])
        .show(ui, |ui| ui.add(egui::Label::new(egui::RichText::new(s.trim_end_matches('\n')).font(egui::FontId::new(t::SLOG_SNIP_CODE, egui::FontFamily::Monospace)).color(ink)).wrap()).rect)
        .inner
}

/// A coloured message box at the top of `room`; gives its bottom.
fn boxed(ui: &egui::Ui, room: egui::Rect, s: &str, fill: egui::Color32, ink: egui::Color32) -> f32 {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), egui::FontId::new(t::SLOG_RES_TEXT, theme::family_medium()), ink, (room.width() - 2.0 * t::SLOG_OK_PAD).max(1.0));
    for sec in &mut job.sections {
        sec.format.line_height = Some(t::SLOG_RES_TEXT * t::SLOG_RELAXED);
    }
    let g = ui.fonts_mut(|f| f.layout_job(job));
    let r = egui::Rect::from_min_size(room.min, egui::vec2(room.width(), g.size().y + 2.0 * t::SLOG_OK_PAD));
    ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(t::SLOG_SNIP_RADIUS), fill);
    ui.painter().galley(r.min + egui::Vec2::splat(t::SLOG_OK_PAD), g, ink);
    r.bottom()
}
