//! One slide laid out in points, for the page, the small pictures, Present and the PDF: they all draw the same marks
//! (`ChartLayout`, what the chart renderers already draw). The PowerPoint file is written from the same places and the same
//! table plan (`pptx`), so its slide has the same things at the same spots.

use super::content::{self, KpiText, Line, Numbers, SlideData, TablePlan};
use super::{spec, Cover, Deck, LayoutKind, Slide, SlideItem, SlotRect, What};
use crate::charts::axis::fit_text;
use crate::charts::layout::{layout_chart, ChartLayout, Face, LText, LayoutOpts, Measure, Prim, Role};
use egui::{pos2, vec2, Color32, Pos2, Rect, Vec2};

/// What a slide is drawn from besides itself.
pub struct Ctx<'a> {
    pub deck: &'a Deck,
    pub numbers: &'a Numbers,
    /// The as-of date in words; a frozen deck brings its own.
    pub as_of: &'a str,
    pub name_of: &'a dyn Fn(&SlideItem) -> String,
}

/// A chart on a slide is laid out this much smaller and drawn larger, so that its text can be read from a distance.
const CHART_ZOOM: f32 = 1.12;
/// The room of a logo, and of the one on a title slide.
pub const LOGO: Vec2 = vec2(96.0, 32.0);
pub const LOGO_COVER: Vec2 = vec2(170.0, 48.0);
pub const LOGO_TOP: f32 = 26.0;
pub const LOGO_COVER_TOP: f32 = 44.0;

pub fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Ctx<'_> {
    /// "Treasury · As of 31 Oct 2026 · Only Corporate".
    pub fn footer(&self, s: &Slide) -> String {
        let date = match (&self.deck.frozen, self.deck.as_of) {
            (_, false) => String::new(),
            (Some(f), _) if f.as_of.is_empty() => format!("Frozen on {}", f.at),
            (Some(f), _) => format!("Frozen, as of {}", f.as_of),
            (None, _) if self.as_of.is_empty() => String::new(),
            (None, _) => format!("As of {}", self.as_of),
        };
        let only = s.filter.as_ref().map(|f| format!("Only {}", f.words())).unwrap_or_default();
        [self.deck.footer.trim().to_string(), date, only].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
    }

    pub fn title(&self, s: &Slide) -> String {
        super::titles::title_of(s, self.numbers, self.name_of)
    }

    /// The slides one slide of the page takes in the file: more than one when a table goes on.
    pub fn parts(&self, s: &Slide) -> usize {
        let rects = s.rects(self.deck.size);
        s.items().filter_map(|(i, it)| Some(content::plan_of(it, self.numbers, rects.get(i)?.rect.size(), 0)?.parts)).max().unwrap_or(1)
    }

    /// The slides of the file: (position on the page, part).
    pub fn out(&self) -> Vec<(usize, usize)> {
        self.deck.slides.iter().enumerate().filter(|(_, s)| !s.left_out).flat_map(|(i, s)| (0..self.parts(s)).map(move |p| (i, p))).collect()
    }

    /// The number of slide `i` in the file (its first, when it takes several).
    pub fn number_of(&self, i: usize) -> usize {
        1 + self.deck.slides.iter().take(i).filter(|s| !s.left_out).map(|s| self.parts(s)).sum::<usize>()
    }
}

/// The words of a text box with its live numbers in place; a number that is not there is written as why.
pub fn live_text(item: &SlideItem, numbers: &Numbers) -> String {
    let What::Words { text, .. } = &item.what else { return String::new() };
    let names = item.live_names();
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(a) = rest.find("{{") {
        let Some(b) = rest[a..].find("}}") else { break };
        out.push_str(&rest[..a]);
        let name = rest[a + 2..a + b].trim();
        let shown = names.iter().position(|n| n == name).and_then(|k| numbers.get(&item.live_key(k)));
        match shown {
            Some(SlideData::Kpi(k)) => out.push_str(&k.value),
            Some(SlideData::Problem(_)) => out.push_str(&format!("[{name}: not found]")),
            _ if name.is_empty() => {}
            _ => out.push('\u{2026}'),
        }
        rest = &rest[a + b + 2..];
    }
    out + rest
}

/// One line of a text box: where it starts and its pieces.
#[derive(Clone, Debug, PartialEq)]
pub struct WordLine {
    pub y: f32,
    /// The first line of a bullet.
    pub bullet: bool,
    pub x: f32,
    /// (text, bold, x from the left of the box)
    pub spans: Vec<(String, bool, f32)>,
}

pub const BULLET_INDENT: f32 = 16.0;
pub const PARA_GAP: f32 = 9.0;
/// Words beside each other are measured letter by letter, as a PDF sets them, and this much larger: at its own size a letter's width
/// is rounded to whole pixels.
const FINE: f32 = 8.0;

/// "- words" as (true, "words").
pub fn bullet_of(line: &str) -> (bool, &str) {
    match line.trim_start().strip_prefix("- ") {
        Some(r) => (true, r),
        None => (false, line),
    }
}

/// Breaks a text into lines `w` wide; the lines and the height they take.
pub fn word_lines(text: &str, pt: f32, w: f32, size: &dyn Fn(&str, f32, bool) -> f32) -> (Vec<WordLine>, f32) {
    let line_h = pt * spec::LEADING;
    let mut out = Vec::new();
    let mut y = 0.0;
    for para in text.split('\n') {
        let (bullet, words) = bullet_of(para);
        let left = if bullet { BULLET_INDENT } else { 0.0 };
        let mut line = WordLine { y, bullet, x: left, spans: Vec::new() };
        let mut x = left;
        for run in crate::report_marks::parse(words) {
            let space = size(" ", pt, run.bold);
            for word in run.text.split_inclusive(' ') {
                let bare = size(word.trim_end(), pt, run.bold);
                let full = bare + space * (word.len() - word.trim_end().len()) as f32;
                if x + bare > w && x > left {
                    y += line_h;
                    out.push(std::mem::replace(&mut line, WordLine { y, bullet: false, x: left, spans: Vec::new() }));
                    x = left;
                }
                // each word at its own place: a PDF does not draw letters closer together, as the measure does ("To")
                line.spans.push((word.to_string(), run.bold, x));
                x += full;
            }
        }
        out.push(line);
        y += line_h + PARA_GAP;
    }
    (out, (y - PARA_GAP).max(0.0))
}

struct Pen<'a> {
    out: ChartLayout,
    m: &'a dyn Measure,
}

#[derive(Clone, Copy, PartialEq)]
enum Align {
    Left,
    Centre,
    Right,
}

impl Pen<'_> {
    fn w(&self, t: &str, pt: f32, bold: bool) -> f32 {
        self.m.size(t, pt, bold).x
    }

    fn fill(&mut self, rect: Rect, colour: u32, round: f32) {
        self.out.prims.push(Prim::Rect { rect, fill: rgb(colour), round: [round; 4] });
    }

    fn line(&mut self, a: Pos2, b: Pos2, colour: u32) {
        self.out.prims.push(Prim::Line { a, b, w: 1.0, col: rgb(colour) });
    }

    /// One line of text in the middle of a line box `h` high whose top is `y`; `x` is its left, middle or right.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, t: &str, pt: f32, bold: bool, colour: u32, x: f32, y: f32, h: f32, align: Align) {
        if t.trim().is_empty() {
            return;
        }
        let size = self.m.size(t, pt, bold);
        let left = match align {
            Align::Left => x,
            Align::Centre => x - size.x / 2.0,
            Align::Right => x - size.x,
        };
        let rect = Rect::from_min_size(pos2(left, y + (h - size.y) / 2.0), size);
        self.out.texts.push(LText { text: t.to_string(), rect, pt, face: if bold { Face::Semibold } else { Face::Regular }, colour: rgb(colour), role: Role::Title, angle: 0.0 });
    }

    fn lines(&self, t: &str, pt: f32, bold: bool, w: f32) -> Vec<String> {
        crate::charts::axis::wrap_text(t, w, &|s| self.w(s, pt, bold))
    }

    fn picture(&mut self, pic: &crate::dashboard::ImageSpec, room: Rect, right: bool) {
        let r = picture_rect(pic, room, right);
        self.out.prims.push(Prim::Image { rect: r, pic: Box::new(pic.clone()) });
    }

    /// Puts a layout of its own on the slide.
    fn add(&mut self, l: ChartLayout) {
        self.out.prims.extend(l.prims);
        self.out.texts.extend(l.texts);
    }
}

/// A picture as large as `room` lets it be: at its right and top edge (a logo), or its left and top edge.
pub fn picture_rect(pic: &crate::dashboard::ImageSpec, room: Rect, right: bool) -> Rect {
    let (w, h) = (pic.w.max(1) as f32, pic.h.max(1) as f32);
    let k = (room.width() / w).min(room.height() / h);
    let size = vec2(w * k, h * k);
    if right {
        Rect::from_min_size(pos2(room.right() - size.x, room.top()), size)
    } else {
        Rect::from_min_size(room.min, size)
    }
}

/// Where the logo goes on a slide.
pub fn logo_room(plain: bool, w: f32) -> Rect {
    if plain {
        Rect::from_min_size(pos2(spec::COVER_EDGE, LOGO_COVER_TOP), LOGO_COVER)
    } else {
        Rect::from_min_size(pos2(w - spec::EDGE - LOGO.x, LOGO_TOP), LOGO)
    }
}

/// `l` drawn `k` times as large and moved by `by`.
pub fn scaled(mut l: ChartLayout, k: f32, by: Vec2) -> ChartLayout {
    let at = |p: Pos2| pos2(p.x * k + by.x, p.y * k + by.y);
    let of = |r: Rect| Rect::from_min_max(at(r.min), at(r.max));
    l.rect = of(l.rect);
    for p in &mut l.prims {
        match p {
            Prim::Rect { rect, round, .. } => {
                *rect = of(*rect);
                round.iter_mut().for_each(|r| *r *= k);
            }
            Prim::Line { a, b, w, .. } => {
                (*a, *b) = (at(*a), at(*b));
                *w *= k;
            }
            Prim::Tris { tris, .. } => tris.iter_mut().flatten().for_each(|v| *v = at(*v)),
            Prim::Flat { tris, outline, .. } => tris.iter_mut().flatten().chain(outline.iter_mut().flatten()).for_each(|v| *v = at(*v)),
            Prim::Circle { c, r, ring, .. } => {
                *c = at(*c);
                *r *= k;
                if let Some((w, _)) = ring {
                    *w *= k;
                }
            }
            Prim::Outline { c, r, w, .. } => {
                *c = at(*c);
                *r *= k;
                *w *= k;
            }
            Prim::Image { rect, .. } => *rect = of(*rect),
        }
    }
    for t in &mut l.texts {
        t.rect = of(t.rect);
        t.pt *= k;
    }
    l
}

/// The least room a design's figure needs, unscaled.
const FIGURE_ROOM: Vec2 = vec2(220.0, 64.0);

/// An extended chart in `rect`, its text large enough for a slide.
pub(crate) fn extended_in(e: &crate::charts::extended::ExtendedData, rect: Rect) -> Result<ChartLayout, String> {
    // a design's figure is one number: as large as its room lets it be
    let figure = matches!(&e.own, Some(crate::charts::extended::Drawing::G(d)) if d.figure);
    let zoom = if figure { (rect.width() / FIGURE_ROOM.x).min(rect.height() / FIGURE_ROOM.y).max(CHART_ZOOM) } else { CHART_ZOOM };
    let small = Rect::from_min_size(Pos2::ZERO, rect.size() / zoom);
    Ok(scaled(crate::charts::extended::extended_layout(e, "", small, false)?, zoom, rect.min.to_vec2()))
}

/// A chart in `rect` with the deck's colours (call inside `with_deck_palette`); `Err` says why there is none.
pub fn chart_layout(d: &SlideData, rect: Rect, m: &dyn Measure) -> Result<ChartLayout, String> {
    let small = Rect::from_min_size(Pos2::ZERO, rect.size() / CHART_ZOOM);
    let l = match d {
        SlideData::Chart { data, scale } => {
            let opts = LayoutOpts { dark: false, divisor: scale.0, decimals: scale.1, unit: scale.2.clone(), bare: true, colours: None };
            layout_chart(data, small, &opts, m)
        }
        SlideData::Extended(e) => return extended_in(e, rect),
        _ => return Err(String::new()),
    };
    Ok(scaled(l, CHART_ZOOM, rect.min.to_vec2()))
}

/// Slide `s` (part `part` of it), in points from its top left corner.
pub fn slide(ctx: &Ctx, s: &Slide, part: usize, m: &dyn Measure) -> ChartLayout {
    crate::charts::tokens::with_deck_palette(ctx.deck.look.palette(), || draw(ctx, s, part, m))
}

fn draw(ctx: &Ctx, s: &Slide, part: usize, m: &dyn Measure) -> ChartLayout {
    let (w, h) = ctx.deck.size.points();
    let page = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
    let mut pen = Pen { out: ChartLayout::blank(page, Color32::WHITE), m };
    let plain = s.layout.is_plain();
    let filled = plain && ctx.deck.cover == Cover::Colour;
    let main = ctx.deck.look.main();
    pen.fill(page, if filled { main } else { 0xFFFFFF }, 0.0);
    if let Some(word) = ctx.deck.watermark.word() {
        watermark(&mut pen, word, page, if filled { mix(0xFFFFFF, main, 0.1) } else { spec::WATERMARK });
    }
    if let (true, Some(logo)) = (ctx.deck.show_logo, &ctx.deck.logo) {
        pen.picture(logo, logo_room(plain, w), !plain);
    }
    let title = ctx.title(s);
    if plain {
        let (bottom, top) = cover_places(s.layout);
        let room = w * (1.0 - spec::COVER_RIGHT) - spec::COVER_EDGE;
        let ink = if filled { 0xFFFFFF } else { main };
        let lines = pen.lines(&title, spec::COVER_PT, true, room);
        let lh = spec::COVER_PT * spec::TITLE_LEADING;
        for (i, l) in lines.iter().enumerate() {
            pen.text(l, spec::COVER_PT, true, ink, spec::COVER_EDGE, bottom - lh * (lines.len() - i) as f32, lh, Align::Left);
        }
        let lh = spec::COVER_SUB_PT * spec::COVER_SUB_LEADING;
        for (i, l) in pen.lines(&s.sub, spec::COVER_SUB_PT, false, room).iter().enumerate() {
            pen.text(l, spec::COVER_SUB_PT, false, if filled { 0xFFFFFF } else { spec::INK_HEAD }, spec::COVER_EDGE, top + lh * i as f32, lh, Align::Left);
        }
        return pen.out;
    }
    let room = w - spec::EDGE - spec::TITLE_RIGHT;
    let lh = spec::TITLE_PT * spec::TITLE_LEADING;
    for (i, l) in pen.lines(&title, spec::TITLE_PT, true, room).iter().enumerate() {
        pen.text(l, spec::TITLE_PT, true, spec::INK, spec::EDGE, spec::TITLE_TOP + lh * i as f32, lh, Align::Left);
    }
    let sub = fit_text(s.sub.trim(), room, &|t| pen.w(t, spec::SUB_PT, false));
    pen.text(&sub, spec::SUB_PT, false, spec::INK_SUB, spec::EDGE, spec::SUB_TOP, spec::SUB_PT * spec::LEADING, Align::Left);
    for (SlotRect { rect, .. }, it) in s.rects(ctx.deck.size).iter().zip(&s.items) {
        if let Some(it) = it {
            item(&mut pen, ctx, s, it, *rect, part);
        }
    }
    // the footer
    let y = h - 16.0 - 18.0;
    pen.line(pos2(spec::EDGE, y), pos2(w - spec::EDGE, y), spec::LINE);
    let fh = spec::NOTE_PT * spec::LEADING;
    let words = fit_text(&ctx.footer(s), w - 2.0 * spec::EDGE - 40.0, &|t| pen.w(t, spec::NOTE_PT, false));
    pen.text(&words, spec::NOTE_PT, false, spec::INK_FOOT, spec::EDGE, y + 5.0, fh, Align::Left);
    if ctx.deck.number {
        let at = ctx.deck.slides.iter().position(|x| x.id == s.id).unwrap_or(0);
        pen.text(&(ctx.number_of(at) + part).to_string(), spec::NOTE_PT, false, spec::INK_FOOT, w - spec::EDGE, y + 5.0, fh, Align::Right);
    }
    pen.out
}

/// The bottom of the title and the top of the words of a slide with words only.
pub fn cover_places(l: LayoutKind) -> (f32, f32) {
    if l == LayoutKind::Closing { spec::CLOSING_TITLE } else { spec::COVER_TITLE }
}

/// `k` of colour `a` over colour `b`.
pub fn mix(a: u32, b: u32, k: f32) -> u32 {
    let ch = |s: u32| (((a >> s) & 255) as f32 * k + ((b >> s) & 255) as f32 * (1.0 - k)).round() as u32;
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

pub const WATERMARK_PT: f32 = 92.0;
pub const WATERMARK_DEG: f32 = -24.0;

fn watermark(pen: &mut Pen, word: &str, page: Rect, colour: u32) {
    // CONFIDENTIAL is wider than a 4:3 slide at the full size
    let a = -WATERMARK_DEG.to_radians();
    let mut pt = WATERMARK_PT;
    let full = pen.m.size(word, pt, true);
    pt *= ((page.width() - 40.0) / (full.x * a.cos() + full.y * a.sin())).min(1.0);
    let size = pen.m.size(word, pt, true);
    let turned = vec2(size.x * a.cos() + size.y * a.sin(), size.x * a.sin() + size.y * a.cos());
    pen.out.texts.push(LText { text: word.to_string(), rect: Rect::from_center_size(page.center(), turned), pt, face: Face::Semibold, colour: rgb(colour), role: Role::Title, angle: -a });
}

fn item(pen: &mut Pen, ctx: &Ctx, s: &Slide, it: &SlideItem, rect: Rect, part: usize) {
    let mut body = rect;
    if it.head {
        let name = fit_text(&(ctx.name_of)(it), rect.width(), &|t| pen.w(t, spec::HEAD_PT, true));
        pen.text(&name, spec::HEAD_PT, true, spec::INK_ITEM, rect.left(), rect.top(), spec::HEAD_PT * spec::LEADING, Align::Left);
        body.min.y += spec::HEAD_H;
    }
    if let What::Words { size, .. } = &it.what {
        let text = live_text(it, ctx.numbers);
        let pt = size.points();
        let (lines, _) = word_lines(&text, pt, rect.width(), &|t, pt, b| t.chars().map(|c| pen.w(c.encode_utf8(&mut [0; 4]), pt * FINE, b)).sum::<f32>() / FINE);
        let lh = pt * spec::LEADING;
        for l in lines {
            // what does not fit is not drawn over the footer; "Check slides" says so
            if l.y + lh > rect.height() + 2.0 {
                break;
            }
            if l.bullet {
                pen.out.prims.push(Prim::Circle { c: pos2(rect.left() + 4.5, rect.top() + l.y + pt * 0.55 + 2.5), r: 2.5, fill: rgb(ctx.deck.look.main()), ring: None });
            }
            for (t, bold, x) in l.spans {
                pen.text(&t, pt, bold, spec::INK_ITEM, rect.left() + x, rect.top() + l.y, lh, Align::Left);
            }
        }
        return;
    }
    let message = match ctx.numbers.get(&it.id) {
        None if ctx.deck.frozen.is_some() => content::words::NEW_IN_FROZEN.to_string(),
        None => content::words::WORKING.to_string(),
        Some(SlideData::Problem(m)) => m.clone(),
        Some(SlideData::Kpi(k)) => return kpi(pen, k, s, it, ctx, rect),
        Some(SlideData::Image(i)) => {
            let r = picture_rect(i, body, false);
            return pen.picture(i, r.translate(vec2((body.width() - r.width()) / 2.0, (body.height() - r.height()) / 2.0)), false);
        }
        Some(SlideData::Table(_)) => match content::plan_of(it, ctx.numbers, rect.size(), part) {
            Some(p) => return table(pen, &p, body.min),
            None => String::new(),
        },
        Some(d) => match chart_layout(d, body, pen.m) {
            Ok(l) => return pen.add(l),
            Err(m) => m,
        },
    };
    for (i, l) in pen.lines(&message, 13.0, false, body.width()).iter().enumerate() {
        pen.text(l, 13.0, false, spec::INK_SUB, body.left(), body.top() + i as f32 * 13.0 * spec::LEADING, 13.0 * spec::LEADING, Align::Left);
    }
}

pub fn dot_colour(c: crate::kpi::ThresholdColour) -> u32 {
    match c {
        crate::kpi::ThresholdColour::Green => spec::GREEN,
        crate::kpi::ThresholdColour::Amber => spec::AMBER,
        crate::kpi::ThresholdColour::Red => spec::RED,
    }
}

/// The sizes of a card's three lines (name, number, line under it), the gap between them, and whether they are centred.
pub fn kpi_sizes(h: f32) -> ([f32; 3], f32, bool) {
    if h > spec::KPI_BIG { ([18.0, 60.0, 15.0], 8.0, true) } else { ([11.0, 23.0, 10.5], 2.0, false) }
}

/// The name of a card, and the line under its number: the slide's filter says itself there.
pub fn kpi_lines(k: &KpiText, s: &Slide, it: &SlideItem, ctx: &Ctx) -> (String, String) {
    let line = match &s.filter {
        Some(f) if !k.blank => f.words(),
        _ => k.line.clone(),
    };
    ((ctx.name_of)(it), line)
}

fn kpi(pen: &mut Pen, k: &KpiText, s: &Slide, it: &SlideItem, ctx: &Ctx, rect: Rect) {
    pen.fill(rect, spec::LINE, 7.0);
    pen.fill(rect.shrink(1.0), spec::FILL_CARD, 6.0);
    let ([a, mut b, c], gap, centred) = kpi_sizes(rect.height());
    let room = rect.width() - 28.0;
    while b > 12.0 && pen.w(&k.value, b, true) > room {
        b -= 1.0;
    }
    let (name, line) = kpi_lines(k, s, it, ctx);
    let hs = [a * spec::LEADING, b * spec::TITLE_LEADING, c * spec::LEADING];
    let mut y = rect.center().y - (hs.iter().sum::<f32>() + 2.0 * gap) / 2.0;
    let (x, align) = if centred { (rect.center().x, Align::Centre) } else { (rect.left() + 14.0, Align::Left) };
    let name = fit_text(&name, room, &|t| pen.w(t, a, true));
    pen.text(&name, a, true, spec::INK_SUB, x, y, hs[0], align);
    y += hs[0] + gap;
    pen.text(&k.value, b, true, spec::INK, x, y, hs[1], align);
    y += hs[1] + gap;
    let dot = if k.dot.is_some() { 12.0 } else { 0.0 };
    let line = fit_text(&line, room - dot, &|t| pen.w(t, c, false));
    let left = if centred { x - (pen.w(&line, c, false) + dot) / 2.0 } else { x };
    if let Some(d) = k.dot {
        pen.out.prims.push(Prim::Circle { c: pos2(left + 3.5, y + hs[2] / 2.0), r: 3.5, fill: rgb(dot_colour(d)), ring: None });
    }
    pen.text(&line, c, false, spec::INK_FOOT, left + dot, y, hs[2], Align::Left);
}

fn table(pen: &mut Pen, p: &TablePlan, at: Pos2) {
    let w: f32 = p.widths.iter().sum();
    pen.fill(Rect::from_min_size(at, vec2(w, p.head_h)), spec::FILL_HEAD, 0.0);
    let pad = spec::CELL_PAD;
    let mut x = at.x;
    for (i, (h, cw)) in p.head.iter().zip(&p.widths).enumerate() {
        let lh = 14.0;
        let top = at.y + (p.head_h - lh * h.len() as f32) / 2.0;
        for (j, l) in h.iter().enumerate() {
            let left = i < p.labels;
            pen.text(l, p.pt, true, spec::INK_HEAD, if left { x + pad } else { x + cw - pad }, top + lh * j as f32, lh, if left { Align::Left } else { Align::Right });
        }
        x += cw;
    }
    let mut y = at.y + p.head_h;
    pen.line(pos2(at.x, y - 0.5), pos2(at.x + w, y - 0.5), spec::LINE_HEAD);
    let mut row = |pen: &mut Pen, l: &Line, total: bool| {
        let bold = l.bold || total;
        if total {
            pen.fill(Rect::from_min_size(pos2(at.x, y), vec2(w, spec::TABLE_ROW_H)), spec::FILL_CARD, 0.0);
        }
        let mut x = at.x;
        for (i, (c, cw)) in l.cells.iter().zip(&p.widths).enumerate() {
            let left = i < p.labels;
            let indent = if i == 0 { l.level as f32 * content::LEVEL_W } else { 0.0 };
            pen.text(c, p.pt, bold, spec::INK, if left { x + pad + indent } else { x + cw - pad }, y, spec::TABLE_ROW_H, if left { Align::Left } else { Align::Right });
            x += cw;
        }
        y += spec::TABLE_ROW_H;
        if !total {
            pen.line(pos2(at.x, y - 0.5), pos2(at.x + w, y - 0.5), spec::LINE);
        }
    };
    p.lines.iter().for_each(|l| row(pen, l, false));
    if let Some(t) = &p.total {
        row(pen, t, true);
    }
    pen.text(&p.note, spec::NOTE_PT, false, spec::INK_FOOT, at.x, y + 4.0, spec::NOTE_PT * spec::LEADING, Align::Left);
}

#[cfg(test)]
mod tests {
    use super::super::content::tests::depositors;
    use super::super::{LayoutKind, LongTable, SlideBook, WordSize};
    use super::*;
    use crate::charts::layout::ApproxMeasure;
    use crate::dashboard::DashItemKind;

    fn wide(t: &str, pt: f32, b: bool) -> f32 {
        content::wide(t, pt, b)
    }

    #[test]
    fn words_break_at_the_width_with_their_bullets_and_bold() {
        let (l, h) = word_lines("- Total is **1,234.50 Cr** over many accounts of the bank\nEnd", 15.0, 160.0, &wide);
        assert!(l[0].bullet && !l[1].bullet && l[1].x == BULLET_INDENT);
        assert!(l.iter().any(|x| x.spans.iter().any(|s| s.1 && s.0.contains("1,234.50"))));
        assert_eq!(l.last().unwrap().spans[0].0, "End");
        assert!((h - (l.len() as f32 * 20.25 + PARA_GAP)).abs() < 0.01);
        // nothing is lost
        let all: String = l.iter().flat_map(|x| x.spans.iter().map(|s| s.0.clone())).collect();
        assert_eq!(all.replace(' ', ""), "Totalis1,234.50CrovermanyaccountsofthebankEnd");
    }

    #[test]
    fn a_long_table_makes_more_slides_and_the_numbers_after_it_follow() {
        let mut b = SlideBook::default();
        b.add_deck("D");
        let first = b.new_slide(LayoutKind::Title, "Start");
        let second = b.new_slide(LayoutKind::One, "Table");
        let third = b.new_slide(LayoutKind::Closing, "End");
        b.insert(None, vec![first, second, third]);
        b.add_item(1, None, What::Item(DashItemKind::Pivot("p".into())), "P");
        let id = {
            let it = b.deck_mut().unwrap().slides[1].item_mut(0).unwrap();
            it.long = LongTable::Next;
            it.id.clone()
        };
        let numbers: Numbers = [(id, SlideData::Table(Box::new(depositors(30))))].into();
        let d = b.deck().unwrap();
        let name = |_: &SlideItem| "Depositors".to_string();
        let ctx = Ctx { deck: d, numbers: &numbers, as_of: "31 Oct 2026", name_of: &name };
        assert_eq!(ctx.out(), vec![(0, 0), (1, 0), (1, 1), (1, 2), (2, 0)]);
        assert_eq!((ctx.number_of(1), ctx.number_of(2)), (2, 5));
        let texts = |p: usize| slide(&ctx, &d.slides[1], p, &ApproxMeasure).texts.into_iter().map(|t| t.text).collect::<Vec<_>>();
        let last = texts(2);
        assert!(last.contains(&"Name 30".to_string()) && last.contains(&"Grand total".into()) && last.contains(&"4".into()) && last.contains(&"As of 31 Oct 2026".into()), "{last:?}");
        // every mark stays on the slide
        let l = slide(&ctx, &d.slides[1], 0, &ApproxMeasure);
        assert!(l.texts.iter().all(|t| l.rect.expand(1.0).contains_rect(t.rect)));
    }

    #[test]
    fn live_numbers_are_put_into_the_words() {
        let mut b = SlideBook::default();
        b.add_deck("D");
        let it = b.new_item(What::Words { text: "Total {{T}}, rate {{R}}, {{Gone}}".into(), size: WordSize::Medium });
        let k = |v: &str| SlideData::Kpi(KpiText { value: v.into(), ..Default::default() });
        let n: Numbers = [(it.live_key(0), k("10.00 Cr")), (it.live_key(2), SlideData::Problem("no".into()))].into();
        assert_eq!(live_text(&it, &n), "Total 10.00 Cr, rate \u{2026}, [Gone: not found]");
    }
}
