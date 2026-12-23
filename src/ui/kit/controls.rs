//! v6 RS: the prototype's form controls, drawn the way Pivotry-v6.html's CSS draws them, for every window of the app:
//! `input[type=checkbox]` (a 14 px box, 3 px corners, a 1.5 px `--border-strong` edge; ticked: `--accent` fill and a white tick),
//! `input[type=radio]` (a 14 px ring; picked: `--accent` ring and a 7 px dot), and the chevron of a `select`.
//! egui's own tick box keeps its fill when ticked and draws its tick in the text colour, so the app draws these itself.

use crate::ui::theme;
use eframe::egui::{self, Color32, Response, Sense, Stroke, WidgetInfo, Role, WidgetText};

/// Colours of a control in the current theme: (border, fill, accent, mark on the accent).
fn colours(ui: &egui::Ui) -> (Color32, Color32, Color32, Color32) {
    let dark = ui.visuals().dark_mode;
    let pal = micro_parquet::design::active_palette(dark);
    (theme::rgb(pal.lines.border_strong), theme::rgb(pal.surfaces.surface), theme::rgb(pal.brand.brand), theme::on_accent(dark))
}

/// Lays out a control: the 14 px mark on the left, then the text `gap-1.5` after it, centred on one line.
fn layout(ui: &mut egui::Ui, text: WidgetText, sense: Sense) -> (Response, egui::Rect, Option<(egui::Pos2, std::sync::Arc<egui::Galley>)>) {
    let mark = theme::CHECK_BOX;
    let gap = theme::CHECK_GAP;
    let galley = if text.is_empty() {
        None
    } else {
        let wrap_w = (ui.available_width() - mark - gap).max(1.0);
        Some(text.into_galley(ui, None, wrap_w, egui::TextStyle::Body))
    };
    let text_size = galley.as_ref().map_or(egui::Vec2::ZERO, |g| g.size());
    let w = mark + galley.as_ref().map_or(0.0, |_| gap + text_size.x);
    let h = mark.max(text_size.y).max(theme::CHECK_ROW_H);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), sense);
    let mark_rect = egui::Rect::from_min_size(egui::pos2(rect.left(), rect.center().y - mark * theme::HALF), egui::vec2(mark, mark));
    let text_at = galley.map(|g| (egui::pos2(mark_rect.right() + gap, rect.center().y - g.size().y * theme::HALF), g));
    (resp, mark_rect, text_at)
}

fn paint_text(ui: &egui::Ui, text_at: Option<(egui::Pos2, std::sync::Arc<egui::Galley>)>) {
    if let Some((at, g)) = text_at {
        let colour = if ui.is_enabled() { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
        ui.painter().galley(at, g, colour);
    }
}

/// A tick box (`ui.checkbox` in the prototype's look).
pub fn checkbox(ui: &mut egui::Ui, checked: &mut bool, text: impl Into<WidgetText>) -> Response {
    let text: WidgetText = text.into();
    let label = text.text().to_string();
    let (mut resp, mark, text_at) = layout(ui, text, Sense::click());
    if resp.clicked() {
        *checked = !*checked;
        resp.mark_changed();
    }
    let on = *checked;
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), on, &label));
    if ui.is_rect_visible(resp.rect) {
        paint_check(ui, mark, on);
        paint_text(ui, text_at);
    }
    resp
}

/// Paints a tick box mark in `mark` (also used by lists that draw their own rows).
pub fn paint_check(ui: &egui::Ui, mark: egui::Rect, on: bool) {
    let (border, fill, accent, tick) = colours(ui);
    let fade = if ui.is_enabled() { 1.0 } else { theme::CHECK_DISABLED_ALPHA };
    let p = ui.painter();
    if on {
        p.rect(mark, theme::CHECK_RADIUS, accent.gamma_multiply(fade), Stroke::new(theme::CHECK_STROKE, accent.gamma_multiply(fade)), egui::StrokeKind::Inside);
        // `::after`: an 8 x 5 L turned -45 deg, 1.8 px white
        let s = mark.width() / theme::CHECK_BOX;
        let at = |x: f32, y: f32| egui::pos2(mark.left() + x * s, mark.top() + y * s);
        p.add(egui::Shape::line(vec![at(3.6, 7.0), at(6.0, 9.4), at(10.6, 4.6)], Stroke::new(theme::CHECK_TICK, tick.gamma_multiply(fade))));
    } else {
        p.rect(mark, theme::CHECK_RADIUS, fill.gamma_multiply(fade), Stroke::new(theme::CHECK_STROKE, border.gamma_multiply(fade)), egui::StrokeKind::Inside);
    }
}

/// A radio button (`ui.radio` in the prototype's look). Returns the response; the caller acts on `clicked()`.
pub fn radio(ui: &mut egui::Ui, selected: bool, text: impl Into<WidgetText>) -> Response {
    let text: WidgetText = text.into();
    let label = text.text().to_string();
    let (resp, mark, text_at) = layout(ui, text, Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), selected, &label));
    if ui.is_rect_visible(resp.rect) {
        paint_radio(ui, mark, selected);
        paint_text(ui, text_at);
    }
    resp
}

/// Paints a radio mark in `mark`.
pub fn paint_radio(ui: &egui::Ui, mark: egui::Rect, on: bool) {
    let (border, fill, accent, _) = colours(ui);
    let fade = if ui.is_enabled() { 1.0 } else { theme::CHECK_DISABLED_ALPHA };
    let p = ui.painter();
    let r = mark.width() * theme::HALF;
    p.circle(mark.center(), r - theme::CHECK_STROKE * theme::HALF, fill.gamma_multiply(fade), Stroke::new(theme::CHECK_STROKE, if on { accent } else { border }.gamma_multiply(fade)));
    if on {
        p.circle_filled(mark.center(), theme::RADIO_DOT * theme::HALF, accent.gamma_multiply(fade));
    }
}

/// `ui.radio_value` in the prototype's look: picking it sets `current` to `alternative`.
pub fn radio_value<V: PartialEq>(ui: &mut egui::Ui, current: &mut V, alternative: V, text: impl Into<WidgetText>) -> Response {
    let mut resp = radio(ui, *current == alternative, text);
    if resp.clicked() && *current != alternative {
        *current = alternative;
        resp.mark_changed();
    }
    resp
}

/// The chevron a `select` shows on its right (Chrome's: a small open "v", 1.5 px, in the secondary text colour).
pub fn chevron(ui: &egui::Ui, rect: egui::Rect, visuals: &egui::style::WidgetVisuals, open: bool) {
    let dark = ui.visuals().dark_mode;
    let pal = micro_parquet::design::active_palette(dark);
    let colour = if ui.is_enabled() { theme::rgb(pal.text.secondary) } else { visuals.fg_stroke.color };
    let c = rect.center();
    let (hw, hh) = (theme::CHEVRON_W * theme::HALF, theme::CHEVRON_H * theme::HALF);
    let pts = if open {
        vec![egui::pos2(c.x - hw, c.y + hh), egui::pos2(c.x, c.y - hh), egui::pos2(c.x + hw, c.y + hh)]
    } else {
        vec![egui::pos2(c.x - hw, c.y - hh), egui::pos2(c.x, c.y + hh), egui::pos2(c.x + hw, c.y - hh)]
    };
    ui.painter().add(egui::Shape::line(pts, Stroke::new(theme::CHEVRON_STROKE, colour)));
}

/// `egui::ComboBox` with the prototype's chevron. Use these instead of `egui::ComboBox`'s own constructors.
pub mod combo {
    use eframe::egui;

    pub fn from_id_salt<'a>(id: impl std::hash::Hash + std::fmt::Debug) -> egui::ComboBox<'a> {
        egui::ComboBox::from_id_salt(id).icon(super::chevron)
    }
}
