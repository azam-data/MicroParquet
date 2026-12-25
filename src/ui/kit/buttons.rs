//! DS4.1: Buttons (primary / secondary / ghost / danger), icon button,
//! segmented control, checkbox, radio, and toggle switch.

use crate::ui::kit::{apply_disabled_reason, paint_focus_ring};
use crate::ui::theme;
use eframe::egui;
use micro_parquet::design::{active_palette, radius, spacing, stroke, type_scale};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ButtonOpts<'a> {
    pub disabled_reason: Option<&'a str>,
    pub loading: bool,
    pub selected: bool,
    pub min_width: f32,
}

/// Renders a kit button with consistent hover, pressed, focus ring, disabled-reason tooltip, and loading state.
pub fn button(ui: &mut egui::Ui, label: &str, variant: ButtonVariant, opts: ButtonOpts<'_>) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let enabled = opts.disabled_reason.is_none() && !opts.loading;

    let (fill, text_col, border_col) = match variant {
        ButtonVariant::Primary => (
            theme::rgb(pal.brand.brand),
            theme::rgb(pal.text.on_brand),
            theme::rgb(pal.brand.brand),
        ),
        ButtonVariant::Secondary => (
            if opts.selected {
                theme::rgb(pal.brand.soft)
            } else {
                theme::rgb(pal.surfaces.surface)
            },
            if opts.selected {
                theme::rgb(pal.brand.brand)
            } else {
                theme::rgb(pal.text.primary)
            },
            if opts.selected {
                theme::rgb(pal.brand.brand)
            } else {
                theme::rgb(pal.lines.border_subtle)
            },
        ),
        ButtonVariant::Ghost => (
            if opts.selected {
                theme::rgb(pal.brand.soft)
            } else {
                egui::Color32::TRANSPARENT
            },
            if opts.selected {
                theme::rgb(pal.brand.brand)
            } else {
                theme::rgb(pal.text.primary)
            },
            egui::Color32::TRANSPARENT,
        ),
        ButtonVariant::Danger => (
            theme::rgb(pal.status.bad.fg),
            theme::rgb(pal.text.on_brand),
            theme::rgb(pal.status.bad.fg),
        ),
    };

    let shown = if opts.loading {
        format!("{label}\u{2026}")
    } else {
        label.to_string()
    };

    let rich = if matches!(variant, ButtonVariant::Primary | ButtonVariant::Danger) {
        theme::semibold(shown).size(type_scale::BODY).color(text_col)
    } else {
        egui::RichText::new(shown).size(type_scale::BODY).color(text_col)
    };

    let btn = egui::Button::new(rich)
        .fill(fill)
        .stroke(egui::Stroke::new(stroke::HAIRLINE, border_col))
        .corner_radius(egui::epaint::CornerRadiusF32::same(radius::CONTROL))
        .min_size(egui::vec2(opts.min_width, 28.0));

    let resp = ui.add_enabled(enabled, btn);
    paint_focus_ring(ui, &resp, radius::CONTROL);
    let reason = if opts.loading {
        Some("Working\u{2026}")
    } else {
        opts.disabled_reason
    };
    apply_disabled_reason(resp, reason)
}

/// Square icon-only button with required accessible tooltip.
pub fn icon_button(
    ui: &mut egui::Ui,
    glyph: &str,
    tooltip: &str,
    selected: bool,
    disabled_reason: Option<&str>,
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let enabled = disabled_reason.is_none();
    let fill = if selected {
        theme::rgb(pal.brand.soft)
    } else {
        egui::Color32::TRANSPARENT
    };
    let fg = if selected {
        theme::rgb(pal.brand.brand)
    } else {
        theme::rgb(pal.text.secondary)
    };
    let btn = egui::Button::new(egui::RichText::new(glyph).size(15.0).color(fg))
        .fill(fill)
        .stroke(if selected {
            egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.brand.brand))
        } else {
            egui::Stroke::NONE
        })
        .corner_radius(egui::epaint::CornerRadiusF32::same(radius::CONTROL))
        .min_size(egui::vec2(28.0, 28.0));
    let resp = ui.add_enabled(enabled, btn).on_hover_text(tooltip);
    paint_focus_ring(ui, &resp, radius::CONTROL);
    apply_disabled_reason(resp, disabled_reason)
}

/// Segmented control (mutually exclusive choices in one sunken pill container).
pub fn segmented_control<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let before = *current;
    segments(ui, current, options);
    *current != before
}

/// `segmented_control`, telling where each choice was drawn.
pub fn segments<T: Copy + PartialEq>(ui: &mut egui::Ui, current: &mut T, options: &[(T, &str)]) -> Vec<egui::Rect> {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let mut rects = Vec::new();
    egui::Frame::NONE
        .fill(theme::rgb(pal.surfaces.surface_sunken))
        .stroke(egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_subtle)))
        .corner_radius(egui::epaint::CornerRadiusF32::same(radius::CONTROL))
        .inner_margin(egui::epaint::MarginF32::same(2.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (val, label) in options {
                    let active = *current == *val;
                    let fill = if active {
                        theme::rgb(pal.surfaces.surface)
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    let fg = if active {
                        theme::rgb(pal.text.primary)
                    } else {
                        theme::rgb(pal.text.secondary)
                    };
                    let text = if active {
                        theme::semibold(*label).size(type_scale::CAPTION).color(fg)
                    } else {
                        egui::RichText::new(*label).size(type_scale::CAPTION).color(fg)
                    };
                    let r = ui.add(
                        egui::Button::new(text)
                            .fill(fill)
                            .stroke(if active {
                                egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_subtle))
                            } else {
                                egui::Stroke::NONE
                            })
                            .corner_radius(egui::epaint::CornerRadiusF32::same(radius::CHIP)),
                    );
                    rects.push(r.rect);
                    paint_focus_ring(ui, &r, radius::CHIP);
                    if r.clicked() && !active {
                        *current = *val;
                    }
                }
            });
        });
    rects
}

/// Kit checkbox with focus ring and optional disabled explanation.
pub fn checkbox(ui: &mut egui::Ui, checked: &mut bool, label: &str, disabled_reason: Option<&str>) -> egui::Response {
    let enabled = disabled_reason.is_none();
    let resp = ui.add_enabled_ui(enabled, |ui| super::controls::checkbox(ui, checked, label)).inner;
    paint_focus_ring(ui, &resp, radius::CHIP);
    apply_disabled_reason(resp, disabled_reason)
}

/// Kit radio button with focus ring and optional disabled explanation.
pub fn radio(ui: &mut egui::Ui, selected: bool, label: &str, disabled_reason: Option<&str>) -> egui::Response {
    let enabled = disabled_reason.is_none();
    let resp = ui.add_enabled_ui(enabled, |ui| super::controls::radio(ui, selected, label)).inner;
    paint_focus_ring(ui, &resp, radius::CHIP);
    apply_disabled_reason(resp, disabled_reason)
}

/// Kit toggle switch (compact pill track + sliding thumb) with focus ring and disabled explanation.
pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool, label: &str, disabled_reason: Option<&str>) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let enabled = disabled_reason.is_none();

    let resp = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = spacing::SM;
            let track_size = egui::vec2(32.0, 18.0);
            let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
            let (rect, mut r) = ui.allocate_exact_size(track_size, sense);
            if r.clicked() && enabled {
                *on = !*on;
                r.mark_changed();
            }
            let track_fill = if *on {
                theme::rgb(pal.brand.brand)
            } else {
                theme::rgb(pal.lines.border_strong)
            };
            let track_fill = if enabled { track_fill } else { track_fill.linear_multiply(0.5) };
            ui.painter().rect_filled(rect, egui::epaint::CornerRadiusF32::same(radius::PILL), track_fill);
            let thumb_r = 7.0;
            let cx = if *on { rect.right() - thumb_r - 2.0 } else { rect.left() + thumb_r + 2.0 };
            ui.painter().circle_filled(
                egui::pos2(cx, rect.center().y),
                thumb_r,
                theme::rgb(pal.surfaces.surface),
            );
            paint_focus_ring(ui, &r, radius::PILL);
            let lbl_col = if enabled {
                theme::rgb(pal.text.primary)
            } else {
                theme::rgb(pal.text.tertiary)
            };
            ui.label(egui::RichText::new(label).size(type_scale::BODY).color(lbl_col));
            r
        })
        .inner;

    apply_disabled_reason(resp, disabled_reason)
}
