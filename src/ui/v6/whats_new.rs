//! "What's new in this version": the prototype's `openWhatsNew`, a drawer down the right side of the window (`#drawer-panel`).

use super::shell_colours;
use super::words::home as w;
use crate::ui::theme;
use eframe::egui;

/// Draws the drawer while `open`. Its \u{2715}, Esc or a click beside it closes it.
pub fn render_whats_new(ctx: &egui::Context, open: &mut bool) {
    if !*open {
        return;
    }
    let c = shell_colours(ctx.global_style().visuals.dark_mode);
    let mut keep = !ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    theme::drawer(ctx, w::WHATS_NEW_TITLE, &mut keep, |ui| {
        ui.spacing_mut().item_spacing.y = theme::NEW_BULLET_GAP;
        ui.label(theme::semibold(w::WHATS_NEW_HEAD).size(theme::TEXT_CONTROL).color(c.text));
        ui.add_space(theme::NEW_HEAD_GAP - theme::NEW_BULLET_GAP);
        for (title, line) in w::ADDED.iter().copied() {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // the list's bullet hangs in its `pl-4`
                let (dot, _) = ui.allocate_exact_size(egui::vec2(theme::NEW_BULLET_X, theme::TEXT_CONTROL * theme::GAL_LINE), egui::Sense::hover());
                ui.painter().text(dot.center(), egui::Align2::CENTER_CENTER, "\u{2022}", egui::FontId::proportional(theme::TEXT_CONTROL), c.text2);
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(theme::semibold(title).size(theme::TEXT_CONTROL).color(c.text)).wrap());
                    ui.add(egui::Label::new(egui::RichText::new(line).size(theme::TEXT_CONTROL).color(c.text2)).wrap());
                });
            });
        }
    });
    *open = keep;
}
