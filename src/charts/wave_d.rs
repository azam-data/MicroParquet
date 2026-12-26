//! Wave D: Spine, Surplus and Deficit, Lollipop, Bump, Dot Plot, Dot Strip, Beeswarm, Fan Chart, Marimekko, Arc and Flow Map.
//!
//! One drawing (`layout_wave_d`) serves the screen, the dashboard, the report, slides, PDF and HTML. The numbers come from
//! `wave_d_data`; nothing here works out more than where they go.

use crate::charts::axis::nice_ticks;
use crate::charts::layout::{ChartLayout, Crosshair, Face, LText, Mark, MarkKind, PanelLayout, Prim, Role};
use crate::charts::maps::projection;
use crate::charts::spec::ChartKind;
use crate::charts::wave_a::{self, drawing_palette, fit_label, mix, num};
use crate::design::Rgb;
use egui::{pos2, vec2, Color32, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::hash::{Hash, Hasher};

/// The dots of one place on a Dot Strip: the lowest and highest value there, and how many rows they are.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StripDot {
    pub lowest: f64,
    pub highest: f64,
    pub rows: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwarmDot {
    pub name: String,
    pub value: f64,
    pub size: Option<f64>,
}

/// An arrow between two places (indexes into the map's `places`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flow {
    pub from: usize,
    pub to: usize,
    pub value: f64,
}

/// One outline of the map, `(lon, lat)`, with its fill as triangles.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlowShape {
    pub ring: Vec<(f64, f64)>,
    pub fill: Vec<[usize; 3]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FormD {
    /// Each category's two parts, back to back.
    Spine { left: String, right: String, items: Vec<(String, f64, f64)> },
    /// A line filled down (or up) to its base: zero, or the column named `base_label`.
    Surplus { base_label: String, periods: Vec<String>, at: Vec<f64>, value: Vec<Option<f64>>, base: Vec<Option<f64>> },
    Lollipop { items: Vec<(String, f64)> },
    /// The rank and the value of each line in each period.
    Bump { periods: Vec<String>, lines: Vec<(String, Vec<Option<(usize, f64)>>)> },
    /// Two dots a category; `range` when they are its lowest and highest row.
    DotPlot { first: String, second: String, range: bool, items: Vec<(String, f64, f64)> },
    Strip { lines: Vec<(String, Vec<StripDot>)> },
    Beeswarm { size_label: String, dots: Vec<SwarmDot> },
    /// Months: the actual ones, then the forecast with [80% low, 80% high, 95% low, 95% high].
    Fan { periods: Vec<String>, actual: Vec<f64>, point: Vec<f64>, bands: Vec<[f64; 4]> },
    Marimekko { parts: Vec<String>, columns: Vec<(String, Vec<f64>)> },
    /// Name, value and dots.
    Arc { items: Vec<(String, f64, usize)> },
    FlowMap { map: String, bbox: (f64, f64, f64, f64), shapes: Vec<FlowShape>, places: Vec<(String, (f64, f64))>, flows: Vec<Flow> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WaveDChart {
    pub title: String,
    pub value_label: String,
    /// "%" for a rate, else empty.
    pub unit: String,
    pub form: FormD,
    /// Tells two charts apart without reading all their numbers again: a drawing is kept until one of them changes.
    key: u64,
}

impl WaveDChart {
    pub fn new(value_label: String, unit: String, form: FormD) -> WaveDChart {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        format!("{value_label}|{unit}|{form:?}").hash(&mut h);
        WaveDChart { title: String::new(), value_label, unit, form, key: h.finish() }
    }
}

// ------------------------------------------------------------------------------------------------ sizes

const TITLE_PT: f32 = 14.0;
const TEXT_PT: f32 = 10.0;
const EDGE: f32 = 12.0;
/// A label's average character, in ems.
const CHAR_EM: f32 = 0.5;
/// A text's height, in ems.
const LINE_EM: f32 = 1.3;
/// The most of the width that category names take.
const NAMES_SHARE: f32 = 0.28;
/// The lines of a Bump chart with a colour of their own.
const BUMP_COLOURS: usize = 6;
/// The least height of a row that has a name or a value written on it.
const ROW_TEXT_H: f32 = 11.0;

fn text_w(s: &str) -> f32 {
    s.chars().count() as f32 * TEXT_PT * CHAR_EM
}

fn c32(c: Rgb) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

// ------------------------------------------------------------------------------------------------ numbers

/// How a chart writes its amounts: Crore in the banking edition, K, M and B in the other; small amounts and rates as they are.
#[derive(Clone, Copy)]
struct Scale {
    divisor: f64,
    suffix: &'static str,
}

impl Scale {
    fn of(values: impl Iterator<Item = f64>, unit: &str) -> Scale {
        use crate::numfmt::{chart_suffix, Unit};
        if unit == "%" {
            return Scale { divisor: 1.0, suffix: "%" };
        }
        let most = values.filter(|v| v.is_finite()).map(f64::abs).fold(0.0, f64::max);
        let steps: &[(f64, Unit)] = if crate::edition::HAS_BANKING { &[(1e7, Unit::Cr)] } else { &[(1e9, Unit::B), (1e6, Unit::M), (1e4, Unit::K)] };
        let u = steps.iter().find(|s| most >= s.0).map(|s| s.1).unwrap_or(Unit::Plain);
        Scale { divisor: u.divisor(), suffix: chart_suffix(u.divisor()) }
    }

    /// A value beside its mark: three figures, more for a large number.
    fn label(&self, v: f64) -> String {
        let x = v / self.divisor;
        let d = if x == x.trunc() && self.divisor == 1.0 { 0 } else if x.abs() >= 100.0 { 0 } else if x.abs() >= 10.0 { 1 } else { crate::numfmt::label_decimals([x], 2) };
        format!("{}{}", crate::models::format_with_commas(x, d), self.suffix)
    }

    /// The labels of an axis, each true to its line.
    fn ticks(&self, ticks: &[f64]) -> Vec<String> {
        let scaled: Vec<f64> = ticks.iter().map(|t| t / self.divisor).collect();
        let d = crate::numfmt::true_tick_decimals(&scaled);
        scaled.iter().map(|t| format!("{}{}", crate::models::format_with_commas(*t, d), self.suffix)).collect()
    }
}

// ------------------------------------------------------------------------------------------------ the pen

struct Pen<'a> {
    out: ChartLayout,
    c: &'a WaveDChart,
    /// What is left of the space under the title and the legend.
    body: Rect,
    ink: Color32,
    muted: Color32,
    grid: Color32,
    surface: Rgb,
    grey: Rgb,
    bad: Rgb,
    series: [Rgb; 8],
}

impl Pen<'_> {
    fn text(&mut self, role: Role, s: &str, x: f32, y: f32, face: Face, colour: Color32) {
        if !s.is_empty() {
            let rect = Rect::from_min_size(pos2(x, y), vec2(text_w(s), TEXT_PT * LINE_EM));
            self.out.texts.push(LText { text: s.to_string(), rect, pt: TEXT_PT, face, colour, role, angle: 0.0 });
        }
    }

    /// A text with its middle at `x`, inside the chart.
    fn centred(&mut self, role: Role, s: &str, x: f32, y: f32, colour: Color32) {
        let w = text_w(s);
        let x = (x - w / 2.0).min(self.out.rect.right() - 4.0 - w).max(self.out.rect.left() + 4.0);
        self.text(role, s, x, y, Face::Regular, colour);
    }

    fn line(&mut self, a: Pos2, b: Pos2, w: f32, col: Color32) {
        self.out.prims.push(Prim::Line { a, b, w, col });
    }

    fn dashed(&mut self, a: Pos2, b: Pos2, w: f32, col: Color32) {
        let (d, len) = ((b - a).normalized(), (b - a).length());
        let mut at = 0.0;
        while at < len {
            self.line(a + d * at, a + d * (at + 4.0).min(len), w, col);
            at += 7.0;
        }
    }

    fn rect(&mut self, rect: Rect, fill: Color32, round: [f32; 4]) {
        self.out.prims.push(Prim::Rect { rect, fill, round });
    }

    fn dot(&mut self, c: Pos2, r: f32, fill: Color32) {
        let ring = Some((1.0, c32(self.surface)));
        self.out.prims.push(Prim::Circle { c, r, fill, ring });
    }

    fn mark(&mut self, rect: Rect, kind: MarkKind, series: usize, category: usize, value: f64, tip: String) {
        self.out.marks.push(Mark { rect, kind, panel: 0, series, category, value: Some(value), tip: super::tokens::tidy(&tip), slice: None });
    }

    fn colour(&self, i: usize) -> Color32 {
        c32(self.series[i % self.series.len()])
    }

    /// A lighter shade of a colour, for a fill.
    fn soft(&self, c: Rgb, share: f32) -> Color32 {
        mix(c, self.surface, share)
    }

    /// Ink or white, whichever reads better on `fill`.
    fn on(&self, fill: Color32) -> Color32 {
        let lum = |c: Color32| 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
        if lum(fill) > 150.0 { Color32::from_rgb(0x1f, 0x29, 0x37) } else { Color32::WHITE }
    }

    /// The names of the colours in one or two lines under the title.
    fn legend(&mut self, items: &[(String, Color32)]) {
        let (mut x, mut y) = (self.body.left(), self.body.top());
        let line = TEXT_PT * LINE_EM + 4.0;
        for (name, col) in items {
            let name = fit_label(name, self.body.width() * 0.4, TEXT_PT);
            let w = 14.0 + text_w(&name) + 14.0;
            if x + w > self.body.right() && x > self.body.left() {
                (x, y) = (self.body.left(), y + line);
            }
            self.rect(Rect::from_min_size(pos2(x, y + 2.0), vec2(9.0, 9.0)), *col, [2.0; 4]);
            self.text(Role::Legend, &name, x + 14.0, y, Face::Regular, self.muted);
            x += w;
        }
        self.body.min.y = y + line + 4.0;
    }

    /// The value axis along the foot, with its gridlines: where a value is, and the plot.
    fn foot_axis(&mut self, left: f32, right: f32, lo: f64, hi: f64, scale: Scale) -> (Rect, impl Fn(f64) -> f32) {
        let plot = Rect::from_min_max(pos2(self.body.left() + left, self.body.top()), pos2(self.body.right() - right, self.body.bottom() - TEXT_PT * LINE_EM - 6.0));
        let (ticks, _) = nice_ticks(lo, hi, ((plot.width() / 80.0) as usize).clamp(2, 7));
        let (a, b) = (ticks[0], ticks[ticks.len() - 1]);
        let (x0, w) = (plot.left(), plot.width());
        let x = move |v: f64| x0 + ((v - a) / (b - a)) as f32 * w;
        for (t, s) in ticks.iter().zip(scale.ticks(&ticks)) {
            let col = if *t == 0.0 { self.muted } else { self.grid };
            self.line(pos2(x(*t), plot.top()), pos2(x(*t), plot.bottom()), 1.0, col);
            self.centred(Role::Tick, &s, x(*t), plot.bottom() + 5.0, self.muted);
        }
        (plot, x)
    }

    /// The value axis along the left, with its gridlines.
    fn side_axis(&mut self, right: f32, lo: f64, hi: f64, scale: Scale) -> (Rect, impl Fn(f64) -> f32) {
        let foot = self.body.bottom() - TEXT_PT * LINE_EM - 6.0;
        let (ticks, _) = nice_ticks(lo, hi, (((foot - self.body.top()) / 45.0) as usize).clamp(2, 7));
        let shown = scale.ticks(&ticks);
        let wide = shown.iter().map(|s| text_w(s)).fold(0.0, f32::max);
        let plot = Rect::from_min_max(pos2(self.body.left() + wide + 8.0, self.body.top() + 6.0), pos2(self.body.right() - right, foot));
        let (a, b) = (ticks[0], ticks[ticks.len() - 1]);
        let (y0, h) = (plot.bottom(), plot.height());
        let y = move |v: f64| y0 - ((v - a) / (b - a)) as f32 * h;
        for (t, s) in ticks.iter().zip(shown) {
            self.line(pos2(plot.left(), y(*t)), pos2(plot.right(), y(*t)), 1.0, if *t == 0.0 { self.muted } else { self.grid });
            self.text(Role::Tick, &s, plot.left() - 8.0 - text_w(&s), y(*t) - 6.5, Face::Regular, self.muted);
        }
        self.out.panels.push(PanelLayout { kind: ChartKind::Line, title: String::new(), plot, lo: a, hi: b, horizontal: false, ticks: ticks.iter().map(|t| (*t, y(*t))).collect() });
        (plot, y)
    }

    /// The periods under a plot, as many as fit; the last one always.
    fn periods(&mut self, names: &[String], xs: &[f32], y: f32) {
        let mut free = self.out.rect.right();
        for (name, x) in names.iter().zip(xs).rev() {
            let w = text_w(name);
            if x + w / 2.0 <= free && x - w / 2.0 >= self.out.rect.left() || free == self.out.rect.right() {
                self.centred(Role::Category, name, *x, y, self.muted);
                free = x - w / 2.0 - 12.0;
            }
        }
    }

    /// The names of the rows on the left: the width they take.
    fn names_w<'s>(&self, names: impl Iterator<Item = &'s str>) -> f32 {
        names.map(|n| wave_a::text_w(n, TEXT_PT)).fold(0.0, f32::max).min(self.body.width() * NAMES_SHARE) + 8.0
    }

    /// A row's name, right against the plot; left out when the rows are too low for a line of text.
    fn row_name(&mut self, name: &str, plot: Rect, y: f32, row: f32, w: f32) {
        if row >= ROW_TEXT_H {
            let s = fit_label(name, w - 4.0, TEXT_PT);
            self.text(Role::Category, &s, plot.left() - 8.0 - text_w(&s), y - 6.5, Face::Regular, self.ink);
        }
    }
}

// ------------------------------------------------------------------------------------------------ the drawing

type CacheKey = (u64, String, [u32; 4], bool, u64);

thread_local! {
    /// The last drawings: a page is drawn on every frame, and placing hundreds of dots or a map's outlines takes longer than that.
    static DRAWN: RefCell<Vec<(CacheKey, ChartLayout)>> = const { RefCell::new(Vec::new()) };
}
const KEPT: usize = 24;

/// Draws the chart in `rect`; an empty title takes no space.
pub fn layout_wave_d(chart: &WaveDChart, rect: Rect, dark: bool) -> ChartLayout {
    let pal = drawing_palette(dark);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{:?}{:?}{:?}", pal.data.series, pal.surfaces.surface, pal.text.primary).hash(&mut h);
    let key: CacheKey = (chart.key, chart.title.clone(), [rect.min.x, rect.min.y, rect.max.x, rect.max.y].map(f32::to_bits), dark, h.finish());
    if let Some(l) = DRAWN.with(|d| d.borrow().iter().find(|x| x.0 == key).map(|x| x.1.clone())) {
        return l;
    }
    let mut pen = Pen {
        out: ChartLayout::blank(rect, c32(pal.surfaces.surface)),
        c: chart,
        body: rect.shrink(EDGE),
        ink: c32(pal.text.primary),
        muted: c32(pal.text.secondary),
        grid: mix(pal.lines.border_subtle, pal.surfaces.surface, 0.6),
        surface: pal.surfaces.surface,
        grey: pal.text.tertiary,
        bad: pal.status.bad.fg,
        series: pal.data.series,
    };
    pen.out.dark = dark;
    if !chart.title.is_empty() {
        let r = Rect::from_min_size(pen.body.min, vec2(chart.title.chars().count() as f32 * TITLE_PT * CHAR_EM, TITLE_PT * LINE_EM));
        pen.out.texts.push(LText { text: chart.title.clone(), rect: r, pt: TITLE_PT, face: Face::Semibold, colour: pen.ink, role: Role::Title, angle: 0.0 });
        pen.out.title = Some(r);
        pen.body.min.y += TITLE_PT * LINE_EM + 8.0;
    }
    if pen.body.width() >= 80.0 && pen.body.height() >= 60.0 {
        match &chart.form {
            FormD::Spine { left, right, items } => spine(&mut pen, left, right, items),
            FormD::Surplus { base_label, periods, at, value, base } => surplus(&mut pen, base_label, periods, at, value, base),
            FormD::Lollipop { items } => lollipop(&mut pen, items),
            FormD::Bump { periods, lines } => bump(&mut pen, periods, lines),
            FormD::DotPlot { first, second, items, .. } => dot_plot(&mut pen, first, second, items),
            FormD::Strip { lines } => strip(&mut pen, lines),
            FormD::Beeswarm { size_label, dots } => beeswarm(&mut pen, size_label, dots),
            FormD::Fan { periods, actual, point, bands } => fan(&mut pen, periods, actual, point, bands),
            FormD::Marimekko { parts, columns } => marimekko(&mut pen, parts, columns),
            FormD::Arc { items } => arc(&mut pen, items),
            FormD::FlowMap { bbox, shapes, places, flows, .. } => flow_map(&mut pen, *bbox, shapes, places, flows),
        }
    }
    let l = pen.out;
    DRAWN.with(|d| {
        let mut d = d.borrow_mut();
        if d.len() >= KEPT {
            d.remove(0);
        }
        d.push((key, l.clone()));
    });
    l
}

fn full(c: &WaveDChart, v: f64) -> String {
    format!("{}{}", num(v), c.unit)
}

/// The height of a row, and the middle of row `i`.
fn rows_of(plot: Rect, n: usize) -> (f32, impl Fn(usize) -> f32) {
    let h = plot.height() / n.max(1) as f32;
    (h, move |i: usize| plot.top() + h * (i as f32 + 0.5))
}

fn is_other(name: &str) -> bool {
    name == super::extended_data::OTHER || name.starts_with("Other (")
}

fn spine(p: &mut Pen, left: &str, right: &str, items: &[(String, f64, f64)]) {
    let (a, b) = (p.colour(0), p.colour(1));
    p.legend(&[(left.to_string(), a), (right.to_string(), b)]);
    let scale = Scale::of(items.iter().flat_map(|i| [i.1, i.2]), &p.c.unit);
    let most = items.iter().flat_map(|i| [i.1, i.2]).fold(0.0, f64::max).max(1e-9);
    let names = p.names_w(items.iter().map(|i| i.0.as_str()));
    let label = items.iter().flat_map(|i| [i.1, i.2]).map(|v| text_w(&scale.label(v))).fold(0.0, f32::max) + 6.0;
    let plot = Rect::from_min_max(pos2(p.body.left() + names, p.body.top()), p.body.max);
    let mid = plot.center().x;
    let reach = (plot.width() / 2.0 - label).max(10.0);
    let (row, y) = rows_of(plot, items.len());
    let bar = (row * 0.72).min(26.0);
    for (i, (name, l, r)) in items.iter().enumerate() {
        p.row_name(name, plot, y(i), row, names);
        for (side, v, col, who) in [(-1.0_f32, *l, a, left), (1.0, *r, b, right)] {
            let w = (v / most) as f32 * reach;
            let end = mid + side * w;
            let rect = Rect::from_two_pos(pos2(mid + side, y(i) - bar / 2.0), pos2(end + side, y(i) + bar / 2.0));
            if v > 0.0 {
                p.rect(rect, col, if side < 0.0 { [2.0, 0.0, 2.0, 0.0] } else { [0.0, 2.0, 0.0, 2.0] });
            }
            if row >= ROW_TEXT_H {
                let s = scale.label(v);
                let x = if side < 0.0 { end - 5.0 - text_w(&s) } else { end + 5.0 };
                p.text(Role::Label, &s, x, y(i) - 6.5, Face::Regular, p.muted);
            }
            let share = if l + r > 0.0 { v / (l + r) * 100.0 } else { 0.0 };
            p.mark(rect, MarkKind::Bar, usize::from(side > 0.0), i, v, format!("{name}\n{who}: {} ({}%)", full(p.c, v), num(share)));
        }
    }
}

/// The area between two lines over one step, split where they cross: `(above, below)` as triangles.
fn between(a: (f32, f32, f32), b: (f32, f32, f32)) -> (Vec<[Pos2; 3]>, Vec<[Pos2; 3]>) {
    // each end is (x, y of the value, y of the base); up is a smaller y
    let (da, db) = (a.2 - a.1, b.2 - b.1);
    let quad = |a: (f32, f32, f32), b: (f32, f32, f32)| vec![[pos2(a.0, a.1), pos2(b.0, b.1), pos2(b.0, b.2)], [pos2(a.0, a.1), pos2(b.0, b.2), pos2(a.0, a.2)]];
    if da >= 0.0 && db >= 0.0 {
        return (quad(a, b), Vec::new());
    }
    if da <= 0.0 && db <= 0.0 {
        return (Vec::new(), quad(a, b));
    }
    let t = da / (da - db);
    let m = pos2(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    let first = vec![[pos2(a.0, a.1), m, pos2(a.0, a.2)]];
    let second = vec![[m, pos2(b.0, b.1), pos2(b.0, b.2)]];
    if da > 0.0 { (first, second) } else { (second, first) }
}

fn surplus(p: &mut Pen, base_label: &str, periods: &[String], at: &[f64], value: &[Option<f64>], base: &[Option<f64>]) {
    let (up, down) = (p.series[0], p.bad);
    let (fill_up, fill_down) = (p.soft(up, 0.45), p.soft(down, 0.45));
    let zero = base_label.is_empty();
    if zero {
        p.legend(&[("Surplus".to_string(), fill_up), ("Deficit".to_string(), fill_down)]);
    } else {
        p.legend(&[(p.c.value_label.clone(), p.ink), (base_label.to_string(), c32(p.grey)), (format!("Above {base_label}"), fill_up), (format!("Below {base_label}"), fill_down)]);
    }
    let all = || value.iter().chain(base).flatten().copied();
    let scale = Scale::of(all(), &p.c.unit);
    let (plot, y) = p.side_axis(10.0, all().fold(f64::INFINITY, f64::min), all().fold(f64::NEG_INFINITY, f64::max), scale);
    let xs: Vec<f32> = at.iter().map(|a| plot.left() + *a as f32 * plot.width()).collect();
    let point = |i: usize| value[i].zip(base[i]).map(|(v, b)| (xs[i], y(v), y(b)));
    let (mut above, mut below) = (Vec::new(), Vec::new());
    for i in 1..periods.len() {
        if let (Some(a), Some(b)) = (point(i - 1), point(i)) {
            let (u, d) = between(a, b);
            above.extend(u);
            below.extend(d);
        }
    }
    p.out.prims.push(Prim::Tris { tris: above, fill: fill_up });
    p.out.prims.push(Prim::Tris { tris: below, fill: fill_down });
    let (ink, grey) = (p.ink, c32(p.grey));
    let mut draw = |list: &[Option<f64>], w: f32, col: Color32| {
        for i in 0..list.len() {
            let Some(v) = list[i] else { continue };
            let next = list.get(i + 1).copied().flatten();
            match next {
                Some(n) => p.line(pos2(xs[i], y(v)), pos2(xs[i + 1], y(n)), w, col),
                // a period between two gaps is a dot
                None if i == 0 || list[i - 1].is_none() => p.dot(pos2(xs[i], y(v)), 2.5, col),
                None => {}
            }
        }
    };
    if !zero {
        draw(base, 1.5, grey);
    }
    draw(value, 2.0, ink);
    p.periods(periods, &xs, plot.bottom() + 5.0);
    for i in 0..periods.len() {
        let mut tip = periods[i].clone();
        if let Some(v) = value[i] {
            tip.push_str(&format!("\n{}: {}", p.c.value_label, full(p.c, v)));
        }
        if let (false, Some(b)) = (zero, base[i]) {
            tip.push_str(&format!("\n{base_label}: {}", full(p.c, b)));
        }
        if let (false, Some(v), Some(b)) = (zero, value[i], base[i]) {
            tip.push_str(&format!("\nDifference: {}", full(p.c, v - b)));
        }
        p.out.crosshairs.push(Crosshair { x: xs[i], y0: plot.top(), y1: plot.bottom(), panel: 0, category: i, tip });
    }
}

fn lollipop(p: &mut Pen, items: &[(String, f64)]) {
    let scale = Scale::of(items.iter().map(|i| i.1), &p.c.unit);
    let (lo, hi) = items.iter().fold((0.0_f64, 0.0_f64), |(a, b), i| (a.min(i.1), b.max(i.1)));
    let names = p.names_w(items.iter().map(|i| i.0.as_str()));
    let label = items.iter().map(|i| text_w(&scale.label(i.1))).fold(0.0, f32::max) + 14.0;
    let (plot, x) = p.foot_axis(names, label, lo, hi, scale);
    let (row, y) = rows_of(plot, items.len());
    let r = (row * 0.28).clamp(2.0, 7.0);
    for (i, (name, v)) in items.iter().enumerate() {
        let col = if is_other(name) { c32(p.grey) } else { p.colour(0) };
        p.row_name(name, plot, y(i), row, names);
        p.line(pos2(x(0.0), y(i)), pos2(x(*v), y(i)), (r * 0.45).clamp(1.0, 3.0), col);
        p.dot(pos2(x(*v), y(i)), r, col);
        if row >= ROW_TEXT_H {
            let s = scale.label(*v);
            let at = if *v < 0.0 { x(*v) - r - 5.0 - text_w(&s) } else { x(*v) + r + 5.0 };
            p.text(Role::Label, &s, at, y(i) - 6.5, Face::Regular, p.muted);
        }
        let tip = format!("{name}\n{}: {}", p.c.value_label, full(p.c, *v));
        p.mark(Rect::from_center_size(pos2(x(*v), y(i)), Vec2::splat(r * 2.0)), MarkKind::Point, 0, i, *v, tip);
    }
}

/// The first lines have a colour each, the rest are one grey: no two coloured lines look alike.
fn bump_colour(p: &Pen, i: usize) -> Color32 {
    if i < BUMP_COLOURS { p.colour(i) } else { p.soft(p.grey, 0.75) }
}

fn bump(p: &mut Pen, periods: &[String], lines: &[(String, Vec<Option<(usize, f64)>>)]) {
    let deepest = lines.iter().flat_map(|l| l.1.iter().flatten()).map(|x| x.0).max().unwrap_or(1);
    let names = p.names_w(lines.iter().map(|l| l.0.as_str())) + 6.0;
    let left = text_w(&deepest.to_string()) + 16.0;
    let plot = Rect::from_min_max(p.body.min + vec2(left, 10.0), p.body.max - vec2(names + 8.0, TEXT_PT * LINE_EM + 14.0));
    let gap = plot.height() / (deepest.max(2) - 1) as f32;
    let y = |rank: usize| if deepest == 1 { plot.center().y } else { plot.top() + (rank - 1) as f32 * gap };
    let xs: Vec<f32> = (0..periods.len()).map(|i| plot.left() + i as f32 / (periods.len() - 1).max(1) as f32 * plot.width()).collect();
    let step = xs.get(1).map(|x| x - xs[0]).unwrap_or(0.0);
    let every = (ROW_TEXT_H / gap).ceil().max(1.0) as usize;
    for rank in (1..=deepest).filter(|r| (r - 1) % every == 0) {
        let s = rank.to_string();
        p.line(pos2(plot.left(), y(rank)), pos2(plot.right(), y(rank)), 1.0, p.grid);
        p.text(Role::Tick, &s, plot.left() - 14.0 - text_w(&s), y(rank) - 6.5, Face::Regular, p.muted);
    }
    let r = (gap * 0.3).min(step * 0.2).clamp(1.5, 6.0);
    let mut taken: Vec<f32> = Vec::new();
    // the first line is drawn last, on top of the others
    for (i, (name, ranks)) in lines.iter().enumerate().rev() {
        let col = bump_colour(p, i);
        for k in 1..ranks.len() {
            if let (Some(a), Some(b)) = (ranks[k - 1], ranks[k]) {
                let (a, b) = (pos2(xs[k - 1], y(a.0)), pos2(xs[k], y(b.0)));
                // an S between two ranks, flat at both ends
                let n = if a.y == b.y || step < 6.0 { 1 } else { 14 };
                let mut from = a;
                for s in 1..=n {
                    let t = s as f32 / n as f32;
                    let to = pos2(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t * t * (3.0 - 2.0 * t));
                    p.line(from, to, 2.5, col);
                    from = to;
                }
            }
        }
        for (k, x) in ranks.iter().enumerate() {
            let Some((rank, v)) = x else { continue };
            p.dot(pos2(xs[k], y(*rank)), r, col);
            let tip = format!("{name}\n{}: rank {rank}\n{}: {}", periods[k], p.c.value_label, full(p.c, *v));
            p.mark(Rect::from_center_size(pos2(xs[k], y(*rank)), Vec2::splat(r * 2.0)), MarkKind::Point, i, k, *v, tip);
        }
    }
    for (i, (name, ranks)) in lines.iter().enumerate() {
        // a name stands beside the end of its line, where there is room for it
        let Some((k, (rank, _))) = ranks.iter().enumerate().rev().find_map(|(k, x)| x.map(|x| (k, x))) else { continue };
        let at = y(rank);
        if k + 1 == ranks.len() && taken.iter().all(|t| (t - at).abs() >= ROW_TEXT_H) {
            taken.push(at);
            let col = if i < BUMP_COLOURS { p.colour(i) } else { p.muted };
            p.text(Role::Direct, &fit_label(name, names - 4.0, TEXT_PT), plot.right() + r + 6.0, at - 6.5, Face::Semibold, col);
        }
    }
    p.periods(periods, &xs, plot.bottom() + 12.0);
}

fn dot_plot(p: &mut Pen, first: &str, second: &str, items: &[(String, f64, f64)]) {
    let (a, b) = (p.colour(0), p.colour(1));
    p.legend(&[(first.to_string(), a), (second.to_string(), b)]);
    let all = || items.iter().flat_map(|i| [i.1, i.2]);
    let scale = Scale::of(all(), &p.c.unit);
    let names = p.names_w(items.iter().map(|i| i.0.as_str()));
    let (plot, x) = p.foot_axis(names, 14.0, all().fold(f64::INFINITY, f64::min), all().fold(f64::NEG_INFINITY, f64::max), scale);
    let (row, y) = rows_of(plot, items.len());
    let r = (row * 0.26).clamp(2.0, 6.5);
    let link = p.soft(p.grey, 0.55);
    for (i, (name, v1, v2)) in items.iter().enumerate() {
        p.row_name(name, plot, y(i), row, names);
        p.line(pos2(x(*v1), y(i)), pos2(x(*v2), y(i)), (r * 0.5).max(1.5), link);
        for (s, v, col) in [(0, *v1, a), (1, *v2, b)] {
            p.dot(pos2(x(v), y(i)), r, col);
            let tip = format!("{name}\n{first}: {}\n{second}: {}\nDifference: {}", full(p.c, *v1), full(p.c, *v2), full(p.c, v2 - v1));
            p.mark(Rect::from_center_size(pos2(x(v), y(i)), Vec2::splat(r * 2.0)), MarkKind::Point, s, i, v, tip);
        }
    }
}

fn strip(p: &mut Pen, lines: &[(String, Vec<StripDot>)]) {
    let all = || lines.iter().flat_map(|l| l.1.iter()).flat_map(|d| [d.lowest, d.highest]);
    let scale = Scale::of(all(), &p.c.unit);
    let names = p.names_w(lines.iter().map(|l| l.0.as_str()));
    let (plot, x) = p.foot_axis(names, 14.0, all().fold(f64::INFINITY, f64::min), all().fold(f64::NEG_INFINITY, f64::max), scale);
    let (row, y) = rows_of(plot, lines.len());
    let r = (row * 0.3).clamp(1.5, 4.5);
    let most = lines.iter().flat_map(|l| l.1.iter()).map(|d| d.rows).max().unwrap_or(1) as f32;
    for (i, (name, dots)) in lines.iter().enumerate() {
        p.row_name(name, plot, y(i), row, names);
        p.line(pos2(plot.left(), y(i)), pos2(plot.right(), y(i)), 1.0, p.grid);
        for (k, d) in dots.iter().enumerate() {
            let share = if most > 1.0 { 0.45 + 0.55 * (d.rows as f32).ln() / most.ln() } else { 0.75 };
            let c = pos2(x((d.lowest + d.highest) / 2.0), y(i));
            p.out.prims.push(Prim::Circle { c, r, fill: p.soft(p.series[0], share), ring: None });
            let v = if d.lowest == d.highest { full(p.c, d.lowest) } else { format!("{} to {}", full(p.c, d.lowest), full(p.c, d.highest)) };
            let rows = if d.rows == 1 { "1 row".to_string() } else { format!("{} rows", num(d.rows as f64)) };
            p.mark(Rect::from_center_size(c, Vec2::splat(r * 2.0)), MarkKind::Point, i, k, d.lowest, format!("{name}\n{}: {v}\n{rows}", p.c.value_label));
        }
    }
}

/// Places dots beside each other so that none overlap: how far each goes from the middle line. `xr` is (x, radius).
fn swarm(xr: &[(f32, f32)]) -> Vec<f32> {
    let mut off = vec![0.0_f32; xr.len()];
    let gap = 1.5;
    for i in 0..xr.len() {
        let (x, r) = xr[i];
        let near: Vec<usize> = (0..i).filter(|j| (xr[*j].0 - x).abs() < r + xr[*j].1 + gap).collect();
        let clear = |y: f32| near.iter().all(|j| { let d = r + xr[*j].1 + gap; (xr[*j].0 - x).powi(2) + (off[*j] - y).powi(2) >= d * d - 0.05 });
        let mut spots = vec![0.0_f32];
        for j in &near {
            let d = r + xr[*j].1 + gap;
            let dy = (d * d - (xr[*j].0 - x).powi(2)).max(0.0).sqrt();
            spots.extend([off[*j] + dy, off[*j] - dy]);
        }
        spots.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        off[i] = spots.into_iter().find(|y| clear(*y)).unwrap_or(0.0);
    }
    off
}

fn beeswarm(p: &mut Pen, size_label: &str, dots: &[SwarmDot]) {
    let all = || dots.iter().map(|d| d.value);
    let scale = Scale::of(all(), &p.c.unit);
    let (plot, x) = p.foot_axis(16.0, 16.0, all().fold(f64::INFINITY, f64::min), all().fold(f64::NEG_INFINITY, f64::max), scale);
    let most = dots.iter().filter_map(|d| d.size).fold(0.0, f64::max);
    let sized = most > 0.0;
    let mut r = if sized { (plot.height() * 0.2).min(36.0) } else { 9.0 };
    let radius = |d: &SwarmDot, r: f32| if sized { ((d.size.unwrap_or(0.0) / most).sqrt() as f32 * r).max(1.5) } else { r };
    // dots get smaller until the swarm fits the height
    let (xr, off) = loop {
        let xr: Vec<(f32, f32)> = dots.iter().map(|d| (x(d.value), radius(d, r))).collect();
        let off = swarm(&xr);
        let tall = xr.iter().zip(&off).map(|(d, o)| o.abs() + d.1).fold(0.0, f32::max);
        if tall <= plot.height() / 2.0 || r < 1.6 {
            break (xr, off);
        }
        r *= 0.85;
    };
    let fill = p.soft(p.series[0], 0.82);
    for (i, d) in dots.iter().enumerate() {
        let (c, r) = (pos2(xr[i].0, plot.center().y + off[i]), xr[i].1);
        p.dot(c, r, fill);
        if text_w(&d.name) <= r * 1.8 {
            let ink = p.on(fill);
            p.centred(Role::Label, &d.name, c.x, c.y - 6.5, ink);
        }
        let mut tip = format!("{}\n{}: {}", d.name, p.c.value_label, full(p.c, d.value));
        if let Some(s) = d.size {
            tip.push_str(&format!("\n{size_label}: {}", num(s)));
        }
        p.mark(Rect::from_center_size(c, Vec2::splat(r * 2.0)), MarkKind::Point, 0, i, d.value, tip);
    }
}

fn fan(p: &mut Pen, periods: &[String], actual: &[f64], point: &[f64], bands: &[[f64; 4]]) {
    let base = p.series[0];
    let (wide, near) = (p.soft(base, 0.18), p.soft(base, 0.38));
    p.legend(&[("Actual".to_string(), p.ink), ("Forecast".to_string(), c32(base)), ("80% range".to_string(), near), ("95% range".to_string(), wide)]);
    let all = || actual.iter().chain(point).copied().chain(bands.iter().flatten().copied());
    let scale = Scale::of(all(), &p.c.unit);
    let (plot, y) = p.side_axis(12.0, all().fold(f64::INFINITY, f64::min), all().fold(f64::NEG_INFINITY, f64::max), scale);
    let n = periods.len();
    let xs: Vec<f32> = (0..n).map(|i| plot.left() + i as f32 / (n - 1).max(1) as f32 * plot.width()).collect();
    let now = actual.len() - 1;
    let start = pos2(xs[now], y(actual[now]));
    for (lo, hi, fill) in [(2, 3, wide), (0, 1, near)] {
        let mut tris = Vec::new();
        let (mut a, mut b) = (start, start);
        for (k, band) in bands.iter().enumerate() {
            let (c, d) = (pos2(xs[now + 1 + k], y(band[lo])), pos2(xs[now + 1 + k], y(band[hi])));
            tris.push([a, b, d]);
            tris.push([a, d, c]);
            (a, b) = (c, d);
        }
        p.out.prims.push(Prim::Tris { tris, fill });
    }
    p.dashed(pos2(xs[now], plot.top()), pos2(xs[now], plot.bottom()), 1.0, p.muted);
    for i in 1..=now {
        p.line(pos2(xs[i - 1], y(actual[i - 1])), pos2(xs[i], y(actual[i])), 2.0, p.ink);
    }
    let mut from = start;
    for (k, v) in point.iter().enumerate() {
        let to = pos2(xs[now + 1 + k], y(*v));
        p.dashed(from, to, 2.0, c32(base));
        from = to;
    }
    p.dot(start, 3.5, p.ink);
    p.periods(periods, &xs, plot.bottom() + 5.0);
    for i in 0..n {
        let tip = match i.checked_sub(actual.len()) {
            None => format!("{}\n{}: {}", periods[i], p.c.value_label, full(p.c, actual[i])),
            Some(k) => {
                let b = bands[k];
                format!("{} (estimate)\n{}: {}\n80%: {} to {}\n95%: {} to {}", periods[i], p.c.value_label, full(p.c, point[k]), full(p.c, b[0]), full(p.c, b[1]), full(p.c, b[2]), full(p.c, b[3]))
            }
        };
        p.out.crosshairs.push(Crosshair { x: xs[i], y0: plot.top(), y1: plot.bottom(), panel: 0, category: i, tip });
    }
}

fn part_colour(p: &Pen, i: usize, name: &str) -> Color32 {
    match i {
        _ if is_other(name) => p.soft(p.grey, 0.75),
        // the eighth colour of the palette is too near the seventh
        7 => p.soft(p.series[0], 0.45),
        _ => p.colour(i),
    }
}

fn marimekko(p: &mut Pen, parts: &[String], columns: &[(String, Vec<f64>)]) {
    let legend: Vec<(String, Color32)> = parts.iter().enumerate().map(|(i, n)| (n.clone(), part_colour(p, i, n))).collect();
    p.legend(&legend);
    let total: f64 = columns.iter().flat_map(|c| &c.1).sum();
    let plot = Rect::from_min_max(p.body.min + vec2(text_w("100%") + 8.0, 2.0), p.body.max - vec2(0.0, 2.0 * TEXT_PT * LINE_EM + 6.0));
    for t in [0, 25, 50, 75, 100] {
        let (s, y) = (format!("{t}%"), plot.bottom() - t as f32 / 100.0 * plot.height());
        p.text(Role::Tick, &s, plot.left() - 8.0 - text_w(&s), y - 6.5, Face::Regular, p.muted);
    }
    let mut x = plot.left();
    for (i, (name, values)) in columns.iter().enumerate() {
        let sum: f64 = values.iter().sum();
        let w = (sum / total) as f32 * plot.width();
        let mut y = plot.bottom();
        for (j, v) in values.iter().enumerate().filter(|v| *v.1 > 0.0) {
            let h = (v / sum) as f32 * plot.height();
            let cell = Rect::from_min_max(pos2(x + 1.0, y - h + 1.0), pos2((x + w - 1.0).max(x + 1.5), y.max(y - h + 1.5)));
            let fill = part_colour(p, j, &parts[j]);
            p.rect(cell, fill, [0.0; 4]);
            let s = format!("{:.0}%", v / sum * 100.0);
            if h >= 14.0 && w >= text_w(&s) + 6.0 {
                let ink = p.on(fill);
                p.centred(Role::Cell, &s, cell.center().x, cell.center().y - 6.5, ink);
            }
            let tip = format!("{name} \u{b7} {}\n{}: {}\n{}% of {name}, {}% of the total", parts[j], p.c.value_label, full(p.c, *v), num(v / sum * 100.0), num(v / total * 100.0));
            p.mark(cell, MarkKind::Segment, j, i, *v, tip);
            y -= h;
        }
        // the column's name and its share of the total
        if w >= 24.0 {
            p.centred(Role::Category, &fit_label(name, w - 2.0, TEXT_PT), x + w / 2.0, plot.bottom() + 4.0, p.ink);
            p.centred(Role::Axis, &format!("{:.0}%", sum / total * 100.0), x + w / 2.0, plot.bottom() + 4.0 + TEXT_PT * LINE_EM, p.muted);
        }
        x += w;
    }
}

/// The places of `n` dots in half rings around (0, 0), from the left to the right, and a dot's radius; the outer ring's radius is 1.
fn seats(n: usize) -> (Vec<Vec2>, f32) {
    use std::f32::consts::PI;
    let inner = 0.42;
    for k in 2..60 {
        let gap = (1.0 - inner) / (k - 1) as f32;
        let rings: Vec<f32> = (0..k).map(|i| inner + gap * i as f32).collect();
        let room: Vec<usize> = rings.iter().map(|r| (PI * r / gap).floor() as usize + 1).collect();
        let all: usize = room.iter().sum();
        if all < n {
            continue;
        }
        // every ring gets its part of the dots, the ones left over going to the outer rings
        let mut per: Vec<usize> = room.iter().map(|c| c * n / all).collect();
        let mut left = n - per.iter().sum::<usize>();
        for i in (0..k).rev().cycle() {
            if left == 0 {
                break;
            }
            if per[i] < room[i] {
                per[i] += 1;
                left -= 1;
            }
        }
        let mut out: Vec<(f32, f32)> = Vec::with_capacity(n);
        for (r, m) in rings.iter().zip(per) {
            out.extend((0..m).map(|i| (if m > 1 { i as f32 / (m - 1) as f32 } else { 0.5 }, *r)));
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)));
        return (out.into_iter().map(|(f, r)| vec2(-(PI * f).cos() * r, -(PI * f).sin() * r)).collect(), gap * 0.42);
    }
    (Vec::new(), 0.0)
}

fn arc(p: &mut Pen, items: &[(String, f64, usize)]) {
    let total: f64 = items.iter().map(|i| i.1).sum();
    let scale = Scale::of(items.iter().map(|i| i.1), &p.c.unit);
    let line = |i: &(String, f64, usize)| format!("{} ({}%)", scale.label(i.1), num(i.1 / total * 100.0));
    // the list stands beside the arc in a wide space, else above it
    let beside = p.body.width() > p.body.height() * 1.7;
    let mut area = p.body;
    if beside {
        let w = (items.iter().map(|i| text_w(&i.0).max(text_w(&line(i)))).fold(0.0, f32::max) + 18.0).min(p.body.width() * 0.4);
        area.max.x -= w + 12.0;
        let row = (p.body.height() / items.len() as f32).min(TEXT_PT * LINE_EM * 2.0 + 8.0);
        let two = row >= TEXT_PT * LINE_EM * 2.0;
        let mut y = p.body.center().y - row * items.len() as f32 / 2.0;
        for (i, it) in items.iter().enumerate() {
            let x = area.right() + 12.0;
            let col = part_colour(p, i, &it.0);
            p.rect(Rect::from_min_size(pos2(x, y + 2.0), vec2(9.0, 9.0)), col, [4.5; 4]);
            p.text(Role::Legend, &fit_label(&it.0, w - 16.0, TEXT_PT), x + 14.0, y, Face::Semibold, p.ink);
            if two {
                p.text(Role::Label, &line(it), x + 14.0, y + TEXT_PT * LINE_EM, Face::Regular, p.muted);
            }
            y += row;
        }
    } else {
        let legend: Vec<(String, Color32)> = items.iter().enumerate().map(|(i, it)| (format!("{} {}%", it.0, num((it.1 / total * 1000.0).round() / 10.0)), part_colour(p, i, &it.0))).collect();
        p.legend(&legend);
        area = p.body;
    }
    let dots: usize = items.iter().map(|i| i.2).sum();
    let (spots, dot) = seats(dots);
    let edge = 1.0 + dot;
    let r = (area.width() / 2.0 / edge).min((area.height() - 6.0) / (edge + dot));
    let foot = pos2(area.center().x, area.center().y + r * edge / 2.0 - r * dot / 2.0);
    let mut owner = items.iter().enumerate().flat_map(|(i, it)| std::iter::repeat_n(i, it.2));
    for (k, s) in spots.iter().enumerate() {
        let Some(i) = owner.next() else { break };
        let c = foot + *s * r;
        p.out.prims.push(Prim::Circle { c, r: dot * r, fill: part_colour(p, i, &items[i].0), ring: None });
        let tip = format!("{}\n{}: {}\n{}% of the total", items[i].0, p.c.value_label, full(p.c, items[i].1), num(items[i].1 / total * 100.0));
        p.mark(Rect::from_center_size(c, Vec2::splat(dot * r * 2.0)), MarkKind::Point, i, k, items[i].1, tip);
    }
    let s = scale.label(total);
    let pt = (r * 0.2).clamp(TEXT_PT, 26.0);
    let w = s.chars().count() as f32 * pt * CHAR_EM;
    let at = Rect::from_min_size(pos2(foot.x - w / 2.0, foot.y - pt * LINE_EM - TEXT_PT * LINE_EM), vec2(w, pt * LINE_EM));
    p.out.texts.push(LText { text: s, rect: at, pt, face: Face::Semibold, colour: p.ink, role: Role::Centre, angle: 0.0 });
    let name = fit_label(&p.c.value_label.clone(), r * 0.8, TEXT_PT);
    p.centred(Role::Centre, &name, foot.x, foot.y - TEXT_PT * LINE_EM, p.muted);
}

/// The part of a polygon inside `r`.
fn clip(mut pts: Vec<Pos2>, r: Rect) -> Vec<Pos2> {
    let edges: [(bool, f32, f32); 4] = [(true, r.left(), 1.0), (true, r.right(), -1.0), (false, r.top(), 1.0), (false, r.bottom(), -1.0)];
    for (is_x, at, sign) in edges {
        let depth = |p: Pos2| ((if is_x { p.x } else { p.y }) - at) * sign;
        let mut out = Vec::with_capacity(pts.len() + 1);
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            let (da, db) = (depth(a), depth(b));
            if da >= 0.0 {
                out.push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                out.push(a + (b - a) * (da / (da - db)));
            }
        }
        pts = out;
    }
    pts
}

/// The part of a line inside `r`.
fn clip_line(a: Pos2, b: Pos2, r: Rect) -> Option<(Pos2, Pos2)> {
    let (d, mut t0, mut t1) = (b - a, 0.0_f32, 1.0_f32);
    for (p, q) in [(-d.x, a.x - r.left()), (d.x, r.right() - a.x), (-d.y, a.y - r.top()), (d.y, r.bottom() - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    (t0 < t1).then(|| (a + d * t0, a + d * t1))
}

fn flow_map(p: &mut Pen, bbox: (f64, f64, f64, f64), shapes: &[FlowShape], places: &[(String, (f64, f64))], flows: &[Flow]) {
    let plot = p.body;
    let at = projection(bbox, plot);
    let land = p.soft(p.grey, 0.16);
    let border = p.soft(p.grey, 0.42);
    let mut tris: Vec<[Pos2; 3]> = Vec::new();
    let mut lines: Vec<(Pos2, Pos2)> = Vec::new();
    for s in shapes {
        let pts: Vec<Pos2> = s.ring.iter().map(|q| at(*q)).collect();
        let bounds = Rect::from_points(&pts);
        if !bounds.intersects(plot) {
            continue;
        }
        let whole = plot.contains_rect(bounds);
        for t in &s.fill {
            let t = t.map(|i| pts[i]);
            if whole {
                tris.push(t);
            } else {
                let c = clip(t.to_vec(), plot);
                tris.extend((2..c.len()).map(|i| [c[0], c[i - 1], c[i]]));
            }
        }
        for w in pts.windows(2) {
            lines.extend(if whole { Some((w[0], w[1])) } else { clip_line(w[0], w[1], plot) });
        }
    }
    p.out.prims.push(Prim::Tris { tris, fill: land });
    for (a, b) in lines {
        p.line(a, b, 0.7, border);
    }
    let most = flows.iter().map(|f| f.value).fold(0.0, f64::max).max(1e-9);
    let scale = Scale::of(flows.iter().map(|f| f.value), &p.c.unit);
    let widest = (plot.width().min(plot.height()) * 0.028).clamp(4.0, 12.0);
    let base = p.series[0];
    for (i, f) in flows.iter().enumerate() {
        let (a, b) = (at(places[f.from].1), at(places[f.to].1));
        let w = ((f.value / most) as f32 * widest).max(1.0);
        let d = b - a;
        // the path bends to its left, so that the two ways between two places lie apart
        let bend = a + d * 0.5 + vec2(d.y, -d.x) * 0.18;
        let curve = |t: f32| pos2(0.0, 0.0) + a.to_vec2() * (1.0 - t) * (1.0 - t) + bend.to_vec2() * 2.0 * t * (1.0 - t) + b.to_vec2() * t * t;
        let head = (w * 2.2).max(6.0).min(d.length() * 0.45);
        let stop = 1.0 - (head / d.length().max(1.0)).min(0.5);
        let n = 20;
        let col = p.soft(base, 0.45 + 0.55 * (f.value / most) as f32);
        let side = |t: f32| {
            let v = curve((t + 0.01).min(1.0)) - curve((t - 0.01).max(0.0));
            let v = v.normalized();
            vec2(-v.y, v.x)
        };
        let mut tris = Vec::with_capacity(n * 2 + 1);
        for k in 0..n {
            let (s, t) = (k as f32 / n as f32 * stop, (k + 1) as f32 / n as f32 * stop);
            let (c, e, u, v) = (curve(s), curve(t), side(s) * w / 2.0, side(t) * w / 2.0);
            tris.push([c + u, e + v, e - v]);
            tris.push([c + u, e - v, c - u]);
        }
        let (c, u) = (curve(stop), side(stop) * (w / 2.0 + head * 0.35));
        tris.push([c + u, b, c - u]);
        p.out.prims.push(Prim::Tris { tris, fill: col });
        let tip = format!("{} \u{2192} {}\n{}: {}", places[f.from].0, places[f.to].0, p.c.value_label, full(p.c, f.value));
        p.mark(Rect::from_center_size(curve(0.55), Vec2::splat(w + 6.0)), MarkKind::Point, 0, i, f.value, tip);
    }
    // the places, the busiest named first
    let mut sums = vec![(0.0_f64, 0.0_f64); places.len()];
    for f in flows {
        sums[f.from].0 += f.value;
        sums[f.to].1 += f.value;
    }
    let mut order: Vec<usize> = (0..places.len()).collect();
    order.sort_by(|a, b| (sums[*b].0 + sums[*b].1).total_cmp(&(sums[*a].0 + sums[*a].1)));
    // no name covers another place's dot
    let mut taken: Vec<Rect> = places.iter().map(|q| Rect::from_center_size(at(q.1), Vec2::splat(6.0))).collect();
    for i in order {
        let c = at(places[i].1);
        p.dot(c, 3.0, p.ink);
        let tip = format!("{}\nOut: {}\nIn: {}", places[i].0, full(p.c, sums[i].0), full(p.c, sums[i].1));
        p.mark(Rect::from_center_size(c, Vec2::splat(6.0)), MarkKind::Point, 1, i, sums[i].0, tip);
        let size = vec2(text_w(&places[i].0), TEXT_PT * LINE_EM);
        for spot in [c + vec2(6.0, -6.5), c + vec2(-6.0 - size.x, -6.5), c + vec2(-size.x / 2.0, 5.0), c + vec2(-size.x / 2.0, -5.0 - size.y)] {
            let r = Rect::from_min_size(spot, size);
            if plot.contains_rect(r) && !taken.iter().any(|t| t.intersects(r)) {
                taken.push(r.expand(2.0));
                // the arrows show faintly through the plate, so the name stays readable
                let plate = c32(p.surface).gamma_multiply(0.72);
                p.rect(r.expand2(vec2(2.0, 0.0)), plate, [3.0; 4]);
                p.text(Role::Direct, &places[i].0, spot.x, spot.y, Face::Semibold, p.ink);
                break;
            }
        }
    }
    let key = format!("Widest arrow: {}", scale.label(most));
    let r = Rect::from_min_size(pos2(plot.left(), plot.bottom() - TEXT_PT * LINE_EM), vec2(text_w(&key), TEXT_PT * LINE_EM));
    p.text(Role::Footnote, &key, r.left(), r.top(), Face::Regular, p.muted);
}
