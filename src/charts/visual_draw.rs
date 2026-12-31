//! v6 Q3: the Visuals page's charts as the v6 prototype draws them (`renderChartSvg` and `placeChartLabels` in Pivotry-v6.html).
//! A chart with a Style Preset (`ChartSpec::style`) of one of the eight types, one value (or a combo) and no Series is laid out
//! here instead of in `layout.rs`: in the prototype's view box, scaled to the rectangle as the browser scales the SVG. The result is
//! the same `ChartLayout` (primitives, texts, marks for hover and clicks, the value axes), so the screen, the dashboard, the report
//! and the PDF draw it unchanged. Every number comes from the chart's `ChartData`; this file only places it.
//!
//! - Column, Line, Waterfall and Combo share one plot: dashed grid lines, wide bars in a colour each, values on the bars.
//!   A combo is one chart: bars on the left axis, the line (bold, with ring markers) on the right axis.
//! - Donut: one large legend with each name and its share, "Total" over the total with its unit. A slice that cannot be drawn
//!   (no value, or below zero) is named in a note under the chart, never left out silently.
//! - Bar and Bullet: horizontal bars; a bullet has a band behind each bar and the target tick at the average of the bars.
//! - Treemap: tiles split in turn across and down, as the prototype does.
//!
//! Labels never overlap: each has spots in order of preference, a label with no free spot is left out and counted in a note
//! ("2 labels hidden to avoid overlap"), and a reference line's label is never dropped.

use super::axis::{fit_text, ValueKind};
use super::data::{waterfall_from_data, ChartData, StepKind};
use super::looks::{self, RoundShape};
use super::layout::{chart_title, scaled, subtitle_text, value_kind, ChartLayout, Face, LText, LayoutOpts, Mark, MarkKind, Measure, PanelLayout, Prim, Role, SliceShape};
use super::spec::{ChartKind, StylePreset};
use super::tokens::{self as t, proto as p};
use super::visual::{self as vis, VisualType};
use egui::{pos2, vec2, Color32, Pos2, Rect};

/// The key under which the combo line's own colour is kept in the chart's colour map (the prototype's `seriesColors.__line`).
pub const LINE_KEY: &str = "__line";

fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// True when the chart is drawn here: it has a Style Preset, is one of the eight types, has one value (or is a combo, or a bullet
/// with its target), no Series,
/// no small multiples, no forecast and is not a Python picture.
pub fn applies(data: &ChartData) -> bool {
    let s = &data.spec;
    s.style.is_some()
        && data.picture.is_none()
        && data.facets.is_empty()
        && s.forecast.is_none()
        && s.series.is_none()
        && data.series.iter().all(|x| x.is_empty())
        && vis::type_of(s).is_some()
        && (data.measure_count() == 1 || vis::is_combo(s) || (vis::is_bullet(s) && data.measure_count() == 2))
}

/// The eight colours in order: the palette the chart was given, else the deck's while a slide is drawn, else the prototype's teal.
fn palette(data: &ChartData, dark: bool) -> [u32; 8] {
    data.spec.palette.colours(dark).or_else(t::deck_palette).unwrap_or(p::TEAL)
}

/// The ink of a value inside a bar, a tile or a slice: the prototype's (`own`), or what reads best on a colour of a picked palette.
fn on_fill(data: &ChartData, fill: Color32, own: Color32) -> Color32 {
    if data.spec.palette.is_app() { own } else { looks::text_on(fill) }
}

/// The colour of category `i` named `name`: the owner's pick, else the prototype's teal palette in order; a Highlight Focus dims
/// every other one. Editorial Minimal draws every bar in the first colour.
pub fn item_colour(data: &ChartData, name: &str, i: usize, dark: bool, cm: &super::colours::ColourMap) -> Color32 {
    let base = match cm.picked(name) {
        Some(c) => rgb(c.hex(dark)),
        None if data.spec.style == Some(StylePreset::EditorialMinimal) => rgb(palette(data, dark)[0]),
        None => rgb(palette(data, dark)[i % p::TEAL.len()]),
    };
    match data.spec.highlight.as_deref().filter(|h| !h.is_empty()) {
        Some(h) if h != name => rgb(if dark { p::DIM_DARK } else { p::DIM_LIGHT }),
        _ => base,
    }
}

/// The combo line's colour (the owner's pick, else the prototype's near-black, near-white in dark).
pub fn line_colour(dark: bool, cm: &super::colours::ColourMap) -> Color32 {
    cm.picked(LINE_KEY).map(|c| rgb(c.hex(dark))).unwrap_or_else(|| rgb(if dark { p::LINE_DARK } else { p::LINE_LIGHT }))
}

/// The same colours for the files (PowerPoint, Excel, the web page), light, as 0xRRGGBB: one for each category. `None` for a chart that
/// is not drawn here, which keeps its own colours.
pub fn export_colours(data: &ChartData) -> Option<Vec<u32>> {
    let one = vis::type_of(&data.spec) == Some(VisualType::Line);
    applies(data).then(|| data.categories.iter().enumerate().map(|(i, n)| if one { (data.categories.first().unwrap_or(n), 0) } else { (n, i) }).map(|(n, i)| hex_of(item_colour(data, n, i, false, &data.spec.colour_map))).collect())
}

/// The combo line's colour for the files; `None` when the chart is not a combo drawn here.
pub fn export_line(data: &ChartData, dark: bool) -> Option<u32> {
    (applies(data) && vis::is_combo(&data.spec)).then(|| hex_of(line_colour(dark, &data.spec.colour_map)))
}

fn hex_of(c: Color32) -> u32 {
    (u32::from(c.r()) << 16) | (u32::from(c.g()) << 8) | u32::from(c.b())
}

/// The rows of the Format tab's "Series / Bar Colors" list: (key in the colour map, the name shown, the colour now). A combo lists
/// its line first, then every bar (the prototype's order).
pub fn colour_rows(data: &ChartData, dark: bool, cm: &super::colours::ColourMap) -> Vec<(String, String, Color32)> {
    let mut out = Vec::new();
    if vis::is_combo(&data.spec) {
        let name = vis::value_of(&data.spec, 1).and_then(|m| m.column).unwrap_or_default();
        out.push((LINE_KEY.to_string(), format!("Right Y Line ({name})"), line_colour(dark, cm)));
    }
    if vis::type_of(&data.spec) == Some(VisualType::Line) {
        let c = data.categories.first().map(|n| item_colour(data, n, 0, dark, cm)).unwrap_or(rgb(palette(data, dark)[0]));
        out.push((data.categories.first().cloned().unwrap_or_default(), "Line".to_string(), c));
        return out;
    }
    let mut plain = data.clone();
    plain.spec.highlight = None;
    for (i, n) in data.categories.iter().enumerate() {
        out.push((n.clone(), n.clone(), item_colour(&plain, n, i, dark, cm)));
    }
    out
}

// --------------------------------------------------------------------------------------------- the pen

#[derive(Clone, Copy, PartialEq)]
enum Align {
    Start,
    Middle,
    End,
}

/// Draws in the view box: `o` is where (0, 0) of the view box lands, `s` the scale, `k` the text factor (Text size, preset).
struct Pen<'a> {
    m: &'a dyn Measure,
    o: Pos2,
    s: f32,
    k: f32,
    out: ChartLayout,
    text: Color32,
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.o.x + x * self.s, self.o.y + y * self.s)
    }
    fn r(&self, x1: f32, y1: f32, x2: f32, y2: f32) -> Rect {
        Rect::from_two_pos(self.p(x1, y1), self.p(x2, y2))
    }
    fn pt(&self, size: f32) -> f32 {
        size * self.s * self.k
    }
    /// The width of `text` in view-box units.
    fn w(&self, text: &str, size: f32, bold: bool) -> f32 {
        self.m.size(text, self.pt(size), bold).x / self.s
    }
    /// The text as SVG places it: `x` by `align`, `y` its baseline (view box).
    #[allow(clippy::too_many_arguments)]
    fn text_at(&self, text: &str, size: f32, bold: bool, x: f32, y: f32, align: Align, colour: Color32, role: Role) -> LText {
        let pt = self.pt(size);
        let sz = self.m.size(text, pt, bold);
        let base = self.p(x, y);
        let left = match align {
            Align::Start => base.x,
            Align::Middle => base.x - sz.x / 2.0,
            Align::End => base.x - sz.x,
        };
        // the middle of a line of text sits about 0.36 em over its baseline
        let top = base.y - 0.36 * pt - sz.y / 2.0;
        LText { text: text.to_string(), rect: Rect::from_min_size(pos2(left, top), sz), pt, face: if bold { Face::Semibold } else { Face::Regular }, colour, role, angle: 0.0 }
    }
    #[allow(clippy::too_many_arguments)]
    fn put(&mut self, text: &str, size: f32, bold: bool, x: f32, y: f32, align: Align, colour: Color32, role: Role) -> Rect {
        let l = self.text_at(text, size, bold, x, y, align, colour, role);
        let r = l.rect;
        self.out.texts.push(l);
        r
    }
    /// Text in the prototype's `font-weight="700"`.
    #[allow(clippy::too_many_arguments)]
    fn put_bold(&mut self, text: &str, size: f32, x: f32, y: f32, align: Align, colour: Color32, role: Role) -> Rect {
        let mut l = self.text_at(text, size, true, x, y, align, colour, role);
        l.face = Face::Bold;
        let r = l.rect;
        self.out.texts.push(l);
        r
    }
    fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, col: Color32) {
        let (a, b) = (self.p(a.0, a.1), self.p(b.0, b.1));
        self.out.prims.push(Prim::Line { a, b, w: (w * self.s).max(1.0), col });
    }
    /// A dashed line (`dash` on, `gap` off, view-box units).
    fn dashed(&mut self, a: (f32, f32), b: (f32, f32), w: f32, col: Color32, dash: f32, gap: f32) {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        if len <= 0.0 {
            return;
        }
        let mut s = 0.0;
        while s < len {
            let e = (s + dash).min(len);
            let f0 = s / len;
            let f1 = e / len;
            self.line((a.0 + (b.0 - a.0) * f0, a.1 + (b.1 - a.1) * f0), (a.0 + (b.0 - a.0) * f1, a.1 + (b.1 - a.1) * f1), w, col);
            s = e + gap;
        }
    }
    fn rect(&mut self, r: Rect, fill: Color32, radius: f32) {
        let rr = (radius * self.s).min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
        self.out.prims.push(Prim::Rect { rect: r, fill, round: [rr; 4] });
    }
    /// A bar: the prototype's corners (`radius`), or with `half_round` a half-round end away from the base line and square corners on it.
    fn bar(&mut self, r: Rect, fill: Color32, radius: f32, half_round: bool, lying: bool, positive: bool) {
        if !half_round {
            return self.rect(r, fill, radius);
        }
        let (thick, long) = if lying { (r.height(), r.width()) } else { (r.width(), r.height()) };
        let e = (thick / 2.0).min(long).max(0.0);
        // [nw, ne, sw, se]
        let round = match (lying, positive) {
            (false, true) => [e, e, 0.0, 0.0],
            (false, false) => [0.0, 0.0, e, e],
            (true, true) => [0.0, e, 0.0, e],
            (true, false) => [e, 0.0, e, 0.0],
        };
        self.out.prims.push(Prim::Rect { rect: r, fill, round });
    }
}

/// How the values of one axis are written: the unit's suffix on money, "%" on rates and shares, whole numbers for counts.
#[derive(Clone, Copy)]
struct Fmt {
    vk: ValueKind,
    suffix: &'static str,
}

impl Fmt {
    fn text(&self, v: f64, dec: usize) -> String {
        let body = |d: usize| crate::models::format_with_commas(v, d).replace('-', "\u{2212}");
        match self.vk {
            ValueKind::Percent => format!("{}%", body(dec)),
            ValueKind::Count => body(0),
            ValueKind::Amount => format!("{}{}", body(dec), self.suffix),
            ValueKind::Plain => body(dec),
        }
    }
}

/// Bar values keep two significant figures on the smallest bar ("0.12B", not "0.1B"), 1 to 3 decimals; rates 2; counts none.
fn label_decimals(vals: &[f64], f: Fmt, typed: Option<usize>) -> usize {
    if let Some(d) = typed {
        return d;
    }
    match f.vk {
        ValueKind::Count => 0,
        ValueKind::Percent => 2,
        _ => {
            let min = vals.iter().map(|v| v.abs()).filter(|v| *v > 0.0).fold(f64::INFINITY, f64::min);
            if min.is_finite() {
                (1.0 - min.log10().floor()).clamp(1.0, 3.0) as usize
            } else {
                1
            }
        }
    }
}

/// The texts of an axis's five ticks: enough decimals that each says the value its gridline is at. `least`: the fewest wanted.
fn tick_texts(ticks: &[f64], f: Fmt, least: usize) -> Vec<String> {
    let dec = crate::numfmt::true_tick_decimals(ticks).max(least);
    // a count's own text has no decimals; its axis may need them
    let f = if f.vk == ValueKind::Count { Fmt { vk: ValueKind::Plain, ..f } } else { f };
    ticks.iter().map(|v| f.text(*v, dec)).collect()
}

/// An axis of counts ends on a multiple of four, so its four gridline steps are whole numbers.
fn whole_steps(vk: ValueKind, (lo, hi): (f64, f64)) -> (f64, f64) {
    if vk == ValueKind::Count && lo >= 0.0 { (lo, (hi / 4.0).ceil() * 4.0) } else { (lo, hi) }
}

/// The value range of an axis: from below zero (when a value is) to 1.15 × the largest, zero always in it.
fn range(vals: &[f64], head: f64) -> (f64, f64) {
    let hi = vals.iter().copied().fold(0.0_f64, f64::max) * head;
    let lo = vals.iter().copied().fold(0.0_f64, f64::min) * head;
    if hi - lo <= 0.0 {
        (0.0, 1.0)
    } else {
        (lo, hi)
    }
}

// ------------------------------------------------------------------------------------------ labels

/// One spot a label may take: `x`, baseline `y`, its anchor, and its own colour (white inside a bar).
#[derive(Clone, Copy)]
struct Spot {
    x: f32,
    y: f32,
    a: Align,
    fill: Option<Color32>,
}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum LabelKind {
    Bar,
    Line,
    Ref,
}

struct Label {
    kind: LabelKind,
    must: bool,
    text: String,
    size: f32,
    fill: Color32,
    spots: Vec<Spot>,
}

/// `placeChartLabels`: bar labels first, then line labels, then reference lines; a spot is taken only inside `bounds` and clear of
/// every placed label, the line and its markers, and the callout (line and reference labels also keep off the bars, unless that is
/// the only room for a line value). Returns how many labels found no spot.
fn place_labels(pen: &mut Pen, mut labels: Vec<Label>, bounds: Rect, mut blocked: Vec<Rect>, bars: &[Rect], surface: Color32) -> usize {
    labels.sort_by(|a, b| a.kind.partial_cmp(&b.kind).unwrap_or(std::cmp::Ordering::Equal));
    let mut hidden = 0;
    for l in labels {
        let boxes: Vec<(Spot, LText)> = l.spots.iter().map(|sp| (*sp, pen.text_at(&l.text, l.size, true, sp.x, sp.y, sp.a, sp.fill.unwrap_or(l.fill), Role::Label))).collect();
        let inside = |r: &Rect| bounds.contains_rect(*r);
        let clear = |r: &Rect, with_bars: bool| !blocked.iter().any(|o| o.intersects(*r)) && !(with_bars && bars.iter().any(|o| o.intersects(*r)));
        // a white value inside a bar must fit the bar's width (a narrow card's bars), else it takes the spot above
        let fits = |sp: &Spot, r: &Rect| l.kind != LabelKind::Bar || sp.fill.is_none() || bars.iter().any(|b| b.min.x <= r.min.x && r.max.x <= b.max.x);
        let mut pick = boxes.iter().find(|(sp, lt)| inside(&lt.rect) && fits(sp, &lt.rect) && clear(&lt.rect, l.kind != LabelKind::Bar));
        let mut on_bar = false;
        if pick.is_none() && l.kind == LabelKind::Line {
            pick = boxes.iter().find(|(_, lt)| inside(&lt.rect) && clear(&lt.rect, false));
            on_bar = pick.is_some();
        }
        if pick.is_none() && l.must {
            pick = boxes.first();
        }
        let Some((_, lt)) = pick else {
            hidden += 1;
            continue;
        };
        if on_bar {
            // the prototype's halo: the surface colour behind a value that sits on a bar
            let mut bg = surface;
            bg = Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), 230);
            pen.out.prims.push(Prim::Rect { rect: lt.rect.expand(1.5), fill: bg, round: [3.0; 4] });
        }
        blocked.push(lt.rect);
        pen.out.texts.push(lt.clone());
    }
    hidden
}

// ------------------------------------------------------------------------------------------ the entry

/// Lays the chart out in `rect` (see the module notes). Call only when `applies(data)`.
pub fn layout(data: &ChartData, rect: Rect, opts: &LayoutOpts, m: &dyn Measure) -> ChartLayout {
    let dark = opts.dark;
    let ink = t::ink(dark);
    let mut out = ChartLayout::blank(rect, rgb(ink.surface));
    out.dark = dark;
    out.colour_map = opts.colours.clone().unwrap_or_else(|| data.spec.colour_map.clone());
    let pad = if opts.bare { 0.0 } else { (rect.width() * t::PADDING_SHARE).max(t::MIN_SPACE_PX) };
    let inner = rect.shrink(pad);
    let mut top = inner.top();
    let ink_c = rgb(ink.ink);
    let ink2 = rgb(ink.ink2);
    let muted = rgb(ink.muted);
    let width = |pt: f32, bold: bool| move |s: &str| m.size(s, pt, bold).x;
    let put_line = |out: &mut ChartLayout, text: &str, pt: f32, bold: bool, col: Color32, role: Role, y: f32| -> Rect {
        let shown = fit_text(text, inner.width(), &width(pt, bold));
        let sz = m.size(&shown, pt, bold);
        let r = Rect::from_min_size(pos2(inner.left(), y), sz);
        out.texts.push(LText { text: shown, rect: r, pt, face: if bold { Face::Semibold } else { Face::Regular }, colour: col, role, angle: 0.0 });
        r
    };
    if !opts.bare {
        let title = chart_title(data);
        if !title.is_empty() {
            let r = put_line(&mut out, &title, t::TITLE_PT, true, ink_c, Role::Title, top);
            out.title = Some(r);
            top = r.bottom() + 4.0;
        }
        let sub = subtitle_text(data, opts);
        if !sub.is_empty() {
            let r = put_line(&mut out, &sub, t::SUBTITLE_PT, false, ink2, Role::Subtitle, top);
            out.subtitle = Some(r);
            top = r.bottom() + 8.0;
        }
    }
    // the footnote: the typed one and the calculation's notes (a bare chart, the Visuals card, keeps them in its own subtitle)
    let mut foot: Vec<String> = Vec::new();
    if !opts.bare {
        if !data.spec.footnote.trim().is_empty() {
            foot.push(data.spec.footnote.trim().to_string());
        }
        foot.extend(data.notes.iter().cloned());
    }
    let mut bottom = inner.bottom();
    if !foot.is_empty() {
        let fw = width(t::FOOTNOTE_PT, false);
        let mut lines = super::axis::wrap_text(&foot.join(" \u{b7} "), inner.width(), &fw);
        lines.truncate(3);
        let lh = m.size("Ag", t::FOOTNOTE_PT, false).y;
        bottom -= lh * lines.len() as f32;
        let mut fr: Option<Rect> = None;
        for (i, l) in lines.iter().enumerate() {
            let r = Rect::from_min_size(pos2(inner.left(), bottom + lh * i as f32), m.size(l, t::FOOTNOTE_PT, false));
            out.texts.push(LText { text: l.clone(), rect: r, pt: t::FOOTNOTE_PT, face: Face::Regular, colour: muted, role: Role::Footnote, angle: 0.0 });
            fr = Some(fr.map_or(r, |q| q.union(r)));
        }
        out.footnote = fr;
        bottom -= 8.0;
    }
    let body = Rect::from_min_max(pos2(inner.left(), top), pos2(inner.right(), bottom));
    let message = if let Some(r) = data.empty_reason() {
        Some(format!("No data to chart: {}.", r))
    } else if let Some(m) = data.non_finite() {
        Some(format!("Chart: {}. Fix those rows or filter them out, then chart again.", m))
    } else if body.width() < 60.0 || body.height() < 50.0 {
        Some("The chart is too small to draw. Make the window or the panel larger.".to_string())
    } else {
        None
    };
    if let Some(msg) = message {
        let w = width(t::SUBTITLE_PT, false);
        let lines = super::axis::wrap_text(&msg, body.width().clamp(40.0, 520.0), &w);
        let lh = m.size("Ag", t::SUBTITLE_PT, false).y;
        let y0 = body.center().y - lh * lines.len() as f32 / 2.0;
        for (i, l) in lines.iter().enumerate() {
            let sz = m.size(l, t::SUBTITLE_PT, false);
            out.texts.push(LText { text: l.clone(), rect: Rect::from_min_size(pos2(body.center().x - sz.x / 2.0, y0 + lh * i as f32), sz), pt: t::SUBTITLE_PT, face: Face::Regular, colour: ink2, role: Role::Message, angle: 0.0 });
        }
        out.message = Some(msg);
        return out;
    }
    // the view box: the prototype's height, as wide as the space; in a narrow, tall space it stays at 55% of the prototype's width
    // and grows taller instead, so that the chart always fills its card (v6 U3)
    // on a slide the text keeps its size however small the space is, so the view box is the space itself
    let vw = if t::deck_palette().is_some() { body.width() } else { (p::VIEW_H * body.width() / body.height()).max(p::VIEW_W * p::VIEW_MIN) };
    let vh = vw * body.height() / body.width();
    let s = body.width() / vw;
    let o = body.min;
    let preset = data.spec.style.unwrap_or_default();
    let k = data.spec.text_size.factor() * if preset == StylePreset::DenseAnalytical { p::DENSE_TEXT } else { 1.0 };
    let text = rgb(if dark { p::TEXT_DARK } else { p::TEXT_LIGHT });
    let mut pen = Pen { m, o, s, k, out, text };
    let notes = match vis::type_of(&data.spec) {
        Some(VisualType::Donut) => donut(&mut pen, data, opts, vw, vh),
        Some(VisualType::Treemap) => treemap(&mut pen, data, opts, vw, vh),
        Some(VisualType::Bar) | Some(VisualType::Bullet) => hbars(&mut pen, data, opts, vw, vh),
        _ => columns(&mut pen, data, opts, vw, vh),
    };
    if !notes.is_empty() {
        let line = notes.join(" \u{b7} ");
        let shown = fit_text(&line, vw * s, &width(pen.pt(p::HIDDEN_PT), false));
        let col = Color32::from_rgba_unmultiplied(text.r(), text.g(), text.b(), 191);
        let lt = pen.text_at(&shown, p::HIDDEN_PT, false, vw - 2.0, vh - 6.0, Align::End, col, Role::Footnote);
        pen.out.texts.push(lt);
    }
    for mk in pen.out.marks.iter_mut() {
        mk.tip = t::tidy(&mk.tip);
    }
    pen.out
}

/// The categories with their first value, in chart order (`None`: no value).
fn items(data: &ChartData, measure: usize) -> Vec<(String, Option<f64>)> {
    let vals = data.measure(measure).and_then(|m| m.values.into_iter().next()).unwrap_or_default();
    data.categories.iter().enumerate().map(|(i, c)| (c.clone(), vals.get(i).copied().flatten())).collect()
}

fn fmt_of(data: &ChartData, measure: usize, opts: &LayoutOpts) -> (Fmt, ValueKind) {
    let vk = value_kind(&data.spec, measure);
    (Fmt { vk, suffix: crate::numfmt::chart_suffix(opts.divisor) }, vk)
}

fn tip(cat: &str, name: &str, v: Option<f64>, f: Fmt, dec: usize) -> String {
    match v {
        Some(v) => format!("{cat}\n{name}: {}", f.text(v, dec.max(2))),
        None => format!("{cat}\n{name}: no value"),
    }
}

fn hidden_note(n: usize) -> Option<String> {
    super::labels::dropped_note(n)
}

// ------------------------------------------------------------------------------------- column, line, waterfall, combo

fn columns(pen: &mut Pen, data: &ChartData, opts: &LayoutOpts, vw: f32, vh: f32) -> Vec<String> {
    let spec = &data.spec;
    let dark = opts.dark;
    let kind = vis::type_of(spec).unwrap_or(VisualType::Column);
    let combo = kind == VisualType::Combo;
    let is_line = kind == VisualType::Line;
    let is_wf = kind == VisualType::Waterfall;
    let preset = spec.style.unwrap_or_default();
    let cm = pen.out.colour_map.clone();
    let surface = rgb(if dark { p::SURFACE_DARK } else { p::SURFACE_LIGHT });
    let grid = rgb(if dark { p::GRID_DARK } else { p::GRID_LIGHT });
    let line_col = line_colour(dark, &cm);
    let (f1, vk1) = fmt_of(data, 0, opts);
    let name1 = data.measure_names.first().cloned().unwrap_or_default();
    let raw = items(data, 0);
    let mut notes: Vec<String> = Vec::new();
    let none: Vec<&str> = raw.iter().filter(|(_, v)| v.is_none()).map(|(c, _)| c.as_str()).collect();
    if !none.is_empty() {
        notes.push(format!("No value: {}", none.join(", ")));
    }
    let vals: Vec<(String, Option<f64>)> = raw.iter().map(|(c, v)| (c.clone(), v.map(|x| scaled(x, vk1, opts)))).collect();
    // the waterfall's steps come from the engine (a start, the changes, the end)
    let steps = if is_wf {
        match waterfall_from_data(data) {
            Ok(st) => Some(st),
            Err(e) => {
                pen.out.message = Some(e.to_string());
                let lt = pen.text_at(&e.to_string(), t::SUBTITLE_PT / pen.s, false, vw / 2.0, vh / 2.0, Align::Middle, pen.text, Role::Message);
                pen.out.texts.push(lt);
                return notes;
            }
        }
    } else {
        None
    };
    let n = vals.len();
    let count = n.max(1);
    // the left axis
    let span: Vec<f64> = match &steps {
        Some(st) => st.iter().flat_map(|s| [scaled(s.base, vk1, opts), scaled(s.top, vk1, opts)]).collect(),
        None => vals.iter().filter_map(|(_, v)| *v).collect(),
    };
    // a reference line past the bars is drawn at its own height, so the axis reaches it
    let span: Vec<f64> = if is_wf { span } else { span.into_iter().chain(spec.ref_lines.iter().filter(|r| r.panel == 0).map(|r| scaled(r.value, vk1, opts))).collect() };
    let deck = t::deck_palette().is_some();
    let (lo1, hi1) = whole_steps(vk1, range(&span, if combo && deck { p::COMBO_ROOM } else { p::HEADROOM }));
    // the right axis (combo): a rate runs to at least 10%
    let right: Vec<(String, Option<f64>)> = if combo { items(data, 1) } else { Vec::new() };
    let (f2, vk2) = fmt_of(data, 1, opts);
    let right_vals: Vec<Option<f64>> = right.iter().map(|(_, v)| v.map(|x| scaled(x, vk2, opts))).collect();
    let (lo2, hi2) = {
        let vs: Vec<f64> = right_vals.iter().flatten().copied().collect();
        let (lo, hi) = whole_steps(vk2, range(&vs, p::HEADROOM));
        if vk2 == ValueKind::Percent && lo >= 0.0 && !deck {
            (0.0, hi.ceil().max(10.0))
        } else {
            (lo, hi)
        }
    };
    let ticks1: Vec<f64> = (0..=4).map(|g| hi1 - (hi1 - lo1) * g as f64 / 4.0).collect();
    let tick_text1 = tick_texts(&ticks1, f1, 0);
    let ticks2: Vec<f64> = (0..=4).map(|g| hi2 - (hi2 - lo2) * g as f64 / 4.0).collect();
    let tick_text2 = tick_texts(&ticks2, f2, if vk2 == ValueKind::Percent { 1 } else { 0 });
    // room for the tick texts (the prototype's 62 and 56, more for long amounts)
    let tw1 = tick_text1.iter().map(|s| pen.w(s, p::TICK_PT, false)).fold(0.0, f32::max);
    let pad_l = p::PAD_L.max(tw1 + p::TICK_GAP + 6.0);
    let pad_r = if combo {
        let tw2 = tick_text2.iter().map(|s| pen.w(s, p::TICK_PT, false)).fold(0.0, f32::max);
        p::PAD_R_COMBO.max(tw2 + p::TICK_GAP + 6.0)
    } else {
        p::PAD_R
    };
    let (pad_t, pad_b) = (p::PAD_T, p::PAD_B);
    let plot_w = vw - pad_l - pad_r;
    let plot_h = vh - pad_t - pad_b;
    let slots = if is_wf { steps.as_ref().map(|s| s.len()).unwrap_or(count) } else { count };
    let step_x = plot_w / slots.max(1) as f32;
    let (bar_max, bar_fill) = if preset == StylePreset::DenseAnalytical { (p::DENSE_BAR_MAX_W, p::DENSE_BAR_FILL) } else { (p::BAR_MAX_W, p::BAR_FILL) };
    let bar_w = bar_max.min(step_x * bar_fill);
    let y1 = |v: f64| pad_t + plot_h * ((hi1 - v) / (hi1 - lo1)) as f32;
    let y2 = |v: f64| pad_t + plot_h * ((hi2 - v) / (hi2 - lo2)) as f32;
    let zero_y = y1(0.0);
    // grid lines and the left ticks (dashed, the baseline solid; none in Editorial Minimal)
    for (g, tv) in ticks1.iter().enumerate() {
        let gy = pad_t + plot_h * g as f32 / 4.0;
        let base = tv.abs() < 1e-12 || g == 4;
        if base || preset == StylePreset::DenseAnalytical {
            pen.line((pad_l, gy), (vw - pad_r, gy), 1.0, grid);
        } else if preset != StylePreset::EditorialMinimal {
            pen.dashed((pad_l, gy), (vw - pad_r, gy), 1.0, grid, p::GRID_DASH, p::GRID_DASH);
        }
        pen.put(&tick_text1[g], p::TICK_PT, false, pad_l - p::TICK_GAP, gy + 3.5, Align::End, pen.text, Role::Tick);
    }
    if lo1 < 0.0 {
        pen.line((pad_l, zero_y), (vw - pad_r, zero_y), 1.0, grid);
    }
    let plot_rect = pen.r(pad_l, pad_t, vw - pad_r, pad_t + plot_h);
    let labels_on = spec.labels.mode != super::spec::LabelMode::None;
    let typed_dec = spec.labels.decimals;
    let bar_vals: Vec<f64> = vals.iter().filter_map(|(_, v)| *v).collect();
    let lbl_dec = label_decimals(&bar_vals, f1, typed_dec);
    let mut labels: Vec<Label> = Vec::new();
    let mut bar_boxes: Vec<Rect> = Vec::new();
    let mut line_pts: Vec<(usize, f32, f32, f64, Fmt, usize)> = Vec::new();
    let cat_w = (step_x - 6.0).max(12.0);
    let bold_text = pen.text;
    // periods are written in full, every n-th when they don't all fit (v6 T4); other names are cut to their column
    let cat_pt = pen.pt(p::CATEGORY_PT);
    let periods = super::catlabels::plan(&data.categories, step_x * pen.s, &|s: &str| pen.m.size(s, cat_pt, false).x, 0.0);
    if let Some(st) = &steps {
        for (i, sp) in st.iter().enumerate() {
            let cx = pad_l + step_x * i as f32 + step_x / 2.0;
            let (b, tp) = (scaled(sp.base, vk1, opts), scaled(sp.top, vk1, opts));
            let (yt, yb) = (y1(tp), y1(b));
            let h = (yb - yt).max(p::BAR_MIN_H);
            // the steps in their own colours, the end (the prototype's "Total") in the line colour
            let colour = if sp.kind == StepKind::End { Color32::from_rgba_unmultiplied(line_col.r(), line_col.g(), line_col.b(), 217) } else { item_colour(data, &sp.label, i, dark, &cm) };
            let r = pen.r(cx - bar_w / 2.0, yt, cx + bar_w / 2.0, yt + h);
            pen.rect(r, colour, p::BAR_RADIUS);
            bar_boxes.push(r);
            let cat_idx = data.categories.iter().position(|c| *c == sp.label).unwrap_or(i);
            let v = scaled(sp.value, vk1, opts);
            pen.out.marks.push(Mark { rect: r, kind: MarkKind::Bar, panel: 0, series: 0, category: cat_idx, value: Some(v), tip: tip(&sp.label, &name1, Some(v), f1, opts.decimals), slice: None });
            if labels_on {
                let text = f1.text(v, lbl_dec);
                let mut spots = vec![Spot { x: cx, y: yt - 6.0, a: Align::Middle, fill: None }];
                spots.extend([14.0, 30.0].iter().filter(|d| *d + 4.0 < h).map(|d| Spot { x: cx, y: yt + d, a: Align::Middle, fill: Some(on_fill(data, colour, Color32::WHITE)) }));
                labels.push(Label { kind: LabelKind::Bar, must: false, text, size: p::BAR_LABEL_PT, fill: bold_text, spots });
            }
            let bold = sp.kind == StepKind::End;
            let shown = fit_text(&sp.label, cat_w * pen.s, &|s: &str| pen.m.size(s, pen.pt(p::CATEGORY_PT), bold).x);
            if bold {
                pen.put_bold(&shown, p::CATEGORY_PT, cx, vh - pad_b + p::CATEGORY_DY, Align::Middle, pen.text, Role::Category);
            } else {
                pen.put(&shown, p::CATEGORY_PT, false, cx, vh - pad_b + p::CATEGORY_DY, Align::Middle, pen.text, Role::Category);
            }
        }
    } else {
        for (i, (cat, v)) in vals.iter().enumerate() {
            let cx = pad_l + step_x * i as f32 + step_x / 2.0;
            if let Some(v) = v {
                let yv = y1(*v);
                if is_line {
                    line_pts.push((i, cx, yv, *v, f1, 1));
                } else {
                    let (yt, yb) = if *v >= 0.0 { (yv, zero_y) } else { (zero_y, yv) };
                    let h = (yb - yt).max(p::BAR_MIN_H);
                    let yt = if *v >= 0.0 { yb - h } else { yt };
                    let r = pen.r(cx - bar_w / 2.0, yt, cx + bar_w / 2.0, yt + h);
                    let fill = item_colour(data, cat, i, dark, &cm);
                    let inside = on_fill(data, fill, Color32::WHITE);
                    pen.bar(r, fill, p::BAR_RADIUS, spec.rounds_bars(), false, *v >= 0.0);
                    bar_boxes.push(r);
                    pen.out.marks.push(Mark { rect: r, kind: MarkKind::Bar, panel: 0, series: 0, category: i, value: Some(*v), tip: tip(cat, &name1, Some(*v), f1, opts.decimals), slice: None });
                    if labels_on {
                        let text = f1.text(*v, lbl_dec);
                        let mut spots = if *v >= 0.0 { vec![Spot { x: cx, y: yt - 6.0, a: Align::Middle, fill: None }] } else { vec![Spot { x: cx, y: yt + h + 13.0, a: Align::Middle, fill: None }] };
                        if *v >= 0.0 {
                            // a rounded end is narrower than the bar: the value starts where the round is wide enough for it
                            let half = pen.m.size(&text, pen.pt(p::BAR_LABEL_PT), true).x / pen.s / 2.0 + 2.0;
                            let end = if spec.rounds_bars() { looks::round_inset((bar_w / 2.0).min(h), bar_w / 2.0, half) } else { 0.0 };
                            spots.extend([14.0, 30.0, 46.0, 62.0].map(|d| d + end).iter().filter(|d| *d + 4.0 < h).map(|d| Spot { x: cx, y: yt + d, a: Align::Middle, fill: Some(inside) }));
                        }
                        labels.push(Label { kind: LabelKind::Bar, must: false, text, size: p::BAR_LABEL_PT, fill: bold_text, spots });
                    }
                }
            }
            if periods.periods && !periods.shows(i) {
                continue;
            }
            // on a slide a long name goes on two lines before it is cut
            if deck && !periods.periods {
                let fits = |s: &str| pen.m.size(s, pen.pt(p::CATEGORY_PT), false).x;
                let lines = super::axis::wrap_text(cat, cat_w * pen.s, &fits);
                if lines.len() == 2 && lines.iter().all(|l| fits(l) <= cat_w * pen.s) {
                    for (n, l) in lines.iter().enumerate() {
                        pen.put(l, p::CATEGORY_PT, false, cx, vh - pad_b + p::CATEGORY_DY + n as f32 * p::CATEGORY_PT * 1.2, Align::Middle, pen.text, Role::Category);
                    }
                    continue;
                }
            }
            let shown = if periods.periods { cat.clone() } else { fit_text(cat, cat_w * pen.s, &|s: &str| pen.m.size(s, pen.pt(p::CATEGORY_PT), false).x) };
            pen.put(&shown, p::CATEGORY_PT, false, cx, vh - pad_b + p::CATEGORY_DY, Align::Middle, pen.text, Role::Category);
        }
    }
    // the combo's line, on the right axis
    if combo {
        for (i, v) in right_vals.iter().enumerate() {
            if let Some(v) = v {
                let cx = pad_l + step_x * i as f32 + step_x / 2.0;
                line_pts.push((i, cx, y2(*v), *v, f2, 2));
            }
        }
        for (g, tt) in tick_text2.iter().enumerate() {
            let gy = pad_t + plot_h * g as f32 / 4.0;
            pen.put(tt, p::TICK_PT, false, vw - pad_r + p::TICK_GAP, gy + 3.5, Align::Start, line_col, Role::Tick);
        }
    }
    let mut markers: Vec<Rect> = Vec::new();
    if !line_pts.is_empty() {
        let stroke = if is_line { data.categories.first().map(|c| item_colour(data, c, 0, dark, &cm)).unwrap_or(rgb(palette(data, dark)[0])) } else { line_col };
        let lw = if preset == StylePreset::EditorialMinimal { p::MINIMAL_LINE_W } else { p::LINE_W };
        let through: Vec<Pos2> = line_pts.iter().map(|q| pen.p(q.1, q.2)).collect();
        for w in looks::path(&through, spec.line_shape()).windows(2) {
            let (a, b) = (w[0], w[1]);
            pen.out.prims.push(Prim::Line { a, b, w: (lw * pen.s).max(1.0), col: stroke });
            // the line itself, sampled every 6, keeps labels off it
            let n = ((b - a).length() / (6.0 * pen.s)).ceil().max(1.0) as usize;
            for j in 1..=n {
                let q = a.lerp(b, j as f32 / n as f32);
                markers.push(Rect::from_center_size(q, vec2(4.0, 4.0) * pen.s));
            }
        }
        let name2 = if combo { data.measure_names.get(1).cloned().unwrap_or_default() } else { name1.clone() };
        let ldec = label_decimals(&line_pts.iter().map(|x| x.3).collect::<Vec<_>>(), line_pts[0].4, if combo { None } else { typed_dec });
        for &(i, cx, cy, v, f, _) in &line_pts {
            let c = pen.p(cx, cy);
            if !spec.marks.no_dots {
                pen.out.prims.push(Prim::Circle { c, r: p::MARKER_R * pen.s, fill: surface, ring: Some(((p::MARKER_RING * pen.s).max(1.0), stroke)) });
            }
            markers.push(Rect::from_center_size(c, vec2(10.0, 10.0) * pen.s));
            let cat = data.categories.get(i).cloned().unwrap_or_default();
            let mk_rect = Rect::from_center_size(c, vec2(10.0, 10.0) * pen.s);
            pen.out.marks.push(Mark { rect: mk_rect, kind: MarkKind::Point, panel: if combo { 1 } else { 0 }, series: 0, category: i, value: Some(v), tip: tip(&cat, &name2, Some(v), f, opts.decimals), slice: None });
            if labels_on {
                let d = if combo && f.vk == ValueKind::Percent { 2 } else if is_line { typed_dec.unwrap_or(1) } else { ldec };
                let text = f.text(v, d);
                let spots = vec![
                    Spot { x: cx, y: cy - 10.0, a: Align::Middle, fill: None },
                    Spot { x: cx, y: cy + 17.0, a: Align::Middle, fill: None },
                    Spot { x: cx + 8.0, y: cy + 3.5, a: Align::Start, fill: None },
                    Spot { x: cx - 8.0, y: cy + 3.5, a: Align::End, fill: None },
                ];
                labels.push(Label { kind: LabelKind::Line, must: false, text, size: p::LINE_LABEL_PT, fill: stroke, spots });
            }
        }
    }
    // reference lines (the average, a target, a limit) and their bands, on the left axis
    let accent = rgb(p::ACCENT);
    for band in spec.ref_bands.iter().filter(|b| b.panel == 0) {
        let (a, b) = (scaled(band.from, vk1, opts), scaled(band.to, vk1, opts));
        let (ya, yb) = (y1(a.max(lo1).min(hi1)), y1(b.max(lo1).min(hi1)));
        let col = band.status.map(|s| rgb(s.hex())).unwrap_or(grid);
        pen.out.prims.insert(0, Prim::Rect { rect: pen.r(pad_l, ya.min(yb), vw - pad_r, ya.max(yb)), fill: Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 28), round: [0.0; 4] });
    }
    if !is_wf {
        for rl in spec.ref_lines.iter().filter(|r| r.panel == 0) {
            let v = scaled(rl.value, vk1, opts);
            let ry = y1(v).clamp(pad_t, pad_t + plot_h);
            let col = if rl.status == super::spec::Status::Neutral { accent } else { rgb(rl.status.hex()) };
            pen.dashed((pad_l, ry), (vw - pad_r, ry), p::REF_W, col, p::REF_DASH, p::REF_GAP);
            let word = if rl.label.is_empty() { "Line".to_string() } else { rl.label.clone() };
            let text = format!("{}: {}", word, f1.text(v, lbl_dec.max(1)));
            let spots = vec![
                Spot { x: vw - pad_r - 4.0, y: ry - 5.0, a: Align::End, fill: None },
                Spot { x: vw - pad_r - 4.0, y: ry + 13.0, a: Align::End, fill: None },
                Spot { x: pad_l + 4.0, y: ry - 5.0, a: Align::Start, fill: None },
                Spot { x: pad_l + 4.0, y: ry + 13.0, a: Align::Start, fill: None },
            ];
            labels.push(Label { kind: LabelKind::Ref, must: true, text, size: p::LINE_LABEL_PT, fill: col, spots });
        }
    }
    // the callout: the chart's first note, in a box at the top left of the plot
    let mut callout: Option<Rect> = None;
    if let Some(note) = spec.annotations.iter().find(|n| !n.text.trim().is_empty()) {
        let text = note.text.trim().to_string();
        let tw = pen.w(&text, p::CALLOUT_PT, true);
        let bw = (tw + 34.0).min(plot_w - 20.0);
        let (bx, by) = (pad_l + 10.0, pad_t + 4.0);
        let outer = pen.r(bx, by, bx + bw, by + p::CALLOUT_H);
        let fill = rgb(if dark { p::CALLOUT_FILL_DARK } else { p::CALLOUT_FILL_LIGHT });
        let tcol = if dark { rgb(p::CALLOUT_TEXT_DARK) } else { accent };
        pen.rect(outer, accent, 6.0);
        pen.rect(outer.shrink(pen.s.max(1.0)), fill, 5.5);
        // the prototype's "✦": a four-point star drawn as shapes (every renderer has it)
        let c = pen.p(bx + 14.0, by + p::CALLOUT_H / 2.0);
        let (ro, ri) = (5.0 * pen.s * pen.k, 1.6 * pen.s * pen.k);
        let pts: Vec<Pos2> = (0..8).map(|j| {
            let a = std::f32::consts::FRAC_PI_4 * j as f32 - std::f32::consts::FRAC_PI_2;
            let r = if j % 2 == 0 { ro } else { ri };
            pos2(c.x + r * a.cos(), c.y + r * a.sin())
        }).collect();
        let tris = (0..8).map(|j| [c, pts[j], pts[(j + 1) % 8]]).collect();
        pen.out.prims.push(Prim::Tris { tris, fill: tcol });
        let shown = fit_text(&text, (bw - 30.0) * pen.s, &|s: &str| pen.m.size(s, pen.pt(p::CALLOUT_PT), true).x);
        pen.put(&shown, p::CALLOUT_PT, true, bx + 24.0, by + 15.0, Align::Start, tcol, Role::Reference);
        callout = Some(outer);
    }
    let bounds = Rect::from_min_max(pen.p(pad_l - 4.0, 4.0), pen.p(vw - 2.0, pad_t + plot_h + 2.0));
    let mut blocked = markers;
    blocked.extend(callout);
    let hidden = place_labels(pen, labels, bounds, blocked, &bar_boxes, surface);
    let _ = plot_rect;
    // the value axes, for hover, the trend and the tests
    let kind_l = if is_line { ChartKind::Line } else if is_wf { ChartKind::Waterfall } else { ChartKind::Bar };
    let plot = pen.r(pad_l, pad_t, vw - pad_r, pad_t + plot_h);
    let tk1 = ticks1.iter().map(|v| (*v, pen.p(0.0, y1(*v)).y)).collect();
    pen.out.panels.push(PanelLayout { kind: kind_l, title: name1, plot, lo: lo1, hi: hi1, horizontal: false, ticks: tk1 });
    if combo {
        let tk2 = ticks2.iter().map(|v| (*v, pen.p(0.0, y2(*v)).y)).collect();
        pen.out.panels.push(PanelLayout { kind: ChartKind::Line, title: data.measure_names.get(1).cloned().unwrap_or_default(), plot, lo: lo2, hi: hi2, horizontal: false, ticks: tk2 });
    }
    notes.extend(hidden_note(hidden));
    notes
}

// ------------------------------------------------------------------------------------------ donut

fn donut(pen: &mut Pen, data: &ChartData, opts: &LayoutOpts, vw: f32, vh: f32) -> Vec<String> {
    let dark = opts.dark;
    let shape = data.spec.marks.round;
    let half = shape == RoundShape::HalfDonut;
    let cm = pen.out.colour_map.clone();
    let (f, vk) = fmt_of(data, 0, opts);
    let name = data.measure_names.first().cloned().unwrap_or_default();
    let raw = items(data, 0);
    let mut notes = Vec::new();
    let mut not_drawn: Vec<String> = Vec::new();
    let mut slices: Vec<(usize, String, f64)> = Vec::new();
    for (i, (c, v)) in raw.iter().enumerate() {
        match v {
            Some(v) if *v >= 0.0 => slices.push((i, c.clone(), scaled(*v, vk, opts))),
            Some(_) => not_drawn.push(format!("{c} (below zero)")),
            None => not_drawn.push(format!("{c} (no value)")),
        }
    }
    if !not_drawn.is_empty() {
        notes.push(format!("Not in the {}: {}", shape.word(), not_drawn.join(", ")));
    }
    let total: f64 = slices.iter().map(|s| s.2).sum();
    let surface = rgb(if dark { p::SURFACE_DARK } else { p::SURFACE_LIGHT });
    // a half donut has the height of the whole one for its radius, and stands on its base line
    let cx = vw * p::DONUT_CX;
    let r = if half { (vh * p::DONUT_R * 2.0).min(cx * p::HALF_DONUT_W) } else { vw.min(vh) * p::DONUT_R };
    let cy = if half { vh * 0.5 + r * 0.5 } else { vh * 0.5 };
    let ir = r * shape.hole(p::DONUT_HOLE);
    let (start, round) = shape.sweep();
    let c = pen.p(cx, cy);
    let (ro, ri) = (r * pen.s, ir * pen.s);
    let mut a = start; // clockwise from 12 o'clock
    let mut bounds_a: Vec<f32> = Vec::new();
    for (i, label, v) in &slices {
        let share = if total > 0.0 { (*v / total) as f32 } else { 0.0 };
        let sweep = share * round;
        let (a0, a1) = (a, a + sweep);
        a = a1;
        bounds_a.push(a0);
        if sweep <= 0.0 {
            continue;
        }
        let colour = item_colour(data, label, *i, dark, &cm);
        let steps = ((sweep / std::f32::consts::TAU) * 360.0).ceil().max(2.0) as usize;
        let at = |ang: f32, rad: f32| pos2(c.x + rad * ang.sin(), c.y - rad * ang.cos());
        let mut tris = Vec::with_capacity(steps * 2);
        for j in 0..steps {
            let (u0, u1) = (a0 + sweep * j as f32 / steps as f32, a0 + sweep * (j + 1) as f32 / steps as f32);
            let (o0, o1, i0, i1) = (at(u0, ro), at(u1, ro), at(u0, ri), at(u1, ri));
            tris.push([i0, o0, o1]);
            tris.push([i0, o1, i1]);
        }
        pen.out.prims.push(Prim::Tris { tris, fill: colour });
        let share_txt = format!("{:.1}%", share * 100.0);
        pen.out.marks.push(Mark {
            rect: Rect::from_center_size(c, vec2(ro, ro) * 2.0),
            kind: MarkKind::Slice,
            panel: 0,
            series: 0,
            category: *i,
            value: Some(*v),
            tip: format!("{label}\n{name}: {} ({share_txt})", f.text(*v, opts.decimals.max(2))),
            slice: Some(SliceShape { centre: c, r_in: ri, r_out: ro, a0, a1 }),
        });
    }
    // smooth edges (the triangles have none) and the white gaps between slices
    let gap = (p::DONUT_GAP * pen.s).max(1.5);
    let edge = |pen: &mut Pen, r: f32| {
        if half {
            let at = |k: usize| start + round * k as f32 / 90.0;
            for k in 0..90 {
                let (u, v) = (at(k), at(k + 1));
                pen.out.prims.push(Prim::Line { a: pos2(c.x + r * u.sin(), c.y - r * u.cos()), b: pos2(c.x + r * v.sin(), c.y - r * v.cos()), w: 1.5, col: surface });
            }
        } else if r > 0.0 {
            pen.out.prims.push(Prim::Outline { c, r, w: 1.5, col: surface });
        }
    };
    edge(pen, ro + 0.5);
    edge(pen, ri - 0.5);
    if slices.iter().filter(|s| s.2 > 0.0).count() > 1 {
        for ang in bounds_a.iter().skip(usize::from(half)) {
            let (x, y) = (ang.sin(), -ang.cos());
            pen.out.prims.push(Prim::Line { a: pos2(c.x + (ri - 1.0) * x, c.y + (ri - 1.0) * y), b: pos2(c.x + (ro + 1.0) * x, c.y + (ro + 1.0) * y), w: gap, col: surface });
        }
    }
    // the total, with its unit: in the hole, on the base line of a half donut, or in the note under a pie, which has no hole
    let text = pen.text;
    let tot = f.text(total, if vk == ValueKind::Count { 0 } else { 1 });
    if shape == RoundShape::Pie {
        notes.insert(0, format!("Total: {tot}"));
        if data.spec.labels.mode != super::spec::LabelMode::None {
            shares_inside(pen, data, dark, c, ro);
        }
    } else {
        let base = if half { cy - 18.0 } else { cy };
        pen.put("Total", p::TOTAL_WORD_PT, false, cx, base - 4.0, Align::Middle, text, Role::Centre);
        let tot = fit_text(&tot, (ir * 2.0 - 8.0) * pen.s, &|s: &str| pen.m.size(s, pen.pt(p::TOTAL_PT), true).x);
        pen.put_bold(&tot, p::TOTAL_PT, cx, base + 15.0, Align::Middle, text, Role::Centre);
    }
    // the legend: every slice with its share
    let lx = vw * p::LEGEND_X;
    let room = vw - lx - 8.0;
    let rows = (((vh - p::LEGEND_TOP - 12.0) / p::LEGEND_ROW).floor() as usize).max(1);
    let all: Vec<(usize, String, f64)> = slices.clone();
    let shown_n = if all.len() > rows { rows - 1 } else { all.len() };
    for (row, (i, label, v)) in all.iter().take(shown_n).enumerate() {
        let y = p::LEGEND_TOP + row as f32 * p::LEGEND_ROW;
        let share = if total > 0.0 { *v / total * 100.0 } else { 0.0 };
        let colour = item_colour(data, label, *i, dark, &cm);
        let sw = pen.r(lx, y, lx + p::LEGEND_SWATCH, y + p::LEGEND_SWATCH);
        pen.rect(sw, colour, 2.5);
        let tail = format!(" ({share:.1}%)");
        let tail_w = pen.w(&tail, p::LEGEND_PT, false);
        let name_fit = fit_text(label, (room - 16.0 - tail_w).max(20.0) * pen.s, &|s: &str| pen.m.size(s, pen.pt(p::LEGEND_PT), false).x);
        let r = pen.put(&format!("{name_fit}{tail}"), p::LEGEND_PT, false, lx + 16.0, y + 9.0, Align::Start, text, Role::Legend);
        pen.out.legend.push(super::layout::LegendItem { name: label.clone(), swatch: sw, text: r, colour });
    }
    if all.len() > shown_n {
        let y = p::LEGEND_TOP + shown_n as f32 * p::LEGEND_ROW;
        pen.put(&format!("+ {} more: point to a slice for its share", all.len() - shown_n), p::LEGEND_PT, false, lx + 16.0, y + 9.0, Align::Start, text, Role::Legend);
    }
    notes
}

/// A pie's shares, each inside its slice where the slice has room for it (the legend says them all).
fn shares_inside(pen: &mut Pen, data: &ChartData, dark: bool, c: Pos2, ro: f32) {
    let cm = pen.out.colour_map.clone();
    let slices: Vec<(usize, SliceShape)> = pen.out.marks.iter().filter_map(|m| m.slice.map(|s| (m.category, s))).collect();
    let at = ro * p::PIE_SHARE_AT;
    for (i, s) in slices {
        let share = (s.a1 - s.a0) / std::f32::consts::TAU * 100.0;
        let text = format!("{share:.0}%");
        let size = pen.m.size(&text, pen.pt(p::LINE_LABEL_PT), true);
        if at * (s.a1 - s.a0).min(std::f32::consts::PI) < size.x * 1.25 {
            continue;
        }
        let mid = (s.a0 + s.a1) / 2.0;
        let name = data.categories.get(i).cloned().unwrap_or_default();
        let ink = on_fill(data, item_colour(data, &name, i, dark, &cm), Color32::WHITE);
        // in view-box units, as `put` takes them
        let (x, y) = ((c.x + at * mid.sin() - pen.o.x) / pen.s, (c.y - at * mid.cos() - pen.o.y) / pen.s);
        pen.put(&text, p::LINE_LABEL_PT, true, x, y + 0.36 * p::LINE_LABEL_PT * pen.k, Align::Middle, ink, Role::Label);
    }
}

// ------------------------------------------------------------------------------------------ horizontal bars and bullets

fn hbars(pen: &mut Pen, data: &ChartData, opts: &LayoutOpts, vw: f32, vh: f32) -> Vec<String> {
    let dark = opts.dark;
    let cm = pen.out.colour_map.clone();
    let targets_of = super::bullet::of(data);
    let bullet = targets_of.is_some();
    let (f, vk) = fmt_of(data, 0, opts);
    let name = data.measure_names.first().cloned().unwrap_or_default();
    let raw = items(data, 0);
    let mut notes = Vec::new();
    let none: Vec<&str> = raw.iter().filter(|(_, v)| v.is_none()).map(|(c, _)| c.as_str()).collect();
    if !none.is_empty() {
        notes.push(format!("No value: {}", none.join(", ")));
    }
    let vals: Vec<(String, Option<f64>)> = raw.iter().map(|(c, v)| (c.clone(), v.map(|x| scaled(x, vk, opts)))).collect();
    let nums: Vec<f64> = vals.iter().filter_map(|(_, v)| *v).collect();
    // the target of each bar (a bullet) is worked out in `charts::bullet`, for every export too
    let refs: Vec<(String, f64, super::spec::Status)> = data.spec.ref_lines.iter().filter(|r| r.panel == 0).map(|r| (if r.label.is_empty() { "Line".to_string() } else { r.label.clone() }, scaled(r.value, vk, opts), r.status)).collect();
    let own = targets_of.as_ref().is_some_and(|b| b.own());
    let targets: Vec<Option<f64>> = targets_of.iter().flat_map(|b| &b.targets).map(|t| t.map(|x| scaled(x, vk, opts))).collect();
    let reach: Vec<f64> = nums.iter().copied().chain(targets.iter().flatten().copied()).chain(refs.iter().map(|r| r.1)).collect();
    let (lo, hi) = range(&reach, p::HEADROOM_BAR);
    let grid = rgb(if dark { p::GRID_DARK } else { p::GRID_LIGHT });
    let line_col = line_colour(dark, &cm);
    let text = pen.text;
    let lw_max = vals.iter().map(|(c, _)| pen.w(c, p::HBAR_PT, false)).fold(0.0, f32::max);
    let pad_l = (lw_max + 14.0).clamp(60.0, (vw * 0.38).max(p::HBAR_PAD_L.min(vw * 0.38)));
    let (pad_r, pad_t, pad_b) = (p::HBAR_PAD_R, p::HBAR_PAD_T, p::HBAR_PAD_B);
    let plot_w = vw - pad_l - pad_r;
    let row_h = (vh - pad_t - pad_b) / vals.len().max(1) as f32;
    // the prototype's tallest bar is for its own height; a taller chart may have taller bars
    let bar_h = (p::HBAR_MAX_H * (vh / p::VIEW_H).max(1.0)).min(row_h * p::HBAR_FILL);
    let x = |v: f64| pad_l + plot_w * ((v - lo) / (hi - lo)) as f32;
    let dec = label_decimals(&nums, f, data.spec.labels.decimals).min(2).max(if vk == ValueKind::Count { 0 } else { 1 });
    let labels_on = data.spec.labels.mode != super::spec::LabelMode::None;
    let bar_tip = |i: usize, cat: &str, v: f64| {
        let mut s = tip(cat, &name, Some(v), f, opts.decimals);
        if let Some(b) = targets_of.as_ref().filter(|b| b.own()) {
            s.push_str(&b.tip(i, raw.get(i).and_then(|r| r.1), |x| f.text(scaled(x, vk, opts), opts.decimals.max(2))));
        }
        s
    };
    let mut last_label_y = f32::NEG_INFINITY;
    let min_gap = p::HBAR_PT * 1.05 * pen.k;
    for (i, (cat, v)) in vals.iter().enumerate() {
        let y = pad_t + row_h * i as f32 + (row_h - bar_h) / 2.0;
        let show_name = y + bar_h / 2.0 - last_label_y >= min_gap;
        if show_name {
            let shown = fit_text(cat, (pad_l - 10.0) * pen.s, &|s: &str| pen.m.size(s, pen.pt(p::HBAR_PT), false).x);
            pen.put(&shown, p::HBAR_PT, false, pad_l - 10.0, y + bar_h / 2.0 + 4.0, Align::End, text, Role::Category);
            last_label_y = y + bar_h / 2.0;
        }
        if bullet {
            let band = pen.r(pad_l, y - p::BULLET_BAND, vw - pad_r, y + bar_h + p::BULLET_BAND);
            pen.rect(band, Color32::from_rgba_unmultiplied(grid.r(), grid.g(), grid.b(), p::BULLET_BAND_ALPHA), 4.0);
        }
        let target = targets.get(i).copied().flatten();
        let tick = |pen: &mut Pen| {
            if let Some(tv) = target {
                let tx = x(tv);
                pen.line((tx, y - p::BULLET_TICK), (tx, y + bar_h + p::BULLET_TICK), p::BULLET_TICK_W, line_col);
            }
        };
        let Some(v) = v else {
            tick(pen);
            continue;
        };
        let (x0, x1) = if *v >= 0.0 { (x(0.0), x(*v)) } else { (x(*v), x(0.0)) };
        let r = pen.r(x0, y, x0 + (x1 - x0).max(4.0), y + bar_h);
        pen.bar(r, item_colour(data, cat, i, dark, &cm), 4.0, data.spec.rounds_bars(), true, *v >= 0.0);
        pen.out.marks.push(Mark { rect: r, kind: MarkKind::Bar, panel: 0, series: 0, category: i, value: Some(*v), tip: bar_tip(i, cat, *v), slice: None });
        tick(pen);
        if labels_on && show_name {
            let mut lx = if *v >= 0.0 { x1 + 8.0 } else { x0 - 8.0 };
            // a bullet's value never sits on its target tick
            let tx = target.map_or(f32::NEG_INFINITY, x);
            if *v >= 0.0 && tx >= lx - 6.0 && tx <= lx + pen.w(&f.text(*v, dec), p::HBAR_PT, true) + 4.0 {
                lx = tx + 6.0;
            }
            pen.put(&f.text(*v, dec), p::HBAR_PT, true, lx, y + bar_h / 2.0 + 4.0, if *v >= 0.0 { Align::Start } else { Align::End }, text, Role::Label);
        }
    }
    if lo < 0.0 {
        pen.line((x(0.0), pad_t), (x(0.0), vh - pad_b), 1.0, grid);
    }
    // the reference lines, top to bottom, with their words above the first bar (a bullet with no target of its own ticks them)
    if !bullet || own {
        for (word, v, status) in &refs {
            let col = if *status == super::spec::Status::Neutral { rgb(p::ACCENT) } else { rgb(status.hex()) };
            pen.dashed((x(*v), pad_t - 4.0), (x(*v), vh - pad_b), p::REF_W, col, p::REF_DASH, p::REF_GAP);
            let text = format!("{word}: {}", f.text(*v, dec));
            let w = pen.w(&text, p::LINE_LABEL_PT, true);
            let at = x(*v).clamp(w / 2.0, vw - w / 2.0);
            pen.put(&text, p::LINE_LABEL_PT, true, at, pad_t - 7.0, Align::Middle, col, Role::Reference);
        }
    }
    if let Some(b) = targets_of.as_ref().filter(|_| !nums.is_empty()) {
        notes.push(b.note(|v| f.text(scaled(v, vk, opts), dec)));
    }
    let plot = pen.r(pad_l, pad_t, vw - pad_r, vh - pad_b);
    pen.out.panels.push(PanelLayout { kind: ChartKind::Bar, title: name, plot, lo, hi, horizontal: true, ticks: Vec::new() });
    notes
}

// ------------------------------------------------------------------------------------------ treemap

/// A tile of a slide's treemap too small for the usual two lines, but large enough for a name.
fn deck_tile(w: f32, h: f32) -> bool {
    t::deck_palette().is_some() && w > 44.0 && h > 22.0 && (w < 110.0 || h < 52.0)
}

fn treemap(pen: &mut Pen, data: &ChartData, opts: &LayoutOpts, vw: f32, vh: f32) -> Vec<String> {
    let dark = opts.dark;
    let cm = pen.out.colour_map.clone();
    let (f, vk) = fmt_of(data, 0, opts);
    let name = data.measure_names.first().cloned().unwrap_or_default();
    let raw = items(data, 0);
    let mut notes = Vec::new();
    let mut not_drawn: Vec<String> = Vec::new();
    let mut tiles: Vec<(usize, String, f64)> = Vec::new();
    for (i, (c, v)) in raw.iter().enumerate() {
        match v {
            Some(v) if *v > 0.0 => tiles.push((i, c.clone(), scaled(*v, vk, opts))),
            Some(_) => not_drawn.push(format!("{c} (zero or below)")),
            None => not_drawn.push(format!("{c} (no value)")),
        }
    }
    if !not_drawn.is_empty() {
        notes.push(format!("Not in the treemap: {}", not_drawn.join(", ")));
    }
    let (mut x, mut y) = (p::TREE_PAD, p::TREE_PAD);
    let (mut rem_w, mut rem_h) = (vw - 2.0 * p::TREE_PAD, vh - 2.0 * p::TREE_PAD);
    let dec = label_decimals(&tiles.iter().map(|t| t.2).collect::<Vec<_>>(), f, data.spec.labels.decimals).min(1);
    for (k, (i, label, v)) in tiles.iter().enumerate() {
        let rest: f64 = tiles[k..].iter().map(|t| t.2).sum();
        let share = if rest > 0.0 { (*v / rest) as f32 } else { 0.0 };
        let (rw, rh) = if k % 2 == 0 { (rem_w * share, rem_h) } else { (rem_w, rem_h * share) };
        let col = item_colour(data, label, *i, dark, &cm);
        let r = pen.r(x, y, x + (rw - p::TREE_GAP).max(4.0), y + (rh - p::TREE_GAP).max(4.0));
        pen.rect(r, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 230), p::TREE_RADIUS);
        pen.out.marks.push(Mark { rect: r, kind: MarkKind::Bar, panel: 0, series: 0, category: *i, value: Some(*v), tip: tip(label, &name, Some(*v), f, opts.decimals), slice: None });
        if deck_tile(rw, rh) {
            // a small tile of a slide: the name, and its value when there is a line for it
            let size = p::TREE_NAME_PT - 1.5;
            let shown = fit_text(label, (rw - 14.0) * pen.s, &|s: &str| pen.m.size(s, pen.pt(size), true).x);
            pen.put(&shown, size, true, x + 7.0, y + 15.0, Align::Start, on_fill(data, col, Color32::WHITE), Role::Label);
            let value = f.text(*v, dec);
            if rh > 36.0 && pen.w(&value, size, false) <= rw - 14.0 {
                pen.put(&value, size, false, x + 7.0, y + 28.0, Align::Start, on_fill(data, col, rgb(0xE2E8F0)), Role::Label);
            } else if rw - 24.0 > pen.w(&shown, size, true) + pen.w(&value, size, false) {
                pen.put(&value, size, false, x + rw - 12.0, y + 15.0, Align::End, on_fill(data, col, rgb(0xE2E8F0)), Role::Label);
            }
        } else if rw > 64.0 && rh > 34.0 {
            let shown = fit_text(label, (rw - 20.0) * pen.s, &|s: &str| pen.m.size(s, pen.pt(p::TREE_NAME_PT), true).x);
            pen.put(&shown, p::TREE_NAME_PT, true, x + 10.0, y + 22.0, Align::Start, on_fill(data, col, Color32::WHITE), Role::Label);
            pen.put(&f.text(*v, dec), p::TREE_VALUE_PT, false, x + 10.0, y + 38.0, Align::Start, on_fill(data, col, rgb(0xE2E8F0)), Role::Label);
        }
        if k % 2 == 0 {
            x += rw;
            rem_w -= rw;
        } else {
            y += rh;
            rem_h -= rh;
        }
    }
    let plot = pen.r(0.0, 0.0, vw, vh);
    pen.out.panels.push(PanelLayout { kind: ChartKind::Treemap, title: name, plot, lo: 0.0, hi: 1.0, horizontal: false, ticks: Vec::new() });
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charts::layout::ApproxMeasure;
    use crate::charts::spec::{ChartSpec, MeasureSpec};

    fn data(kind: VisualType, vals: &[Option<f64>]) -> ChartData {
        let mut spec = ChartSpec { category: "Region".into(), value: Some("Balance".into()), style: Some(StylePreset::ExecutiveClean), ..Default::default() };
        spec.labels.mode = crate::charts::spec::LabelMode::All;
        if kind == VisualType::Combo {
            let rate = MeasureSpec { column: Some("Rate".into()), agg: crate::charts::spec::ChartAgg::WeightedAvg, weight: Some("Balance".into()), pct: true, ..Default::default() };
            vis::set_type(&mut spec, kind, Some(rate)).expect("combo");
        } else {
            vis::set_type(&mut spec, kind, None).expect("type");
        }
        let cats: Vec<String> = (0..vals.len()).map(|i| format!("Region {i}")).collect();
        let mut d = ChartData { spec, categories: cats, values: vec![vals.to_vec()], rows: vec![vec![1; vals.len()]], measure_names: vec!["Sum of Balance".into()], ..Default::default() };
        if kind == VisualType::Combo {
            d.measure_names.push("Rate".into());
            d.extra.push(crate::charts::data::MeasureData { name: "Rate".into(), values: vec![vals.iter().enumerate().map(|(i, _)| Some(7.0 + i as f64 * 0.5)).collect()], rows: vec![vec![1; vals.len()]] });
        }
        d
    }

    fn lay(d: &ChartData) -> ChartLayout {
        let opts = LayoutOpts { divisor: 1e6, unit: "BDT Million".into(), bare: true, ..Default::default() };
        layout(d, Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 680.0)), &opts, &ApproxMeasure)
    }

    /// Every tick of a value axis says the value its gridline is at, to 1% of a gridline gap, and no two read the same.
    #[test]
    fn axis_ticks_say_the_value_of_their_gridline() {
        for top in [0.004, 0.37, 1.0, 1.9, 2.18, 3.0, 7.3, 8.7, 99.0, 123.4, 870.0, 48_210.0] {
            for vals in [vec![Some(top * 1e6), Some(top * 0.4e6)], vec![Some(top * 1e6), Some(-top * 0.7e6)]] {
                for kind in [VisualType::Column, VisualType::Line, VisualType::Combo] {
                    let l = lay(&data(kind, &vals));
                    for (k, p) in l.panels.iter().enumerate() {
                        let left = |t: &LText| t.rect.center().x < p.plot.center().x;
                        let ticks: Vec<&LText> = l.texts.iter().filter(|t| t.role == Role::Tick && left(t) == (k == 0)).collect();
                        assert_eq!(ticks.len(), 5, "{kind:?} {top}");
                        for (g, t) in ticks.iter().enumerate() {
                            let at = p.hi - (p.hi - p.lo) * g as f64 / 4.0;
                            let digits: String = t.text.replace('\u{2212}', "-").chars().filter(|c| c.is_ascii_digit() || "-.".contains(*c)).collect();
                            let said: f64 = digits.parse().expect("a number");
                            assert!((said - at).abs() <= (p.hi - p.lo) / 4.0 * 0.0101, "{kind:?}: the line at {at} reads {}", t.text);
                            assert!(ticks[..g].iter().all(|o| o.text != t.text), "{kind:?}: two lines read {}", t.text);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn an_axis_of_counts_has_whole_steps() {
        for top in [1.0, 2.0, 3.0, 9.0, 1_234.0] {
            let (_, hi) = whole_steps(ValueKind::Count, range(&[top], p::HEADROOM));
            assert!(hi >= top * p::HEADROOM && hi % 4.0 == 0.0, "{top}: {hi}");
        }
    }

    #[test]
    fn combo_is_one_chart_with_two_value_axes() {
        let d = data(VisualType::Combo, &[Some(668.5e6), Some(583e6), Some(262e6), Some(98.9e6)]);
        assert!(applies(&d));
        let l = lay(&d);
        assert_eq!(l.panels.len(), 2, "left and right axes");
        assert_eq!(l.panels[0].plot, l.panels[1].plot, "one plot");
        assert_eq!(l.marks.iter().filter(|m| m.kind == MarkKind::Bar).count(), 4);
        assert_eq!(l.marks.iter().filter(|m| m.kind == MarkKind::Point).count(), 4);
        // a rate axis runs to at least 10% and its ticks say %
        assert!(l.panels[1].hi >= 10.0);
        assert!(l.texts.iter().any(|t| t.role == Role::Tick && t.text.ends_with('%')));
        // every bar a colour of its own
        let fills: Vec<Color32> = l.prims.iter().filter_map(|p| match p { Prim::Rect { fill, .. } => Some(*fill), _ => None }).collect();
        assert!(fills.contains(&rgb(p::TEAL[0])) && fills.contains(&rgb(p::TEAL[1])), "{fills:?}");
        // labels never overlap
        let ls: Vec<&LText> = l.texts.iter().filter(|t| t.role == Role::Label).collect();
        for (i, a) in ls.iter().enumerate() {
            for b in &ls[i + 1..] {
                assert!(!a.rect.intersects(b.rect), "{} over {}", a.text, b.text);
            }
        }
        assert!(ls.iter().any(|t| t.text == "668.5M"), "{:?}", ls.iter().map(|t| &t.text).collect::<Vec<_>>());
    }

    #[test]
    fn donut_lists_every_slice_and_names_the_ones_it_cannot_draw() {
        let d = data(VisualType::Donut, &[Some(600.0e6), Some(300.0e6), Some(1.0e6), Some(-5.0e6), None]);
        let l = lay(&d);
        assert_eq!(l.marks.iter().filter(|m| m.kind == MarkKind::Slice).count(), 3, "the tiny slice is drawn too");
        assert_eq!(l.legend.len(), 3);
        assert!(l.texts.iter().any(|t| t.text.contains("Region 2 (0.1%)")), "{:?}", l.texts.iter().map(|t| &t.text).collect::<Vec<_>>());
        assert!(l.texts.iter().any(|t| t.text == "Total"));
        assert!(l.texts.iter().any(|t| t.text == "901.0M"), "the total has its unit");
        let note = l.texts.iter().find(|t| t.text.starts_with("Not in the donut")).expect("a note");
        assert!(note.text.contains("Region 3 (below zero)") && note.text.contains("Region 4 (no value)"), "{}", note.text);
    }

    #[test]
    fn treemap_bullet_and_waterfall_are_drawn() {
        for k in [VisualType::Treemap, VisualType::Bullet, VisualType::Bar, VisualType::Line, VisualType::Waterfall, VisualType::Column] {
            let d = data(k, &[Some(100.0e6), Some(30.0e6), Some(-20.0e6), Some(110.0e6)]);
            assert!(applies(&d), "{k:?}");
            let l = lay(&d);
            assert!(l.message.is_none(), "{k:?}: {:?}", l.message);
            assert!(!l.marks.is_empty(), "{k:?}");
        }
    }

    #[test]
    fn highlight_dims_the_others_and_a_series_falls_back() {
        let mut d = data(VisualType::Column, &[Some(1.0), Some(2.0)]);
        d.spec.highlight = Some("Region 1".into());
        assert_eq!(item_colour(&d, "Region 0", 0, false, &d.spec.colour_map.clone()), rgb(p::DIM_LIGHT));
        assert_eq!(item_colour(&d, "Region 1", 1, false, &d.spec.colour_map.clone()), rgb(p::TEAL[1]));
        d.spec.series = Some("Segment".into());
        assert!(!applies(&d));
        d.spec.series = None;
        d.spec.style = None;
        assert!(!applies(&d));
    }
}
