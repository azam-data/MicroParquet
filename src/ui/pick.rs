//! The parts the banking windows share (window guide, 25 Dec 2026): columns that are always the open table's own, the checks before the
//! main button, the footer, one card per table; and the rectangles they report to the render tests.

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;

/// What a dialog drew, for the render tests: its controls by name, its notes, its buttons and
/// the banner under the header (if any).
#[derive(Clone, Debug)]
pub struct DialogRects {
    pub controls: Vec<(String, egui::Rect)>,
    pub notes: egui::Rect,
    pub buttons: Vec<(String, egui::Rect)>,
    pub banner: egui::Rect,
}

impl Default for DialogRects {
    fn default() -> Self {
        Self { controls: Vec::new(), notes: egui::Rect::NOTHING, buttons: Vec::new(), banner: egui::Rect::NOTHING }
    }
}

impl DialogRects {
    pub fn control(&self, name: &str) -> Option<egui::Rect> {
        self.controls.iter().find(|(n, _)| n == name).map(|(_, r)| *r)
    }
    pub fn button(&self, name: &str) -> Option<egui::Rect> {
        self.buttons.iter().find(|(n, _)| n == name).map(|(_, r)| *r)
    }
}

/// The columns two open tabs both have.
pub fn common_columns(tabs: &[TabState], a: usize, b: usize) -> Vec<String> {
    let of = |i: usize| tabs.get(i).map(|t| t.available_columns()).unwrap_or_default();
    let other = of(b);
    of(a).into_iter().filter(|c| other.contains(c)).collect()
}

/// The first column whose lower-case name contains one of the words, or the empty text.
pub fn guess_column(columns: &[String], words: &[&str]) -> String {
    columns.iter().find(|c| words.iter().any(|w| c.to_lowercase().contains(w))).cloned().unwrap_or_default()
}

/// A window opens on the open table's own columns: a name left from another table gives way to the first column named like it (`words`,
/// the best first), or to none.
pub fn settle(value: &mut String, columns: &[String], words: &[&str]) {
    if !columns.contains(value) {
        *value = words.iter().find_map(|w| columns.iter().find(|c| c.to_lowercase().contains(w))).cloned().unwrap_or_default();
    }
}

/// `settle` for a column that may be left out.
pub fn settle_optional(value: &mut String, columns: &[String]) {
    if !columns.contains(value) {
        value.clear();
    }
}

/// The first column that is still missing: (what it is, the column chosen).
pub fn need(columns: &[String], chosen: &[(&str, &str)]) -> Result<(), String> {
    match chosen.iter().find(|(_, c)| !columns.iter().any(|x| x == c)) {
        Some((what, "")) => Err(format!("Choose the {what} column.")),
        Some((what, c)) => Err(format!("This table has no column '{c}'. Choose the {what} column.")),
        None => Ok(()),
    }
}

pub fn need_date(text: &str) -> Result<(), String> {
    chrono::NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").map(|_| ()).map_err(|_| "Type the cutoff date as YYYY-MM-DD (for example 2026-10-31).".to_string())
}

/// What was pressed in a footer, and where its buttons are.
#[derive(Default)]
pub struct Pressed {
    pub main: bool,
    pub other: bool,
    pub cancel: bool,
    pub rects: Vec<(String, egui::Rect)>,
}

/// The footer: the note, Cancel, perhaps one more button, and the main button; a greyed button says why on hover.
pub fn footer(d: &mut theme::DialogUi<'_>, note: &str, main: &str, problem: Option<&str>, other: Option<(&str, Option<&str>)>) -> Pressed {
    let mut out = Pressed::default();
    d.footer_note(note, |ui| {
        let mut add = |ui: &mut egui::Ui, text: &str, problem: Option<&str>, primary: bool| {
            let r = ui.add_enabled_ui(problem.is_none(), |ui| if primary { theme::primary_button(ui, text) } else { ui.button(text) }).inner;
            out.rects.push((text.to_string(), r.rect));
            match problem {
                Some(p) => r.on_disabled_hover_text(p).clicked(),
                None => r.clicked(),
            }
        };
        let m = add(ui, main, problem, true);
        let o = other.is_some_and(|(text, why)| add(ui, text, why, false));
        let c = add(ui, kit::words::CANCEL, None, false);
        (out.main, out.other, out.cancel) = (m, o, c);
    });
    out
}

/// Two or three choices as one switch under a label; gives back where each one is.
pub fn choices<T: Copy + PartialEq>(ui: &mut egui::Ui, name: &str, value: &mut T, options: &[(T, &str)]) -> Vec<egui::Rect> {
    kit::label(ui, name);
    crate::ui::kit::buttons::segments(ui, value, options)
}

/// A list of files over the full width, with "(none)" for no file.
pub fn file_box(ui: &mut egui::Ui, id: &str, name: &str, value: &mut String, files: &[String]) -> egui::Response {
    let mut options = vec![(String::new(), kit::words::NONE.to_string())];
    options.extend(files.iter().map(|f| (f.clone(), f.clone())));
    kit::choice_box(ui, id, name, value, &options)
}

/// Grey paragraphs that say how the figures are made. Gives back their place.
pub fn notes(ui: &mut egui::Ui, texts: &[&str]) -> egui::Rect {
    ui.scope(|ui| texts.iter().filter(|t| !t.is_empty()).for_each(|t| kit::note(ui, *t))).response.rect
}

/// The amber line above the settings while a file of sample figures is in use. Gives back its place.
pub fn sample_strip(ui: &mut egui::Ui, text: &str) -> egui::Rect {
    let r = ui.scope(|ui| kit::strip(ui, kit::Tone::Look, text)).response.rect;
    kit::gap(ui);
    r
}

/// The card of one table of a window that reads several: its number, Remove, and its boxes.
pub fn table_card(ui: &mut egui::Ui, n: usize, add: impl FnOnce(&mut egui::Ui)) -> (egui::Rect, egui::Response) {
    let tk = *theme::tokens(ui.visuals().dark_mode);
    let out = egui::Frame::NONE.stroke(theme::line(tk.border)).corner_radius(theme::AC_CARD_RADIUS).inner_margin(theme::AC_CARD_PAD).show(ui, |ui| {
        let remove = ui
            .horizontal(|ui| {
                ui.label(theme::semibold(format!("Table {n}")).size(theme::AC_TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| theme::xs_button(ui, "Remove")).inner
            })
            .inner;
        add(ui);
        remove
    });
    (out.response.rect, out.inner)
}
