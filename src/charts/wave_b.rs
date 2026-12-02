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

/// One task bar in a Gantt-style timeline (days offset from project day 0).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GanttTask {
    pub name: String,
    pub group: String,
    pub start_day: f64,
    pub end_day: f64,
    /// Optional completion percentage `0.0..=100.0`.
    pub progress_pct: Option<f64>,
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
    let pal = active_palette(dark);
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
                    "top": 72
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
        WaveBChart::GanttTimeline { title, tasks } => json!({
            "backgroundColor": bg,
            "color": series_hex,
            "title": { "text": title, "subtext": WaveBChart::HTML_FIRST_BADGE, "textStyle": { "color": ink }, "subtextStyle": { "color": muted } },
            "tooltip": { "trigger": "axis" },
            "xAxis": { "type": "value", "name": "Day" },
            "yAxis": { "type": "category", "inverse": true, "data": tasks.iter().map(|t| &t.name).collect::<Vec<_>>() },
            "series": [
                {
                    "name": "Start",
                    "type": "bar",
                    "stack": "gantt",
                    "itemStyle": { "color": "transparent" },
                    "data": tasks.iter().map(|t| t.start_day).collect::<Vec<_>>()
                },
                {
                    "name": "Duration",
                    "type": "bar",
                    "stack": "gantt",
                    "itemStyle": { "color": hex_str(pal.brand.brand), "borderRadius": 4 },
                    "data": tasks.iter().map(|t| (t.end_day - t.start_day).max(0.5)).collect::<Vec<_>>()
                }
            ]
        }),
    }
}

/// Build a native `ChartLayout` preview for any Wave B chart (for desktop canvas & PDF).
pub fn layout_wave_b(chart: &WaveBChart, width: f32, height: f32, dark: bool) -> ChartLayout {
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(width.max(240.0), height.max(180.0)));
    let mut out = blank_layout(rect, dark);
    let pal = active_palette(dark);
    let ink = rgb32(pal.text.primary);
    let muted = rgb32(pal.text.secondary);
    let good = rgb32(pal.status.good.fg);
    let bad = rgb32(pal.status.bad.fg);

    // Header + explicit HTML-first badge
    push_text(&mut out, Role::Title, chart.title(), pos2(14.0, 12.0), 13.0, Face::Semibold, ink);
    push_text(
        &mut out,
        Role::Subtitle,
        chart.badge(),
        pos2((rect.max.x - 140.0).max(160.0), 13.0),
        10.0,
        Face::Regular,
        muted,
    );

    let plot = Rect::from_min_max(pos2(56.0, 44.0), pos2(rect.max.x - 24.0, rect.max.y - 28.0));

    match chart {
        WaveBChart::Sunburst { roots, .. } => {
            let total: f64 = roots.iter().map(SunburstNode::total_value).sum::<f64>().max(1.0);
            let mut x = plot.min.x;
            for (i, node) in roots.iter().enumerate() {
                let frac = (node.total_value() / total) as f32;
                let w = (plot.width() * frac).max(6.0);
                let col = rgb32(pal.data.series[i % pal.data.series.len()]);
                let r = Rect::from_min_size(pos2(x, plot.min.y + 8.0), vec2((w - 2.0).max(2.0), plot.height() * 0.42));
                out.prims.push(Prim::Rect { rect: r, fill: col, round: [3.0; 4] });
                push_text(&mut out, Role::Label, &node.name, pos2(r.min.x + 4.0, r.center().y - 6.0), 10.0, Face::Semibold, Color32::WHITE);
                let mut cx = x;
                for child in &node.children {
                    let cfrac = (child.total_value() / total) as f32;
                    let cw = (plot.width() * cfrac).max(4.0);
                    let cr = Rect::from_min_size(
                        pos2(cx, plot.min.y + plot.height() * 0.54),
                        vec2((cw - 2.0).max(2.0), plot.height() * 0.36),
                    );
                    out.prims.push(Prim::Rect {
                        rect: cr,
                        fill: rgba32(pal.data.series[i % pal.data.series.len()], 180),
                        round: [2.0; 4],
                    });
                    cx += cw;
                }
                x += w;
            }
        }
        WaveBChart::CalendarHeatmap { entries, .. } => {
            let max_v = entries.iter().map(|(_, v)| *v).fold(1.0_f64, f64::max);
            let cols = 26usize;
            let rows = 7usize;
            let cw = (plot.width() / cols as f32).min(14.0);
            let ch = (plot.height() / rows as f32).min(14.0);
            for (idx, (_, val)) in entries.iter().take(cols * rows).enumerate() {
                let c = idx / rows;
                let r = idx % rows;
                let alpha = (40.0 + 215.0 * (*val / max_v).clamp(0.0, 1.0)) as u8;
                let cell = Rect::from_min_size(
                    pos2(plot.min.x + c as f32 * cw, plot.min.y + r as f32 * ch),
                    vec2((cw - 2.0).max(2.0), (ch - 2.0).max(2.0)),
                );
                out.prims.push(Prim::Rect {
                    rect: cell,
                    fill: rgba32(pal.brand.brand, alpha),
                    round: [2.0; 4],
                });
            }
        }
        WaveBChart::Candlestick { points, .. } => {
            if !points.is_empty() {
                let lo = points.iter().map(|p| p.low).fold(f64::INFINITY, f64::min);
                let hi = points.iter().map(|p| p.high).fold(f64::NEG_INFINITY, f64::max);
                let span = (hi - lo).max(1e-6);
                let step = plot.width() / points.len() as f32;
                for (i, p) in points.iter().enumerate() {
                    let cx = plot.min.x + step * (i as f32 + 0.5);
                    let y_of = |v: f64| plot.max.y - ((v - lo) / span) as f32 * plot.height();
                    let col = if p.close >= p.open { good } else { bad };
                    out.prims.push(Prim::Line {
                        a: pos2(cx, y_of(p.high)),
                        b: pos2(cx, y_of(p.low)),
                        w: 1.5,
                        col,
                    });
                    let y_top = y_of(p.open.max(p.close));
                    let y_bot = y_of(p.open.min(p.close)).max(y_top + 2.0);
                    let bw = (step * 0.55).clamp(4.0, 18.0);
                    out.prims.push(Prim::Rect {
                        rect: Rect::from_min_max(pos2(cx - bw * 0.5, y_top), pos2(cx + bw * 0.5, y_bot)),
                        fill: col,
                        round: [1.0; 4],
                    });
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
        WaveBChart::GanttTimeline { tasks, .. } => {
            if !tasks.is_empty() {
                let min_d = tasks.iter().map(|t| t.start_day).fold(f64::INFINITY, f64::min);
                let max_d = tasks.iter().map(|t| t.end_day).fold(f64::NEG_INFINITY, f64::max);
                let span = (max_d - min_d).max(1.0);
                let row_h = (plot.height() / tasks.len() as f32).min(28.0);
                for (i, t) in tasks.iter().enumerate() {
                    let y = plot.min.y + i as f32 * row_h + 3.0;
                    let x0 = plot.min.x + ((t.start_day - min_d) / span) as f32 * plot.width();
                    let x1 = plot.min.x + ((t.end_day - min_d) / span) as f32 * plot.width();
                    let col = rgb32(pal.data.series[i % pal.data.series.len()]);
                    let bar = Rect::from_min_max(pos2(x0, y), pos2(x1.max(x0 + 6.0), y + (row_h - 6.0).max(6.0)));
                    out.prims.push(Prim::Rect { rect: bar, fill: col, round: [3.0; 4] });
                    push_text(&mut out, Role::Category, &t.name, pos2(6.0, bar.center().y - 5.0), 10.0, Face::Regular, ink);
                }
            }
        }
    }

    out
}
