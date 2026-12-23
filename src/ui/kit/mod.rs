//! DS4 Component Kit — single source of truth for buttons, fields, chips,
//! navigation chrome, overlays, dialogs, notices, and the Design Kit gallery.
//!
//! Every widget reads colours, radii, spacing, and typography exclusively from
//! `micro_parquet::design` (`active_palette`, `radius`, `spacing`, `stroke`, `type_scale`),
//! draws a consistent 2 px brand focus ring when keyboard-focused, and requires an
//! explicit `disabled_reason` on disabled controls so users always know why an action is off.

pub mod buttons;
pub mod chips;
pub mod controls;
pub mod dialogs;
pub mod fields;
pub mod gallery;
pub mod nav;
pub mod overlays;

use crate::ui::theme;
use eframe::egui;
use micro_parquet::design::{active_palette, stroke};

/// Draws the canonical 2 px brand focus ring around `rect` when `resp.has_focus()`.
pub fn paint_focus_ring(ui: &egui::Ui, resp: &egui::Response, rounding: f32) {
    if resp.has_focus() {
        let pal = active_palette(ui.visuals().dark_mode);
        ui.painter().rect_stroke(
            resp.rect.expand(1.5),
            egui::epaint::CornerRadiusF32::same(rounding + 1.5),
            egui::Stroke::new(stroke::FOCUS, theme::rgb(pal.lines.focus_ring)), egui::StrokeKind::Middle,
        );
    }
}

/// Applies disabled hover explanation when `disabled_reason` is `Some(why)`.
pub fn apply_disabled_reason(resp: egui::Response, disabled_reason: Option<&str>) -> egui::Response {
    if let Some(why) = disabled_reason {
        resp.on_disabled_hover_text(why)
    } else {
        resp
    }
}
