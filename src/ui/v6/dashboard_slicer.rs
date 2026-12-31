//! Slicer cards of the Dashboard page: one of the page's filters as a card, the way Power BI shows it. A list, a dropdown or buttons for
//! values; two ends and a slider for a range of numbers or dates. The card holds no pick of its own: a click changes the page's pick
//! (`PageAct::SetPick`), which the pills, the bookmarks and the exports read too, so it works in Viewer mode as the pills do.
//!
//! The prototype has slicers as pills in the top bar only, so these cards take the studio's own sizes and colours (docs/v6-slicers-decisions.md).

use super::dashboard::{select_box, select_h, words as dw, Act};
use super::dashboard_inspector::check;
use super::measures::text_box;
use super::model::{galley, line_h, Mc};
use crate::ui::dashboard::{FilterValues, PageAct};
use crate::ui::prelude::*;
use micro_parquet::dashboard::*;
use micro_parquet::slicers::{self, SlicerKind, SlicerLook, SlicerSpec};

/// The wording of the slicer cards, in one place.
pub mod words {
    pub const ADD: &str = "+ Slicer Card";
    pub const SHOW_AS: &str = "Show as";
    pub const IN_BAR: &str = "Top bar";
    pub const RANGE: &str = "Range";
    pub const STYLE: &str = "Slicer style";
    pub const SEVERAL: &str = "Pick several values";
    pub const FROM: &str = "From";
    pub const TO: &str = "To";
    pub const CLEAR_TIP: &str = "Clear slicer";
    pub const SEARCH: &str = "Search\u{2026}";
    pub const NO_VALUES: &str = "This column has no values.";
    pub const READING: &str = "Reading the values\u{2026}";
    pub const GONE: &str = "The slicer behind this card is no longer on the page. Delete the card.";
    pub const NO_RANGE: &str = "Only a number or date column can be a range.";
    pub const RANGE_IN_FILE: &str = "A web page file (HTML) keeps the range as it is set when you export.";

    /// "10 to 300 in the data".
    pub fn in_data(range: &str) -> String {
        format!("{range} in the data")
    }

    /// A value picked before that the table no longer has.
    pub fn not_in_data(v: &str) -> String {
        format!("{v} (not in data)")
    }

    pub fn first_only(n: usize) -> String {
        format!("Only the first {n} values are listed.")
    }

    /// "Customers › Region".
    pub fn reads(table: &str, field: &str) -> String {
        format!("Reads {table} \u{203a} {field}")
    }
}

/// Where a new slicer goes: a pill in the top bar, or a card of one of the looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShowAs {
    #[default]
    Bar,
    Card(SlicerLook),
    Range,
}

impl ShowAs {
    pub const ALL: [ShowAs; 5] = [ShowAs::Bar, ShowAs::Card(SlicerLook::List), ShowAs::Card(SlicerLook::Dropdown), ShowAs::Card(SlicerLook::Buttons), ShowAs::Range];

    pub fn label(self) -> &'static str {
        match self {
            ShowAs::Bar => words::IN_BAR,
            ShowAs::Card(l) => l.label(),
            ShowAs::Range => words::RANGE,
        }
    }

    /// The look of its card; `None` for a pill.
    pub fn look(self) -> Option<SlicerLook> {
        match self {
            ShowAs::Bar => None,
            ShowAs::Card(l) => Some(l),
            ShowAs::Range => Some(SlicerLook::List),
        }
    }

    /// The size its card starts with on a 12-column page.
    pub fn span(self) -> micro_parquet::dash_columns::CardSpan {
        let height = match self {
            ShowAs::Card(SlicerLook::Dropdown) => theme::DASH_SLICER_H_DROPDOWN,
            ShowAs::Card(SlicerLook::Buttons) => theme::DASH_SLICER_H_BUTTONS,
            ShowAs::Range => theme::DASH_SLICER_H_RANGE,
            _ => theme::DASH_SLICER_H_LIST,
        };
        micro_parquet::dash_columns::CardSpan { cols: micro_parquet::dash_columns::MIN_COLS, height }
    }
}

/// The page's pick after a click on `v`: added to or taken from several, or the one value (a second click on it is "All").
pub(crate) fn toggled(multi: bool, pick: &[String], v: &str) -> Option<Vec<String>> {
    let has = pick.iter().any(|p| p == v);
    let new: Vec<String> = match (multi, has) {
        (true, true) => pick.iter().filter(|p| *p != v).cloned().collect(),
        (true, false) => pick.iter().cloned().chain([v.to_string()]).collect(),
        (false, true) => Vec::new(),
        (false, false) => vec![v.to_string()],
    };
    (!new.is_empty()).then_some(new)
}

/// The values to list: the data's, then those picked before that the data no longer has (true).
pub(crate) fn listed(vals: &FilterValues, pick: &[String]) -> Vec<(String, bool)> {
    let known = vals.pending.is_none() && !vals.sig.is_empty();
    let gone = pick.iter().filter(|p| known && !vals.values.contains(p)).map(|p| (p.clone(), true));
    vals.values.iter().map(|v| (v.clone(), false)).chain(gone).collect()
}

impl MicroParquetApp {
    /// The page filter behind a slicer card, with its page.
    pub(crate) fn slicer_filter(&self, id: &str) -> Option<(&DashPage, usize, &PageFilter)> {
        self.project.dashboard.as_ref()?.pages.iter().find_map(|p| p.filters.iter().position(|f| f.id == id).map(|i| (p, i, &p.filters[i])))
    }

    /// The range a field of a data tab can have: numbers, dates, or none.
    pub(crate) fn slicer_range_of(&self, tab_id: u64, field: &str) -> Option<SlicerKind> {
        let own = self.model_tab_info(tab_id).and_then(|i| i.columns.into_iter().find(|(c, _)| c == field).map(|(_, dt)| dt));
        let dt = own.or_else(|| self.model_groups_for(tab_id).into_iter().flat_map(|g| g.columns).find(|(f, _)| f.name == field).map(|(_, dt)| dt))?;
        SlicerKind::range_of(&dt)
    }

    /// The body of a slicer card.
    pub(crate) fn dash_slicer_body(&mut self, ui: &mut egui::Ui, page: &DashPage, item: &DashItem, spec: &SlicerSpec, tag: &str, m: &Mc, acts: &mut Vec<PageAct>) {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let Some((fi, f)) = page.filters.iter().enumerate().find(|(_, f)| f.id == spec.filter) else {
            said(ui, words::GONE, m.bad);
            return;
        };
        let vals = self.dashboard_ui.values.get(&f.id).cloned().unwrap_or_default();
        let pick = page.state.filter_picks.get(fi).cloned().flatten().unwrap_or_default();
        if let Some(e) = &vals.error {
            said(ui, e, m.bad);
            return;
        }
        let list = if f.kind.is_range() { Vec::new() } else { listed(&vals, &pick) };
        if vals.values.is_empty() && list.is_empty() {
            said(ui, if vals.pending.is_some() || vals.sig.is_empty() { words::READING } else { words::NO_VALUES }, m.c.muted);
            return;
        }
        let mut rects = Vec::new();
        let new = match (f.kind.is_range(), spec.look) {
            (true, _) => self.slicer_range(ui, item, f, &vals.values, &pick, tag, m, &mut rects),
            (false, SlicerLook::List) => slicer_list(ui, item, f, &list, vals.truncated, &pick, tag, m, &mut rects),
            (false, SlicerLook::Buttons) => slicer_buttons(ui, item, f, &list, vals.truncated, &pick, tag, m, &mut rects),
            (false, SlicerLook::Dropdown) => {
                let text = if pick.is_empty() { dw::ALL.to_string() } else { pick.join(", ") };
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), select_h()), egui::Sense::hover());
                rects.push((format!("Slicer {}", item.id), r));
                let resp = select_box(ui, &format!("dash6_slicer_card{tag}{}", item.id), r, &text, m);
                if resp.on_hover_text(text).clicked() {
                    acts.push(PageAct::OpenSlicer(fi, r));
                }
                None
            }
        };
        if tag.is_empty() {
            self.dashboard_ui.rects.extend(rects);
        }
        if let Some(p) = new {
            acts.push(PageAct::SetPick(fi, p));
        }
    }

    /// A range: its two ends typed, a slider with a handle for each, and what the data has.
    #[allow(clippy::too_many_arguments)]
    fn slicer_range(&mut self, ui: &mut egui::Ui, item: &DashItem, f: &PageFilter, data: &[String], pick: &[String], tag: &str, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> Option<Option<Vec<String>>> {
        let c = &m.c;
        let [lo, hi] = data else { return None };
        let id = egui::Id::unique(("dash6_slicer_range", tag, &item.id));
        let (a, b) = slicers::ends(pick);
        let now = [a.unwrap_or_default().to_string(), b.unwrap_or_default().to_string()];
        let mut new: Option<[String; 2]> = None;
        // the two ends
        let gap = theme::DASH_SLICER_GAP;
        let w = (ui.available_width() - gap) * theme::HALF;
        let label_h = line_h(theme::DASH_INSP_LABEL);
        let box_h = line_h(theme::DASH_INSP_TEXT) + 2.0 * theme::DASH_INSP_INPUT_PAD.y + 2.0;
        let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), label_h + box_h), egui::Sense::hover());
        // a handle being dragged shows its value in its box before the page follows
        let dragged: Option<(usize, String)> = ui.data(|d| d.get_temp(id.with("drag")));
        for (k, label) in [words::FROM, words::TO].into_iter().enumerate() {
            let x = row.left() + k as f32 * (w + gap);
            let g = galley(ui, label, theme::DASH_INSP_LABEL, egui::FontFamily::Proportional, c.muted, None);
            ui.painter().galley(egui::pos2(x, row.top()), g, c.muted);
            let r = egui::Rect::from_min_size(egui::pos2(x, row.top() + label_h), egui::vec2(w, box_h));
            let bid = id.with(k);
            let shown = match &dragged {
                Some((h, v)) if *h == k => slicers::end_text(f.kind, v),
                _ if now[k].is_empty() => String::new(),
                _ => slicers::end_text(f.kind, &now[k]),
            };
            let mut text = ui.data(|d| d.get_temp::<String>(bid)).unwrap_or(shown);
            let hint = slicers::end_text(f.kind, if k == 0 { lo } else { hi });
            let resp = text_box(ui, r, bid, &mut text, theme::DASH_INSP_TEXT, theme::DASH_INSP_INPUT_PAD, egui::FontFamily::Proportional, &hint, true, m);
            rects.push((format!("Slicer {} {label}", item.id), r));
            if resp.has_focus() {
                ui.data_mut(|d| d.insert_temp(bid, text));
            } else if resp.lost_focus() {
                // (a frame drawn twice says twice that the box was left: what was typed is read once)
                let typed = ui.data_mut(|d| d.remove_temp::<String>(bid)).is_some();
                if typed && !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    match slicers::typed_end(f.kind, &text) {
                        Ok(v) => {
                            let mut ends = now.clone();
                            ends[k] = v;
                            match slicers::range_problem(f.kind, &ends[0], &ends[1]) {
                                Some(why) => self.dashboard_ui.notice = why,
                                None => {
                                    self.dashboard_ui.notice.clear();
                                    new = Some(ends);
                                }
                            }
                        }
                        Err(why) => self.dashboard_ui.notice = why,
                    }
                }
            }
        }
        ui.add_space(gap);
        // the slider
        let place = |v: &str| slicers::slider_place(f.kind, lo, hi, v);
        if place(lo).is_some() {
            let (sr, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::DASH_SLIDER_H), egui::Sense::hover());
            let half = theme::DASH_SLIDER_THUMB * theme::HALF;
            let (x0, x1) = (sr.left() + half, sr.right() - half);
            let mut at = [place(&now[0]).unwrap_or(0.0), place(&now[1]).unwrap_or(1.0)];
            if let Some((h, v)) = &dragged {
                at[(*h).min(1)] = place(v).unwrap_or(at[(*h).min(1)]);
            }
            let px = |t: f64| x0 + t as f32 * (x1 - x0);
            let bar = |l: f32, r: f32| egui::Rect::from_min_max(egui::pos2(l, sr.center().y - theme::DASH_SLIDER_TRACK * theme::HALF), egui::pos2(r, sr.center().y + theme::DASH_SLIDER_TRACK * theme::HALF));
            ui.painter().rect(bar(sr.left(), sr.right()), theme::DASH_SLIDER_TRACK * theme::HALF, c.elevated, theme::line(c.border_strong), egui::StrokeKind::Middle);
            ui.painter().rect_filled(bar(px(at[0]), px(at[1])), theme::DASH_SLIDER_TRACK * theme::HALF, c.accent);
            // both handles at one end: the one that can still move is on top
            for h in if at[0] >= 1.0 { [1, 0] } else { [0, 1] } {
                let hr = egui::Rect::from_center_size(egui::pos2(px(at[h]), sr.center().y), egui::Vec2::splat(theme::DASH_SLIDER_THUMB));
                let resp = ui.interact(hr, id.with(("handle", h)), egui::Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                ui.painter().circle(hr.center(), half - 1.0, c.surface, egui::Stroke::new(theme::DASH_DRAG_RING, c.accent));
                rects.push((format!("Slicer {} handle {h}", item.id), hr));
                if resp.dragged() || resp.drag_stopped() {
                    if let Some(p) = resp.interact_pointer_pos().or(ui.input(|i| i.pointer.latest_pos())) {
                        // a handle stops at the other one
                        let t = ((p.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0) as f64;
                        let t = if h == 0 { t.min(at[1]) } else { t.max(at[0]) };
                        if let Some(v) = slicers::slider_value(f.kind, lo, hi, t) {
                            ui.data_mut(|d| d.insert_temp(id.with("drag"), (h, v)));
                        }
                    }
                }
                // the page follows when the handle is let go, not at every step on the way
                if resp.drag_stopped() {
                    if let Some((h, v)) = ui.data_mut(|d| d.remove_temp::<(usize, String)>(id.with("drag"))) {
                        let mut ends = now.clone();
                        // a handle at the end of the data is an open end, so new rows beyond it stay in
                        ends[h.min(1)] = if (h == 0 && v == *lo) || (h == 1 && v == *hi) { String::new() } else { v };
                        if slicers::range_problem(f.kind, &ends[0], &ends[1]).is_none() {
                            new = Some(ends);
                        }
                    }
                }
            }
            ui.add_space(theme::DASH_SLICER_ROW_PAD);
        }
        // what the data has, and the way back to all of it
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), line_h(theme::DASH_INSP_SLIDER_TEXT)), egui::Sense::hover());
        let mut right = r.right();
        if (a, b) != (None, None) {
            let g = galley(ui, dw::ALL, theme::DASH_INSP_SLIDER_TEXT, theme::family_semibold(), c.accent, None);
            let xr = egui::Rect::from_min_size(egui::pos2(r.right() - g.size().x, r.top()), g.size());
            ui.painter().galley(xr.min, g, c.accent);
            rects.push((format!("Slicer {} All", item.id), xr));
            right = xr.left() - gap;
            if ui.interact(xr.expand(theme::DASH_SLICER_ROW_PAD), id.with("all"), egui::Sense::click()).on_hover_text(words::CLEAR_TIP).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.dashboard_ui.notice.clear();
                new = Some(Default::default());
            }
        }
        let text = words::in_data(&slicers::pick_words(f.kind, data));
        let g = galley(ui, &text, theme::DASH_INSP_SLIDER_TEXT, egui::FontFamily::Proportional, c.muted, Some((right - r.left()).max(1.0)));
        ui.painter().galley(r.min, g, c.muted);
        let new = new.filter(|n| *n != now)?;
        Some((new.iter().any(|v| !v.is_empty())).then(|| new.to_vec()))
    }

    /// The inspector's part for a slicer card: what it reads, its look, and whether it takes several values.
    pub(crate) fn slicer_inspect(&mut self, ui: &mut egui::Ui, w: f32, page: &DashPage, it: &DashItem, spec: &SlicerSpec, m: &Mc, acts: &mut Vec<Act>) {
        let c = &m.c;
        let Some((fi, f)) = page.filters.iter().enumerate().find(|(_, f)| f.id == spec.filter) else { return };
        let table = self.dash_index_of_key(&f.tab).map(|i| self.tabs[i].title.clone()).unwrap_or_default();
        let note = |ui: &mut egui::Ui, text: &str| {
            let g = super::kpis_inspector::galley_wrapped(ui, text, theme::DASH_INSP_SLIDER_TEXT, c.muted, w);
            let (r, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
            ui.painter().galley(r.min, g, c.muted);
            ui.add_space(theme::DASH_INSP_LABEL_GAP * 2.0);
        };
        note(ui, &words::reads(&table, &f.field));
        if f.kind.is_range() {
            note(ui, words::RANGE_IN_FILE);
        } else {
            let g = super::model::caps(ui, words::STYLE, theme::DASH_INSP_LABEL, c.muted);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, g.size().y), egui::Sense::hover());
            ui.painter().galley(r.min, g, c.muted);
            ui.add_space(theme::DASH_INSP_LABEL_GAP);
            let segs: Vec<(&str, bool)> = SlicerLook::ALL.iter().map(|l| (l.label(), *l == spec.look)).collect();
            if let Some(l) = segs_row(ui, w, "dash6_slicer_look", &segs, "Slicer style", m, &mut self.dashboard_ui.rects).and_then(|i| SlicerLook::ALL.get(i)) {
                acts.push(Act::SlicerLook(it.id.clone(), *l));
            }
            ui.add_space(theme::DASH_INSP_LABEL_GAP * 2.0);
            let mut multi = f.multi;
            let cb = crate::ui::kit::controls::checkbox(ui, &mut multi, egui::RichText::new(words::SEVERAL).size(theme::DASH_IMMUNE_TEXT));
            self.dashboard_ui.rects.push(("Slicer several".into(), cb.rect));
            if multi != f.multi {
                acts.push(Act::SlicerSeveral(fi, multi));
            }
        }
        ui.add_space(theme::DASH_INSP_GAP);
    }
}

/// A row of choices of which one is on.
pub(crate) fn segs_row(ui: &mut egui::Ui, w: f32, id: &str, segs: &[(&str, bool)], name: &str, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> Option<usize> {
    let h = super::top_bar::seg_height();
    let (row, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let sw = super::top_bar::seg_width(ui, &segs.iter().map(|(l, _)| *l).collect::<Vec<_>>()).min(w);
    let r = egui::Rect::from_min_size(row.min, egui::vec2(sw, h));
    rects.push((name.to_string(), r));
    super::top_bar::seg(ui, id, r, segs, "", &m.c)
}

fn said(ui: &mut egui::Ui, text: &str, ink: egui::Color32) {
    ui.add(egui::Label::new(egui::RichText::new(text).size(theme::DASH_KPI_LINE).color(ink)).wrap());
}

/// The values one under another, "All" first; a search box when the list is longer than the card is likely to show.
#[allow(clippy::too_many_arguments)]
fn slicer_list(ui: &mut egui::Ui, item: &DashItem, f: &PageFilter, list: &[(String, bool)], cut: bool, pick: &[String], tag: &str, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> Option<Option<Vec<String>>> {
    let c = &m.c;
    let find = searched(ui, item, list.len(), tag, m, rects);
    let rows: Vec<Option<&(String, bool)>> = std::iter::once(None).filter(|_| find.is_empty()).chain(list.iter().filter(|(v, _)| v.to_lowercase().contains(&find)).map(Some)).collect();
    let row_h = line_h(theme::DASH_INSP_TEXT) + 2.0 * theme::DASH_SLICER_ROW_PAD;
    let mut out = None;
    let id = egui::Id::unique(("dash6_slicer_list", tag, &item.id));
    // only the rows in view are laid out: a list can hold 2,000 values
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show_rows(ui, row_h, rows.len() + usize::from(cut), |ui, range| {
        for n in range {
            let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), egui::Sense::hover());
            let Some(row) = rows.get(n) else {
                let g = galley(ui, &words::first_only(MAX_FILTER_VALUES), theme::DASH_INSP_SLIDER_TEXT, egui::FontFamily::Proportional, c.muted, Some(r.width()));
                ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y * theme::HALF), g, c.muted);
                continue;
            };
            let on = row.map_or(pick.is_empty(), |(v, _)| pick.contains(v));
            let resp = ui.interact(r, id.with(row.map(|x| &x.0)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.hovered() {
                ui.painter().rect_filled(r, theme::DASH_PAGE_ROW_RADIUS, c.hover);
            } else if on && !f.multi {
                ui.painter().rect_filled(r, theme::DASH_PAGE_ROW_RADIUS, c.accent_soft);
            }
            let mut x = r.left() + theme::DASH_PAGE_ROW_PAD.x;
            if f.multi {
                let cb = egui::Rect::from_min_size(egui::pos2(x, r.center().y - theme::DASH_CHECK * theme::HALF), egui::Vec2::splat(theme::DASH_CHECK));
                check(ui, cb, on, m);
                x = cb.right() + theme::DASH_IMMUNE_GAP;
            }
            let text = row.map_or(dw::ALL.to_string(), |(v, gone)| if *gone { words::not_in_data(v) } else { v.clone() });
            let ink = if row.is_some_and(|r| r.1) { c.muted } else if on && !f.multi { c.accent } else { c.text };
            let g = galley(ui, &text, theme::DASH_INSP_TEXT, if on { theme::family_semibold() } else { egui::FontFamily::Proportional }, ink, Some((r.right() - x).max(1.0)));
            ui.painter().galley(egui::pos2(x, r.center().y - g.size().y * theme::HALF), g, ink);
            rects.push((format!("Slicer {} = {}", item.id, row.map_or(dw::ALL, |x| x.0.as_str())), r));
            if resp.clicked() {
                out = Some(row.and_then(|(v, _)| toggled(f.multi, pick, v)));
            }
        }
    });
    out
}

/// The values as buttons side by side, "All" first, on as many lines as they need.
#[allow(clippy::too_many_arguments)]
fn slicer_buttons(ui: &mut egui::Ui, item: &DashItem, f: &PageFilter, list: &[(String, bool)], cut: bool, pick: &[String], tag: &str, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> Option<Option<Vec<String>>> {
    let c = &m.c;
    let find = searched(ui, item, list.len(), tag, m, rects);
    let mut out = None;
    let id = egui::Id::unique(("dash6_slicer_buttons", tag, &item.id));
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
        let (left, limit) = (ui.max_rect().left(), ui.max_rect().right());
        let h = line_h(theme::DASH_INSP_TEXT) + 2.0 * theme::DASH_INSP_INPUT_PAD.y + 2.0;
        let mut at = ui.cursor().min;
        let all = std::iter::once(None).filter(|_| find.is_empty()).chain(list.iter().filter(|(v, _)| v.to_lowercase().contains(&find)).map(Some));
        for row in all {
            let on = row.map_or(pick.is_empty(), |(v, _)| pick.contains(v));
            let text = row.map_or(dw::ALL.to_string(), |(v, gone)| if *gone { words::not_in_data(v) } else { v.clone() });
            let ink = if on { c.accent } else { c.text };
            let pad = theme::DASH_INSP_INPUT_PAD.x;
            let g = galley(ui, &text, theme::DASH_INSP_TEXT, if on { theme::family_semibold() } else { egui::FontFamily::Proportional }, ink, Some((limit - left - 2.0 * pad - 2.0).max(1.0)));
            let w = g.size().x + 2.0 * pad + 2.0;
            if at.x > left && at.x + w > limit {
                at = egui::pos2(left, at.y + h + theme::DASH_SLICER_CHIP_GAP);
            }
            let r = egui::Rect::from_min_size(at, egui::vec2(w, h));
            at.x = r.right() + theme::DASH_SLICER_CHIP_GAP;
            let resp = ui.interact(r, id.with(row.map(|x| &x.0)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let fill = if on { c.accent_soft } else if resp.hovered() { c.hover } else { c.surface };
            ui.painter().rect(r, theme::DASH_INSP_INPUT_RADIUS, fill, theme::line(if on { c.accent } else { c.border }), egui::StrokeKind::Inside);
            ui.painter().galley(egui::pos2(r.left() + 1.0 + pad, r.center().y - g.size().y * theme::HALF), g, ink);
            rects.push((format!("Slicer {} = {}", item.id, row.map_or(dw::ALL, |x| x.0.as_str())), r));
            if resp.clicked() {
                out = Some(row.and_then(|(v, _)| toggled(f.multi, pick, v)));
            }
        }
        ui.allocate_rect(egui::Rect::from_min_max(ui.cursor().min, egui::pos2(limit, at.y + h)), egui::Sense::hover());
        if cut {
            said(ui, &words::first_only(MAX_FILTER_VALUES), c.muted);
        }
    });
    out
}

/// The search box of a long list, and what is typed in it (small letters).
fn searched(ui: &mut egui::Ui, item: &DashItem, n: usize, tag: &str, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> String {
    if n <= theme::DASH_SLICER_SEARCH_OVER {
        return String::new();
    }
    let id = egui::Id::unique(("dash6_slicer_find", tag, &item.id));
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    let h = line_h(theme::DASH_INSP_TEXT) + 2.0 * theme::DASH_INSP_INPUT_PAD.y + 2.0;
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
    text_box(ui, r.shrink2(egui::vec2(1.0, 0.0)), id.with("box"), &mut text, theme::DASH_INSP_TEXT, theme::DASH_INSP_INPUT_PAD, egui::FontFamily::Proportional, words::SEARCH, true, m);
    rects.push((format!("Slicer {} search", item.id), r));
    ui.add_space(theme::DASH_SLICER_ROW_PAD);
    let find = text.trim().to_lowercase();
    ui.data_mut(|d| d.insert_temp(id, text));
    find
}
