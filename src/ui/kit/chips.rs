//! DS4.3: Chips, filter pills, status badges, and delta pills.
//!
//! Status and delta badges always pair colour with an icon or directional arrow + words
//! so meaning is never conveyed by colour alone.

use crate::ui::kit::paint_focus_ring;
use crate::ui::theme;
use eframe::egui;
use micro_parquet::design::{active_palette, radius, spacing, stroke, type_scale};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Brand,
    Good,
    Warn,
    Bad,
    Info,
}

fn tone_colours(dark: bool, tone: BadgeTone) -> (egui::Color32, egui::Color32, &'static str) {
    let pal = active_palette(dark);
    match tone {
        BadgeTone::Neutral => (theme::rgb(pal.text.secondary), theme::rgb(pal.surfaces.surface_sunken), ""),
        BadgeTone::Brand => (theme::rgb(pal.brand.brand), theme::rgb(pal.brand.soft), ""),
        BadgeTone::Good => (theme::rgb(pal.status.good.fg), theme::rgb(pal.status.good.soft), "\u{2713} "),
        BadgeTone::Warn => (theme::rgb(pal.status.warn.fg), theme::rgb(pal.status.warn.soft), "! "),
        BadgeTone::Bad => (theme::rgb(pal.status.bad.fg), theme::rgb(pal.status.bad.soft), "\u{00d7} "),
        BadgeTone::Info => (theme::rgb(pal.status.info.fg), theme::rgb(pal.status.info.soft), "i "),
    }
}

/// Non-interactive status badge pairing soft fill, crisp foreground, and status icon prefix.
pub fn status_badge(ui: &mut egui::Ui, label: &str, tone: BadgeTone) -> egui::Response {
    let (fg, bg, prefix) = tone_colours(ui.visuals().dark_mode, tone);
    egui::Frame::none()
        .fill(bg)
        .rounding(egui::Rounding::same(radius::CHIP))
        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(format!("{prefix}{label}"))
                    .size(type_scale::CAPTION)
                    .color(fg),
            )
        })
        .response
}

/// Delta pill (arrow + value/words, never colour alone) for KPIs and variance headers.
pub fn delta_pill(ui: &mut egui::Ui, arrow: &str, text: &str, tone: BadgeTone) -> egui::Response {
    let (fg, bg, _) = tone_colours(ui.visuals().dark_mode, tone);
    let shown = if arrow.is_empty() {
        text.to_string()
    } else {
        format!("{arrow} {text}")
    };
    egui::Frame::none()
        .fill(bg)
        .rounding(egui::Rounding::same(radius::CHIP))
        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(shown).size(type_scale::CAPTION).color(fg))
        })
        .response
}

/// Selectable chip (for quick toggles, tags, or column picks).
pub fn chip(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let pal = active_palette(ui.visuals().dark_mode);
    let (fill, fg, border) = if selected {
        (
            theme::rgb(pal.brand.soft),
            theme::rgb(pal.brand.brand),
            theme::rgb(pal.brand.brand),
        )
    } else {
        (
            theme::rgb(pal.surfaces.surface),
            theme::rgb(pal.text.primary),
            theme::rgb(pal.lines.border_subtle),
        )
    };
    let resp = ui.add(
        egui::Button::new(egui::RichText::new(label).size(type_scale::CAPTION).color(fg))
            .fill(fill)
            .stroke(egui::Stroke::new(stroke::HAIRLINE, border))
            .rounding(egui::Rounding::same(radius::PILL)),
    );
    paint_focus_ring(ui, &resp, radius::PILL);
    resp
}

/// Filter pill (`Field: Value ×`) with optional remove button; returns `(clicked, removed)`.
pub fn filter_pill(ui: &mut egui::Ui, field: &str, value: &str, active: bool, removable: bool) -> (bool, bool) {
    let pal = active_palette(ui.visuals().dark_mode);
    let (fill, border, fg) = if active {
        (
            theme::rgb(pal.brand.soft),
            theme::rgb(pal.brand.brand),
            theme::rgb(pal.brand.brand),
        )
    } else {
        (
            theme::rgb(pal.surfaces.surface),
            theme::rgb(pal.lines.border_subtle),
            theme::rgb(pal.text.primary),
        )
    };
    let mut clicked = false;
    let mut removed = false;
    egui::Frame::none()
        .fill(fill)
        .stroke(egui::Stroke::new(stroke::HAIRLINE, border))
        .rounding(egui::Rounding::same(radius::PILL))
        .inner_margin(egui::Margin::symmetric(spacing::SM, 3.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = spacing::XS;
                let text = format!("{field}: {value}");
                let r = ui.add(
                    egui::Label::new(egui::RichText::new(text).size(type_scale::CAPTION).color(fg))
                        .sense(egui::Sense::click()),
                );
                paint_focus_ring(ui, &r, radius::PILL);
                clicked = r.clicked();
                if removable {
                    let x = ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("\u{00d7}")
                                    .size(type_scale::CAPTION)
                                    .color(fg),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Clear filter");
                    removed = x.clicked();
                }
            });
        });
    (clicked, removed)
}
