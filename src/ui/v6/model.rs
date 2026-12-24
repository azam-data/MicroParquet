//! v6 M1: the Model page, matched to the prototype's `renderModelWorkspace` (Pivotry-v6.html): a header row, a dot-grid canvas with
//! one card per table (drag a card by its head) and a curved connector per link (click it to edit the link), and the inspector on the
//! right: the active links, the key check with the unmatched keys and their sum, the calendar and as-of date, and the set-up steps.
//!
//! Screen code only: the key check runs in the engine (`micro_parquet::model`), its result comes from the app's link runtime, and
//! every change (a link, the as-of date, the fiscal year) goes through the one change path as an undoable step.

use crate::ui::emoji;
use crate::ui::prelude::*;
use crate::ui::v6::words::model as w;
use crate::ui::v6::{shell_colours, ShellColours};
use micro_parquet::model::{self, AsOf, LinkStatus};
use micro_parquet::workspace::{ModelStep, StepState};
use std::collections::HashMap;
use std::sync::Arc;

/// What a table is in the model, as its card's badge says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind {
    /// A data table some link reads from.
    Fact,
    /// A table some link looks up.
    Lookup,
    /// The model calendar.
    Date,
    /// A table no link uses yet.
    Table,
}

impl CardKind {
    pub fn word(self) -> &'static str {
        match self {
            CardKind::Fact => w::FACT,
            CardKind::Lookup => w::LOOKUP,
            CardKind::Date => w::DATE,
            CardKind::Table => w::TABLE,
        }
    }
}

/// One table card: the project key (or `#id` for a tab not in a project yet), its title, its columns and which of them are keys.
#[derive(Clone, Debug)]
pub struct CardTable {
    pub key: String,
    pub title: String,
    pub kind: CardKind,
    /// (name, kind word), in the table's order.
    pub columns: Vec<(String, String)>,
    pub keys: Vec<String>,
}

/// A connector: from the lookup (the "1" side) to the data table (the "*" side). `link` is the link's place in the model's links;
/// `None` is the calendar's date link (changed in Calendar set-up).
#[derive(Clone, Debug, PartialEq)]
pub struct Connector {
    pub from: String,
    pub to: String,
    pub link: Option<usize>,
}

/// The page's own state: where each card is (by key), the card being dragged, the relationship dialog and the as-of box.
#[derive(Default, Debug)]
pub struct ModelPageUi {
    pub pos: HashMap<String, egui::Pos2>,
    /// A card was dragged: from then on the cards stay where they are until Auto-Layout.
    pub by_hand: bool,
    pub dialog: Option<crate::ui::v6::model_link::LinkDialog>,
    /// The as-of date being typed (`None`: the box shows the date in force).
    pub as_of_edit: Option<String>,
    pub as_of_error: String,
}

/// What a click on the page asks for, done after drawing (tests send them too).
pub(crate) enum ModelAct {
    NewLink,
    EditLink(usize),
    Step(Option<ModelStep>),
    AutoLayout,
    SetAsOf(String),
    SetFiscalStart(u32),
}

// ------------------------------------------------------------------------------------------------ geometry (pure, tested)

/// The prototype's line box: text `size` px high takes 1.5 × its size.
pub(crate) fn line_h(size: f32) -> f32 {
    size * theme::SHELL_LINE
}

/// The height of a card with `n` columns: border, head (the badge is its tallest part), and the body up to its 210 px cap.
pub fn card_height(n: usize) -> f32 {
    let badge = line_h(theme::MODEL_BADGE_TEXT) + 2.0 * theme::MODEL_BADGE_PAD.y + 2.0;
    let head = badge.max(line_h(theme::MODEL_CARD_NAME)) + 2.0 * theme::MODEL_CARD_HEAD_PAD.y + 1.0;
    2.0 + head + body_height(n)
}

fn row_height() -> f32 {
    line_h(theme::MODEL_ROW_TEXT) + 2.0 * theme::MODEL_ROW_PAD.y
}

fn body_height(n: usize) -> f32 {
    let rows = n as f32 * row_height() + n.saturating_sub(1) as f32 * theme::MODEL_ROW_GAP;
    (2.0 * theme::MODEL_CARD_BODY_PAD + rows).min(theme::MODEL_CARD_BODY_MAX_H)
}

fn head_height() -> f32 {
    card_height(0) - 2.0 - body_height(0)
}

/// `autoArrangeModel`: the calendar above the fact tables in the middle, lookups taking turns left and right, tables with no link in a
/// fourth column. Each kind stacks downwards with a gap. Positions are on the canvas, from its top left corner.
pub fn star_layout(cards: &[(String, CardKind, f32)]) -> HashMap<String, egui::Pos2> {
    let mut out = HashMap::new();
    // no links yet: the tables go side by side across the canvas (the star's columns), not stacked in its last column
    if cards.iter().all(|c| c.1 == CardKind::Table) {
        let xs = [theme::MODEL_AUTO_LEFT_X, theme::MODEL_AUTO_MID_X, theme::MODEL_AUTO_RIGHT_X, theme::MODEL_AUTO_OTHER_X];
        let mut y = theme::MODEL_AUTO_LOOKUP_Y;
        for row in cards.chunks(xs.len()) {
            for ((key, _, _), x) in row.iter().zip(xs) {
                out.insert(key.clone(), egui::pos2(x, y));
            }
            y += row.iter().fold(0.0_f32, |m, c| m.max(c.2)) + theme::MODEL_AUTO_GAP;
        }
        return out;
    }
    let (mut left_y, mut right_y, mut other_y) = (theme::MODEL_AUTO_LOOKUP_Y, theme::MODEL_AUTO_LOOKUP_Y, theme::MODEL_AUTO_CAL_Y);
    // the fact tables start under the calendar (the app's calendar has more columns than the prototype's, so it can be taller)
    let cal_bottom = cards.iter().filter(|c| c.1 == CardKind::Date).fold(theme::MODEL_AUTO_CAL_Y, |y, c| y + c.2 + theme::MODEL_AUTO_GAP) - theme::MODEL_AUTO_GAP;
    let (mut cal_y, mut fact_y) = (theme::MODEL_AUTO_CAL_Y, theme::MODEL_AUTO_FACT_Y.max(cal_bottom + theme::MODEL_AUTO_UNDER_CAL));
    let mut lookups = 0usize;
    for (key, kind, h) in cards {
        let p = match kind {
            CardKind::Date => {
                let p = egui::pos2(theme::MODEL_AUTO_MID_X, cal_y);
                cal_y += h + theme::MODEL_AUTO_GAP;
                p
            }
            CardKind::Fact => {
                let p = egui::pos2(theme::MODEL_AUTO_MID_X, fact_y);
                fact_y += h + theme::MODEL_AUTO_GAP;
                p
            }
            CardKind::Lookup => {
                lookups += 1;
                if lookups % 2 == 1 {
                    let p = egui::pos2(theme::MODEL_AUTO_LEFT_X, left_y);
                    left_y += h + theme::MODEL_AUTO_GAP;
                    p
                } else {
                    let p = egui::pos2(theme::MODEL_AUTO_RIGHT_X, right_y);
                    right_y += h + theme::MODEL_AUTO_GAP;
                    p
                }
            }
            CardKind::Table => {
                let p = egui::pos2(theme::MODEL_AUTO_OTHER_X, other_y);
                other_y += h + theme::MODEL_AUTO_GAP;
                p
            }
        };
        out.insert(key.clone(), p);
    }
    out
}

/// `drawModelConnectors`: the curve from card `a` (the lookup) to card `b` (the data table), from the edge that faces the other card,
/// with its control points pulled out `max(48, 45%)` sideways or `max(40, 45%)` up or down. Returns [start, control 1, control 2, end].
pub fn connector_points(a: egui::Rect, b: egui::Rect) -> [egui::Pos2; 4] {
    let (ac, bc) = (a.center(), b.center());
    let (dx, dy) = (bc.x - ac.x, bc.y - ac.y);
    if dx.abs() >= dy.abs() {
        let (x1, x2) = if dx >= 0.0 { (a.right(), b.left()) } else { (a.left(), b.right()) };
        let off = theme::MODEL_BEND_MIN_X.max((x2 - x1).abs() * theme::MODEL_BEND_SHARE);
        let s = if dx >= 0.0 { 1.0 } else { -1.0 };
        [egui::pos2(x1, ac.y), egui::pos2(x1 + s * off, ac.y), egui::pos2(x2 - s * off, bc.y), egui::pos2(x2, bc.y)]
    } else {
        let (y1, y2) = if dy >= 0.0 { (a.bottom(), b.top()) } else { (a.top(), b.bottom()) };
        let off = theme::MODEL_BEND_MIN_Y.max((y2 - y1).abs() * theme::MODEL_BEND_SHARE);
        let s = if dy >= 0.0 { 1.0 } else { -1.0 };
        [egui::pos2(ac.x, y1), egui::pos2(ac.x, y1 + s * off), egui::pos2(bc.x, y2 - s * off), egui::pos2(bc.x, y2)]
    }
}

/// Points along the curve, for drawing and for hitting it with the pointer.
pub fn curve_points(p: [egui::Pos2; 4]) -> Vec<egui::Pos2> {
    const STEPS: usize = 32;
    (0..=STEPS)
        .map(|i| {
            let t = i as f32 / STEPS as f32;
            let u = 1.0 - t;
            let v = p[0].to_vec2() * (u * u * u) + p[1].to_vec2() * (3.0 * u * u * t) + p[2].to_vec2() * (3.0 * u * t * t) + p[3].to_vec2() * (t * t * t);
            v.to_pos2()
        })
        .collect()
}

/// How far `q` is from the curve's polyline.
pub fn distance_to(points: &[egui::Pos2], q: egui::Pos2) -> f32 {
    points
        .windows(2)
        .map(|s| {
            let (a, b) = (s[0], s[1]);
            let ab = b - a;
            let t = if ab.length_sq() > 0.0 { ((q - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
            (a + ab * t - q).length()
        })
        .fold(f32::INFINITY, f32::min)
}

// ------------------------------------------------------------------------------------------------ drawing helpers (shared with the dialog)

pub(crate) fn galley(ui: &egui::Ui, s: &str, size: f32, family: egui::FontFamily, colour: egui::Color32, wrap: Option<f32>) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), egui::FontId::new(size, family), colour, wrap.unwrap_or(f32::INFINITY).max(1.0));
    for sec in &mut job.sections {
        sec.format.line_height = Some(line_h(size));
    }
    if wrap.is_some() {
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('\u{2026}');
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

/// "11px, semibold, uppercase, tracking-wider": a section label.
pub(crate) fn caps(ui: &egui::Ui, s: &str, size: f32, colour: egui::Color32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.append(&s.to_uppercase(), 0.0, egui::TextFormat { font_id: egui::FontId::new(size, theme::family_semibold()), color: colour, extra_letter_spacing: size * theme::HOME_TRACKING_EM, line_height: Some(line_h(size)), ..Default::default() });
    ui.fonts_mut(|f| f.layout_job(job))
}

pub(crate) fn mono() -> egui::FontFamily {
    egui::FontFamily::Monospace
}

/// The kind of `pv-btn`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    Plain,
    Primary,
    /// The red "Delete Connection".
    Danger,
}

/// The colours the page draws with, from the one palette.
pub(crate) struct Mc {
    pub c: ShellColours,
    pub canvas: egui::Color32,
    pub dots: egui::Color32,
    pub accent_hover: egui::Color32,
    pub on_brand: egui::Color32,
    pub bad: egui::Color32,
    pub bad_border: egui::Color32,
    pub bad_soft: egui::Color32,
    pub shadow_md: egui::epaint::Shadow,
    pub shadow_lg: egui::epaint::Shadow,
    pub dark: bool,
}

pub(crate) fn colours(dark: bool) -> Mc {
    let p = micro_parquet::design::active_palette(dark);
    let c = shell_colours(dark);
    let shadow = |(y, blur, a): (f32, f32, u8)| egui::epaint::Shadow { offset: [0, (y) as i8], blur: blur as u8, spread: 0, color: if dark { egui::Color32::from_black_alpha(a) } else { egui::Color32::from_rgba_unmultiplied(15, 23, 42, a) } };
    let bad = theme::rgb(p.status.bad.fg);
    Mc {
        canvas: theme::rgb(p.surfaces.canvas),
        // --dot-grid: #CBD5E1 light (border-strong), #243040 dark (border)
        dots: if dark { c.border } else { c.border_strong },
        accent_hover: theme::rgb(p.brand.hover),
        on_brand: theme::rgb(p.text.on_brand),
        bad,
        bad_border: egui::Color32::from_rgba_unmultiplied(bad.r(), bad.g(), bad.b(), 102),
        bad_soft: theme::rgb(p.status.bad.soft),
        shadow_md: shadow(if dark { theme::MODEL_SHADOW_DARK } else { theme::MODEL_SHADOW_LIGHT }),
        shadow_lg: shadow(if dark { theme::SHADOW_LG_DARK } else { theme::SHADOW_LG_LIGHT }),
        dark,
        c,
    }
}

/// The emoji a label starts with and the words after it.
pub(crate) fn split_emoji(label: &str) -> (Option<char>, &str) {
    match emoji::lead(label) {
        Some((ch, rest)) => (Some(ch), rest),
        None => (None, label),
    }
}

/// The size of a button with this label: `xs` is `pv-btn-xs` (11 px, 2 × 7 padding), otherwise `pv-btn` (11.5 px, 4 × 10).
pub(crate) fn button_size(ui: &egui::Ui, label: &str, xs: bool) -> egui::Vec2 {
    let (size, pad) = if xs { (theme::XS_BTN_TEXT, theme::XS_BTN_PAD) } else { (theme::BTN_TEXT, theme::BTN_PAD) };
    let (lead, rest) = split_emoji(label);
    let g = galley(ui, rest, size, theme::family_medium(), egui::Color32::WHITE, None);
    let ew = if lead.is_some() { emoji::width(size) + theme::EMOJI_GAP } else { 0.0 };
    egui::vec2((g.size().x + ew + 2.0 * pad.x + 2.0).ceil(), line_h(size) + 2.0 * pad.y + 2.0)
}

/// Draws a `pv-btn` in `rect` and returns the click. `off`: why it can't be used now (greyed, said on hover).
pub(crate) fn button(ui: &mut egui::Ui, rect: egui::Rect, label: &str, look: Look, xs: bool, off: Option<&str>, m: &Mc) -> egui::Response {
    let enabled = off.is_none();
    let resp = ui.interact(rect, ui.scope_id().with(("m1_btn", label, rect.min.x as i32, rect.min.y as i32)), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let hot = enabled && resp.hovered();
    let c = &m.c;
    let (fill, stroke, ink) = match (look, enabled) {
        (_, false) => (c.surface, c.border, c.muted),
        (Look::Plain, _) => (if hot { c.hover } else { c.surface }, if hot { c.border_strong } else { c.border }, c.text),
        (Look::Primary, _) => (if hot { m.accent_hover } else { c.accent }, if hot { m.accent_hover } else { c.accent }, m.on_brand),
        (Look::Danger, _) => (if hot { m.bad_soft } else { c.surface }, m.bad_border, m.bad),
    };
    let (size, radius) = if xs { (theme::XS_BTN_TEXT, theme::XS_BTN_RADIUS) } else { (theme::BTN_TEXT, theme::BTN_RADIUS) };
    ui.painter().rect(rect, egui::epaint::CornerRadiusF32::same(radius), fill, egui::Stroke::new(1.0_f32, stroke), egui::StrokeKind::Middle);
    // dark mode's primary button is semibold (`html.dark .pv-btn-primary`)
    let family = if look == Look::Primary && m.dark { theme::family_semibold() } else { theme::family_medium() };
    // v6 G5: a label that starts with one of the prototype's emojis shows it as a colour picture before the words
    let (lead, rest) = split_emoji(label);
    let ew = if lead.is_some() { emoji::width(size) + theme::EMOJI_GAP } else { 0.0 };
    let g = galley(ui, rest, size, family, ink, Some(rect.width() - 2.0 - ew));
    let x0 = rect.center().x - (g.size().x + ew) * 0.5;
    if let Some(ch) = lead {
        let side = emoji::width(size);
        emoji::paint(ui, ch, egui::Rect::from_min_size(egui::pos2(x0, rect.center().y - side * 0.5), egui::vec2(side, side)));
    }
    ui.painter().galley(egui::pos2(x0 + ew, rect.center().y - g.size().y * 0.5), g, ink);
    match off {
        Some(why) => resp.on_hover_text(why),
        None => resp.on_hover_cursor(egui::CursorIcon::PointingHand),
    }
}

/// A `select` / `input` box: white field, 1 px border (accent when open), 6 px corners, the text on the left and a caret on the right.
pub(crate) fn field_box(ui: &egui::Ui, rect: egui::Rect, text: &str, family: egui::FontFamily, caret: bool, focused: bool, enabled: bool, m: &Mc) {
    let c = &m.c;
    let p = ui.painter();
    p.rect(rect, egui::epaint::CornerRadiusF32::same(theme::MODEL_FIELD_RADIUS), c.surface, egui::Stroke::new(1.0_f32, if focused { c.accent } else { c.border }), egui::StrokeKind::Middle);
    let ink = if enabled { c.text } else { c.muted };
    let caret_w = if caret { theme::MODEL_FIELD_TEXT + theme::MODEL_FIELD_PAD.x } else { 0.0 };
    // v6 G5: a value that starts with one of the prototype's emojis (the bookmark) shows it as a colour picture
    let (lead, text) = split_emoji(text);
    let ew = if lead.is_some() { emoji::width(theme::MODEL_FIELD_TEXT) + theme::EMOJI_GAP } else { 0.0 };
    let g = galley(ui, text, theme::MODEL_FIELD_TEXT, family, ink, Some(rect.width() - 2.0 * theme::MODEL_FIELD_PAD.x - caret_w - ew));
    let x0 = rect.left() + theme::MODEL_FIELD_PAD.x + 1.0;
    if let Some(ch) = lead {
        let side = emoji::width(theme::MODEL_FIELD_TEXT);
        emoji::paint(ui, ch, egui::Rect::from_min_size(egui::pos2(x0, rect.center().y - side * 0.5), egui::vec2(side, side)));
    }
    p.galley(egui::pos2(x0 + ew, rect.center().y - g.size().y * 0.5), g, ink);
    if caret {
        p.text(egui::pos2(rect.right() - theme::MODEL_FIELD_PAD.x, rect.center().y), egui::Align2::RIGHT_CENTER, theme::ph::CARET_DOWN, egui::FontId::proportional(theme::MODEL_FIELD_TEXT), ink);
    }
}

/// A drop-down list under `resp` (a select box): picks one of `items` (value, label). Returns the value picked this frame.
pub(crate) fn select_popup<T: Clone + PartialEq>(ui: &egui::Ui, resp: &egui::Response, id: egui::Id, items: &[(T, String)], current: &T) -> Option<T> {
    if resp.clicked() {
        egui::Popup::toggle_id(ui, id);
    }
    let mut picked = None;
    // v6 Q3: the list is as wide as its longest item (egui makes it as wide as the box, so "Sum" wrapped letter by letter)
    let font = egui::FontId::proportional(theme::MODEL_FIELD_TEXT);
    let longest = ui.fonts_mut(|f| items.iter().map(|(_, l)| f.layout_no_wrap(l.clone(), font.clone(), egui::Color32::WHITE).size().x).fold(0.0, f32::max));
    let need = longest + 2.0 * ui.spacing().button_padding.x + ui.spacing().scroll.bar_width + 2.0;
    crate::ui::kit::overlays::popup_beside(id, resp, false, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width((resp.rect.width() - 2.0 * f32::from(ui.spacing().window_margin.left)).max(need));
        egui::ScrollArea::vertical().max_height(theme::PICK_MENU_LIST_H).show(ui, |ui| {
            for (v, label) in items {
                if ui.selectable_label(v == current, egui::RichText::new(label).size(theme::MODEL_FIELD_TEXT)).clicked() {
                    picked = Some(v.clone());
                }
            }
        });
    });
    picked
}

// ------------------------------------------------------------------------------------------------ the page

impl MicroParquetApp {
    /// The cards: every open table (not chart tabs), then any table a link names that is not open.
    pub(crate) fn model_cards(&self) -> Vec<CardTable> {
        let m = &self.project.model;
        let all = m.all_links();
        let cal = m.calendar.as_ref().map(|c| c.tab.clone()).filter(|t| !t.is_empty());
        let kind_of = |key: &str, calendar_source: bool| {
            if calendar_source || cal.as_deref() == Some(key) {
                CardKind::Date
            } else if m.links.iter().any(|l| l.lookup_tab == key) {
                CardKind::Lookup
            } else if all.iter().any(|l| l.data_tab == key) {
                CardKind::Fact
            } else {
                CardKind::Table
            }
        };
        let keys_of = |key: &str| {
            let mut v: Vec<String> = Vec::new();
            for l in &all {
                for k in &l.keys {
                    if l.data_tab == key {
                        v.push(k.data.clone());
                    }
                    if l.lookup_tab == key {
                        v.push(k.lookup.clone());
                    }
                }
            }
            v
        };
        let mut out: Vec<CardTable> = Vec::new();
        for t in self.tabs.iter().filter(|t| !self.chart_tabs.contains_key(&t.id)) {
            let key = self.project.keys.get(&t.id).cloned().unwrap_or_else(|| format!("#{}", t.id));
            let columns = t.cached_slice.get_columns().iter().map(|c| (c.name().to_string(), model::card_type_word(c.dtype()))).collect();
            out.push(CardTable { kind: kind_of(&key, matches!(t.source, TabSource::Calendar { .. })), keys: keys_of(&key), key, title: t.title.clone(), columns });
        }
        for l in &all {
            for key in [&l.lookup_tab, &l.data_tab] {
                if !out.iter().any(|c| &c.key == key) {
                    out.push(CardTable { key: key.clone(), title: self.model_tab_title(key), kind: kind_of(key, false), columns: Vec::new(), keys: keys_of(key) });
                }
            }
        }
        out
    }

    /// The connectors: each link, then each date link of the calendar.
    pub(crate) fn model_connectors(&self) -> Vec<Connector> {
        let m = &self.project.model;
        let mut v: Vec<Connector> = m.links.iter().enumerate().map(|(i, l)| Connector { from: l.lookup_tab.clone(), to: l.data_tab.clone(), link: Some(i) }).collect();
        if let Some(c) = m.calendar.as_ref().filter(|c| !c.tab.is_empty()) {
            v.extend(c.date_links.iter().filter(|d| !d.data_tab.is_empty() && !d.column.is_empty()).map(|d| Connector { from: c.tab.clone(), to: d.data_tab.clone(), link: None }));
        }
        v
    }

    /// What the Model page draws.
    pub(crate) fn render_model_page(&mut self, ui: &mut egui::Ui) {
        let mg = theme::MARGIN_CENTRAL;
        let full = egui::Rect::from_min_max(ui.max_rect().min - egui::vec2(mg.left, mg.top), ui.max_rect().max + egui::vec2(mg.right, mg.bottom));
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::top_down(egui::Align::Min)));
        page.set_clip_rect(full.intersect(ui.clip_rect().expand2(egui::vec2(mg.left, mg.top))));
        let m = colours(self.dark_mode);
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let mut acts: Vec<ModelAct> = Vec::new();
        let head = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), theme::MODEL_HEAD_H));
        let side = egui::Rect::from_min_max(egui::pos2(full.right() - theme::MODEL_SIDE_W, head.bottom()), full.max);
        let canvas = egui::Rect::from_min_max(egui::pos2(full.left(), head.bottom()), egui::pos2(side.left(), full.bottom()));
        self.model_page_head(&mut page, head, &m, &mut rects, &mut acts);
        self.model_page_canvas(&mut page, canvas, &m, &mut rects, &mut acts);
        self.model_page_side(&mut page, side, &m, &mut rects, &mut acts);
        self.render_link_dialog(ui.ctx(), &m, &mut rects);
        self.ws.model_rects = rects;
        for a in acts {
            self.model_page_act(a);
        }
    }

    pub(crate) fn model_page_act(&mut self, a: ModelAct) {
        match a {
            ModelAct::NewLink => self.open_link_dialog(None),
            ModelAct::EditLink(i) => self.open_link_dialog(Some(i)),
            ModelAct::Step(s) => self.open_model_flow(s),
            ModelAct::AutoLayout => {
                self.project.model_ui.page.by_hand = false;
                self.status_message = w::AUTO_LAYOUT_DONE.to_string();
            }
            ModelAct::SetAsOf(text) => self.model_page_set_as_of(&text),
            ModelAct::SetFiscalStart(month) => {
                let Some(mut s) = self.project.model.calendar.as_ref().map(|c| c.settings) else { return };
                if s.fy_start_month == month {
                    return;
                }
                let before = self.model_undo_state();
                s.fy_start_month = month;
                self.model_calendar_set_settings(s);
                self.apply_model_change(format!("Set the fiscal year start to {}", micro_parquet::dates::MONTHS_LONG.get(month as usize - 1).copied().unwrap_or("")), before);
            }
        }
    }

    /// The as-of box was confirmed: a D/M/Y date fixes the as-of date; an empty box follows the latest data again.
    fn model_page_set_as_of(&mut self, text: &str) {
        let ui_state = &mut self.project.model_ui.page;
        let new = if text.trim().is_empty() {
            AsOf::Latest
        } else {
            match micro_parquet::model_calendar::parse_date(text) {
                Ok(d) => AsOf::Date(d.format("%Y-%m-%d").to_string()),
                Err(e) => {
                    ui_state.as_of_error = format!("{e:#}");
                    return;
                }
            }
        };
        ui_state.as_of_error.clear();
        ui_state.as_of_edit = None;
        if new == self.project.model.as_of {
            return;
        }
        let before = self.model_undo_state();
        let label = match &new {
            AsOf::Latest => "Set the as-of date to the latest data".to_string(),
            AsOf::Date(t) => format!("Set the as-of date to {}", micro_parquet::model_calendar::parse_date(t).map(|d| d.format("%d/%m/%Y").to_string()).unwrap_or_default()),
        };
        self.project.model.as_of = new;
        if let Some(t) = self.model_as_of_text() {
            self.status_message = format!("{t}.");
        }
        self.apply_model_change(label, before);
    }

    fn model_page_head(&mut self, ui: &mut egui::Ui, head: egui::Rect, m: &Mc, rects: &mut Vec<(String, egui::Rect)>, acts: &mut Vec<ModelAct>) {
        let c = &m.c;
        let p = ui.painter().clone();
        p.rect_filled(head, 0.0, c.surface);
        p.hline(head.x_range(), head.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
        let x0 = head.left() + theme::MODEL_HEAD_PAD_X;
        let title = galley(ui, w::TITLE, theme::MODEL_TITLE, theme::family_semibold(), c.text, None);
        let tw = title.size().x;
        p.galley(egui::pos2(x0, head.center().y - title.size().y * 0.5), title, c.text);
        // the buttons, right to left
        let mut x = head.right() - theme::MODEL_HEAD_PAD_X;
        let mut place = |label: &str| {
            let s = button_size(ui, label, true);
            let r = egui::Rect::from_min_size(egui::pos2(x - s.x, head.center().y - s.y * 0.5), s);
            x = r.left() - theme::MODEL_BTN_GAP;
            r
        };
        let auto = place(w::AUTO_LAYOUT);
        let new = place(w::NEW_CONNECTION);
        let hint_x = x0 + tw + theme::MODEL_HEAD_GAP;
        let hint = galley(ui, w::HINT, theme::MODEL_HINT, egui::FontFamily::Proportional, c.muted, Some((new.left() - theme::MODEL_HEAD_GAP - hint_x).max(1.0)));
        p.galley(egui::pos2(hint_x, head.center().y - hint.size().y * 0.5), hint, c.muted);
        if button(ui, new, w::NEW_CONNECTION, Look::Primary, true, None, m).clicked() {
            acts.push(ModelAct::NewLink);
        }
        if button(ui, auto, w::AUTO_LAYOUT, Look::Plain, true, None, m).clicked() {
            acts.push(ModelAct::AutoLayout);
        }
        rects.push(("New Connection".into(), new));
        rects.push(("Auto-Layout".into(), auto));
    }

    fn model_page_canvas(&mut self, ui: &mut egui::Ui, canvas: egui::Rect, m: &Mc, rects: &mut Vec<(String, egui::Rect)>, acts: &mut Vec<ModelAct>) {
        let c = &m.c;
        let p = ui.painter_at(canvas);
        p.rect_filled(canvas, 0.0, m.canvas);
        // the dot grid stays put while the canvas scrolls (a CSS background does)
        let half = theme::MODEL_DOT_STEP * 0.5;
        let mut y = canvas.top() + half;
        while y < canvas.bottom() {
            let mut x = canvas.left() + half;
            while x < canvas.right() {
                p.circle_filled(egui::pos2(x, y), theme::MODEL_DOT_R, m.dots);
                x += theme::MODEL_DOT_STEP;
            }
            y += theme::MODEL_DOT_STEP;
        }
        let cards = self.model_cards();
        let connectors = self.model_connectors();
        if cards.is_empty() {
            let g = galley(ui, w::NO_TABLES, theme::MODEL_HINT, egui::FontFamily::Proportional, c.muted, None);
            p.galley(canvas.center() - g.size() * 0.5, g, c.muted);
            return;
        }
        // until a card is dragged the cards follow the links (a table that becomes the fact table moves to the middle); after
        // that only a card with no place yet gets the one Auto-Layout gives it
        let page = &mut self.project.model_ui.page;
        if !page.by_hand {
            page.pos.clear();
        }
        if cards.iter().any(|k| !page.pos.contains_key(&k.key)) {
            let auto = star_layout(&cards.iter().map(|k| (k.key.clone(), k.kind, card_height(k.columns.len()))).collect::<Vec<_>>());
            for k in &cards {
                if let Some(at) = auto.get(&k.key) {
                    page.pos.entry(k.key.clone()).or_insert(*at);
                }
            }
        }
        let place = |page: &ModelPageUi, k: &CardTable| egui::Rect::from_min_size(page.pos.get(&k.key).copied().unwrap_or(egui::Pos2::ZERO), egui::vec2(theme::MODEL_CARD_W, card_height(k.columns.len())));
        let extent = cards.iter().fold(egui::Rect::from_min_size(egui::Pos2::ZERO, theme::MODEL_CANVAS_MIN), |r, k| r.union(place(page, k).expand(theme::MODEL_AUTO_GAP)));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(canvas).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(canvas.intersect(ui.clip_rect()));
        egui::ScrollArea::both().id_salt("m1_canvas").scroll_source(egui::scroll_area::ScrollSource { drag: egui::scroll_area::DragScroll::Never, ..Default::default() }).auto_shrink([false, false]).show(&mut child, |ui| {
            let (area, _) = ui.allocate_exact_size(egui::vec2(extent.max.x.max(canvas.width()), extent.max.y.max(canvas.height())), egui::Sense::hover());
            let origin = area.min.to_vec2();
            let page = &self.project.model_ui.page;
            let card_rects: Vec<(String, egui::Rect)> = cards.iter().map(|k| (k.key.clone(), place(page, k).translate(origin))).collect();
            let rect_of = |key: &str| card_rects.iter().find(|(k, _)| k == key).map(|(_, r)| *r);
            let pointer = ui.ctx().pointer_hover_pos().filter(|q| ui.clip_rect().contains(*q));
            let over_card = pointer.is_some_and(|q| card_rects.iter().any(|(_, r)| r.contains(q)));
            let painter = ui.painter().clone();
            // one click target for the whole canvas: a click near a connector edits it (cards, drawn later, take their own clicks)
            let canvas_click = ui.interact(area, ui.scope_id().with("m1_canvas_click"), egui::Sense::click());
            let mut nearest: Option<(f32, Option<usize>)> = None;
            // the connectors, under the cards
            let mut pills: Vec<(egui::Rect, &Connector)> = Vec::new();
            for con in connectors.iter() {
                let (Some(a), Some(b)) = (rect_of(&con.from), rect_of(&con.to)) else { continue };
                let pts = connector_points(a, b);
                let line = curve_points(pts);
                let stroke = egui::Stroke::new(theme::MODEL_LINK_W, c.accent);
                painter.add(egui::Shape::line(line.clone(), stroke));
                painter.circle_filled(pts[0], theme::MODEL_LINK_DOT, c.accent);
                painter.circle_filled(pts[3], theme::MODEL_LINK_DOT, c.accent);
                let mid = egui::pos2((pts[0].x + pts[3].x) * 0.5, (pts[0].y + pts[3].y) * 0.5);
                let pill = egui::Rect::from_center_size(mid, theme::MODEL_PILL);
                pills.push((pill, con));
                // the curve and its pill take a click (14 px wide), as the SVG's transparent stroke does
                if let Some(q) = pointer.filter(|_| !over_card) {
                    let d = if pill.contains(q) { 0.0 } else { distance_to(&line, q) };
                    if d <= theme::MODEL_LINK_HIT && nearest.map_or(true, |(best, _)| d < best) {
                        nearest = Some((d, con.link));
                    }
                }
                let name = match con.link {
                    Some(i) => format!("Connector {i}"),
                    None => format!("Date connector {}", con.to),
                };
                rects.push((name, pill));
            }
            if let Some((_, link)) = nearest {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if canvas_click.clicked() {
                    acts.push(match link {
                        Some(i) => ModelAct::EditLink(i),
                        None => ModelAct::Step(Some(ModelStep::Calendar)),
                    });
                }
            }
            for (pill, _) in &pills {
                painter.rect(*pill, egui::epaint::CornerRadiusF32::same(theme::MODEL_PILL.y * 0.5), c.surface, egui::Stroke::new(theme::MODEL_PILL_STROKE, c.accent), egui::StrokeKind::Middle);
                let g = galley(ui, w::PILL, theme::MODEL_PILL_TEXT, theme::family_mono_semibold(), c.accent, None);
                painter.galley(pill.center() - g.size() * 0.5, g, c.accent);
            }
            // the cards: the one being dragged on top
            let dragging = ui.ctx().data(|d| d.get_temp::<String>(egui::Id::unique("m1_dragging")));
            let mut order: Vec<usize> = (0..cards.len()).collect();
            if let Some(dk) = &dragging {
                order.sort_by_key(|i| cards[*i].key == *dk);
            }
            for i in order {
                let k = &cards[i];
                let r = card_rects[i].1;
                let delta = draw_card(ui, r, k, m);
                rects.push((format!("Card {}", k.title), r));
                if let Some(d) = delta {
                    let page = &mut self.project.model_ui.page;
                    page.by_hand = true;
                    if let Some(at) = page.pos.get_mut(&k.key) {
                        *at = egui::pos2((at.x + d.x).max(theme::MODEL_CARD_MIN_POS), (at.y + d.y).max(theme::MODEL_CARD_MIN_POS));
                    }
                    ui.ctx().data_mut(|dd| dd.insert_temp(egui::Id::unique("m1_dragging"), k.key.clone()));
                }
            }
            if !ui.ctx().input(|i| i.pointer.any_down()) {
                ui.ctx().data_mut(|dd| dd.remove::<String>(egui::Id::unique("m1_dragging")));
            }
        });
    }

    fn model_page_side(&mut self, ui: &mut egui::Ui, side: egui::Rect, m: &Mc, rects: &mut Vec<(String, egui::Rect)>, acts: &mut Vec<ModelAct>) {
        let c = &m.c;
        ui.painter().rect_filled(side, 0.0, c.surface);
        ui.painter().vline(side.left() + 0.5, side.y_range(), egui::Stroke::new(1.0_f32, c.border));
        let inner = side.shrink(theme::MODEL_SIDE_PAD);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(egui::pos2(side.left() + 1.0, side.top()), side.max)).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(side.intersect(ui.clip_rect()));
        let width = inner.width();
        egui::ScrollArea::vertical().id_salt("m1_side").auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.add_space(theme::MODEL_SIDE_PAD);
            let x = inner.left();
            let mut block = |ui: &mut egui::Ui, h: f32| -> egui::Rect {
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
                egui::Rect::from_min_size(egui::pos2(x, r.top()), egui::vec2(width, h))
            };
            self.side_links(ui, &mut block, m, rects, acts);
            ui.add_space(theme::MODEL_SIDE_GAP);
            self.side_key_check(ui, &mut block, m, rects, acts);
            ui.add_space(theme::MODEL_SIDE_GAP);
            self.side_calendar(ui, &mut block, m, rects, acts);
            ui.add_space(theme::MODEL_SIDE_GAP);
            self.side_steps(ui, &mut block, m, rects, acts);
            ui.add_space(theme::MODEL_SIDE_PAD);
        });
    }

    fn side_links(&mut self, ui: &mut egui::Ui, block: &mut dyn FnMut(&mut egui::Ui, f32) -> egui::Rect, m: &Mc, rects: &mut Vec<(String, egui::Rect)>, acts: &mut Vec<ModelAct>) {
        let c = &m.c;
        let cons = self.model_connectors();
        let head = block(ui, line_h(theme::MODEL_ADD_TEXT));
        let label = caps(ui, &format!("{} ({})", w::ACTIVE_LINKS, cons.len()), theme::MODEL_SIDE_LABEL, c.muted);
        ui.painter().galley(egui::pos2(head.left(), head.center().y - label.size().y * 0.5), label, c.muted);
        let add = galley(ui, w::ADD, theme::MODEL_ADD_TEXT, theme::family_semibold(), c.accent, None);
        let add_r = egui::Rect::from_min_size(egui::pos2(head.right() - add.size().x, head.top()), egui::vec2(add.size().x, head.height()));
        let resp = ui.interact(add_r, ui.scope_id().with("m1_add"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.hovered() {
            ui.painter().hline(add_r.x_range(), add_r.bottom() - 1.0, egui::Stroke::new(1.0_f32, c.accent));
        }
        ui.painter().galley(add_r.min, add, c.accent);
        if resp.clicked() {
            acts.push(ModelAct::NewLink);
        }
        rects.push(("Add".into(), add_r));
        ui.add_space(theme::MODEL_SIDE_LABEL_GAP);
        if cons.is_empty() {
            let g = galley(ui, w::NO_LINKS, theme::MODEL_BOX_TEXT, egui::FontFamily::Proportional, c.muted, None);
            let r = block(ui, g.size().y);
            ui.painter().galley(r.min, g, c.muted);
            return;
        }
        let card_h = 2.0 + 2.0 * theme::MODEL_LINK_CARD_PAD + line_h(theme::MODEL_LINK_CARD_TEXT) + theme::MODEL_LINK_CARD_SUB_GAP + line_h(theme::MODEL_LINK_CARD_SUB);
        let all = self.project.model.all_links();
        for (n, con) in cons.iter().enumerate() {
            if n > 0 {
                ui.add_space(theme::MODEL_LINK_CARD_GAP);
            }
            let r = block(ui, card_h);
            let resp = ui.interact(r, ui.scope_id().with(("m1_link_card", n)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::MODEL_RADIUS_LG), c.elevated, egui::Stroke::new(1.0_f32, if resp.hovered() { c.accent } else { c.border }), egui::StrokeKind::Middle);
            let inner = r.shrink(1.0 + theme::MODEL_LINK_CARD_PAD);
            // "1:*" on the right
            let pill_g = galley(ui, w::CARDINALITY, theme::MODEL_LINK_CARD_PILL, theme::family_mono_semibold(), c.accent, None);
            let pill = egui::Rect::from_min_size(egui::pos2(inner.right() - pill_g.size().x - 2.0 * theme::MODEL_LINK_CARD_PILL_PAD, inner.top() + (line_h(theme::MODEL_LINK_CARD_TEXT) - pill_g.size().y) * 0.5), egui::vec2(pill_g.size().x + 2.0 * theme::MODEL_LINK_CARD_PILL_PAD, pill_g.size().y));
            ui.painter().rect_filled(pill, egui::epaint::CornerRadiusF32::same(theme::MODEL_BADGE_RADIUS), c.accent_soft);
            ui.painter().galley(pill.min + egui::vec2(theme::MODEL_LINK_CARD_PILL_PAD, 0.0), pill_g, c.accent);
            let title = format!("{} \u{2192} {}", self.model_tab_title(&con.from), self.model_tab_title(&con.to));
            let t = galley(ui, &title, theme::MODEL_LINK_CARD_TEXT, theme::family_semibold(), c.text, Some(pill.left() - inner.left() - theme::MODEL_LINK_CARD_PILL_PAD));
            ui.painter().galley(inner.min, t, c.text);
            let link = match con.link {
                Some(i) => self.project.model.links.get(i).cloned(),
                None => all.iter().find(|l| l.data_tab == con.to && l.lookup_tab == con.from).cloned(),
            };
            let cols = link.map(|l| l.keys.iter().map(|k| format!("{} = {}", k.lookup, k.data)).collect::<Vec<_>>().join(", ")).unwrap_or_default();
            let sub = galley(ui, &format!("{cols} \u{b7} {}", w::SINGLE), theme::MODEL_LINK_CARD_SUB, mono(), c.muted, Some(inner.width()));
            ui.painter().galley(egui::pos2(inner.left(), inner.top() + line_h(theme::MODEL_LINK_CARD_TEXT) + theme::MODEL_LINK_CARD_SUB_GAP), sub, c.muted);
            rects.push((format!("Link card {n}"), r));
            if resp.clicked() {
                acts.push(match con.link {
                    Some(i) => ModelAct::EditLink(i),
                    None => ModelAct::Step(Some(ModelStep::Calendar)),
                });
            }
        }
    }

    /// One "label ... value" line of a box, `colour` for the value; returns the line's rect.
    fn box_line(ui: &mut egui::Ui, block: &mut dyn FnMut(&mut egui::Ui, f32) -> egui::Rect, left: &str, right: &str, icon: Option<&str>, colour: egui::Color32, tip: Option<&str>, m: &Mc) -> egui::Rect {
        let r = block(ui, line_h(theme::MODEL_BOX_TEXT));
        let r = egui::Rect::from_min_max(egui::pos2(r.left() + theme::MODEL_BOX_PAD + 1.0, r.top()), egui::pos2(r.right() - theme::MODEL_BOX_PAD - 1.0, r.bottom()));
        let value = match icon {
            Some(i) if right.is_empty() => i.to_string(),
            Some(i) => format!("{right} {i}"),
            None => right.to_string(),
        };
        let family = if icon.is_some() || colour != m.c.muted { theme::family_semibold() } else { egui::FontFamily::Proportional };
        let v = galley(ui, &value, theme::MODEL_BOX_TEXT, family, colour, None);
        let vw = v.size().x;
        ui.painter().galley(egui::pos2(r.right() - vw, r.top()), v, colour);
        let l = galley(ui, left, theme::MODEL_BOX_TEXT, egui::FontFamily::Proportional, m.c.text, Some((r.width() - vw - theme::MODEL_BOX_GAP).max(1.0)));
        ui.painter().galley(r.min, l, m.c.text);
        if let Some(t) = tip {
            ui.interact(r, ui.scope_id().with(("m1_tip", left, r.top() as i32)), egui::Sense::hover()).on_hover_text(t);
        }
        r
    }

    fn side_key_check(&mut self, ui: &mut egui::Ui, block: &mut dyn FnMut(&mut egui::Ui, f32) -> egui::Rect, m: &Mc, rects: &mut Vec<(String, egui::Rect)>, acts: &mut Vec<ModelAct>) {
        let c = &m.c;
        // the frame goes behind the lines: keep a slot for it in the painter's list and fill it at the end
        let slot = ui.painter().add(egui::Shape::Noop);
        let slot2 = ui.painter().add(egui::Shape::Noop);
        let top = block(ui, 1.0 + theme::MODEL_BOX_PAD);
        let title = Self::title_line(ui, block, w::KEY_CHECK, m);
        let (x, width) = (top.left(), top.width());
        let _ = title;
        let links = self.project.model.links.clone();
        // one line per link: the data keys with no lookup row, and the sum they carry
        for (i, l) in links.iter().enumerate() {
            ui.add_space(theme::MODEL_BOX_GAP);
            let data = self.model_tab_title(&l.data_tab);
            let several = links.iter().filter(|o| o.data_tab == l.data_tab).count() > 1;
            let left = if several { format!("{} {} ({})", w::UNMATCHED_IN, data, self.model_tab_title(&l.lookup_tab)) } else { format!("{} {}", w::UNMATCHED_IN, data) };
            let rt = self.project.model_ui.runtime.get(&(l.data_tab.clone(), l.lookup_tab.clone()));
            let (right, icon, colour, tip) = match (rt.map(|r| &r.status), rt.and_then(|r| r.check.as_ref())) {
                (Some(LinkStatus::Failed(_)), _) => (w::CANT_CHECK.to_string(), Some(theme::ph::WARNING), c.warn, None),
                (_, Some(k)) if k.unmatched.is_empty() => (k.unmatched_text(), Some("\u{2713}"), c.accent, Some(w::UNMATCHED_TIP)),
                (_, Some(k)) => (k.unmatched_text(), Some(theme::ph::WARNING), c.warn, Some(if k.unmatched_total().is_some() { w::UNMATCHED_TIP } else { w::NO_VALUE_COLUMN_TIP })),
                _ => (w::CHECKING.to_string(), None, c.muted, None),
            };
            let tip = tip.map(|t| format!("{left}\n{t}"));
            let r = Self::box_line(ui, block, &left, &right, icon, colour, tip.as_deref(), m);
            rects.push((format!("Unmatched {i}"), r));
        }
        ui.add_space(theme::MODEL_BOX_GAP);
        let br = block(ui, button_size(ui, w::OPEN_KEY_CHECK, true).y);
        let br = egui::Rect::from_min_max(egui::pos2(br.left() + theme::MODEL_BOX_PAD + 1.0, br.top()), egui::pos2(br.right() - theme::MODEL_BOX_PAD - 1.0, br.bottom()));
        if button(ui, br, w::OPEN_KEY_CHECK, Look::Plain, true, None, m).clicked() {
            acts.push(ModelAct::Step(Some(ModelStep::KeyCheck)));
        }
        rects.push(("Open key check".into(), br));
        // one line per lookup key: is every key there once?
        for l in self.project.model.all_links() {
            ui.add_space(theme::MODEL_BOX_GAP);
            let cols = l.keys.iter().map(|k| k.lookup.clone()).collect::<Vec<_>>().join(", ");
            let left = format!("{}.{}", self.model_tab_title(&l.lookup_tab), cols);
            let rt = self.project.model_ui.runtime.get(&(l.data_tab.clone(), l.lookup_tab.clone()));
            let (right, icon, colour) = match (rt.map(|r| &r.status), rt.and_then(|r| r.check.as_ref())) {
                (Some(LinkStatus::Failed(_)), _) => (w::CANT_CHECK, theme::ph::WARNING, c.warn),
                (_, Some(k)) if k.lookup_unique() => (w::UNIQUE, "\u{2713}", c.accent),
                (_, Some(_)) => (w::DUPLICATES, theme::ph::WARNING, c.warn),
                (Some(LinkStatus::Broken(_)), None) => (w::DUPLICATES, theme::ph::WARNING, c.warn),
                _ => (w::CHECKING, "", c.muted),
            };
            let tip = rt.map(|r| r.status.text());
            let r = Self::box_line(ui, block, &left, right, if icon.is_empty() { None } else { Some(icon) }, colour, tip.as_deref(), m);
            rects.push((format!("Unique {left}"), r));
        }
        let bottom = block(ui, theme::MODEL_BOX_PAD + 1.0).bottom();
        let r = egui::Rect::from_min_max(egui::pos2(x, top.top()), egui::pos2(x + width, bottom));
        ui.painter().set(slot, egui::Shape::rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::MODEL_RADIUS_LG), c.elevated));
        ui.painter().set(slot2, egui::Shape::rect_stroke(r, egui::epaint::CornerRadiusF32::same(theme::MODEL_RADIUS_LG), egui::Stroke::new(1.0_f32, c.border), egui::StrokeKind::Middle));
        rects.push(("Key check box".into(), r));
    }

    /// A box's title line ("KEY UNIQUENESS CHECK"), inside the box's padding.
    fn title_line(ui: &mut egui::Ui, block: &mut dyn FnMut(&mut egui::Ui, f32) -> egui::Rect, text: &str, m: &Mc) -> egui::Rect {
        let r = block(ui, line_h(theme::MODEL_BOX_TITLE));
        let g = caps(ui, text, theme::MODEL_BOX_TITLE, m.c.muted);
        ui.painter().galley(egui::pos2(r.left() + theme::MODEL_BOX_PAD + 1.0, r.top()), g, m.c.muted);
        r
    }

    fn side_calendar(&mut self, ui: &mut egui::Ui, block: &mut dyn FnMut(&mut egui::Ui, f32) -> egui::Rect, m: &Mc, rects: &mut Vec<(String, egui::Rect)>, acts: &mut Vec<ModelAct>) {
        let c = &m.c;
        let rule = block(ui, 1.0 + theme::MODEL_CAL_TOP);
        ui.painter().hline(rule.x_range(), rule.top() + 0.5, egui::Stroke::new(1.0_f32, c.border));
        let t = block(ui, line_h(theme::MODEL_BOX_TITLE));
        let g = caps(ui, w::CALENDAR, theme::MODEL_BOX_TITLE, c.muted);
        ui.painter().galley(t.min, g, c.muted);
        let has_cal = self.project.model.calendar.is_some();
        // the as-of date
        ui.add_space(theme::MODEL_CAL_GAP);
        let l = block(ui, line_h(theme::MODEL_FIELD_LABEL));
        let g = galley(ui, w::AS_OF, theme::MODEL_FIELD_LABEL, egui::FontFamily::Proportional, c.muted, None);
        ui.painter().galley(l.min, g, c.muted);
        ui.add_space(theme::MODEL_FIELD_LABEL_GAP);
        let field_h = line_h(theme::MODEL_FIELD_TEXT) + 2.0 * theme::MODEL_FIELD_PAD.y + 2.0;
        let fr = block(ui, field_h);
        rects.push(("As-of date".into(), fr));
        let in_force = self.model_as_of().map(|(d, _)| d.format("%d/%m/%Y").to_string());
        if !has_cal {
            field_box(ui, fr, w::AS_OF_NEEDS_CALENDAR, mono(), false, false, false, m);
            ui.interact(fr, ui.scope_id().with("m1_asof_off"), egui::Sense::hover()).on_hover_text(w::NEEDS_CALENDAR_TIP);
        } else {
            let id = ui.scope_id().with("m1_asof");
            let focused = ui.memory(|mem| mem.has_focus(id));
            let page = &mut self.project.model_ui.page;
            let mut text = page.as_of_edit.clone().unwrap_or_else(|| in_force.clone().unwrap_or_default());
            field_box(ui, fr, "", mono(), false, focused, true, m);
            let inner = fr.shrink2(egui::vec2(theme::MODEL_FIELD_PAD.x + 1.0, 1.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let resp = child.add(egui::TextEdit::singleline(&mut text).id(id).frame(egui::Frame::NONE).font(egui::FontId::new(theme::MODEL_FIELD_TEXT, mono())).text_color(c.text).desired_width(inner.width()).margin(egui::epaint::MarginF32::ZERO).align(egui::Align2::LEFT_CENTER));
            let resp = if self.project.model.as_of == AsOf::Latest { resp.on_hover_text(w::AS_OF_LATEST_TIP) } else { resp };
            if resp.changed() {
                page.as_of_edit = Some(text.clone());
            }
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if enter || (resp.lost_focus() && page.as_of_edit.is_some()) {
                if let Some(t) = page.as_of_edit.clone() {
                    acts.push(ModelAct::SetAsOf(t));
                }
            }
            if !page.as_of_error.is_empty() {
                let e = page.as_of_error.clone();
                let g = ui.fonts_mut(|f| f.layout(e, egui::FontId::proportional(theme::MODEL_FIELD_LABEL), c.warn, fr.width()));
                ui.add_space(theme::MODEL_FIELD_LABEL_GAP);
                let er = block(ui, g.size().y);
                ui.painter().galley(er.min, g, c.warn);
                rects.push(("As-of error".into(), er));
            }
        }
        // Calendar set-up…
        ui.add_space(theme::MODEL_CAL_GAP);
        let br = block(ui, button_size(ui, w::CALENDAR_SETUP, true).y);
        if button(ui, br, w::CALENDAR_SETUP, Look::Plain, true, None, m).clicked() {
            acts.push(ModelAct::Step(Some(ModelStep::Calendar)));
        }
        rects.push(("Calendar set-up".into(), br));
        // Fiscal Year Start
        ui.add_space(theme::MODEL_CAL_GAP);
        let l = block(ui, line_h(theme::MODEL_FIELD_LABEL));
        let g = galley(ui, w::FY_START, theme::MODEL_FIELD_LABEL, egui::FontFamily::Proportional, c.muted, None);
        ui.painter().galley(l.min, g, c.muted);
        ui.add_space(theme::MODEL_FIELD_LABEL_GAP);
        let sr = block(ui, field_h);
        rects.push(("Fiscal year start".into(), sr));
        let months = micro_parquet::dates::MONTHS_LONG;
        let current = self.project.model.calendar.as_ref().map(|c| c.settings.fy_start_month);
        let name = |mo: u32| months.get(mo.saturating_sub(1) as usize).copied().unwrap_or("").to_string();
        match current {
            None => {
                field_box(ui, sr, &name(self.settings.calendar.fy_start_month), egui::FontFamily::Proportional, true, false, false, m);
                ui.interact(sr, ui.scope_id().with("m1_fy_off"), egui::Sense::hover()).on_hover_text(w::NEEDS_CALENDAR_TIP);
            }
            Some(cur) => {
                let id = ui.scope_id().with("m1_fy");
                let open = egui::Popup::is_id_open(ui, id);
                field_box(ui, sr, &name(cur), egui::FontFamily::Proportional, true, open, true, m);
                let resp = ui.interact(sr, id.with("box"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                // the prototype's four quarter starts, and the project's own month when it is another
                let mut items: Vec<(u32, String)> = w::FY_MONTHS.iter().map(|m| (*m, name(*m))).collect();
                if !w::FY_MONTHS.contains(&cur) {
                    items.push((cur, name(cur)));
                    items.sort_by_key(|i| i.0);
                }
                if let Some(mo) = select_popup(ui, &resp, id, &items, &cur) {
                    acts.push(ModelAct::SetFiscalStart(mo));
                }
            }
        }
    }

    fn side_steps(&mut self, ui: &mut egui::Ui, block: &mut dyn FnMut(&mut egui::Ui, f32) -> egui::Rect, m: &Mc, rects: &mut Vec<(String, egui::Rect)>, acts: &mut Vec<ModelAct>) {
        let c = &m.c;
        let slot = ui.painter().add(egui::Shape::Noop);
        let slot2 = ui.painter().add(egui::Shape::Noop);
        let top = block(ui, 1.0 + theme::MODEL_BOX_PAD);
        Self::title_line(ui, block, w::SETUP_STEPS, m);
        for (i, info) in self.model_step_infos().iter().enumerate() {
            ui.add_space(theme::MODEL_STEPS_GAP);
            let (right, icon, colour) = match info.state {
                StepState::Done => ("", Some("\u{2713}"), c.accent),
                StepState::Problem => ("", Some(theme::ph::WARNING), c.warn),
                StepState::Todo => (w::TODO, None, c.muted),
                StepState::Optional => (w::OPTIONAL, None, c.muted),
            };
            let r = Self::box_line(ui, block, &format!("{}. {}", i + 1, info.step.label()), right, icon, colour, Some(&info.note), m);
            let resp = ui.interact(r, ui.scope_id().with(("m1_step", i)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                acts.push(ModelAct::Step(Some(info.step)));
            }
            rects.push((format!("Step {}", info.step.label()), r));
        }
        ui.add_space(theme::MODEL_STEPS_GAP + theme::MODEL_STEPS_BTN_TOP);
        let br = block(ui, button_size(ui, w::STEP_BY_STEP, true).y);
        let br = egui::Rect::from_min_max(egui::pos2(br.left() + theme::MODEL_BOX_PAD + 1.0, br.top()), egui::pos2(br.right() - theme::MODEL_BOX_PAD - 1.0, br.bottom()));
        if button(ui, br, w::STEP_BY_STEP, Look::Plain, true, None, m).clicked() {
            acts.push(ModelAct::Step(None));
        }
        rects.push(("Step-by-step set-up".into(), br));
        let bottom = block(ui, theme::MODEL_BOX_PAD + 1.0).bottom();
        let r = egui::Rect::from_min_max(egui::pos2(top.left(), top.top()), egui::pos2(top.right(), bottom));
        ui.painter().set(slot, egui::Shape::rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::MODEL_RADIUS_LG), c.elevated));
        ui.painter().set(slot2, egui::Shape::rect_stroke(r, egui::epaint::CornerRadiusF32::same(theme::MODEL_RADIUS_LG), egui::Stroke::new(1.0_f32, c.border), egui::StrokeKind::Middle));
        rects.push(("Steps box".into(), r));
    }
}

/// Draws one table card at `r` and returns how far its head was dragged this frame.
fn draw_card(ui: &mut egui::Ui, r: egui::Rect, k: &CardTable, m: &Mc) -> Option<egui::Vec2> {
    let c = &m.c;
    let fact = k.kind == CardKind::Fact;
    let rounding = egui::epaint::CornerRadiusF32::same(theme::MODEL_CARD_RADIUS);
    let p = ui.painter().clone();
    p.add(m.shadow_md.as_shape(r, rounding));
    p.rect_filled(r, rounding, c.surface);
    // the head: accent-soft for the fact table, elevated for the others
    let head = egui::Rect::from_min_size(r.min + egui::vec2(1.0, 1.0), egui::vec2(r.width() - 2.0, head_height()));
    let inner_r = theme::MODEL_CARD_RADIUS - 1.0;
    p.rect_filled(head, egui::epaint::CornerRadiusF32 { nw: inner_r, ne: inner_r, sw: 0.0, se: 0.0 }, if fact { c.accent_soft } else { c.elevated });
    p.hline(head.x_range(), head.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
    let pad = theme::MODEL_CARD_HEAD_PAD;
    let badge_g = galley(ui, &k.kind.word().to_uppercase(), theme::MODEL_BADGE_TEXT, theme::family_semibold(), c.muted, None);
    let badge = egui::Rect::from_min_size(egui::pos2(head.right() - pad.x - badge_g.size().x - 2.0 * theme::MODEL_BADGE_PAD.x - 2.0, head.center().y - (badge_g.size().y + 2.0 * theme::MODEL_BADGE_PAD.y + 2.0) * 0.5), egui::vec2(badge_g.size().x + 2.0 * theme::MODEL_BADGE_PAD.x + 2.0, badge_g.size().y + 2.0 * theme::MODEL_BADGE_PAD.y + 2.0));
    p.rect(badge, egui::epaint::CornerRadiusF32::same(theme::MODEL_BADGE_RADIUS), c.surface, egui::Stroke::new(1.0_f32, c.border), egui::StrokeKind::Middle);
    p.galley(badge.center() - badge_g.size() * 0.5, badge_g, c.muted);
    let name_c = if fact { c.accent } else { c.text };
    let name = galley(ui, &k.title, theme::MODEL_CARD_NAME, theme::family_semibold(), name_c, Some(badge.left() - head.left() - 2.0 * pad.x));
    p.galley(egui::pos2(head.left() + pad.x, head.center().y - name.size().y * 0.5), name, name_c);
    let drag = ui.interact(head, ui.scope_id().with(("m1_card", &k.key)), egui::Sense::drag());
    let drag = if drag.dragged() { drag.on_hover_cursor(egui::CursorIcon::Grabbing) } else { drag.on_hover_cursor(egui::CursorIcon::Grab) };
    // the columns, scrolling inside the card past 210 px
    let body = egui::Rect::from_min_max(egui::pos2(r.left() + 1.0, head.bottom()), egui::pos2(r.right() - 1.0, r.bottom() - 1.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink(theme::MODEL_CARD_BODY_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(body.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt(("m1_card_body", &k.key)).scroll_source(egui::scroll_area::ScrollSource { drag: egui::scroll_area::DragScroll::Never, ..Default::default() }).auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, theme::MODEL_ROW_GAP);
        let rw = ui.available_width();
        for (col, kind) in &k.columns {
            let (row, _) = ui.allocate_exact_size(egui::vec2(rw, row_height()), egui::Sense::hover());
            let key = k.keys.contains(col);
            if key {
                ui.painter().rect_filled(row, egui::epaint::CornerRadiusF32::same(theme::MODEL_ROW_RADIUS), c.accent_soft);
            }
            let ink = if key { c.accent } else { c.text2 };
            let fam = if key { theme::family_semibold() } else { egui::FontFamily::Proportional };
            let tg = galley(ui, kind, theme::MODEL_TYPE_TEXT, if key { theme::family_mono_semibold() } else { mono() }, c.muted, None);
            let tw = tg.size().x;
            ui.painter().galley(egui::pos2(row.right() - theme::MODEL_ROW_PAD.x - tw, row.center().y - tg.size().y * 0.5), tg, c.muted);
            // v6 G5: the key marker is the prototype's key emoji
            let kw = if key { emoji::width(theme::MODEL_ROW_TEXT) + theme::EMOJI_GAP } else { 0.0 };
            let ng = galley(ui, col, theme::MODEL_ROW_TEXT, fam, ink, Some((row.width() - 3.0 * theme::MODEL_ROW_PAD.x - tw - kw).max(1.0)));
            if key {
                let side = emoji::width(theme::MODEL_ROW_TEXT);
                emoji::paint(ui, emoji::KEY, egui::Rect::from_min_size(egui::pos2(row.left() + theme::MODEL_ROW_PAD.x, row.center().y - side * 0.5), egui::vec2(side, side)));
            }
            ui.painter().galley(egui::pos2(row.left() + theme::MODEL_ROW_PAD.x + kw, row.center().y - ng.size().y * 0.5), ng, ink);
        }
    });
    // the border on top of the head and the rows
    p.rect_stroke(r, rounding, egui::Stroke::new(1.0_f32, if fact { c.accent } else { c.border }), egui::StrokeKind::Middle);
    drag.dragged().then(|| drag.drag_delta())
}
