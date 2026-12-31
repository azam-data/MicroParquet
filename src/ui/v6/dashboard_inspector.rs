//! v6 B1: the Dashboard studio's Card Inspector (Author mode), as the prototype draws it: "Card Inspector" with the card's size, the
//! card's title, its width in grid columns and its height in pixels (12-column pages), "Immune to Cross-Filtering", what the card's
//! kind needs (a note's text, a picture, a table's unit, a KPI card's way to its editor), and "Add Dashboard Card".

use super::dashboard::{words as dw, Act};
use super::dashboard_menus::{FilterDraft, Menu};
use super::measures::text_box;
use super::model::{button, button_size, caps, galley, line_h, Look, Mc};
use crate::ui::prelude::*;
use micro_parquet::dash_columns::{self as cols, CardSpan};
use micro_parquet::dashboard::*;
use micro_parquet::kpi::KpiSpec;

/// The wording of the inspector, in one place (the prototype's words).
pub mod words {
    pub const TITLE: &str = "Card Inspector";
    pub const CARD_TITLE: &str = "Card Title";
    pub const WIDTH: &str = "Width (Grid Columns)";
    pub const HEIGHT: &str = "Height (Pixels)";
    pub const IMMUNE: &str = "Immune to Cross-Filtering";
    pub const ADD: &str = "Add Dashboard Card";
    pub const ADD_KPI: &str = "+ KPI Metric Card";
    pub const ADD_QUICK: &str = "+ KPI from a column\u{2026}";
    pub const ADD_PICTURE: &str = "+ Picture";
    pub const ADD_BAR: &str = "+ Bar Chart Card";
    /// Not in the prototype (it has no pivot card): the owner asked for a way to place a pivot from the Dashboard (22 Dec).
    pub const ADD_PIVOT: &str = "+ Pivot Table Card";
    pub const ADD_NOTE: &str = "+ Dynamic Narrative Card";
    pub const NOTE: &str = "Narrative";
    pub const BOLD: &str = "Bold";
    pub const EDIT_KPI: &str = "Edit this card on the KPIs page";
    pub const KPI_NOTE: &str = "The measure, comparison, target and bands of a KPI card are set on the KPIs page.";
    pub const CHANGE_PICTURE: &str = "Change picture\u{2026}";
    pub const UNIT: &str = "Unit for money columns";
    pub const GRID_SIZE: &str = "The page's grid gives every card the same size. Pick 12-column grid in the layout to size cards one by one.";
    pub const FREE_SIZE: &str = "Drag the card's edges on the page to size it.";
    pub const NO_CARD: &str = "No card on this page yet.";
}

impl MicroParquetApp {
    /// The inspector, in `side`.
    pub(crate) fn dash_inspector(&mut self, ui: &mut egui::Ui, side: egui::Rect, page: &DashPage, item: Option<&DashItem>, m: &Mc, acts: &mut Vec<Act>) {
        let c = &m.c;
        ui.painter().rect_filled(side, 0.0, c.surface);
        ui.painter().vline(side.left() + 0.5, side.y_range(), theme::line(c.border));
        self.dashboard_ui.rects.push(("Card inspector".into(), side));
        let inner = side.shrink(theme::DASH_INSP_PAD);
        // the scroll bar runs in the padding beside the fields, not over them
        let scroll = egui::Rect::from_min_max(inner.min, egui::pos2(side.right(), inner.bottom()));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(scroll).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(side.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("dash6_insp").auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let w = inner.width();
            ui.set_max_width(w);
            // the head
            let tg = galley(ui, words::TITLE, theme::DASH_INSP_TITLE, theme::family_semibold(), c.text, None);
            let size_text = match (item, page.layout) {
                (Some(it), PageLayout::Columns) => {
                    let s = cols::span_of(it);
                    format!("{}/{} \u{b7} {}px", s.cols, cols::COLUMNS, s.height)
                }
                (Some(_), l) => super::dashboard::layout_word(l),
                (None, _) => String::new(),
            };
            let sg = galley(ui, &size_text, theme::DASH_INSP_SIZE, super::model::mono(), c.accent, None);
            let head_h = tg.size().y.max(sg.size().y) + theme::DASH_INSP_HEAD_PAD + 1.0;
            let (hr, _) = ui.allocate_exact_size(egui::vec2(w, head_h), egui::Sense::hover());
            ui.painter().galley(hr.min, tg.clone(), c.text);
            ui.painter().galley(egui::pos2(hr.right() - sg.size().x, hr.top() + (tg.size().y - sg.size().y) * theme::HALF), sg, c.accent);
            ui.painter().hline(hr.x_range(), hr.bottom() - 0.5, theme::line(c.border));
            ui.add_space(theme::DASH_INSP_GAP);
            if let Some(it) = item {
                self.dash_inspect_card(ui, w, page, it, m, acts);
            } else {
                let g = super::kpis_inspector::galley_wrapped(ui, words::NO_CARD, theme::DASH_INSP_SLIDER_TEXT, c.muted, w);
                let (r, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
                ui.painter().galley(r.min, g, c.muted);
                ui.add_space(theme::DASH_INSP_GAP);
            }
            // Add Dashboard Card
            let (lr, _) = ui.allocate_exact_size(egui::vec2(w, theme::DASH_ADD_PAD_TOP + 1.0), egui::Sense::hover());
            ui.painter().hline(lr.x_range(), lr.top() + 0.5, theme::line(c.border));
            let hg = caps(ui, words::ADD, theme::DASH_INSP_LABEL, c.muted);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, hg.size().y), egui::Sense::hover());
            ui.painter().galley(r.min, hg, c.muted);
            ui.add_space(theme::DASH_INSP_LABEL_GAP + theme::DASH_ADD_GAP);
            let bh = button_size(ui, "X", true).y;
            for (label, act) in [
                (words::ADD_KPI, Act::Add(DashItemKind::Kpi(KpiSpec { title: dw::NEW_KPI.into(), ..Default::default() }))),
                (words::ADD_QUICK, Act::QuickKpi),
                (words::ADD_PICTURE, Act::Picture(None)),
                (words::ADD_BAR, Act::OpenMenu(Menu::AddVisual { pivots: false }, egui::Rect::NOTHING)),
                (words::ADD_PIVOT, Act::OpenMenu(Menu::AddVisual { pivots: true }, egui::Rect::NOTHING)),
                (super::dashboard_slicer::words::ADD, Act::OpenMenu(Menu::AddFilter(FilterDraft::card()), egui::Rect::NOTHING)),
                (words::ADD_NOTE, Act::Add(DashItemKind::Text(TextSpec { text: dw::NEW_NOTE.into(), size: TextSize::Small, ..Default::default() }))),
            ] {
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, bh), egui::Sense::hover());
                self.dashboard_ui.rects.push((label.to_string(), r));
                if left_button(ui, r, label, m).clicked() {
                    acts.push(match act {
                        Act::OpenMenu(menu, _) => Act::OpenMenu(menu, r),
                        a => a,
                    });
                }
                ui.add_space(theme::DASH_ADD_GAP);
            }
        });
    }

    /// The selected card's settings.
    fn dash_inspect_card(&mut self, ui: &mut egui::Ui, w: f32, page: &DashPage, it: &DashItem, m: &Mc, acts: &mut Vec<Act>) {
        let c = &m.c;
        let label = |ui: &mut egui::Ui, text: &str| {
            let g = caps(ui, text, theme::DASH_INSP_LABEL, c.muted);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, g.size().y), egui::Sense::hover());
            ui.painter().galley(r.min, g, c.muted);
            ui.add_space(theme::DASH_INSP_LABEL_GAP);
        };
        // the title
        label(ui, words::CARD_TITLE);
        // the title the card shows (its own, else its source's name)
        let mut title = super::dashboard_canvas::card_title(it, self.dash_resolve(it).ok().as_ref(), self.dashboard_ui.items.get(&it.id).and_then(|v| v.data.as_ref()));
        let before = title.clone();
        let fh = line_h(theme::DASH_INSP_TEXT) + 2.0 * theme::DASH_INSP_INPUT_PAD.y + 2.0;
        let (r, _) = ui.allocate_exact_size(egui::vec2(w, fh), egui::Sense::hover());
        text_box(ui, r, egui::Id::unique(("dash6_title", &it.id)), &mut title, theme::DASH_INSP_TEXT, theme::DASH_INSP_INPUT_PAD, egui::FontFamily::Proportional, "", true, m);
        self.dashboard_ui.rects.push(("Item title".into(), r));
        if title != before {
            acts.push(Act::Title(it.id.clone(), title));
        }
        ui.add_space(theme::DASH_INSP_GAP);
        // the size
        match page.layout {
            PageLayout::Columns => {
                let span = cols::span_of(it);
                if let Some(v) = slider(ui, w, "dash6_w", words::WIDTH, &format!("{} / {}", span.cols, cols::COLUMNS), span.cols as f32, cols::MIN_COLS as f32, cols::COLUMNS as f32, 1.0, m, &mut self.dashboard_ui.rects) {
                    acts.push(Act::SetSpan(it.id.clone(), CardSpan { cols: v as u8, ..span }));
                }
                ui.add_space(theme::DASH_INSP_GAP);
                let hmax = cols::SLIDER_MAX_HEIGHT.max(span.height);
                if let Some(v) = slider(ui, w, "dash6_h", words::HEIGHT, &format!("{}px", span.height), span.height as f32, cols::MIN_HEIGHT as f32, hmax as f32, cols::SLIDER_STEP as f32, m, &mut self.dashboard_ui.rects) {
                    acts.push(Act::SetSpan(it.id.clone(), CardSpan { height: v as u16, ..span }));
                }
            }
            l => {
                let text = if l == PageLayout::Free { words::FREE_SIZE } else { words::GRID_SIZE };
                let g = super::kpis_inspector::galley_wrapped(ui, text, theme::DASH_INSP_SLIDER_TEXT, c.muted, w);
                let (r, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
                ui.painter().galley(r.min, g, c.muted);
            }
        }
        ui.add_space(theme::DASH_INSP_GAP);
        if let DashItemKind::Slicer(s) = &it.kind {
            // (a slicer is what filters: it has no "Immune" of its own)
            self.slicer_inspect(ui, w, page, it, s, m, acts);
            return;
        }
        // Immune to Cross-Filtering
        let g = galley(ui, words::IMMUNE, theme::DASH_IMMUNE_TEXT, theme::family_medium(), c.text, None);
        let bh = g.size().y.max(theme::DASH_CHECK) + 2.0 * theme::DASH_IMMUNE_PAD + 2.0;
        let (br, _) = ui.allocate_exact_size(egui::vec2(w, bh), egui::Sense::hover());
        ui.painter().rect(br, theme::DASH_IMMUNE_RADIUS, c.elevated, theme::line(c.border), egui::StrokeKind::Middle);
        let cb = egui::Rect::from_min_size(egui::pos2(br.left() + 1.0 + theme::DASH_IMMUNE_PAD, br.center().y - theme::DASH_CHECK * theme::HALF), egui::Vec2::splat(theme::DASH_CHECK));
        check(ui, cb, it.immune, m);
        let tr = egui::Rect::from_min_size(egui::pos2(cb.right() + theme::DASH_IMMUNE_GAP, br.center().y - g.size().y * theme::HALF), g.size());
        ui.painter().galley(tr.min, g, c.text);
        let hit = cb.union(tr);
        self.dashboard_ui.rects.push(("Immune".into(), hit));
        if ui.interact(hit, egui::Id::unique(("dash6_immune", &it.id)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            acts.push(Act::ToggleImmune(it.id.clone()));
        }
        ui.add_space(theme::DASH_INSP_GAP);
        // what the kind needs
        match &it.kind {
            DashItemKind::Text(t) => {
                label(ui, words::NOTE);
                let mut spec = t.clone();
                let rows_h = theme::DASH_TEXTAREA_ROWS as f32 * line_h(theme::DASH_TEXTAREA_TEXT) + 2.0 * theme::DASH_TEXTAREA_PAD + 2.0;
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, rows_h), egui::Sense::hover());
                ui.painter().rect(r, theme::DASH_INSP_INPUT_RADIUS, c.surface, theme::line(c.border), egui::StrokeKind::Middle);
                let te = egui::TextEdit::multiline(&mut spec.text).id(egui::Id::unique(("dash6_text", &it.id))).font(egui::FontId::new(theme::DASH_TEXTAREA_TEXT, super::model::mono())).text_color(c.text).frame(egui::Frame::NONE).margin(egui::epaint::MarginF32::same(theme::DASH_TEXTAREA_PAD)).desired_width(r.width() - 2.0 * theme::DASH_TEXTAREA_PAD - 2.0);
                ui.put(r.shrink(1.0), te);
                self.dashboard_ui.rects.push(("Text content".into(), r));
                ui.add_space(theme::DASH_INSP_LABEL_GAP * 2.0);
                let sh = super::top_bar::seg_height();
                let (row, _) = ui.allocate_exact_size(egui::vec2(w, sh), egui::Sense::hover());
                let sizes: Vec<(&str, bool)> = TextSize::ALL.iter().map(|z| (z.label(), *z == spec.size)).collect();
                let sw = super::top_bar::seg_width(ui, &sizes.iter().map(|(l, _)| *l).collect::<Vec<_>>()).min(w);
                self.dashboard_ui.rects.push(("Text size".into(), egui::Rect::from_min_size(row.min, egui::vec2(sw, sh))));
                if let Some(i) = super::top_bar::seg(ui, "dash6_text_size", egui::Rect::from_min_size(row.min, egui::vec2(sw, sh)), &sizes, "", c) {
                    if let Some(z) = TextSize::ALL.get(i) {
                        spec.size = *z;
                    }
                }
                let bw = button_size(ui, words::BOLD, true);
                let br = egui::Rect::from_min_size(egui::pos2(row.right() - bw.x, row.center().y - bw.y * theme::HALF), bw);
                if button(ui, br, words::BOLD, if spec.bold { Look::Primary } else { Look::Plain }, true, None, m).clicked() {
                    spec.bold = !spec.bold;
                }
                self.dashboard_ui.rects.push(("Text bold".into(), br));
                ui.add_space(theme::DASH_INSP_LABEL_GAP * 2.0);
                let (row, _) = ui.allocate_exact_size(egui::vec2(w, sh), egui::Sense::hover());
                let aligns = [("Left", TextAlign::Left), ("Centre", TextAlign::Centre), ("Right", TextAlign::Right)];
                let segs: Vec<(&str, bool)> = aligns.iter().map(|(n, a)| (*n, *a == spec.align)).collect();
                let aw = super::top_bar::seg_width(ui, &["Left", "Centre", "Right"]).min(w);
                self.dashboard_ui.rects.push(("Text align".into(), egui::Rect::from_min_size(row.min, egui::vec2(aw, sh))));
                if let Some(i) = super::top_bar::seg(ui, "dash6_text_align", egui::Rect::from_min_size(row.min, egui::vec2(aw, sh)), &segs, "", c) {
                    if let Some((_, a)) = aligns.get(i) {
                        spec.align = *a;
                    }
                }
                if &spec != t {
                    acts.push(Act::Text(it.id.clone(), spec));
                }
                ui.add_space(theme::DASH_INSP_GAP);
            }
            DashItemKind::Image(im) => {
                let g = galley(ui, &format!("{} \u{d7} {} px", im.w, im.h), theme::DASH_INSP_SLIDER_TEXT, egui::FontFamily::Proportional, c.muted, None);
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, g.size().y), egui::Sense::hover());
                ui.painter().galley(r.min, g, c.muted);
                ui.add_space(theme::DASH_INSP_LABEL_GAP * 2.0);
                let bh = button_size(ui, "X", true).y;
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, bh), egui::Sense::hover());
                self.dashboard_ui.rects.push(("Change picture".into(), r));
                if left_button(ui, r, words::CHANGE_PICTURE, m).clicked() {
                    acts.push(Act::Picture(Some(it.id.clone())));
                }
                ui.add_space(theme::DASH_INSP_GAP);
            }
            DashItemKind::Kpi(_) => {
                let g = super::kpis_inspector::galley_wrapped(ui, words::KPI_NOTE, theme::DASH_INSP_SLIDER_TEXT, c.muted, w);
                let (r, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
                ui.painter().galley(r.min, g, c.muted);
                ui.add_space(theme::DASH_INSP_LABEL_GAP * 2.0);
                let bh = button_size(ui, "X", true).y;
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, bh), egui::Sense::hover());
                self.dashboard_ui.rects.push(("Edit KPI".into(), r));
                if left_button(ui, r, words::EDIT_KPI, m).clicked() {
                    acts.push(Act::EditKpi(it.id.clone()));
                }
                ui.add_space(theme::DASH_INSP_GAP);
            }
            DashItemKind::Pivot(_) => {
                label(ui, words::UNIT);
                let cur = it.unit.unwrap_or_default();
                let items: Vec<(ItemUnit, String)> = ItemUnit::ALL.iter().map(|u| (*u, u.label().to_string())).collect();
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, fh), egui::Sense::hover());
                if let Some(u) = super::visuals::select(ui, "dash6_unit", r, cur.label(), &items, &cur, theme::DASH_INSP_TEXT, theme::DASH_INSP_INPUT_PAD, None, m) {
                    acts.push(Act::Unit(it.id.clone(), if u == ItemUnit::default() { None } else { Some(u) }));
                }
                self.dashboard_ui.rects.push(("Item unit".into(), r));
                ui.add_space(theme::DASH_INSP_GAP);
            }
            DashItemKind::Extended(chart) if chart.design.is_some() => {
                let bh = button_size(ui, "X", true).y;
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, bh), egui::Sense::hover());
                self.dashboard_ui.rects.push(("Change design".into(), r));
                if left_button(ui, r, super::design_view::words::CHANGE, m).clicked() {
                    acts.push(Act::ChangeDesign(it.id.clone()));
                }
                ui.add_space(theme::DASH_INSP_GAP);
                if !chart.tab.is_empty() {
                    let mut rects = std::mem::take(&mut self.dashboard_ui.rects);
                    if let Some(u) = self.design_side(ui, chart, m, &mut rects) {
                        acts.push(Act::Design(it.id.clone(), u));
                    }
                    self.dashboard_ui.rects = rects;
                    ui.add_space(theme::DASH_INSP_GAP);
                }
            }
            _ => {}
        }
    }
}

/// A `pv-btn-xs w-full justify-start`: the words on the left.
fn left_button(ui: &mut egui::Ui, r: egui::Rect, label: &str, m: &Mc) -> egui::Response {
    let c = &m.c;
    let resp = ui.interact(r, egui::Id::unique(("dash6_left_btn", label, r.min.y as i32)), egui::Sense::click());
    let hot = resp.hovered();
    ui.painter().rect(r, theme::XS_BTN_RADIUS, if hot { c.hover } else { c.surface }, theme::line(if hot { c.border_strong } else { c.border }), egui::StrokeKind::Middle);
    let g = galley(ui, label, theme::XS_BTN_TEXT, theme::family_medium(), c.text, Some(r.width() - 2.0 * theme::XS_BTN_PAD.x - 2.0));
    ui.painter().galley(egui::pos2(r.left() + 1.0 + theme::XS_BTN_PAD.x, r.center().y - g.size().y * theme::HALF), g, c.text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Chrome's checkbox in the accent colour (`accent-color`).
pub(crate) fn check(ui: &egui::Ui, r: egui::Rect, on: bool, m: &Mc) {
    let c = &m.c;
    if on {
        ui.painter().rect_filled(r, theme::DASH_CHECK_RADIUS, c.accent);
        let s = egui::Stroke::new(theme::DASH_HANDLE_STROKE, m.on_brand);
        let at = |x: f32, y: f32| r.min + egui::vec2(x * r.width(), y * r.height());
        ui.painter().line_segment([at(0.25, 0.52), at(0.43, 0.7)], s);
        ui.painter().line_segment([at(0.43, 0.7), at(0.77, 0.32)], s);
    } else {
        ui.painter().rect(r, theme::DASH_CHECK_RADIUS, c.surface, theme::line(c.border_strong), egui::StrokeKind::Middle);
    }
}

/// A labelled range (`flex justify-between text-[11px] mb-1` over `<input type="range" class="w-full accent-[var(--accent)]">`): the
/// label in muted semibold, the value in bold mono, the track and thumb. Returns the new value while it is dragged or clicked.
#[allow(clippy::too_many_arguments)]
pub(crate) fn slider(ui: &mut egui::Ui, w: f32, id: &str, label: &str, value_text: &str, value: f32, min: f32, max: f32, step: f32, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> Option<f32> {
    let c = &m.c;
    let lg = galley(ui, label, theme::DASH_INSP_SLIDER_TEXT, theme::family_semibold(), c.muted, None);
    let vg = galley(ui, value_text, theme::DASH_INSP_SLIDER_TEXT, theme::family_mono_semibold(), c.text, None);
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, line_h(theme::DASH_INSP_SLIDER_TEXT)), egui::Sense::hover());
    ui.painter().galley(egui::pos2(r.left(), r.center().y - lg.size().y * theme::HALF), lg, c.muted);
    ui.painter().galley(egui::pos2(r.right() - vg.size().x, r.center().y - vg.size().y * theme::HALF), vg, c.text);
    ui.add_space(theme::DASH_INSP_LABEL_GAP);
    let (sr, resp) = ui.allocate_exact_size(egui::vec2(w, theme::DASH_SLIDER_H), egui::Sense::click_and_drag());
    rects.push((label.to_string(), sr));
    let half = theme::DASH_SLIDER_THUMB * theme::HALF;
    let x0 = sr.left() + half;
    let x1 = sr.right() - half;
    let t = if max > min { ((value - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
    let tx = x0 + t * (x1 - x0);
    let track = egui::Rect::from_min_max(egui::pos2(sr.left(), sr.center().y - theme::DASH_SLIDER_TRACK * theme::HALF), egui::pos2(sr.right(), sr.center().y + theme::DASH_SLIDER_TRACK * theme::HALF));
    ui.painter().rect(track, theme::DASH_SLIDER_TRACK * theme::HALF, c.elevated, theme::line(c.border_strong), egui::StrokeKind::Middle);
    let filled = egui::Rect::from_min_max(track.min, egui::pos2(tx, track.bottom()));
    ui.painter().rect_filled(filled, theme::DASH_SLIDER_TRACK * theme::HALF, c.accent);
    ui.painter().circle_filled(egui::pos2(tx, sr.center().y), half, c.accent);
    let _ = id;
    if resp.dragged() || resp.clicked() {
        let px = resp.interact_pointer_pos()?.x;
        let t = ((px - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
        let v = min + ((t * (max - min)) / step).round() * step;
        let v = v.clamp(min, max);
        if (v - value).abs() > f32::EPSILON {
            return Some(v);
        }
    }
    None
}
