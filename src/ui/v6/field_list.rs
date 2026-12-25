//! U2: what the field lists of the Pivots and Visuals inspectors share: the search box above the list, and dragging a field (or a
//! chip) onto a well. The prototype drags with the browser's own drag and drop; here egui carries what is dragged, the well under
//! the pointer gets the accent border (`border-[var(--accent)]`) and the field's name follows the pointer.

use super::measures::{input_h, text_box};
use super::model::{galley, Mc};
use crate::ui::pivot_builder::Area;
use crate::ui::prelude::*;
use micro_parquet::dates::DateFieldRef;

pub mod words {
    pub const SEARCH: &str = "Search fields\u{2026}";
    pub const NO_HITS: &str = "No field matches the search.";
    pub const CLEAR_TIP: &str = "Clear the search";
}

/// What is being dragged.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Dragged {
    /// A field of the list, or a measure.
    Field(String),
    /// A part of a date column.
    Date(DateFieldRef),
    /// A chip of a pivot's well: its place in it.
    Chip(Area, usize),
}

/// The payload egui carries: what is dragged and the name shown at the pointer.
#[derive(Clone, Debug)]
pub(crate) struct Drag {
    pub what: Dragged,
    pub label: String,
}

/// Whether `name` is kept by the search `q` (any case; an empty search keeps every field).
pub(crate) fn hit(q: &str, name: &str) -> bool {
    let q = q.trim().to_lowercase();
    q.is_empty() || name.to_lowercase().contains(&q)
}

/// The height the search box takes, with the space around it.
pub(crate) fn search_h() -> f32 {
    input_h(theme::FIELD_SEARCH_TEXT, theme::FIELD_SEARCH_PAD) + 2.0 * theme::FIELD_SEARCH_GAP
}

/// The search box across `area` (its height is `search_h`), with a × while something is typed. Returns the box's rect.
pub(crate) fn search_box(ui: &mut egui::Ui, m: &Mc, area: egui::Rect, salt: &str, text: &mut String) -> egui::Rect {
    let r = area.shrink2(egui::vec2(theme::FIELD_SEARCH_SIDE, theme::FIELD_SEARCH_GAP));
    let id = egui::Id::unique(("field_search", salt));
    let typed = !text.is_empty();
    text_box(ui, r, id, text, theme::FIELD_SEARCH_TEXT, theme::FIELD_SEARCH_PAD, egui::FontFamily::Proportional, words::SEARCH, true, m);
    if typed {
        let side = r.height();
        let x = egui::Rect::from_min_size(egui::pos2(r.right() - side, r.top()), egui::Vec2::splat(side));
        let resp = ui.interact(x, id.with("clear"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(words::CLEAR_TIP);
        ui.painter().rect_filled(x.shrink(1.0), theme::MODEL_FIELD_RADIUS, m.c.surface);
        ui.painter().text(x.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::PIV_CHIP_X), if resp.hovered() { m.c.accent } else { m.c.muted });
        if resp.clicked() {
            text.clear();
        }
    }
    r
}

/// The line under an empty result.
pub(crate) fn no_hits(ui: &mut egui::Ui, m: &Mc) {
    let g = galley(ui, words::NO_HITS, theme::FIELD_SEARCH_TEXT, theme::family_medium(), m.c.muted, Some(ui.available_width()));
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), g.size().y + 2.0 * theme::FIELD_SEARCH_GAP), egui::Sense::hover());
    ui.painter().galley(egui::pos2(r.left() + theme::FIELD_SEARCH_GAP, r.center().y - g.size().y * 0.5), g, m.c.muted);
}

/// Lets `resp` (it senses drags) be dragged as `drag`.
pub(crate) fn drag_source(resp: &egui::Response, drag: impl FnOnce() -> Drag) {
    // only once the pointer has really moved: a press on a button of the line (R, C, F, V) is a click, not a drag
    if resp.dragged() && !dragging(&resp.ctx) && resp.ctx.input(|i| i.pointer.is_decidedly_dragging()) {
        egui::DragAndDrop::set_payload(&resp.ctx, drag());
    } else if resp.hovered() {
        resp.ctx.set_cursor_icon(egui::CursorIcon::Grab);
    }
}

/// True while a field or chip is being dragged.
pub(crate) fn dragging(ctx: &egui::Context) -> bool {
    egui::DragAndDrop::has_payload_of_type::<Drag>(ctx)
}

/// A well at `rect` that takes what is dragged: its accent border while something is over it, and what was let go on it.
pub(crate) fn drop_on(ui: &egui::Ui, rect: egui::Rect, radius: f32, m: &Mc) -> Option<Drag> {
    let over = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| rect.intersect(ui.clip_rect()).contains(p));
    if !over || !dragging(ui.ctx()) {
        return None;
    }
    ui.painter().rect_stroke(rect, egui::epaint::CornerRadiusF32::same(radius), egui::Stroke::new(theme::FIELD_DROP_BORDER, m.c.accent), egui::StrokeKind::Middle);
    if !ui.input(|i| i.pointer.any_released()) {
        return None;
    }
    egui::DragAndDrop::take_payload::<Drag>(ui.ctx()).map(|d| (*d).clone())
}

/// The name of what is dragged, at the pointer.
pub(crate) fn drag_label(ctx: &egui::Context, m: &Mc) {
    if let Some(d) = egui::DragAndDrop::payload::<Drag>(ctx) {
        label_at_pointer(ctx, &d.label, m);
    }
}

pub(crate) fn label_at_pointer(ctx: &egui::Context, label: &str, m: &Mc) {
    let Some(at) = ctx.input(|i| i.pointer.interact_pos()) else { return };
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    egui::Area::new(egui::Id::unique("field_drag_label")).order(egui::Order::Tooltip).interactable(false).fade_in(false).fixed_pos(at + theme::FIELD_DRAG_OFFSET).show(ctx, |ui| {
        let g = galley(ui, label, theme::PIV_CHIP_TEXT, theme::family_medium(), m.c.accent, None);
        let (r, _) = ui.allocate_exact_size(g.size() + 2.0 * theme::PIV_CHIP_PAD, egui::Sense::hover());
        ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::PIV_CHIP_RADIUS), m.c.accent_soft, theme::line(m.c.accent), egui::StrokeKind::Inside);
        ui.painter().galley(r.min + theme::PIV_CHIP_PAD, g, m.c.accent);
    });
}

#[cfg(test)]
mod tests {
    use super::hit;

    #[test]
    fn the_search_finds_a_part_of_the_name_in_any_case() {
        assert!(hit("", "Balance") && hit("  ", "Balance") && hit("LANC", "Balance") && hit("cost type", "Deposit Cost Type"));
        assert!(!hit("rate", "Balance"));
    }
}
