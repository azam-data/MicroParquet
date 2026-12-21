//! DS2.2: Unified `tile()` anatomy for dashboard tiles and report cards.
//!
//! Every non-static tile border, elevation-1 shadow, radius (`10 px`), hairline stroke, `2 px`
//! brand selection outline, consistent padding, one-line `tile_title` header with hover tooltip,
//! and optional `caption` unit/provenance subtitle is drawn exclusively through this module.

use crate::ui::theme;
use egui::{Color32, Rect, Rounding, Stroke, Vec2};
use micro_parquet::design::{self, radius, stroke};

/// Returns an `egui::Frame` styled identically to `tile_frame` (radius 10, surface fill, hairline border,
/// subtle elevation-1 shadow in light mode) for flow-laid cards in Chart tabs, Model view, and Start screen.
pub fn card_frame(dark: bool) -> egui::Frame {
    let pal = design::active_palette(dark);
    let mut f = egui::Frame::none()
        .fill(theme::rgb(pal.surfaces.surface))
        .stroke(Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_subtle)))
        .rounding(Rounding::same(radius::TILE));
    if !dark {
        f = f.shadow(egui::epaint::Shadow {
            offset: Vec2::new(0.0, 1.5),
            blur: 4.0,
            spread: 0.0,
            color: Color32::from_black_alpha(12),
        });
    }
    f
}

/// Paints the dashboard page canvas backdrop (grey cool-slate canvas behind white tiles).
pub fn page_canvas(ui: &egui::Ui, area: Rect, dark: bool) {
    let pal = design::active_palette(dark);
    ui.painter().rect(
        area,
        Rounding::same(radius::TILE),
        theme::rgb(pal.surfaces.canvas),
        Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_subtle)),
    );
}
