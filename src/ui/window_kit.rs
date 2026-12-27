//! The parts every window of the approved window guide is made of (25 Dec 2026, artifact TSXacWVu9utxdiCwCssZAb): the label over a box,
//! boxes side by side, the coloured result line, the steps at the left, the footer's note, and the live preview of the result.
//! Sizes and colours are the prototype's (`theme`); the preview's figures come from the engine (`micro_parquet::window_preview`).

use crate::app::MicroParquetApp;
use crate::ui::theme;
use crate::ui::v6::add_column as sheet;
use eframe::egui;
use micro_parquet::jobs::JobKind;
use micro_parquet::models::{format_with_commas, grid_cell_text, ColumnFormatSpec, TabSource, TransformStep};
use micro_parquet::tab_jobs::JobOutput;
use micro_parquet::window_preview::{compute, Outcome, PreviewRequest, PreviewResult, Shown};
use std::collections::HashMap;
use std::rc::Rc;

pub mod words {
    pub const UNDO: &str = "Adds a step you can undo.";
    pub const EDIT: &str = "Changes this step. You can undo it.";
    pub const NEW_TAB: &str = "Opens in a new tab. Nothing else changes.";
    pub const PREVIEW: &str = "PREVIEW OF THE RESULT";
    pub const WORKING: &str = "Working it out\u{2026}";
    pub const NONE: &str = "(none)";
    pub const CHOOSE: &str = "Choose\u{2026}";
    pub const CANCEL: &str = "Cancel";
}

/// How long the settings must stand still before the preview is worked out again.
const WAIT_S: f64 = if cfg!(test) { 0.0 } else { 0.2 }; // not a size: seconds
/// The old columns shown beside the ones a step makes.
const CONTEXT_COLUMNS: usize = 3;
/// More new columns than this leave room for one old column only.
const MANY_NEW: usize = 3;
/// A list of columns longer than this has a search box.
const LONG_LIST: usize = 12;

/// What a coloured line says: good, look at this, or stopped.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Good,
    Look,
    Stopped,
}

impl Tone {
    fn mark(self, tk: &theme::Tokens) -> (&'static str, egui::Color32) {
        match self {
            Tone::Good => (theme::ph::CHECK_CIRCLE, tk.success),
            Tone::Look => (theme::ph::WARNING, tk.warning),
            Tone::Stopped => (theme::ph::X_CIRCLE, tk.danger),
        }
    }
}

/// The preview as it is drawn: the cells as the grid would write them, and the row counts.
pub(crate) struct Drawn {
    cells: sheet::Preview,
    pub rows_before: usize,
    pub rows_after: usize,
    pub new_columns: usize,
    notes: Vec<String>,
}

/// The open window's preview: what was asked last and what came back.
#[derive(Default)]
pub struct LivePreview {
    /// How the numbers of a tool's result are written, when it is not the open table's way.
    formats: Option<HashMap<String, ColumnFormatSpec>>,
    /// The new columns a person looks for first, shown before the step's other ones.
    lead: &'static [&'static str],
    key: Option<String>,
    /// When the settings last changed, while the new preview has not been asked for yet.
    changed_at: Option<f64>,
    token: u64,
    waiting: bool,
    fresh: Option<Result<Shown, String>>,
    drawn: Option<Result<Rc<Drawn>, String>>,
}

impl Drawn {
    /// No row to show.
    pub fn is_empty(&self) -> bool {
        self.cells.rows.is_empty()
    }
}

impl LivePreview {
    pub(crate) fn take(&mut self, r: PreviewResult) {
        if r.token == self.token {
            self.waiting = false;
            self.fresh = Some(r.shown);
        }
    }

    pub(crate) fn fail(&mut self, why: String) {
        self.waiting = false;
        self.fresh = Some(Err(why));
    }
}

/// The preview for one frame of a window.
#[derive(Clone, Default)]
pub(crate) struct PreviewView {
    /// Why there is nothing to work out yet.
    pub problem: Option<String>,
    working: bool,
    drawn: Option<Result<Rc<Drawn>, String>>,
}

impl PreviewView {
    /// The heading, a line about the row counts, then the first rows.
    pub fn show(&self, ui: &mut egui::Ui) {
        self.show_with(ui, |d| rows_line(d.rows_before, d.rows_after, d.new_columns))
    }

    /// `show` with the window's own words about the result.
    pub fn show_with(&self, ui: &mut egui::Ui, says: impl FnOnce(&Drawn) -> String) {
        let ink = sheet::ink_of(ui.visuals().dark_mode);
        ui.horizontal(|ui| {
            ui.label(sheet::small_bold(words::PREVIEW, ink.muted));
            if self.working {
                ui.label(egui::RichText::new(words::WORKING).size(theme::AC_SMALL).color(ink.muted));
            }
        });
        ui.add_space(theme::AC_PREVIEW_GAP - ui.spacing().item_spacing.y);
        if let Some(p) = &self.problem {
            strip(ui, Tone::Look, p);
            return;
        }
        match &self.drawn {
            Some(Ok(d)) => {
                strip(ui, if d.rows_after == 0 { Tone::Look } else { Tone::Good }, &says(d));
                for n in &d.notes {
                    strip(ui, Tone::Look, n);
                }
                ui.add_space(theme::AC_PREVIEW_GAP - ui.spacing().item_spacing.y);
                sheet::table(ui, &d.cells, &ink);
            }
            Some(Err(e)) => strip(ui, Tone::Stopped, e),
            None => {}
        }
    }
}

pub fn number(n: usize) -> String {
    format_with_commas(n as f64, 0)
}

fn rows_line(before: usize, after: usize, new_columns: usize) -> String {
    let columns = match new_columns {
        0 => String::new(),
        1 => ", 1 new column".to_string(),
        n => format!(", {n} new columns"),
    };
    if before == after {
        format!("{} rows{columns}", number(after))
    } else {
        format!("{} rows before, {} after{columns}", number(before), number(after))
    }
}

impl MicroParquetApp {
    /// The preview of the step a window would add (or `Err`: why it makes none yet).
    pub(crate) fn live_step(&mut self, ctx: &egui::Context, step: Result<TransformStep, String>) -> PreviewView {
        self.live(ctx, step.map(Outcome::Step))
    }

    /// `live_step` with the new columns named in `lead` shown first.
    #[cfg(feature = "banking")]
    pub(crate) fn live_step_first(&mut self, ctx: &egui::Context, step: Result<TransformStep, String>, lead: &'static [&'static str]) -> PreviewView {
        self.window_preview.lead = lead;
        let view = self.live_step(ctx, step);
        self.window_preview.lead = &[];
        view
    }

    /// The preview of the tab a tool would open, its numbers written as that tab writes them.
    pub(crate) fn live_result(&mut self, ctx: &egui::Context, made: Result<(TabSource, HashMap<String, ColumnFormatSpec>), String>) -> PreviewView {
        let made = made.map(|(source, formats)| {
            self.window_preview.formats = Some(formats);
            Outcome::Result(Box::new(source))
        });
        let view = self.live(ctx, made);
        self.window_preview.formats = None;
        view
    }

    /// The preview of what the open window would make. It is asked for again when the settings changed and then stood still for a
    /// moment; until the answer comes the last one stays, with "Working it out…" beside its heading.
    pub(crate) fn live(&mut self, ctx: &egui::Context, outcome: Result<Outcome, String>) -> PreviewView {
        let outcome = match outcome {
            Ok(o) => o,
            Err(problem) => return PreviewView { problem: Some(problem), ..Default::default() },
        };
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return PreviewView { problem: Some("Open a table first.".to_string()), ..Default::default() };
        };
        let steps: Vec<TransformStep> = tab.steps.iter().take(self.picker_prefix_len()).cloned().collect();
        let what = match &outcome {
            Outcome::Step(s) => format!("{s:?}"),
            Outcome::Table(t) | Outcome::Result(t) => format!("{t:?}"),
            Outcome::Master(m) => format!("{m:?}"),
            Outcome::Files { column } => format!("files {column}"),
        };
        let key = format!("{} {} {steps:?} {what}", tab.id, std::mem::discriminant(&self.active_tool).clone().hash_text());
        let now = ctx.input(|i| i.time);
        let live = &mut self.window_preview;
        if live.key.as_deref() != Some(key.as_str()) {
            // another window or another table: nothing of the old preview may stay on screen
            let place = |k: &str| k.split(' ').take(2).collect::<Vec<_>>().join(" ");
            if live.key.as_deref().map(place) != Some(place(&key)) {
                live.drawn = None;
            }
            live.key = Some(key);
            live.changed_at = Some(now);
            live.fresh = None;
            live.token += 1;
            live.waiting = true;
        }
        if let Some(at) = live.changed_at {
            if now - at >= WAIT_S {
                live.changed_at = None;
                let req = PreviewRequest { token: live.token, source: tab.source.clone(), steps, outcome, temp_dir: self.paths.temp_dir.clone() };
                self.jobs.submit(micro_parquet::jobs::JobKey::tab(JobKind::WindowPreview, tab.id), "Preview", false, move |ctx| compute(req, ctx).map(|r| JobOutput::WindowPreview(Box::new(r))));
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(WAIT_S - (now - at)));
            }
        }
        if let Some(fresh) = self.window_preview.fresh.take() {
            let drawn = fresh.map(|s| Rc::new(self.draw_shown(&s)));
            self.window_preview.drawn = Some(drawn);
        }
        PreviewView { problem: None, working: self.window_preview.waiting, drawn: self.window_preview.drawn.clone() }
    }

    fn draw_shown(&self, s: &Shown) -> Drawn {
        let new = |n: &str| s.new_columns.iter().any(|c| c == n);
        let all = s.rows.get_columns();
        // new columns stand after the first old ones, so that they are in view
        let limit = if s.new_columns.is_empty() { usize::MAX } else if s.new_columns.len() > MANY_NEW { 1 } else { CONTEXT_COLUMNS };
        let mut columns: Vec<_> = all.iter().filter(|c| !new(c.name())).take(limit).collect();
        let new_from = if s.new_columns.is_empty() { usize::MAX } else { columns.len() };
        let lead = self.window_preview.lead;
        columns.extend(lead.iter().filter_map(|n| all.iter().find(|c| new(c.name()) && c.name().as_str() == *n)));
        columns.extend(all.iter().filter(|c| new(c.name()) && !lead.contains(&c.name().as_str())));
        let empty = Default::default();
        let formats = self.window_preview.formats.as_ref().or(self.tabs.get(self.active_tab).map(|t| &t.col_formats)).unwrap_or(&empty);
        let mut rows = Vec::new();
        if s.rows.height() > 0 {
            rows.push(columns.iter().map(|c| c.name().to_string()).collect::<Vec<_>>());
        }
        for i in 0..s.rows.height() {
            rows.push(columns.iter().map(|c| grid_cell_text(c, i, formats, self.num_format, self.global_decimals).unwrap_or_else(|| "(blank)".to_string())).collect());
        }
        let numeric = columns.iter().map(|c| c.dtype().is_numeric()).collect();
        Drawn { cells: sheet::Preview { rows, numeric, new_from }, rows_before: s.rows_before, rows_after: s.rows_after, new_columns: s.new_columns.len(), notes: s.notes.clone() }
    }

    /// `Table: x`, beside a window's title.
    pub(crate) fn table_beside(&self) -> String {
        self.tabs.get(self.active_tab).map(|t| format!("Table: {}", t.title)).unwrap_or_default()
    }
}

trait HashText {
    fn hash_text(&self) -> String;
}
impl<T: std::hash::Hash> HashText for T {
    fn hash_text(&self) -> String {
        use std::hash::Hasher;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut h);
        h.finish().to_string()
    }
}

/// The line that says how it went: green, amber or red.
pub fn strip(ui: &mut egui::Ui, tone: Tone, text: &str) {
    let tk = theme::tokens(ui.visuals().dark_mode);
    let (icon, colour) = tone.mark(tk);
    egui::Frame::NONE
        .fill(colour.gamma_multiply(theme::STRIP_FILL))
        .stroke(theme::line(colour.gamma_multiply(theme::STRIP_LINE)))
        .corner_radius(theme::AC_CARD_RADIUS)
        .inner_margin(egui::Margin::symmetric(theme::STRIP_PAD.x as i8, theme::STRIP_PAD.y as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::AC_BTN_GAP;
                ui.label(egui::RichText::new(icon).size(theme::AC_TEXT).color(colour));
                ui.add(egui::Label::new(egui::RichText::new(text).size(theme::AC_TABLE_TEXT).color(tk.ink)).wrap());
            });
        });
}

/// Small grey words that explain.
pub fn note(ui: &mut egui::Ui, text: impl Into<String>) {
    let muted = theme::tokens(ui.visuals().dark_mode).muted;
    ui.add(egui::Label::new(egui::RichText::new(text).size(theme::AC_SMALL).color(muted)).wrap());
}

/// How a check went, as a small line without a box; grey while there is nothing to say.
pub fn said(ui: &mut egui::Ui, tone: Option<Tone>, text: &str) -> egui::Response {
    let tk = theme::tokens(ui.visuals().dark_mode);
    let line = match tone.map(|t| t.mark(tk)) {
        Some((icon, colour)) => theme::semibold(format!("{icon}  {text}")).color(colour),
        None => egui::RichText::new(text).color(tk.muted),
    };
    ui.add(egui::Label::new(line.size(theme::AC_SMALL)).wrap())
}

/// The label over a box.
pub fn label(ui: &mut egui::Ui, text: &str) {
    let muted = theme::tokens(ui.visuals().dark_mode).muted;
    let gap = ui.spacing().item_spacing.y;
    ui.label(sheet::small_bold(text, muted));
    ui.add_space(theme::AC_LABEL_GAP - gap);
}

/// The space between two groups of boxes.
pub fn gap(ui: &mut egui::Ui) {
    ui.add_space((theme::AC_FIELD_GAP - ui.spacing().item_spacing.y).max(0.0));
}

/// Boxes side by side, `n` of the same width.
pub fn side_by_side(ui: &mut egui::Ui, n: usize, add: impl FnOnce(&mut [egui::Ui])) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = theme::AC_GRID_GAP;
        ui.columns(n.max(1), add);
    });
}

/// Labelled boxes two to a line, one after the other: a form whose boxes come and go keeps its lines full.
#[derive(Default)]
pub struct Flow {
    /// The place of the line's first box, while its second is still to come.
    first: Option<egui::Rect>,
    begun: bool,
}

impl Flow {
    pub fn new() -> Self {
        Self::default()
    }

    /// The next box, under its label. It has half of the width.
    pub fn cell<R>(&mut self, ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        if self.first.is_none() && std::mem::replace(&mut self.begun, true) {
            gap(ui);
        }
        let w = ((ui.available_width() - theme::AC_GRID_GAP) / 2.0).max(0.0);
        let at = self.first.map_or(ui.cursor().min, |f| egui::pos2(f.right() + theme::AC_GRID_GAP, f.top()));
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(name).max_rect(egui::Rect::from_min_size(at, egui::vec2(w, f32::INFINITY))).layout(egui::Layout::top_down(egui::Align::Min)));
        label(&mut child, name);
        let r = add(&mut child);
        let place = egui::Rect::from_min_size(at, egui::vec2(w, child.min_rect().height()));
        match self.first.take() {
            None => self.first = Some(place),
            Some(f) => self.line(ui, f.union(place)),
        }
        r
    }

    fn line(&mut self, ui: &mut egui::Ui, place: egui::Rect) {
        ui.allocate_rect(place, egui::Sense::hover());
    }

    /// Ends the form: a box that stands alone keeps its half.
    pub fn end(&mut self, ui: &mut egui::Ui) {
        if let Some(f) = self.first.take() {
            self.line(ui, f);
        }
    }
}

/// A group of settings that folds: a line, its name with the mark that says whether it is open, then what `add` draws. It starts
/// folded. Returns the place of its name.
pub fn fold(ui: &mut egui::Ui, id: &str, name: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::Rect {
    let ink = sheet::ink_of(ui.visuals().dark_mode);
    let open_id = egui::Id::unique(("window_fold", id));
    let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::FOLD_H), egui::Sense::click());
    ui.painter().hline(rect.x_range(), rect.top(), theme::line(ink.border));
    let colour = if r.hovered() || open { ink.accent } else { ink.text };
    let mark = if open { theme::ph::CARET_DOWN } else { theme::ph::CARET_RIGHT };
    ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, mark, egui::FontId::proportional(theme::AC_SMALL), ink.muted);
    ui.painter().text(rect.left_center() + egui::vec2(theme::FOLD_MARK_W, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::new(theme::AC_TABLE_TEXT, theme::family_semibold()), colour);
    let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, name));
    if r.clicked() {
        ui.data_mut(|d| d.insert_temp(open_id, !open));
    }
    if open {
        ui.push_id(id, add);
        gap(ui);
    }
    rect
}

/// A white card on a window's canvas.
pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    let ink = sheet::ink_of(ui.visuals().dark_mode);
    egui::Frame::NONE.fill(ink.surface).stroke(theme::line(ink.border)).corner_radius(theme::AC_CARD_RADIUS).inner_margin(theme::AC_CARD_PAD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    })
}

/// One line with its parts from the right (add the last one first), as high as a button. A plain right-to-left layout would take all the
/// height that is left and stand in the middle of it.
pub fn from_right<R>(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), height), egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(false), add).inner
}

pub fn text_box(ui: &mut egui::Ui, name: &str, value: &mut String) -> egui::Response {
    label(ui, name);
    sheet::input(ui, value, false)
}

/// A text box for a number, a date, a path or an expression.
pub fn mono_box(ui: &mut egui::Ui, name: &str, value: &mut String) -> egui::Response {
    label(ui, name);
    sheet::input(ui, value, true)
}

/// A number in a full-width box; `suffix` is its unit.
pub fn number_box<N: egui::emath::Numeric>(ui: &mut egui::Ui, name: &str, value: &mut N, range: std::ops::RangeInclusive<N>, speed: f64, suffix: &str) -> egui::Response {
    label(ui, name);
    let w = ui.available_width();
    ui.add_sized(egui::vec2(w, theme::CONTROL_H), egui::DragValue::new(value).range(range).speed(speed).suffix(suffix))
}

/// A list of columns over the full width, with a search box when it is long. `none` is the words for "no column", when that is a choice.
pub fn column_box(ui: &mut egui::Ui, id: &str, name: &str, value: &mut String, columns: &[String], none: Option<&str>) -> egui::Response {
    label(ui, name);
    let shown = if value.is_empty() { none.unwrap_or(words::CHOOSE).to_string() } else { value.clone() };
    let w = ui.available_width();
    crate::ui::colpick::SearchCombo::from_id_salt(id)
        .width(w)
        .selected_text(shown)
        .show_ui(ui, columns.len(), |ui, q| {
            if let Some(n) = none.filter(|_| q.is_empty()) {
                ui.selectable_value(value, String::new(), n);
            }
            for c in columns.iter().filter(|c| crate::ui::colpick::hit(q, c)) {
                ui.selectable_value(value, c.clone(), c);
            }
            crate::ui::colpick::no_match(ui, q, columns.iter().any(|c| crate::ui::colpick::hit(q, c)));
        })
        .response
}

/// Columns to tick, in a box that scrolls, with All and None and a search box when the list is long.
pub fn tick_list(ui: &mut egui::Ui, id: &str, columns: &[String], picked: &mut Vec<String>) {
    let search_id = egui::Id::unique(("tick_list_search", id));
    let mut q = ui.data(|d| d.get_temp::<String>(search_id)).unwrap_or_default();
    ui.horizontal(|ui| {
        if columns.len() > LONG_LIST {
            ui.add(egui::TextEdit::singleline(&mut q).desired_width(theme::PICKER_SEARCH_W).hint_text("Search columns"));
        }
        if theme::xs_button(ui, "All").clicked() {
            for c in columns.iter().filter(|c| crate::ui::colpick::hit(&q, c)) {
                if !picked.contains(c) {
                    picked.push(c.clone());
                }
            }
        }
        if theme::xs_button(ui, "None").clicked() {
            picked.retain(|c| !crate::ui::colpick::hit(&q, c));
        }
        ui.label(egui::RichText::new(format!("{} of {} ticked", picked.len(), columns.len())).size(theme::AC_SMALL).color(theme::muted(ui)));
    });
    for c in columns.iter().filter(|c| crate::ui::colpick::hit(&q, c)) {
        let mut on = picked.contains(c);
        if crate::ui::kit::controls::checkbox(ui, &mut on, c.as_str()).changed() {
            if on {
                picked.push(c.clone());
            } else {
                picked.retain(|x| x != c);
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(search_id, q));
}

/// A list of a few named choices over the full width.
pub fn choice_box<T: Clone + PartialEq>(ui: &mut egui::Ui, id: &str, name: &str, value: &mut T, options: &[(T, String)]) -> egui::Response {
    label(ui, name);
    let shown = options.iter().find(|(v, _)| v == value).map(|(_, t)| t.clone()).unwrap_or_default();
    let w = ui.available_width();
    crate::ui::kit::controls::combo::from_id_salt(id)
        .width(w)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (v, t) in options {
                ui.selectable_value(value, v.clone(), t);
            }
        })
        .response
}

/// Two or three choices as one switch, under a label.
pub fn switch<T: Copy + PartialEq>(ui: &mut egui::Ui, name: &str, value: &mut T, options: &[(T, &str)]) {
    label(ui, name);
    crate::ui::kit::buttons::segmented_control(ui, value, options);
}

/// One step at the left of a set-up window: its name, a small line under it, and its mark.
pub fn nav_item(ui: &mut egui::Ui, name: &str, under: &str, state: Option<Tone>, on: bool) -> egui::Response {
    let tk = theme::tokens(ui.visuals().dark_mode);
    ui.spacing_mut().item_spacing.y = theme::AC_LABEL_GAP;
    let font = egui::FontId::new(theme::AC_TEXT, if on { theme::family_semibold() } else { egui::FontFamily::Proportional });
    let colour = if on { tk.accent } else { tk.ink };
    let wide = ui.available_width() - 2.0 * theme::AC_CARD_PAD;
    let title = ui.painter().layout_no_wrap(name.to_string(), font, colour);
    let mut job = egui::text::LayoutJob::single_section(under.to_string(), egui::TextFormat { font_id: egui::FontId::proportional(theme::BP_SLOT_SUB), color: tk.muted, ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: wide, max_rows: 2, break_anywhere: false, overflow_character: Some('\u{2026}') };
    let small = (!under.is_empty()).then(|| ui.fonts_mut(|f| f.layout_job(job)));
    let h = title.size().y + small.as_ref().map_or(0.0, |s| s.size().y) + 2.0 * theme::STRIP_PAD.y;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
    if on || r.hovered() {
        ui.painter().rect_filled(rect, theme::RADIUS_CONTROL, if on { tk.accent_soft } else { theme::hover_fill(ui.visuals().dark_mode) });
    }
    let at = rect.min + egui::vec2(theme::AC_CARD_PAD, theme::STRIP_PAD.y);
    let below = at + egui::vec2(0.0, title.size().y);
    ui.painter().galley(at, title, colour);
    if let Some(s) = small {
        ui.painter().galley(below, s, tk.muted);
    }
    if let Some(t) = state {
        let (icon, colour) = t.mark(tk);
        ui.painter().text(egui::pos2(rect.right() - theme::AC_CARD_PAD, at.y), egui::Align2::RIGHT_TOP, icon, egui::FontId::proportional(theme::AC_TEXT), colour);
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    r
}

/// One cell of a window's table.
#[derive(Clone, Default)]
pub struct Cell {
    text: String,
    mono: bool,
    right: bool,
    muted: bool,
    tone: Option<Tone>,
}

impl Cell {
    pub fn text(t: impl Into<String>) -> Self {
        Cell { text: t.into(), ..Default::default() }
    }
    /// A column's name, a path.
    pub fn mono(t: impl Into<String>) -> Self {
        Cell { text: t.into(), mono: true, ..Default::default() }
    }
    pub fn number(t: impl Into<String>) -> Self {
        Cell { text: t.into(), mono: true, right: true, ..Default::default() }
    }
    pub fn muted(t: impl Into<String>) -> Self {
        Cell { text: t.into(), muted: true, ..Default::default() }
    }
    /// How a check went.
    pub fn toned(t: impl Into<String>, tone: Tone) -> Self {
        Cell { text: t.into(), tone: Some(tone), ..Default::default() }
    }
}

/// What a table drew: every cell's place, and the row that was pressed.
#[derive(Default)]
pub struct GridOut {
    pub cells: Vec<Vec<egui::Rect>>,
    pub clicked: Option<usize>,
}

/// A window's table: the grey heading row, a line under every row, the picked row tinted. Long words wrap in the last column.
pub fn grid(ui: &mut egui::Ui, heads: &[&str], rows: &[Vec<Cell>], picked: Option<usize>) -> GridOut {
    let ink = sheet::ink_of(ui.visuals().dark_mode);
    let tk = theme::tokens(ui.visuals().dark_mode);
    let pad = theme::AC_CELL_PAD;
    let font = |mono: bool, bold: bool| egui::FontId::new(theme::AC_TABLE_TEXT, if bold { theme::family_semibold() } else if mono { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional });
    let mut out = GridOut::default();
    egui::Frame::NONE.stroke(theme::line(ink.border)).corner_radius(theme::AC_CARD_RADIUS).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let room = ui.available_width();
        let text_w = |ui: &egui::Ui, t: &str, f: egui::FontId| ui.painter().layout_no_wrap(t.to_string(), f, tk.ink).size().x;
        let mut widths: Vec<f32> = heads.iter().map(|h| text_w(ui, h, font(false, true))).collect();
        for row in rows {
            for (w, c) in widths.iter_mut().zip(row) {
                *w = w.max(text_w(ui, &c.text, font(c.mono, c.tone.is_some())));
            }
        }
        widths.iter_mut().for_each(|w| *w += 2.0 * pad);
        let total: f32 = widths.iter().sum();
        if total <= room {
            // the room that is left goes to all columns alike
            widths.iter_mut().for_each(|w| *w *= room / total.max(1.0));
        } else {
            // the widest columns give way first
            let cap = narrow_to(&widths, room);
            widths.iter_mut().for_each(|w| *w = w.min(cap));
        }
        for (r, row) in std::iter::once(None).chain(rows.iter().enumerate().map(Some)).enumerate() {
            let cells: Vec<Cell> = match row {
                None => heads.iter().enumerate().map(|(i, h)| Cell { text: h.to_string(), right: rows.first().and_then(|r| r.get(i)).is_some_and(|c| c.right), ..Default::default() }).collect(),
                Some((_, cells)) => cells.clone(),
            };
            let galleys: Vec<_> = cells
                .iter()
                .zip(&widths)
                .map(|(c, w)| {
                    let colour = match c.tone {
                        Some(t) => t.mark(tk).1,
                        None if c.muted || row.is_none() => tk.muted,
                        None => tk.ink,
                    };
                    ui.painter().layout(c.text.clone(), font(c.mono, row.is_none() || c.tone.is_some()), colour, (w - 2.0 * pad).max(1.0))
                })
                .collect();
            let h = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max) + 2.0 * pad;
            let (line, resp) = ui.allocate_exact_size(egui::vec2(room, h), if row.is_some() { egui::Sense::click() } else { egui::Sense::hover() });
            let index = row.map(|(i, _)| i);
            if row.is_none() {
                ui.painter().rect_filled(line, 0.0, theme::hover_fill(ui.visuals().dark_mode));
            } else if index == picked && picked.is_some() {
                ui.painter().rect_filled(line, 0.0, tk.accent_soft);
            } else if resp.hovered() {
                ui.painter().rect_filled(line, 0.0, theme::hover_fill(ui.visuals().dark_mode));
            }
            if resp.clicked() {
                out.clicked = index;
            }
            let mut x = line.left();
            let mut places = Vec::new();
            for ((g, w), c) in galleys.into_iter().zip(&widths).zip(&cells) {
                let place = egui::Rect::from_min_size(egui::pos2(x, line.top()), egui::vec2(*w, h));
                let at = if c.right { place.right() - pad - g.size().x } else { place.left() + pad };
                let colour = tk.ink;
                ui.painter().galley(egui::pos2(at, line.top() + pad), g, colour);
                places.push(place);
                x += w;
            }
            if row.is_some() {
                out.cells.push(places);
            }
            if r < rows.len() {
                ui.painter().hline(line.x_range(), line.bottom(), theme::line(ink.border));
            }
        }
    });
    out
}

/// The width at which the wide columns are cut so that all fit in `room`.
fn narrow_to(widths: &[f32], room: f32) -> f32 {
    let mut sorted = widths.to_vec();
    sorted.sort_by(f32::total_cmp);
    let mut left = room;
    for (i, w) in sorted.iter().enumerate() {
        let share = left / (sorted.len() - i) as f32;
        if *w > share {
            return share;
        }
        left -= w;
    }
    f32::INFINITY
}

/// One line of a list window: the name, a small line under it, and its own buttons at the right (add the last one first). The place of the
/// whole line comes back with what `buttons` gave.
pub fn list_row<R>(ui: &mut egui::Ui, name: &str, under: &str, tone: Option<Tone>, buttons: impl FnOnce(&mut egui::Ui) -> R) -> (egui::Rect, R) {
    let tk = *theme::tokens(ui.visuals().dark_mode);
    let border = sheet::ink_of(ui.visuals().dark_mode).border;
    let out = egui::Frame::NONE.inner_margin(egui::Margin::symmetric(0, theme::LIST_ROW_PAD_Y)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let h = if under.is_empty() { theme::CONTROL_H } else { theme::LIST_ROW_TWO_H };
        from_right(ui, h, |ui| {
            let r = buttons(ui);
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if let Some((icon, colour)) = tone.map(|t| t.mark(&tk)) {
                    ui.label(egui::RichText::new(icon).color(colour));
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = theme::AC_LABEL_GAP / 2.0;
                    ui.add(egui::Label::new(theme::semibold(name).size(theme::TEXT_BASE)).truncate());
                    if !under.is_empty() {
                        ui.add(egui::Label::new(egui::RichText::new(under).size(theme::AC_SMALL).color(if tone == Some(Tone::Stopped) { tk.danger } else { tk.muted })).truncate()).on_hover_text(under);
                    }
                });
            });
            r
        })
    });
    let rect = out.response.rect;
    ui.painter().hline(rect.x_range(), rect.bottom(), theme::line(border));
    (rect, out.inner)
}

/// One file of a list: its name with how the check went beside it, the lines about it under them, and its buttons at the right.
/// `buttons` is given the place of the check's words.
pub fn file_row<R>(ui: &mut egui::Ui, name: &str, about: &str, tone: Tone, state: &str, buttons: impl FnOnce(&mut egui::Ui, egui::Rect) -> R) -> (egui::Rect, R) {
    let tk = *theme::tokens(ui.visuals().dark_mode);
    let border = sheet::ink_of(ui.visuals().dark_mode).border;
    let (icon, colour) = tone.mark(&tk);
    let out = egui::Frame::NONE.inner_margin(egui::Margin::symmetric(0, theme::LIST_ROW_PAD_Y)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let mut said = egui::Rect::NOTHING;
        ui.horizontal(|ui| {
            ui.label(theme::semibold(name).size(theme::TEXT_BASE));
            said = ui.add(egui::Label::new(theme::semibold(format!("{icon}  {state}")).size(theme::AC_SMALL).color(colour)).truncate()).rect;
        });
        let r = ui
            .horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    let r = buttons(ui, said);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(about).size(theme::AC_SMALL).color(tk.muted)).wrap());
                    });
                    r
                })
                .inner
            })
            .inner;
        r
    });
    let rect = out.response.rect;
    ui.painter().hline(rect.x_range(), rect.bottom(), theme::line(border));
    (rect, out.inner)
}

/// Words where a list has nothing yet.
pub fn empty(ui: &mut egui::Ui, text: &str) {
    ui.add_space(theme::SPACE_S);
    ui.add(egui::Label::new(egui::RichText::new(text).color(theme::muted(ui))).wrap());
    ui.add_space(theme::SPACE_S);
}

/// A small button beside a heading. While it is greyed it says why on hover.
pub fn small_button(ui: &mut egui::Ui, text: &str, enabled: bool, why_not: &str) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| theme::xs_button(ui, text)).inner.on_disabled_hover_text(why_not)
}

/// The main button, named after what it does. While it is greyed its reason is said on hover (and in the window).
pub fn main_button(ui: &mut egui::Ui, text: &str, problem: Option<&str>) -> bool {
    let r = ui.add_enabled_ui(problem.is_none(), |ui| theme::primary_button(ui, text)).inner;
    match problem {
        Some(p) => r.on_disabled_hover_text(p).clicked(),
        None => r.clicked(),
    }
}
