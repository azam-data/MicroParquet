//! The room round the SQL, Python and step editors' text (the owner's point of 29 Dec 2026, not in the prototype): the buttons
//! that show or hide each panel, remembered in the settings, and the editor's own window (Pop out, Dock back).
//!
//! While the editor is in its own window the app window stays usable, so the project can change under the text. SQL and Python
//! read their table when they run, and refuse when it was closed. The step editor's text is a picture of the project: it is
//! written again when the project changes, and when the user has typed in it, Apply refuses instead of undoing that change.

use super::step_editor::{Act, Kind, Pane, StepEditor};
use crate::ui::pivot_builder::{window_placement, PopoutPlacement};
use crate::ui::prelude::*;
use crate::ui::theme_steplog as t;
use crate::ui::v6::model::{button_size, galley, Mc};
use crate::ui::v6::words::{pyeditor, savedcode, sqleditor, steplog as w};
use micro_parquet::settings::EditorPanels;

/// A panel that can be shown or hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Panel {
    /// The saved code, or the step editor's pages.
    List,
    Helper,
    Result,
    /// Python help.
    Help,
}

/// The editor's own window: whether it is out, and where it is.
#[derive(Debug, Default)]
pub(crate) struct EditorWindow {
    pub out: bool,
    start: Option<PopoutPlacement>,
    live: Option<[f32; 4]>,
    /// Bring the window to the front at the next frame.
    front: bool,
    /// When the project was last held against the step editor's text.
    checked_at: f64,
    /// A dialog (nickname, Python packages, "Run its Python?") that was opened from the window: it is shown there.
    pub dialog_here: bool,
}

/// How often the text is held against the project while the editor is in its own window, in seconds.
const CHECK_EVERY: f64 = 0.5;

fn window_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("editor_popout")
}

impl StepEditor {
    /// The panels this editor has, in the order of their buttons.
    pub(super) fn panels(&self) -> Vec<Panel> {
        let mut v = Vec::new();
        // a chart's script is kept by the chart: it has no list
        if self.py_chart.is_none() {
            v.push(Panel::List);
        }
        v.push(Panel::Helper);
        // a notebook's results are under its cells
        if !self.notebook {
            v.push(Panel::Result);
        }
        if self.kind == Kind::Python {
            v.push(Panel::Help);
        }
        v
    }

    pub(super) fn shows(&self, p: Panel) -> bool {
        self.panels().contains(&p)
            && match p {
                Panel::List => self.show.list,
                Panel::Helper => self.show.helper,
                Panel::Result => self.show.result,
                Panel::Help => self.show.help,
            }
    }

    /// The name of the code or page in the editor, said in the bar while its list is hidden.
    pub(super) fn name_shown(&self) -> Option<String> {
        if self.shows(Panel::List) {
            return None;
        }
        match self.kind {
            Kind::Steps => (self.page != "All").then(|| w::page_title(&self.page)),
            _ if self.py_chart.is_some() => None,
            _ => Some(self.note.clone().unwrap_or_else(|| self.draft.clone())),
        }
    }

    /// Text that would be lost if the editor were replaced: steps that are not applied, or a chart's script that is not saved.
    pub(super) fn unkept(&self) -> bool {
        self.dirty() || (self.py_chart.is_some() && self.text != self.shown)
    }
}

fn set(p: &mut EditorPanels, panel: Panel, on: bool) {
    match panel {
        Panel::List => p.list = on,
        Panel::Helper => p.helper = on,
        Panel::Result => p.result = on,
        Panel::Help => p.help = on,
    }
}

/// A panel button's word, icon (for a narrow window) and tip.
fn face(ed: &StepEditor, p: Panel) -> (&'static str, &'static str, &'static str) {
    match p {
        Panel::List if ed.kind == Kind::Steps => (w::PAGES, theme::ph::SIDEBAR_SIMPLE, w::LIST_TIP),
        Panel::List => (savedcode::TITLE, theme::ph::SIDEBAR_SIMPLE, savedcode::LIST_TIP),
        Panel::Helper => (w::HELPER, theme::ph::SQUARE_HALF_BOTTOM, w::HELPER_TIP),
        Panel::Result => (w::SHOW_RESULT, theme::ph::SQUARE_HALF, w::RESULT_TIP),
        Panel::Help => (pyeditor::HELP, theme::ph::BOOK_OPEN, pyeditor::HELP_TIP),
    }
}

/// The width of the panel buttons, with their words or as icons.
pub(super) fn panel_buttons_width(ui: &egui::Ui, ed: &StepEditor, words: bool) -> f32 {
    ed.panels().iter().map(|p| button_size(ui, if words { face(ed, *p).0 } else { face(ed, *p).1 }, true).x + t::SLOG_BTN_GAP).sum()
}

/// The panel buttons, right-aligned at `x`: each is in the accent colour while its panel shows. Gives the left edge.
pub(super) fn panel_buttons(ui: &mut egui::Ui, bar: egui::Rect, mut x: f32, ed: &StepEditor, words: bool, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) -> f32 {
    for p in ed.panels().into_iter().rev() {
        let (word, icon, tip) = face(ed, p);
        let label = if words { word } else { icon };
        let s = button_size(ui, label, true);
        let r = egui::Rect::from_min_size(egui::pos2(x - s.x, bar.center().y - s.y * 0.5), s);
        if bar_toggle(ui, r, label, word, ed.shows(p), tip, m) {
            acts.push(Act::Panel(p));
        }
        rects.push((word.to_string(), r));
        x = r.left() - t::SLOG_BTN_GAP;
    }
    x
}

/// A small button that is on (`pv-bg-accent-soft border-[var(--accent)]`, the prototype's helper button) or off.
pub(super) fn bar_toggle(ui: &mut egui::Ui, r: egui::Rect, label: &str, name: &str, on: bool, tip: &str, m: &Mc) -> bool {
    let c = &m.c;
    let resp = ui.interact(r, ui.scope_id().with(("editor_toggle", name)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, name));
    let (fill, line, ink) = match (on, resp.hovered()) {
        (true, _) => (c.accent_soft, c.accent, c.accent),
        (false, true) => (c.hover, c.border_strong, c.text),
        (false, false) => (c.surface, c.border, c.text),
    };
    ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::XS_BTN_RADIUS), fill, egui::Stroke::new(1.0_f32, line), egui::StrokeKind::Middle);
    let g = galley(ui, label, theme::XS_BTN_TEXT, theme::family_medium(), ink, None);
    ui.painter().galley(r.center() - g.size() * 0.5, g, ink);
    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    clicked
}

impl MicroParquetApp {
    /// The panels as this kind of editor was left.
    pub(crate) fn editor_panels(&mut self, kind: Kind) -> &mut EditorPanels {
        let s = &mut self.settings.editors;
        match kind {
            Kind::Steps => &mut s.steps,
            Kind::Sql => &mut s.sql,
            Kind::Python => &mut s.python,
        }
    }

    /// A panel button was pressed: show or hide it, and keep that for the next time.
    pub(super) fn editor_panel_toggle(&mut self, p: Panel) {
        let Some(ed) = self.shell6.step_editor.as_mut() else { return };
        let on = !ed.shows(p);
        set(&mut ed.show, p, on);
        if p == Panel::List && !on {
            (ed.renaming, ed.deleting) = (None, None);
        }
        let kind = ed.kind;
        set(self.editor_panels(kind), p, on);
        self.save_settings();
    }

    // -------------------------------------------------------------------------------------------- the window

    pub(crate) fn editor_popped(&self) -> bool {
        self.shell6.editor_window.out && self.shell6.step_editor.is_some()
    }

    /// Moves the editor to its own window, or back.
    pub(super) fn editor_pop(&mut self, out: bool) {
        if !out {
            self.editor_window_gone();
        }
        self.shell6.editor_window.out = out;
    }

    /// The window closes: where it was is kept.
    fn editor_window_gone(&mut self) {
        let win = std::mem::take(&mut self.shell6.editor_window);
        if let Some(r) = win.live.filter(|r| self.settings.editors.window != Some(*r)) {
            self.settings.editors.window = Some(r);
            self.save_settings();
        }
    }

    /// Asked to open an editor while one is in its own window. The same one comes to the front, and one with text that would be
    /// lost stays; `true`: nothing is to be opened. Any other gives its place (and its window) to the new one.
    pub(super) fn editor_stays(&mut self, kind: Kind, table: Option<u64>, chart: Option<super::python_editor::PyChart>) -> bool {
        if !self.editor_popped() {
            return false;
        }
        let Some(ed) = &self.shell6.step_editor else { return false };
        let same = ed.kind == kind && ed.py_chart == chart && (kind == Kind::Steps || Some(ed.table.0) == table);
        if same || ed.unkept() {
            if !same {
                self.status_message = w::UNAPPLIED.to_string();
            }
            self.shell6.editor_window.front = true;
            return true;
        }
        self.code_keep();
        self.editor_job_stop();
        false
    }

    pub(super) fn editor_job_stop(&mut self) {
        if let Some(id) = self.shell6.step_editor.as_mut().and_then(|e| e.job.take()) {
            self.jobs.cancel(id);
        }
    }

    /// The project is about to be replaced: `true` when the editor in its own window has text that would be lost.
    pub(crate) fn editor_holds_project(&mut self) -> bool {
        let holds = self.editor_popped() && self.shell6.step_editor.as_ref().is_some_and(StepEditor::unkept);
        if holds {
            self.status_message = w::UNAPPLIED.to_string();
            self.shell6.editor_window.front = true;
        }
        holds
    }

    /// The work the editor was on is closed (its code was kept before).
    pub(crate) fn editor_drop(&mut self) {
        self.editor_job_stop();
        self.shell6.step_editor = None;
    }

    /// Draws the editor when it is open, in the app window or in its own.
    pub(crate) fn render_step_editor(&mut self, ctx: &egui::Context) {
        if self.shell6.step_editor.is_none() {
            if self.shell6.editor_window.out {
                self.editor_window_gone();
            }
            return;
        }
        // a backend without windows keeps the editor in the app
        if self.shell6.editor_window.out && ctx.embed_viewports() {
            self.shell6.editor_window = EditorWindow::default();
        }
        if !self.shell6.editor_window.out {
            return self.editor_docked(ctx, !ctx.embed_viewports());
        }
        // Viewer mode changes nothing: the window comes back, as it was, in Author mode
        if self.shell6.mode.is_read_only() {
            return;
        }
        self.show_editor_window(ctx);
    }

    fn show_editor_window(&mut self, ctx: &egui::Context) {
        if self.shell6.editor_window.start.is_none() {
            let (main, monitor) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
            self.shell6.editor_window.start = Some(window_placement(self.settings.editors.window, main, monitor, t::SLOG_POPOUT_SIZE, t::SLOG_POPOUT_MIN));
        }
        let Some(start) = self.shell6.editor_window.start else { return };
        let (what, table) = self.shell6.step_editor.as_ref().map_or(("", ""), |e| match e.kind {
            Kind::Steps => (w::BADGE, ""),
            Kind::Sql => (sqleditor::BADGE, e.table.1.as_str()),
            Kind::Python => (pyeditor::BADGE, e.table.1.as_str()),
        });
        let mut builder = egui::ViewportBuilder::default()
            .with_title(w::window_title(micro_parquet::edition::APP_NAME, what, table))
            .with_inner_size(start.size)
            .with_min_inner_size(t::SLOG_POPOUT_MIN)
            .with_resizable(true)
            .with_maximize_button(true)
            .with_minimize_button(true);
        if let Some(p) = start.pos {
            builder = builder.with_position(p);
        }
        if std::mem::take(&mut self.shell6.editor_window.front) {
            ctx.send_viewport_cmd_to(window_id(), egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd_to(window_id(), egui::ViewportCommand::Focus);
        }
        ctx.show_viewport_immediate(window_id(), builder, |ui, class| {
            if class == egui::ViewportClass::EmbeddedWindow {
                self.editor_pop(false);
                return;
            }
            self.editor_window_ui(ui);
        });
    }

    /// What fills the editor's own window (tests draw it in a window of its size). The window's close button docks it back, as in
    /// the app's other windows; Escape does nothing here.
    pub(crate) fn editor_window_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) {
            self.editor_pop(false);
            ctx.request_repaint_of(egui::ViewportId::ROOT);
            return;
        }
        ctx.input(|i| {
            let v = i.viewport();
            // a maximised or minimised window's place is not one to come back to
            let plain = v.maximized != Some(true) && v.minimized != Some(true);
            if let (true, Some(o), Some(inner)) = (plain, v.outer_rect, v.inner_rect) {
                self.shell6.editor_window.live = Some([o.min.x, o.min.y, inner.width(), inner.height()]);
            }
        });
        self.editor_follow_project(ctx);
        let had_dialog = self.editor_dialog_open();
        let save = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
        let rect = ctx.content_rect();
        ui.painter().rect_filled(rect, 0.0, theme::tokens(self.dark_mode).surface);
        let acts = self.editor_draw(ui, rect, super::step_editor::Place::Own);
        self.editor_finish(ctx, acts);
        if save {
            self.run_command(ctx, micro_parquet::commands::CommandId::ProjectSave);
        }
        let dialog = self.editor_dialog_open();
        if dialog && !had_dialog {
            self.shell6.editor_window.dialog_here = true;
        }
        self.shell6.editor_window.dialog_here &= dialog;
        if self.shell6.editor_window.dialog_here {
            self.editor_dialogs(ctx);
        }
    }

    fn editor_dialog_open(&self) -> bool {
        self.shell6.nickname.is_some() || self.shell6.python_packages.is_some() || self.project.python_ask.is_some()
    }

    /// The dialogs an editor can open. They are drawn in the app window, or in the editor's own when they were opened there.
    pub(crate) fn editor_dialogs(&mut self, ctx: &egui::Context) {
        self.render_python_packages(ctx);
        self.render_python_ask(ctx);
        self.render_nickname(ctx);
    }

    // ------------------------------------------------------------------------ the project under the text

    /// The project as the step editor writes it, without the notes on past changes: two that are equal have the same steps and pages.
    fn step_log_base(&self, page: &str) -> String {
        let page = (page != "All").then_some(page);
        micro_parquet::steps_lang::log::write_log(&self.step_log_tables(), &self.page_states(), &[], page, false)
    }

    /// Remembers the project that the step editor's text was written from.
    pub(super) fn step_editor_mark(&mut self) {
        let Some(page) = self.shell6.step_editor.as_ref().filter(|e| e.kind == Kind::Steps).map(|e| e.page.clone()) else { return };
        let base = self.step_log_base(&page);
        if let Some(e) = self.shell6.step_editor.as_mut() {
            e.base = base;
        }
    }

    /// Writes the step editor's text again from the project; what was typed is dropped.
    pub(super) fn step_editor_reload(&mut self) {
        let Some(page) = self.shell6.step_editor.as_ref().map(|e| e.page.clone()) else { return };
        let text = self.step_log_text(&page);
        if let Some(e) = self.shell6.step_editor.as_mut() {
            e.shown = text.clone();
            e.text = text;
            e.pane = Pane::Intro;
        }
        self.step_editor_mark();
    }

    /// While the app window is usable: a step editor nobody typed in shows the project as it is now, and a notebook says when its
    /// table has changed.
    fn editor_follow_project(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if (now - self.shell6.editor_window.checked_at).abs() < CHECK_EVERY {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(CHECK_EVERY));
            return;
        }
        self.shell6.editor_window.checked_at = now;
        let Some(ed) = &self.shell6.step_editor else { return };
        if ed.kind == Kind::Steps && !ed.dirty() {
            let (page, before) = (ed.page.clone(), ed.text.clone());
            let text = self.step_log_text(&page);
            if text != before {
                if let Some(e) = self.shell6.step_editor.as_mut() {
                    e.shown = text.clone();
                    e.text = text;
                }
                self.step_editor_mark();
            }
        } else if ed.notebook {
            self.notebook_check_table();
        }
    }

    /// True when applying the step editor's text would undo a change made in the app window since it was written; it is refused.
    pub(super) fn step_editor_outdated(&mut self) -> bool {
        let Some(ed) = self.shell6.step_editor.as_ref() else { return false };
        if self.step_log_base(&ed.page) == ed.base {
            return false;
        }
        self.step_editor_set_pane(Pane::Outdated);
        true
    }
}
