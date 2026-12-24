//! v6: the boxes that open from the Pivots page's wells, as the prototype draws them (`openPivotValuePopover`,
//! `openPivotFilterPopover`): a Values chip opens its Value Settings, a Filters chip its checklist, and (an extra the prototype
//! lacks, kept from the pivot dialog) a Rows or Columns chip its order. Each choice is written to the pivot at once, through
//! `replace_step_in_active_tab` (undo and the step log), as the prototype changes the pivot live.

use super::model::Mc;
use super::pivots_inspector::record;
use crate::ui::pivot_builder::Area;
use crate::ui::prelude::*;
use micro_parquet::models::{PivotFieldOrder, PivotScale, PivotShowAs, PivotSortByValue};
use micro_parquet::pivot_table::BLANK_LABEL;
use micro_parquet::sort_lists::SortOrder;
use micro_parquet::tab_jobs::FieldKind;
use std::collections::HashSet;

/// The open box, by what it is for.
#[derive(Clone, Debug, PartialEq)]
pub enum PivPopover {
    /// The Value Settings of the value at this position.
    Value(usize),
    /// The order of a field of Rows or Columns.
    Field(Area, String),
    /// The checklist of a filter (its values are in `pivot_bar.popup`).
    Filter(String),
}

/// The wording of the boxes, in one place (the prototype's words where it has them).
pub mod words {
    pub const VALUE_SETTINGS: &str = "Value Settings";
    pub const CALCULATION: &str = "Calculation";
    pub const WEIGHTED_BY: &str = "Weighted by";
    pub const TIME: &str = "Time";
    pub const SHOW_AS: &str = "Show Values As";
    pub const SCALE: &str = "Scale Unit";
    pub const FILTER: &str = "Filter";
    pub const SELECT_ALL: &str = "Select All";
    pub const CLEAR: &str = "Clear";
    pub const SEARCH: &str = "Search values\u{2026}";
    pub const LOADING: &str = "Loading the values\u{2026}";
    pub const MORE: &str = "More values than are listed: search to find others.";
    pub const NONE_TICKED: &str = "Nothing ticked. Tick at least one value, or Select All.";
    pub const ORDER: &str = "Order";
    pub const DECIMALS: &str = "Decimals";
    pub const AS_IN_VIEW: &str = "As in View";
    pub const NATURAL: &str = "Natural";
    pub const TENOR: &str = "Tenor";
    pub const MOVE_TO_COLUMNS: &str = "Move to Columns";
    pub const MOVE_TO_ROWS: &str = "Move to Rows";
}

impl MicroParquetApp {
    /// Opens a box (a filter's checklist starts loading its values).
    pub(crate) fn open_pivot_popover(&mut self, p: PivPopover) {
        if let PivPopover::Filter(f) = &p {
            self.open_bar_popup(f);
        }
        self.shell6.pivots_page.popover = Some(p);
    }

    /// Writes a changed pivot to its tab: one change, with undo and the step log.
    pub(crate) fn set_active_pivot_spec(&mut self, new: PivotSpec, what: &str) {
        if self.shell6.mode.is_read_only() {
            self.status_message = super::pivots::words::READ_ONLY.to_string();
            return;
        }
        let Some((i, old)) = self.active_pivot() else { return };
        if new == old {
            return;
        }
        self.replace_step_in_active_tab(i, TransformStep::from_pivot_spec(new), what);
    }

    /// The open box, by its chip; it closes on Esc, on a press outside it, or when its chip has gone.
    pub(crate) fn render_pivot_popover(&mut self, ctx: &egui::Context, m: &Mc) {
        let Some(p) = self.shell6.pivots_page.popover.clone() else { return };
        let key = match &p {
            PivPopover::Value(i) => (Area::Values, self.active_pivot().and_then(|(_, s)| s.values.get(*i).map(|v| v.field.clone())).unwrap_or_default()),
            PivPopover::Field(a, f) => (*a, f.clone()),
            PivPopover::Filter(f) => (Area::Filters, f.clone()),
        };
        let index = if let PivPopover::Value(i) = p { Some(i) } else { None };
        let anchor = self.shell6.pivots_page.chips.iter().find(|c| c.area == key.0 && c.field == key.1 && index.is_none_or(|i| c.index == i)).map(|c| c.rect);
        let (Some(anchor), Some((_, spec))) = (anchor, self.active_pivot()) else {
            self.close_pivot_popover();
            return;
        };
        let width = match p {
            PivPopover::Filter(_) => theme::PIV_POP_FILTER_W,
            _ => theme::PIV_POP_W,
        };
        // the prototype's place: 120 px to the left of the chip and 220 px above it, inside the window
        let screen = ctx.content_rect();
        let left = (anchor.left() - theme::PIV_POP_LEFT).clamp(theme::PIV_POP_EDGE, (screen.right() - width - theme::PIV_POP_EDGE).max(theme::PIV_POP_EDGE));
        let top = (anchor.top() - theme::PIV_POP_UP).clamp(theme::PIV_POP_TOP, (screen.bottom() - theme::PIV_POP_BOTTOM).max(theme::PIV_POP_TOP));
        let c = m.c;
        let mut new = spec.clone();
        let mut what = String::new();
        let mut move_to: Option<Area> = None;
        let mut filter_apply: Option<Vec<Option<String>>> = None;
        let area = egui::Area::new(egui::Id::unique("piv_popover")).order(egui::Order::Foreground).fixed_pos(egui::pos2(left, top)).show(ctx, |ui| {
            egui::Frame::NONE.fill(c.surface).stroke(theme::line(c.border)).corner_radius(theme::PIV_POP_RADIUS).shadow(m.shadow_lg).inner_margin(theme::PIV_POP_PAD).show(ui, |ui| {
                ui.set_width(theme::framed_inner_w(width, theme::PIV_POP_PAD));
                ui.spacing_mut().item_spacing.y = theme::PIV_POP_GAP;
                ui.style_mut().override_font_id = Some(egui::FontId::proportional(theme::PIV_POP_TEXT));
                match &p {
                    PivPopover::Value(i) => self.value_settings_ui(ui, m, *i, &mut new, &mut what),
                    PivPopover::Field(a, f) => self.field_order_ui(ui, m, *a, f, &mut new, &mut what, &mut move_to),
                    PivPopover::Filter(f) => self.filter_list_ui(ui, m, f, &mut filter_apply),
                }
            });
        });
        let rect = area.response.rect;
        self.shell6.pivots_page.popover_rect = Some(rect);
        let pressed_outside = ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|q| !rect.contains(q) && !anchor.contains(q));
        // a list opened from the box (an aggregation, a scale) is a pop-up of its own, outside the box
        let list_open = egui::Popup::is_any_open(ctx);
        if (pressed_outside && !list_open) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.close_pivot_popover();
        }
        if let PivPopover::Filter(f) = &p {
            if let Some(values) = filter_apply {
                self.set_pivot_filter_values(f, values);
            }
            return;
        }
        if let (Some(to), PivPopover::Field(_, f)) = (move_to, &p) {
            self.close_pivot_popover();
            self.apply_inspector_act(super::pivots_inspector::InspectorAct::Add(to, f.clone()));
            return;
        }
        if new != spec {
            self.set_active_pivot_spec(new, &what);
        }
    }

    pub(crate) fn close_pivot_popover(&mut self) {
        if matches!(self.shell6.pivots_page.popover, Some(PivPopover::Filter(_))) {
            self.pivot_bar.popup = None;
        }
        self.shell6.pivots_page.popover = None;
        self.shell6.pivots_page.popover_rect = None;
    }

    /// The title line of a box: `font-semibold pv-accent border-b pb-1.5`.
    fn pop_title(ui: &mut egui::Ui, m: &Mc, text: &str, right: impl FnOnce(&mut egui::Ui)) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(text).font(egui::FontId::new(theme::PIV_POP_TEXT, theme::family_semibold())).color(m.c.accent));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
        });
        let r = ui.available_rect_before_wrap();
        ui.painter().hline(r.x_range(), r.top() - theme::PIV_POP_GAP * 0.5 + theme::PIV_POP_TITLE_PAD, theme::line(m.c.border));
        ui.add_space(theme::PIV_POP_TITLE_PAD);
    }

    /// A label over a box: `block text-[10.5px] pv-text-m mb-1`.
    fn pop_label(ui: &mut egui::Ui, m: &Mc, text: &str) {
        ui.label(egui::RichText::new(text).size(theme::PIV_POP_LABEL).color(m.c.muted));
    }

    /// Value Settings: the calculation (and its weight column or time options), Show Values As and the scale.
    fn value_settings_ui(&mut self, ui: &mut egui::Ui, m: &Mc, idx: usize, new: &mut PivotSpec, what: &mut String) {
        let Some(v) = new.values.get(idx).cloned() else { return };
        let step = self.active_pivot().map(|(i, _)| i).unwrap_or(0);
        let fields = self.pivot_source_fields(step);
        let ctx_tab = self.tabs.get(self.active_tab).map(|t| self.pivot_origin_tab(t.id).unwrap_or(t.id)).unwrap_or(0);
        let kind = fields.iter().find(|(n, _)| *n == v.field).map(|(_, k)| *k).or_else(|| self.model_field_named(ctx_tab, &v.field).map(|(_, dt, _)| FieldKind::of(&dt)));
        let numeric = kind == Some(FieldKind::Number) || v.agg == PivotAgg::Formula;
        let numbers: Vec<String> = fields.iter().filter(|(_, k)| *k == FieldKind::Number).map(|(n, _)| n.clone()).collect();
        let time_choices = !new.data_tab.is_empty();
        Self::pop_title(ui, m, &format!("{} \u{b7} {}", v.field, words::VALUE_SETTINGS), |_| {});
        let w = ui.available_width();
        let (mut agg, mut time, mut weight) = (v.agg, v.time, v.weight_col.clone());
        Self::pop_label(ui, m, words::CALCULATION);
        let muted = m.c.muted;
        let combo = crate::ui::kit::controls::combo::from_id_salt(("piv_pop_agg", idx)).width(w).selected_text(crate::ui::pivot_value_ui::agg_shown(agg, time)).show_ui(ui, |ui| {
            for (name, r) in crate::ui::pivot_value_ui::agg_choices(ui, numeric, time_choices, &mut agg, &mut time, muted) {
                record(ui, format!("Agg {name}"), r);
            }
        });
        record(ui, words::CALCULATION.to_string(), combo.response.rect);
        if crate::ui::pivot_value_ui::is_wavg(agg, time) {
            Self::pop_label(ui, m, words::WEIGHTED_BY);
            let shown = weight.clone().unwrap_or_else(|| "choose".to_string());
            crate::ui::colpick::SearchCombo::from_id_salt(("piv_pop_weight", idx)).width(w).selected_text(shown).show_ui(ui, numbers.len(), |ui, q| {
                for n in numbers.iter().filter(|n| crate::ui::colpick::hit(q, n)) {
                    ui.selectable_value(&mut weight, Some(n.clone()), n.as_str());
                }
            });
        }
        if let Some(mut t) = time.filter(|t| t.agg != micro_parquet::models::TimeAgg::Measure) {
            Self::pop_label(ui, m, words::TIME);
            let mut choices = Vec::new();
            crate::ui::pivot_value_ui::time_options(ui, ("piv_pop", idx), &mut t, muted, &mut choices);
            time = Some(t);
        }
        if (agg, time, &weight) != (v.agg, v.time, &v.weight_col) {
            if let Some(slot) = new.values.get_mut(idx) {
                crate::ui::pivot_value_ui::settle_value(slot, agg, time, weight, &numbers);
                *what = format!("Pivot: {} is {}", v.field, slot.label());
            }
        }
        // these three are this value's own
        let Some(mut look) = new.values.get(idx).map(|v| v.look) else { return };
        let before = look;
        Self::pop_label(ui, m, words::SHOW_AS);
        crate::ui::kit::controls::combo::from_id_salt("piv_pop_show_as").width(w).selected_text(look.show_as.label()).show_ui(ui, |ui| {
            for a in PivotShowAs::all() {
                let r = ui.selectable_value(&mut look.show_as, *a, a.label()).rect;
                record(ui, format!("Show {}", a.label()), r);
            }
        });
        let half = (w - theme::PIV_POP_GAP) * 0.5;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = theme::PIV_POP_GAP;
            ui.vertical(|ui| {
                ui.set_width(half);
                Self::pop_label(ui, m, words::SCALE);
                let r = crate::ui::kit::controls::combo::from_id_salt("piv_pop_scale").width(half).selected_text(look.scale.label()).show_ui(ui, |ui| {
                    for a in PivotScale::all() {
                        ui.selectable_value(&mut look.scale, *a, a.label());
                    }
                });
                record(ui, words::SCALE.to_string(), r.response.rect);
            });
            ui.vertical(|ui| {
                ui.set_width(half);
                Self::pop_label(ui, m, words::DECIMALS);
                let shown = |d: Option<u8>| d.map_or_else(|| words::AS_IN_VIEW.to_string(), |d| d.to_string());
                let r = crate::ui::kit::controls::combo::from_id_salt("piv_pop_decimals").width(half).selected_text(shown(look.decimals)).show_ui(ui, |ui| {
                    for d in std::iter::once(None).chain((0..=micro_parquet::models::PIVOT_MAX_DECIMALS).map(Some)) {
                        let r = ui.selectable_value(&mut look.decimals, d, shown(d)).rect;
                        record(ui, format!("Decimals {}", shown(d)), r);
                    }
                });
                record(ui, words::DECIMALS.to_string(), r.response.rect);
            });
        });
        if look != before {
            if let Some(slot) = new.values.get_mut(idx) {
                slot.look = look;
                *what = format!("Pivot: how {} is shown", slot.label());
            }
        }
    }

    /// The order of a Rows or Columns field: Natural, the sort lists, Tenor, the built-in orders and, for Rows, by a value.
    fn field_order_ui(&mut self, ui: &mut egui::Ui, m: &Mc, area: Area, field: &str, new: &mut PivotSpec, what: &mut String, move_to: &mut Option<Area>) {
        let is_row = area == Area::Rows;
        Self::pop_title(ui, m, &format!("{field} \u{b7} {}", words::ORDER), |_| {});
        let current = new.field_orders.iter().find(|o| o.field == field).map(|o| o.order.clone()).unwrap_or_default();
        let by_value = if is_row { new.sort_by_value } else { None };
        let mut choice: Option<SortOrder> = None;
        let mut value_sort: Option<PivotSortByValue> = None;
        let r = ui.selectable_label(by_value.is_none() && current.is_natural(), words::NATURAL);
        record(ui, format!("Order {}", words::NATURAL), r.rect);
        if r.clicked() {
            choice = Some(SortOrder::Natural);
        }
        let mut orders: Vec<(String, SortOrder)> = self.sort_lists.lists.clone().iter().map(|l| (l.name.clone(), SortOrder::from_list(l))).collect();
        orders.push((words::TENOR.to_string(), SortOrder::Tenor));
        orders.extend(self.builtin_orders().into_iter().map(|o| (o.label(), o)));
        for (label, o) in orders {
            let r = ui.selectable_label(by_value.is_none() && current == o, &label);
            record(ui, format!("Order {label}"), r.rect);
            if r.clicked() {
                choice = Some(o);
            }
        }
        if is_row {
            for (i, v) in new.values.iter().enumerate() {
                for descending in [true, false] {
                    let s = PivotSortByValue { value_index: i, descending };
                    let label = format!("{} {}", v.label(), if descending { "(high to low)" } else { "(low to high)" });
                    let r = ui.selectable_label(by_value == Some(s), &label);
                    record(ui, format!("Order {label}"), r.rect);
                    if r.clicked() {
                        value_sort = Some(s);
                    }
                }
            }
        }
        ui.separator();
        let (to, label) = if is_row { (Area::Columns, words::MOVE_TO_COLUMNS) } else { (Area::Rows, words::MOVE_TO_ROWS) };
        let r = ui.selectable_label(false, label);
        record(ui, label.to_string(), r.rect);
        if r.clicked() {
            *move_to = Some(to);
        }
        if let Some(o) = choice {
            new.field_orders.retain(|x| x.field != field);
            *what = format!("Pivot: {field} in {} order", o.label());
            if !o.is_natural() {
                new.field_orders.push(PivotFieldOrder { field: field.to_string(), order: o });
            }
            if is_row {
                new.sort_by_value = None;
            }
        }
        if let Some(s) = value_sort {
            new.sort_by_value = Some(s);
            *what = format!("Pivot: rows sorted by {}", new.values.get(s.value_index).map(|v| v.label()).unwrap_or_default());
        }
    }

    /// A filter's checklist: Select All and Clear in its title line, then the values (all ticked means no filter).
    fn filter_list_ui(&mut self, ui: &mut egui::Ui, m: &Mc, field: &str, apply: &mut Option<Vec<Option<String>>>) {
        let Some(mut popup) = self.pivot_bar.popup.clone().filter(|p| p.field == field) else { return };
        let values = popup.values.clone();
        let mut select_all = false;
        let mut clear = false;
        Self::pop_title(ui, m, &format!("{field} {}", words::FILTER), |ui| {
            let small = egui::FontId::proportional(theme::PIV_POP_LABEL);
            if ui.add(egui::Label::new(egui::RichText::new(words::CLEAR).font(small.clone()).color(m.c.muted)).sense(egui::Sense::click())).clicked() {
                clear = true;
            }
            if ui.add(egui::Label::new(egui::RichText::new(words::SELECT_ALL).font(small).color(m.c.accent)).sense(egui::Sense::click())).clicked() {
                select_all = true;
            }
        });
        match values {
            None => {
                ui.label(egui::RichText::new(words::LOADING).color(m.c.muted));
            }
            Some(Err(e)) => {
                ui.label(egui::RichText::new(e).color(m.bad));
            }
            Some(Ok((values, more))) => {
                let all: HashSet<Option<String>> = values.iter().cloned().collect();
                if select_all {
                    popup.checked = all.clone();
                    *apply = Some(Vec::new());
                }
                if clear {
                    // nothing is changed until a value is ticked (no value at all would show nothing)
                    popup.checked.clear();
                }
                if values.len() > theme::PIV_POP_SEARCH_FROM || more {
                    ui.add(egui::TextEdit::singleline(&mut popup.search).hint_text(words::SEARCH).desired_width(ui.available_width()));
                }
                let q = popup.search.trim().to_lowercase();
                let font = egui::FontId::proportional(theme::PIV_POP_TEXT);
                egui::ScrollArea::vertical().id_salt("piv_pop_values").max_height(theme::PIV_POP_LIST_H).auto_shrink([false, true]).show(ui, |ui| {
                    for v in values.iter().filter(|v| q.is_empty() || v.as_deref().unwrap_or(BLANK_LABEL).to_lowercase().contains(&q)) {
                        let mut on = popup.checked.contains(v);
                        let label = v.clone().unwrap_or_else(|| BLANK_LABEL.to_string());
                        let r = super::visuals_inspector::proto_choice(ui, m, &mut on, &label, true, font.clone(), None);
                        record(ui, format!("Value {label}"), r.rect);
                        if r.clicked() {
                            if on {
                                popup.checked.insert(v.clone());
                            } else {
                                popup.checked.remove(v);
                            }
                            if !popup.checked.is_empty() {
                                let mut chosen: Vec<Option<String>> = values.iter().filter(|x| popup.checked.contains(*x)).cloned().collect();
                                chosen.extend(popup.checked.iter().filter(|x| !all.contains(*x)).cloned());
                                *apply = Some(if !more && popup.checked == all { Vec::new() } else { chosen });
                            }
                        }
                    }
                });
                if more {
                    ui.label(egui::RichText::new(words::MORE).size(theme::PIV_POP_LABEL).color(m.c.muted));
                }
                if popup.checked.is_empty() {
                    ui.label(egui::RichText::new(words::NONE_TICKED).size(theme::PIV_POP_LABEL).color(m.bad));
                }
            }
        }
        self.pivot_bar.popup = Some(popup);
    }
}
