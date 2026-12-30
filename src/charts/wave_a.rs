//! OB3b: Chart Wave A — Combo (dual axis), Funnel, Gauge, Radar, Pareto, and Small Multiples.
//!
//! Every Wave A chart produces:
//! 1. A native `ChartLayout` (drawn directly by the egui painter, SVG, and PDF vector engine) using DS1 tokens.
//! 2. An ECharts JSON option (`wave_a_echarts_option`) for interactive HTML reports using the same DS1 palette.

use crate::charts::colours::ColourMap;
use crate::charts::layout::{ChartLayout, Face, LText, Mark, MarkKind, Prim, Role};
use crate::design::{active_palette, Rgb};
use egui::{pos2, vec2, Color32, Pos2, Rect};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as JsonValue};

fn rgb32(c: Rgb) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

/// The app's light or dark colours, with the chart's own palette (`looks::with_palette`), else the deck's while a slide is drawn
/// (`tokens::with_deck_palette`).
pub(crate) fn drawing_palette(dark: bool) -> crate::design::Palette {
    let mut pal = active_palette(dark);
    let own = super::looks::palette_now();
    let of = |c: u32| Rgb::new((c >> 16) as u8, (c >> 8) as u8, c as u8);
    if let Some(colours) = own.colours(dark).or_else(super::tokens::deck_palette) {
        pal.brand.brand = of(colours[0]);
        pal.data.series = colours.map(of);
    }
    if let Some(soft) = own.soft(dark) {
        pal.brand.soft = of(soft);
    }
    pal
}

fn rgba32(c: Rgb, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, a)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum WaveAChart {
    /// Columns on left Y-axis + 2 px line on right secondary Y-axis.
    Combo {
        title: String,
        categories: Vec<String>,
        bar_label: String,
        bar_values: Vec<f64>,
        line_label: String,
        line_values: Vec<f64>,
    },
    /// Centered tapering stages with conversion percentages.
    Funnel {
        title: String,
        stages: Vec<(String, f64)>,
    },
    /// 180-degree gauge: an arc up to the value on a plain track, and a tick at the target (both read from the table, or the
    /// target typed). There are no coloured bands, because the table holds no limits for them.
    Gauge {
        title: String,
        value_label: String,
        value: f64,
        target_label: String,
        target: f64,
        /// "%" for a rate, else empty.
        unit: String,
        min: f64,
        max: f64,
    },
    /// Multi-axis radar/spider polygon chart.
    Radar {
        title: String,
        axes: Vec<String>,
        series: Vec<(String, Vec<f64>)>,
    },
    /// Descending sorted bars + 0–100% cumulative percentage curve with 80% reference line.
    Pareto {
        title: String,
        value_label: String,
        categories: Vec<String>,
        values: Vec<f64>,
    },
    /// Shared-scale mini-chart grid: one panel per category, one point per period. `None` is a period the category has no rows in.
    SmallMultiples {
        title: String,
        periods: Vec<String>,
        /// Where each period sits across a panel, 0 to 1 (dates by their real distance).
        at: Vec<f64>,
        panels: Vec<(String, Vec<Option<f64>>)>,
        cols: usize,
    },
}

fn blank_layout(rect: Rect, dark: bool) -> ChartLayout {
    let pal = active_palette(dark);
    ChartLayout {
        rect,
        prims: Vec::new(),
        texts: Vec::new(),
        marks: Vec::new(),
        crosshairs: Vec::new(),
        legend: Vec::new(),
        panels: Vec::new(),
        title: None,
        subtitle: None,
        footnote: None,
        message: None,
        colour_map: ColourMap::default(),
        dropped: Vec::new(),
        segment_labels: Vec::new(),
        labels_dont_fit: false,
        needed_height: rect.height(),
        surface: rgb32(pal.surfaces.surface),
        dark,
    }
}

fn push_text(out: &mut ChartLayout, role: Role, text: impl Into<String>, pos: Pos2, pt: f32, face: Face, colour: Color32) {
    let s = text.into();
    let est_w = (s.chars().count() as f32 * pt * 0.56).max(8.0);
    let r = Rect::from_min_size(pos, vec2(est_w, pt * 1.25));
    out.texts.push(LText { rect: r, text: s, pt, face, colour, angle: 0.0, role });
}

/// The size of a category label under a bar, and of a funnel stage's label.
const CAT_PT: f32 = 11.0;
const FUNNEL_PT: f32 = 11.5;

/// The width `push_text` gives a text (its estimate of the face's average character).
pub(crate) fn text_w(s: &str, pt: f32) -> f32 {
    (s.chars().count() as f32 * pt * LABEL_CHAR_EM).max(8.0)
}

/// A label's average character, in ems: a little wider than `push_text`'s estimate, so a shortened label clears its neighbour.
const LABEL_CHAR_EM: f32 = 0.6;

/// `s`, shortened with an ellipsis in the middle so that it is at most `room` wide: the start and the end stay, so labels that
/// share a beginning ("Deposit Type 01", "Deposit Type 02") still differ ("De…01", "De…02").
pub(crate) fn fit_label(s: &str, room: f32, pt: f32) -> String {
    if text_w(s, pt) <= room {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let keep = ((room / (pt * LABEL_CHAR_EM)).floor() as usize).saturating_sub(1).max(2);
    let tail = keep / 2;
    let head = keep - tail;
    let start: String = chars.iter().take(head).collect();
    let end: String = chars[chars.len().saturating_sub(tail)..].iter().collect();
    format!("{start}\u{2026}{end}")
}

/// The scale of a set of values that starts at zero: (lowest or 0, highest or 0), never empty.
fn zero_span(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let (lo, hi) = values.fold((0.0_f64, 0.0_f64), |(a, b), v| (a.min(v), b.max(v)));
    if hi > lo { (lo, hi) } else { (lo, lo + 1.0) }
}

/// `a` over `b`, as an opaque colour: triangles that share an edge show it when they are see-through.
pub(crate) fn mix(a: Rgb, b: Rgb, share: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 * share + y as f32 * (1.0 - share)).round() as u8;
    Color32::from_rgb(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b))
}

/// A number as a chart writes it: two decimals, none for a whole one or from 1,000 up.
pub(crate) fn num(v: f64) -> String {
    crate::models::format_with_commas(v, if v.abs() >= 1000.0 || v == v.trunc() { 0 } else { 2 })
}

/// A text centred on `x`.
pub(crate) fn push_centred(out: &mut ChartLayout, role: Role, text: &str, x: f32, y: f32, pt: f32, face: Face, colour: Color32) {
    push_text(out, role, text, pos2(x - text.chars().count() as f32 * pt * 0.56 / 2.0, y), pt, face, colour);
}

/// A ring slice as triangles; `f0`..`f1` are fractions of a half turn, clockwise from the left (2 = a full turn).
pub(crate) fn ring_tris(c: Pos2, r_out: f32, r_in: f32, f0: f32, f1: f32) -> Vec<[Pos2; 3]> {
    let at = |f: f32, r: f32| {
        let a = std::f32::consts::PI * (1.0 - f);
        pos2(c.x + r * a.cos(), c.y - r * a.sin())
    };
    let segs = (((f1 - f0).abs() * 48.0).ceil() as usize).max(1);
    let mut tris = Vec::with_capacity(segs * 2);
    for s in 0..segs {
        let (a, b) = (f0 + (f1 - f0) * s as f32 / segs as f32, f0 + (f1 - f0) * (s + 1) as f32 / segs as f32);
        tris.push([at(a, r_out), at(b, r_out), at(b, r_in)]);
        tris.push([at(a, r_out), at(b, r_in), at(a, r_in)]);
    }
    tris
}

/// Lays out any OB3b Wave A chart into a native `ChartLayout` using DS1 palette tokens.
pub fn layout_wave_a(chart: &WaveAChart, rect: Rect, dark: bool) -> ChartLayout {
    let mut out = blank_layout(rect, dark);
    let pal = drawing_palette(dark);
    let ink = rgb32(pal.text.primary);
    let ink2 = rgb32(pal.text.secondary);
    let grid = rgba32(pal.lines.border_subtle, 155);
    let brand = rgb32(pal.brand.brand);
    let series_cols: [Color32; 8] = pal.data.series.map(rgb32);

    let plot = rect.shrink2(vec2(36.0, 32.0));
    if plot.width() <= 20.0 || plot.height() <= 20.0 {
        return out;
    }

    match chart {
        WaveAChart::Combo { title, categories, bar_label, bar_values, line_label, line_values } => {
            push_text(&mut out, Role::Title, title, pos2(rect.left() + 12.0, rect.top() + 8.0), 14.0, Face::Semibold, ink);
            let n = categories.len().min(bar_values.len()).max(1);
            let (bar_min, bar_max) = zero_span(bar_values.iter().copied());
            let bar_y = |v: f64| plot.bottom() - ((v - bar_min) / (bar_max - bar_min)) as f32 * plot.height();
            let (line_min, line_max) = zero_span(line_values.iter().copied());
            let line_span = line_max - line_min;

            // Horizontal gridlines
            for gi in 0..=4 {
                let y = plot.bottom() - (gi as f32 / 4.0) * plot.height();
                out.prims.push(Prim::Line { a: pos2(plot.left(), y), b: pos2(plot.right(), y), w: 1.0, col: grid });
            }

            let step = plot.width() / n as f32;
            let bar_w = (step * 0.56).clamp(4.0, 44.0);
            let label_every = ((text_w("Abc\u{2026}", CAT_PT) + 4.0) / step).ceil().max(1.0) as usize;
            let mut line_pts = Vec::new();
            for i in 0..n {
                let cx = plot.left() + step * (i as f32 + 0.5);
                let bv = bar_values.get(i).copied().unwrap_or(0.0);
                // a negative value hangs below the zero line
                let r = Rect::from_min_max(pos2(cx - bar_w / 2.0, bar_y(bv.max(0.0))), pos2(cx + bar_w / 2.0, bar_y(bv.min(0.0))));
                out.prims.push(Prim::Rect { rect: r, fill: brand, round: [3.0, 3.0, 0.0, 0.0] });
                out.marks.push(Mark {
                    rect: r,
                    kind: MarkKind::Bar,
                    panel: 0,
                    series: 0,
                    category: i,
                    value: Some(bv),
                    tip: format!("{}: {bar_label} = {bv:.1}", categories[i]),
                    slice: None,
                });
                // R3: the label is centred under its bar and shortened to the bar's room; when even a short label doesn't fit,
                // every k-th one is shown, so labels never run into each other
                if i % label_every == 0 {
                    let shown = fit_label(&categories[i], step * label_every as f32 - 4.0, CAT_PT);
                    let w = text_w(&shown, CAT_PT);
                    push_text(&mut out, Role::Category, shown, pos2(cx - w / 2.0, plot.bottom() + 4.0), CAT_PT, Face::Regular, ink2);
                }

                if let Some(&lv) = line_values.get(i) {
                    let ly = plot.bottom() - (((lv - line_min) / line_span) as f32) * plot.height();
                    line_pts.push((i, pos2(cx, ly), lv));
                }
            }
            let line_col = series_cols[1];
            for w in line_pts.windows(2) {
                out.prims.push(Prim::Line { a: w[0].1, b: w[1].1, w: 2.0, col: line_col });
            }
            for (i, pt, lv) in line_pts {
                out.prims.push(Prim::Circle { c: pt, r: 3.5, fill: line_col, ring: Some((1.5, out.surface)) });
                out.marks.push(Mark {
                    rect: Rect::from_center_size(pt, vec2(8.0, 8.0)),
                    kind: MarkKind::Point,
                    panel: 0,
                    series: 1,
                    category: i,
                    value: Some(lv),
                    tip: format!("{}: {line_label} = {lv:.1}", categories[i]),
                    slice: None,
                });
            }
        }

        WaveAChart::Funnel { title, stages } => {
            push_text(&mut out, Role::Title, title, pos2(rect.left() + 12.0, rect.top() + 8.0), 14.0, Face::Semibold, ink);
            let n = stages.len().max(1);
            let top_val = stages.first().map(|(_, v)| v.abs()).unwrap_or(1.0).max(1e-6);
            let row_h = (plot.height() / n as f32).max(14.0);
            let gap = 3.0_f32;
            let cx = plot.center().x;

            for (i, (label, val)) in stages.iter().enumerate() {
                let w_top = ((*val / top_val) as f32).clamp(0.08, 1.0) * plot.width() * 0.82;
                let next_val = stages.get(i + 1).map(|(_, v)| *v).unwrap_or(*val * 0.72);
                let w_bot = ((next_val / top_val) as f32).clamp(0.06, 1.0) * plot.width() * 0.82;
                let y0 = plot.top() + i as f32 * row_h;
                let y1 = (y0 + row_h - gap).max(y0 + 4.0);
                let tl = pos2(cx - w_top / 2.0, y0);
                let tr = pos2(cx + w_top / 2.0, y0);
                let br = pos2(cx + w_bot / 2.0, y1);
                let bl = pos2(cx - w_bot / 2.0, y1);
                let col = series_cols[i % series_cols.len()];
                out.prims.push(Prim::Tris { tris: vec![[tl, tr, br], [tl, br, bl]], fill: col });
                let pct = (*val / top_val) * 100.0;
                // R3: centred on the stage and shortened to the plot's width; left out when the stages are thinner than a line
                if row_h >= FUNNEL_PT * 1.25 {
                    let shown = fit_label(&format!("{label} ({pct:.0}%)"), plot.width(), FUNNEL_PT);
                    let w = text_w(&shown, FUNNEL_PT);
                    push_text(&mut out, Role::Label, shown, pos2(cx - w / 2.0, (y0 + y1) * 0.5 - FUNNEL_PT * 0.625), FUNNEL_PT, Face::Semibold, ink);
                }
                out.marks.push(Mark {
                    rect: Rect::from_min_max(pos2(tl.x.min(bl.x), y0), pos2(tr.x.max(br.x), y1)),
                    kind: MarkKind::Segment,
                    panel: 0,
                    series: 0,
                    category: i,
                    value: Some(*val),
                    tip: format!("{label}: {val:.1} ({pct:.1}%)"),
                    slice: None,
                });
            }
        }

        WaveAChart::Gauge { title, value_label, value, target_label, target, unit, min, max } => {
            push_text(&mut out, Role::Title, title, pos2(rect.left() + 12.0, rect.top() + 8.0), 14.0, Face::Semibold, ink);
            let span = (*max - *min).max(1e-9);
            let at = |v: f64| ((v - *min) / span).clamp(0.0, 1.0) as f32;
            let r_outer = (plot.width() * 0.45).min(plot.height() - 46.0).max(28.0);
            let r_inner = r_outer * 0.72;
            let center = pos2(plot.center().x, plot.bottom() - 34.0);
            out.prims.push(Prim::Tris { tris: ring_tris(center, r_outer, r_inner, 0.0, 1.0), fill: mix(pal.lines.border_subtle, pal.surfaces.surface, 0.8) });
            let (from, to) = (at(value.min(0.0)), at(value.max(0.0)));
            out.prims.push(Prim::Tris { tris: ring_tris(center, r_outer, r_inner, from, to), fill: brand });
            let tt = std::f32::consts::PI * (1.0 - at(*target));
            let on = |r: f32| pos2(center.x + r * tt.cos(), center.y - r * tt.sin());
            out.prims.push(Prim::Line { a: on(r_inner - 4.0), b: on(r_outer + 5.0), w: 2.5, col: ink });
            push_centred(&mut out, Role::Label, &format!("{}{unit}", num(*value)), center.x, center.y - 26.0, 18.0, Face::Semibold, ink);
            push_centred(&mut out, Role::Category, &fit_label(value_label, r_inner * 1.8, CAT_PT), center.x, center.y - 4.0, CAT_PT, Face::Regular, ink2);
            let mid = (r_outer + r_inner) / 2.0;
            push_centred(&mut out, Role::Axis, &num(*min), center.x - mid, center.y + 3.0, 10.0, Face::Regular, ink2);
            push_centred(&mut out, Role::Axis, &num(*max), center.x + mid, center.y + 3.0, 10.0, Face::Regular, ink2);
            let share = if *target != 0.0 { format!(" ({}% of target)", crate::models::format_with_commas(value / target * 100.0, 1)) } else { String::new() };
            let line = format!("{target_label}: {}{unit}{share}", num(*target));
            push_centred(&mut out, Role::Label, &fit_label(&line, rect.width() - 16.0, CAT_PT), center.x, center.y + 18.0, CAT_PT, Face::Semibold, ink);
        }

        WaveAChart::Radar { title, axes, series } => {
            push_text(&mut out, Role::Title, title, pos2(rect.left() + 12.0, rect.top() + 8.0), 14.0, Face::Semibold, ink);
            let k = axes.len().max(3);
            let radius = (plot.width().min(plot.height()) * 0.40).max(28.0);
            let center = plot.center();
            let max_v = series
                .iter()
                .flat_map(|(_, vs)| vs.iter().copied())
                .fold(0.0_f64, f64::max)
                .max(1e-9);

            let pt_at = |axis_i: usize, frac: f32| -> Pos2 {
                let ang = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * (axis_i as f32 / k as f32);
                pos2(center.x + radius * frac * ang.cos(), center.y + radius * frac * ang.sin())
            };

            // Concentric rings & spokes
            for ring in 1..=4 {
                let f = ring as f32 / 4.0;
                for i in 0..k {
                    out.prims.push(Prim::Line { a: pt_at(i, f), b: pt_at((i + 1) % k, f), w: 1.0, col: grid });
                }
            }
            for (i, ax) in axes.iter().enumerate() {
                let outer = pt_at(i, 1.0);
                out.prims.push(Prim::Line { a: center, b: outer, w: 1.0, col: grid });
                push_text(&mut out, Role::Category, ax, pt_at(i, 1.12), 11.0, Face::Regular, ink2);
            }

            // Series polygons
            for (si, (sname, vals)) in series.iter().enumerate() {
                let col = series_cols[si % series_cols.len()];
                let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 55);
                let pts: Vec<Pos2> = (0..k)
                    .map(|i| pt_at(i, (vals.get(i).copied().unwrap_or(0.0) / max_v).clamp(0.0, 1.0) as f32))
                    .collect();
                let mut tris = Vec::with_capacity(k);
                for i in 0..k {
                    let a = pts[i];
                    let b = pts[(i + 1) % k];
                    tris.push([center, a, b]);
                    out.prims.push(Prim::Line { a, b, w: 2.0, col });
                    out.marks.push(Mark {
                        rect: Rect::from_center_size(a, vec2(8.0, 8.0)),
                        kind: MarkKind::Point,
                        panel: 0,
                        series: si,
                        category: i,
                        value: vals.get(i).copied(),
                        tip: format!("{sname} · {}: {:.1}", axes.get(i).map(String::as_str).unwrap_or(""), vals.get(i).copied().unwrap_or(0.0)),
                        slice: None,
                    });
                }
                out.prims.push(Prim::Tris { tris, fill });
            }
        }

        WaveAChart::Pareto { title, value_label, categories, values } => {
            // Sort descending by value and compute cumulative 0..100% curve
            let mut pairs: Vec<(String, f64)> = categories
                .iter()
                .cloned()
                .zip(values.iter().copied())
                .collect();
            pairs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let total: f64 = pairs.iter().map(|(_, v)| v.max(0.0)).sum::<f64>().max(1e-6);
            let mut cum = 0.0;
            let mut cum_pct = Vec::with_capacity(pairs.len());
            for (_, v) in &pairs {
                cum += v.max(0.0);
                cum_pct.push((cum / total) * 100.0);
            }
            let sorted_cats: Vec<String> = pairs.iter().map(|(c, _)| c.clone()).collect();
            let sorted_vals: Vec<f64> = pairs.iter().map(|(_, v)| *v).collect();
            let combo = WaveAChart::Combo {
                title: title.clone(),
                categories: sorted_cats,
                bar_label: value_label.clone(),
                bar_values: sorted_vals,
                line_label: "Cumulative %".into(),
                line_values: cum_pct,
            };
            out = layout_wave_a(&combo, rect, dark);
            // 80% Pareto threshold line
            let y80 = plot.bottom() - 0.80 * plot.height();
            out.prims.push(Prim::Line {
                a: pos2(plot.left(), y80),
                b: pos2(plot.right(), y80),
                w: 1.0,
                col: rgb32(pal.status.warn.fg),
            });
            push_text(&mut out, Role::Label, "80%", pos2(plot.right() + 4.0, y80 - 6.0), 10.5, Face::Semibold, rgb32(pal.status.warn.fg));
        }

        WaveAChart::SmallMultiples { title, periods, at, panels, cols } => {
            push_text(&mut out, Role::Title, title, pos2(rect.left() + 12.0, rect.top() + 8.0), 14.0, Face::Semibold, ink);
            let plot = Rect::from_min_max(pos2(rect.left() + 12.0, rect.top() + if title.is_empty() { 8.0 } else { 32.0 }), pos2(rect.right() - 12.0, rect.bottom() - 24.0));
            let n = panels.len().max(1);
            let c_cnt = (*cols).clamp(1, 6).min(n);
            let r_cnt = n.div_ceil(c_cnt);
            let gap = 10.0_f32;
            let cw = ((plot.width() - gap * (c_cnt as f32 - 1.0)) / c_cnt as f32).max(20.0);
            let ch = ((plot.height() - gap * (r_cnt as f32 - 1.0)) / r_cnt as f32).max(20.0);
            // one scale for every panel, so their heights compare
            let (lo, hi) = zero_span(panels.iter().flat_map(|(_, v)| v.iter().flatten().copied()));
            for (pi, (ptitle, vals)) in panels.iter().enumerate() {
                let cell = Rect::from_min_size(
                    pos2(plot.left() + (pi % c_cnt) as f32 * (cw + gap), plot.top() + (pi / c_cnt) as f32 * (ch + gap)),
                    vec2(cw, ch),
                );
                push_text(&mut out, Role::Label, fit_label(ptitle, cw - 8.0, 11.0), pos2(cell.left() + 4.0, cell.top()), 11.0, Face::Semibold, ink);
                let inner = Rect::from_min_max(pos2(cell.left() + 5.0, cell.top() + 19.0), pos2(cell.right() - 5.0, cell.bottom() - 4.0));
                let y_of = |v: f64| inner.bottom() - ((v - lo) / (hi - lo)) as f32 * inner.height();
                out.prims.push(Prim::Line { a: pos2(inner.left(), y_of(0.0)), b: pos2(inner.right(), y_of(0.0)), w: 1.0, col: grid });
                let pts: Vec<Option<Pos2>> = vals.iter().enumerate().map(|(i, v)| v.map(|v| pos2(inner.left() + at.get(i).copied().unwrap_or(0.0) as f32 * inner.width(), y_of(v)))).collect();
                for (i, p) in pts.iter().enumerate() {
                    let Some(p) = *p else { continue };
                    let next = pts.get(i + 1).copied().flatten();
                    let before = i.checked_sub(1).and_then(|k| pts[k]);
                    match next {
                        Some(q) => out.prims.push(Prim::Line { a: p, b: q, w: 2.0, col: brand }),
                        // a period with none on either side has no line, so it gets a dot
                        None if before.is_none() => out.prims.push(Prim::Circle { c: p, r: 2.5, fill: brand, ring: None }),
                        None => {}
                    }
                    out.marks.push(Mark {
                        rect: Rect::from_center_size(p, vec2(6.0, 6.0)),
                        kind: MarkKind::Point,
                        panel: pi,
                        series: 0,
                        category: i,
                        value: vals[i],
                        tip: format!("{ptitle} \u{b7} {}: {}", periods.get(i).map(String::as_str).unwrap_or(""), num(vals[i].unwrap_or(0.0))),
                        slice: None,
                    });
                }
            }
            if let (Some(a), Some(b)) = (periods.first(), periods.last()) {
                let line = format!("Each panel: {a} to {b} \u{b7} same scale, {} to {}", num(lo), num(hi));
                push_text(&mut out, Role::Footnote, fit_label(&line, rect.width() - 24.0, 10.0), pos2(rect.left() + 16.0, rect.bottom() - 18.0), 10.0, Face::Regular, ink2);
            }
        }
    }

    out
}

/// Generates an ECharts JSON option for any OB3b Wave A chart using the active DS1 palette.
pub fn wave_a_echarts_option(chart: &WaveAChart, dark: bool) -> JsonValue {
    let pal = drawing_palette(dark);
    let colors: Vec<String> = pal.data.series.iter().map(|c| c.hex()).collect();
    match chart {
        WaveAChart::Combo { title, categories, bar_label, bar_values, line_label, line_values } => json!({
            "color": colors,
            "title": { "text": title },
            "xAxis": { "type": "category", "data": categories },
            "yAxis": [{ "type": "value", "name": bar_label }, { "type": "value", "name": line_label }],
            "series": [
                { "name": bar_label, "type": "bar", "yAxisIndex": 0, "data": bar_values },
                { "name": line_label, "type": "line", "yAxisIndex": 1, "data": line_values }
            ]
        }),
        WaveAChart::Funnel { title, stages } => {
            let data: Vec<JsonValue> = stages.iter().map(|(n, v)| json!({ "name": n, "value": v })).collect();
            json!({ "color": colors, "title": { "text": title }, "series": [{ "type": "funnel", "data": data }] })
        }
        WaveAChart::Gauge { title, value_label, value, target_label, target, unit, min, max } => json!({
            "color": colors,
            "title": { "text": title, "subtext": format!("{target_label}: {}{unit}", num(*target)) },
            "tooltip": { "trigger": "item" },
            "series": [
                { "type": "gauge", "min": min, "max": max, "startAngle": 180, "endAngle": 0,
                  "axisLine": { "lineStyle": { "width": 22 } }, "progress": { "show": true, "width": 22 }, "pointer": { "show": false },
                  "axisTick": { "show": false }, "splitLine": { "show": false }, "axisLabel": { "distance": 28 },
                  "detail": { "formatter": format!("{}{unit}", num(*value)), "offsetCenter": [0, "-8%"] }, "title": { "offsetCenter": [0, "12%"] },
                  "data": [{ "value": value, "name": value_label }] },
                { "type": "gauge", "min": min, "max": max, "startAngle": 180, "endAngle": 0,
                  "axisLine": { "show": false }, "axisTick": { "show": false }, "splitLine": { "show": false }, "axisLabel": { "show": false },
                  "pointer": { "icon": "rect", "width": 4, "length": "18%", "offsetCenter": [0, "-86%"], "itemStyle": { "color": pal.text.primary.hex() } },
                  "detail": { "show": false }, "title": { "show": false },
                  "data": [{ "value": target, "name": target_label }] }
            ]
        }),
        WaveAChart::Radar { title, axes, series } => {
            let ind: Vec<JsonValue> = axes.iter().map(|a| json!({ "name": a })).collect();
            let dat: Vec<JsonValue> = series.iter().map(|(n, v)| json!({ "name": n, "value": v })).collect();
            json!({
                "color": colors,
                "title": { "text": title },
                "radar": { "indicator": ind },
                "series": [{ "type": "radar", "data": dat }]
            })
        }
        WaveAChart::Pareto { title, value_label, categories, values } => {
            let mut pairs: Vec<(&str, f64)> = categories.iter().map(String::as_str).zip(values.iter().copied()).collect();
            pairs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let tot: f64 = pairs.iter().map(|(_, v)| v.max(0.0)).sum::<f64>().max(1e-6);
            let mut acc = 0.0;
            let cum: Vec<f64> = pairs.iter().map(|(_, v)| { acc += v.max(0.0); (acc / tot) * 100.0 }).collect();
            let sc: Vec<&str> = pairs.iter().map(|(c, _)| *c).collect();
            let sv: Vec<f64> = pairs.iter().map(|(_, v)| *v).collect();
            json!({
                "color": colors,
                "title": { "text": title },
                "xAxis": { "type": "category", "data": sc },
                "yAxis": [{ "type": "value" }, { "type": "value", "max": 100 }],
                "series": [
                    { "name": value_label, "type": "bar", "data": sv },
                    { "name": "Cumulative %", "type": "line", "yAxisIndex": 1, "data": cum }
                ]
            })
        }
        WaveAChart::SmallMultiples { title, periods, panels, cols, .. } => {
            // one grid per panel, all on the same scale
            let c = (*cols).clamp(1, 6).min(panels.len().max(1));
            let r = panels.len().max(1).div_ceil(c);
            let (w, h) = (92.0 / c as f64, 86.0 / r as f64);
            let (lo, hi) = zero_span(panels.iter().flat_map(|(_, v)| v.iter().flatten().copied()));
            let mut titles = vec![json!({ "text": title })];
            let (mut grids, mut xs, mut ys, mut series) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for (i, (name, vals)) in panels.iter().enumerate() {
                let (left, top) = (5.0 + (i % c) as f64 * w, 10.0 + (i / c) as f64 * h);
                titles.push(json!({ "text": name, "left": format!("{left:.1}%"), "top": format!("{top:.1}%"), "textStyle": { "fontSize": 12 } }));
                grids.push(json!({ "left": format!("{:.1}%", left + 1.0), "top": format!("{:.1}%", top + h * 0.22), "width": format!("{:.1}%", w - 4.0), "height": format!("{:.1}%", h * 0.55) }));
                xs.push(json!({ "type": "category", "gridIndex": i, "data": periods, "axisLabel": { "hideOverlap": true, "fontSize": 9 } }));
                ys.push(json!({ "type": "value", "gridIndex": i, "min": lo, "max": hi, "show": false }));
                series.push(json!({ "name": name, "type": "line", "xAxisIndex": i, "yAxisIndex": i, "showSymbol": periods.len() < 25, "itemStyle": { "color": colors.first() }, "data": vals }));
            }
            json!({ "color": colors, "title": titles, "tooltip": { "trigger": "axis" }, "grid": grids, "xAxis": xs, "yAxis": ys, "series": series })
        }
    }
}
