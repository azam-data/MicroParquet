//! Chart Wave B (HTML-first, clearly labelled) — Sunburst, Calendar Heatmap,
//! Candlestick, Slope Chart, and Gantt-style Timeline.
//!
//! Every Wave B chart:
//! - Carries an explicit `"HTML-first (ECharts)"` badge (`WaveBChart::badge()`).
//! - Generates a complete offline Apache ECharts 6.1.0 JSON option using DS1 tokens.
//! - Provides a native `ChartLayout` preview for the desktop canvas and PDF export.

use crate::charts::colours::ColourMap;
use crate::charts::layout::{ChartLayout, Face, LText, Prim, Role};
use crate::design::{active_palette, Rgb};
use crate::charts::wave_a::{fit_label, mix, num, push_centred, ring_tris, text_w};
use chrono::{Datelike, NaiveDate};
use egui::{pos2, vec2, Color32, Pos2, Rect};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as JsonValue};

fn rgb32(c: Rgb) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

fn rgba32(c: Rgb, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, a)
}

fn hex_str(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

/// Hierarchical node for a Sunburst chart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SunburstNode {
    pub name: String,
    pub value: Option<f64>,
    #[serde(default)]
    pub children: Vec<SunburstNode>,
}

impl SunburstNode {
    pub fn total_value(&self) -> f64 {
        if let Some(v) = self.value {
            v
        } else {
            self.children.iter().map(SunburstNode::total_value).sum()
        }
    }

    fn to_echarts_json(&self) -> JsonValue {
        let mut obj = serde_json::Map::new();
        obj.insert("name".into(), json!(self.name));
        if let Some(v) = self.value {
            obj.insert("value".into(), json!(v));
        }
        if !self.children.is_empty() {
            obj.insert(
                "children".into(),
                JsonValue::Array(self.children.iter().map(|c| c.to_echarts_json()).collect()),
            );
        }
        JsonValue::Object(obj)
    }
}

/// Single OHLC candle for a Candlestick chart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CandlestickPoint {
    pub label: String,
    pub open: f64,
    pub close: f64,
    pub low: f64,
    pub high: f64,
}

/// One series in a Slope Chart (start period -> end period).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlopeSeries {
    pub name: String,
    pub start: f64,
    pub end: f64,
}

/// One task bar in a Gantt-style timeline: days counted from the timeline's first day; the last day is part of the task.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GanttTask {
    pub name: String,
    pub start_day: i64,
    pub end_day: i64,
}

/// The day `YYYY-MM-DD` as a date (`None` when it is not one).
pub fn day(iso: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(iso, "%Y-%m-%d").ok()
}

/// A day as the app writes it: 05 Jan 2026.
pub fn day_text(d: NaiveDate) -> String {
    d.format("%d %b %Y").to_string()
}

/// `n` days after the ISO day `first`, written out.
pub fn day_after(first: &str, n: i64) -> String {
    day(first).and_then(|d| d.checked_add_signed(chrono::Duration::days(n))).map(day_text).unwrap_or_default()
}

/// Wave B HTML-first extended chart types.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum WaveBChart {
    Sunburst {
        title: String,
        roots: Vec<SunburstNode>,
    },
    CalendarHeatmap {
        title: String,
        year: i32,
        /// `(YYYY-MM-DD, value)` pairs.
        entries: Vec<(String, f64)>,
    },
    Candlestick {
        title: String,
        points: Vec<CandlestickPoint>,
    },
    SlopeChart {
        title: String,
        start_label: String,
        end_label: String,
        series: Vec<SlopeSeries>,
    },
    GanttTimeline {
        title: String,
        /// The first day of the timeline (`YYYY-MM-DD`), day 0 of the tasks.
        first_day: String,
        tasks: Vec<GanttTask>,
    },
}

impl WaveBChart {
    /// Explicit label reminding users that Wave B charts are HTML-first (full interactivity in ECharts).
    pub const HTML_FIRST_BADGE: &'static str = "HTML-first (ECharts)";

    pub fn badge(&self) -> &'static str {
        Self::HTML_FIRST_BADGE
    }

    pub fn title(&self) -> &str {
        match self {
            WaveBChart::Sunburst { title, .. }
            | WaveBChart::CalendarHeatmap { title, .. }
            | WaveBChart::Candlestick { title, .. }
            | WaveBChart::SlopeChart { title, .. }
            | WaveBChart::GanttTimeline { title, .. } => title,
        }
    }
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

fn push_text(
    out: &mut ChartLayout,
    role: Role,
    text: impl Into<String>,
    pos: Pos2,
    pt: f32,
    face: Face,
    colour: Color32,
) {
    let s = text.into();
    let est_w = (s.chars().count() as f32 * pt * 0.56).max(8.0);
    let r = Rect::from_min_size(pos, vec2(est_w, pt * 1.25));
    out.texts.push(LText {
        rect: r,
        text: s,
        pt,
        face,
        colour,
        angle: 0.0,
        role,
    });
}

/// Build an offline Apache ECharts 6.1.0 JSON option for any Wave B chart using DS1 tokens.
pub fn wave_b_echarts_option(chart: &WaveBChart, dark: bool) -> JsonValue {
    let pal = super::wave_a::drawing_palette(dark);
    let series_hex: Vec<String> = pal.data.series.iter().copied().map(hex_str).collect();
    let ink = hex_str(pal.text.primary);
    let muted = hex_str(pal.text.secondary);
    let bg = hex_str(pal.surfaces.surface);

    match chart {
        WaveBChart::Sunburst { title, roots } => json!({
            "backgroundColor": bg,
            "color": series_hex,
            "title": { "text": title, "subtext": WaveBChart::HTML_FIRST_BADGE, "textStyle": { "color": ink }, "subtextStyle": { "color": muted } },
            "tooltip": { "trigger": "item" },
            "series": [{
                "type": "sunburst",
                "radius": ["15%", "88%"],
                "data": roots.iter().map(|n| n.to_echarts_json()).collect::<Vec<_>>(),
                "label": { "rotate": "radial" }
            }]
        }),
        WaveBChart::CalendarHeatmap { title, year, entries } => {
            let min_v = entries.iter().map(|(_, v)| *v).fold(f64::INFINITY, f64::min);
            let max_v = entries.iter().map(|(_, v)| *v).fold(f64::NEG_INFINITY, f64::max);
            let (lo, hi) = if min_v.is_finite() && max_v.is_finite() {
                (min_v, max_v.max(min_v + 1.0))
            } else {
                (0.0, 100.0)
            };
            json!({
                "backgroundColor": bg,
                "title": { "text": title, "subtext": WaveBChart::HTML_FIRST_BADGE, "textStyle": { "color": ink }, "subtextStyle": { "color": muted } },
                "tooltip": { "position": "top" },
                "visualMap": {
                    "min": lo,
                    "max": hi,
                    "calculable": true,
                    "orient": "horizontal",
                    "left": "center",
                    "bottom": 8,
                    "inRange": { "color": [hex_str(pal.brand.soft), hex_str(pal.brand.brand)] }
                },
                "calendar": {
                    "range": year.to_string(),
                    "cellSize": ["auto", 16],
                    "top": 96
                },
                "series": [{
                    "type": "heatmap",
                    "coordinateSystem": "calendar",
                    "data": entries.iter().map(|(d, v)| json!([d, v])).collect::<Vec<_>>()
                }]
            })
        }
        WaveBChart::Candlestick { title, points } => json!({
            "backgroundColor": bg,
            "title": { "text": title, "subtext": WaveBChart::HTML_FIRST_BADGE, "textStyle": { "color": ink }, "subtextStyle": { "color": muted } },
            "tooltip": { "trigger": "axis", "axisPointer": { "type": "cross" } },
            "xAxis": { "type": "category", "data": points.iter().map(|p| &p.label).collect::<Vec<_>>() },
            "yAxis": { "scale": true },
            "series": [{
                "type": "candlestick",
                "data": points.iter().map(|p| json!([p.open, p.close, p.low, p.high])).collect::<Vec<_>>(),
                "itemStyle": {
                    "color": hex_str(pal.status.good.fg),
                    "color0": hex_str(pal.status.bad.fg),
                    "borderColor": hex_str(pal.status.good.fg),
                    "borderColor0": hex_str(pal.status.bad.fg)
                }
            }]
        }),
        WaveBChart::SlopeChart {
            title,
            start_label,
            end_label,
            series,
        } => json!({
            "backgroundColor": bg,
            "color": series_hex,
            "title": { "text": title, "subtext": WaveBChart::HTML_FIRST_BADGE, "textStyle": { "color": ink }, "subtextStyle": { "color": muted } },
            "tooltip": { "trigger": "axis" },
            "legend": { "bottom": 4 },
            "xAxis": { "type": "category", "boundaryGap": false, "data": [start_label, end_label] },
            "yAxis": { "type": "value" },
            "series": series.iter().map(|s| json!({
                "name": s.name,
                "type": "line",
                "symbolSize": 8,
                "lineStyle": { "width": 2.5 },
                "data": [s.start, s.end]
            })).collect::<Vec<_>>()
        }),
        WaveBChart::GanttTimeline { title, first_day, tasks } => json!({
            "backgroundColor": bg,
            "color": series_hex,
            "title": { "text": title, "subtext": WaveBChart::HTML_FIRST_BADGE, "textStyle": { "color": ink }, "subtextStyle": { "color": muted } },
            "tooltip": { "trigger": "axis", "axisPointer": { "type": "shadow" } },
            "grid": { "containLabel": true },
            "xAxis": { "type": "value", "name": format!("Days from {}", day_after(first_day, 0)), "nameLocation": "middle", "nameGap": 28 },
            "yAxis": {
                "type": "category",
                "inverse": true,
                "data": tasks.iter().map(|t| format!("{} ({} to {})", t.name, day_after(first_day, t.start_day), day_after(first_day, t.end_day))).collect::<Vec<_>>()
            },
            "series": [
                {
                    "name": "Start (day)",
                    "type": "bar",
                    "stack": "gantt",
                    "itemStyle": { "color": "transparent" },
                    "data": tasks.iter().map(|t| t.start_day).collect::<Vec<_>>()
                },
                {
                    "name": "Days",
                    "type": "bar",
                    "stack": "gantt",
                    "itemStyle": { "color": hex_str(pal.brand.brand), "borderRadius": 4 },
                    "data": tasks.iter().map(|t| t.end_day - t.start_day + 1).collect::<Vec<_>>()
                }
            ]
        }),
    }
}

/// Build a native `ChartLayout` preview for any Wave B chart (for desktop canvas & PDF).
pub fn layout_wave_b(chart: &WaveBChart, width: f32, height: f32, dark: bool) -> ChartLayout {
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(width.max(240.0), height.max(180.0)));
    let mut out = blank_layout(rect, dark);
    let pal = super::wave_a::drawing_palette(dark);
    let ink = rgb32(pal.text.primary);
    let muted = rgb32(pal.text.secondary);
    let good = rgb32(pal.status.good.fg);
    let bad = rgb32(pal.status.bad.fg);

    push_text(&mut out, Role::Title, chart.title(), pos2(14.0, 12.0), 13.0, Face::Semibold, ink);

    let plot = Rect::from_min_max(pos2(56.0, 44.0), pos2(rect.max.x - 24.0, rect.max.y - 28.0));

    match chart {
        WaveBChart::Sunburst { roots, .. } => {
            // two rings from 12 o'clock: the first level inside, the second outside, each slice as wide as its value
            let total: f64 = roots.iter().map(SunburstNode::total_value).sum::<f64>().max(1e-9);
            let c = pos2(rect.center().x, (plot.min.y - 14.0 + rect.max.y) / 2.0);
            let r = ((rect.max.y - plot.min.y + 14.0) / 2.0 - 6.0).min(rect.width() / 2.0 - 12.0).max(24.0);
            let mut slice = |r_in: f32, r_out: f32, f0: f64, f1: f64, name: &str, fill: Color32, text: Color32| {
                let (f0, f1) = (f0 as f32 * 2.0 + 0.5, f1 as f32 * 2.0 + 0.5);
                // a thin gap in the surface colour between slices
                let trim = (0.8 / (std::f32::consts::PI * r_out)).min((f1 - f0) * 0.2);
                out.prims.push(Prim::Tris { tris: ring_tris(c, r_out - 0.8, r_in + 0.8, f0 + trim, f1 - trim), fill });
                let (mid, rm) = (std::f32::consts::PI * (1.0 - (f0 + f1) / 2.0), (r_in + r_out) / 2.0);
                let shown = fit_label(name, r_out - r_in - 6.0, 9.5);
                // the name is written where the slice is wide enough for a line of it
                if (f1 - f0) * std::f32::consts::PI * rm > text_w(&shown, 9.5).min(26.0) && shown.chars().count() > 2 {
                    push_centred(&mut out, Role::Label, &shown, c.x + rm * mid.cos(), c.y - rm * mid.sin() - 6.0, 9.5, Face::Semibold, text);
                }
            };
            let mut from = 0.0_f64;
            for (i, node) in roots.iter().enumerate() {
                let to = from + node.total_value() / total;
                let base = pal.data.series[i % pal.data.series.len()];
                slice(r * 0.24, r * 0.62, from, to, &node.name, rgb32(base), Color32::WHITE);
                let mut f = from;
                for child in &node.children {
                    let g = f + child.total_value() / total;
                    slice(r * 0.62, r, f, g, &child.name, mix(base, pal.surfaces.surface, 0.36), ink);
                    f = g;
                }
                from = to;
            }
        }
        WaveBChart::CalendarHeatmap { year, entries, .. } => {
            let (lo, hi) = entries.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (_, v)| (a.min(*v), b.max(*v)));
            // a week is a column (Sunday on top), a day is a cell at its own place in the year
            let first = NaiveDate::from_ymd_opt(*year, 1, 1).map(|d| d.weekday().num_days_from_sunday() as f32).unwrap_or(0.0);
            let grid = Rect::from_min_max(pos2(40.0, plot.min.y + 8.0), pos2(rect.max.x - 12.0, rect.max.y - 30.0));
            let side = (grid.width() / 54.0).min(grid.height() / 7.0);
            let cell_of = |d: NaiveDate| {
                let n = d.ordinal0() as f32 + first;
                Rect::from_min_size(pos2(grid.min.x + (n / 7.0).floor() * side, grid.min.y + (n % 7.0) * side), vec2((side - 1.5).max(1.5), (side - 1.5).max(1.5)))
            };
            for (i, name) in ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].iter().enumerate().filter(|(i, _)| side >= 11.0 || i % 2 == 1) {
                push_text(&mut out, Role::Axis, *name, pos2(12.0, grid.min.y + i as f32 * side + side / 2.0 - 6.0), 9.0, Face::Regular, muted);
            }
            let mut d = NaiveDate::from_ymd_opt(*year, 1, 1);
            while let Some(x) = d.filter(|x| x.year() == *year) {
                out.prims.push(Prim::Rect { rect: cell_of(x), fill: rgba32(pal.lines.border_subtle, 90), round: [2.0; 4] });
                if x.day() == 1 {
                    push_text(&mut out, Role::Axis, x.format("%b").to_string(), pos2(cell_of(x).min.x, grid.min.y - 14.0), 9.0, Face::Regular, muted);
                }
                d = x.succ_opt();
            }
            for (iso, val) in entries {
                let Some(x) = day(iso).filter(|x| x.year() == *year) else { continue };
                let f = if hi > lo { (val - lo) / (hi - lo) } else { 1.0 };
                out.prims.push(Prim::Rect { rect: cell_of(x), fill: rgba32(pal.brand.brand, (55.0 + 200.0 * f) as u8), round: [2.0; 4] });
            }
            if hi >= lo {
                let y = (grid.min.y + side * 7.0 + 8.0).min(rect.max.y - 18.0);
                push_text(&mut out, Role::Footnote, format!("{year} \u{b7} lightest {} \u{b7} darkest {}", num(lo), num(hi)), pos2(grid.min.x, y), 10.0, Face::Regular, muted);
            }
        }
        WaveBChart::Candlestick { points, .. } => {
            if !points.is_empty() {
                let lo = points.iter().map(|p| p.low).fold(f64::INFINITY, f64::min);
                let hi = points.iter().map(|p| p.high).fold(f64::NEG_INFINITY, f64::max);
                let span = if hi > lo { hi - lo } else { 1.0 };
                let ticks: Vec<f64> = (0..=4).map(|g| lo + span * g as f64 / 4.0).collect();
                let dec = crate::numfmt::true_tick_decimals(&ticks);
                let shown: Vec<String> = ticks.iter().map(|v| crate::models::format_with_commas(*v, dec)).collect();
                let left = 12.0 + shown.iter().map(|s| text_w(s, 10.0)).fold(0.0, f32::max);
                let plot = Rect::from_min_max(pos2(left + 6.0, plot.min.y), pos2(rect.max.x - 12.0, plot.max.y));
                let y_of = |v: f64| plot.max.y - ((v - lo) / span) as f32 * plot.height();
                for (v, s) in ticks.iter().copied().zip(shown) {
                    out.prims.push(Prim::Line { a: pos2(plot.min.x, y_of(v)), b: pos2(plot.max.x, y_of(v)), w: 1.0, col: rgba32(pal.lines.border_subtle, 155) });
                    push_text(&mut out, Role::Tick, s, pos2(8.0, y_of(v) - 6.0), 10.0, Face::Regular, muted);
                }
                let step = plot.width() / points.len() as f32;
                let widest = points.iter().map(|p| text_w(&p.label, 10.0)).fold(0.0, f32::max);
                let every = ((widest + 6.0) / step).ceil().max(1.0) as usize;
                for (i, p) in points.iter().enumerate() {
                    let cx = plot.min.x + step * (i as f32 + 0.5);
                    let col = if p.close >= p.open { good } else { bad };
                    out.prims.push(Prim::Line {
                        a: pos2(cx, y_of(p.high)),
                        b: pos2(cx, y_of(p.low)),
                        w: 1.5,
                        col,
                    });
                    let y_top = y_of(p.open.max(p.close));
                    let y_bot = y_of(p.open.min(p.close)).max(y_top + 2.0);
                    let bw = (step * 0.55).clamp(2.0, 18.0);
                    out.prims.push(Prim::Rect {
                        rect: Rect::from_min_max(pos2(cx - bw * 0.5, y_top), pos2(cx + bw * 0.5, y_bot)),
                        fill: col,
                        round: [1.0; 4],
                    });
                    if i % every == 0 {
                        push_centred(&mut out, Role::Category, &p.label, cx, plot.max.y + 6.0, 10.0, Face::Regular, muted);
                    }
                }
            }
        }
        WaveBChart::SlopeChart { start_label, end_label, series, .. } => {
            let lo = series.iter().flat_map(|s| [s.start, s.end]).fold(f64::INFINITY, f64::min);
            let hi = series.iter().flat_map(|s| [s.start, s.end]).fold(f64::NEG_INFINITY, f64::max);
            let span = (hi - lo).max(1e-6);
            let x0 = plot.min.x + 24.0;
            let x1 = plot.max.x - 24.0;
            let y_of = |v: f64| plot.max.y - ((v - lo) / span) as f32 * plot.height();
            push_text(&mut out, Role::Category, start_label, pos2(x0 - 14.0, plot.max.y + 4.0), 10.0, Face::Regular, muted);
            push_text(&mut out, Role::Category, end_label, pos2(x1 - 14.0, plot.max.y + 4.0), 10.0, Face::Regular, muted);
            for (i, s) in series.iter().enumerate() {
                let col = rgb32(pal.data.series[i % pal.data.series.len()]);
                let a = pos2(x0, y_of(s.start));
                let b = pos2(x1, y_of(s.end));
                out.prims.push(Prim::Line { a, b, w: 2.0, col });
                out.prims.push(Prim::Rect {
                    rect: Rect::from_center_size(a, vec2(7.0, 7.0)),
                    fill: col,
                    round: [3.5; 4],
                });
                out.prims.push(Prim::Rect {
                    rect: Rect::from_center_size(b, vec2(7.0, 7.0)),
                    fill: col,
                    round: [3.5; 4],
                });
            }
        }
        WaveBChart::GanttTimeline { first_day, tasks, .. } => {
            if !tasks.is_empty() {
                let days = (tasks.iter().map(|t| t.end_day).max().unwrap_or(0) + 1).max(1);
                let names = tasks.iter().map(|t| text_w(&t.name, 10.0)).fold(0.0, f32::max).min(rect.width() * 0.3);
                let plot = Rect::from_min_max(pos2(12.0 + names + 8.0, plot.min.y), pos2(rect.max.x - 16.0, plot.max.y));
                let row_h = (plot.height() / tasks.len() as f32).min(28.0);
                let x_of = |d: i64| plot.min.x + d as f32 / days as f32 * plot.width();
                let marks = ((plot.width() / 90.0).floor() as i64).clamp(1, 6).min(days);
                for g in 0..marks {
                    let d = days * g / marks;
                    out.prims.push(Prim::Line { a: pos2(x_of(d), plot.min.y), b: pos2(x_of(d), plot.min.y + row_h * tasks.len() as f32), w: 1.0, col: rgba32(pal.lines.border_subtle, 155) });
                    push_text(&mut out, Role::Axis, day_after(first_day, d), pos2(x_of(d) + 2.0, plot.min.y + row_h * tasks.len() as f32 + 6.0), 10.0, Face::Regular, muted);
                }
                for (i, t) in tasks.iter().enumerate() {
                    let y = plot.min.y + i as f32 * row_h + row_h * 0.12;
                    let col = rgb32(pal.data.series[i % pal.data.series.len()]);
                    let bar = Rect::from_min_max(pos2(x_of(t.start_day), y), pos2(x_of(t.end_day + 1).max(x_of(t.start_day) + 2.0), y + row_h * 0.76));
                    out.prims.push(Prim::Rect { rect: bar, fill: col, round: [3.0; 4] });
                    // a name is written where a line of it fits its row
                    if row_h >= 11.0 {
                        push_text(&mut out, Role::Category, fit_label(&t.name, names, 10.0), pos2(12.0, bar.center().y - 6.0), 10.0, Face::Regular, ink);
                    }
                }
            }
        }
    }

    out
}
