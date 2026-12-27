//! A recipe's drawing in a rectangle. The engine takes a tenth of a second or more, so the last drawings are kept; on the screen a new
//! one is made in the background while the last one stays.

use super::shapes::Picture;
use super::{engine, Takes};
use crate::charts::layout::{ChartLayout, Face, LText, Prim, Role};
use crate::charts::wave_a::drawing_palette;
use crate::design::Rgb;
use egui::{pos2, vec2, Color32, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

const TITLE_PT: f32 = 14.0;
const EDGE: f32 = 12.0;
/// A recipe is drawn at least this large and made smaller to fit: most are written for about this size.
const LEAST: Vec2 = vec2(320.0, 220.0);
/// The size a recipe is tried at.
const TRIAL: Vec2 = vec2(840.0, 440.0);
/// A drawing is made for sizes this far apart, so that dragging an edge does not ask for a hundred.
const GRID: f32 = 10.0;
/// Drawings kept.
const KEPT: usize = 240;

/// A column of the table a recipe is given.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecipeColumn {
    /// Its name inside the recipe.
    pub name: String,
    /// Its name in the table.
    pub column: String,
    pub kind: Takes,
    pub rate: bool,
    pub balance: bool,
    pub values: Vec<Value>,
}

/// A recipe with the numbers it draws.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeDrawing {
    pub title: String,
    /// Shared: a page takes a copy of its charts on every frame.
    #[serde(with = "shared")]
    given: Arc<Given>,
}

/// A recipe's text and the table it draws.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Given {
    pub text: String,
    /// Which column each field of the recipe takes, by its place in `columns`.
    pub map: BTreeMap<String, usize>,
    pub columns: Vec<RecipeColumn>,
    pub count: usize,
    /// The fingerprint of all of it.
    pub key: u64,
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

impl std::ops::Deref for RecipeDrawing {
    type Target = Given;

    fn deref(&self) -> &Given {
        &self.given
    }
}

impl std::fmt::Debug for RecipeDrawing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RecipeDrawing({:?}, {} rows, {:x})", self.title, self.count, self.key)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Look {
    dark: bool,
    ink: Rgb,
    ink2: Rgb,
    muted: Rgb,
    grid: Rgb,
    line: Rgb,
    low: Rgb,
    brand: Rgb,
    good: Rgb,
    bad: Rgb,
    surface: Rgb,
    series: [Rgb; 8],
}

impl Look {
    fn now(dark: bool) -> Look {
        let p = drawing_palette(dark);
        Look {
            dark,
            ink: p.text.primary,
            ink2: p.text.secondary,
            muted: p.text.tertiary,
            grid: p.lines.border_subtle,
            line: p.lines.border_strong,
            low: p.brand.brand.mix(p.surfaces.surface, 0.85),
            brand: p.brand.brand,
            good: p.status.good.fg,
            bad: p.status.bad.fg,
            surface: p.surfaces.surface,
            series: p.data.series,
        }
    }

    fn json(&self) -> Value {
        let h = |c: Rgb| format!("#{}", c.hex_no_hash());
        json!({ "ink": h(self.ink), "ink2": h(self.ink2), "muted": h(self.muted), "grid": h(self.grid), "baseline": h(self.line), "low": h(self.low), "brand": h(self.brand), "good": h(self.good), "bad": h(self.bad), "palette": self.series.map(h) })
    }
}

pub(crate) type Done = Result<Arc<Picture>, String>;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    drawing: u64,
    /// The colours it is drawn in, as one number.
    look: u64,
    dark: bool,
    w: u32,
    h: u32,
}

#[derive(Default)]
struct Kept {
    done: Vec<(Key, Done)>,
    /// Being drawn now, one size at a time for each chart.
    asked: Vec<Key>,
}

fn kept() -> std::sync::MutexGuard<'static, Kept> {
    static KEPT_NOW: OnceLock<Mutex<Kept>> = OnceLock::new();
    KEPT_NOW.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner())
}

fn keep(key: Key, done: Done) {
    let mut k = kept();
    k.asked.retain(|a| *a != key);
    k.done.retain(|d| d.0 != key);
    if k.done.len() >= KEPT {
        let _ = k.done.remove(0);
    }
    k.done.push((key, done));
}

thread_local! {
    static SCREEN: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
}

/// Runs `f` for a page on the screen: a recipe that has no drawing yet is drawn in the background, and the page is painted again when
/// it is there. Anywhere else (a PDF, a slide, a file) a drawing is waited for.
pub fn on_screen<R>(ctx: &egui::Context, f: impl FnOnce() -> R) -> R {
    struct Back(Option<egui::Context>);
    impl Drop for Back {
        fn drop(&mut self) {
            let before = self.0.take();
            SCREEN.with(|s| *s.borrow_mut() = before);
        }
    }
    let _back = Back(SCREEN.with(|s| s.borrow_mut().replace(ctx.clone())));
    f()
}

/// Whether a page on the screen is being painted (`on_screen`).
pub(crate) fn for_screen() -> bool {
    SCREEN.with(|s| s.borrow().is_some())
}

/// The drawing for a room of `size`: the one that fits, or on the screen the nearest one there is while that is being made. `look` is the
/// colours as one number, and whether the page is dark.
pub(crate) fn picture(kind: engine::Kind, drawing: u64, look: (u64, bool), size: Vec2, least: Vec2, request: &dyn Fn(u32, u32) -> String) -> Option<Done> {
    let step = |v: f32, least: f32| ((v / GRID).round() * GRID).clamp(least, 4000.0) as u32;
    // a small room gets a drawing of the least size in its own shape, made smaller
    let up = (least.x / size.x).max(least.y / size.y).max(1.0);
    let key = Key { drawing, look: look.0, dark: look.1, w: step(size.x * up, least.x), h: step(size.y * up, least.y) };
    {
        let mut k = kept();
        if let Some(i) = k.done.iter().position(|d| d.0 == key) {
            // the ones in use are the last to go
            let d = k.done.remove(i);
            let out = d.1.clone();
            k.done.push(d);
            return Some(out);
        }
    }
    let Some(ctx) = SCREEN.with(|s| s.borrow().clone()) else {
        let done = engine::draw(kind, request(key.w, key.h)).map(Arc::new);
        keep(key, done.clone());
        return Some(done);
    };
    let mut k = kept();
    if !k.asked.iter().any(|a| a.drawing == key.drawing && a.look == key.look) {
        k.asked.push(key);
        drop(k);
        engine::draw_then(kind, request(key.w, key.h), move |p| {
            keep(key, p.map(Arc::new));
            ctx.request_repaint();
        });
        k = kept();
    }
    let far = |d: &Key| d.w.abs_diff(key.w) + d.h.abs_diff(key.h) + if d.look == key.look { 0 } else { 100_000 };
    k.done.iter().filter(|d| d.0.drawing == key.drawing && d.0.dark == key.dark).min_by_key(|d| far(&d.0)).map(|d| d.1.clone())
}

impl RecipeDrawing {
    pub fn new(title: String, text: String, map: BTreeMap<String, usize>, columns: Vec<RecipeColumn>, count: usize) -> RecipeDrawing {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut h);
        map.hash(&mut h);
        for c in &columns {
            (&c.name, c.rate, c.balance, c.kind == Takes::Date).hash(&mut h);
            for v in &c.values {
                match v {
                    Value::Null => 0u8.hash(&mut h),
                    Value::String(s) => s.hash(&mut h),
                    v => v.as_f64().unwrap_or(0.0).to_bits().hash(&mut h),
                }
            }
        }
        RecipeDrawing { title, given: Arc::new(Given { text, map, columns, count, key: h.finish() }) }
    }

    fn request(&self, look: &Look, w: u32, h: u32) -> String {
        let map: BTreeMap<&str, &str> = self.map.iter().filter_map(|(k, i)| Some((k.as_str(), self.columns.get(*i)?.name.as_str()))).collect();
        let named = |f: &dyn Fn(&RecipeColumn) -> bool| self.columns.iter().filter(|c| f(c)).map(|c| c.name.as_str()).collect::<Vec<_>>();
        json!({
            "text": self.text,
            "deneb": self.text.contains("\"usermeta\""),
            "map": map,
            "names": named(&|_| true),
            "columns": self.columns.iter().map(|c| &c.values).collect::<Vec<_>>(),
            "dates": self.columns.iter().map(|c| c.kind == Takes::Date).collect::<Vec<_>>(),
            "count": self.count,
            "rates": named(&|c| c.rate),
            "balances": named(&|c| c.balance),
            "w": w,
            "h": h,
            "theme": look.json(),
        })
        .to_string()
    }

    fn picture(&self, look: Look, size: Vec2) -> Option<Done> {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        look.hash(&mut h);
        picture(engine::Kind::Recipe, self.key, (h.finish(), look.dark), size, LEAST, &|w, h| self.request(&look, w, h))
    }

    /// Draws the recipe in `rect`, under the chart's title; an empty title takes no space.
    pub fn layout(&self, rect: Rect, dark: bool) -> ChartLayout {
        let look = Look::now(dark);
        let c32 = |c: Rgb| Color32::from_rgb(c.r, c.g, c.b);
        let mut out = ChartLayout::blank(rect, c32(look.surface));
        out.dark = dark;
        let mut room = rect.shrink(EDGE);
        if !self.title.is_empty() {
            let r = Rect::from_min_size(room.min, vec2(room.width(), TITLE_PT * 1.3));
            out.texts.push(LText { text: self.title.clone(), rect: r, pt: TITLE_PT, face: Face::Semibold, colour: c32(look.ink), role: Role::Title, angle: 0.0 });
            out.title = Some(r);
            room.min.y += TITLE_PT * 1.3 + 8.0;
        }
        if room.width() < 60.0 || room.height() < 40.0 {
            return out;
        }
        let said = |out: &mut ChartLayout, text: String| {
            out.message = Some(text.clone());
            let pt = 11.0;
            let lines = crate::charts::axis::wrap_text(&text, room.width(), &|s| s.chars().count() as f32 * pt * 0.5);
            let h = lines.len() as f32 * pt * 1.4;
            for (i, l) in lines.into_iter().enumerate() {
                let w = l.chars().count() as f32 * pt * 0.5;
                let at = pos2(room.center().x - w / 2.0, room.center().y - h / 2.0 + i as f32 * pt * 1.4);
                out.texts.push(LText { text: l, rect: Rect::from_min_size(at, vec2(w, pt * 1.3)), pt, face: Face::Regular, colour: c32(look.ink2), role: Role::Message, angle: 0.0 });
            }
        };
        match self.picture(look, room.size()) {
            None => said(&mut out, "Drawing the recipe\u{2026}".to_string()),
            Some(Err(e)) => said(&mut out, e),
            Some(Ok(p)) => put(&mut out, &p, room, &look),
        }
        out
    }

    /// The numbers the recipe is given: a header and the rows.
    pub fn table(&self) -> (Vec<String>, Vec<Vec<crate::charts::extended::Cell>>) {
        use crate::charts::extended::Cell;
        let cell = |c: &RecipeColumn, r: usize| match (c.kind, c.values.get(r)) {
            (Takes::Number, v) => Cell::Number(v.and_then(Value::as_f64)),
            (_, Some(Value::String(s))) => Cell::Text(s.replace('T', if c.kind == Takes::Date { " " } else { "T" })),
            _ => Cell::Text(String::new()),
        };
        (self.columns.iter().map(|c| c.name.clone()).collect(), (0..self.count).map(|r| self.columns.iter().map(|c| cell(c, r)).collect()).collect())
    }
}

/// Draws the recipe once to see that it works: what it says about itself, or why it can't be drawn.
pub(crate) fn trial(d: &RecipeDrawing) -> Result<Vec<String>, String> {
    d.picture(Look::now(false), TRIAL).unwrap_or_else(|| Err("The recipe could not be drawn.".to_string())).map(|p| p.notes.clone())
}

/// Puts the drawing in the middle of `room`, as large as fits.
fn put(out: &mut ChartLayout, p: &Picture, room: Rect, look: &Look) {
    place(out, p, room, &|l| readable(l, look));
}

/// The same for a drawing whose colours are the app's own.
pub(crate) fn put_as_drawn(out: &mut ChartLayout, p: &Picture, room: Rect) {
    place(out, p, room, &|_| {});
}

fn place(out: &mut ChartLayout, p: &Picture, room: Rect, look: &dyn Fn(&mut ChartLayout)) {
    let k = (room.width() / p.size.x).min(room.height() / p.size.y);
    // a drawing with a size of its own is not blown up without end
    let k = k.min(2.5);
    let by = room.min + (room.size() - p.size * k) / 2.0;
    let mut l = ChartLayout::blank(Rect::from_min_size(Pos2::ZERO, p.size), out.surface);
    l.prims = p.prims.clone();
    l.texts = p.texts.clone();
    look(&mut l);
    let l = crate::slides::scene::scaled(l, k, by.to_vec2());
    let of = |r: Rect| Rect::from_min_max(by + r.min.to_vec2() * k, by + r.max.to_vec2() * k);
    out.prims.extend(l.prims);
    out.texts.extend(l.texts);
    out.marks.extend(p.marks.iter().cloned().map(|mut m| {
        m.rect = of(m.rect);
        m
    }));
}

fn light(c: Color32) -> f32 {
    let f = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// A recipe written for a white page has black words, and one for a dark page white ones. Words and thin lines that can't be seen on
/// the app's own background take the app's ink; those on a mark keep their colour.
fn readable(l: &mut ChartLayout, look: &Look) {
    let surface = l.surface;
    let under = |p: Pos2, before: &[Prim]| -> Color32 {
        before
            .iter()
            .rev()
            .find_map(|q| match q {
                Prim::Rect { rect, fill, .. } if fill.a() > 110 && rect.contains(p) => Some(*fill),
                Prim::Circle { c, r, fill, .. } if fill.a() > 110 && (p - *c).length() <= *r => Some(*fill),
                Prim::Flat { tris, fill, .. } if fill.a() > 110 && tris.iter().any(|t| within(t, p)) => Some(*fill),
                _ => None,
            })
            .unwrap_or(surface)
    };
    for t in &mut l.texts {
        if contrast(t.colour, surface) < 2.0 {
            let on = under(t.rect.center(), &l.prims);
            if on == surface || contrast(on, surface) < 1.05 {
                t.colour = Color32::from_rgb(look.ink.r, look.ink.g, look.ink.b);
            }
        }
    }
    let weak: Vec<usize> = l.prims.iter().enumerate().filter(|(_, q)| matches!(q, Prim::Line { col, .. } if col.a() > 200 && look.dark && contrast(*col, surface) < 1.25)).map(|(i, _)| i).collect();
    // lines a dark page hides: only where nothing is under them
    for i in weak.into_iter().take(4000) {
        let Some((a, b)) = (match &l.prims[i] {
            Prim::Line { a, b, .. } => Some((*a, *b)),
            _ => None,
        }) else {
            continue;
        };
        if under(a + (b - a) * 0.5, &l.prims[..i]) == surface {
            if let Some(Prim::Line { col, .. }) = l.prims.get_mut(i) {
                *col = Color32::from_rgb(look.ink2.r, look.ink2.g, look.ink2.b);
            }
        }
    }
}

fn within(t: &[Pos2; 3], p: Pos2) -> bool {
    let side = |a: Pos2, b: Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let s = [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])];
    s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
}
