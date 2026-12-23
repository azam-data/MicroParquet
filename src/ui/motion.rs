//! DS3.4: Motion layer, Reduce-motion helpers, and skeleton tile placeholders.
//!
//! All durations come from `micro_parquet::design::motion`. When `reduce_motion` is true,
//! every transition snaps immediately to `1.0` and never requests extra repaints.

use crate::ui::theme;
use eframe::egui;
use micro_parquet::design::{active_palette, motion as dm, radius};

#[cfg(test)]
/// Cubic ease-out curve for crisp UI entrances and chart draw-ins.
pub fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

#[cfg(test)]
/// Returns eased progress in `[0.0, 1.0]` for an animation keyed by `id`.
/// When `reduce_motion` is true, immediately returns `1.0` without requesting a repaint.
pub fn progress(ctx: &egui::Context, id: egui::Id, active: bool, duration_ms: u32, reduce_motion: bool) -> f32 {
    if reduce_motion || duration_ms == 0 {
        return if active { 1.0 } else { 0.0 };
    }
    let dur_s = (duration_ms as f32) / 1000.0;
    let raw = ctx.animate_bool_with_time(id, active, dur_s);
    ease_out_cubic(raw)
}

/// Paints a clean loading skeleton placeholder inside a dashboard tile body.
/// Uses a subtle shimmer pulse when `reduce_motion` is false, or a static sunken block when true.
pub fn draw_skeleton_tile(ui: &mut egui::Ui, reduce_motion: bool) {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let base = theme::rgb(pal.surfaces.surface_sunken);
    let fill = if reduce_motion {
        base
    } else {
        let t = ui.input(|i| i.time) as f32;
        let pulse = 0.5 + 0.5 * (t * std::f32::consts::TAU / (dm::CHART_DRAW_MS as f32 / 1000.0 * 4.0)).sin();
        let hi = theme::rgb(pal.lines.border_subtle);
        egui::Color32::from_rgb(
            (base.r() as f32 + (hi.r() as f32 - base.r() as f32) * pulse * 0.5).round() as u8,
            (base.g() as f32 + (hi.g() as f32 - base.g() as f32) * pulse * 0.5).round() as u8,
            (base.b() as f32 + (hi.b() as f32 - base.b() as f32) * pulse * 0.5).round() as u8,
        )
    };

    let avail = ui.available_rect_before_wrap();
    let w = avail.width().max(40.0);
    let h = avail.height().max(40.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let p = ui.painter();
    let r_bar = egui::epaint::CornerRadiusF32::same(radius::CONTROL);

    // Header placeholder bar + main body block.
    let bar_h = 14.0_f32.min(h * 0.22);
    let bar = egui::Rect::from_min_size(rect.min, egui::vec2((w * 0.45).min(180.0), bar_h));
    p.rect_filled(bar, r_bar, fill);

    let body_top = bar.bottom() + 10.0;
    if rect.bottom() > body_top + 12.0 {
        let body = egui::Rect::from_min_max(egui::pos2(rect.left(), body_top), rect.max);
        p.rect_filled(body, egui::epaint::CornerRadiusF32::same(radius::TILE), fill);
    }

    if !reduce_motion {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
    }
}
