//! v6 M2: the Measures page, as the prototype draws it (`renderMeasuresWorkspace`): the list of every measure on the left (search,
//! "＋ New", each with its value worked out on the open table, its folder and presets), and on the right the card that edits the one
//! picked: name, display folder, live value, formula with "? Syntax" and "▶ Test live", format, decimals and scale unit, the kind of
//! value (stock, flow, ratio; a stock read as the closing or the average balance), time presets and red/amber/green targets. Below the
//! card: Save, Delete, "How is this worked out?" and Send to (the prototype edits live and has none of these).
//!
//! Numbers come from the engine (`formula_measures`, on the worker); this file only lays out and asks.

use super::model::{button, button_size, caps, colours, field_box, galley, line_h, mono, select_popup, Look, Mc};
use crate::app::MicroParquetApp;
use crate::ui::shell6::{MeasuresAction, Shell6Ui};
use crate::ui::theme;
use eframe::egui;
use micro_parquet::formula_measures::Explanation;
use micro_parquet::measures::{format_measure_value, AcrossDates, MeasureEntry, MeasureKind, MeasureSource, ScaleUnit, TimePreset, ValueFormat};
use std::collections::BTreeMap;

/// The wording of the page, in one place.
pub mod words {
    pub const TITLE: &str = "Measures";
    /// The prototype's full-width "＋" is not in the app's fonts: a plain "+".
    pub const NEW: &str = "+ New";
    pub const SEARCH: &str = "Search measures\u{2026}";
    pub const NAME: &str = "Measure Name";
    pub const FOLDER: &str = "Display Folder";
    pub const LIVE: &str = "Live Evaluated Value";
    pub const FORMULA: &str = "Formula Expression";
    pub const SYNTAX: &str = "? Syntax";
    pub const TEST: &str = "\u{25b6} Test live";
    pub const FORMAT: &str = "Format";
    pub const DECIMALS: &str = "Decimals";
    pub const SCALE: &str = "Scale Unit";
    pub const KIND: &str = "Kind of value";
    pub const ACROSS: &str = "Across dates:";
    pub const DATE_COLUMN: &str = "Date column:";
    pub const DATE_FROM_NAMES: &str = "Chosen from the column names";
    pub const RATE_LAST: &str = "Rate on the last date";
    pub const RATE_ALL: &str = "Rate over every date";
    pub const RATE_NOTE: &str = "The last date uses only that day's balances. Every date weighs each row of the table, so all months count. Rates are never added up.";
    pub const KIND_NOTE: &str = "A stock is never added up across dates. Rates use a balance-weighted average.";
    pub const PRESETS: &str = "Auto-Generate Time Intelligence Presets";
    pub const RAG: &str = "Enable red / amber / green targets";
    pub const GREEN: &str = "Green Target";
    pub const AMBER: &str = "Amber Warning";
    pub const BASE: &str = "Base";
    pub const NO_FOLDER: &str = "No folder";
    pub const SAVE: &str = "Save measure";
    pub const DELETE: &str = "Delete";
    pub const EXPLAIN: &str = "How is this worked out?";
    pub fn explain_title(name: &str) -> String {
        format!("How is [{name}] worked out?")
    }
    pub const SEND: &str = "Send to \u{25be}";
    pub const SEND_KPI: &str = "Dashboard KPI card";
    pub const SEND_REPORT: &str = "Report text";
    pub const CHANGE_CALC: &str = "Change the calculation\u{2026}";
    pub const SYNTAX_LINES: [&str; 3] = [
        "SUM(col) \u{b7} COUNT(col) \u{b7} AVG / MIN / MAX(col) \u{b7} WAVG(Rate, Balance) \u{b7} DIVIDE(num, den)",
        "CALCULATE(expr, Column = \"Value\", ALL(Column)) \u{b7} RANK(expr, Column) \u{b7} RUNNING_TOTAL(expr, Column)",
        "[Another measure] \u{b7} + \u{2212} * / \u{b7} a linked table's column: 'Branch master'[Region]",
    ];
    pub const NAME_HINT: &str = "New measure";
    pub const FORMULA_HINT: &str = "SUM(Balance)";
    pub const NEEDS_TABLE: &str = "Open a table first: a formula measure is worked out on the open table.";
    pub const READ_ONLY: &str = "Viewer mode is read-only. Switch to Author mode to edit.";
    pub const MODEL_VALUE_TIP: &str = "A column, ratio or plan measure is worked out for the period of the pivot or KPI card it is in.";
    pub const MODEL_NAME_TIP: &str = "Rename it with Ctrl+K \u{25b8} Model measures, where its calculation is.";
    pub const KIND_FOLLOWS: &str = "The kind follows the calculation (Ctrl+K \u{25b8} Model measures).";
    pub const WORKING: &str = "Working out on the whole table\u{2026}";
    pub const NO_MEASURES: &str = "No measures yet. Press + New and write a formula, such as SUM(Balance).";
    pub const NO_HITS: &str = "No measure matches the search.";
}

/// What the page keeps between frames (the rest of the draft is in `Shell6Ui`).
#[derive(Debug, Default)]
pub struct MeasuresPageUi {
    pub search: String,
    pub show_syntax: bool,
    /// The Decimals box as typed.
    pub decimals_text: String,
    /// "＋ New" was pressed: the editor holds a new measure (the first measure is not picked by itself).
    pub new_draft: bool,
    /// The kind of value was pressed for this new measure: it is not suggested from the formula any more.
    pub kind_picked: bool,
    /// The kind the app gave the new measure from its formula; another formula gives another.
    pub kind_given: Option<MeasureKind>,
    /// "How is this worked out?" is shown under the card.
    pub show_explain: bool,
    /// The value of every formula measure on the open table (on the worker), why one could not be worked out, and what it was for.
    pub values: BTreeMap<String, f64>,
    pub value_errors: BTreeMap<String, String>,
    pub values_sig: String,
    pub values_loading: bool,
    /// Where each part was drawn last frame (the layout tests).
    pub rects: Vec<(String, egui::Rect)>,
}

/// What the page needs from the app.
pub struct MeasuresView<'a> {
    pub list: &'a [MeasureEntry],
    pub has_active_table: bool,
    /// The open table's date columns (the date a Stock formula measure closes on).
    pub date_columns: &'a [String],
    /// Column, ratio and plan measures can be made in Model ▸ Measures: a project is open.
    pub can_make_model_measures: bool,
    /// The app's money unit (`None`: plain numbers), for a currency measure on Auto.
    pub unit: Option<micro_parquet::numfmt::MoneyScale>,
    /// Which columns of the open tables are rates.
    pub roles: micro_parquet::treat_as::Roles,
}

/// The line under a measure's name: "Deposits · MTD, QTD, YTD", or "Base" with no presets.
pub fn item_line(e: &MeasureEntry) -> String {
    let folder = if e.folder().is_empty() { words::NO_FOLDER } else { e.folder() };
    let presets: Vec<&str> = e.meta.time_presets.iter().map(|p| p.label()).collect();
    format!("{} \u{b7} {}", folder, if presets.is_empty() { words::BASE.to_string() } else { presets.join(", ") })
}

/// The measures the search keeps: the name or the folder holds the text (any case).
pub fn filtered<'a>(list: &'a [MeasureEntry], q: &str) -> Vec<&'a MeasureEntry> {
    let q = q.trim().to_lowercase();
    list.iter().filter(|m| q.is_empty() || m.name.to_lowercase().contains(&q) || m.folder().to_lowercase().contains(&q)).collect()
}

fn soft(c: egui::Color32, a: f32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (255.0 * a) as u8)
}

pub(crate) fn input_h(size: f32, pad: egui::Vec2) -> f32 {
    line_h(size) + 2.0 * pad.y + 2.0
}

/// A one-line text box (`input`): the frame, then the text edit inside it. Returns the edit's response.
pub(crate) fn text_box(ui: &mut egui::Ui, rect: egui::Rect, id: egui::Id, text: &mut String, size: f32, pad: egui::Vec2, family: egui::FontFamily, hint: &str, enabled: bool, m: &Mc) -> egui::Response {
    let focused = ui.memory(|mem| mem.has_focus(id));
    let c = &m.c;
    ui.painter().rect(rect, egui::epaint::CornerRadiusF32::same(theme::MODEL_FIELD_RADIUS), c.surface, egui::Stroke::new(1.0_f32, if focused { c.accent } else { c.border }), egui::StrokeKind::Middle);
    if focused {
        ui.painter().rect_stroke(rect.expand(1.5), egui::epaint::CornerRadiusF32::same(theme::MODEL_FIELD_RADIUS + 1.5), egui::Stroke::new(2.0_f32, soft(c.accent, 0.28)), egui::StrokeKind::Middle);
    }
    let inner = rect.shrink2(egui::vec2(pad.x + 1.0, 1.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.add_enabled_ui(enabled, |ui| {
        ui.add(
            egui::TextEdit::singleline(text)
                .id(id)
                .frame(egui::Frame::NONE)
                .font(egui::FontId::new(size, family))
                .text_color(if enabled { c.text } else { c.muted })
                .hint_text(egui::RichText::new(hint).size(size).color(c.muted))
                .desired_width(inner.width())
                .margin(egui::epaint::MarginF32::ZERO)
                .align(egui::Align2::LEFT_CENTER),
        )
    })
    .inner
}

/// A `select`: the box with its caret and the list under it. Returns the value picked this frame.
pub(crate) fn select<T: Clone + PartialEq>(ui: &mut egui::Ui, rect: egui::Rect, id: egui::Id, items: &[(T, String)], current: &T, enabled: bool, off_tip: Option<&str>, m: &Mc) -> Option<T> {
    let shown = items.iter().find(|(v, _)| v == current).map(|(_, l)| l.clone()).unwrap_or_default();
    let resp = ui.interact(rect, id.with("box"), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let open = egui::Popup::is_id_open(ui, id);
    field_box(ui, rect, &shown, egui::FontFamily::Proportional, true, open, enabled, m);
    if !enabled {
        if let Some(t) = off_tip {
            resp.on_hover_text(t);
        }
        return None;
    }
    select_popup(ui, &resp, id, items, current)
}

/// A 14 px tick box (`input[type=checkbox]`) or round radio at `r`.
fn tick(ui: &egui::Ui, r: egui::Rect, on: bool, round: bool, enabled: bool, m: &Mc) {
    let c = &m.c;
    let p = ui.painter();
    let radius = if round { r.width() / 2.0 } else { theme::MEAS_TICK_RADIUS };
    let (fill, stroke) = match (round, on) {
        (false, true) => (c.accent, c.accent),
        (true, true) => (c.surface, c.accent),
        _ => (c.surface, c.border_strong),
    };
    let fade = |x: egui::Color32| if enabled { x } else { x.gamma_multiply(0.5) };
    p.rect(r.shrink(theme::MEAS_TICK_STROKE / 2.0), egui::epaint::CornerRadiusF32::same(radius), fade(fill), egui::Stroke::new(theme::MEAS_TICK_STROKE, fade(stroke)), egui::StrokeKind::Middle);
    if on && round {
        p.circle_filled(r.center(), theme::MEAS_TICK_DOT / 2.0, fade(c.accent));
    } else if on {
        // the tick: `8 × 5` with 1.8 px lines, turned 45°; white light, #042F2E dark
        let ink = fade(if m.dark { m.on_brand } else { egui::Color32::WHITE });
        let o = r.center();
        let pts = [o + egui::vec2(-3.2, -0.2), o + egui::vec2(-0.9, 2.2), o + egui::vec2(3.4, -2.3)];
        p.line_segment([pts[0], pts[1]], egui::Stroke::new(1.8_f32, ink));
        p.line_segment([pts[1], pts[2]], egui::Stroke::new(1.8_f32, ink));
    }
}

/// A tick or radio with its label, from `x` on the line centred at `cy`. Returns its rect and the click.
pub(crate) fn ticked(ui: &mut egui::Ui, x: f32, cy: f32, label: &str, size: f32, family: egui::FontFamily, on: bool, round: bool, enabled: bool, id: egui::Id, m: &Mc) -> (egui::Rect, bool) {
    let g = galley(ui, label, size, family, if enabled { m.c.text } else { m.c.muted }, None);
    let w = theme::MEAS_TICK + theme::MEAS_TICK_GAP + g.size().x;
    let rect = egui::Rect::from_min_size(egui::pos2(x, cy - line_h(size) / 2.0), egui::vec2(w, line_h(size)));
    let t = egui::Rect::from_center_size(egui::pos2(x + theme::MEAS_TICK / 2.0, cy), egui::vec2(theme::MEAS_TICK, theme::MEAS_TICK));
    tick(ui, t, on, round, enabled, m);
    let ink = if enabled { m.c.text } else { m.c.muted };
    ui.painter().galley(egui::pos2(t.right() + theme::MEAS_TICK_GAP, cy - g.size().y / 2.0), g, ink);
    let resp = ui.interact(rect, id, if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    (rect, enabled && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked())
}

/// A rounded box in the elevated colour with a border (`p-3 rounded-lg pv-elevated border`), drawn behind what `body` lays out.
fn boxed(ui: &mut egui::Ui, top: f32, left: f32, width: f32, pad: f32, m: &Mc, body: impl FnOnce(&mut egui::Ui, egui::Rect) -> f32) -> f32 {
    let bg = ui.painter().add(egui::Shape::Noop);
    let inner = egui::Rect::from_min_size(egui::pos2(left + 1.0 + pad, top + 1.0 + pad), egui::vec2(width - 2.0 - 2.0 * pad, 0.0));
    let h = body(ui, inner);
    let r = egui::Rect::from_min_size(egui::pos2(left, top), egui::vec2(width, h + 2.0 * pad + 2.0));
    ui.painter().set(bg, egui::epaint::RectShape::new(r, egui::epaint::CornerRadiusF32::same(theme::MEAS_RADIUS_LG), m.c.elevated, egui::Stroke::new(1.0_f32, m.c.border), egui::StrokeKind::Middle));
    r.bottom()
}

/// A label (`text-[11px] font-semibold pv-text-m mb-1`) at `pos`; returns the y under it (after the gap).
fn label(ui: &egui::Ui, pos: egui::Pos2, s: &str, m: &Mc) -> f32 {
    let g = galley(ui, s, theme::MEAS_LABEL, theme::family_semibold(), m.c.muted, None);
    ui.painter().galley(pos, g, m.c.muted);
    pos.y + line_h(theme::MEAS_LABEL) + theme::MEAS_LABEL_GAP
}

/// The page. Returns what to do (worked out by the app, on the worker for the numbers).
pub fn render_measures_page(ui: &mut egui::Ui, state: &mut Shell6Ui, view: &MeasuresView) -> Option<MeasuresAction> {
    let m = colours(ui.visuals().dark_mode);
    let full = ui.max_rect();
    state.measures_page.rects.clear();
    let mut action: Option<MeasuresAction> = None;
    let read_only = state.mode.is_read_only();
    let selected: Option<MeasureEntry> = state.measure_selected.as_ref().and_then(|n| view.list.iter().find(|e| e.name == *n)).cloned();
    if state.measure_selected.is_some() && selected.is_none() {
        // deleted or renamed elsewhere (undo, Model ▸ Measures): the editor starts a new one
        state.load_measure_draft(None);
    }
    // as the prototype: with nothing picked, the first measure is open
    if state.measure_selected.is_none() && !state.measures_page.new_draft && state.formula_name.is_empty() && state.formula_input.is_empty() {
        if let Some(first) = view.list.first() {
            state.load_measure_draft(Some(first));
        }
    }
    let selected: Option<MeasureEntry> = state.measure_selected.as_ref().and_then(|n| view.list.iter().find(|e| e.name == *n)).cloned();
    ui.painter().rect_filled(full, 0.0, m.canvas);

    // ------------------------------------------------------------------ the list
    let aside = egui::Rect::from_min_max(full.min, egui::pos2((full.left() + theme::MEAS_LIST_W).min(full.right()), full.bottom()));
    ui.painter().rect_filled(aside, 0.0, m.c.surface);
    ui.painter().vline(aside.right() - 0.5, aside.y_range(), egui::Stroke::new(1.0_f32, m.c.border));
    state.measures_page.rects.push(("List".into(), aside));
    let pad = theme::MEAS_HEAD_PAD;
    let x0 = aside.left() + pad;
    let x1 = aside.right() - 1.0 - pad;
    let new_sz = button_size(ui, words::NEW, true);
    let row_h = new_sz.y.max(line_h(theme::MEAS_TITLE));
    let row_top = aside.top() + pad;
    let tg = galley(ui, &format!("{} ({})", words::TITLE, view.list.len()), theme::MEAS_TITLE, theme::family_semibold(), m.c.text, None);
    ui.painter().galley(egui::pos2(x0, row_top + (row_h - tg.size().y) / 2.0), tg, m.c.text);
    let new_r = egui::Rect::from_min_size(egui::pos2(x1 - new_sz.x, row_top + (row_h - new_sz.y) / 2.0), new_sz);
    state.measures_page.rects.push(("New".into(), new_r));
    if button(ui, new_r, words::NEW, Look::Primary, true, read_only.then_some(words::READ_ONLY), &m).clicked() {
        state.load_measure_draft(None);
        state.measures_page.new_draft = true;
    }
    let search_r = egui::Rect::from_min_size(egui::pos2(x0, row_top + row_h + theme::MEAS_HEAD_GAP), egui::vec2(x1 - x0, input_h(theme::MEAS_SEARCH_TEXT, theme::MEAS_SEARCH_PAD)));
    state.measures_page.rects.push(("Search".into(), search_r));
    text_box(ui, search_r, ui.scope_id().with("m2_search"), &mut state.measures_page.search, theme::MEAS_SEARCH_TEXT, theme::MEAS_SEARCH_PAD, egui::FontFamily::Proportional, words::SEARCH, true, &m);
    let head_bottom = search_r.bottom() + pad;
    ui.painter().hline(aside.left()..=aside.right() - 1.0, head_bottom + 0.5, egui::Stroke::new(1.0_f32, m.c.border));
    let list_r = egui::Rect::from_min_max(egui::pos2(aside.left(), head_bottom + 1.0), egui::pos2(aside.right() - 1.0, aside.bottom()));
    let shown = filtered(view.list, &state.measures_page.search);
    let mut pick: Option<MeasureEntry> = None;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list_r).layout(egui::Layout::top_down(egui::Align::Min)));
    egui::ScrollArea::vertical().id_salt("m2_list").auto_shrink([false, false]).show(&mut child, |ui| {
        let lp = theme::MEAS_LIST_PAD;
        let w = list_r.width() - 2.0 * lp;
        let ip = theme::MEAS_ITEM_PAD;
        let item_h = 2.0 + 2.0 * ip + line_h(theme::MEAS_ITEM_NAME) + theme::MEAS_ITEM_SUB_GAP + line_h(theme::MEAS_ITEM_SUB);
        let top = ui.cursor().top() + lp;
        if shown.is_empty() {
            let msg = if view.list.is_empty() { words::NO_MEASURES } else { words::NO_HITS };
            let g = ui.fonts_mut(|f| f.layout(msg.to_string(), egui::FontId::proportional(theme::MEAS_ITEM_SUB), m.c.muted, w));
            ui.painter().galley(egui::pos2(list_r.left() + lp, top), g, m.c.muted);
        }
        for (i, e) in shown.iter().enumerate() {
            let r = egui::Rect::from_min_size(egui::pos2(list_r.left() + lp, top + i as f32 * (item_h + theme::MEAS_ITEM_GAP)), egui::vec2(w, item_h));
            let on = state.measure_selected.as_deref() == Some(e.name.as_str());
            let resp = ui.interact(r, ui.scope_id().with(("m2_item", i)), egui::Sense::click());
            let (fill, stroke) = if on {
                (m.c.accent_soft, soft(m.c.accent, theme::MEAS_PICKED_BORDER_ALPHA))
            } else if resp.hovered() {
                (m.c.hover, egui::Color32::TRANSPARENT)
            } else {
                (egui::Color32::TRANSPARENT, egui::Color32::TRANSPARENT)
            };
            ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::MEAS_RADIUS_LG), fill, egui::Stroke::new(1.0_f32, stroke), egui::StrokeKind::Middle);
            let inner = r.shrink(1.0 + ip);
            let (value, tip) = item_value(e, &state.measures_page, view);
            let vg = galley(ui, &value, theme::MEAS_ITEM_VALUE, theme::family_mono_semibold(), m.c.text, None);
            let name_w = inner.width() - vg.size().x - theme::MEAS_BTN_GAP;
            let ink = if on { m.c.accent } else { m.c.text };
            let ng = galley(ui, &e.name, theme::MEAS_ITEM_NAME, theme::family_semibold(), ink, Some(name_w));
            let nh = line_h(theme::MEAS_ITEM_NAME);
            ui.painter().galley(egui::pos2(inner.left(), inner.top() + (nh - ng.size().y) / 2.0), ng, ink);
            ui.painter().galley(egui::pos2(inner.right() - vg.size().x, inner.top() + (nh - vg.size().y) / 2.0), vg, m.c.text);
            let sg = galley(ui, &item_line(e), theme::MEAS_ITEM_SUB, egui::FontFamily::Proportional, m.c.muted, Some(inner.width()));
            ui.painter().galley(egui::pos2(inner.left(), inner.top() + nh + theme::MEAS_ITEM_SUB_GAP), sg, m.c.muted);
            state.measures_page.rects.push((format!("Item {}", e.name), r));
            let resp = match tip {
                Some(t) => resp.on_hover_text(t),
                None => resp,
            };
            if resp.clicked() {
                pick = Some((*e).clone());
            }
        }
        let used = lp * 2.0 + shown.len() as f32 * (item_h + theme::MEAS_ITEM_GAP);
        ui.allocate_exact_size(egui::vec2(list_r.width(), used), egui::Sense::hover());
    });
    if let Some(e) = pick {
        state.load_measure_draft(Some(&e));
    }

    // ------------------------------------------------------------------ the editor
    let right = egui::Rect::from_min_max(egui::pos2(aside.right(), full.top()), full.max);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(right).layout(egui::Layout::top_down(egui::Align::Min)));
    egui::ScrollArea::vertical().id_salt("m2_editor").auto_shrink([false, false]).show(&mut child, |ui| {
        let p = theme::MEAS_PAGE_PAD;
        let card_w = theme::MEAS_CARD_MAX_W.min(right.width() - 2.0 * p).max(1.0);
        let left = right.left() + ((right.width() - card_w) / 2.0).max(p);
        let top = ui.cursor().top() + p;
        let bottom = editor(ui, state, view, selected.as_ref(), left, top, card_w, &m, &mut action);
        ui.allocate_exact_size(egui::vec2(right.width(), bottom - ui.cursor().top() + p), egui::Sense::hover());
    });
    action
}

/// The value of a measure in the list, and why there is none (hover).
fn item_value(e: &MeasureEntry, page: &MeasuresPageUi, view: &MeasuresView) -> (String, Option<String>) {
    if e.source != MeasureSource::Formula {
        return ("\u{2014}".to_string(), Some(words::MODEL_VALUE_TIP.to_string()));
    }
    if let Some(v) = page.values.get(&e.name) {
        return (format_measure_value(*v, &e.meta, view.unit), None);
    }
    if let Some(why) = page.value_errors.get(&e.name) {
        return ("!".to_string(), Some(why.clone()));
    }
    if !view.has_active_table {
        return ("\u{2014}".to_string(), Some(words::NEEDS_TABLE.to_string()));
    }
    ("\u{2014}".to_string(), page.values_loading.then(|| words::WORKING.to_string()))
}

/// The card and what follows it. Returns the y under the last thing drawn.
#[allow(clippy::too_many_arguments)]
fn editor(ui: &mut egui::Ui, state: &mut Shell6Ui, view: &MeasuresView, selected: Option<&MeasureEntry>, left: f32, top: f32, w: f32, m: &Mc, action: &mut Option<MeasuresAction>) -> f32 {
    let read_only = state.mode.is_read_only();
    let model = selected.filter(|e| e.source != MeasureSource::Formula);
    let c = &m.c;
    let card_bg = ui.painter().add(egui::Shape::Noop);
    let pad = theme::MEAS_CARD_PAD;
    let x0 = left + 1.0 + pad;
    let iw = w - 2.0 - 2.0 * pad;
    let x1 = x0 + iw;
    let mut y = top + 1.0 + pad;
    let gap = theme::MEAS_SECTION_GAP;
    let id = ui.scope_id().with("m2");
    let editable = !read_only;

    // ---- name, folder, live value
    let live = live_value(state, selected, view);
    let lg = caps(ui, words::LIVE, theme::MEAS_LIVE_LABEL, c.muted);
    let vg = galley(ui, &live, theme::MEAS_LIVE_VALUE, theme::family_mono_bold(), c.accent, None);
    let live_w = lg.size().x.max(vg.size().x);
    let grid_w = iw - live_w - theme::MEAS_TOP_GAP;
    let col_w = (grid_w - theme::MEAS_GRID_GAP) / 2.0;
    ui.painter().galley(egui::pos2(x1 - lg.size().x, y), lg, c.muted);
    let vy = y + line_h(theme::MEAS_LIVE_LABEL);
    ui.painter().galley(egui::pos2(x1 - vg.size().x, vy + (line_h(theme::MEAS_LIVE_VALUE) - vg.size().y) / 2.0), vg, c.accent);
    state.measures_page.rects.push(("Live value".into(), egui::Rect::from_min_size(egui::pos2(x1 - live_w, y), egui::vec2(live_w, line_h(theme::MEAS_LIVE_LABEL) + line_h(theme::MEAS_LIVE_VALUE)))));
    let fy = label(ui, egui::pos2(x0, y), words::NAME, m);
    label(ui, egui::pos2(x0 + col_w + theme::MEAS_GRID_GAP, y), words::FOLDER, m);
    let ih = input_h(theme::MEAS_INPUT_TEXT, theme::MEAS_NAME_PAD);
    let name_r = egui::Rect::from_min_size(egui::pos2(x0, fy), egui::vec2(col_w, ih));
    let folder_r = egui::Rect::from_min_size(egui::pos2(x0 + col_w + theme::MEAS_GRID_GAP, fy), egui::vec2(col_w, ih));
    state.measures_page.rects.push(("Name".into(), name_r));
    state.measures_page.rects.push(("Folder".into(), folder_r));
    let name_resp = text_box(ui, name_r, id.with("name"), &mut state.formula_name, theme::MEAS_INPUT_TEXT, theme::MEAS_NAME_PAD, theme::family_semibold(), words::NAME_HINT, editable && model.is_none(), m);
    if model.is_some() {
        name_resp.on_hover_text(words::MODEL_NAME_TIP);
    }
    text_box(ui, folder_r, id.with("folder"), &mut state.draft_folder, theme::MEAS_INPUT_TEXT, theme::MEAS_NAME_PAD, egui::FontFamily::Proportional, "", editable, m);
    y = name_r.bottom().max(vy + line_h(theme::MEAS_LIVE_VALUE)) + gap;

    // ---- the formula
    let syn_sz = button_size(ui, words::SYNTAX, true);
    let test_sz = button_size(ui, words::TEST, true);
    let head_h = syn_sz.y.max(line_h(theme::MEAS_LABEL));
    let lg = galley(ui, words::FORMULA, theme::MEAS_LABEL, theme::family_semibold(), c.muted, None);
    ui.painter().galley(egui::pos2(x0, y + (head_h - lg.size().y) / 2.0), lg, c.muted);
    let test_r = egui::Rect::from_min_size(egui::pos2(x1 - test_sz.x, y + (head_h - test_sz.y) / 2.0), test_sz);
    let syn_r = egui::Rect::from_min_size(egui::pos2(test_r.left() - theme::MEAS_BTN_GAP - syn_sz.x, test_r.top()), syn_sz);
    state.measures_page.rects.push(("Syntax".into(), syn_r));
    state.measures_page.rects.push(("Test live".into(), test_r));
    if button(ui, syn_r, words::SYNTAX, Look::Plain, true, None, m).clicked() {
        state.measures_page.show_syntax = !state.measures_page.show_syntax;
    }
    let test_off = if model.is_some() { Some(words::MODEL_VALUE_TIP) } else { None };
    if button(ui, test_r, words::TEST, Look::Primary, true, test_off, m).clicked() {
        test_live(state, view, action);
    }
    y += head_h + theme::MEAS_FORMULA_HEAD_GAP;
    let fh = theme::MEAS_FORMULA_ROWS * theme::MEAS_INPUT_TEXT * theme::MEAS_FORMULA_LEADING + 2.0 * theme::MEAS_FORMULA_PAD + 2.0;
    let formula_r = egui::Rect::from_min_size(egui::pos2(x0, y), egui::vec2(iw, fh));
    state.measures_page.rects.push(("Formula".into(), formula_r));
    let fid = id.with("formula");
    let focused = ui.memory(|mem| mem.has_focus(fid));
    ui.painter().rect(formula_r, egui::epaint::CornerRadiusF32::same(theme::MODEL_FIELD_RADIUS), c.surface, egui::Stroke::new(1.0_f32, if focused { c.accent } else { c.border }), egui::StrokeKind::Middle);
    let inner = formula_r.shrink(1.0 + theme::MEAS_FORMULA_PAD);
    let mut fchild = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    let font = egui::FontId::new(theme::MEAS_INPUT_TEXT, mono());
    if let Some(e) = model {
        // a column, ratio or plan measure: what it is, read-only (its calculation is in Model ▸ Measures)
        let text = e.summary.replace("; ", "\n");
        let g = fchild.fonts_mut(|f| f.layout(text, font.clone(), c.text2, inner.width()));
        fchild.painter().galley(inner.min, g, c.text2);
    } else {
        let mut layouter = |ui: &egui::Ui, s: &dyn egui::TextBuffer, wrap: f32| {
            let s = s.as_str();
            let mut job = egui::text::LayoutJob::simple(s.to_string(), font.clone(), c.text, wrap);
            for sec in &mut job.sections {
                sec.format.line_height = Some(theme::MEAS_INPUT_TEXT * theme::MEAS_FORMULA_LEADING);
            }
            ui.fonts_mut(|f| f.layout_job(job))
        };
        fchild.add_enabled(
            editable,
            egui::TextEdit::multiline(&mut state.formula_input)
                .id(fid)
                .frame(egui::Frame::NONE)
                .margin(egui::epaint::MarginF32::ZERO)
                .desired_width(inner.width())
                .desired_rows(theme::MEAS_FORMULA_ROWS as usize)
                .hint_text(egui::RichText::new(words::FORMULA_HINT).font(font.clone()).color(c.muted))
                .layouter(&mut layouter),
        );
    }
    y = formula_r.bottom();
    if state.measures_page.show_syntax {
        y += theme::MEAS_SYNTAX_TOP;
        y = boxed(ui, y, x0, iw, theme::MEAS_BOX_PAD, m, |ui, r| {
            let mut yy = r.top();
            for (i, l) in words::SYNTAX_LINES.iter().enumerate() {
                if i > 0 {
                    yy += theme::MEAS_SYNTAX_GAP;
                }
                let g = galley(ui, l, theme::MEAS_SYNTAX_TEXT, mono(), c.text2, Some(r.width()));
                ui.painter().galley(egui::pos2(r.left(), yy), g, c.text2);
                yy += line_h(theme::MEAS_SYNTAX_TEXT);
            }
            yy - r.top()
        });
        state.measures_page.rects.push(("Syntax box".into(), egui::Rect::from_min_max(egui::pos2(x0, formula_r.bottom()), egui::pos2(x1, y))));
    }
    y += gap;

    // ---- format, decimals, scale unit
    let col3 = (iw - 2.0 * theme::MEAS_GRID_GAP) / 3.0;
    let sy = label(ui, egui::pos2(x0, y), words::FORMAT, m);
    label(ui, egui::pos2(x0 + col3 + theme::MEAS_GRID_GAP, y), words::DECIMALS, m);
    label(ui, egui::pos2(x0 + 2.0 * (col3 + theme::MEAS_GRID_GAP), y), words::SCALE, m);
    let sh = input_h(theme::MEAS_INPUT_TEXT, theme::MEAS_SELECT_PAD);
    let fr = egui::Rect::from_min_size(egui::pos2(x0, sy), egui::vec2(col3, sh));
    let dr = fr.translate(egui::vec2(col3 + theme::MEAS_GRID_GAP, 0.0));
    let ur = dr.translate(egui::vec2(col3 + theme::MEAS_GRID_GAP, 0.0));
    state.measures_page.rects.push(("Format".into(), fr));
    state.measures_page.rects.push(("Decimals".into(), dr));
    state.measures_page.rects.push(("Scale unit".into(), ur));
    let formats: Vec<(ValueFormat, String)> = ValueFormat::ALL.iter().map(|f| (*f, f.label().to_string())).collect();
    if let Some(f) = select(ui, fr, id.with("format"), &formats, &state.draft_measure.format, editable, None, m) {
        state.draft_measure.format = f;
    }
    text_box(ui, dr, id.with("decimals"), &mut state.measures_page.decimals_text, theme::MEAS_INPUT_TEXT, theme::MEAS_SELECT_PAD, mono(), "", editable, m);
    let scales: Vec<(ScaleUnit, String)> = ScaleUnit::ALL.iter().map(|u| (*u, u.label().to_string())).collect();
    if let Some(u) = select(ui, ur, id.with("scale"), &scales, &state.draft_measure.scale, editable, None, m) {
        state.draft_measure.scale = u;
    }
    y = fr.bottom() + gap;

    // ---- kind of value
    let kind_top = y;
    y = boxed(ui, y, x0, iw, theme::MEAS_BOX_PAD, m, |ui, r| {
        let mut yy = label(ui, r.min, words::KIND, m) - theme::MEAS_LABEL_GAP + theme::MEAS_BOX_TITLE_GAP;
        let small_h = input_h(theme::MEAS_ROW_TEXT, theme::MEAS_SMALL_SELECT_PAD);
        let row_h = small_h.max(line_h(theme::MEAS_ROW_TEXT));
        let cy = yy + row_h / 2.0;
        let mut x = r.left();
        let kind_on = editable && model.is_none();
        // a weighted rate is no stock: its ticks say which dates it reads
        let rate = |c: &str| view.roles.is_rate(c);
        let is_rate = model.is_none() && micro_parquet::formula_measures::parse_formula(&state.formula_input).is_ok_and(|e| micro_parquet::formula_measures::gives_a_rate(&e, &rate));
        let kind = kind_from_formula(state, view).unwrap_or(state.draft_measure.kind);
        for k in MeasureKind::ALL {
            let name = match k {
                MeasureKind::Stock if is_rate => words::RATE_LAST,
                MeasureKind::Ratio if is_rate => words::RATE_ALL,
                // (a measure saved as a flow before keeps its tick)
                MeasureKind::Flow if is_rate && kind != k => continue,
                _ => k.label(),
            };
            let (kr, clicked) = ticked(ui, x, cy, name, theme::MEAS_ROW_TEXT, egui::FontFamily::Proportional, kind == k, true, kind_on, id.with(("kind", k.word())), m);
            state.measures_page.rects.push((format!("Kind {}", k.word()), kr));
            if clicked {
                state.draft_measure.kind = k;
                state.measures_page.kind_picked = true;
            }
            x = kr.right() + theme::MEAS_ROW_GAP;
        }
        let across = match model {
            Some(e) => e.across,
            None => (kind == MeasureKind::Stock && !is_rate).then_some(state.draft_measure.across_dates),
        };
        if let Some(a) = across {
            x += theme::MEAS_ACROSS_GAP;
            let ag = galley(ui, words::ACROSS, theme::MEAS_ROW_TEXT, egui::FontFamily::Proportional, c.muted, None);
            let aw = ag.size().x;
            ui.painter().galley(egui::pos2(x, cy - ag.size().y / 2.0), ag, c.muted);
            x += aw + theme::MEAS_ROW_GAP;
            let items: Vec<(AcrossDates, String)> = AcrossDates::ALL.iter().map(|a| (*a, a.label().to_string())).collect();
            let sw = items.iter().map(|(_, l)| galley(ui, l, theme::MEAS_ROW_TEXT, egui::FontFamily::Proportional, c.text, None).size().x).fold(0.0, f32::max)
                + 3.0 * theme::MODEL_FIELD_PAD.x
                + theme::MODEL_FIELD_TEXT
                + 4.0;
            let ar = egui::Rect::from_min_size(egui::pos2(x, cy - small_h / 2.0), egui::vec2(sw, small_h));
            state.measures_page.rects.push(("Across dates".into(), ar));
            let tip = model.map(|_| words::KIND_FOLLOWS);
            if let Some(v) = select(ui, ar, id.with("across"), &items, &a, editable && model.is_none(), tip, m) {
                state.draft_measure.across_dates = v;
            }
            x = ar.right() + theme::MEAS_ROW_GAP;
            // a table with more than one date column: which one the balances are on
            if model.is_none() && view.date_columns.len() > 1 {
                let dg = galley(ui, words::DATE_COLUMN, theme::MEAS_ROW_TEXT, egui::FontFamily::Proportional, c.muted, None);
                if x + dg.size().x + sw > r.right() {
                    yy += row_h + theme::MEAS_NOTE_GAP;
                    x = r.left();
                }
                let dcy = yy + row_h / 2.0;
                let dw0 = dg.size().x;
                ui.painter().galley(egui::pos2(x, dcy - dg.size().y / 2.0), dg, c.muted);
                x += dw0 + theme::MEAS_ROW_GAP;
                let mut items: Vec<(String, String)> = vec![(String::new(), words::DATE_FROM_NAMES.to_string())];
                items.extend(view.date_columns.iter().map(|d| (d.clone(), d.clone())));
                let dw = (r.right() - x).min(sw * 1.6).max(sw);
                let dr = egui::Rect::from_min_size(egui::pos2(x, dcy - small_h / 2.0), egui::vec2(dw, small_h));
                state.measures_page.rects.push(("Date column".into(), dr));
                if let Some(v) = select(ui, dr, id.with("date_col"), &items, &state.draft_date_column, editable, None, m) {
                    state.draft_date_column = v;
                }
            }
        }
        yy += row_h + theme::MEAS_NOTE_GAP;
        let note = if model.is_some() { format!("{} {}", words::KIND_NOTE, words::KIND_FOLLOWS) } else if is_rate { words::RATE_NOTE.to_string() } else { words::KIND_NOTE.to_string() };
        let g = ui.fonts_mut(|f| f.layout(note, egui::FontId::proportional(theme::MEAS_NOTE), c.muted, r.width()));
        let gh = g.size().y.max(line_h(theme::MEAS_NOTE));
        ui.painter().galley(egui::pos2(r.left(), yy), g, c.muted);
        yy + gh - r.top()
    });
    state.measures_page.rects.push(("Kind box".into(), egui::Rect::from_min_max(egui::pos2(x0, kind_top), egui::pos2(x1, y))));
    y += gap;

    // ---- time presets
    let py = label(ui, egui::pos2(x0, y), words::PRESETS, m) - theme::MEAS_LABEL_GAP + theme::MEAS_BOX_TITLE_GAP;
    let chip_h = 2.0 + 2.0 * theme::MEAS_CHIP_PAD.y + line_h(theme::MEAS_CHIP_TEXT);
    let mut x = x0;
    let mut cy_top = py;
    for preset in TimePreset::ALL {
        let g = galley(ui, preset.label(), theme::MEAS_CHIP_TEXT, egui::FontFamily::Proportional, c.text, None);
        let cw = 2.0 + 2.0 * theme::MEAS_CHIP_PAD.x + theme::MEAS_TICK + theme::MEAS_CHIP_INNER_GAP + g.size().x;
        if x + cw > x1 && x > x0 {
            x = x0;
            cy_top += chip_h + theme::MEAS_CHIP_GAP;
        }
        let r = egui::Rect::from_min_size(egui::pos2(x, cy_top), egui::vec2(cw, chip_h));
        state.measures_page.rects.push((format!("Preset {}", preset.label()), r));
        ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::MEAS_RADIUS_LG), c.elevated, egui::Stroke::new(1.0_f32, c.border), egui::StrokeKind::Middle);
        let on = state.draft_measure.time_presets.contains(&preset);
        let t = egui::Rect::from_center_size(egui::pos2(r.left() + 1.0 + theme::MEAS_CHIP_PAD.x + theme::MEAS_TICK / 2.0, r.center().y), egui::vec2(theme::MEAS_TICK, theme::MEAS_TICK));
        tick(ui, t, on, false, editable, m);
        ui.painter().galley(egui::pos2(t.right() + theme::MEAS_CHIP_INNER_GAP, r.center().y - g.size().y / 2.0), g, c.text);
        let resp = ui.interact(r, id.with(("preset", preset.label())), if editable { egui::Sense::click() } else { egui::Sense::hover() });
        if editable && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            if on {
                state.draft_measure.time_presets.retain(|p| *p != preset);
            } else {
                state.draft_measure.time_presets.push(preset);
            }
        }
        x = r.right() + theme::MEAS_CHIP_GAP;
    }
    y = cy_top + chip_h + gap;

    // ---- targets
    let rag_top = y;
    y = boxed(ui, y, x0, iw, theme::MEAS_RAG_PAD, m, |ui, r| {
        let lh = line_h(theme::MEAS_ROW_TEXT);
        let (tr, clicked) = ticked(ui, r.left(), r.top() + lh / 2.0, words::RAG, theme::MEAS_ROW_TEXT, theme::family_semibold(), state.draft_rag_enabled, false, editable, id.with("rag"), m);
        state.measures_page.rects.push(("Targets".into(), tr));
        if clicked {
            state.draft_rag_enabled = !state.draft_rag_enabled;
        }
        let mut yy = r.top() + lh;
        if state.draft_rag_enabled {
            yy += theme::MEAS_RAG_GAP + theme::MEAS_RAG_GRID_TOP;
            let half = (r.width() - theme::MEAS_GRID_GAP) / 2.0;
            for (i, (lab, text)) in [(words::GREEN, &mut state.draft_rag_green), (words::AMBER, &mut state.draft_rag_red)].into_iter().enumerate() {
                let lx = r.left() + i as f32 * (half + theme::MEAS_GRID_GAP);
                let g = galley(ui, lab, theme::MEAS_NOTE, egui::FontFamily::Proportional, c.muted, None);
                ui.painter().galley(egui::pos2(lx, yy), g, c.muted);
                let br = egui::Rect::from_min_size(egui::pos2(lx, yy + line_h(theme::MEAS_NOTE) + theme::MEAS_LABEL_GAP), egui::vec2(half, input_h(theme::MEAS_INPUT_TEXT, theme::MEAS_RAG_INPUT_PAD)));
                state.measures_page.rects.push((lab.to_string(), br));
                text_box(ui, br, id.with(("rag_box", i)), text, theme::MEAS_INPUT_TEXT, theme::MEAS_RAG_INPUT_PAD, mono(), "", editable, m);
            }
            yy += line_h(theme::MEAS_NOTE) + theme::MEAS_LABEL_GAP + input_h(theme::MEAS_INPUT_TEXT, theme::MEAS_RAG_INPUT_PAD);
        }
        yy - r.top()
    });
    state.measures_page.rects.push(("Targets box".into(), egui::Rect::from_min_max(egui::pos2(x0, rag_top), egui::pos2(x1, y))));
    y += gap;

    // ---- the app's own row: save, delete, explain, send (the prototype edits live and has none)
    y = footer(ui, state, view, selected, model, x0, x1, y, m, action);
    let card = egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(left + w, y + pad + 1.0));
    let shadow = egui::epaint::Shadow { offset: [0, (theme::MEAS_SHADOW_SM.0) as i8], blur: (theme::MEAS_SHADOW_SM.1) as u8, spread: 0, color: if m.dark { egui::Color32::from_black_alpha(theme::MEAS_SHADOW_SM.2 * 3) } else { egui::Color32::from_rgba_unmultiplied(15, 23, 42, theme::MEAS_SHADOW_SM.2) } };
    let rounding = egui::epaint::CornerRadiusF32::same(theme::MEAS_CARD_RADIUS);
    ui.painter().set(card_bg, egui::Shape::Vec(vec![shadow.as_shape(card, rounding).into(), egui::epaint::RectShape::new(card, rounding, c.surface, egui::Stroke::new(1.0_f32, c.border), egui::StrokeKind::Middle).into()]));
    state.measures_page.rects.push(("Card".into(), card));
    let mut bottom = card.bottom();
    if state.measures_page.show_explain && !state.explain_for.is_empty() {
        bottom = explain_card(ui, state, view, left, bottom + gap, w, m);
    }
    bottom
}

/// The value in "Live Evaluated Value": the test just run, else the saved measure's value on the open table.
fn live_value(state: &Shell6Ui, selected: Option<&MeasureEntry>, view: &MeasuresView) -> String {
    let name = state.formula_name.trim();
    if state.formula_testing && state.explain_for == if name.is_empty() { words::NAME_HINT } else { name } {
        return "\u{2026}".to_string();
    }
    let meta = state.build_draft_meta().unwrap_or_else(|_| state.draft_measure.clone());
    if let Some(Ok(x)) = &state.measure_explain {
        if x.name == if name.is_empty() { words::NAME_HINT } else { name } {
            if let Some(v) = x.value.as_number() {
                return format_measure_value(v, &meta, view.unit);
            }
        }
    }
    match selected {
        Some(e) if e.source == MeasureSource::Formula => match state.measures_page.values.get(&e.name) {
            Some(v) => format_measure_value(*v, &meta, view.unit),
            None => "\u{2014}".to_string(),
        },
        _ => "\u{2014}".to_string(),
    }
}

/// A new measure that averages a rate column starts in percent (its Format box says so, and can be changed after the save).
fn suggest_percent(state: &mut Shell6Ui, view: &MeasuresView) {
    if state.measure_selected.is_some() || state.draft_measure.format != ValueFormat::default() {
        return;
    }
    let rate = |c: &str| view.roles.is_rate(c);
    if micro_parquet::formula_measures::parse_formula(&state.formula_input).is_ok_and(|e| micro_parquet::formula_measures::gives_a_rate(&e, &rate)) {
        state.draft_measure.format = ValueFormat::Percent;
    }
}

/// The kind a new measure starts with. One that adds up a balance (or weighs a rate by one) is a Stock on a table with a snapshot date:
/// a balance is never added across dates. Any other rate is worked out on every row. A formula that also reads another amount is a flow.
/// `None`: the measure is saved already, or the user picked its kind.
fn kind_from_formula(state: &Shell6Ui, view: &MeasuresView) -> Option<MeasureKind> {
    let (kind, given) = (state.draft_measure.kind, state.measures_page.kind_given);
    if state.measure_selected.is_some() || state.measures_page.kind_picked || (kind != MeasureKind::default() && Some(kind) != given) {
        return None;
    }
    let Ok(expr) = micro_parquet::formula_measures::parse_formula(&state.formula_input) else { return Some(MeasureKind::default()) };
    let read: Vec<String> = micro_parquet::formula_measures::referenced_columns(&Default::default(), &expr);
    let own = |c: &String| c.rsplit(" \u{b7} ").next().unwrap_or(c).to_string();
    let balance = read.iter().any(|c| view.roles.is_balance(&own(c)));
    if balance && read.iter().all(|c| view.roles.is_balance(&own(c)) || view.roles.is_rate(&own(c))) && micro_parquet::measures::snapshot_column(view.date_columns, None).is_some() {
        return Some(MeasureKind::Stock);
    }
    let rate = micro_parquet::formula_measures::gives_a_rate(&expr, &|c: &str| view.roles.is_rate(c));
    Some(if rate { MeasureKind::Ratio } else { MeasureKind::default() })
}

fn suggest_kind(state: &mut Shell6Ui, view: &MeasuresView) {
    if let Some(k) = kind_from_formula(state, view) {
        (state.draft_measure.kind, state.measures_page.kind_given) = (k, Some(k));
    }
}

/// "▶ Test live": the formula in the editor, worked out on the open table (not saved).
fn test_live(state: &mut Shell6Ui, view: &MeasuresView, action: &mut Option<MeasuresAction>) {
    suggest_percent(state, view);
    suggest_kind(state, view);
    match state.build_draft_meta() {
        Err(why) => state.formula_preview = Some(format!("Error: {why}")),
        Ok(_) if !view.has_active_table => state.formula_preview = Some(format!("Error: {}", words::NEEDS_TABLE)),
        Ok(meta) => {
            state.formula_testing = true;
            state.formula_preview = None;
            state.measure_explain = None;
            state.measures_page.show_explain = false;
            let name = if state.formula_name.trim().is_empty() { words::NAME_HINT.to_string() } else { state.formula_name.trim().to_string() };
            state.explain_for = name.clone();
            *action = Some(MeasuresAction::TestLive { name, formula: state.formula_input.clone(), meta });
        }
    }
}

/// The buttons under the card and the message of the last one. Returns the y under them.
#[allow(clippy::too_many_arguments)]
fn footer(ui: &mut egui::Ui, state: &mut Shell6Ui, view: &MeasuresView, selected: Option<&MeasureEntry>, model: Option<&MeasureEntry>, x0: f32, x1: f32, y: f32, m: &Mc, action: &mut Option<MeasuresAction>) -> f32 {
    let read_only = state.mode.is_read_only();
    let ro = read_only.then_some(words::READ_ONLY);
    let mut x = x0;
    let mut row_h: f32 = 0.0;
    let mut put = |ui: &mut egui::Ui, label: &str, look: Look, off: Option<&str>, rects: &mut Vec<(String, egui::Rect)>| {
        let sz = button_size(ui, label, true);
        let r = egui::Rect::from_min_size(egui::pos2(x, y), sz);
        x += sz.x + theme::MEAS_BTN_GAP;
        row_h = row_h.max(sz.y);
        rects.push((label.to_string(), r));
        (button(ui, r, label, look, true, off, m).clicked(), r)
    };
    let mut rects = std::mem::take(&mut state.measures_page.rects);
    if put(ui, words::SAVE, Look::Primary, ro, &mut rects).0 {
        suggest_percent(state, view);
        suggest_kind(state, view);
        match state.build_draft_meta() {
            Err(why) => state.formula_preview = Some(format!("Error: {why}")),
            Ok(meta) => {
                *action = Some(match model {
                    Some(e) => MeasuresAction::SaveMeta { name: e.name.clone(), meta },
                    None => MeasuresAction::SaveFormula { original: state.measure_selected.clone(), name: state.formula_name.trim().to_string(), formula: state.formula_input.clone(), meta },
                });
            }
        }
    }
    if let (Some(e), None) = (selected, model) {
        if put(ui, words::DELETE, Look::Danger, ro, &mut rects).0 {
            *action = Some(MeasuresAction::DeleteFormula(e.name.clone()));
        }
    }
    if let Some(e) = selected {
        if put(ui, words::EXPLAIN, Look::Plain, None, &mut rects).0 {
            state.explain_for = e.name.clone();
            state.measures_page.show_explain = true;
            state.formula_preview = None;
            if e.source == MeasureSource::Formula {
                if view.has_active_table {
                    state.measure_explain = None;
                    state.formula_testing = true;
                    *action = Some(MeasuresAction::Explain(e.name.clone()));
                } else {
                    state.measure_explain = Some(Err(words::NEEDS_TABLE.to_string()));
                }
            }
        }
    }
    if let (Some(e), None) = (selected, model) {
        let (clicked, r) = put(ui, words::SEND, Look::Plain, ro, &mut rects);
        let pid = ui.scope_id().with("m2_send");
        if clicked {
            egui::Popup::toggle_id(ui, pid);
        }
        let resp = ui.interact(r, ui.scope_id().with("m2_send_anchor"), egui::Sense::hover());
        crate::ui::kit::overlays::popup_beside(pid, &resp, false, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_min_width(r.width() * 1.6);
            let card = ui.add_enabled(view.has_active_table, egui::Button::new(words::SEND_KPI)).on_disabled_hover_text(words::NEEDS_TABLE);
            if card.clicked() {
                *action = Some(MeasuresAction::SendToKpi(e.name.clone()));
            }
            if ui.button(words::SEND_REPORT).clicked() {
                *action = Some(MeasuresAction::SendToReport(e.name.clone()));
            }
        });
    }
    if model.is_some() && view.can_make_model_measures && put(ui, words::CHANGE_CALC, Look::Plain, ro, &mut rects).0 {
        *action = Some(MeasuresAction::EditModelMeasure);
    }
    state.measures_page.rects = rects;
    let mut y = y + row_h;
    let msg = if state.formula_testing { Some(words::WORKING.to_string()) } else { state.formula_preview.clone() };
    if let Some(msg) = msg {
        let bad = msg.starts_with("Error");
        let ink = if bad { m.bad } else { m.c.text2 };
        let g = ui.fonts_mut(|f| f.layout(msg, egui::FontId::proportional(theme::MEAS_NOTE), ink, x1 - x0));
        y += theme::MEAS_NOTE_GAP;
        let r = egui::Rect::from_min_size(egui::pos2(x0, y), g.size());
        state.measures_page.rects.push(("Message".into(), r));
        y += g.size().y;
        ui.painter().galley(r.min, g, ink);
    }
    y
}

/// "How is this worked out?" under the card: the value, the formula, the rows read, the filters, each part and the first rows.
fn explain_card(ui: &mut egui::Ui, state: &mut Shell6Ui, view: &MeasuresView, left: f32, top: f32, w: f32, m: &Mc) -> f32 {
    let c = &m.c;
    let pad = theme::MEAS_CARD_PAD;
    let r = egui::Rect::from_min_size(egui::pos2(left, top), egui::vec2(w, 0.0)).shrink2(egui::vec2(pad + 1.0, 0.0));
    let bg = ui.painter().add(egui::Shape::Noop);
    let inner = egui::Rect::from_min_max(egui::pos2(r.left(), top + pad + 1.0), egui::pos2(r.right(), top + 10_000.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    child.spacing_mut().item_spacing.y = theme::MEAS_LABEL_GAP;
    let title = words::explain_title(&state.explain_for);
    child.label(egui::RichText::new(title).font(egui::FontId::new(theme::MEAS_TITLE, theme::family_semibold())).color(c.text));
    let small = |ui: &mut egui::Ui, s: &str, ink: egui::Color32| {
        ui.add(egui::Label::new(egui::RichText::new(s).size(theme::MEAS_NOTE + 1.0).color(ink)).wrap());
    };
    let model_entry = view.list.iter().find(|e| e.name == state.explain_for && e.source != MeasureSource::Formula);
    if let Some(e) = model_entry {
        for line in e.summary.split("; ") {
            small(&mut child, line, c.text);
        }
        small(&mut child, &format!("{}. {}", e.kind.label(), words::MODEL_VALUE_TIP), c.muted);
    } else {
        match &state.measure_explain {
            None => {
                child.horizontal(|ui| {
                    ui.spinner();
                    small(ui, words::WORKING, c.muted);
                });
            }
            Some(Err(why)) => small(&mut child, why, m.bad),
            Some(Ok(x)) => explanation_body(&mut child, x, view, state, m),
        }
    }
    let h = child.min_rect().height();
    let card = egui::Rect::from_min_size(egui::pos2(left, top), egui::vec2(w, h + 2.0 * pad + 2.0));
    ui.painter().set(bg, egui::epaint::RectShape::new(card, egui::epaint::CornerRadiusF32::same(theme::MEAS_CARD_RADIUS), c.surface, egui::Stroke::new(1.0_f32, c.border), egui::StrokeKind::Middle));
    state.measures_page.rects.push(("Explanation".into(), card));
    card.bottom()
}

fn explanation_body(ui: &mut egui::Ui, x: &Explanation, view: &MeasuresView, state: &Shell6Ui, m: &Mc) {
    let c = &m.c;
    let meta = state.build_draft_meta().unwrap_or_else(|_| state.draft_measure.clone());
    let value = x.value.as_number().map(|v| format_measure_value(v, &meta, view.unit)).unwrap_or_else(|| x.value_text.clone());
    let note = theme::MEAS_NOTE + 1.0;
    let text = |ui: &mut egui::Ui, s: &str, ink: egui::Color32| {
        ui.add(egui::Label::new(egui::RichText::new(s).size(note).color(ink)).wrap());
    };
    ui.label(egui::RichText::new(value).font(egui::FontId::new(theme::MEAS_LIVE_VALUE * 0.8, theme::family_mono_bold())).color(c.accent));
    ui.label(egui::RichText::new(&x.formula).font(egui::FontId::new(theme::MEAS_INPUT_TEXT, mono())).color(c.text));
    let rows = |n: usize| micro_parquet::models::format_with_commas(n as f64, 0);
    text(ui, &format!("{} \u{b7} reads {} of {} rows of the open table (the whole table after its steps, total rows left out)", x.kind.label(), rows(x.rows_read), rows(x.table_rows)), c.muted);
    if let Some(n) = &x.stock_note {
        text(ui, n, c.muted);
    }
    ui.label(egui::RichText::new("Filters").font(egui::FontId::new(theme::MEAS_LABEL, theme::family_semibold())).color(c.muted));
    if x.filters.is_empty() {
        text(ui, "None: every row it reads counts.", c.text2);
    }
    for f in &x.filters {
        text(ui, &format!("\u{2022} {}", f), c.text2);
    }
    ui.label(egui::RichText::new("Step by step").font(egui::FontId::new(theme::MEAS_LABEL, theme::family_semibold())).color(c.muted));
    egui::Grid::new("m2_explain_parts").num_columns(2).spacing([theme::MEAS_TOP_GAP, theme::MEAS_SYNTAX_GAP]).show(ui, |ui| {
        for l in &x.lines {
            ui.horizontal(|ui| {
                ui.add_space(l.depth as f32 * theme::MEAS_TOP_GAP);
                ui.label(egui::RichText::new(&l.text).size(note).color(c.text));
            });
            ui.label(egui::RichText::new(&l.value).font(egui::FontId::new(note, mono())).color(c.text));
            ui.end_row();
        }
    });
    for n in &x.notes {
        text(ui, n, c.warn);
    }
    if !x.sample_columns.is_empty() {
        ui.label(egui::RichText::new(format!("Its rows (first {} of {})", x.sample.len(), rows(x.rows_read))).font(egui::FontId::new(theme::MEAS_LABEL, theme::family_semibold())).color(c.muted));
        egui::ScrollArea::horizontal().id_salt("m2_explain_rows").show(ui, |ui| {
            egui::Grid::new("m2_explain_rows_grid").striped(true).spacing([theme::MEAS_TOP_GAP, theme::MEAS_ITEM_SUB_GAP]).show(ui, |ui| {
                for h in &x.sample_columns {
                    ui.label(egui::RichText::new(h).font(egui::FontId::new(note, theme::family_semibold())).color(c.text));
                }
                ui.end_row();
                for r in &x.sample {
                    for v in r {
                        ui.label(egui::RichText::new(v).font(egui::FontId::new(note, mono())).color(c.text));
                    }
                    ui.end_row();
                }
            });
        });
    }
}

// ------------------------------------------------------------------------------------------------ the app side

impl MicroParquetApp {
    /// The Measures page over the whole panel, and what it asked for.
    pub(crate) fn render_measures_live(&mut self, ui: &mut egui::Ui) {
        self.measure_values_tick();
        let list = self.project.model.measure_list();
        let has_active_table = self.tabs.get(self.active_tab).is_some();
        let date_columns: Vec<String> = self.table_to_start_from().and_then(|i| self.tabs.get(i)).map(crate::ui::visuals_shelf::date_columns).unwrap_or_default();
        let view = MeasuresView { list: &list, has_active_table, date_columns: &date_columns, can_make_model_measures: self.project.active, unit: self.num_format.scale(), roles: micro_parquet::treat_as::Roles::of_sources(self.tabs.iter().map(|t| &t.source)) };
        // the page owns its padding: it fills the whole central panel, under the panel's own margin
        let mg = theme::MARGIN_CENTRAL;
        let full = egui::Rect::from_min_max(ui.max_rect().min - egui::vec2(mg.left, mg.top), ui.max_rect().max + egui::vec2(mg.right, mg.bottom));
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::top_down(egui::Align::Min)));
        page.set_clip_rect(full.intersect(ui.clip_rect().expand2(egui::vec2(mg.left, mg.top))));
        let action = render_measures_page(&mut page, &mut self.shell6, &view);
        if let Some(a) = action {
            match self.apply_measures_action(a) {
                Ok(msg) if msg.is_empty() => {}
                Ok(msg) => self.shell6.formula_preview = Some(msg),
                Err(why) => {
                    self.shell6.formula_testing = false;
                    self.shell6.formula_preview = Some(format!("Error: {why}"));
                }
            }
        }
    }

    /// Ctrl+K picked a measure: the Measures page with it open.
    pub(crate) fn open_palette_measure(&mut self, name: &str) {
        self.activate_panel6(micro_parquet::shell6::Panel6::Measures);
        let list = self.project.model.measure_list();
        if let Some(e) = list.iter().find(|e| e.name == name) {
            self.shell6.load_measure_draft(Some(e));
        }
    }

    /// Ctrl+K picked a field of another open table: that table, on the Data page, with the column in the inspector.
    pub(crate) fn open_palette_field(&mut self, tab_id: u64, column: &str) {
        let Some(i) = self.tabs.iter().position(|t| t.id == tab_id) else {
            self.status_message = format!("The table with '{}' is not open any more.", column);
            return;
        };
        self.activate_panel6(micro_parquet::shell6::Panel6::Data);
        self.active_tab = i;
        self.select_column(column);
    }

    /// The table the list's values are worked out on.
    fn report_measures_tab(&self) -> Option<usize> {
        let first = self.project.model.formula_measures.first().map(|f| self.measure_tab_for(&f.name, None).0);
        let all_on_one = first.filter(|i| self.project.model.formula_measures.iter().all(|f| self.measure_tab_for(&f.name, None).0 == *i));
        all_on_one.or_else(|| self.table_to_start_from()).or((self.active_tab < self.tabs.len()).then_some(self.active_tab))
    }

    /// The list's values: every formula measure worked out on the open table (on the worker), again when the table, its steps or
    /// the measures changed. The same job and engine path as the report's measures, so the numbers agree.
    pub(crate) fn measure_values_tick(&mut self) {
        let page = &self.shell6.measures_page;
        if self.project.model.formula_measures.is_empty() {
            return;
        }
        // the table the measures read (the report's choice), not a visual or a lookup table that happens to be open
        let Some(tab) = self.report_measures_tab().and_then(|i| self.tabs.get(i)) else { return };
        let n = tab.exec_steps.min(tab.steps.len());
        let sig = format!("{}:{}:{}:{:?}:{:?}", tab.id, n, tab.total_rows, &tab.steps[..n], self.project.model.formula_measures);
        if page.values_sig == sig || page.values_loading {
            return;
        }
        let req = micro_parquet::tab_jobs::ReportMeasuresRequest {
            tab_id: tab.id,
            tab_key: self.formula_key(tab.id),
            sig: sig.clone(),
            source: tab.source.clone(),
            steps: tab.steps[..n].to_vec(),
            temp_dir: self.paths.temp_dir.clone(),
            engine: self.project.model.formula_engine().0,
            metas: self.project.model.formula_metas(),
            as_of_col: None,
        };
        let title = tab.title.clone();
        let page = &mut self.shell6.measures_page;
        page.values_loading = true;
        page.values_sig = sig;
        self.jobs.submit(
            micro_parquet::jobs::JobKey::tab(micro_parquet::jobs::JobKind::MeasureValues, req.tab_id),
            format!("Work out the measures on {}", title),
            true,
            move |ctx| micro_parquet::tab_jobs::compute_report_measures_full(req, ctx).map(|r| micro_parquet::tab_jobs::JobOutput::MeasureValues(Box::new(r))),
        );
    }
}
