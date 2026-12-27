//! The pieces the design gallery is made of, as the approved sample draws them: a list of cards with pictures, the paper with a design
//! on it, and the pickers of a design's columns. The Visuals and Dashboard pages use the paper and the pickers too.

use super::model::{galley, Mc};
use crate::ui::chart_render::{paint_layout, paint_with_tips};
use crate::ui::theme;
use eframe::egui;
use micro_parquet::charts::layout::ChartLayout;
use micro_parquet::designs::draw::{colour, DesignDrawing, Palette};
use micro_parquet::designs::fit::{can_take, Profile, Seen};
use micro_parquet::designs::{Design, DesignPick, DesignUse, LookKind, OnlyRows, Part};
use micro_parquet::recipes::draw::on_screen;
use micro_parquet::treat_as::Roles;
use std::sync::Arc;

pub mod words {
    pub const LOOK: &str = "Look";
    pub const ONLY: &str = "Only rows where";
    pub const ONLY_IS: &str = "is";
    pub const EVERY_ROW: &str = "All rows";
    pub const FULL: &str = "Full size";
    pub const DRAWING: &str = "Working out the design\u{2026}";
    /// The credit the district outlines ask for.
    pub const MAP_CREDIT: &str = "Map: Bangladesh Bureau of Statistics and OCHA, through geoBoundaries, CC BY 3.0 IGO.";
}

/// The sign of "Full size" (\u{2922} in the sample), from the icon font.
pub const FULL_SIGN: &str = theme::ph::ARROWS_OUT;

/// Text of several lines, `line` times its size apart.
pub(super) fn text(ui: &egui::Ui, s: &str, pt: f32, family: egui::FontFamily, ink: egui::Color32, width: f32, line: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), egui::FontId::new(pt, family), ink, width.max(1.0));
    for sec in &mut job.sections {
        sec.format.line_height = Some(pt * line);
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Puts a line of `s` at the pen and moves the pen under it.
pub(super) fn put(ui: &mut egui::Ui, s: &str, pt: f32, family: egui::FontFamily, ink: egui::Color32, line: f32) -> egui::Rect {
    let g = text(ui, s, pt, family, ink, ui.available_width(), line);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), g.size().y), egui::Sense::hover());
    ui.painter().galley(r.min, g, ink);
    r
}

/// A muted line (`.dg-note`).
pub(super) fn note(ui: &mut egui::Ui, s: &str, m: &Mc) {
    put(ui, s, theme::DG_NOTE, egui::FontFamily::Proportional, m.c.muted, theme::DG_LINE);
}

/// What stands under a card's picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Caption {
    pub name: String,
    pub line: String,
    /// What the table lacks, in the warning colour.
    pub needs: String,
}

/// The picture of a card: its shape, and the room around it.
pub(super) struct Pic {
    pub shape: egui::Vec2,
    pub pad: egui::epaint::MarginF32,
}

/// What the last click did in a list of cards.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Clicked {
    pub one: Option<usize>,
    pub twice: bool,
}

/// `.dg-list`: cards in `cols` columns, each row as tall as its tallest card. `draw` paints the picture of a card that is in view.
pub(super) fn cards(ui: &mut egui::Ui, cols: usize, pic: &Pic, list: &[Caption], on: Option<usize>, m: &Mc, rects: &mut Vec<(String, egui::Rect)>, draw: &mut dyn FnMut(&egui::Ui, usize, egui::Rect)) -> Clicked {
    let c = &m.c;
    let mut out = Clicked::default();
    let w = ((ui.available_width() - (cols as f32 - 1.0) * theme::DG_GAP) / cols as f32).floor();
    let pic_w = w - pic.pad.left - pic.pad.right;
    let pic_h = pic_w * pic.shape.y / pic.shape.x + pic.pad.top + pic.pad.bottom;
    let pad = theme::DG_CAP_PAD;
    let cap_w = w - pad.left - pad.right;
    for (row, chunk) in list.chunks(cols).enumerate() {
        let parts: Vec<Vec<(Arc<egui::Galley>, f32)>> = chunk
            .iter()
            .map(|t| {
                let mut v = vec![(text(ui, &t.name, theme::DG_CAP_NAME, theme::family_semibold(), c.text, cap_w, theme::DG_LINE), 0.0)];
                if !t.line.is_empty() {
                    v.push((text(ui, &t.line, theme::DG_CAP_LINE, egui::FontFamily::Proportional, c.text2, cap_w, theme::DG_LINE_TIGHT), 0.0));
                }
                if !t.needs.is_empty() {
                    v.push((text(ui, &t.needs, theme::DG_CAP_NEEDS, egui::FontFamily::Proportional, c.warn, cap_w, theme::DG_LINE), theme::DG_CAP_NEEDS_GAP));
                }
                v
            })
            .collect();
        let tall = parts.iter().map(|v| v.iter().map(|(g, gap)| g.size().y + gap).sum::<f32>()).fold(0.0, f32::max);
        let h = pic_h + 1.0 + pad.top + tall + pad.bottom;
        let (line, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
        ui.add_space(theme::DG_GAP);
        for (i, v) in parts.into_iter().enumerate() {
            let at = row * cols + i;
            let r = egui::Rect::from_min_size(line.min + egui::vec2(i as f32 * (w + theme::DG_GAP), 0.0), egui::vec2(w, h));
            rects.push((chunk[i].name.clone(), r));
            if !ui.is_rect_visible(r) {
                continue;
            }
            let resp = ui.interact(r, ui.scope_id().with(("dg_card", &chunk[i].name, at)), egui::Sense::click());
            let round = egui::epaint::CornerRadiusF32::same(theme::DG_CARD_RADIUS);
            if resp.hovered() {
                ui.painter().add(m.shadow_md.as_shape(r, theme::DG_CARD_RADIUS));
            }
            ui.painter().rect_filled(r, round, c.surface);
            draw(ui, at, egui::Rect::from_min_max(r.min + egui::vec2(pic.pad.left, pic.pad.top), egui::pos2(r.right() - pic.pad.right, r.top() + pic_h - pic.pad.bottom)));
            ui.painter().hline(r.x_range(), r.top() + pic_h + 0.5, theme::line(c.border));
            let mut y = r.top() + pic_h + 1.0 + pad.top;
            for (g, gap) in v {
                y += gap;
                let next = y + g.size().y;
                ui.painter().galley(egui::pos2(r.left() + pad.left, y), g, c.text);
                y = next;
            }
            let picked = on == Some(at);
            let edge = if picked || resp.has_focus() { c.accent } else if resp.hovered() { c.border_strong } else { c.border };
            ui.painter().rect_stroke(r, round, egui::Stroke::new(if picked { 2.0 } else { 1.0 }, edge), egui::StrokeKind::Inside);
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                out = Clicked { one: Some(at), twice: false };
            }
            if resp.double_clicked() {
                out = Clicked { one: Some(at), twice: true };
            }
        }
    }
    out
}

/// A drawing of the app's own shapes in `rect`, in a card or on a page.
pub(super) fn paint(ui: &egui::Ui, rect: egui::Rect, make: impl FnOnce() -> ChartLayout) {
    let l = on_screen(ui.ctx(), make);
    paint_layout(&ui.painter_at(rect), &l);
}

/// `.dg-paper` in `rect`: the heading, the line under it and the drawing. Returns whether "Full size" was pressed.
pub(super) fn paper(ui: &mut egui::Ui, id: egui::Id, rect: egui::Rect, d: &DesignDrawing, m: &Mc, full: bool, rects: &mut Vec<(String, egui::Rect)>) -> bool {
    let p = Palette::of(d.look, m.dark);
    let ink = colour(p.ink);
    let round = egui::epaint::CornerRadiusF32::same(theme::DG_PAPER_RADIUS);
    ui.painter().add(egui::epaint::Shadow { offset: [0, 1], blur: 2, spread: 0, color: m.c.shadow }.as_shape(rect, theme::DG_PAPER_RADIUS));
    ui.painter().rect(rect, round, colour(p.bg), theme::line(m.c.border), egui::StrokeKind::Inside);
    let room = rect - theme::DG_PAPER_PAD;
    let y = heading(ui, room, d, theme::DG_SAY, theme::DG_SAY_LINE, theme::DG_SUB, theme::DG_SUB_TOP, if full { theme::DG_SAY_FREE } else { 0.0 });
    let body = egui::Rect::from_min_max(egui::pos2(room.left(), y + theme::DG_SUB_BOTTOM), room.max);
    drawing(ui, id, body, d, m.dark);
    if !full {
        return false;
    }
    let b = egui::Rect::from_min_size(egui::pos2(rect.right() - theme::DG_BIG_IN - theme::DG_BIG, rect.top() + theme::DG_BIG_IN), egui::Vec2::splat(theme::DG_BIG));
    full_button(ui, b, ink, rects)
}

/// The "Full size" button in `b`.
pub(super) fn full_button(ui: &mut egui::Ui, b: egui::Rect, ink: egui::Color32, rects: &mut Vec<(String, egui::Rect)>) -> bool {
    let resp = ui.interact(b, ui.scope_id().with("dg_full"), egui::Sense::click()).on_hover_text(words::FULL).on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(b, egui::epaint::CornerRadiusF32::same(theme::DG_BIG_RADIUS), ink.gamma_multiply(0.12));
    }
    ui.painter().text(b.center(), egui::Align2::CENTER_CENTER, FULL_SIGN, egui::FontId::proportional(theme::DG_BIG_TEXT), ink);
    rects.push((words::FULL.to_string(), b));
    resp.clicked()
}

/// The heading and the line under it at the top of `room`; returns where they end.
#[allow(clippy::too_many_arguments)]
pub(super) fn heading(ui: &egui::Ui, room: egui::Rect, d: &DesignDrawing, say: f32, line: f32, sub: f32, gap: f32, free: f32) -> f32 {
    let p = Palette::of(d.look, ui.visuals().dark_mode);
    let g = text(ui, &d.say, say, theme::family_bold(), colour(p.ink), room.width() - free, line);
    let mut y = room.top() + g.size().y;
    ui.painter().galley(room.min, g, colour(p.ink));
    let g = text(ui, &d.sub, sub, egui::FontFamily::Proportional, colour(p.ink2), room.width(), theme::DG_LINE);
    y += gap;
    let end = y + g.size().y;
    ui.painter().galley(egui::pos2(room.left(), y), g, colour(p.ink2));
    end
}

/// The drawing alone, with the tips of its marks.
pub(crate) fn drawing(ui: &egui::Ui, id: egui::Id, rect: egui::Rect, d: &DesignDrawing, dark: bool) {
    if rect.width() < theme::DG_SAY || rect.height() < theme::DG_SAY {
        return;
    }
    // laid out from (0, 0): `paint_with_tips` moves it to its place
    let l = on_screen(ui.ctx(), || d.body(egui::Rect::from_min_size(egui::Pos2::ZERO, rect.size()), dark));
    paint_with_tips(ui, id, rect, l);
}

/// A design's pickers.
pub(crate) struct Pickers<'a> {
    pub design: &'static Design,
    pub profile: &'a Profile,
    pub roles: &'a Roles,
    pub now: &'a DesignUse,
    /// One under another, as in a side panel; else side by side.
    pub stacked: bool,
}

struct Field {
    id: String,
    label: String,
    items: Vec<(String, String)>,
    now: String,
}

fn same(v: &str) -> (String, String) {
    (v.to_string(), v.to_string())
}

impl Pickers<'_> {
    fn fields(&self) -> Vec<Field> {
        let mut out: Vec<Field> = Vec::new();
        for r in &self.design.roles {
            let now = self.now.column(&r.key).unwrap_or_default().to_string();
            let items = self.profile.columns.iter().filter(|c| can_take(r, c, self.roles) || c.name == now).map(|c| same(&c.name)).collect();
            out.push(Field { id: format!("role {}", r.key), label: r.label.clone(), items, now });
        }
        // a column of a few names can choose the rows
        let few: Vec<&Seen> = self.profile.columns.iter().filter(|c| (c.kind.is_string() || c.kind.is_categorical()) && !c.more && (2..=theme::DG_FEW).contains(&c.values.len())).collect();
        if !few.is_empty() {
            let now = self.now.only.clone().unwrap_or_default();
            let mut items = vec![(String::new(), words::EVERY_ROW.to_string())];
            items.extend(few.iter().map(|c| same(&c.name)));
            out.push(Field { id: "only".into(), label: words::ONLY.into(), items, now: now.column.clone() });
            if let Some(c) = few.iter().find(|c| c.name == now.column) {
                out.push(Field { id: "only is".into(), label: words::ONLY_IS.into(), items: c.values.iter().map(|v| same(v)).collect(), now: now.value });
            }
        }
        let looks = [LookKind::App, LookKind::RoyalBlue].map(|l| (l.label().to_string(), l.label().to_string()));
        out.push(Field { id: "look".into(), label: words::LOOK.into(), items: looks.to_vec(), now: self.now.look.label().to_string() });
        out
    }

    fn per_row(&self, w: f32) -> usize {
        if self.stacked { 1 } else { (((w + theme::DG_FORM_GAP.x) / (theme::DG_FORM_MIN + theme::DG_FORM_GAP.x)).floor() as usize).max(1) }
    }

    fn field_h() -> f32 {
        theme::DG_FORM_LABEL * theme::DG_LINE + theme::DG_FORM_LABEL_GAP + Self::box_h()
    }

    fn box_h() -> f32 {
        theme::DG_FIELD_TEXT * theme::DG_LINE + 2.0 * theme::DG_SELECT_PAD.y + 2.0
    }

    pub fn height(&self, w: f32) -> f32 {
        let rows = self.fields().len().div_ceil(self.per_row(w)) as f32;
        rows * Self::field_h() + (rows - 1.0) * theme::DG_FORM_GAP.y
    }

    /// Draws the pickers and returns the design with the one that was changed.
    pub fn show(&self, ui: &mut egui::Ui, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> Option<DesignUse> {
        let fields = self.fields();
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(egui::vec2(w, self.height(w)), egui::Sense::hover());
        let n = self.per_row(w);
        let mut picked = None;
        for (row, chunk) in fields.chunks(n).enumerate() {
            let fw = ((w - (n as f32 - 1.0) * theme::DG_FORM_GAP.x) / n as f32).min(if self.stacked { w } else { theme::DG_FORM_MAX });
            for (i, f) in chunk.iter().enumerate() {
                let at = area.min + egui::vec2(i as f32 * (fw + theme::DG_FORM_GAP.x), row as f32 * (Self::field_h() + theme::DG_FORM_GAP.y));
                let g = galley(ui, &f.label, theme::DG_FORM_LABEL, theme::family_semibold(), m.c.text2, Some(fw));
                ui.painter().galley(at, g, m.c.text2);
                let r = egui::Rect::from_min_size(at + egui::vec2(0.0, theme::DG_FORM_LABEL * theme::DG_LINE + theme::DG_FORM_LABEL_GAP), egui::vec2(fw, Self::box_h()));
                rects.push((format!("Pick {}", f.label), r));
                let shown = f.items.iter().find(|(v, _)| *v == f.now).map_or(f.now.as_str(), |(_, l)| l.as_str());
                if let Some(v) = super::visuals::select(ui, &format!("dg {}", f.id), r, shown, &f.items, &f.now, theme::DG_FIELD_TEXT, theme::DG_SELECT_PAD, None, m) {
                    picked = Some(self.with(&f.id, &v));
                }
            }
        }
        picked.filter(|p| p != self.now)
    }

    /// The design after `value` was picked for the field `id`.
    pub fn with(&self, id: &str, value: &str) -> DesignUse {
        let mut u = self.now.clone();
        match id {
            "look" => u.look = if value == LookKind::RoyalBlue.label() { LookKind::RoyalBlue } else { LookKind::App },
            "only" => {
                let first = self.profile.columns.iter().find(|c| c.name == value).and_then(|c| c.values.first().cloned()).unwrap_or_default();
                // no column: every row, also where the design would have started with one side
                u.only = Some(OnlyRows { column: value.to_string(), value: first });
            }
            "only is" => {
                if let Some(o) = &mut u.only {
                    o.value = value.to_string();
                }
            }
            id => {
                let role = id.trim_start_matches("role ");
                match u.picks.iter_mut().find(|p| p.role == role) {
                    Some(p) => p.column = value.to_string(),
                    None => u.picks.push(DesignPick { role: role.to_string(), column: value.to_string() }),
                }
            }
        }
        u
    }
}

/// The line the design's map needs under it, if it draws one.
pub(super) fn credit(d: &Design) -> &'static str {
    if d.roles.iter().any(|r| r.kind == Part::Place) { words::MAP_CREDIT } else { "" }
}
