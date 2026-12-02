//! DS4.6: Dialog frame (S 420 / M 640 / L 960 with scrim, Esc-close, Enter-confirm),
//! notices/toasts, empty state, progress bar, and skeleton block.

use crate::ui::kit::chips::{status_badge, BadgeTone};
use crate::ui::motion;
use crate::ui::theme;
use eframe::egui;
use micro_parquet::design::{active_palette, radius, spacing, stroke, type_scale};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogSize {
    Small,
    Medium,
    Large,
}

impl DialogSize {
    pub fn width(self) -> f32 {
        match self {
            DialogSize::Small => 420.0,
            DialogSize::Medium => 640.0,
            DialogSize::Large => 960.0,
        }
    }
}

pub struct DialogOutcome {
    pub closed_by_esc: bool,
    pub confirmed_by_enter: bool,
}

/// Canonical DS4.6 modal dialog with translucent scrim, clamped width (S 420 / M 640 / L 960),
/// and Esc/Enter keyboard handling.
pub fn show_dialog(
    ctx: &egui::Context,
    id: egui::Id,
    title: &str,
    size: DialogSize,
    add_body: impl FnOnce(&mut egui::Ui),
    add_footer: impl FnOnce(&mut egui::Ui),
) -> DialogOutcome {
    let dark = ctx.style().visuals.dark_mode;
    let pal = active_palette(dark);
    let screen = ctx.screen_rect();
    let max_w = (screen.width() - 32.0).max(320.0);
    let w = size.width().min(max_w);
    let max_h = (screen.height() - 48.0).max(240.0);

    // Translucent scrim behind dialog.
    egui::Area::new(id.with("scrim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(if dark { 140 } else { 70 }));
        });

    let closed_by_esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let confirmed_by_enter = ctx.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.ctrl);

    egui::Window::new(title)
        .id(id)
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(w).max_width(w)
        .max_height(max_h)
        .frame(
            egui::Frame::none()
                .fill(theme::rgb(pal.surfaces.surface_raised))
                .stroke(egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_strong)))
                .rounding(egui::Rounding::same(radius::TILE))
                .shadow(egui::epaint::Shadow {
                    offset: egui::vec2(0.0, 8.0),
                    blur: 24.0,
                    spread: 0.0,
                    color: egui::Color32::from_black_alpha(if dark { 130 } else { 36 }),
                })
                .inner_margin(egui::Margin::same(spacing::LG)),
        )
        .show(ctx, |ui| {
            ui.label(
                theme::semibold(title)
                    .size(type_scale::TITLE)
                    .color(theme::rgb(pal.text.primary)),
            );
            ui.add_space(spacing::SM);
            egui::ScrollArea::vertical()
                .max_height((max_h - 120.0).max(120.0))
                .show(ui, |ui| {
                    add_body(ui);
                });
            ui.add_space(spacing::MD);
            ui.separator();
            ui.add_space(spacing::SM);
            ui.horizontal(|ui| {
                add_footer(ui);
            });
        });

    DialogOutcome {
        closed_by_esc,
        confirmed_by_enter,
    }
}

/// Inline notice or toast banner pairing status badge + message text.
pub fn notice_banner(ui: &mut egui::Ui, tone: BadgeTone, title: &str, message: &str) {
    let pal = active_palette(ui.visuals().dark_mode);
    let (bg, border) = match tone {
        BadgeTone::Good => (theme::rgb(pal.status.good.soft), theme::rgb(pal.status.good.fg)),
        BadgeTone::Warn => (theme::rgb(pal.status.warn.soft), theme::rgb(pal.status.warn.fg)),
        BadgeTone::Bad => (theme::rgb(pal.status.bad.soft), theme::rgb(pal.status.bad.fg)),
        BadgeTone::Info => (theme::rgb(pal.status.info.soft), theme::rgb(pal.status.info.fg)),
        BadgeTone::Brand => (theme::rgb(pal.brand.soft), theme::rgb(pal.brand.brand)),
        BadgeTone::Neutral => (theme::rgb(pal.surfaces.surface_sunken), theme::rgb(pal.lines.border_subtle)),
    };
    egui::Frame::none()
        .fill(bg)
        .stroke(egui::Stroke::new(stroke::HAIRLINE, border.linear_multiply(0.45)))
        .rounding(egui::Rounding::same(radius::CONTROL))
        .inner_margin(egui::Margin::symmetric(spacing::MD, spacing::SM))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = spacing::SM;
                status_badge(ui, title, tone);
                ui.label(
                    egui::RichText::new(message)
                        .size(type_scale::BODY)
                        .color(theme::rgb(pal.text.primary)),
                );
            });
        });
}

/// Centered empty-state callout with heading, explanation, and optional primary action slot.
pub fn empty_state(
    ui: &mut egui::Ui,
    heading: &str,
    body: &str,
    action: impl FnOnce(&mut egui::Ui),
) {
    let pal = active_palette(ui.visuals().dark_mode);
    ui.vertical_centered(|ui| {
        ui.add_space(spacing::MD);
        ui.label(
            theme::semibold(heading)
                .size(type_scale::HEADING)
                .color(theme::rgb(pal.text.primary)),
        );
        ui.add_space(spacing::XS);
        ui.label(
            egui::RichText::new(body)
                .size(type_scale::BODY)
                .color(theme::rgb(pal.text.secondary)),
        );
        ui.add_space(spacing::MD);
        action(ui);
        ui.add_space(spacing::MD);
    });
}

/// Linear progress bar using the active brand colour.
pub fn progress_bar(ui: &mut egui::Ui, fraction: f32, label: Option<&str>) {
    let pal = active_palette(ui.visuals().dark_mode);
    let mut bar = egui::ProgressBar::new(fraction.clamp(0.0, 1.0))
        .fill(theme::rgb(pal.brand.brand))
        .rounding(egui::Rounding::same(radius::PILL));
    if let Some(text) = label {
        bar = bar.text(text);
    }
    ui.add(bar);
}

/// Re-export of the DS3.4 skeleton tile placeholder for loading states.
pub fn skeleton(ui: &mut egui::Ui, reduce_motion: bool) {
    motion::draw_skeleton_tile(ui, reduce_motion);
}
