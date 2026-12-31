//! v6 B1: the Dashboard studio's canvas, as the prototype draws it (`renderDashboardStudio`, `.dash-card`): the cards of the page on
//! the 12-column grid (or the page's Grid / Free layout), each with its head (grip, title, and on hover Filters / Immune, Focus and
//! Delete), its body, and in Author mode the corner handle that resizes it; one card at a time in Focus mode; the whole page in
//! Present mode.
//!
//! A card's numbers come from the engine (`dashboard::compute_item` on the worker); this file only lays out and asks.

use super::dashboard::{words, Act, CardDrag, CardResize};
use super::model::{button, button_size, colours, galley, line_h, Look, Mc};
use crate::ui::dashboard::{PageAct, Resolved};
use crate::ui::prelude::*;
use micro_parquet::charts::extended::Drawing;
use micro_parquet::charts::spec::ChartSpec;
use micro_parquet::dash_columns::{self as cols, Aspect};
use micro_parquet::dashboard::*;
use micro_parquet::designs::draw::{colour, Palette};
use micro_parquet::designs::LookKind;
use micro_parquet::kpi::*;

/// How a card is drawn this frame.
pub(crate) struct CardLook {
    /// Author mode, not presenting: the card can be selected, dragged, resized and deleted.
    pub author: bool,
    pub selected: bool,
    /// The width of one grid column (12-column pages; the corner drag counts whole columns).
    pub col_w: f32,
    /// Page units to points (Grid and Free pages).
    pub scale: f32,
    /// Card ids get this prefix in the rect names (the present overlay draws the same cards again).
    pub tag: &'static str,
}

/// The widest the 12-column grid gets for the page's shape (the prototype's `max-w-[…]`).
pub(crate) fn grid_max_w(page: &DashPage) -> f32 {
    match Aspect::of(page) {
        Some(Aspect::Standard) => theme::DASH_MAX_W_STANDARD,
        Some(Aspect::Classic) => theme::DASH_MAX_W_CLASSIC,
        _ => theme::DASH_MAX_W_WIDE,
    }
}

/// The design a card shows, if it shows one.
pub(crate) fn design_of(item: &DashItem) -> Option<&micro_parquet::designs::DesignUse> {
    match &item.kind {
        DashItemKind::Extended(c) => c.design.as_ref(),
        _ => None,
    }
}

/// The card's title: the one typed, else what a design says of its numbers, else what its source is called.
pub(crate) fn card_title(item: &DashItem, resolved: Option<&Resolved>, data: Option<&ItemData>) -> String {
    if let Some(t) = item.title_override.as_ref().filter(|t| !t.trim().is_empty()) {
        return t.clone();
    }
    if let Some(ItemData::Extended(e)) = data {
        if let Some(Drawing::G(d)) = &e.own {
            return d.say.clone();
        }
    }
    match &item.kind {
        DashItemKind::Text(_) => words::TEXT_CARD.to_string(),
        DashItemKind::Image(i) => i.name.clone(),
        DashItemKind::Kpi(k) if !k.title.is_empty() => k.title.clone(),
        _ => resolved.map(|r| r.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| words::CARD.to_string()),
    }
}

fn shadow_sm(m: &Mc) -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: [0, (theme::KPIS_SHADOW_Y) as i8], blur: (theme::KPIS_SHADOW_BLUR) as u8, spread: 0, color: if m.dark { egui::Color32::from_black_alpha(theme::KPIS_SHADOW_DARK) } else { egui::Color32::from_rgba_unmultiplied(15, 23, 42, theme::KPIS_SHADOW_LIGHT) } }
}

/// `--accent-ring`: the accent at 28 % (light) or 32 % (dark).
pub(crate) fn accent_ring(m: &Mc) -> egui::Color32 {
    let a = m.c.accent;
    egui::Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), if m.dark { 82 } else { 71 })
}

pub(crate) fn dashed_rect(p: &egui::Painter, r: egui::Rect, stroke: egui::Stroke) {
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&pts, stroke, theme::DASH_DASH, theme::DASH_DASH));
}

impl MicroParquetApp {
    /// The canvas of the page: its cards in the page's layout, or the card in Focus mode. `area` is the canvas (it scrolls).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dash_canvas(&mut self, ui: &mut egui::Ui, area: egui::Rect, page: &DashPage, default_unit: KpiUnit, author: bool, tag: &'static str, acts: &mut Vec<Act>) {
        let m = colours(self.dark_mode);
        let pad = if tag.is_empty() { theme::DASH_CANVAS_PAD } else { theme::DASH_PRESENT_PAD };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(area.intersect(ui.clip_rect()));
        if tag.is_empty() {
            // the page: the canvas on a 12-column page (it scrolls), the scaled page on the others
            if page.layout == PageLayout::Columns {
                self.dashboard_ui.rects.push(("Page area".into(), area));
            }
            // a click on the canvas, not on a card, lets the card go
            if child.interact(area, egui::Id::unique("dash6_canvas_bg"), egui::Sense::click()).clicked() {
                acts.push(Act::Select(None));
            }
        }
        if let Some(fid) = self.dashboard_ui.v6.focus.clone().filter(|_| tag.is_empty()) {
            if let Some(item) = page.items.iter().find(|i| i.id == fid) {
                self.dash_focus(&mut child, area, page, item, default_unit, &m, acts);
                return;
            }
            self.dashboard_ui.v6.focus = None;
        }
        if page.items.is_empty() && page.slots.is_empty() {
            if author && tag.is_empty() {
                let mut pacts = Vec::new();
                let mut rects = std::mem::take(&mut self.dashboard_ui.rects);
                self.render_empty_page_hint(&mut child, area, &mut rects, &mut pacts);
                self.dashboard_ui.rects = rects;
                acts.extend(pacts.into_iter().map(Act::Item));
            }
            return;
        }
        if page.layout == PageLayout::Columns {
            let grid_w = (area.width() - 2.0 * pad).min(grid_max_w(page)).max(1.0);
            let gap = theme::DASH_GRID_GAP;
            let spans: Vec<cols::CardSpan> = page.items.iter().map(cols::span_of).collect();
            let places = cols::places(&spans, grid_w as f64, gap as f64);
            let content_h = cols::grid_height(&places) as f32 + 2.0 * pad;
            let col_w = cols::column_width(grid_w as f64, gap as f64) as f32;
            egui::ScrollArea::vertical().id_salt(("dash6_scroll", tag)).auto_shrink([false, false]).show(&mut child, |ui| {
                let (space, _) = ui.allocate_exact_size(egui::vec2(area.width(), content_h.max(area.height())), egui::Sense::hover());
                let origin = egui::pos2(space.left() + (area.width() - grid_w) * theme::HALF, space.top() + pad);
                for (ii, (item, r)) in page.items.iter().zip(places.iter()).enumerate() {
                    let rect = egui::Rect::from_min_size(origin + egui::vec2(r.x as f32, r.y as f32), egui::vec2(r.w as f32, r.h as f32));
                    let look = CardLook { author, selected: self.dashboard_ui.selected.as_deref() == Some(item.id.as_str()), col_w, scale: 1.0, tag };
                    self.dash_card(ui, rect, page, ii, item, &look, default_unit, &m, acts);
                }
            });
        } else {
            self.dash_page_scaled(&mut child, area, pad, page, default_unit, author, tag, &m, acts);
        }
        // the end of a card drag: the card goes where it was dropped
        if tag.is_empty() && !child.input(|i| i.pointer.any_down()) {
            if let Some(d) = self.dashboard_ui.v6.drag.take() {
                let from = page.items.iter().position(|i| i.id == d.id);
                let to = d.over.and_then(|o| page.items.iter().position(|i| i.id == o));
                if let (Some(f), Some(t)) = (from, to) {
                    acts.push(Act::Move(f, t));
                }
            }
            self.dashboard_ui.v6.resize = None;
        }
    }

    /// A Grid or Free page: the page shape scaled into the canvas, its design picture and empty slots, its cards in their cells or rects.
    #[allow(clippy::too_many_arguments)]
    fn dash_page_scaled(&mut self, ui: &mut egui::Ui, canvas: egui::Rect, pad: f32, page: &DashPage, default_unit: KpiUnit, author: bool, tag: &'static str, m: &Mc, acts: &mut Vec<Act>) {
        let avail = canvas.shrink(pad);
        let scale = (avail.width() / PAGE_W as f32).min(avail.height() / page.height() as f32).max(theme::DASH_MIN_SCALE);
        let size = egui::vec2(PAGE_W as f32 * scale, page.height() as f32 * scale);
        let area = egui::Rect::from_min_size(egui::pos2(avail.center().x - size.x * theme::HALF, avail.top()), size);
        if tag.is_empty() {
            self.dashboard_ui.rects.push(("Page area".into(), area));
        }
        if let Some(tex) = page.background.as_ref().and_then(|b| self.dashboard_ui.textures.get(&b.blake3)) {
            ui.painter().image(tex.id(), area, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
        for s in page.empty_slots() {
            let sr = egui::Rect::from_min_size(area.min + egui::vec2(s.rect.x as f32 * scale, s.rect.y as f32 * scale), egui::vec2(s.rect.w as f32 * scale, s.rect.h as f32 * scale));
            let resp = ui.interact(sr, ui.scope_id().with(("dash_slot", s.name.clone())), egui::Sense::click());
            ui.painter().rect(sr, theme::DASH_CARD_RADIUS, m.c.accent_soft, egui::Stroke::new(theme::DASH_HANDLE_STROKE, m.c.accent), egui::StrokeKind::Middle);
            ui.painter().text(sr.center(), egui::Align2::CENTER_CENTER, format!("{} \u{b7} {}", s.name, s.kind.label()), egui::FontId::proportional(theme::DASH_CARD_TITLE), m.c.text);
            if tag.is_empty() {
                self.dashboard_ui.rects.push((format!("Slot {}", s.name), sr));
            }
            if resp.clicked() && author {
                acts.push(Act::Item(PageAct::OpenSlot(s.name.clone())));
            }
        }
        let places = match item_rects(page) {
            Ok(p) => p,
            Err(e) => {
                ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, e.to_string(), egui::FontId::proportional(theme::DASH_CARD_TITLE), m.bad);
                return;
            }
        };
        // arrow keys move the selected card of a Free page by 10 units; with Shift they resize it
        if author && tag.is_empty() && page.layout == PageLayout::Free && ui.memory(|mm| mm.focused().is_none()) {
            if let Some(ii) = self.dashboard_ui.selected.clone().and_then(|s| page.items.iter().position(|i| i.id == s)) {
                let (dx, dy, shift) = ui.input(|i| {
                    let k = |key| i.key_pressed(key) as i32 as f64;
                    (k(egui::Key::ArrowRight) - k(egui::Key::ArrowLeft), k(egui::Key::ArrowDown) - k(egui::Key::ArrowUp), i.modifiers.shift)
                });
                if let (true, Some(cur)) = (dx != 0.0 || dy != 0.0, page.items[ii].rect) {
                    let want = drag_rect(cur, if shift { Handle::SE } else { Handle::Move }, dx * SNAP, dy * SNAP, page.height());
                    let new = page.place(ii, want, cur);
                    if new != cur {
                        acts.push(Act::Item(PageAct::SetRect(page.items[ii].id.clone(), new)));
                    }
                }
            }
        }
        for (ii, (item, r)) in page.items.iter().zip(places).enumerate() {
            let rect = egui::Rect::from_min_size(area.min + egui::vec2(r.x as f32 * scale, r.y as f32 * scale), egui::vec2(r.w as f32 * scale, r.h as f32 * scale));
            let look = CardLook { author, selected: self.dashboard_ui.selected.as_deref() == Some(item.id.as_str()), col_w: 0.0, scale, tag };
            self.dash_card(ui, rect, page, ii, item, &look, default_unit, m, acts);
        }
    }

    /// One card: its frame, its head, its body and (Author) its corner handle or the Free page's handles.
    #[allow(clippy::too_many_arguments)]
    fn dash_card(&mut self, ui: &mut egui::Ui, rect: egui::Rect, page: &DashPage, ii: usize, item: &DashItem, look: &CardLook, default_unit: KpiUnit, m: &Mc, acts: &mut Vec<Act>) {
        let c = &m.c;
        let free = page.layout == PageLayout::Free;
        let columns = page.layout == PageLayout::Columns;
        let can_drag = look.author && look.tag.is_empty() && page.slots.is_empty();
        let id = egui::Id::unique(("dash6_card", look.tag, &item.id));
        let resp = ui.interact(rect, id, if can_drag { egui::Sense::click_and_drag() } else { egui::Sense::click() });
        let hovered = ui.rect_contains_pointer(rect) && ui.ctx().layer_id_at(ui.ctx().pointer_hover_pos().unwrap_or_default()).is_none_or(|l| l == ui.layer_id());
        let dragging = self.dashboard_ui.v6.drag.as_ref().is_some_and(|d| d.id == item.id);
        if look.tag.is_empty() {
            if let Some(d) = self.dashboard_ui.v6.drag.as_mut().filter(|d| d.id != item.id) {
                if hovered {
                    d.over = Some(item.id.clone());
                } else if d.over.as_deref() == Some(item.id.as_str()) {
                    d.over = None;
                }
            }
        }
        let drop_target = self.dashboard_ui.v6.drag.as_ref().is_some_and(|d| d.over.as_deref() == Some(item.id.as_str()));
        // the frame
        let p = ui.painter();
        p.add(shadow_sm(m).as_shape(rect, theme::DASH_CARD_RADIUS));
        let border = if (look.selected && look.author) || drop_target { c.accent } else { c.border };
        // a blue design fills its whole card, its title in the design's own ink
        let blue = design_of(item).filter(|u| u.look == LookKind::Blue).map(|u| Palette::of(u.look, m.dark));
        let (fill, title_ink, grip_ink) = blue.map_or((c.surface, c.text, c.muted), |p| (colour(p.bg), colour(p.ink), colour(p.ink)));
        p.rect(rect, theme::DASH_CARD_RADIUS, fill, theme::line(border), egui::StrokeKind::Middle);
        if look.selected && look.author {
            p.rect_stroke(rect.expand(1.0), theme::DASH_CARD_RADIUS + 1.0, egui::Stroke::new(theme::DASH_RING_W, accent_ring(m)), egui::StrokeKind::Middle);
        }
        if drop_target {
            p.rect_stroke(rect.expand(theme::DASH_DRAG_RING * theme::HALF), theme::DASH_CARD_RADIUS, egui::Stroke::new(theme::DASH_DRAG_RING, accent_ring(m)), egui::StrokeKind::Middle);
        }
        if look.tag.is_empty() {
            self.dashboard_ui.rects.push((format!("Item {}", item.id), rect));
        }
        let resolved = self.dash_resolve(item);
        let title = card_title(item, resolved.as_ref().ok(), self.dashboard_ui.items.get(&item.id).and_then(|v| v.data.as_ref()));
        // the head: grip and title on the left, the buttons on the right (shown on hover)
        let inner = rect.shrink(theme::DASH_CARD_PAD);
        let head_h = button_size(ui, "X", true).y;
        let head = egui::Rect::from_min_size(inner.min, egui::vec2(inner.width(), head_h));
        let mut buttons: Vec<(String, &'static str, Look, Act, Option<&'static str>)> = Vec::new();
        let filters_word = if item.immune { words::IMMUNE } else { words::FILTERS };
        // (a slicer is what filters: nothing filters its card)
        let slicer = matches!(item.kind, DashItemKind::Slicer(_));
        if !slicer {
            buttons.push((filters_word.to_string(), "immune", if item.immune { Look::Primary } else { Look::Plain }, Act::ToggleImmune(item.id.clone()), if look.author { None } else { Some(words::READ_ONLY) }));
        }
        buttons.push((theme::ph::ARROWS_OUT_SIMPLE.to_string(), "focus", Look::Plain, Act::Focus(Some(item.id.clone())), None));
        if look.author {
            buttons.push((theme::ph::X.to_string(), "delete", Look::Plain, Act::Delete(item.id.clone()), None));
        }
        let mut right = head.right();
        let mut placed = Vec::new();
        for (label, name, lk, act, off) in buttons.into_iter().rev() {
            let sz = button_size(ui, &label, true);
            let r = egui::Rect::from_min_size(egui::pos2(right - sz.x, head.center().y - sz.y * theme::HALF), sz);
            right = r.left() - theme::DASH_CARD_BTN_GAP;
            placed.push((r, label, name, lk, act, off));
        }
        // the buttons show on hover only; the title gets the whole head until then (the prototype keeps their room while they are
        // invisible, which cuts the title of a narrow card to a letter)
        let title_right = if hovered { right - theme::DASH_CARD_HEAD_GAP } else { head.right() };
        let grip = galley(ui, theme::ph::DOTS_SIX_VERTICAL, theme::DASH_CARD_GRIP, theme::family_semibold(), grip_ink, None);
        let gx = head.left();
        ui.painter().galley(egui::pos2(gx, head.center().y - grip.size().y * theme::HALF), grip.clone(), grip_ink);
        let tx = gx + grip.size().x + theme::DASH_CARD_GRIP_GAP;
        let tg = galley(ui, &title, theme::DASH_CARD_TITLE, theme::family_semibold(), title_ink, Some((title_right - tx).max(1.0)));
        let title_rect = egui::Rect::from_min_size(egui::pos2(tx, head.center().y - tg.size().y * theme::HALF), tg.size());
        ui.painter().galley(title_rect.min, tg, title_ink);
        if look.tag.is_empty() {
            self.dashboard_ui.rects.push((format!("Title {}", item.id), title_rect));
        }
        if hovered && self.dashboard_ui.v6.drag.is_none() {
            for (r, label, name, lk, act, off) in placed {
                // the delete button turns red on hover (`hover:text-red-500`)
                let b = button(ui, r, &label, lk, true, off, m);
                if look.tag.is_empty() {
                    self.dashboard_ui.rects.push((format!("Card {} {}", name, item.id), r));
                }
                if name == "delete" && b.hovered() {
                    ui.painter().rect_filled(r.shrink(1.0), theme::XS_BTN_RADIUS, c.surface);
                    let g = galley(ui, &label, theme::XS_BTN_TEXT, theme::family_medium(), m.bad, None);
                    ui.painter().galley(r.center() - g.size() * theme::HALF, g, m.bad);
                }
                if b.clicked() {
                    acts.push(act);
                }
            }
        }
        // the body
        let body = egui::Rect::from_min_max(egui::pos2(inner.left(), head.bottom() + theme::DASH_CARD_HEAD_GAP), inner.max);
        if body.height() > 1.0 {
            let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
            bui.set_clip_rect(body.intersect(ui.clip_rect()));
            let mut pacts = Vec::new();
            self.dash_item_body(&mut bui, page, item, &resolved, default_unit, look.tag, m, &mut pacts);
            acts.extend(pacts.into_iter().map(Act::Item));
        }
        if dragging {
            // `.dash-card.dragging`: faded, with a dashed accent border
            ui.painter().rect_filled(rect, theme::DASH_CARD_RADIUS, m.canvas.gamma_multiply(1.0 - theme::DASH_DRAG_FADE));
            dashed_rect(ui.painter(), rect, egui::Stroke::new(theme::DASH_HANDLE_STROKE, c.accent));
        }
        // the corner handle (12-column pages) or the eight handles of a selected card (Free pages)
        if look.author && look.tag.is_empty() && columns {
            let hr = egui::Rect::from_min_size(rect.right_bottom() - egui::vec2(theme::DASH_HANDLE_INSET + theme::DASH_HANDLE_BOX, theme::DASH_HANDLE_INSET + theme::DASH_HANDLE_BOX), egui::Vec2::splat(theme::DASH_HANDLE_BOX));
            let h = ui.interact(hr, id.with("resize"), egui::Sense::drag());
            let alpha = if hovered || h.dragged() { 1.0 } else { theme::DASH_HANDLE_REST };
            let svg = egui::Rect::from_min_size(hr.right_bottom() - egui::vec2(theme::DASH_HANDLE_PAD + theme::DASH_HANDLE_SVG, theme::DASH_HANDLE_PAD + theme::DASH_HANDLE_SVG), egui::Vec2::splat(theme::DASH_HANDLE_SVG));
            let k = svg.width() / theme::DASH_HANDLE_SVG;
            let at = |x: f32, y: f32| svg.min + egui::vec2(x * k, y * k);
            let s = egui::Stroke::new(theme::DASH_HANDLE_STROKE, c.accent.gamma_multiply(alpha));
            ui.painter().line_segment([at(9.0, 1.0), at(1.0, 9.0)], s);
            ui.painter().line_segment([at(9.0, 5.0), at(5.0, 9.0)], s);
            self.dashboard_ui.rects.push((format!("Resize {}", item.id), hr));
            let span = cols::span_of(item);
            let h = h.on_hover_cursor(egui::CursorIcon::ResizeNwSe).on_hover_text(format!("{} ({}/12 cols \u{b7} {}px)", words::RESIZE_TIP, span.cols, span.height));
            if h.drag_started() {
                self.dashboard_ui.v6.resize = Some(CardResize { id: item.id.clone(), start: span, total: egui::Vec2::ZERO });
                acts.push(Act::Select(Some(item.id.clone())));
            }
            if h.dragged() {
                if let Some(rz) = self.dashboard_ui.v6.resize.as_mut().filter(|r| r.id == item.id) {
                    rz.total += h.drag_delta();
                    let new = cols::drag_span(rz.start, rz.total.x as f64, rz.total.y as f64, look.col_w as f64);
                    if new != span {
                        acts.push(Act::SetSpan(item.id.clone(), new));
                    }
                }
            }
        } else if look.author && look.tag.is_empty() && free && look.selected {
            for hnd in Handle::ALL {
                let cpt = match hnd {
                    Handle::NW => rect.left_top(),
                    Handle::N => rect.center_top(),
                    Handle::NE => rect.right_top(),
                    Handle::E => rect.right_center(),
                    Handle::SE => rect.right_bottom(),
                    Handle::S => rect.center_bottom(),
                    Handle::SW => rect.left_bottom(),
                    _ => rect.left_center(),
                };
                let hr = egui::Rect::from_center_size(cpt, egui::Vec2::splat(theme::DASH_HANDLE));
                let hresp = ui.interact(hr, id.with(("handle", hnd)), egui::Sense::drag());
                ui.painter().rect(hr, 0.0, c.accent, theme::line(c.surface), egui::StrokeKind::Middle);
                self.dashboard_ui.rects.push((format!("Handle {} {}", item.id, hnd.name()), hr));
                let hresp = hresp.on_hover_cursor(match hnd {
                    Handle::N | Handle::S => egui::CursorIcon::ResizeVertical,
                    Handle::E | Handle::W => egui::CursorIcon::ResizeHorizontal,
                    Handle::NW | Handle::SE => egui::CursorIcon::ResizeNwSe,
                    _ => egui::CursorIcon::ResizeNeSw,
                });
                if let Some(a) = self.free_drag(&hresp, page, ii, hnd, look.scale) {
                    acts.push(Act::Item(a));
                }
            }
        }
        // a drag of the card itself: a Free card moves, a 12-column card is carried to another card's place
        if can_drag && self.dashboard_ui.v6.resize.is_none() {
            if free {
                if let Some(a) = self.free_drag(&resp, page, ii, Handle::Move, look.scale) {
                    acts.push(Act::Item(a));
                }
            } else if resp.drag_started_by(egui::PointerButton::Primary) {
                self.dashboard_ui.v6.drag = Some(CardDrag { id: item.id.clone(), over: None });
            }
        }
        if resp.clicked() {
            acts.push(Act::Select(Some(item.id.clone())));
        }
        if resp.double_clicked() && matches!(item.kind, DashItemKind::Kpi(_)) {
            acts.push(Act::Item(PageAct::ShowRowsKpi(item.id.clone())));
        }
        // a right click opens the card's menu (open its source, remove it); on a table, also over its cells, which take the clicks
        let on_table = matches!(item.kind, DashItemKind::Pivot(_)) && resp.contains_pointer() && ui.input(|i| i.pointer.secondary_clicked());
        if look.tag.is_empty() && (resp.secondary_clicked() || on_table) {
            self.dashboard_ui.ctx_menu = ui.input(|i| i.pointer.interact_pos()).map(|p| (item.id.clone(), p));
            acts.push(Act::Select(Some(item.id.clone())));
        }
    }

    /// What a card shows inside its frame: a KPI's number, a chart, a table, a note or a picture, or why it can't.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dash_item_body(&mut self, child: &mut egui::Ui, page: &DashPage, item: &DashItem, resolved: &Result<Resolved, String>, default_unit: KpiUnit, tag: &str, m: &Mc, acts: &mut Vec<PageAct>) {
        let c = &m.c;
        let body = child.max_rect();
        // a fault on a blue card is written in the card's own ink
        let bad = design_of(item).filter(|u| u.look == LookKind::Blue).map_or(m.bad, |u| colour(Palette::of(u.look, m.dark).ink));
        match &item.kind {
            DashItemKind::Text(t) => {
                let family = if t.bold { theme::family_semibold() } else { egui::FontFamily::Proportional };
                let size = theme::DASH_INSP_TITLE * t.size.units() as f32 / TextSize::Small.units() as f32;
                let mut job = egui::text::LayoutJob::simple(t.text.clone(), egui::FontId::new(size, family), c.text2, body.width());
                job.halign = match t.align {
                    TextAlign::Left => egui::Align::LEFT,
                    TextAlign::Centre => egui::Align::Center,
                    TextAlign::Right => egui::Align::RIGHT,
                };
                for s in &mut job.sections {
                    s.format.line_height = Some(size * theme::DASH_TEXT_LEADING);
                }
                let g = child.fonts_mut(|f| f.layout_job(job));
                let x = match t.align {
                    TextAlign::Left => body.left(),
                    TextAlign::Centre => body.center().x,
                    TextAlign::Right => body.right(),
                };
                child.painter().galley(egui::pos2(x, body.top()), g, c.text2);
                return;
            }
            DashItemKind::Image(_) => {
                self.draw_static_item(child, body, item, 1.0);
                return;
            }
            DashItemKind::Slicer(s) => {
                self.dash_slicer_body(child, page, item, s, tag, m, acts);
                return;
            }
            _ => {}
        }
        let view = self.dashboard_ui.items.get(&item.id).cloned().unwrap_or_default();
        let (not_applied, tabs_ok) = match resolved {
            Ok(res) => (self.dash_picks_for(page, res.data_tab.as_deref(), &item.id).1, true),
            Err(_) => (Vec::new(), false),
        };
        for label in &not_applied {
            child.label(egui::RichText::new(format!("Filter '{}' doesn't apply to this item", label)).size(theme::DASH_KPI_CHIP).color(c.warn));
        }
        let open_rows = tag.is_empty();
        match (resolved, &view.data, &view.error) {
            (Err(e), _, _) => {
                // a card that waits for its measure says what to do, in the muted colour (it is not broken)
                let waits = design_of(item).is_some() && item.source_key().is_none_or(str::is_empty);
                let ink = if waits || matches!(item.kind, DashItemKind::Kpi(_)) { c.muted } else { bad };
                child.add(egui::Label::new(egui::RichText::new(e.clone()).size(theme::DASH_KPI_LINE).color(ink)).wrap());
            }
            (_, _, Some(e)) => {
                child.add(egui::Label::new(egui::RichText::new(format!("Could not be calculated: {}", e)).size(theme::DASH_KPI_LINE).color(bad)).wrap());
            }
            (_, None, None) => {
                if tabs_ok {
                    child.label(egui::RichText::new(words::CALCULATING).size(theme::DASH_KPI_LINE).color(c.muted));
                    crate::ui::motion::draw_skeleton_tile(child, self.settings.reduce_motion);
                }
            }
            (_, Some(ItemData::Problem(p)), _) => {
                child.add(egui::Label::new(egui::RichText::new(p.clone()).size(theme::DASH_KPI_LINE).color(bad)).wrap());
            }
            (Ok(res), Some(ItemData::Chart(data)), _) => {
                let (divisor, decimals, unit) = view.scale.clone().unwrap_or((1.0, 2, String::new()));
                let opts = micro_parquet::charts::layout::LayoutOpts { dark: self.dark_mode, divisor, decimals, unit, bare: true, colours: None };
                let own = page.state.drill_of(&item.id).len();
                if data.spec.has_drill() && open_rows {
                    let mut crumbs = Vec::new();
                    let base = data.spec.depth().saturating_sub(own);
                    if let Some(d) = crate::ui::drill::drill_breadcrumb(child, self.dark_mode, &data.spec, &mut crumbs) {
                        acts.push(PageAct::DrillBack(item.id.clone(), d.saturating_sub(base)));
                    }
                    self.dashboard_ui.rects.extend(crumbs.into_iter().map(|(n, r)| (format!("{} {}", n, item.id), r)));
                    if own > 0 {
                        let b = child.small_button("Back").on_hover_text("Back up one level on this item");
                        self.dashboard_ui.rects.push((format!("Back {}", item.id), b.rect));
                        if b.clicked() {
                            acts.push(PageAct::DrillBack(item.id.clone(), own - 1));
                        }
                    }
                }
                let h = (child.available_height() - theme::SPACE_XS).max(theme::SPACE_L);
                let ctx = crate::ui::chart_render::DrillCtx { kind_ok: data.spec.kind.drill_reason().is_none(), has_drill: data.spec.has_drill(), can_down: data.spec.has_drill() && !data.spec.at_last_level(), next_level: data.spec.drill.get(data.spec.depth() + 1).map(|l| l.name.clone()).unwrap_or_default(), rows_unavailable: None, blocked: None, page: true, click_off: !open_rows };
                let shown = crate::ui::chart_render::show_chart_with(child, egui::Id::unique(("dash_chart", tag, item.id.clone())), data, &opts, Some(h), Some(&ctx));
                match shown.action {
                    Some(crate::ui::chart_render::ChartAction::CrossFilter(mk)) => match CrossPick::from_chart(&data.spec, &mk.category, &item.id, res.data_tab.as_deref()) {
                        Ok(p) => acts.push(PageAct::Cross(p)),
                        Err(e) => acts.push(PageAct::Notice(format!("{:#}", e))),
                    },
                    Some(crate::ui::chart_render::ChartAction::OpenSource) => {
                        if let Some(k) = item.source_key() {
                            acts.push(PageAct::OpenSource(k.to_string()));
                        }
                    }
                    Some(crate::ui::chart_render::ChartAction::ShowRows(mk)) => acts.push(PageAct::ShowRowsMark(item.id.clone(), mk)),
                    Some(crate::ui::chart_render::ChartAction::DrillDown(mk)) => match ChartSpec::refuse_other(&mk.category) {
                        Ok(()) => acts.push(PageAct::DrillDown(item.id.clone(), mk.category)),
                        Err(e) => acts.push(PageAct::Notice(format!("{:#}", e))),
                    },
                    _ => {}
                }
            }
            (_, Some(ItemData::Text(_) | ItemData::Image(_)), _) => {}
            (_, Some(ItemData::Extended(e)), _) => {
                let h = (child.available_height() - theme::SPACE_XS).max(theme::SPACE_L);
                let rect = child.allocate_exact_size(egui::vec2(child.available_width(), h), egui::Sense::hover()).0;
                if let Some(Drawing::G(d)) = &e.own {
                    // what the design says is the card's title: the drawing alone
                    super::gallery_parts::drawing(child, egui::Id::unique(("design_tile", tag, &item.id)), rect, d, self.dark_mode);
                    return;
                }
                match micro_parquet::recipes::draw::on_screen(&child.ctx().clone(), || micro_parquet::charts::extended::extended_layout(e, "", egui::Rect::from_min_size(egui::Pos2::ZERO, rect.size()), self.dark_mode)) {
                    Ok(layout) => crate::ui::chart_render::paint_with_tips(child, egui::Id::unique(("extended_tile", tag, &item.id)), rect, layout),
                    Err(msg) => {
                        child.label(egui::RichText::new(msg).color(bad));
                    }
                }
            }
            (_, Some(ItemData::Kpi(k)), _) => {
                let DashItemKind::Kpi(spec) = &item.kind else { return };
                self.dash_kpi_body(child, spec, k, default_unit, item, tag, m);
            }
            (_, Some(ItemData::Table(t)), _) => {
                let mut rects = std::mem::take(&mut self.dashboard_ui.rects);
                let (picked, cell_hit) = Self::draw_dash_table(child, &format!("{}{}", tag, item.id), t, item.unit.unwrap_or_default(), &mut rects);
                if tag.is_empty() {
                    self.dashboard_ui.rects = rects;
                } else {
                    let keep = self.dashboard_ui.rects.len();
                    rects.truncate(keep);
                    self.dashboard_ui.rects = rects;
                }
                if let (Some((row, column, nested_key)), DashItemKind::Pivot(_)) = (cell_hit, &item.kind) {
                    acts.push(PageAct::ShowRowsCell(item.id.clone(), row, column, nested_key));
                }
                if let Some((level, value)) = picked {
                    if let (Ok(res), DashItemKind::Pivot(_)) = (resolved, &item.kind) {
                        let shown = match &res.source {
                            ItemSource::Protected(h) => h.inner(),
                            s => s.clone(),
                        };
                        if let ItemSource::Pivot { spec, .. } = &shown {
                            match CrossPick::from_pivot(spec, level, &value, &item.id, res.data_tab.as_deref()) {
                                Ok(p) => acts.push(PageAct::Cross(p)),
                                Err(e) => acts.push(PageAct::Notice(format!("{:#}", e))),
                            }
                        }
                    }
                }
            }
        }
    }

    /// A KPI card's body (`renderCardInner`, kpi): the number in 24 px bold mono, the line under it (the change against the card's
    /// comparison, else the period) in the accent colour, and "Immune" when the card is.
    #[allow(clippy::too_many_arguments)]
    fn dash_kpi_body(&mut self, ui: &mut egui::Ui, spec: &KpiSpec, v: &KpiValue, default_unit: KpiUnit, item: &DashItem, tag: &str, m: &Mc) {
        let c = &m.c;
        let kv = view(spec, v, default_unit);
        let body = ui.max_rect();
        let number = match kv.threshold {
            Some(ThresholdColour::Amber) => c.warn,
            Some(ThresholdColour::Red) => m.bad,
            Some(ThresholdColour::Green) => c.accent,
            None => c.text,
        };
        // the number keeps one line: on a card too narrow for it at full size it is drawn smaller, never cut
        let full = galley(ui, &kv.value_text, theme::DASH_KPI_VALUE, theme::family_mono_bold(), number, None);
        let fit = if full.size().x > body.width() { (theme::DASH_KPI_VALUE * body.width() / full.size().x).floor().max(theme::DASH_KPI_VALUE_MIN) } else { theme::DASH_KPI_VALUE };
        let line = if !kv.change_text.is_empty() { format!("{} {}", kv.arrow, kv.change_text).trim().to_string() } else { kv.reason.clone().unwrap_or_else(|| v.period.clone()) };
        // the line goes on to a next line when the card is too narrow for it, as far as the card is tall (v6 U3); all of it is in the tip
        // on a card too short for both, the number is drawn a little smaller, so that a card of the usual size still shows two lines
        let mut job = egui::text::LayoutJob::simple(line.clone(), egui::FontId::new(theme::DASH_KPI_LINE, theme::family_semibold()), c.accent, body.width().max(1.0));
        let one = galley(ui, &line, theme::DASH_KPI_LINE, theme::family_semibold(), c.accent, None);
        let row_h = if one.size().x > body.width() { theme::DASH_KPI_LINE * theme::DASH_KPI_LINE_WRAPPED } else { line_h(theme::DASH_KPI_LINE) };
        for sec in &mut job.sections {
            sec.format.line_height = Some(row_h);
        }
        let place = |size: f32| {
            let vg = galley(ui, &kv.value_text, size, theme::family_mono_bold(), number, (size <= theme::DASH_KPI_VALUE_MIN).then_some(body.width()));
            let mut job = job.clone();
            job.wrap.max_rows = (((body.height() - vg.size().y - theme::DASH_KPI_LINE_TOP) / row_h + 0.01).floor() as usize).max(1);
            let lg = ui.fonts_mut(|f| f.layout_job(job));
            (vg, lg)
        };
        let (mut vg, mut lg) = place(fit);
        let mut size = fit;
        while lg.elided && size - 1.0 >= theme::DASH_KPI_VALUE_SMALL {
            size -= 1.0;
            (vg, lg) = place(size);
        }
        let cut = lg.elided;
        let total = vg.size().y + theme::DASH_KPI_LINE_TOP + lg.size().y;
        // `flex flex-col justify-center h-full`
        let y = body.top() + ((body.height() - total) * theme::HALF).max(0.0);
        let vr = egui::Rect::from_min_size(egui::pos2(body.left(), y), vg.size());
        ui.painter().galley(vr.min, vg, number);
        if tag.is_empty() {
            self.dashboard_ui.rects.push((format!("KPI value {}", item.id), vr));
        }
        let ly = vr.bottom() + theme::DASH_KPI_LINE_TOP;
        // the Immune chip follows the last words
        let lw = lg.rows.last().map_or(0.0, |r| r.size.x);
        let lh = lg.size().y;
        let last_y = lg.rows.last().map_or(lh * theme::HALF, |r| r.pos.y + r.size.y * theme::HALF);
        let line_r = egui::Rect::from_min_size(egui::pos2(body.left(), ly), lg.size());
        ui.painter().galley(line_r.min, lg, c.accent);
        if tag.is_empty() {
            self.dashboard_ui.rects.push((format!("KPI line {}", item.id), line_r));
        }
        if item.immune {
            let cg = galley(ui, words::IMMUNE, theme::DASH_KPI_CHIP, egui::FontFamily::Proportional, c.text, None);
            let x = body.left() + lw + if lw > 0.0 { theme::DASH_KPI_LINE_GAP } else { 0.0 };
            let w = cg.size().x + 2.0 * theme::DASH_KPI_CHIP_PAD_X;
            // no room beside the words: at the right end of the number's line
            let (x, mid) = if x + w <= body.right() { (x, ly + last_y) } else { ((body.right() - w).max(body.left()), vr.center().y) };
            let cr = egui::Rect::from_min_size(egui::pos2(x, mid - cg.size().y * theme::HALF), cg.size() + egui::vec2(2.0 * theme::DASH_KPI_CHIP_PAD_X, 0.0));
            ui.painter().rect_filled(cr, theme::DASH_KPI_CHIP_RADIUS, c.elevated);
            ui.painter().galley(egui::pos2(cr.left() + theme::DASH_KPI_CHIP_PAD_X, cr.top()), cg, c.text);
        }
        let card = egui::Rect::from_min_max(vr.min, egui::pos2(body.right(), ly + lh));
        ui.interact(card, egui::Id::unique(("kpi_rows_hint", tag, &item.id)), egui::Sense::hover()).on_hover_text([kv.alt.as_str(), if cut { &line } else { "" }, words::KPI_ROWS_TIP].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"));
    }

    /// Focus mode: the one card, large, with "← Back to Dashboard".
    #[allow(clippy::too_many_arguments)]
    fn dash_focus(&mut self, ui: &mut egui::Ui, area: egui::Rect, page: &DashPage, item: &DashItem, default_unit: KpiUnit, m: &Mc, acts: &mut Vec<Act>) {
        let c = &m.c;
        let pad = theme::DASH_CANVAS_PAD;
        let w = (area.width() - 2.0 * pad).min(grid_max_w(page)).max(1.0);
        let resolved = self.dash_resolve(item);
        let title = card_title(item, resolved.as_ref().ok(), self.dashboard_ui.items.get(&item.id).and_then(|v| v.data.as_ref()));
        let back_sz = button_size(ui, words::BACK, true);
        let tg = galley(ui, &title, theme::DASH_FOCUS_TITLE, theme::family_semibold(), c.text, Some((w - 2.0 * theme::DASH_FOCUS_PAD - back_sz.x - 80.0).max(1.0)));
        let head_h = tg.size().y.max(back_sz.y);
        let h = 2.0 * theme::DASH_FOCUS_PAD + head_h + theme::DASH_FOCUS_HEAD_PAD + 1.0 + theme::DASH_FOCUS_HEAD_GAP + theme::DASH_FOCUS_BODY_H;
        let card = egui::Rect::from_min_size(egui::pos2(area.center().x - w * theme::HALF, area.top() + pad), egui::vec2(w, h));
        ui.painter().add(m.shadow_md.as_shape(card, theme::DASH_CARD_RADIUS));
        ui.painter().rect(card, theme::DASH_CARD_RADIUS, c.surface, theme::line(c.border), egui::StrokeKind::Middle);
        let inner = card.shrink(theme::DASH_FOCUS_PAD);
        let head = egui::Rect::from_min_size(inner.min, egui::vec2(inner.width(), head_h));
        let tw = tg.size().x;
        ui.painter().galley(egui::pos2(head.left(), head.center().y - tg.size().y * theme::HALF), tg, c.text);
        let fg = galley(ui, words::FOCUS_TAG, theme::DASH_FOCUS_TAG, egui::FontFamily::Proportional, c.accent, None);
        ui.painter().galley(egui::pos2(head.left() + tw + theme::DASH_FOCUS_TAG_GAP, head.center().y - fg.size().y * theme::HALF), fg, c.accent);
        let br = egui::Rect::from_min_size(egui::pos2(head.right() - back_sz.x, head.center().y - back_sz.y * theme::HALF), back_sz);
        self.dashboard_ui.rects.push(("Focus back".into(), br));
        if button(ui, br, words::BACK, Look::Plain, true, None, m).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            acts.push(Act::Focus(None));
        }
        let line_y = head.bottom() + theme::DASH_FOCUS_HEAD_PAD + 0.5;
        ui.painter().hline(inner.x_range(), line_y, theme::line(c.border));
        let body = egui::Rect::from_min_size(egui::pos2(inner.left(), line_y + 0.5 + theme::DASH_FOCUS_HEAD_GAP), egui::vec2(inner.width(), theme::DASH_FOCUS_BODY_H));
        self.dashboard_ui.rects.push(("Focus body".into(), body));
        let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        bui.set_clip_rect(body.intersect(ui.clip_rect()));
        let mut pacts = Vec::new();
        self.dash_item_body(&mut bui, page, item, &resolved, default_unit, "focus", m, &mut pacts);
        acts.extend(pacts.into_iter().map(Act::Item));
    }

    /// Present mode (`openPresentMode`): the page over the whole window, under a 42 px bar with the title and "Exit Present (ESC)".
    pub(crate) fn dash_present(&mut self, ctx: &egui::Context, page: &DashPage, default_unit: KpiUnit, acts: &mut Vec<Act>) {
        let m = colours(self.dark_mode);
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("dash6_present")).order(egui::Order::Foreground).fade_in(false).fixed_pos(screen.min).show(ctx, |ui| {
            ui.set_min_size(screen.size());
            let c = &m.c;
            ui.painter().rect_filled(screen, 0.0, m.canvas);
            let bar = egui::Rect::from_min_size(screen.min, egui::vec2(screen.width(), theme::DASH_BAR_H));
            ui.painter().rect_filled(bar, 0.0, c.surface);
            ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, theme::line(c.border));
            let title = format!("{} {} \u{b7} {}", micro_parquet::edition::APP_NAME, words::PRESENT_MODE, self.project.name);
            let g = galley(ui, &title, theme::DASH_PRESENT_TITLE, theme::family_semibold(), c.accent, Some(bar.width() * theme::HALF));
            ui.painter().galley(egui::pos2(bar.left() + theme::DASH_PRESENT_BAR_PAD_X, bar.center().y - g.size().y * theme::HALF), g, c.accent);
            let sz = button_size(ui, words::EXIT_PRESENT, true);
            let r = egui::Rect::from_min_size(egui::pos2(bar.right() - theme::DASH_PRESENT_BAR_PAD_X - sz.x, bar.center().y - sz.y * theme::HALF), sz);
            self.dashboard_ui.rects.push(("Exit present".into(), r));
            if button(ui, r, words::EXIT_PRESENT, Look::Plain, true, None, &m).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                acts.push(Act::Present(false));
            }
            let area = egui::Rect::from_min_max(egui::pos2(screen.left(), bar.bottom()), screen.max);
            self.dashboard_ui.rects.push(("Present page".into(), area));
            self.dash_canvas(ui, area, page, default_unit, false, "present", acts);
        });
    }
}
