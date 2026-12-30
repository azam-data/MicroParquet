//! What a person can pick for the look of an everyday chart besides its Style Preset: the colour palette, and the shape of its marks
//! (a smoothed or stepped line, no point markers, rounded bar ends, a pie or a half donut). One place for the choices, their wording,
//! the colours and the curve; every renderer (screen, PDF, HTML, Excel, PowerPoint, Python) reads them here.

use super::spec::{ChartKind, ChartSpec};
use super::tokens::{INK_LIGHT, SLOTS};
use egui::{pos2, Color32, Pos2};
use serde::{Deserialize, Serialize};

// ------------------------------------------------------------------------------------------- the palette

/// The colours a chart takes for its bars, lines and slices.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChartPalette {
    /// The app's own: the theme's colours, or the slide deck's on a slide.
    #[default]
    App,
    /// Eight bright colours, for those who like colour.
    Colourful,
}

/// The colourful palette, in its fixed order: violet, green, pink, amber, blue, orange, sky, red. Every neighbour stays apart for
/// colour-blind readers and every colour has at least 3:1 against its page (checked with the palette validator, 30 Dec 2026).
pub const COLOURFUL_LIGHT: [u32; SLOTS] = [0x7c3aed, 0x4d9a0b, 0xe8369a, 0xc78500, 0x2f6bf2, 0xea580c, 0x0891b2, 0xdc2645];
pub const COLOURFUL_DARK: [u32; SLOTS] = [0x8f63f7, 0x5fa31a, 0xe84ba6, 0xc48f12, 0x4a86f7, 0xec6a1c, 0x0aa0c4, 0xef4763];
/// The pale end of a map's or a calendar's scale; the first colour is its strong end.
pub const COLOURFUL_SOFT_LIGHT: u32 = 0xede5fd;
pub const COLOURFUL_SOFT_DARK: u32 = 0x2f2456;

impl ChartPalette {
    pub const ALL: [ChartPalette; 2] = [ChartPalette::App, ChartPalette::Colourful];

    pub fn label(self) -> &'static str {
        match self {
            ChartPalette::App => "App colours",
            ChartPalette::Colourful => "Colourful",
        }
    }

    pub fn is_app(&self) -> bool {
        *self == ChartPalette::App
    }

    /// Its eight colours; `None` for the app's own.
    pub fn colours(self, dark: bool) -> Option<[u32; SLOTS]> {
        match self {
            ChartPalette::App => None,
            ChartPalette::Colourful => Some(if dark { COLOURFUL_DARK } else { COLOURFUL_LIGHT }),
        }
    }

    pub fn soft(self, dark: bool) -> Option<u32> {
        (self == ChartPalette::Colourful).then_some(if dark { COLOURFUL_SOFT_DARK } else { COLOURFUL_SOFT_LIGHT })
    }
}

thread_local! {
    static PALETTE: std::cell::Cell<ChartPalette> = const { std::cell::Cell::new(ChartPalette::App) };
}

/// Runs `f` with the charts in `p`'s colours, on this thread only. It comes before the theme's and a slide deck's colours; a colour
/// picked by hand and the house colours still come first.
pub fn with_palette<R>(p: ChartPalette, f: impl FnOnce() -> R) -> R {
    struct Back(ChartPalette);
    impl Drop for Back {
        fn drop(&mut self) {
            PALETTE.with(|c| c.set(self.0));
        }
    }
    let _back = Back(PALETTE.with(|c| c.replace(p)));
    f()
}

/// The palette of the chart being drawn.
pub fn palette_now() -> ChartPalette {
    PALETTE.with(|c| c.get())
}

/// White on a dark fill, the light theme's ink on a pale one.
pub fn text_on(fill: Color32) -> Color32 {
    let lin = |c: u8| {
        let v = c as f32 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    if 0.2126 * lin(fill.r()) + 0.7152 * lin(fill.g()) + 0.0722 * lin(fill.b()) > 0.30 {
        let c = INK_LIGHT.ink;
        Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
    } else {
        Color32::WHITE
    }
}

// -------------------------------------------------------------------------------------------- the shapes

/// How a line goes from point to point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LineShape {
    #[default]
    Straight,
    Smooth,
    Stepped,
}

impl LineShape {
    pub const ALL: [LineShape; 3] = [LineShape::Straight, LineShape::Smooth, LineShape::Stepped];

    pub fn label(self) -> &'static str {
        match self {
            LineShape::Straight => "Straight",
            LineShape::Smooth => "Smooth",
            LineShape::Stepped => "Stepped",
        }
    }
}

/// The form of a chart of parts of a whole.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum RoundShape {
    #[default]
    Donut,
    Pie,
    HalfDonut,
}

impl RoundShape {
    pub const ALL: [RoundShape; 3] = [RoundShape::Donut, RoundShape::Pie, RoundShape::HalfDonut];

    pub fn label(self) -> &'static str {
        match self {
            RoundShape::Donut => "Donut",
            RoundShape::Pie => "Pie",
            RoundShape::HalfDonut => "Half donut",
        }
    }

    /// The word of its messages: "A pie needs at least 2 parts".
    pub fn word(self) -> &'static str {
        match self {
            RoundShape::Pie => "pie",
            RoundShape::Donut | RoundShape::HalfDonut => "donut",
        }
    }

    /// Where the first part starts and how far round the parts go, clockwise from 12 o'clock.
    pub fn sweep(self) -> (f32, f32) {
        use std::f32::consts::{FRAC_PI_2, PI, TAU};
        match self {
            RoundShape::HalfDonut => (-FRAC_PI_2, PI),
            _ => (0.0, TAU),
        }
    }

    /// The hole, as a share of the radius: a donut's own, none in a pie.
    pub fn hole(self, donut: f32) -> f32 {
        if self == RoundShape::Pie { 0.0 } else { donut }
    }
}

/// The marks of an everyday chart, beside its form. (A stepped line is `ChartSpec::stepped`, as it always was.)
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(default)]
pub struct Marks {
    /// A line or an area through the same points as a curve, which never goes past them.
    pub smooth: bool,
    /// A line without a dot at each point.
    pub no_dots: bool,
    /// Bars and columns with a half-round end.
    pub round_bars: bool,
    /// Donut, pie or half donut.
    pub round: RoundShape,
}

impl Marks {
    pub const PLAIN: Marks = Marks { smooth: false, no_dots: false, round_bars: false, round: RoundShape::Donut };

    pub fn is_plain(&self) -> bool {
        *self == Marks::PLAIN
    }
}

impl ChartSpec {
    pub fn line_shape(&self) -> LineShape {
        match (self.marks.smooth, self.stepped) {
            (true, _) => LineShape::Smooth,
            (_, true) => LineShape::Stepped,
            _ => LineShape::Straight,
        }
    }

    pub fn set_line_shape(&mut self, s: LineShape) {
        self.marks.smooth = s == LineShape::Smooth;
        self.stepped = s == LineShape::Stepped;
    }

    /// True when the chart's bars have half-round ends: plain bars only, not a bullet's.
    pub fn rounds_bars(&self) -> bool {
        self.marks.round_bars && self.kind == ChartKind::Bar && !self.bullet
    }
}

/// What the Excel sheet says when Excel can't draw the picked look; the numbers and the chart are the same.
pub fn excel_note(spec: &ChartSpec) -> Option<&'static str> {
    match spec.kind {
        _ if super::visual::is_combo(spec) && spec.line_shape() == LineShape::Stepped => Some(super::xlsx::NOTE_STEPPED),
        ChartKind::Line if spec.line_shape() == LineShape::Stepped => Some(super::xlsx::NOTE_STEPPED),
        ChartKind::Area if spec.line_shape() != LineShape::Straight => Some("Excel has no smoothed or stepped area, so the chart joins the same points with straight lines."),
        ChartKind::Bar if spec.rounds_bars() => Some("Excel has no rounded bars, so the bars have square ends."),
        ChartKind::Donut if spec.marks.round == RoundShape::HalfDonut => Some("Excel has no half donut, so the chart is a whole donut."),
        _ => None,
    }
}

// --------------------------------------------------------------------------------------------- the curve

/// The room between two drawn points of a curve.
const CURVE_STEP: f32 = 3.0;
const CURVE_MOST: usize = 48;

/// The points a line goes through, drawn in `shape`. A curve is the monotone cubic of Fritsch and Carlson: it meets every point and
/// stays between the two it joins, so it never shows a peak or a dip that is not in the numbers.
pub fn path(pts: &[Pos2], shape: LineShape) -> Vec<Pos2> {
    match shape {
        LineShape::Straight => pts.to_vec(),
        LineShape::Stepped => {
            let mut out = Vec::with_capacity(pts.len() * 2);
            for (i, p) in pts.iter().enumerate() {
                if let Some(before) = i.checked_sub(1).and_then(|k| pts.get(k)) {
                    out.push(pos2(p.x, before.y));
                }
                out.push(*p);
            }
            out
        }
        LineShape::Smooth => curve(pts),
    }
}

fn curve(pts: &[Pos2]) -> Vec<Pos2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let gaps: Vec<(f32, f32)> = pts.windows(2).map(|w| (w[1].x - w[0].x, w[1].y - w[0].y)).collect();
    // points that do not go from left to right have no curve of this kind
    if gaps.iter().any(|g| g.0 <= 0.0) {
        return pts.to_vec();
    }
    let slopes: Vec<f32> = gaps.iter().map(|(dx, dy)| dy / dx).collect();
    let ends = (slopes.first().copied().unwrap_or(0.0), slopes.last().copied().unwrap_or(0.0));
    let mut tan: Vec<f32> = vec![ends.0];
    tan.extend(slopes.windows(2).zip(gaps.windows(2)).map(|(s, g)| {
        if s[0] * s[1] <= 0.0 {
            0.0 // a peak, a dip or a flat part: level there
        } else {
            let (w1, w2) = (2.0 * g[1].0 + g[0].0, g[1].0 + 2.0 * g[0].0);
            (w1 + w2) / (w1 / s[0] + w2 / s[1])
        }
    }));
    tan.push(ends.1);
    let mut out = vec![pts[0]];
    for ((w, (dx, _)), m) in pts.windows(2).zip(&gaps).zip(tan.windows(2)) {
        let n = ((dx / CURVE_STEP).ceil() as usize).clamp(2, CURVE_MOST);
        let (low, high) = (w[0].y.min(w[1].y), w[0].y.max(w[1].y));
        for k in 1..n {
            let u = k as f32 / n as f32;
            let (u2, u3) = (u * u, u * u * u);
            let y = (2.0 * u3 - 3.0 * u2 + 1.0) * w[0].y + (u3 - 2.0 * u2 + u) * dx * m[0] + (3.0 * u2 - 2.0 * u3) * w[1].y + (u3 - u2) * dx * m[1];
            out.push(pos2(w[0].x + dx * u, y.clamp(low, high)));
        }
        out.push(w[1]);
    }
    out
}

/// The runs of points without a gap between them.
pub fn runs(pts: &[Option<Pos2>]) -> Vec<Vec<Pos2>> {
    pts.split(|p| p.is_none()).map(|r| r.iter().flatten().copied().collect::<Vec<_>>()).filter(|r| !r.is_empty()).collect()
}

/// The area between a line and the one under it, each drawn in `shape`, as triangles. `under` has a point below each of `line`'s.
pub fn band(line: &[Option<Pos2>], under: &[Pos2], shape: LineShape) -> Vec<[Pos2; 3]> {
    let mut tris = Vec::new();
    let mut at = 0;
    while at < line.len() {
        let run: Vec<Pos2> = line[at..].iter().map_while(|p| *p).collect();
        if run.is_empty() {
            at += 1;
            continue;
        }
        let low: Vec<Pos2> = under.iter().skip(at).take(run.len()).copied().collect();
        at += run.len();
        let (top, low) = (path(&run, shape), path(&low, shape));
        for (a, b) in top.windows(2).zip(low.windows(2)) {
            tris.push([a[0], a[1], b[1]]);
            tris.push([a[0], b[1], b[0]]);
        }
    }
    tris
}

/// How far from the tip a bar with corners of radius `r` and half its width `bar` is `half` wide on either side of its middle.
pub fn round_inset(r: f32, bar: f32, half: f32) -> f32 {
    let into = (half - (bar - r)).max(0.0);
    r - (r * r - into * into).max(0.0).sqrt()
}
