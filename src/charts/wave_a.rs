//! OB3b: Chart Wave A — Combo (dual axis), Funnel, Gauge, Bullet, Radar, Pareto, and Small Multiples.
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

fn rgba32(c: Rgb, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, a)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BulletItem {
    pub label: String,
    pub value: f64,
    pub target: f64,
    pub max: f64,
    /// Qualitative band thresholds `[poor_end, ok_end]` as fractions of `max` (e.g. `[0.5, 0.8]`).
    pub bands: [f64; 2],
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
    /// 180-degree semicircular gauge with RAG bands and needle.
    Gauge {
        title: String,
        value: f64,
        min: f64,
        max: f64,
        target: Option<f64>,
    },
    /// Horizontal bullet bars with RAG qualitative ranges and target tick.
    Bullet {
        title: String,
        items: Vec<BulletItem>,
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
        categories: Vec<String>,
        values: Vec<f64>,
    },
    /// Shared Y-scale mini-chart grid (small multiples).
    SmallMultiples {
        title: String,
        panels: Vec<(String, Vec<(String, f64)>)>,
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
fn text_w(s: &str, pt: f32) -> f32 {
    (s.chars().count() as f32 * pt * LABEL_CHAR_EM).max(8.0)
}

/// A label's average character, in ems: a little wider than `push_text`'s estimate, so a shortened label clears its neighbour.
const LABEL_CHAR_EM: f32 = 0.6;

/// `s`, shortened with an ellipsis in the middle so that it is at most `room` wide: the start and the end stay, so labels that
/// share a beginning ("Deposit Type 01", "Deposit Type 02") still differ ("De…01", "De…02").
fn fit_label(s: &str, room: f32, pt: f32) -> String {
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

/// Lays out any OB3b Wave A chart into a native `ChartLayout` using DS1 palette tokens.
pub fn layout_wave_a(chart: &WaveAChart, rect: Rect, dark: bool) -> ChartLayout {
    let mut out = blank_layout(rect, dark);
    let pal = active_palette(dark);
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
            let bar_max = bar_values.iter().copied().fold(1.0_f64, f64::max);
            let line_min = line_values.iter().copied().fold(f64::MAX, f64::min).min(0.0);
            let line_max = line_values.iter().copied().fold(1.0_f64, f64::max);
            let line_span = (line_max - line_min).max(1e-6);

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
                let bv = bar_values.get(i).copied().unwrap_or(0.0).max(0.0);
                let bh = ((bv / bar_max) as f32) * plot.height();
                let r = Rect::from_min_max(pos2(cx - bar_w / 2.0, plot.bottom() - bh), pos2(cx + bar_w / 2.0, plot.bottom()));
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

        WaveAChart::Gauge { title, value, min, max, target } => {
            push_text(&mut out, Role::Title, title, pos2(rect.left() + 12.0, rect.top() + 8.0), 14.0, Face::Semibold, ink);
            let span = (*max - *min).max(1e-6);
            let frac = ((*value - *min) / span).clamp(0.0, 1.0) as f32;
            let r_outer = (plot.width() * 0.45).min(plot.height() * 0.78).max(28.0);
            let r_inner = r_outer * 0.68;
            let center = pos2(plot.center().x, plot.bottom() - 18.0);

            // 3 qualitative arc bands (Red 0..0.4, Amber 0.4..0.75, Green 0.75..1.0)
            let bands = [
                (0.0_f32, 0.40_f32, rgb32(pal.status.bad.soft)),
                (0.40, 0.75, rgb32(pal.status.warn.soft)),
                (0.75, 1.0, rgb32(pal.status.good.soft)),
            ];
            for (a0, a1, col) in bands {
                let segs = 14usize;
                let mut tris = Vec::with_capacity(segs * 2);
                for s in 0..segs {
                    let t0 = std::f32::consts::PI * (1.0 - (a0 + (a1 - a0) * (s as f32 / segs as f32)));
                    let t1 = std::f32::consts::PI * (1.0 - (a0 + (a1 - a0) * ((s + 1) as f32 / segs as f32)));
                    let o0 = pos2(center.x + r_outer * t0.cos(), center.y - r_outer * t0.sin());
                    let o1 = pos2(center.x + r_outer * t1.cos(), center.y - r_outer * t1.sin());
                    let i0 = pos2(center.x + r_inner * t0.cos(), center.y - r_inner * t0.sin());
                    let i1 = pos2(center.x + r_inner * t1.cos(), center.y - r_inner * t1.sin());
                    tris.push([o0, o1, i1]);
                    tris.push([o0, i1, i0]);
                }
                out.prims.push(Prim::Tris { tris, fill: col });
            }

            // Needle
            let theta = std::f32::consts::PI * (1.0 - frac);
            let tip = pos2(center.x + (r_outer * 0.92) * theta.cos(), center.y - (r_outer * 0.92) * theta.sin());
            out.prims.push(Prim::Line { a: center, b: tip, w: 2.5, col: brand });
            out.prims.push(Prim::Circle { c: center, r: 4.5, fill: brand, ring: None });

            if let Some(tg) = target {
                let tf = ((*tg - *min) / span).clamp(0.0, 1.0) as f32;
                let tt = std::f32::consts::PI * (1.0 - tf);
                let p0 = pos2(center.x + r_inner * tt.cos(), center.y - r_inner * tt.sin());
                let p1 = pos2(center.x + (r_outer + 3.0) * tt.cos(), center.y - (r_outer + 3.0) * tt.sin());
                out.prims.push(Prim::Line { a: p0, b: p1, w: 2.0, col: ink });
            }
            push_text(&mut out, Role::Label, format!("{value:.1}"), pos2(center.x - 16.0, center.y - 22.0), 16.0, Face::Semibold, ink);
        }

        WaveAChart::Bullet { title, items } => {
            push_text(&mut out, Role::Title, title, pos2(rect.left() + 12.0, rect.top() + 8.0), 14.0, Face::Semibold, ink);
            let n = items.len().max(1);
            let row_h = (plot.height() / n as f32).clamp(24.0, 52.0);
            let bar_left = plot.left() + 84.0;
            let bar_span = (plot.right() - bar_left).max(40.0);

            for (i, it) in items.iter().enumerate() {
                let y0 = plot.top() + i as f32 * row_h + 6.0;
                let bh = (row_h - 14.0).max(10.0);
                let max_v = it.max.max(1e-6);
                push_text(&mut out, Role::Category, &it.label, pos2(plot.left(), y0 + bh * 0.15), 11.5, Face::Regular, ink);

                // Qualitative RAG bands
                let b0 = (it.bands[0].clamp(0.0, 1.0) as f32) * bar_span;
                let b1 = (it.bands[1].clamp(it.bands[0], 1.0) as f32) * bar_span;
                out.prims.push(Prim::Rect { rect: Rect::from_min_size(pos2(bar_left, y0), vec2(b0, bh)), fill: rgb32(pal.status.bad.soft), round: [2.0; 4] });
                out.prims.push(Prim::Rect { rect: Rect::from_min_size(pos2(bar_left + b0, y0), vec2(b1 - b0, bh)), fill: rgb32(pal.status.warn.soft), round: [0.0; 4] });
                out.prims.push(Prim::Rect { rect: Rect::from_min_size(pos2(bar_left + b1, y0), vec2(bar_span - b1, bh)), fill: rgb32(pal.status.good.soft), round: [0.0, 2.0, 0.0, 2.0] });

                // Actual value bar
                let vw = ((it.value / max_v).clamp(0.0, 1.0) as f32) * bar_span;
                let vr = Rect::from_min_size(pos2(bar_left, y0 + bh * 0.25), vec2(vw, bh * 0.5));
                out.prims.push(Prim::Rect { rect: vr, fill: brand, round: [2.0; 4] });

                // Target marker tick
                let tx = bar_left + ((it.target / max_v).clamp(0.0, 1.0) as f32) * bar_span;
                out.prims.push(Prim::Line { a: pos2(tx, y0 - 2.0), b: pos2(tx, y0 + bh + 2.0), w: 2.0, col: ink });
                out.marks.push(Mark {
                    rect: vr,
                    kind: MarkKind::Bar,
                    panel: 0,
                    series: 0,
                    category: i,
                    value: Some(it.value),
                    tip: format!("{}: {:.1} (target {:.1})", it.label, it.value, it.target),
                    slice: None,
                });
            }
        }

        WaveAChart::Radar { title, axes, series } => {
            push_text(&mut out, Role::Title, title, pos2(rect.left() + 12.0, rect.top() + 8.0), 14.0, Face::Semibold, ink);
            let k = axes.len().max(3);
            let radius = (plot.width().min(plot.height()) * 0.40).max(28.0);
            let center = plot.center();
            let max_v = series
                .iter()
                .flat_map(|(_, vs)| vs.iter().copied())
                .fold(1.0_f64, f64::max);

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

        WaveAChart::Pareto { title, categories, values } => {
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
                bar_label: "Value".into(),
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

        WaveAChart::SmallMultiples { title, panels, cols } => {
            push_text(&mut out, Role::Title, title, pos2(rect.left() + 12.0, rect.top() + 8.0), 14.0, Face::Semibold, ink);
            let n = panels.len().max(1);
            let c_cnt = (*cols).clamp(1, 4).min(n);
            let r_cnt = n.div_ceil(c_cnt);
            let gap = 10.0_f32;
            let cw = ((plot.width() - gap * (c_cnt as f32 - 1.0)) / c_cnt as f32).max(40.0);
            let ch = ((plot.height() - gap * (r_cnt as f32 - 1.0)) / r_cnt as f32).max(40.0);
            // Shared Y-scale across every small multiple
            let global_max = panels
                .iter()
                .flat_map(|(_, pts)| pts.iter().map(|(_, v)| *v))
                .fold(1.0_f64, f64::max);

            for (pi, (ptitle, pts)) in panels.iter().enumerate() {
                let col_i = pi % c_cnt;
                let row_i = pi / c_cnt;
                let cell = Rect::from_min_size(
                    pos2(plot.left() + col_i as f32 * (cw + gap), plot.top() + row_i as f32 * (ch + gap)),
                    vec2(cw, ch),
                );
                push_text(&mut out, Role::Label, ptitle, pos2(cell.left() + 4.0, cell.top() + 2.0), 11.0, Face::Semibold, ink);
                let inner = Rect::from_min_max(pos2(cell.left() + 4.0, cell.top() + 18.0), pos2(cell.right() - 4.0, cell.bottom() - 4.0));
                out.prims.push(Prim::Line { a: pos2(inner.left(), inner.bottom()), b: pos2(inner.right(), inner.bottom()), w: 1.0, col: grid });
                let m = pts.len().max(1);
                let mut screen_pts = Vec::with_capacity(m);
                for (i, (cat, val)) in pts.iter().enumerate() {
                    let x = inner.left() + (i as f32 / (m.saturating_sub(1).max(1)) as f32) * inner.width();
                    let y = inner.bottom() - ((*val / global_max).clamp(0.0, 1.0) as f32) * inner.height();
                    screen_pts.push((i, cat, *val, pos2(x, y)));
                }
                for w in screen_pts.windows(2) {
                    out.prims.push(Prim::Line { a: w[0].3, b: w[1].3, w: 2.0, col: brand });
                }
                for (i, cat, val, pt) in screen_pts {
                    out.marks.push(Mark {
                        rect: Rect::from_center_size(pt, vec2(6.0, 6.0)),
                        kind: MarkKind::Point,
                        panel: pi,
                        series: 0,
                        category: i,
                        value: Some(val),
                        tip: format!("{ptitle} · {cat}: {val:.1}"),
                        slice: None,
                    });
                }
            }
        }
    }

    out
}

/// Generates an ECharts JSON option for any OB3b Wave A chart using the active DS1 palette.
pub fn wave_a_echarts_option(chart: &WaveAChart, dark: bool) -> JsonValue {
    let pal = active_palette(dark);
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
        WaveAChart::Gauge { title, value, min, max, .. } => json!({
            "color": colors,
            "title": { "text": title },
            "series": [{ "type": "gauge", "min": min, "max": max, "data": [{ "value": value, "name": title }] }]
        }),
        WaveAChart::Bullet { title, items } => {
            let cats: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
            let vals: Vec<f64> = items.iter().map(|i| i.value).collect();
            let tgts: Vec<f64> = items.iter().map(|i| i.target).collect();
            json!({
                "color": colors,
                "title": { "text": title },
                "yAxis": { "type": "category", "data": cats },
                "xAxis": { "type": "value" },
                "series": [
                    { "name": "Actual", "type": "bar", "data": vals },
                    { "name": "Target", "type": "scatter", "data": tgts }
                ]
            })
        }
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
        WaveAChart::Pareto { title, categories, values } => {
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
                    { "name": "Value", "type": "bar", "data": sv },
                    { "name": "Cumulative %", "type": "line", "yAxisIndex": 1, "data": cum }
                ]
            })
        }
        WaveAChart::SmallMultiples { title, panels, .. } => {
            let ser: Vec<JsonValue> = panels
                .iter()
                .map(|(name, pts)| json!({ "name": name, "type": "line", "data": pts.iter().map(|(_, v)| *v).collect::<Vec<f64>>() }))
                .collect();
            json!({ "color": colors, "title": { "text": title }, "series": ser })
        }
    }
}
