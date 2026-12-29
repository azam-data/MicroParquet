//! The Filters box of the Visuals inspector (owner's request, 28 Dec 2026; the prototype has none): the chart's own filters as chips
//! in a well under Right Y, "+ Add" for any column, a funnel on every X and Y field, and the box that sets one filter: the values to
//! keep or leave out as a tick list, or, for a number or a date, a limit.
//!
//! What ticks and limits become is worked out by `charts::visual_filters`; a change goes through `visual_edit`. The filters are the
//! ones "Keep only this" and "Exclude this" write, so those are listed here too.

use super::field_list::{self, hit, Dragged};
use super::measures::{input_h, text_box};
use super::model::{button, button_size, galley, line_h, Look, Mc};
use super::order_menu::{order_menu, words as order_words, FieldOrder, OrderAct, OrderBy};
use super::visuals::{select, VisAct};
use super::visuals_inspector::{empty_well, InsAct};
use crate::ui::chart_filters::{add_problem, FieldKey};
use crate::ui::prelude::*;
use crate::ui::value_picker::{picker_body_with, picker_order, PickerPanel};
use micro_parquet::charts::spec::{grouped, ChartAgg, ChartSpec};
use micro_parquet::charts::visual::{order_by_name, order_by_value, value_of, value_word, x_levels};
use micro_parquet::charts::visual_filters::{self as rules, Listing, Ticked};
use micro_parquet::dates::{DateFieldRef, DatePart};
use micro_parquet::models::{CondOp, FilterCondition};
use micro_parquet::tab_jobs::FieldKind;

pub(crate) mod words {
    pub const WELL: &str = "Filters";
    pub const ADD: &str = "+ Add";
    pub const EMPTY: &str = "Drop field here or click + Add\u{2026}";
    pub const FUNNEL: &str = "Filter";
    pub const FUNNEL_TIP: &str = "Choose which rows of this field the chart reads";
    pub const PICK: &str = "Filter by which field?";
    pub const KEEP: &str = "Keep the ticked values";
    pub const LEAVE: &str = "Leave out the ticked values";
    pub const REMOVE: &str = "Remove filter";
    pub const REMOVE_TIP: &str = "Remove this filter from the chart";
    pub const APPLY: &str = "Apply";
    pub const DATE: &str = "By date";
    pub const LOWER: &str = "From";
    pub const UPPER: &str = "To";
    pub const VALUE: &str = "Value";
    pub const ROWS_NOTE: &str = "This tests each row of the table before the rows are added up, not the total of a bar. Type the full figure, such as 10,000,000.";
    pub const DATE_HINT: &str = "YYYY-MM-DD";
    pub const ALL_LEVELS: &str = "Used on every level of the X axis.";
    pub const TICKS_NOTE: &str = "The table itself is not changed.";
}

/// Marks the value list as the Visuals box's (the chart studio's is 0).
const OWNER: usize = 1;

/// The filter box that is open, and the control it stands beside.
#[derive(Clone, Debug, PartialEq)]
pub enum FilterPop {
    /// "+ Add": the list of fields, with what is typed in its search.
    Fields { visual: u64, search: String },
    One(Box<FilterDraft>),
    /// Not a filter: the order of an X field, in the same box (`order_menu`), with the name of the chip it stands beside.
    Order { visual: u64, field: String, anchor: String },
}

/// One filter as it is being set.
#[derive(Clone, Debug, PartialEq)]
pub struct FilterDraft {
    pub visual: u64,
    pub key: FieldKey,
    pub kind: FieldKind,
    /// Its place among the chart's filters and what stands there; `None` while it is not a filter yet.
    pub saved: Option<(usize, FilterCondition)>,
    pub op: CondOp,
    pub ticks: Vec<String>,
    pub blank: bool,
    /// The ticks are set (a new filter waits for the list of values, to tick them all).
    pub ready: bool,
    pub value: String,
    pub value2: String,
    pub anchor: String,
}

impl FilterDraft {
    fn list_op(&self) -> bool {
        matches!(self.op, CondOp::InList | CondOp::NotInList)
    }

    fn base(&self) -> FilterCondition {
        FilterCondition { column: self.key.column.clone(), part: self.key.part.clone(), lookup: self.key.lookup.clone(), ..Default::default() }
    }

    /// The choices of the first select: a limit only where the engine can compare.
    fn ops(&self) -> Vec<(CondOp, String)> {
        let mut out = vec![(CondOp::InList, words::KEEP.to_string()), (CondOp::NotInList, words::LEAVE.to_string())];
        let compares = match &self.key.part {
            Some(p) => p.part.is_ordered(),
            None => matches!(self.kind, FieldKind::Number | FieldKind::Date),
        };
        if compares {
            let date = self.kind == FieldKind::Date || self.key.part.is_some();
            let limits = if date {
                [(CondOp::Gte, "On or after (\u{2265})"), (CondOp::Lte, "On or before (\u{2264})"), (CondOp::Gt, "After (>)"), (CondOp::Lt, "Before (<)"), (CondOp::Between, "Between")]
            } else {
                [(CondOp::Gte, "At least (\u{2265})"), (CondOp::Lte, "At most (\u{2264})"), (CondOp::Gt, "More than (>)"), (CondOp::Lt, "Less than (<)"), (CondOp::Between, "Between")]
            };
            out.extend(limits.map(|(o, w)| (o, w.to_string())));
        }
        out
    }

    /// The typed limit as a filter, or why it can't be one yet.
    fn limit(&self) -> Result<FilterCondition, String> {
        let between = self.op == CondOp::Between;
        let number = self.kind == FieldKind::Number && self.key.part.is_none();
        let read = |t: &str| if number { rules::number_limit(t) } else { Ok(t.trim().to_string()) };
        let c = FilterCondition { op: self.op, value: read(&self.value)?, value2: if between { read(&self.value2)? } else { String::new() }, ..self.base() };
        let problem = if number { rules::range_problem(&c.value, &c.value2).filter(|_| between) } else { add_problem(&c) };
        match problem {
            Some(p) => Err(p),
            None if !number && self.key.part.is_none() && between && c.value > c.value2 => Err("The first date is after the second. Swap them.".to_string()),
            None => Ok(c),
        }
    }
}

/// The small funnel on a field's chip, in the accent and filled when the field is filtered.
pub(super) fn funnel(ui: &mut egui::Ui, m: &Mc, id: impl std::hash::Hash + std::fmt::Debug, r: egui::Rect, on: bool) -> egui::Response {
    let resp = ui.interact(r.expand(1.5), ui.scope_id().with(id), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(words::FUNNEL_TIP);
    let ink = if on || resp.hovered() { m.c.accent } else { m.c.muted };
    if on {
        // the icon font has the outline only: the cup is filled under it
        let (w, h) = (r.width() * 0.36, r.height() * 0.3);
        let at = r.center() - egui::vec2(0.0, h * 0.55);
        ui.painter().add(egui::Shape::convex_polygon(vec![at + egui::vec2(-w, -h * 0.5), at + egui::vec2(w, -h * 0.5), at + egui::vec2(0.0, h)], ink, egui::Stroke::NONE));
    }
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, theme::ph::FUNNEL, egui::FontId::proportional(theme::VIS_FILTER_ICON), ink);
    resp
}

fn note(ui: &mut egui::Ui, text: &str, colour: egui::Color32) {
    ui.add(egui::Label::new(egui::RichText::new(text).size(theme::PIV_POP_LABEL).color(colour)).wrap());
}

impl MicroParquetApp {
    /// The well: one chip per filter, each opening its box, with its ×.
    pub(super) fn visual_filters_well(&mut self, ui: &mut egui::Ui, m: &Mc, spec: &ChartSpec, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let mut add = false;
        let dropped = self.visual_well(
            ui,
            m,
            words::WELL,
            true,
            |ui, m, rects| {
                if spec.filters.is_empty() {
                    return empty_well(ui, m, words::EMPTY);
                }
                let c = &m.c;
                let w = ui.available_width();
                for (i, f) in spec.filters.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(theme::VIS_CHIP_GAP);
                    }
                    let x_w = theme::VIS_CHIP_GAP + theme::VIS_CHIP_X;
                    let g = galley(ui, &rules::chip_text(f), theme::VIS_CHIP_TEXT, theme::family_medium(), c.text, Some(w - 2.0 * theme::VIS_CHIP_PAD.x - x_w));
                    let (row, _) = ui.allocate_exact_size(egui::vec2(w, line_h(theme::VIS_CHIP_TEXT) + 2.0 * theme::VIS_CHIP_PAD.y), egui::Sense::hover());
                    let chip = egui::Rect::from_min_size(row.min, egui::vec2(g.size().x + 2.0 * theme::VIS_CHIP_PAD.x + x_w, row.height()));
                    let xr = egui::Rect::from_center_size(egui::pos2(chip.right() - theme::VIS_CHIP_PAD.x - theme::VIS_CHIP_X * 0.5, chip.center().y), egui::Vec2::splat(theme::VIS_CHIP_X + 4.0));
                    let resp = ui.interact(chip, ui.scope_id().with(("vis_filter", i)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(ChartSpec::filter_text(f));
                    ui.painter().rect_filled(chip, egui::epaint::CornerRadiusF32::same(theme::VIS_CHIP_RADIUS), c.accent_soft);
                    if resp.hovered() {
                        ui.painter().rect_stroke(chip, egui::epaint::CornerRadiusF32::same(theme::VIS_CHIP_RADIUS), theme::line(c.accent), egui::StrokeKind::Middle);
                    }
                    ui.painter().galley(egui::pos2(chip.left() + theme::VIS_CHIP_PAD.x, chip.center().y - g.size().y * 0.5), g, c.text);
                    let x = ui.interact(xr, ui.scope_id().with(("vis_filter_x", i)), egui::Sense::click()).on_hover_text(words::REMOVE_TIP);
                    ui.painter().text(xr.center(), egui::Align2::CENTER_CENTER, "\u{d7}", egui::FontId::new(theme::VIS_CHIP_X, theme::family_medium()), if x.hovered() { m.bad } else { c.text });
                    rects.push((format!("Filter chip {i}"), chip));
                    rects.push((format!("Filter chip {i} remove"), xr));
                    if x.clicked() {
                        acts.push(VisAct::Inspector(InsAct::FilterRemove(i)));
                    } else if resp.clicked() {
                        acts.push(VisAct::Inspector(InsAct::FilterOpen(i)));
                    }
                }
            },
            Some((words::ADD, &mut add)),
            rects,
        );
        if add {
            acts.push(VisAct::Inspector(InsAct::FilterAdd));
        }
        // on a short window the well is below the edge of the panel: a new filter brings it into view
        let n = spec.filters.len();
        let id = self.tabs.get(self.active_tab).map(|t| t.id).unwrap_or_default();
        let seen = self.shell6.visuals_page.filters_seen.replace((id, n));
        if let (true, Some((_, well))) = (seen.is_some_and(|(i, before)| i == id && before < n), rects.iter().rev().find(|(name, _)| name == words::WELL)) {
            ui.scroll_to_rect(*well, Some(egui::Align::BOTTOM));
        }
        match dropped {
            Some(Dragged::Field(f)) => {
                let key = self.filter_key_named(&f);
                acts.push(VisAct::Inspector(InsAct::FilterOn(key, words::WELL.to_string())));
            }
            Some(Dragged::Date(f)) => acts.push(VisAct::Inspector(InsAct::FilterOn(FieldKey::of(&f.name, &Some(f.clone())), words::WELL.to_string()))),
            _ => {}
        }
    }

    /// The field with this name: a column of the visual's table, or of a linked one.
    fn filter_key_named(&mut self, name: &str) -> FieldKey {
        let src = self.tabs.get(self.active_tab).and_then(|t| self.chart_tabs.get(&t.id)).and_then(|i| i.source_tab);
        match self.visual_linked_field(src, name) {
            Ok(Some((f, _))) => FieldKey::of_lookup(&f),
            _ => FieldKey::column(name),
        }
    }

    fn visual_source(&self, id: u64) -> Option<u64> {
        self.chart_tabs.get(&id).and_then(|i| i.source_tab)
    }

    fn filter_kind(&mut self, id: u64, key: &FieldKey) -> Result<FieldKind, String> {
        let src = self.visual_source(id);
        if key.lookup.is_some() {
            return Ok(self.visual_linked_field(src, &key.name)?.map(|(_, k)| k).unwrap_or(FieldKind::Text));
        }
        let fields = src.map(|s| self.visual_fields_of(s)).unwrap_or_default();
        fields.iter().find(|(n, _)| *n == key.column).map(|(_, k)| *k).ok_or_else(|| format!("'{}' is not a column of this visual's table, so it can't be filtered.", key.column))
    }

    pub(super) fn open_filter_list(&mut self, id: u64) {
        self.shell6.visuals_page.filter_y = None;
        let open = matches!(&self.shell6.visuals_page.filter, Some(FilterPop::Fields { visual, .. }) if *visual == id);
        self.shell6.visuals_page.filter = (!open).then(|| FilterPop::Fields { visual: id, search: String::new() });
    }

    /// The box of a field: its filter when it has one, else a new one.
    pub(super) fn open_filter_on(&mut self, id: u64, key: FieldKey, anchor: String) {
        if matches!(&self.shell6.visuals_page.filter, Some(FilterPop::One(d)) if d.visual == id && d.key == key && d.anchor == anchor) {
            self.shell6.visuals_page.filter = None;
            return;
        }
        let at = self.visual_spec(id).and_then(|s| s.filters.iter().position(|c| FieldKey::of_condition(c) == key));
        self.open_filter_draft(id, key, at, anchor);
    }

    pub(super) fn open_filter_chip(&mut self, id: u64, i: usize) {
        let Some(c) = self.visual_spec(id).and_then(|s| s.filters.get(i).cloned()) else { return };
        let anchor = format!("Filter chip {i}");
        if matches!(&self.shell6.visuals_page.filter, Some(FilterPop::One(d)) if d.anchor == anchor) {
            self.shell6.visuals_page.filter = None;
            return;
        }
        self.open_filter_draft(id, FieldKey::of_condition(&c), Some(i), anchor);
    }

    fn open_filter_draft(&mut self, id: u64, key: FieldKey, at: Option<usize>, anchor: String) {
        let kind = match self.filter_kind(id, &key) {
            Ok(k) => k,
            Err(why) => {
                self.status_message = why;
                return;
            }
        };
        let saved = at.and_then(|i| self.visual_spec(id).and_then(|s| s.filters.get(i).cloned()).map(|c| (i, c)));
        let mut d = FilterDraft { visual: id, kind, saved: None, op: CondOp::InList, ticks: Vec::new(), blank: false, ready: false, value: String::new(), value2: String::new(), anchor, key };
        match &saved {
            Some((_, c)) if c.op.is_comparison() => {
                d.op = c.op;
                let number = kind == FieldKind::Number && d.key.part.is_none();
                let shown = |v: &str| if number { grouped(v) } else { v.to_string() };
                (d.value, d.value2) = (shown(&c.value), shown(&c.value2));
            }
            Some((_, c)) => {
                d.op = if matches!(c.op, CondOp::NotInList | CondOp::NotEquals) { CondOp::NotInList } else { CondOp::InList };
                d.ticks = c.picked_with_no_match(crate::ui::filter::picker_selection(c));
                d.blank = c.or_blank;
                d.ready = true;
            }
            // a number is asked for by its size, not by a list of every figure
            None if kind == FieldKind::Number && d.key.part.is_none() => d.op = CondOp::Gte,
            None => {}
        }
        d.saved = saved;
        self.filter_list_request(&d);
        self.shell6.visuals_page.filter_y = None;
        self.shell6.visuals_page.filter = Some(FilterPop::One(Box::new(d)));
    }

    /// Lists the values of the box's field. The list is the chart studio's (one is open at a time), so the studio's is closed.
    fn filter_list_request(&mut self, d: &FilterDraft) {
        let ui = &mut self.chart.filters_ui;
        ui.open = None;
        ui.panel = PickerPanel { owner: Some(OWNER), field: d.key.name.clone(), token: ui.panel.token, part: d.key.part.clone(), lookup: d.key.lookup.clone(), ..Default::default() };
        if let Some(src) = self.visual_source(d.visual) {
            self.chart_picker_request_of(src, &d.key, None);
        }
    }

    /// The open box, beside the inspector. It closes on Esc, on a press outside it, and when its filter or its visual has changed
    /// under it (Undo, another visual).
    pub(super) fn visual_filter_box(&mut self, ui: &mut egui::Ui, side: egui::Rect, m: &Mc, id: u64, spec: &ChartSpec, rects: &mut Vec<(String, egui::Rect)>) {
        let Some(mut pop) = self.shell6.visuals_page.filter.take() else { return };
        let anchor = match &pop {
            FilterPop::Fields { visual, .. } if *visual == id => format!("{} {}", words::WELL, words::ADD),
            FilterPop::Order { visual, field, anchor } if *visual == id && x_levels(spec).iter().any(|l| l.name == *field) => anchor.clone(),
            FilterPop::One(d) if d.visual == id && d.saved.as_ref().is_none_or(|(i, c)| spec.filters.get(*i) == Some(c)) => d.anchor.clone(),
            _ => return,
        };
        let Some(anchor) = rects.iter().find(|(n, _)| *n == anchor).map(|(_, r)| *r) else { return };
        let ctx = ui.ctx().clone();
        let c = m.c;
        let screen = ctx.content_rect();
        let box_id = egui::Id::unique("vis_filter_box");
        let h = ctx.memory(|mem| mem.area_rect(box_id)).map(|r| r.height()).unwrap_or(theme::VIS_FILTER_LIST_H);
        // the box stays where it opened when the panel scrolls under it
        let y = *self.shell6.visuals_page.filter_y.get_or_insert(anchor.center().y);
        let top = (y - h * 0.5).min(screen.bottom() - h - theme::PIV_POP_EDGE).max(theme::PIV_POP_TOP);
        let left = (side.left() - theme::VIS_FILTER_W - theme::VIS_FILTER_GAP).max(theme::PIV_POP_EDGE);
        let mut keep = true;
        let area = egui::Area::new(box_id).order(egui::Order::Foreground).constrain(false).fixed_pos(egui::pos2(left, top)).show(&ctx, |ui| {
            egui::Frame::NONE.fill(c.surface).stroke(theme::line(c.border)).corner_radius(theme::PIV_POP_RADIUS).shadow(m.shadow_lg).inner_margin(theme::PIV_POP_PAD).show(ui, |ui| {
                ui.set_width(theme::framed_inner_w(theme::VIS_FILTER_W, theme::PIV_POP_PAD));
                ui.spacing_mut().item_spacing.y = theme::PIV_POP_GAP;
                ui.style_mut().override_font_id = Some(egui::FontId::proportional(theme::PIV_POP_TEXT));
                match &mut pop {
                    FilterPop::Fields { search, .. } => {
                        if let Some(key) = self.filter_field_list(ui, m, id, search, rects) {
                            self.open_filter_on(id, key, words::WELL.to_string());
                            keep = false;
                        }
                    }
                    FilterPop::One(d) => keep = self.filter_draft_ui(ui, m, d, rects),
                    FilterPop::Order { field, .. } => keep = self.visual_order_ui(ui, m, id, spec, field, rects),
                }
            });
        });
        rects.push(("Filter box".to_string(), area.response.rect));
        let outside = ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|q| !area.response.rect.contains(q) && !anchor.contains(q));
        if (outside && !egui::Popup::is_any_open(&ctx)) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            keep = false;
        }
        if keep {
            self.shell6.visuals_page.filter = Some(pop);
        }
    }

    /// "+ Add": every column of the visual's table and of the tables it is linked to, with a search. Returns the one pressed.
    fn filter_field_list(&mut self, ui: &mut egui::Ui, m: &Mc, id: u64, search: &mut String, rects: &mut Vec<(String, egui::Rect)>) -> Option<FieldKey> {
        title(ui, m, words::PICK, None);
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(egui::vec2(w, field_list::search_h()), egui::Sense::hover());
        let sr = field_list::search_box(ui, m, r, "vis_filter", search);
        rects.push(("Filter search".to_string(), sr));
        let src = self.visual_source(id)?;
        let mut picked = None;
        let own: Vec<(String, FieldKey)> = self.visual_fields_of(src).into_iter().map(|(n, _)| (n.clone(), FieldKey::column(&n))).collect();
        let linked = self.model_groups_for(src).into_iter().filter(|g| g.refusal.is_none()).flat_map(|g| g.columns).map(|(f, _)| (f.name.clone(), FieldKey::of_lookup(&f)));
        let all: Vec<(String, FieldKey)> = own.into_iter().chain(linked).filter(|(n, _)| hit(search, n)).collect();
        if all.is_empty() {
            field_list::no_hits(ui, m);
        }
        egui::ScrollArea::vertical().id_salt("vis_filter_fields").max_height(theme::VIS_FILTER_LIST_H).min_scrolled_height(theme::VIS_FILTER_LIST_H).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (name, key) in all {
                let r = ui.add_sized(egui::vec2(ui.available_width(), 0.0), egui::Button::selectable(false, egui::RichText::new(&name).size(theme::PIV_POP_TEXT)).truncate().right_text(""));
                rects.push((format!("Filter field {name}"), r.rect));
                if r.clicked() {
                    picked = Some(key);
                }
            }
        });
        picked
    }

    /// One filter: what it does (keep, leave out, a limit), then its tick list or its limit. False when the box is to close.
    fn filter_draft_ui(&mut self, ui: &mut egui::Ui, m: &Mc, d: &mut FilterDraft, rects: &mut Vec<(String, egui::Rect)>) -> bool {
        let mut remove = false;
        title(ui, m, &format!("{} {}", d.key.name, words::FUNNEL.to_lowercase()), d.saved.is_some().then_some((&mut remove, rects)));
        if remove {
            self.filter_drop(d);
            return false;
        }
        let w = ui.available_width();
        let sel_h = line_h(theme::PIV_POP_TEXT) + 2.0 * theme::VIS_FORM_SELECT_PAD.y + 2.0;
        // a date is filtered as a date or by a part of it
        if d.kind == FieldKind::Date && d.key.lookup.is_none() {
            let cal = self.calendar();
            let mut items: Vec<(Option<DatePart>, String)> = vec![(None, words::DATE.to_string())];
            items.extend(DatePart::FILTER_BY.iter().map(|p| (Some(*p), format!("By {}", p.label()))));
            let now = d.key.part.as_ref().map(|p| p.part);
            let shown = now.map(|p| format!("By {}", p.label())).unwrap_or_else(|| words::DATE.to_string());
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, sel_h), egui::Sense::hover());
            rects.push(("Filter by".to_string(), r));
            if let Some(p) = select(ui, "vis_filter_by", r, &shown, &items, &now, theme::PIV_POP_TEXT, theme::VIS_FORM_SELECT_PAD, None, m).filter(|p| *p != now) {
                let col = d.key.column.clone();
                d.key = FieldKey::of(&col, &p.map(|p| DateFieldRef::new(&col, p, cal)));
                (d.ticks, d.blank, d.ready) = (Vec::new(), false, false);
                d.value.clear();
                d.value2.clear();
                self.filter_list_request(d);
            }
        }
        let ops = d.ops();
        let shown = ops.iter().find(|(o, _)| *o == d.op).map(|(_, w)| w.clone()).unwrap_or_default();
        let (r, _) = ui.allocate_exact_size(egui::vec2(w, sel_h), egui::Sense::hover());
        rects.push(("Filter what".to_string(), r));
        let picked = select(ui, "vis_filter_op", r, &shown, &ops, &d.op, theme::PIV_POP_TEXT, theme::VIS_FORM_SELECT_PAD, None, m).filter(|o| *o != d.op);
        // the studio took the list over meanwhile: ask for this field's again
        if self.chart.filters_ui.panel.owner != Some(OWNER) || self.chart.filters_ui.panel.field != d.key.name {
            self.filter_list_request(d);
        }
        let full = self.chart.filters_ui.panel.full.clone();
        let listed: Vec<String> = full.as_ref().map(|f| f.values.iter().filter_map(|(k, _)| k.clone()).collect()).unwrap_or_default();
        let list = Listing { values: &listed, blank: full.as_ref().is_some_and(|f| f.values.iter().any(|(k, _)| k.is_none())), complete: full.as_ref().is_some_and(|f| !f.more) };
        if full.is_some() && !d.ready {
            d.ready = true;
            if d.op != CondOp::NotInList && list.complete {
                (d.ticks, d.blank) = (listed.clone(), list.blank);
            }
        }
        let mut changed = false;
        if let Some(op) = picked {
            let was_list = d.list_op();
            d.op = op;
            if d.list_op() && d.ready {
                if was_list {
                    (d.ticks, d.blank) = rules::flipped(&d.ticks, d.blank, &list);
                    changed = true;
                } else {
                    let all = op == CondOp::InList && list.complete;
                    (d.ticks, d.blank) = if all { (listed.clone(), list.blank) } else { (Vec::new(), false) };
                }
            }
        }
        if !d.list_op() {
            return self.filter_limit_ui(ui, m, d, rects);
        }
        let mut panel = std::mem::take(&mut self.chart.filters_ui.panel);
        panel.calendar = self.calendar();
        let order = match &d.key.part {
            Some(p) => p.sort_order().unwrap_or_default(),
            None => picker_order(&self.sort_lists.lists, &d.key.column),
        };
        let tk = *theme::tokens(self.dark_mode);
        let out = picker_body_with(ui, &tk, &mut panel, &mut d.ticks, &mut d.blank, true, &order, ("All", "None"));
        self.chart.filters_ui.panel = panel;
        if let (Some(search), Some(src)) = (out.request, self.visual_source(d.visual)) {
            self.chart_picker_request_of(src, &d.key, search);
        }
        let asks = rules::from_ticks(&d.base(), d.op, &d.ticks, d.blank, &list);
        match &asks {
            Ticked::Wait(why) if d.ready => note(ui, why, m.bad),
            _ => note(ui, words::TICKS_NOTE, m.c.muted),
        }
        if out.changed || changed {
            match asks {
                Ticked::Filter(c) => self.filter_put(d, c),
                Ticked::NoFilter => self.filter_drop(d),
                Ticked::Wait(_) => {}
            }
        }
        true
    }

    /// The limit of a number or a date, applied by its button or Enter (then the box closes).
    fn filter_limit_ui(&mut self, ui: &mut egui::Ui, m: &Mc, d: &mut FilterDraft, rects: &mut Vec<(String, egui::Rect)>) -> bool {
        let number = d.kind == FieldKind::Number && d.key.part.is_none();
        let hint = match &d.key.part {
            Some(p) => p.part.example(),
            None if number => "10,000,000",
            None => words::DATE_HINT,
        };
        let between = d.op == CondOp::Between;
        let mut enter = false;
        let w = ui.available_width();
        for (slot, text) in [&mut d.value, &mut d.value2].into_iter().enumerate().take(if between { 2 } else { 1 }) {
            let label = if !between { words::VALUE } else if slot == 0 { words::LOWER } else { words::UPPER };
            ui.label(egui::RichText::new(label).size(theme::PIV_POP_LABEL).color(m.c.muted));
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, input_h(theme::PIV_POP_TEXT, theme::VIS_FORM_SELECT_PAD)), egui::Sense::hover());
            let resp = text_box(ui, r, egui::Id::unique(("vis_filter_value", slot)), text, theme::PIV_POP_TEXT, theme::VIS_FORM_SELECT_PAD, egui::FontFamily::Monospace, hint, true, m);
            enter |= resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            rects.push((format!("Limit {slot}"), r));
        }
        if number {
            note(ui, words::ROWS_NOTE, m.c.muted);
        }
        let limit = d.limit();
        if let (Err(why), false) = (&limit, d.value.trim().is_empty() || (between && d.value2.trim().is_empty())) {
            note(ui, why, m.bad);
        }
        let size = button_size(ui, words::APPLY, false);
        let (row, _) = ui.allocate_exact_size(egui::vec2(w, size.y), egui::Sense::hover());
        let br = egui::Rect::from_min_size(egui::pos2(row.right() - size.x, row.top()), size);
        rects.push((format!("Filter {}", words::APPLY), br));
        let pressed = button(ui, br, words::APPLY, Look::Primary, false, limit.as_ref().err().map(String::as_str), m).clicked();
        match limit {
            Ok(c) if pressed || enter => {
                self.filter_put(d, c);
                false
            }
            _ => true,
        }
    }

    /// The order box of an X field: opened by its chip, closed by it too.
    pub(super) fn open_visual_order(&mut self, id: u64, field: String, anchor: String) {
        let pop = FilterPop::Order { visual: id, field, anchor };
        self.shell6.visuals_page.filter_y = None;
        self.shell6.visuals_page.filter = (self.shell6.visuals_page.filter.as_ref() != Some(&pop)).then_some(pop);
    }

    /// The order of the X axis. A chart has one, which every level of its hierarchy uses. False when the box is to close.
    fn visual_order_ui(&mut self, ui: &mut egui::Ui, m: &Mc, id: u64, spec: &ChartSpec, field: &str, rects: &mut Vec<(String, egui::Rect)>) -> bool {
        let levels = x_levels(spec);
        let short = levels.iter().find(|l| l.name == field).map(|l| l.short()).unwrap_or(field);
        title(ui, m, &format!("{short} \u{b7} {}", order_words::ORDER), None);
        if levels.len() > 1 {
            note(ui, words::ALL_LEVELS, m.c.muted);
        }
        let now = if spec.by_value { FieldOrder { by: OrderBy::Value(0), descending: !spec.sort_ascending } } else { FieldOrder { by: OrderBy::Names(spec.order.clone()), descending: spec.order_descending } };
        let values: Vec<String> = value_of(spec, 0).map(|v| if v.agg == ChartAgg::Count { value_word(spec, &v) } else { format!("{} of {}", v.agg.title_word(), value_word(spec, &v)) }).into_iter().collect();
        match order_menu(ui, m, &now, &self.sort_lists.lists, &self.builtin_orders(), &values, &mut |n, r| rects.push((n, r))) {
            Some(OrderAct::Set(o)) => self.visual_edit(id, format!("X axis by {}", o.text(&values)), |s| {
                match o.by {
                    OrderBy::Names(order) => order_by_name(s, order, o.descending),
                    OrderBy::Value(_) => order_by_value(s, o.descending),
                }
                Ok(true)
            }),
            Some(OrderAct::EditLists) => {
                self.open_sort_lists();
                return false;
            }
            None => {}
        }
        true
    }

    fn filter_put(&mut self, d: &mut FilterDraft, c: FilterCondition) {
        let at = d.saved.as_ref().map(|(i, _)| *i);
        let mut place = None;
        self.visual_edit(d.visual, format!("Filter the chart: {}", rules::chip_text(&c)), |s| {
            place = rules::put(s, at, c.clone());
            Ok(place.is_some())
        });
        if let Some(i) = place {
            d.saved = Some((i, c));
        }
    }

    fn filter_drop(&mut self, d: &mut FilterDraft) {
        if let Some((i, _)) = d.saved.take() {
            self.visual_edit(d.visual, "Remove a filter from the chart", |s| Ok(rules::remove(s, i)));
        }
    }
}

/// The title line of the box (the Pivots page's: semibold accent over a line), with "Remove filter" at the right when it can go.
fn title(ui: &mut egui::Ui, m: &Mc, text: &str, remove: Option<(&mut bool, &mut Vec<(String, egui::Rect)>)>) {
    let w = ui.available_width();
    let word = remove.is_some().then(|| galley(ui, words::REMOVE, theme::PIV_POP_LABEL, theme::family_medium(), m.c.muted, None));
    let used = word.as_ref().map(|g| g.size().x + theme::PIV_POP_GAP).unwrap_or(0.0);
    let g = galley(ui, text, theme::PIV_POP_TEXT, theme::family_semibold(), m.c.accent, Some(w - used));
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, g.size().y), egui::Sense::hover());
    ui.painter().galley(r.min, g, m.c.accent);
    if let (Some(word), Some((flag, rects))) = (word, remove) {
        let wr = egui::Rect::from_min_size(egui::pos2(r.right() - word.size().x, r.center().y - word.size().y * 0.5), word.size());
        let resp = ui.interact(wr, ui.scope_id().with("vis_filter_remove"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().galley_with_override_text_color(wr.min, word, if resp.hovered() { m.bad } else { m.c.muted });
        rects.push((words::REMOVE.to_string(), wr));
        *flag = resp.clicked();
    }
    let r = ui.available_rect_before_wrap();
    ui.painter().hline(r.x_range(), r.top() - theme::PIV_POP_GAP * 0.5 + theme::PIV_POP_TITLE_PAD, theme::line(m.c.border));
    ui.add_space(theme::PIV_POP_TITLE_PAD);
}
