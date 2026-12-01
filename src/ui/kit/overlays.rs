//! DS4.5: Overlays — elevation-2 popover frame, menu item, rich tooltip,
//! and command palette row with keyboard shortcut badge.

use crate::ui::kit::{apply_disabled_reason, paint_focus_ring};
use crate::ui::theme;
use eframe::egui;
use micro_parquet::design::{active_palette, radius, spacing, stroke, type_scale};

/// Elevation-2 popover/menu container frame.
pub fn popover_frame(dark: bool) -> egui::Frame {
    let pal = active_palette(dark);
    egui::Frame::none()
        .fill(theme::rgb(pal.surfaces.surface_raised))
        .stroke(egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_strong)))
        .rounding(egui::Rounding::same(radius::TILE))
        .shadow(egui::epaint::Shadow {
            offset: egui::vec2(0.0, 4.0),
            blur: 14.0,
            spread: 0.0,
            color: egui::Color32::from_black_alpha(if dark { 110 } else { 28 }),
        })
        .inner_margin(egui::Margin::same(spacing::SM))
}

/// Menu or command-palette row with optional keyboard shortcut hint and disabled reason.
pub fn menu_row(
    ui: &mut egui::Ui,
    label: &str,
    shortcut: Option<&str>,
    selected: bool,
    disabled_reason: Option<&str>,
) -> egui::Response {
    let pal = active_palette(ui.visuals().dark_mode);
    let enabled = disabled_reason.is_none();
    let fill = if selected {
        theme::rgb(pal.brand.soft)
    } else {
        egui::Color32::TRANSPARENT
    };
    let fg = if !enabled {
        theme::rgb(pal.text.tertiary)
    } else if selected {
        theme::rgb(pal.brand.brand)
    } else {
        theme::rgb(pal.text.primary)
    };

    let resp = egui::Frame::none()
        .fill(fill)
        .rounding(egui::Rounding::same(radius::CONTROL))
        .inner_margin(egui::Margin::symmetric(spacing::SM, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let r = ui.add_enabled(
                    enabled,
                    egui::Label::new(egui::RichText::new(label).size(type_scale::BODY).color(fg))
                        .sense(egui::Sense::click()),
                );
                if let Some(sc) = shortcut {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(sc)
                                .size(type_scale::CAPTION)
                                .color(theme::rgb(pal.text.tertiary)),
                        );
                    });
                }
                r
            })
            .inner
        })
        .inner;
    paint_focus_ring(ui, &resp, radius::CONTROL);
    apply_disabled_reason(resp, disabled_reason)
}

/// Rich tooltip content block (title + body lines) inside a tooltip or popover.
pub fn rich_tooltip_body(ui: &mut egui::Ui, title: &str, detail: &str) {
    let pal = active_palette(ui.visuals().dark_mode);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(
            theme::semibold(title)
                .size(type_scale::CAPTION)
                .color(theme::rgb(pal.text.primary)),
        );
        ui.label(
            egui::RichText::new(detail)
                .size(type_scale::CAPTION)
                .color(theme::rgb(pal.text.secondary)),
        );
    });
}
