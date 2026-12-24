//! The parts of the prototype's small windows (`simpleDialog`: `p-4 space-y-3 text-[12px]`): a label over a full-width box, a
//! folder box with its Browse button, and a full-width list.

use crate::ui::kit::controls::combo;
use crate::ui::theme;
use eframe::egui;
use std::path::PathBuf;

pub const BROWSE: &str = "Browse\u{2026}";

/// Esc closes a window, like its Cancel button; not while a box has the keyboard or a list is open (Esc leaves those first).
pub fn esc_closes(ctx: &egui::Context) -> bool {
    !ctx.egui_wants_keyboard_input() && !egui::Popup::is_any_open(ctx) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

/// A block of a small window: its lines close together, then `space-y-3` before the next block.
pub fn block<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let r = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing.y = theme::SMALL_LABEL_GAP;
            add(ui)
        })
        .inner;
    ui.add_space((theme::SMALL_BLOCK_GAP - ui.spacing().item_spacing.y).max(0.0));
    r
}

/// A label over a folder box (typed or pasted, `mono`), with Browse at its right. Empty text means no folder.
pub fn folder_field(ui: &mut egui::Ui, label: &str, folder: &mut Option<PathBuf>) -> bool {
    let mut browse = false;
    block(ui, |ui| {
        ui.label(label);
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), theme::CONTROL_H), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            browse = ui.button(BROWSE).clicked();
            let mut text = folder.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
            let r = ui.add(egui::TextEdit::singleline(&mut text).id_salt(label).font(egui::TextStyle::Monospace).margin(theme::SMALL_BOX_PAD).desired_width(ui.available_width()));
            if r.changed() {
                *folder = Some(text.trim()).filter(|t| !t.is_empty()).map(PathBuf::from);
            }
        });
    });
    browse
}

/// A label over a full-width list. Returns whether the choice changed.
pub fn select<T: Copy + PartialEq>(ui: &mut egui::Ui, label: &str, value: &mut T, options: &[(T, &str)]) -> bool {
    let before = *value;
    block(ui, |ui| {
        ui.label(label);
        let shown = options.iter().find(|(v, _)| *v == *value).map_or("", |(_, t)| *t);
        combo::from_id_salt(label).width(ui.available_width()).selected_text(shown).show_ui(ui, |ui| {
            for (v, text) in options {
                ui.selectable_value(value, *v, *text);
            }
        });
    });
    *value != before
}
