//! Pictures of the gallery that are not one design: a whole page (`DG.page` of the approved sample) and the small pictures of the plain
//! charts.

use super::draw::{colour, DesignDrawing, Palette};
use super::{LookKind, Page};
use crate::charts::layout::{ChartLayout, Face, LText, Prim, Role};
use crate::recipes::draw::{picture, put_as_drawn};
use crate::recipes::engine::Kind;
use crate::slides::scene::scaled;
use egui::{pos2, vec2, Color32, Rect, Vec2};
use serde_json::json;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// The page is laid out at this size and made smaller to fit its place: the small picture of the list, and the large one.
const SMALL: Vec2 = vec2(400.0, 250.0);
pub const LARGE: Vec2 = vec2(1130.0, 700.0);
/// The page's own ground: light, dark, and under the Royal blue cards.
const GROUND_LIGHT: &str = "#EEF2F7";
const GROUND_DARK: &str = "#0B1117";
const GROUND_BLUE: &str = "#0E2F66";
/// Around a card's content, and the room its heading takes.
const PAD: f32 = 14.0;
const HEAD: f32 = 26.0;
/// How strong a design stays that the user's tables can't fill.
const FAINT: f32 = 0.42;

/// What stands in a place of the page.
pub struct Shown {
    pub drawing: Arc<DesignDrawing>,
    /// The user's tables can't fill it: the picture is the sample's.
    pub faint: bool,
}

pub fn ground(look: LookKind, dark: bool) -> Color32 {
    colour(match (look, dark) {
        (LookKind::RoyalBlue, _) => GROUND_BLUE,
        (_, true) => GROUND_DARK,
        _ => GROUND_LIGHT,
    })
}

fn text(out: &mut ChartLayout, s: &str, at: egui::Pos2, pt: f32, bold: bool, ink: Color32, room: f32) {
    let size = |s: &str| super::draw::width_of(s, pt, bold);
    let mut s = s.to_string();
    if size(&s) > room {
        while !s.is_empty() && size(&format!("{s}\u{2026}")) > room {
            s.pop();
        }
        s = format!("{}\u{2026}", s.trim_end());
    }
    let rect = Rect::from_min_size(at, vec2(size(&s), pt * 1.257));
    out.texts.push(LText { text: s, rect, pt, face: if bold { Face::Semibold } else { Face::Regular }, colour: ink, role: Role::Label, angle: 0.0 });
}

/// The page as one picture in the middle of `rect`. `size` is what it is laid out at: `LARGE`, or the screen for the full size.
/// `mini` is the list's picture, without words. `of` gives each design its drawing; one that is still being worked out is left empty.
pub fn page(p: &Page, rect: Rect, size: Vec2, look: LookKind, dark: bool, mini: bool, of: &dyn Fn(&str) -> Option<Shown>) -> ChartLayout {
    let size = if mini { SMALL } else { size };
    let c = Palette::of(look, dark);
    let (w, h) = (size.x, size.y);
    let mut l = ChartLayout::blank(Rect::from_min_size(egui::Pos2::ZERO, size), ground(look, dark));
    l.dark = dark;
    l.prims.push(Prim::Rect { rect: l.rect, fill: ground(look, dark), round: [0.0; 4] });
    let gap = w * 0.012;
    let unit = (w - gap) / 12.0;
    let top = h * 0.13;
    let round = [w / 130.0; 4];
    let card = |l: &mut ChartLayout, r: Rect| l.prims.push(Prim::Rect { rect: r, fill: colour(c.bg), round });
    let step = (w - gap) / p.figures.len().max(1) as f32;
    for (i, id) in p.figures.iter().enumerate() {
        let r = Rect::from_min_size(pos2(gap + i as f32 * step, gap), vec2(step - gap, top - gap));
        card(&mut l, r);
        let Some(s) = of(id) else { continue };
        let strong = |hex| if s.faint { colour(hex).gamma_multiply(FAINT) } else { colour(hex) };
        // a figure says "value, note"
        let (value, note) = s.drawing.sub.split_once(", ").unwrap_or((&s.drawing.sub, ""));
        if mini {
            let pt = top * 0.3;
            text(&mut l, value, pos2(r.left() + w * 0.012, r.top() + top * 0.56 - pt * 0.97), pt, true, strong(c.ink), r.width() - w * 0.02);
        } else {
            let room = r.width() - 2.0 * PAD;
            let pt = (top * 0.32).min(24.0);
            text(&mut l, &s.drawing.say, pos2(r.left() + PAD, r.top() + 20.0 - 12.0 * 0.97), 12.0, false, strong(c.mut_), room);
            text(&mut l, value, pos2(r.left() + PAD, r.top() + top * 0.58 - pt * 0.97), pt, true, strong(c.ink), room);
            text(&mut l, note, pos2(r.left() + PAD, top - 9.0 - 11.0 * 0.97), 11.0, false, strong(c.mut_), room);
        }
    }
    // the designs, in rows of 12 columns
    let mut rows: Vec<Vec<&super::PageTile>> = Vec::new();
    let mut used = 0;
    for t in &p.tiles {
        if used == 0 {
            rows.push(Vec::new());
        }
        if let Some(r) = rows.last_mut() {
            r.push(t);
        }
        used = (used + t.wide) % 12;
    }
    let high = |r: &[&super::PageTile]| r.first().map_or(1, |t| t.high.max(1)) as f32;
    let all: f32 = rows.iter().map(|r| high(r)).sum();
    let mut y = top;
    for r in &rows {
        let rh = (h - top - gap) * high(r) / all.max(1.0);
        let mut x = gap;
        for t in r {
            let place = Rect::from_min_size(pos2(x, y + gap), vec2(t.wide as f32 * unit - gap, rh - gap));
            x += t.wide as f32 * unit;
            card(&mut l, place);
            let Some(s) = of(&t.design) else { continue };
            let mut inner = place.shrink(if mini { w * 0.012 } else { PAD });
            if !mini {
                let ink = if s.faint { colour(c.ink).gamma_multiply(FAINT) } else { colour(c.ink) };
                text(&mut l, &s.drawing.say, pos2(inner.left(), inner.top() + 9.0 - 13.0 * 0.97), 13.0, true, ink, inner.width());
                inner.min.y += HEAD;
            }
            let d = s.drawing.in_look(look);
            let mut part = if mini { d.small(inner, dark) } else { d.body(inner, dark) };
            if s.faint {
                fade(&mut part, colour(c.bg));
            }
            l.prims.append(&mut part.prims);
            l.texts.append(&mut part.texts);
        }
        y += rh;
    }
    let k = (rect.width() / w).min(rect.height() / h);
    let by = rect.min + (rect.size() - size * k) / 2.0;
    let mut out = scaled(l, k, by.to_vec2());
    out.rect = rect;
    out
}

/// Makes a drawing on `ground` pale, as the gallery shows a design the table can't fill.
pub fn fade(l: &mut ChartLayout, ground: Color32) {
    let veil = Color32::from_rgba_unmultiplied(ground.r(), ground.g(), ground.b(), ((1.0 - FAINT) * 255.0) as u8);
    for t in &mut l.texts {
        t.colour = t.colour.gamma_multiply(FAINT);
    }
    l.prims.push(Prim::Rect { rect: l.rect, fill: veil, round: [0.0; 4] });
}

/// The small picture of a plain chart.
pub fn icon(name: &str, rect: Rect, accent: Color32, border: Color32) -> ChartLayout {
    let hex = |c: Color32| format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
    let mut h = std::collections::hash_map::DefaultHasher::new();
    ("icon", name).hash(&mut h);
    let mut look = std::collections::hash_map::DefaultHasher::new();
    (accent, border).hash(&mut look);
    let mut out = ChartLayout::blank(rect, Color32::TRANSPARENT);
    let ask = |w: u32, h: u32| json!({ "icon": name, "w": w, "h": h, "accent": hex(accent), "border": hex(border) }).to_string();
    if let Some(Ok(p)) = picture(Kind::Design, h.finish(), (look.finish(), false), rect.size(), vec2(50.0, 28.0), &ask) {
        put_as_drawn(&mut out, &p, rect);
    }
    out
}
