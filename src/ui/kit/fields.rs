//! DS4.2: Input fields — text, number (with unit suffix like Cr, %, bps),
//! combo box, search input (with clear button), and date field, all with
//! consistent focus ring and inline error messaging.

use crate::ui::kit::paint_focus_ring;
use crate::ui::theme;
use eframe::egui;
use micro_parquet::design::{active_palette, radius, spacing, stroke, type_scale};

#[derive(Clone, Copy, Debug, Default)]
pub struct FieldOpts<'a> {
    pub placeholder: &'a str,
    pub unit_suffix: Option<&'a str>,
    pub error: Option<&'a str>,
    pub width: Option<f32>,
    pub disabled_reason: Option<&'a str>,
}

fn draw_field_error(ui: &mut egui::Ui, error: Option<&str>) {
    if let Some(err) = error {
        let pal = active_palette(ui.visuals().dark_mode);
        ui.label(
            egui::RichText::new(err)
                .size(type_scale::CAPTION)
                .color(theme::rgb(pal.status.bad.fg)),
        );
    }
}

/// Single-line text input with optional label, placeholder, unit suffix, and inline error.
pub fn text_field(ui: &mut egui::Ui, label: &str, value: &mut String, opts: FieldOpts<'_>) -> egui::Response {
    let pal = active_palette(ui.visuals().dark_mode);
    let enabled = opts.disabled_reason.is_none();
    let resp = ui
        .vertical(|ui| {
            ui.spacing_mut().item_spacing.y = spacing::XS;
            if !label.is_empty() {
                ui.label(
                    egui::RichText::new(label)
                        .size(type_scale::CAPTION)
                        .color(theme::rgb(pal.text.secondary)),
                );
            }
            let r = ui
                .horizontal(|ui| {
                    let mut edit = egui::TextEdit::singleline(value).hint_text(opts.placeholder);
                    if let Some(w) = opts.width {
                        edit = edit.desired_width(w);
                    }
                    let r = ui.add_enabled(enabled, edit);
                    if opts.error.is_some() {
                        ui.painter().rect_stroke(
                            r.rect,
                            egui::epaint::CornerRadiusF32::same(radius::CONTROL),
                            egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.status.bad.fg)), egui::StrokeKind::Middle,
                        );
                    }
                    paint_focus_ring(ui, &r, radius::CONTROL);
                    if let Some(unit) = opts.unit_suffix {
                        ui.label(
                            egui::RichText::new(unit)
                                .size(type_scale::CAPTION)
                                .color(theme::rgb(pal.text.tertiary)),
                        );
                    }
                    r
                })
                .inner;
            draw_field_error(ui, opts.error);
            r
        })
        .inner;
    if let Some(why) = opts.disabled_reason {
        resp.on_disabled_hover_text(why)
    } else {
        resp
    }
}

/// Numeric input field with unit suffix (e.g. `Cr`, `%`, `bps`) and inline parse/range error.
pub fn number_field(ui: &mut egui::Ui, label: &str, text: &mut String, unit_suffix: &str, error: Option<&str>) -> egui::Response {
    text_field(
        ui,
        label,
        text,
        FieldOpts {
            placeholder: "0",
            unit_suffix: Some(unit_suffix),
            error,
            width: Some(110.0),
            disabled_reason: None,
        },
    )
}

/// Search field with leading search glyph and trailing clear button when non-empty.
pub fn search_field(ui: &mut egui::Ui, query: &mut String, placeholder: &str, width: f32) -> egui::Response {
    let pal = active_palette(ui.visuals().dark_mode);
    egui::Frame::NONE
        .fill(theme::rgb(pal.surfaces.surface))
        .stroke(egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_subtle)))
        .corner_radius(egui::epaint::CornerRadiusF32::same(radius::CONTROL))
        .inner_margin(egui::epaint::MarginF32::symmetric(spacing::SM, 4.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = spacing::XS;
                ui.label(
                    egui::RichText::new(theme::ph::MAGNIFYING_GLASS)
                        .size(type_scale::BODY)
                        .color(theme::rgb(pal.text.tertiary)),
                );
                let inner_w = (width - 48.0).max(60.0);
                let r = ui.add(
                    egui::TextEdit::singleline(query)
                        .frame(egui::Frame::NONE)
                        .hint_text(placeholder)
                        .desired_width(inner_w),
                );
                paint_focus_ring(ui, &r, radius::CONTROL);
                if !query.is_empty()
                    && ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("\u{00d7}")
                                    .size(type_scale::BODY)
                                    .color(theme::rgb(pal.text.secondary)),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Clear search")
                        .clicked()
                {
                    query.clear();
                }
                r
            })
            .inner
        })
        .inner
}

/// Date input field (ISO `YYYY-MM-DD` hint) with inline validation error display.
pub fn date_field(ui: &mut egui::Ui, label: &str, iso_date: &mut String, error: Option<&str>) -> egui::Response {
    text_field(
        ui,
        label,
        iso_date,
        FieldOpts {
            placeholder: "YYYY-MM-DD",
            unit_suffix: None,
            error,
            width: Some(120.0),
            disabled_reason: None,
        },
    )
}

/// Combo selector with label and consistent width.
pub fn combo_field<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    selected: &mut T,
    options: &[(T, &str)],
    width: f32,
) -> bool {
    let pal = active_palette(ui.visuals().dark_mode);
    let mut changed = false;
    let cur_label = options
        .iter()
        .find(|(v, _)| *v == *selected)
        .map(|(_, l)| *l)
        .unwrap_or("");
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = spacing::XS;
        if !label.is_empty() {
            ui.label(
                egui::RichText::new(label)
                    .size(type_scale::CAPTION)
                    .color(theme::rgb(pal.text.secondary)),
            );
        }
        crate::ui::kit::controls::combo::from_id_salt(id_salt)
            .width(width)
            .selected_text(cur_label)
            .show_ui(ui, |ui| {
                for (val, text) in options {
                    if ui.selectable_value(selected, *val, *text).changed() {
                        changed = true;
                    }
                }
            });
    });
    changed
}
