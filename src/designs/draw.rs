//! A design in a rectangle: what its numbers say, and the drawing under it. The drawing is made by the script engine and kept, as a
//! recipe's is (`recipes::draw`).

use super::LookKind;
use crate::charts::layout::{ChartLayout, Face, LText, Measure, Prim, Role};
use crate::charts::pdf::PdfMeasure;
use crate::recipes::draw::{picture, put_as_drawn};
use crate::recipes::engine::{tell, Kind};
use egui::{pos2, vec2, Color32, Rect, Vec2};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

const EDGE: f32 = 12.0;
const NAME_PT: f32 = 11.0;
/// The sample's heading (`.dg-say`) and the line under it.
const SAY_PT: f32 = 14.0;
const SUB_PT: f32 = 11.0;
const LINE: f32 = 1.35;
/// The line under the heading is left out where the drawing needs the room.
const SUB_FROM: f32 = 210.0;
/// Below this a design has no words.
const LEAST: Vec2 = vec2(120.0, 80.0);
const FIGURE_LEAST: Vec2 = vec2(60.0, 32.0);

/// The colours a design is drawn in (`DG.PAL` of the approved sample).
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: &'static str,
    pub ink: &'static str,
    pub ink2: &'static str,
    pub mut_: &'static str,
    pub grid: &'static str,
    soft: &'static str,
    land: &'static str,
    edge: &'static str,
    /// The eight colours of its marks, in order.
    pub s: [&'static str; 8],
    bad: &'static str,
    hi: &'static str,
    seq: [&'static str; 5],
    on: &'static str,
}

const LIGHT: Palette = Palette {
    bg: "#FFFFFF",
    ink: "#0F172A",
    ink2: "#475569",
    mut_: "#64748B",
    grid: "#E2E8F0",
    soft: "#D5DEE9",
    land: "#E9EEF4",
    edge: "#FFFFFF",
    s: ["#1F5FAD", "#0E7C66", "#D97706", "#C23643", "#6D4AC4", "#0284C7", "#A16207", "#475569"],
    bad: "#C23643",
    hi: "#D97706",
    seq: ["#DCE8F7", "#A9C8EC", "#6C9FDB", "#2F72C3", "#123F7C"],
    on: "#FFFFFF",
};
const DARK: Palette = Palette {
    bg: "#111923",
    ink: "#F1F5F9",
    ink2: "#B4C0CF",
    mut_: "#94A3B8",
    grid: "#243040",
    soft: "#33435A",
    land: "#1D2938",
    edge: "#111923",
    s: ["#60A5FA", "#2DD4BF", "#FBBF24", "#E13D5A", "#A78BFA", "#38BDF8", "#E8A33D", "#94A3B8"],
    bad: "#F0647C",
    hi: "#FBBF24",
    seq: ["#1C3350", "#25508A", "#3B7BCB", "#77B0F8", "#CFE3FF"],
    on: "#08172B",
};
/// The owner's pick (27 Dec 2026) in place of the sample's royal blue (#133B7C), which was harsh.
const BLUE: Palette = Palette {
    bg: "#E8F0FA",
    ink: "#16325C",
    ink2: "#3F5677",
    mut_: "#566B8A",
    grid: "#CBD9EB",
    soft: "#BFD0E6",
    land: "#D5E2F2",
    edge: "#E8F0FA",
    s: ["#1F5FAD", "#0E7C66", "#D97706", "#C23643", "#6D4AC4", "#0284C7", "#A16207", "#475569"],
    bad: "#C23643",
    hi: "#D97706",
    seq: ["#C5D9F1", "#9BBDE6", "#6C9FDB", "#2F72C3", "#123F7C"],
    on: "#FFFFFF",
};
/// The colourful palette of the charts (`charts::looks`), on the app's own page.
const BRIGHT: Palette = Palette {
    s: ["#7C3AED", "#4D9A0B", "#E8369A", "#C78500", "#2F6BF2", "#EA580C", "#0891B2", "#DC2645"],
    bad: "#DC2645",
    hi: "#EA580C",
    seq: ["#EDE5FD", "#CDB5F9", "#A67DF3", "#7C3AED", "#4C1D95"],
    ..LIGHT
};
const BRIGHT_DARK: Palette = Palette {
    s: ["#8F63F7", "#5FA31A", "#E84BA6", "#C48F12", "#4A86F7", "#EC6A1C", "#0AA0C4", "#EF4763"],
    bad: "#EF4763",
    hi: "#EC6A1C",
    seq: ["#2F2456", "#4F35A0", "#7A52E0", "#A98BFA", "#E0D5FF"],
    ..DARK
};

thread_local! {
    static WIDTH: PdfMeasure = PdfMeasure::new();
}

/// A colour written as "#1F5FAD".
pub fn colour(hex: &str) -> Color32 {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

impl Palette {
    pub fn of(look: LookKind, dark: bool) -> &'static Palette {
        match (look, dark) {
            (LookKind::Blue, _) => &BLUE,
            (LookKind::App, true) => &DARK,
            (LookKind::App, false) => &LIGHT,
            (LookKind::Colourful, true) => &BRIGHT_DARK,
            (LookKind::Colourful, false) => &BRIGHT,
        }
    }

    fn json(&self) -> Value {
        json!({ "bg": self.bg, "ink": self.ink, "ink2": self.ink2, "mut": self.mut_, "grid": self.grid, "soft": self.soft, "land": self.land, "edge": self.edge, "s": self.s, "bad": self.bad, "hi": self.hi, "seq": self.seq, "on": self.on })
    }
}

/// The width of a text at `pt`.
pub(crate) fn width_of(text: &str, pt: f32, bold: bool) -> f32 {
    WIDTH.with(|m| m.size(text, pt, bold).x)
}

/// A design with the numbers it draws.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct DesignDrawing {
    pub title: String,
    pub look: LookKind,
    /// Shared: a page takes a copy of its charts on every frame.
    #[serde(with = "shared")]
    given: Arc<Given>,
}

/// What a design says and draws.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Given {
    /// The heading, worked out from the numbers, and the line under it.
    pub say: String,
    pub sub: String,
    /// A figure of a whole page (`is_figure`).
    pub figure: bool,
    ask: Value,
    columns: Vec<String>,
    values: Vec<Vec<Value>>,
    key: u64,
}

mod shared {
    use super::{Arc, Given};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &Arc<Given>, s: S) -> Result<S::Ok, S::Error> {
        Given::serialize(v, s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<Given>, D::Error> {
        Given::deserialize(d).map(Arc::new)
    }
}

impl std::ops::Deref for DesignDrawing {
    type Target = Given;

    fn deref(&self) -> &Given {
        &self.given
    }
}

impl std::fmt::Debug for DesignDrawing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DesignDrawing({:?}, {:?}, {:?}, {:x})", self.title, self.look, self.say, self.key)
    }
}

impl DesignDrawing {
    /// The design with its numbers; a table it can't show is refused here, in every place the chart is used.
    pub(crate) fn new(title: String, look: LookKind, ask: Value, columns: Vec<String>, values: Vec<Vec<Value>>) -> Result<DesignDrawing, String> {
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Said {
            error: Option<String>,
            say: String,
            sub: String,
        }
        let text = ask.to_string();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut h);
        let said: Said = serde_json::from_str(&tell(Kind::Design, "designSay", text)?).map_err(|_| "The design engine gave no answer.".to_string())?;
        if let Some(e) = said.error {
            return Err(e);
        }
        Ok(DesignDrawing { title, look, given: Arc::new(Given { say: said.say, sub: said.sub, figure: ask["id"].as_str().is_some_and(super::is_figure), ask, columns, values, key: h.finish() }) })
    }

    /// The same numbers in another look.
    pub fn in_look(&self, look: LookKind) -> DesignDrawing {
        DesignDrawing { look, ..self.clone() }
    }

    fn picture(&self, look: LookKind, dark: bool, size: Vec2, mini: bool) -> Option<crate::recipes::draw::Done> {
        let p = Palette::of(look, dark);
        // a design that looks the same on a dark page is drawn once
        let marked = (look, look != LookKind::Blue && dark);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (marked, mini).hash(&mut h);
        picture(Kind::Design, self.key ^ u64::from(mini), (h.finish(), marked.1), size, if self.figure { FIGURE_LEAST } else { LEAST }, &|w, h| {
            let mut ask = self.ask.clone();
            if let Some(o) = ask.as_object_mut() {
                o.insert("w".into(), w.into());
                o.insert("h".into(), h.into());
                o.insert("look".into(), p.json());
                o.insert("mini".into(), mini.into());
            }
            ask.to_string()
        })
    }

    /// The small picture of the gallery: the shapes alone.
    pub fn small(&self, rect: Rect, dark: bool) -> ChartLayout {
        let p = Palette::of(self.look, dark);
        let mut out = ChartLayout::blank(rect, colour(p.bg));
        out.dark = dark;
        if let Some(Ok(pic)) = self.picture(self.look, dark, rect.size(), true) {
            put_as_drawn(&mut out, &pic, rect);
        }
        out
    }

    /// Draws the design in `rect`: its name when `title` is not empty, what it says, and the drawing.
    pub fn layout(&self, rect: Rect, dark: bool) -> ChartLayout {
        let p = Palette::of(self.look, dark);
        let mut out = ChartLayout::blank(rect, colour(p.bg));
        out.dark = dark;
        if self.look == LookKind::Blue {
            out.prims.push(Prim::Rect { rect, fill: colour(p.bg), round: [6.0; 4] });
        }
        if self.figure {
            // a figure's name is its card's title; where the page has no card (a PDF) it stands over the figure
            let mut room = rect;
            if !self.title.is_empty() {
                room = room.shrink(EDGE);
                let w = WIDTH.with(|m| m.size(&self.title, NAME_PT, true).x).min(room.width());
                let r = Rect::from_min_size(room.min, vec2(w, NAME_PT * 1.257));
                out.texts.push(LText { text: self.title.clone(), rect: r, pt: NAME_PT, face: Face::Semibold, colour: colour(p.ink), role: Role::Title, angle: 0.0 });
                out.title = Some(r);
                room.min.y += NAME_PT * LINE;
            }
            match self.picture(self.look, dark, room.size(), false) {
                Some(Ok(pic)) => put_as_drawn(&mut out, &pic, room),
                Some(Err(e)) => out.message = Some(e),
                None => {}
            }
            return out;
        }
        let mut room = rect.shrink(EDGE);
        if room.width() < 60.0 || room.height() < 40.0 {
            return out;
        }
        let lines = |out: &mut ChartLayout, room: &mut Rect, text: &str, pt: f32, face: Face, ink: &str, role: Role, most: usize| {
            let size = |s: &str| WIDTH.with(|m| m.size(s, pt, face == Face::Semibold).x);
            let mut l = crate::charts::axis::wrap_text(text, room.width(), &size);
            if l.len() > most {
                l.truncate(most);
                if let Some(end) = l.last_mut() {
                    while !end.is_empty() && size(&format!("{end}\u{2026}")) > room.width() {
                        end.pop();
                    }
                    *end = format!("{}\u{2026}", end.trim_end());
                }
            }
            let mut first = None;
            for t in l {
                let r = Rect::from_min_size(room.min, vec2(size(&t).min(room.width()), pt * 1.257));
                first.get_or_insert(r);
                out.texts.push(LText { text: t, rect: r, pt, face, colour: colour(ink), role, angle: 0.0 });
                room.min.y += pt * LINE;
            }
            first
        };
        if !self.title.is_empty() && self.title != self.say {
            out.title = lines(&mut out, &mut room, &self.title, NAME_PT, Face::Regular, p.mut_, Role::Title, 1);
        }
        let tall = rect.height() >= SUB_FROM;
        lines(&mut out, &mut room, &self.say, SAY_PT, Face::Semibold, p.ink, Role::Label, if tall { 2 } else { 1 });
        if tall {
            lines(&mut out, &mut room, &self.sub, SUB_PT, Face::Regular, p.ink2, Role::Label, if rect.height() >= SUB_FROM * 1.5 { 3 } else { 2 });
        }
        room.min.y += 8.0;
        if room.height() >= 30.0 {
            self.shapes(&mut out, room, dark);
        }
        out
    }

    /// The drawing alone, where a page writes the heading itself.
    pub fn body(&self, rect: Rect, dark: bool) -> ChartLayout {
        let mut out = ChartLayout::blank(rect, colour(Palette::of(self.look, dark).bg));
        out.dark = dark;
        self.shapes(&mut out, rect, dark);
        out
    }

    /// How far the drawing in a room of this size reached past its edge, where it is cut (nothing should).
    pub fn past(&self, size: Vec2) -> Option<f32> {
        Some(self.picture(self.look, false, size, false)?.ok()?.past)
    }

    fn shapes(&self, out: &mut ChartLayout, room: Rect, dark: bool) {
        let ink = colour(Palette::of(self.look, dark).ink2);
        let said = |out: &mut ChartLayout, text: String| {
            out.message = Some(text.clone());
            let lines = WIDTH.with(|m| crate::charts::axis::wrap_text(&text, room.width(), &|s| m.size(s, SUB_PT, false).x));
            let top = room.center().y - lines.len() as f32 * SUB_PT * LINE / 2.0;
            for (i, text) in lines.into_iter().enumerate() {
                let w = WIDTH.with(|m| m.size(&text, SUB_PT, false).x).min(room.width());
                let at = pos2(room.center().x - w / 2.0, top + i as f32 * SUB_PT * LINE);
                out.texts.push(LText { text, rect: Rect::from_min_size(at, vec2(w, SUB_PT * 1.3)), pt: SUB_PT, face: Face::Regular, colour: ink, role: Role::Message, angle: 0.0 });
            }
        };
        match self.picture(self.look, dark, room.size(), false) {
            None => said(out, "Drawing the design\u{2026}".to_string()),
            Some(Err(e)) => said(out, e),
            Some(Ok(pic)) => put_as_drawn(out, &pic, room),
        }
    }

    /// The design's numbers: a header and the rows, unrounded.
    pub fn table(&self) -> (Vec<String>, Vec<Vec<crate::charts::extended::Cell>>) {
        use crate::charts::extended::Cell;
        let cell = |v: &Value| match v {
            Value::String(s) => Cell::Text(s.clone()),
            v => Cell::Number(v.as_f64()),
        };
        (self.columns.clone(), self.values.iter().map(|r| r.iter().map(cell).collect()).collect())
    }
}
