//! v6: what the tab bars of the Pivots and Visuals pages share. A tab is renamed in place (double-click, or right-click ▸ Rename),
//! and its right-click menu has Rename and Delete, and on a pivot what a table's menu has too (nickname, duplicate, its run). The new name goes through `rename_tab`, the one change path (undo and the step
//! log); dashboard cards and report blocks keep finding the tab, because they name it by its project key, not by its title.

use crate::ui::prelude::*;
use crate::ui::tabs::TabPick;

/// The wording of the tab menu, in one place.
pub mod words {
    pub const RENAME: &str = "Rename";
    pub const DELETE: &str = "Delete";
    pub const TIP: &str = "Double-click to rename \u{b7} right-click for more";
}

/// What a tab's right-click menu asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TabMenuPick {
    Rename,
    Delete,
    /// One of the page's own entries.
    More(TabPick),
}

/// The right-click menu of a page tab, with the page's own entries (text, tip, what it does) between Rename and Delete; none in
/// Viewer mode (`can_edit` false).
pub(crate) fn tab_menu(resp: &egui::Response, can_edit: bool, more: &[(&str, &str, TabPick)]) -> Option<TabMenuPick> {
    let mut pick = None;
    if !can_edit {
        return None;
    }
    crate::ui::kit::overlays::context_menu_keep_open(&resp, |ui| {
        if ui.button(words::RENAME).clicked() {
            pick = Some(TabMenuPick::Rename);
            ui.close();
        }
        for (text, tip, what) in more {
            if ui.button(*text).on_hover_text(*tip).clicked() {
                pick = Some(TabMenuPick::More(*what));
                ui.close();
            }
        }
        if ui.button(words::DELETE).clicked() {
            pick = Some(TabMenuPick::Delete);
            ui.close();
        }
    });
    pick
}

impl MicroParquetApp {
    /// True while the tab `id` is being renamed.
    pub(crate) fn renaming_tab(&self, id: u64) -> bool {
        self.tab_rename.as_ref().is_some_and(|r| r.tab_id == id)
    }

    /// Starts renaming the tab `id` in place.
    pub(crate) fn start_tab_rename(&mut self, id: u64) {
        if let Some(idx) = self.tab_position(id) {
            self.apply_tab_pick(TabPick::Rename(idx));
        }
    }

    /// The rename box of a tab, in `rect`, while it is being renamed: Enter or a click elsewhere keeps the new name, Esc keeps the
    /// old one. Returns true once the box has closed.
    pub(crate) fn tab_rename_box(&mut self, ui: &mut egui::Ui, rect: egui::Rect, id: u64, font: egui::FontId, ink: egui::Color32) -> bool {
        let Some(mut buf) = self.tab_rename.as_ref().filter(|r| r.tab_id == id).map(|r| r.text.clone()) else { return false };
        let edit = ui.put(rect, egui::TextEdit::singleline(&mut buf).font(font).text_color(ink).frame(egui::Frame::NONE).margin(egui::epaint::MarginF32::ZERO));
        if let Some(r) = self.tab_rename.as_mut() {
            r.text = buf.clone();
            if !r.focused {
                edit.request_focus();
                r.focused = true;
            }
        }
        let done = if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            Some(None)
        } else if edit.lost_focus() {
            Some(Some(buf))
        } else {
            None
        };
        match done {
            Some(text) => {
                self.tab_rename = None;
                if let Some(t) = text {
                    self.rename_tab(id, &t);
                }
                true
            }
            None => false,
        }
    }
}
