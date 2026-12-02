//! DS2.2: Unified `tile()` anatomy for dashboard tiles and report cards.
//!
//! Every non-static tile border, elevation-1 shadow, radius (`10 px`), hairline stroke, `2 px`
//! brand selection outline, consistent padding, one-line `tile_title` header with hover tooltip,
//! and optional `caption` unit/provenance subtitle is drawn exclusively through this module.

use crate::ui::theme;
use egui::{Color32, Pos2, Rect, Rounding, Stroke, Vec2};
use micro_parquet::design::{self, radius, spacing, stroke, type_scale};

/// Responsive interior padding: 16 pt on standard tiles, tapering cleanly on compact tiles so
/// 12-tile pages at 800×560 never clip.
pub fn tile_padding(rect: Rect) -> f32 {
    if rect.width() < 190.0 || rect.height() < 120.0 {
        spacing::SM
    } else if rect.width() < 260.0 || rect.height() < 170.0 {
        spacing::MD
    } else {
        spacing::LG
    }
}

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

/// Paints the canonical tile card frame (radius 10, hairline border, soft elevation-1 shadow in
/// light mode, 2 px brand outline when selected). Static text/image items render transparently
/// with an outline only on hover or selection.
pub fn tile_frame(
    ui: &egui::Ui,
    rect: Rect,
    dark: bool,
    selected: bool,
    hovered: bool,
    is_static: bool,
) {
    let pal = design::active_palette(dark);
    let r = Rounding::same(radius::TILE);
    let border_col = theme::rgb(pal.lines.border_subtle);
    let brand_col = theme::rgb(pal.brand.brand);
    let surface_col = theme::rgb(pal.surfaces.surface);

    if !is_static {
        // Elevation 1: soft drop shadow in light mode; hairline only in dark mode.
        if !dark {
            let shadow_rect = rect.translate(Vec2::new(0.0, 1.5)).expand(0.5);
            ui.painter().rect_filled(
                shadow_rect,
                r,
                Color32::from_rgba_unmultiplied(15, 23, 42, 14),
            );
        }
        let st = if selected {
            Stroke::new(stroke::FOCUS, brand_col)
        } else {
            Stroke::new(stroke::HAIRLINE, border_col)
        };
        ui.painter().rect(rect, r, surface_col, st);
    } else if selected {
        ui.painter().rect(rect, r, Color32::TRANSPARENT, Stroke::new(stroke::FOCUS, brand_col));
    } else if hovered {
        ui.painter().rect(rect, r, Color32::TRANSPARENT, Stroke::new(stroke::HAIRLINE, border_col));
    }
}

/// Paints the canonical tile header: one-line `tile_title` (14 pt semibold, truncated with full
/// tooltip on hover) plus an optional `caption` (12 pt secondary) provenance/unit subtitle
/// (automatically dropped on tiny tiles per SP8).
pub fn tile_header(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    clickable: bool,
    dark: bool,
    tile_h: f32,
) -> egui::Response {
    let pal = design::active_palette(dark);
    let title_col = if clickable {
        theme::rgb(pal.text.primary)
    } else {
        theme::rgb(pal.text.primary)
    };
    let title_pt = if tile_h < 130.0 { type_scale::SMALL } else { type_scale::TILE_TITLE };
    let resp = ui.add(
        egui::Label::new(theme::semibold(title.to_string()).size(title_pt).color(title_col))
            .truncate()
            .sense(egui::Sense::click()),
    );
    let resp = if clickable {
        resp.on_hover_text(format!("{title}\nClick title to open source tab"))
    } else {
        resp.on_hover_text(title)
    };
    // SP8: drop subtitle below 130 px tile height so body content never overlaps.
    if tile_h >= 130.0 {
        if let Some(sub) = subtitle.filter(|s| !s.trim().is_empty()) {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(sub)
                        .size(type_scale::CAPTION)
                        .color(theme::rgb(pal.text.secondary)),
                )
                .truncate(),
            );
        }
    }
    ui.add_space(if tile_h < 140.0 { spacing::XS } else { spacing::SM });
    resp
}

/// Invisible top-edge move grab for Free-layout pages (shows subtle grip dots only on hover).
pub fn tile_move_grab(
    ui: &mut egui::Ui,
    width: f32,
    dark: bool,
    show_dots: bool,
) -> (Rect, egui::Response) {
    let (bar, resp) = ui.allocate_exact_size(egui::vec2(width, theme::DASH_HANDLE), egui::Sense::drag());
    if show_dots || resp.hovered() || resp.dragged() {
        let pal = design::active_palette(dark);
        let col = theme::rgb(pal.text.tertiary);
        for k in -1..=1 {
            ui.painter().circle_filled(
                Pos2::new(bar.center().x + k as f32 * spacing::SM, bar.center().y),
                1.0,
                col,
            );
        }
    }
    (bar, resp)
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
