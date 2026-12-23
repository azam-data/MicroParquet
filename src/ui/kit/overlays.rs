//! DS4.5: Overlays — elevation-2 popover frame, menu item, rich tooltip,
//! and command palette row with keyboard shortcut badge.

use crate::ui::kit::{apply_disabled_reason, paint_focus_ring};
use crate::ui::theme;
use eframe::egui;
use micro_parquet::design::{active_palette, radius, spacing, stroke, type_scale};

/// Elevation-2 popover/menu container frame.
pub fn popover_frame(dark: bool) -> egui::Frame {
    let pal = active_palette(dark);
    egui::Frame::NONE
        .fill(theme::rgb(pal.surfaces.surface_raised))
        .stroke(egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_strong)))
        .corner_radius(egui::epaint::CornerRadiusF32::same(radius::TILE))
        .shadow(egui::epaint::Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: egui::Color32::from_black_alpha(if dark { 110 } else { 28 }),
        })
        .inner_margin(egui::epaint::MarginF32::same(spacing::SM))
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

    let resp = egui::Frame::NONE
        .fill(fill)
        .corner_radius(egui::epaint::CornerRadiusF32::same(radius::CONTROL))
        .inner_margin(egui::epaint::MarginF32::symmetric(spacing::SM, 5.0))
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

/// A list shown under (or over) a widget while its pop-up id is open, as wide as the widget and closed by a click
/// as `close` says. egui 0.38 dropped `popup_below_widget`; this keeps its look and placement on the new `Popup`.
pub fn popup_beside<R>(
    id: egui::Id,
    resp: &egui::Response,
    above: bool,
    close: egui::PopupCloseBehavior,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let align = if above { egui::RectAlign::TOP_START } else { egui::RectAlign::BOTTOM_START };
    egui::Popup::from_response(resp)
        .id(id)
        .open_memory(None)
        .close_behavior(close)
        .align(align)
        .align_alternatives(&[])
        .gap(0.0)
        .width(resp.rect.width())
        .layout(egui::Layout::top_down_justified(egui::Align::LEFT))
        .show(add_contents)
        .map(|r| r.inner)
}

/// A right-click menu that stays open when a greyed item is clicked, so its reason can be read
/// on hover (egui 0.38's menus close on any click; every enabled item here closes it itself).
pub fn context_menu_keep_open<R>(resp: &egui::Response, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    egui::Popup::context_menu(resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(add_contents).map(|r| r.inner)
}

/// How the app's menus close: on a click outside, or when an item closes it itself (egui 0.29's
/// way, which every menu here is written for). egui 0.38's menus close on any click inside too,
/// which shut menus whose items stay open on purpose (Zoom in, greyed items with a reason).
pub fn menu_config() -> egui::containers::menu::MenuConfig {
    egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
}

/// `ui.menu_button` with the app's menu closing (a button inside a menu still opens a submenu).
pub fn menu_button<'a, R>(ui: &mut egui::Ui, atoms: impl egui::IntoAtoms<'a>, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<Option<R>> {
    if egui::containers::menu::is_in_menu(ui) {
        return ui.menu_button(atoms, add_contents);
    }
    let (response, inner) = egui::containers::menu::MenuButton::new(atoms).config(menu_config()).ui(ui, add_contents);
    egui::InnerResponse::new(inner.map(|i| i.inner), response)
}
