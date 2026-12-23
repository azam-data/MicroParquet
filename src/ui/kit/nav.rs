//! DS4.4: Navigation chrome — tab strip items, rail items, single-row toolbar
//! container, and breadcrumbs.

use crate::ui::kit::paint_focus_ring;
use crate::ui::theme;
use eframe::egui;
use micro_parquet::design::{active_palette, radius, spacing, stroke, type_scale};

/// Renders a single closable tab pill; returns `(selected_clicked, close_clicked)`.
pub fn tab_item(ui: &mut egui::Ui, title: &str, selected: bool, closable: bool) -> (bool, bool) {
    let pal = active_palette(ui.visuals().dark_mode);
    let fill = if selected {
        theme::rgb(pal.surfaces.surface)
    } else {
        egui::Color32::TRANSPARENT
    };
    let fg = if selected {
        theme::rgb(pal.text.primary)
    } else {
        theme::rgb(pal.text.secondary)
    };
    let mut clicked = false;
    let mut closed = false;
    let resp = egui::Frame::NONE
        .fill(fill)
        .stroke(if selected {
            egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_subtle))
        } else {
            egui::Stroke::NONE
        })
        .corner_radius(egui::epaint::CornerRadiusF32 { nw: radius::CONTROL, ne: radius::CONTROL, sw: 0.0, se: 0.0 })
        .inner_margin(egui::epaint::MarginF32::symmetric(spacing::SM, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = spacing::XS;
                let text = if selected {
                    theme::semibold(title).size(type_scale::BODY).color(fg)
                } else {
                    egui::RichText::new(title).size(type_scale::BODY).color(fg)
                };
                let r = ui.add(egui::Label::new(text).truncate().sense(egui::Sense::click()));
                paint_focus_ring(ui, &r, radius::CHIP);
                clicked = r.clicked();
                if closable {
                    let x = ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("\u{00d7}")
                                    .size(type_scale::CAPTION)
                                    .color(theme::rgb(pal.text.tertiary)),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Close tab");
                    closed = x.clicked();
                }
            });
        })
        .response;
    if selected {
        // 2 px brand indicator along bottom of active tab
        ui.painter().line_segment(
            [
                egui::pos2(resp.rect.left() + 4.0, resp.rect.bottom() - 1.0),
                egui::pos2(resp.rect.right() - 4.0, resp.rect.bottom() - 1.0),
            ],
            egui::Stroke::new(stroke::FOCUS, theme::rgb(pal.brand.brand)),
        );
    }
    (clicked, closed)
}

/// Vertical rail navigation item with icon glyph and accessible label/tooltip.
pub fn rail_item(ui: &mut egui::Ui, glyph: &str, label: &str, selected: bool) -> egui::Response {
    rail_item_sized(ui, glyph, label, selected, 36.0)
}

/// `rail_item` with a square side of `side` px (R7: the folded rail is narrower).
pub fn rail_item_sized(ui: &mut egui::Ui, glyph: &str, label: &str, selected: bool, side: f32) -> egui::Response {
    let pal = active_palette(ui.visuals().dark_mode);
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
    // R9: the square is allocated and the icon is painted at its centre. (A Button in a left-aligned column put the icon at the
    // left of its square, so on the folded rail the icons sat against the margin.)
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click());
    let resp = resp.on_hover_text(label);
    let fill = if selected {
        fill
    } else if resp.hovered() {
        ui.style().interact(&resp).weak_bg_fill
    } else {
        fill
    };
    ui.painter().rect_filled(rect, egui::epaint::CornerRadiusF32::same(radius::CONTROL), fill);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(18.0), fg);
    if selected {
        ui.painter().line_segment(
            [
                egui::pos2(resp.rect.left(), resp.rect.top() + 6.0),
                egui::pos2(resp.rect.left(), resp.rect.bottom() - 6.0),
            ],
            egui::Stroke::new(stroke::FOCUS, theme::rgb(pal.brand.brand)),
        );
    }
    paint_focus_ring(ui, &resp, radius::CONTROL);
    resp
}

/// Breadcrumb trail (`Project › Dashboard › Page`); returns index of clicked crumb, if any.
pub fn breadcrumb(ui: &mut egui::Ui, segments: &[&str]) -> Option<usize> {
    let pal = active_palette(ui.visuals().dark_mode);
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = spacing::XS;
        for (i, seg) in segments.iter().enumerate() {
            let is_last = i + 1 == segments.len();
            if is_last {
                ui.label(
                    theme::semibold(*seg)
                        .size(type_scale::CAPTION)
                        .color(theme::rgb(pal.text.primary)),
                );
            } else {
                let r = ui.add(
                    egui::Label::new(
                        egui::RichText::new(*seg)
                            .size(type_scale::CAPTION)
                            .color(theme::rgb(pal.text.secondary)),
                    )
                    .sense(egui::Sense::click()),
                );
                paint_focus_ring(ui, &r, radius::CHIP);
                if r.clicked() {
                    clicked = Some(i);
                }
                ui.label(
                    egui::RichText::new("\u{203a}")
                        .size(type_scale::CAPTION)
                        .color(theme::rgb(pal.text.tertiary)),
                );
            }
        }
    });
    clicked
}

/// Single-row toolbar container with bottom hairline divider.
pub fn toolbar_row(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    let pal = active_palette(ui.visuals().dark_mode);
    let resp = egui::Frame::NONE
        .fill(theme::rgb(pal.surfaces.surface))
        .inner_margin(egui::epaint::MarginF32::symmetric(spacing::MD, spacing::XS))
        .show(ui, |ui| {
            // R6: a toolbar wraps in a narrow panel instead of running past its edge
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = spacing::SM;
                add_contents(ui);
            });
        })
        .response;
    ui.painter().line_segment(
        [
            egui::pos2(resp.rect.left(), resp.rect.bottom()),
            egui::pos2(resp.rect.right(), resp.rect.bottom()),
        ],
        egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_subtle)),
    );
}
