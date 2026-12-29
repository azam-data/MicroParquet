//! The order of a field (owner's request, 29 Dec 2026), as the X fields of a visual and the Rows and Columns fields of a pivot show
//! it: Ascending or Descending at the top, then what it goes by: the field's own names, a value, one of the sort lists, or a built-in
//! order. The prototype has no such menu; it takes the look of the Pivots page's boxes. The ordering itself is the engine's.

use super::model::Mc;
use super::visuals_inspector::seg_even;
use crate::ui::prelude::*;
use micro_parquet::sort_lists::SortList;

/// What a field is ordered by.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum OrderBy {
    /// Its own labels: natural, a sort list, or a built-in order.
    Names(SortOrder),
    /// The value at this position.
    Value(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FieldOrder {
    pub by: OrderBy,
    pub descending: bool,
}

/// What was pressed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum OrderAct {
    Set(FieldOrder),
    EditLists,
}

pub(crate) mod words {
    pub const ORDER: &str = "Order";
    pub const ASCENDING: &str = "Ascending";
    pub const DESCENDING: &str = "Descending";
    pub const NAME: &str = "Name";
    pub const BY_VALUE: &str = "By value";
    pub const LISTS: &str = "Your sort lists";
    pub const NO_LISTS: &str = "None yet";
    pub const BUILT_IN: &str = "Built-in orders";
    pub const EDIT_LISTS: &str = "Edit sort lists\u{2026}";
    pub const CHANGED: &str = "This list has changed since it was chosen here. Click it again to use it as it is now.";
}

impl FieldOrder {
    /// What the order gives, in a few words.
    pub fn hint(&self) -> &'static str {
        let d = self.descending;
        match &self.by {
            OrderBy::Value(_) => if d { "Largest first" } else { "Smallest first" },
            OrderBy::Names(o) => match o {
                SortOrder::Natural => if d { "Z to A, 9 to 1, newest date first" } else { "A to Z, 1 to 9, oldest date first" },
                SortOrder::Tenor => if d { "Longest term first" } else { "Shortest term first" },
                SortOrder::List { .. } => if d { "From the end of the list to its start" } else { "As the list is written" },
                SortOrder::Calendar { .. } => if d { "Latest first" } else { "Earliest first" },
                SortOrder::Ranges => if d { "Highest range first" } else { "Lowest range first" },
            },
        }
    }

    /// For the step log: "Balance, largest first", "Terms, descending".
    pub fn text(&self, values: &[String]) -> String {
        match &self.by {
            OrderBy::Value(i) => format!("{}, {}", values.get(*i).map(String::as_str).unwrap_or(words::BY_VALUE), self.hint().to_lowercase()),
            OrderBy::Names(o) => {
                let name = if o.is_natural() { words::NAME.to_lowercase() } else { o.label() };
                format!("{name}, {}", if self.descending { "descending" } else { "ascending" })
            }
        }
    }
}

/// True when both are the same choice of the menu: a sort list is known by its name, so an edited one is still the one chosen.
fn same_choice(a: &SortOrder, b: &SortOrder) -> bool {
    match (a, b) {
        (SortOrder::List { name: x, .. }, SortOrder::List { name: y, .. }) => x == y,
        _ => a == b,
    }
}

fn label(ui: &mut egui::Ui, m: &Mc, text: &str) {
    ui.label(egui::RichText::new(text).size(theme::PIV_POP_LABEL).color(m.c.muted));
}

/// The menu's body, under the box's title. `values` are the names of the values it can go by (none for a pivot's Columns).
pub(crate) fn order_menu(ui: &mut egui::Ui, m: &Mc, now: &FieldOrder, lists: &[SortList], built_in: &[SortOrder], values: &[String], record: &mut dyn FnMut(String, egui::Rect)) -> Option<OrderAct> {
    let mut act = None;
    let w = ui.available_width();
    let (seg, _) = ui.allocate_exact_size(egui::vec2(w, super::top_bar::seg_height()), egui::Sense::hover());
    let items = [(words::ASCENDING, !now.descending), (words::DESCENDING, now.descending)];
    let half = seg.width() * 0.5;
    record(words::ASCENDING.to_string(), egui::Rect::from_min_size(seg.min, egui::vec2(half, seg.height())));
    record(words::DESCENDING.to_string(), egui::Rect::from_min_size(seg.min + egui::vec2(half, 0.0), egui::vec2(half, seg.height())));
    if let Some(i) = seg_even(ui, "order_direction", seg, &items, &m.c) {
        act = Some(OrderAct::Set(FieldOrder { by: now.by.clone(), descending: i == 1 }));
    }
    label(ui, m, now.hint());

    let chosen = |o: &SortOrder| matches!(&now.by, OrderBy::Names(n) if same_choice(n, o));
    let mut row = |ui: &mut egui::Ui, text: &str, on: bool, to: FieldOrder| {
        let r = ui.add_sized(egui::vec2(ui.available_width(), 0.0), egui::Button::selectable(on, egui::RichText::new(text).size(theme::PIV_POP_TEXT)).truncate().right_text(""));
        record(format!("Order {text}"), r.rect);
        if r.clicked() {
            act = Some(OrderAct::Set(to));
        }
    };
    // a new choice starts the way it is mostly read: names and lists from the top, values largest first
    let names = |o: SortOrder| FieldOrder { descending: chosen(&o) && now.descending, by: OrderBy::Names(o) };
    egui::ScrollArea::vertical().id_salt("order_choices").max_height(theme::ORDER_LIST_H).min_scrolled_height(theme::ORDER_LIST_H).auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = theme::ORDER_ROW_GAP;
        row(ui, words::NAME, chosen(&SortOrder::Natural), names(SortOrder::Natural));
        if !values.is_empty() {
            ui.add_space(theme::ORDER_GROUP_GAP);
            label(ui, m, words::BY_VALUE);
            for (i, v) in values.iter().enumerate() {
                let on = now.by == OrderBy::Value(i);
                row(ui, v, on, FieldOrder { by: OrderBy::Value(i), descending: !on || now.descending });
            }
        }
        ui.add_space(theme::ORDER_GROUP_GAP);
        label(ui, m, words::LISTS);
        let mut all: Vec<SortOrder> = lists.iter().map(SortOrder::from_list).collect();
        let in_use = match &now.by {
            OrderBy::Names(o @ SortOrder::List { .. }) => Some(o),
            _ => None,
        };
        // the field keeps its own copy of a list, so one that was deleted is still in use here
        all.extend(in_use.filter(|o| !all.iter().any(|x| same_choice(x, o))).cloned());
        if all.is_empty() {
            label(ui, m, words::NO_LISTS);
        }
        for o in all {
            let on = chosen(&o);
            let changed = on && in_use.is_some_and(|u| *u != o);
            row(ui, &o.label(), on, names(o));
            if changed {
                label(ui, m, words::CHANGED);
            }
        }
        ui.add_space(theme::ORDER_GROUP_GAP);
        label(ui, m, words::BUILT_IN);
        // a calendar order copied under another week start is still Calendar
        for o in std::iter::once(&SortOrder::Tenor).chain(built_in) {
            let on = matches!(&now.by, OrderBy::Names(n) if std::mem::discriminant(n) == std::mem::discriminant(o));
            row(ui, &o.label(), on, FieldOrder { descending: on && now.descending, by: OrderBy::Names(o.clone()) });
        }
    });
    let r = ui.add(egui::Label::new(egui::RichText::new(words::EDIT_LISTS).size(theme::PIV_POP_LABEL).color(m.c.accent)).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
    record(words::EDIT_LISTS.to_string(), r.rect);
    if r.clicked() {
        act = Some(OrderAct::EditLists);
    }
    act
}
