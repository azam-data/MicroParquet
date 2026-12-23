//! R20: type to search a list of columns (the shelves' "+ Add", the chart, filter and pivot pickers, the tool dialogs).

use crate::ui::theme;
use eframe::egui;

// ---------------------------------------------------------------- R20: type to search a column list

/// Does a column name match the search (`q` is lower case; empty matches all)?
pub fn hit(q: &str, name: &str) -> bool {
    q.is_empty() || name.to_lowercase().contains(q)
}

/// A muted line when the search matches nothing (the banking dialogs use it).
#[cfg_attr(not(feature = "banking"), allow(dead_code))]
pub fn no_match(ui: &mut egui::Ui, q: &str, any: bool) {
    if !q.is_empty() && !any {
        ui.label(egui::RichText::new("No column matches.").color(ui.visuals().weak_text_color()));
    }
}

/// A search box at the top of a list of `n` columns (a menu or a popup), focused when the list
/// opens so the user can type at once. Returns the search in lower case (empty when the list is
/// short and has no box). `id` names the list; the search is cleared each time it opens.
pub fn search_field(ui: &mut egui::Ui, id: egui::Id, n: usize) -> String {
    if n < theme::PICK_SEARCH_MIN {
        return String::new();
    }
    let frame = ui.ctx().cumulative_pass_nr();
    let seen_key = id.with("pick_search_seen");
    let text_key = id.with("pick_search_text");
    let last: Option<u64> = ui.data(|d| d.get_temp(seen_key));
    let opened = last.map_or(true, |f| f + 1 < frame);
    let mut text: String = if opened { String::new() } else { ui.data(|d| d.get_temp(text_key)).unwrap_or_default() };
    let resp = ui.add(
        egui::TextEdit::singleline(&mut text)
            .id(id.with("pick_search_edit"))
            .hint_text(format!("{}  Search {n} columns\u{2026}", theme::ph::MAGNIFYING_GLASS))
            .desired_width(theme::PICK_SEARCH_W),
    );
    // egui 0.38 takes the focus away again when the click that opened the list ends: the box asks
    // for it on the next frame too
    let opened_key = id.with("pick_search_opened");
    if opened {
        ui.data_mut(|d| d.insert_temp(opened_key, frame));
    }
    let opened_at: u64 = ui.data(|d| d.get_temp(opened_key)).unwrap_or(frame);
    if frame <= opened_at + 1 {
        resp.request_focus();
    }
    ui.data_mut(|d| {
        d.insert_temp(seen_key, frame);
        d.insert_temp(text_key, text.clone());
    });
    text.trim().to_lowercase()
}

/// A drop-down like `egui::ComboBox` whose list starts with a search box (when it is long). The
/// list stays open while the box is clicked and typed in, and closes on a choice or a click
/// outside. `add` gets the search in lower case.
pub struct SearchCombo {
    id: egui::Id,
    width: Option<f32>,
    height: Option<f32>,
    text: egui::WidgetText,
}

impl SearchCombo {
    pub fn from_id_salt(salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        SearchCombo { id: egui::Id::unique(salt), width: None, height: None, text: egui::WidgetText::default() }
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }
    pub fn selected_text(mut self, t: impl Into<egui::WidgetText>) -> Self {
        self.text = t.into();
        self
    }

    pub fn show_ui<R>(self, ui: &mut egui::Ui, n: usize, add: impl FnOnce(&mut egui::Ui, &str) -> R) -> egui::InnerResponse<Option<R>> {
        let id = ui.make_persistent_id(self.id);
        let popup_id = id.with("popup");
        let open = egui::Popup::is_id_open(ui, popup_id);
        // sized and drawn as egui's combo box: `width` is the least width; the chosen text is never cut
        let width = self.width.unwrap_or_else(|| ui.spacing().combo_width);
        let pad = ui.spacing().button_padding;
        let icon_w = ui.spacing().icon_width;
        let icon_gap = ui.spacing().icon_spacing;
        let wrap_mode = ui.wrap_mode();
        let wrap_w = if wrap_mode == egui::TextWrapMode::Extend { f32::INFINITY } else { ui.available_width() - icon_gap - icon_w - 2.0 * pad.x };
        let galley = self.text.into_galley(ui, Some(wrap_mode), wrap_w, egui::TextStyle::Button);
        let inner_w = (galley.size().x + icon_gap + icon_w).max(width - 2.0 * pad.x);
        let inner_h = galley.size().y.max(icon_w);
        let (rect, response) = ui.allocate_exact_size(egui::vec2(inner_w, inner_h) + 2.0 * pad, egui::Sense::click());
        let popup_h = ui.memory(|m| m.area_rect(popup_id)).map_or(theme::PICK_POPUP_GUESS_H, |r| r.height());
        let below = rect.bottom() + popup_h < ui.ctx().content_rect().bottom();
        if ui.is_rect_visible(rect) {
            let v = if open { ui.visuals().widgets.open } else { *ui.style().interact(&response) };
            ui.painter().rect(rect.expand(v.expansion), v.corner_radius, v.weak_bg_fill, v.bg_stroke, egui::StrokeKind::Middle);
            let inner = rect.shrink2(pad);
            let pos = egui::Align2::LEFT_CENTER.align_size_within_rect(galley.size(), inner).min;
            ui.painter().galley(pos, galley, v.text_color());
            // the same small triangle as egui's combo box
            let icon = egui::Align2::RIGHT_CENTER.align_size_within_rect(egui::vec2(icon_w, icon_w), inner).expand(v.expansion);
            let r = egui::Rect::from_center_size(icon.center(), egui::vec2(icon.width() * theme::PICK_ICON_W_SHARE, icon.height() * theme::PICK_ICON_H_SHARE));
            let pts = if below { vec![r.left_top(), r.right_top(), r.center_bottom()] } else { vec![r.left_bottom(), r.right_bottom(), r.center_top()] };
            ui.painter().add(egui::Shape::convex_polygon(pts, v.fg_stroke.color, v.fg_stroke));
        }
        // the click that opens the list is not a choice in it
        let opened_now = response.clicked();
        if opened_now {
            egui::Popup::toggle_id(ui, popup_id);
        }
        let list_h = self.height.unwrap_or_else(|| ui.spacing().combo_height);
        let inner = crate::ui::kit::overlays::popup_beside(popup_id, &response, !below, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_min_width(width);
            let q = search_field(ui, popup_id, n);
            let search_id = popup_id.with("pick_search_edit");
            let r = egui::ScrollArea::vertical()
                .max_height(list_h)
                .show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    add(ui, &q)
                })
                .inner;
            // A choice closes the list (a click in the search box does not).
            let clicked = ui.input(|i| i.pointer.any_click());
            let on_search = ui.ctx().read_response(search_id).is_some_and(|r| r.contains_pointer());
            if clicked && !on_search && !opened_now {
                egui::Popup::close_all(ui);
            }
            r
        });
        egui::InnerResponse { inner, response }
    }
}
