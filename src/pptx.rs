//! The PowerPoint export (Phase 10 X1): one item per slide, written with the `zip` crate (Deflate).
//!
//! A chart is a real DrawingML chart part with an embedded workbook, so it can be edited in PowerPoint; a pivot is a native table;
//! a KPI card is shapes and text. Every number comes from `ItemData` (the one compute path) and is shown the way the app shows it:
//! money in the item's unit, counts whole, averages and shares as they are. A chart this file cannot draw as a chart is a table with a
//! line saying so, never a different chart.

use crate::charts::data::{waterfall_from_data, ChartData, StepKind};
use crate::charts::looks::{with_palette, LineShape, RoundShape};
use crate::charts::spec::{ChartKind, Stack};
use crate::dashboard::*;
use crate::kpi::{KpiSpec, KpiUnit, ThresholdColour, Tone};
use crate::models::format_with_commas;
use crate::report_html::{measure_scale, measure_unit};
use anyhow::{bail, Context, Result};
use std::io::{Cursor, Write};

/// The slide size in EMU (13.333 × 7.5 in).
pub const SLIDE_W: i64 = 12_192_000;
pub const SLIDE_H: i64 = 6_858_000;
/// A package over this many bytes is refused (the zip format's own limit without zip64).
pub const MAX_PACKAGE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
/// Rows of a pivot per slide; a longer pivot continues on the next slide.
pub const TABLE_ROWS_PER_SLIDE: usize = 16;

/// One slide: an item with its numbers.
#[derive(Clone, Debug)]
pub struct PptxSlide {
    pub title: String,
    pub data: ItemData,
    /// The money unit of the item: divisor, decimals, short name ("Cr").
    pub scale: (f64, usize, String),
    /// A KPI card's settings and the dashboard's default money unit.
    pub kpi: Option<(KpiSpec, KpiUnit)>,
    /// "As of 31 Oct 2026 · Filters: Wing = Islami" (see `footnote`).
    pub footnote: String,
}

#[derive(Clone, Debug)]
pub struct PptxPlan {
    pub title: String,
    pub slides: Vec<PptxSlide>,
    /// The design picture (PNG) as the slides' background, when the owner picked "Use design as slide background".
    pub background: Option<Vec<u8>>,
}

/// The footnote of a slide: the as-of date and the filters in force.
pub fn footnote(as_of: &str, filters: &[String], notes: &[String]) -> String {
    let f = if filters.is_empty() { "none".to_string() } else { filters.join("; ") };
    let mut s = format!("As of {} \u{b7} Filters: {}", as_of, f);
    for n in notes {
        s.push_str(" \u{b7} ");
        s.push_str(n);
    }
    s
}

// ------------------------------------------------------------------------------------------------ what a slide holds

pub(crate) enum Body {
    Chart(ChartPart),
    Table { head: Vec<String>, rows: Vec<Vec<String>>, indent: Vec<usize>, bold: Vec<bool>, note: Option<String> },
    Kpi { value: String, value_colour: Option<u32>, change: String, change_colour: Option<u32>, words: String, period: String, reason: Option<String>, spark: Option<ChartPart>, target: String, graphic: Option<crate::kpi::Graphic> },
    Note(String),
    /// A text box of the dashboard: one slide with the words as typed.
    Text { text: String, size_hundredths_pt: u32, bold: bool, algn: &'static str },
    /// A picture of the dashboard: one slide with the picture, as wide as it can be.
    Image { png: Vec<u8>, w: u32, h: u32, alt: String },
    /// A chart PowerPoint has no type for: the app's own drawing as shapes.
    Drawing(Box<crate::charts::extended::ExtendedData>),
}

#[derive(Clone)]
pub(crate) struct Series {
    pub(crate) name: String,
    pub(crate) values: Vec<Option<f64>>,
    pub(crate) colour: u32,
    /// A colour for each point (a visual's Style Preset colours every bar); empty = `colour` for all.
    pub(crate) points: Vec<u32>,
    /// Waterfall's invisible base series.
    pub(crate) hidden: bool,
}

#[derive(Clone)]
pub(crate) struct ChartPart {
    pub(crate) kind: &'static str,
    pub(crate) grouping: &'static str,
    pub(crate) horizontal: bool,
    pub(crate) categories: Vec<String>,
    pub(crate) series: Vec<Series>,
    pub(crate) unit: String,
    pub(crate) numfmt: &'static str,
    /// The series (by index) drawn against a second value axis on the right, in `unit2`: measures in another unit than the first.
    pub(crate) secondary: Vec<usize>,
    pub(crate) unit2: String,
    /// A card's sparkline: no axes, gridlines or legend.
    pub(crate) mini: bool,
    /// The kind the series on the second axis are drawn as ("line" over bars: a combo or Pareto chart); empty = the same as `kind`.
    pub(crate) second_kind: &'static str,
    /// How the axes are written (v6 V2): category names cut with "…", every n-th, ticks in the unit.
    pub(crate) fit: AxisFit,
    /// Its lines are drawn as curves.
    pub(crate) smooth: bool,
    /// v6 T6: a bullet. Its last series is then the targets, unseen but for their ticks.
    pub(crate) bullet: Option<BulletPart>,
}

/// The ticks of a bullet's targets, and the ends of the value axis.
#[derive(Clone)]
pub(crate) struct BulletPart {
    tick: crate::charts::bullet::OfficeTick,
    lo: f64,
    hi: f64,
}

/// The room a chart has, which decides how its names and ticks are written. `FULL` is a chart alone on a dashboard's slide.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChartRoom {
    /// The width of the category axis, in points: the frame less the value axis.
    pub(crate) axis_w: f32,
    /// The height of the plot, in points.
    pub(crate) plot_h: f64,
    /// The size of the chart's text.
    pub(crate) pt: f32,
    /// Write each bar's value at its end, as the app draws it.
    pub(crate) values: bool,
    /// A chart on a slide of the Slides page: names on two lines before they are cut, the first bar of a lying chart on top, and a
    /// combo's line above its bars.
    pub(crate) deck: bool,
}

impl ChartRoom {
    pub(crate) const FULL: ChartRoom = ChartRoom { axis_w: CHART_AXIS_W_PT, plot_h: PLOT_H_PT, pt: CHART_TEXT_PT, values: false, deck: false };
}

/// The height of the plot of a slide chart, in points: the chart frame less the axis and its title.
const PLOT_H_PT: f64 = ((SLIDE_H - 2 * MARGIN - TITLE_H - FOOT_H) / 12_700) as f64 - 50.0;

/// The targets of a bullet over its bars as dark ticks (`bullet::OfficeTick`); the value axis says what they are.
fn with_ticks(mut part: ChartPart, b: &crate::charts::bullet::Bullet, div: f64, dec: usize, room: &ChartRoom) -> ChartPart {
    let targets: Vec<Option<f64>> = b.targets.iter().map(|t| scaled(*t, div)).collect();
    let unit = part.unit.clone();
    let note = b.note(|v| format!("{} {unit}", format_with_commas(v / div, dec)).trim_end().to_string());
    part.unit = if unit.is_empty() { note } else { format!("{unit} \u{b7} {note}") };
    let bars = part.series.first().map(|s| s.values.clone()).unwrap_or_default();
    let (lo, hi) = bars.iter().chain(&targets).flatten().fold((0.0f64, 0.0f64), |(a, z), v| (a.min(*v), z.max(*v)));
    let (ends, step) = crate::charts::axis::nice_ticks(lo, hi, 6);
    let (Some(lo), Some(hi)) = (ends.first().copied(), ends.last().copied()) else { return part };
    if targets.iter().all(|t| t.is_none()) {
        return part;
    }
    part.bullet = Some(BulletPart { tick: crate::charts::bullet::office_tick(targets.len(), room.plot_h, lo, hi), lo, hi });
    part.series.push(Series { name: b.name(), values: targets, colour: 0xffffff, points: Vec::new(), hidden: true });
    part.fit.major = part.fit.major.or(Some(step));
    part
}

/// The v6 V2 rule for a slide chart (the app's, at the width of a slide chart): category names full, else cut with "…" (the
/// full names stay in the chart's data sheet), only every n-th when even cut names would touch; the value axis in round steps
/// with the unit after each tick ("600M", "12.5 Cr"), decimals added only until no two ticks read the same.
#[derive(Clone, Debug, Default)]
pub(crate) struct AxisFit {
    /// The names as written (empty = the categories as they are).
    pub(crate) shown: Vec<String>,
    /// Every n-th category name is written (0 or 1 = all).
    pub(crate) skip: usize,
    /// The step between value-axis ticks, in the unit.
    pub(crate) major: Option<f64>,
    /// The value axis's number format when it carries a unit.
    pub(crate) numfmt: Option<String>,
    /// The size of the chart's text in points (0: the usual 12).
    pub(crate) pt: f32,
    /// The number format of the values written at the bars' ends or beside the line, by axis; empty writes none.
    pub(crate) values: [String; 2],
    /// The highest value of the first axis; `None` leaves it to PowerPoint.
    pub(crate) top: Option<f64>,
    /// The first category of a lying chart is at its top.
    pub(crate) first_on_top: bool,
}

/// The size of the text in a slide chart (its `defRPr sz`), in points.
const CHART_TEXT_PT: f32 = 12.0;
/// The room a slide chart's category axis has, in points: the chart frame less the value axis.
const CHART_AXIS_W_PT: f32 = ((SLIDE_W - 2 * MARGIN) / 12_700) as f32 - 60.0;
/// The share of the frame horizontal bars keep for their names.
const CHART_NAMES_SHARE: f32 = 0.3;

/// Applies the v6 V2 rule to a slide chart whose amounts were divided by `div`.
fn fit_axes(mut part: ChartPart, div: f64, room: &ChartRoom) -> ChartPart {
    use crate::charts::layout::{ApproxMeasure, Measure};
    if is_round(part.kind) || part.mini || part.categories.is_empty() {
        return part;
    }
    part.fit.pt = room.pt;
    part.fit.values = value_formats(&part, room);
    let m = ApproxMeasure;
    let wf = |s: &str| -> f32 { m.size(s, room.pt, false).x };
    if part.horizontal {
        part.fit.shown = part.categories.iter().map(|c| crate::charts::catlabels::fit_label(c, room.axis_w * CHART_NAMES_SHARE, &wf)).collect();
        part.fit.skip = 1;
        part.fit.first_on_top = room.deck;
    } else if room.deck && part.categories.iter().all(|c| {
        let each = room.axis_w / part.categories.len() as f32 - 6.0;
        let lines = crate::charts::axis::wrap_text(c, each, &wf);
        lines.len() <= 2 && lines.iter().all(|l| wf(l) <= each)
    }) {
        // PowerPoint writes a name on two lines by itself
        part.fit.shown = part.categories.clone();
        part.fit.skip = 1;
    } else {
        let pl = crate::charts::catlabels::plan(&part.categories, room.axis_w / part.categories.len() as f32, &wf, room.pt);
        part.fit.shown = pl.labels;
        part.fit.skip = pl.step;
    }
    if part.grouping == "percentStacked" {
        // the axis of a 100% chart runs from 0 to 1, written as 0% to 100%: no unit of its own
        part.unit = String::new();
        part.fit.numfmt = Some("0%".to_string());
        part.fit.major = Some(0.2);
        return part;
    }
    if room.deck && part.second_kind == "line" && part.grouping == "clustered" {
        let hi = part.series.iter().enumerate().filter(|(i, _)| !part.secondary.contains(i)).flat_map(|(_, s)| s.values.iter().flatten()).fold(0.0f64, |a, v| a.max(*v));
        let (ticks, step) = crate::charts::axis::nice_ticks(0.0, hi * crate::charts::tokens::proto::COMBO_ROOM, 6);
        if let Some(top) = ticks.last().copied().filter(|t| *t > 0.0) {
            (part.fit.top, part.fit.major) = (Some(top), Some(step));
        }
    }
    let suffix = crate::numfmt::chart_suffix(div);
    if suffix.is_empty() || part.unit == "%" {
        return part;
    }
    let (step, d) = round_step(&part, false);
    part.fit.numfmt = Some(format!("{}\"{}\"", with_decimals(d), suffix));
    part.fit.major = part.fit.major.or(Some(step));
    part
}

/// The number formats of the values at the bars' ends (and beside the second axis's line), where they have the room.
fn value_formats(part: &ChartPart, room: &ChartRoom) -> [String; 2] {
    if !room.values || part.mini || part.horizontal && part.categories.len() > 12 || part.grouping == "stacked" || part.grouping == "percentStacked" || part.bullet.is_some() {
        return Default::default();
    }
    let bars = part.series.iter().enumerate().filter(|(i, _)| !part.secondary.contains(i)).count().max(1);
    [false, true].map(|second| {
        let vals: Vec<f64> = part.series.iter().enumerate().filter(|(i, s)| part.secondary.contains(i) == second && !s.hidden).flat_map(|(_, s)| s.values.iter().flatten().copied()).collect();
        let top = vals.iter().fold(0.0f64, |a, v| a.max(v.abs()));
        let d = if vals.iter().all(|v| v.fract() == 0.0) || top >= 1000.0 { 0 } else if top >= 100.0 { 1 } else { 2 };
        let width = vals.iter().map(|v| text_w(&crate::models::format_with_commas(*v, d), room.pt, false) / 12_700.0).fold(0.0, f32::max);
        let each = room.axis_w / (part.categories.len().max(1) * if second { 1 } else { bars }) as f32;
        if vals.is_empty() || (!part.horizontal && width + 4.0 > each) { String::new() } else { with_decimals(d) }
    })
}

/// A number format with thousands separators and `d` decimals.
fn with_decimals(d: usize) -> String {
    if d == 0 { "#,##0".to_string() } else { format!("#,##0.{}", "0".repeat(d)) }
}

/// The step between the ticks of a value axis (the second one: the right axis) and the decimals its labels need to say their
/// own value.
fn round_step(part: &ChartPart, second: bool) -> (f64, usize) {
    // the extent of the axis: the bars' ends (a stack's positive and negative sums, an unseen base among them)
    let on: Vec<&Series> = part.series.iter().enumerate().filter(|(i, _)| part.secondary.contains(i) == second).map(|(_, s)| s).collect();
    let (mut lo, mut hi) = (0.0f64, 0.0f64);
    for k in 0..part.categories.len() {
        let vals = on.iter().filter_map(|s| s.values.get(k).copied().flatten());
        if part.grouping == "stacked" && !second {
            let (p, n): (Vec<f64>, Vec<f64>) = vals.partition(|v| *v >= 0.0);
            hi = hi.max(p.iter().sum());
            lo = lo.min(n.iter().sum());
        } else {
            for v in vals {
                hi = hi.max(v);
                lo = lo.min(v);
            }
        }
    }
    let (ticks, step) = crate::charts::axis::nice_ticks(lo, hi, 6);
    // whole numbers (a count) have no half
    if step < 1.0 && on.iter().flat_map(|s| s.values.iter().flatten()).all(|v| v.fract() == 0.0) {
        return (1.0, 0);
    }
    (step, crate::numfmt::distinct_tick_decimals(&ticks, crate::charts::axis::decimals_for_step(step)))
}

/// The number format and step of a value axis with no unit in its labels: `base`'s decimals, more when the step needs them.
fn plain_axis(part: &ChartPart, second: bool, base: &str) -> (String, f64) {
    let (step, d) = round_step(part, second);
    let has = base.split_once('.').map_or(0, |(_, t)| t.len());
    (with_decimals(d.max(has)), step)
}

fn plain(s: &str) -> String {
    s.to_string()
}

fn colour_of(i: usize) -> u32 {
    crate::charts::tokens::series_colour(i.min(crate::charts::tokens::SLOTS - 1), false).unwrap_or(0x2a78d6)
}

fn money_fmt(unit: &str) -> &'static str {
    if unit.is_empty() {
        "#,##0"
    } else {
        "#,##0.00"
    }
}

fn scaled(v: Option<f64>, div: f64) -> Option<f64> {
    v.filter(|x| x.is_finite()).map(|x| x / div)
}

fn table_of_chart(c: &ChartData, scale: &(f64, usize, String), why: &str) -> Body {
    let (div, dec) = measure_scale(&c.spec, 0, scale);
    let head: Vec<String> = std::iter::once(String::new()).chain(c.series.iter().map(|s| if s.is_empty() { c.measure_names.first().cloned().unwrap_or_default() } else { s.clone() })).collect();
    let rows: Vec<Vec<String>> = c
        .categories
        .iter()
        .enumerate()
        .map(|(i, cat)| std::iter::once(cat.clone()).chain(c.values.iter().map(|r| r.get(i).copied().flatten().map(|v| format_with_commas(v / div, dec)).unwrap_or_default())).collect())
        .collect();
    let n = rows.len();
    Body::Table { head, rows, indent: vec![0; n], bold: vec![false; n], note: Some(why.to_string()) }
}

/// A chart of the parts of a whole: no axes, a colour and a legend entry for each part.
fn is_round(kind: &str) -> bool {
    matches!(kind, "donut" | "pie")
}

pub(crate) fn chart_body(c: &ChartData, scale: &(f64, usize, String), room: &ChartRoom) -> Body {
    with_palette(c.spec.palette, || chart_body_in_palette(c, scale, room))
}

fn chart_body_in_palette(c: &ChartData, scale: &(f64, usize, String), room: &ChartRoom) -> Body {
    // v6 P3: a Python chart goes on the slide as its picture (the same one the app and the PDF show)
    if let Some(p) = &c.picture {
        return match p.png() {
            Ok(png) => Body::Image { png, w: p.w, h: p.h, alt: crate::charts::layout::chart_title(c) },
            Err(e) => Body::Note(format!("{:#}", e)),
        };
    }
    let bullet = crate::charts::bullet::of(c);
    let bars = bullet.as_ref().map(|b| b.bars(c));
    let c = bars.as_ref().unwrap_or(c);
    let spec = &c.spec;
    match spec.kind {
        ChartKind::Bar | ChartKind::Line | ChartKind::Area => {
            let m = c.measure_names.len().max(1);
            let units: Vec<String> = (0..m).map(|k| measure_unit(spec, k, scale)).collect();
            let mut series = Vec::new();
            let mut secondary: Vec<usize> = Vec::new();
            for (k, vals) in std::iter::once(&c.values).chain(c.extra.iter().map(|e| &e.values)).enumerate() {
                let (div, _) = measure_scale(spec, k, scale);
                for (j, row) in vals.iter().enumerate() {
                    let s = c.series.get(j).cloned().unwrap_or_default();
                    let mname = c.measure_names.get(k).cloned().unwrap_or_default();
                    let name = if m > 1 { if s.is_empty() { mname } else { format!("{} \u{b7} {}", s, mname) } } else if s.is_empty() { mname } else { s };
                    if units[k] != units[0] {
                        secondary.push(series.len());
                    }
                    series.push(Series { name, values: row.iter().map(|v| scaled(*v, div)).collect(), colour: colour_of(series.len()), points: Vec::new(), hidden: false });
                }
            }
            // a visual's own colours; a combo is one chart, its second value a line on the right axis, as in the app
            if let Some(cols) = crate::charts::visual_draw::export_colours(c) {
                if let Some(first) = series.first_mut() {
                    first.colour = cols.first().copied().unwrap_or(first.colour);
                    first.points = if spec.kind == ChartKind::Bar { cols } else { Vec::new() };
                }
            }
            let line = crate::charts::visual_draw::export_line(c, false);
            if let (Some(l), Some(second)) = (line, series.get_mut(1)) {
                second.colour = l;
                secondary = vec![1];
            }
            let unit2 = if line.is_some() { units.get(1).cloned().unwrap_or_default() } else { units.iter().find(|u| **u != units[0]).cloned().unwrap_or_default() };
            let kind = match spec.kind {
                ChartKind::Bar => "bar",
                ChartKind::Line => "line",
                _ => "area",
            };
            let grouping = match (kind, spec.stack) {
                ("line", _) => "standard",
                (_, Stack::Grouped) => "clustered",
                (_, Stack::Stacked) => "stacked",
                (_, Stack::Percent) => "percentStacked",
            };
            let grouping = if kind == "area" && grouping == "clustered" { "standard" } else { grouping };
            let (div0, _) = measure_scale(spec, 0, scale);
            let part = fit_axes(ChartPart { kind, grouping, horizontal: spec.horizontal && kind == "bar", categories: c.categories.clone(), series, unit: units[0].clone(), numfmt: if units[0] == "%" { "#,##0.0" } else { money_fmt(&units[0]) }, secondary, unit2, mini: false, second_kind: if line.is_some() { "line" } else { "" }, fit: AxisFit::default(), smooth: spec.line_shape() == LineShape::Smooth, bullet: None }, div0, room);
            Body::Chart(match &bullet {
                Some(b) => with_ticks(part, b, div0, measure_scale(spec, 0, scale).1, room),
                None => part,
            })
        }
        ChartKind::Donut => {
            let (div, _) = measure_scale(spec, 0, scale);
            let fit = AxisFit { pt: room.pt, values: if room.values { ["0%".to_string(), String::new()] } else { Default::default() }, ..AxisFit::default() };
            let row = c.values.first().cloned().unwrap_or_default();
            Body::Chart(ChartPart {
                kind: if spec.marks.round == RoundShape::Pie { "pie" } else { "donut" },
                grouping: "standard",
                horizontal: false,
                categories: c.categories.clone(),
                series: vec![Series { name: c.measure_names.first().cloned().unwrap_or_default(), values: row.iter().map(|v| scaled(*v, div)).collect(), colour: colour_of(0), points: crate::charts::visual_draw::export_colours(c).unwrap_or_else(|| (0..c.categories.len()).map(colour_of).collect()), hidden: false }],
                unit: measure_unit(spec, 0, scale),
                numfmt: money_fmt(&measure_unit(spec, 0, scale)),
                secondary: Vec::new(),
                unit2: String::new(),
                mini: false, second_kind: "", fit, smooth: false, bullet: None,
            })
        }
        ChartKind::Histogram => match &c.hist {
            Some(h) => {
                let cats: Vec<String> = h.counts.iter().enumerate().map(|(i, _)| format!("{} \u{2013} {}", format_with_commas(h.edges[i], 2), format_with_commas(h.edges.get(i + 1).copied().unwrap_or(h.edges[i]), 2))).collect();
                Body::Chart(fit_axes(ChartPart { kind: "bar", grouping: "clustered", horizontal: false, categories: cats, series: vec![Series { name: "Count".into(), values: h.counts.iter().map(|n| Some(*n as f64)).collect(), colour: colour_of(0), points: Vec::new(), hidden: false }], unit: plain("Count"), numfmt: "#,##0", secondary: Vec::new(), unit2: String::new(), mini: false, second_kind: "", fit: AxisFit::default(), smooth: false, bullet: None }, 1.0, room))
            }
            None => Body::Note("The histogram has no bins.".into()),
        },
        ChartKind::Waterfall => match waterfall_from_data(c) {
            Err(e) => Body::Note(e.to_string()),
            Ok(steps) => {
                let (div, _) = measure_scale(spec, 0, scale);
                if steps.iter().any(|w| w.base < 0.0 || w.top < 0.0) {
                    return table_of_chart(c, scale, "Shown as a table: the bridge crosses zero, which a stacked PowerPoint chart cannot draw.");
                }
                let n = steps.len();
                let (mut base, mut total, mut up, mut down) = (vec![None; n], vec![None; n], vec![None; n], vec![None; n]);
                for (i, w) in steps.iter().enumerate() {
                    base[i] = Some(w.base / div);
                    let height = Some((w.top - w.base) / div);
                    match (w.kind, w.value >= 0.0) {
                        (StepKind::Start | StepKind::End, _) => total[i] = height,
                        (StepKind::Delta, true) => up[i] = height,
                        (StepKind::Delta, false) => down[i] = height,
                    }
                }
                let s = |name: &str, values: Vec<Option<f64>>, colour: u32, hidden: bool| Series { name: name.into(), values, colour, points: Vec::new(), hidden };
                Body::Chart(fit_axes(ChartPart {
                    kind: "bar",
                    grouping: "stacked",
                    horizontal: false,
                    categories: steps.iter().map(|w| w.label.clone()).collect(),
                    series: vec![s("Base", base, 0xffffff, true), s("Total", total, colour_of(0), false), s("Increase", up, crate::charts::tokens::STATUS_GOOD, false), s("Decrease", down, crate::charts::tokens::STATUS_CRITICAL, false)],
                    unit: measure_unit(spec, 0, scale),
                    numfmt: money_fmt(&measure_unit(spec, 0, scale)),
                    secondary: Vec::new(),
                    unit2: String::new(),
                    mini: false, second_kind: "", fit: AxisFit::default(), smooth: false, bullet: None,
                }, div, room))
            }
        },
        ChartKind::Heatmap => {
            let tf = spec.measure_list().first().map(|m| m.transform).unwrap_or(crate::charts::spec::Transform::None);
            let hm = crate::charts::data::heatmap(c, tf);
            let (div, dec) = measure_scale(spec, 0, scale);
            let head: Vec<String> = std::iter::once(String::new()).chain(hm.cols.iter().cloned()).collect();
            let rows: Vec<Vec<String>> = hm.rows.iter().enumerate().map(|(i, r)| std::iter::once(r.clone()).chain(hm.cells[i].iter().map(|v| v.map(|x| format_with_commas(x / div, dec)).unwrap_or_default())).collect()).collect();
            let n = rows.len();
            Body::Table { head, rows, indent: vec![0; n], bold: vec![false; n], note: Some("A heatmap is a table of its cells in PowerPoint.".into()) }
        }
        _ => table_of_chart(c, scale, "Shown as a table: PowerPoint has no chart of this type here."),
    }
}

fn table_body(t: &TableData, scale: &(f64, usize, String)) -> Body {
    let unit = ItemUnit::ALL.iter().copied().find(|u| u.short() == scale.2).unwrap_or_default();
    let cell = |s: &polars::prelude::Series, i: usize, k: usize| -> String {
        use polars::prelude::AnyValue;
        let (div, dec) = match t.kind_of(k) {
            CellKind::Money => (scale.0, 2),
            other => cell_scale(other, unit),
        };
        match s.get(i) {
            Ok(AnyValue::Float64(v)) => format_with_commas(v / div, dec),
            Ok(AnyValue::Float32(v)) => format_with_commas(v as f64 / div, dec),
            Ok(AnyValue::Null) | Err(_) => String::new(),
            Ok(AnyValue::String(v)) => v.to_string(),
            Ok(AnyValue::StringOwned(v)) => v.to_string(),
            Ok(v) => format!("{}", v),
        }
    };
    let heading = |name: &str, k: usize| crate::dashboard::heading_with_unit(name, t.kind_of(k), unit);
    match &t.nested {
        Some(n) => {
            let head: Vec<String> = std::iter::once(n.label_header.clone()).chain(n.values.get_columns().iter().enumerate().map(|(k, c)| heading(c.name(), k))).collect();
            let mut rows = Vec::new();
            let (mut indent, mut bold) = (Vec::new(), Vec::new());
            for (i, r) in n.rows.iter().enumerate() {
                if r.label.is_empty() {
                    continue;
                }
                rows.push(std::iter::once(r.label.clone()).chain(n.values.get_columns().iter().enumerate().map(|(k, c)| cell(c, i, k))).collect());
                indent.push(r.level);
                bold.push(r.is_subtotal() || r.label == crate::pivot_table::GRAND_TOTAL_LABEL);
            }
            Body::Table { head, rows, indent, bold, note: None }
        }
        None => {
            let cols = t.df.get_columns();
            let head: Vec<String> = cols.iter().enumerate().map(|(ci, c)| if ci < t.label_columns { c.name().to_string() } else { heading(c.name(), ci - t.label_columns) }).collect();
            let rows: Vec<Vec<String>> = (0..t.df.height()).map(|i| cols.iter().enumerate().map(|(ci, c)| cell(c, i, ci.saturating_sub(t.label_columns))).collect()).collect();
            let n = rows.len();
            Body::Table { head, rows, indent: vec![0; n], bold: vec![false; n], note: None }
        }
    }
}

fn kpi_body(k: &crate::kpi::KpiValue, spec: &KpiSpec, default_unit: KpiUnit) -> Body {
    let v = crate::kpi::view(spec, k, default_unit);
    let status = |c: ThresholdColour| match c {
        ThresholdColour::Amber => crate::charts::tokens::STATUS_WARNING,
        ThresholdColour::Red => crate::charts::tokens::STATUS_CRITICAL,
        ThresholdColour::Green => crate::charts::tokens::STATUS_GOOD,
    };
    let change = if v.change_text.is_empty() { String::new() } else if v.arrow.is_empty() { v.change_text.clone() } else { format!("{} {}", v.arrow, v.change_text) };
    Body::Kpi {
        value: v.value_text,
        value_colour: v.threshold.map(status),
        change,
        change_colour: match v.tone {
            Tone::Good => Some(crate::charts::tokens::STATUS_GOOD),
            Tone::Bad => Some(crate::charts::tokens::STATUS_CRITICAL),
            Tone::Neutral => None,
        },
        words: if v.words.is_empty() { String::new() } else { format!("{} against the earlier period", v.words) },
        period: k.period.clone(),
        reason: v.reason,
        target: v.target_text.clone(),
        graphic: v.graphic.clone(),
        spark: if v.spark.iter().flatten().count() > 1 {
            let labels: Vec<String> = if k.spark_labels.len() == v.spark.len() { k.spark_labels.clone() } else { (1..=v.spark.len()).map(|i| i.to_string()).collect() };
            Some(ChartPart { kind: "line", grouping: "standard", horizontal: false, categories: labels, series: vec![Series { name: spec.title.clone(), values: v.spark.clone(), colour: colour_of(0), points: Vec::new(), hidden: false }], unit: String::new(), numfmt: "#,##0.00", secondary: Vec::new(), unit2: String::new(), mini: true, second_kind: "", fit: AxisFit::default(), smooth: false, bullet: None })
        } else {
            None
        },
    }
}

pub(crate) fn body_for(data: &ItemData, scale: &(f64, usize, String), kpi: &Option<(KpiSpec, KpiUnit)>) -> Body {
    match data {
        ItemData::Chart(c) => chart_body(c, scale, &ChartRoom::FULL),
        ItemData::Table(t) => table_body(t, scale),
        ItemData::Kpi(k) => match kpi {
            Some((spec, unit)) => kpi_body(k, spec, *unit),
            None => Body::Note("This card has no settings.".into()),
        },
        ItemData::Text(t) => Body::Text {
            text: t.text.clone(),
            size_hundredths_pt: match t.size {
                crate::dashboard::TextSize::Small => 1400,
                crate::dashboard::TextSize::Medium => 2000,
                crate::dashboard::TextSize::Large => 3200,
                crate::dashboard::TextSize::Title => 4800,
            },
            bold: t.bold,
            algn: match t.align {
                crate::dashboard::TextAlign::Left => "l",
                crate::dashboard::TextAlign::Centre => "ctr",
                crate::dashboard::TextAlign::Right => "r",
            },
        },
        ItemData::Image(i) => match i.png() {
            Ok(png) => Body::Image { png, w: i.w, h: i.h, alt: i.name.clone() },
            Err(e) => Body::Note(format!("{:#}", e)),
        },
        ItemData::Extended(e) => extended_body(e),
        ItemData::Problem(m) => Body::Note(m.clone()),
    }
}

/// R15: an extended chart as a native, editable PowerPoint chart (its numbers sit in the chart's own sheet): Combo = columns with a
/// line on the right axis, Funnel = ranked bars lying down (largest on top), Radar = a radar chart, Pareto = ranked columns with the
/// running share in % on the right axis, Slope = one line per category from the first value to the second. Numbers are the ones the
/// app and the PDF draw, as they are (no scaling), so the slide agrees with the dashboard.
pub(crate) fn extended_body(e: &crate::charts::extended::ExtendedData) -> Body {
    with_palette(e.chart.palette, || extended_body_in_palette(e))
}

fn extended_body_in_palette(e: &crate::charts::extended::ExtendedData) -> Body {
    use crate::charts::extended::Cell;
    let (p, c) = (&e.pairs, &e.chart);
    let fallback = |why: &str| {
        let (head, rows) = crate::charts::extended::number_table(e);
        let n = rows.len();
        Body::Table { head, rows, indent: vec![0; n], bold: vec![false; n], note: Some(format!("{} chart shown as its numbers: {}", e.chart.kind, why)) }
    };
    let series = |name: &str, values: Vec<f64>, i: usize| Series { name: name.to_string(), values: values.into_iter().map(Some).collect(), colour: colour_of(i), points: Vec::new(), hidden: false };
    let part = |kind: &'static str, grouping: &'static str, horizontal: bool, categories: Vec<String>, series: Vec<Series>| ChartPart {
        kind,
        grouping,
        horizontal,
        categories,
        series,
        unit: c.val_col.clone(),
        numfmt: "#,##0.00",
        secondary: Vec::new(),
        unit2: String::new(),
        mini: false,
        second_kind: "",
        fit: AxisFit::default(), smooth: false, bullet: None,
    };
    match e.chart.kind.trim().to_ascii_lowercase().as_str() {
        "combo" => {
            let mut chart = part("bar", "clustered", false, p.cats.clone(), vec![series(&c.val_col, p.v1.clone(), 0), series(&c.val2_col, p.v2.clone(), 1)]);
            chart.secondary = vec![1];
            chart.unit2 = c.val2_col.clone();
            chart.second_kind = "line";
            Body::Chart(chart)
        }
        "funnel" => {
            let mut stages: Vec<(String, f64)> = p.cats.iter().cloned().zip(p.v1.iter().copied()).collect();
            stages.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            // a lying bar chart starts at the bottom, so the largest stage goes last to sit on top
            stages.reverse();
            let (cats, vals): (Vec<String>, Vec<f64>) = stages.into_iter().unzip();
            Body::Chart(part("bar", "clustered", true, cats, vec![series(&c.val_col, vals, 0)]))
        }
        "radar" => {
            let mut list = vec![series(&c.val_col, p.v1.clone(), 0)];
            if c.val2_col != c.val_col {
                list.push(series(&c.val2_col, p.v2.clone(), 1));
            }
            Body::Chart(part("radar", "standard", false, p.cats.clone(), list))
        }
        "pareto" => {
            let mut pairs: Vec<(String, f64)> = p.cats.iter().cloned().zip(p.v1.iter().copied()).collect();
            pairs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let total: f64 = pairs.iter().map(|x| x.1).sum();
            if pairs.iter().any(|x| x.1 < 0.0) || total <= 0.0 {
                return fallback("a running share needs values that are not negative");
            }
            let mut run = 0.0;
            let share: Vec<f64> = pairs.iter().map(|x| { run += x.1; run / total * 100.0 }).collect();
            let (cats, vals): (Vec<String>, Vec<f64>) = pairs.into_iter().unzip();
            let mut c = part("bar", "clustered", false, cats, vec![series(&c.val_col, vals, 0), series("Running share %", share, 1)]);
            c.secondary = vec![1];
            c.unit2 = "%".to_string();
            c.second_kind = "line";
            Body::Chart(c)
        }
        "slope" => {
            let list: Vec<Series> = p.cats.iter().enumerate().map(|(i, name)| series(name, vec![p.v1[i], p.v2[i]], i)).collect();
            Body::Chart(part("line", "standard", false, vec![c.val_col.clone(), c.val2_col.clone()], list))
        }
        // v6 T6: one line per panel, on one chart
        "small multiples" => match crate::charts::extended::table(e) {
            (head, rows) if head.len() > 1 => {
                let label = |r: &Vec<Cell>| match r.first() {
                    Some(Cell::Text(s)) => s.clone(),
                    _ => String::new(),
                };
                let value = |r: &Vec<Cell>, j: usize| match r.get(j) {
                    Some(Cell::Number(v)) => *v,
                    _ => None,
                };
                let list = head.iter().enumerate().skip(1).map(|(j, h)| Series { name: h.clone(), values: rows.iter().map(|r| value(r, j)).collect(), colour: colour_of(j - 1), points: Vec::new(), hidden: false }).collect();
                Body::Chart(part("line", "standard", false, rows.iter().map(label).collect(), list))
            }
            _ => fallback("it has no panels"),
        },
        _ if matches!(e.own, Some(crate::charts::extended::Drawing::D(_) | crate::charts::extended::Drawing::R(_) | crate::charts::extended::Drawing::G(_))) => Body::Drawing(Box::new(e.clone())),
        _ => fallback("this form is not drawn as a PowerPoint chart"),
    }
}

// ------------------------------------------------------------------------------------------------ XML

pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub(crate) fn hex6(c: u32) -> String {
    format!("{:06X}", c & 0xffffff)
}

pub(crate) const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
pub(crate) const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub(crate) const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
pub(crate) const NS_C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub(crate) const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

fn col_letter(i: usize) -> char {
    (b'A' + i as u8) as char
}

fn str_cache(vals: &[String]) -> String {
    format!("<c:ptCount val=\"{}\"/>{}", vals.len(), vals.iter().enumerate().map(|(i, v)| format!("<c:pt idx=\"{}\"><c:v>{}</c:v></c:pt>", i, esc(v))).collect::<String>())
}

pub(crate) fn chart_xml(c: &ChartPart) -> String {
    let size = if c.fit.pt > 0.0 { (c.fit.pt * 100.0) as u32 } else { 1200 };
    let n = c.categories.len();
    let cat_ref = format!("Sheet1!$A$2:$A${}", n + 1);
    let ser_xml = |i: usize, s: &Series, kind: &str| -> String {
        let col = col_letter(i + 1);
        let fill = if s.hidden { "<a:noFill/>".to_string() } else { format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", hex6(s.colour)) };
        let sp = match kind {
            "line" | "radar" => format!("<c:spPr><a:ln w=\"28575\" cap=\"rnd\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:round/></a:ln></c:spPr><c:marker><c:symbol val=\"none\"/></c:marker>", hex6(s.colour)),
            "donut" | "pie" => String::new(),
            _ => format!("<c:spPr>{}</c:spPr>{}", fill, if kind == "bar" { "<c:invertIfNegative val=\"0\"/>" } else { "" }),
        };
        let point = |k: usize| s.points.get(k).copied().unwrap_or_else(|| if is_round(kind) { colour_of(k) } else { s.colour });
        let dpts: String = if is_round(kind) || (kind == "bar" && !s.points.is_empty()) {
            let shape = if is_round(kind) { "" } else { "<c:invertIfNegative val=\"0\"/>" };
            (0..n).map(|k| format!("<c:dPt><c:idx val=\"{}\"/>{shape}<c:bubble3D val=\"0\"/><c:spPr><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></c:spPr></c:dPt>", k, hex6(point(k)))).collect()
        } else {
            String::new()
        };
        let ticks = match &c.bullet {
            Some(b) if s.hidden => format!("<c:errBars><c:errBarType val=\"both\"/><c:errValType val=\"fixedVal\"/><c:noEndCap val=\"1\"/><c:val val=\"{}\"/><c:spPr><a:ln w=\"{}\" cap=\"flat\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:ln></c:spPr></c:errBars>", b.tick.reach, (b.tick.height_pt * 12_700.0) as i64, hex6(b.tick.colour)),
            _ => String::new(),
        };
        let fmt = &c.fit.values[usize::from(c.secondary.contains(&i))];
        let values = if fmt.is_empty() || s.hidden {
            String::new()
        } else {
            let (place, percent) = match kind {
                "bar" => ("<c:dLblPos val=\"outEnd\"/>", false),
                "line" => ("<c:dLblPos val=\"t\"/>", false),
                "donut" | "pie" => ("", true),
                _ => ("", false),
            };
            let ink = if percent { "<a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>" } else { "" };
            format!("<c:dLbls><c:numFmt formatCode=\"{}\" sourceLinked=\"0\"/><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz=\"{}\" b=\"1\">{ink}</a:defRPr></a:pPr><a:endParaRPr lang=\"en-US\"/></a:p></c:txPr>{place}<c:showLegendKey val=\"0\"/><c:showVal val=\"{}\"/><c:showCatName val=\"0\"/><c:showSerName val=\"0\"/><c:showPercent val=\"{}\"/><c:showBubbleSize val=\"0\"/></c:dLbls>", esc(fmt), size - 100, u8::from(!percent), u8::from(percent))
        };
        let pts: String = s.values.iter().enumerate().filter_map(|(k, v)| v.map(|x| format!("<c:pt idx=\"{}\"><c:v>{}</c:v></c:pt>", k, x))).collect();
        format!(
            "<c:ser><c:idx val=\"{i}\"/><c:order val=\"{i}\"/><c:tx><c:strRef><c:f>Sheet1!${col}$1</c:f><c:strCache>{name}</c:strCache></c:strRef></c:tx>{sp}{dpts}{values}{ticks}<c:cat><c:strRef><c:f>{cat_ref}</c:f><c:strCache>{cats}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:f>Sheet1!${col}$2:${col}${last}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val=\"{n}\"/>{pts}</c:numCache></c:numRef></c:val>{smooth}</c:ser>",
            i = i,
            col = col,
            name = str_cache(&[s.name.clone()]),
            sp = sp,
            dpts = dpts,
            values = values,
            ticks = ticks,
            cat_ref = cat_ref,
            cats = str_cache(if c.fit.shown.len() == n { &c.fit.shown } else { &c.categories }),
            last = n + 1,
            n = n,
            pts = pts,
            smooth = if kind == "line" { format!("<c:smooth val=\"{}\"/>", u8::from(c.smooth)) } else { String::new() }
        )
    };
    let overlap = if c.bullet.is_some() || c.grouping == "stacked" || c.grouping == "percentStacked" { "<c:overlap val=\"100\"/>" } else { "" };
    // one chart group per value axis: the first measure's unit on the left, any other unit on the right
    let group = |kind: &str, sers: &str, ax: (u32, u32)| match kind {
        "bar" => format!("<c:barChart><c:barDir val=\"{}\"/><c:grouping val=\"{}\"/><c:varyColors val=\"0\"/>{}<c:gapWidth val=\"80\"/>{}<c:axId val=\"{}\"/><c:axId val=\"{}\"/></c:barChart>", if c.horizontal { "bar" } else { "col" }, c.grouping, sers, overlap, ax.0, ax.1),
        "line" => format!("<c:lineChart><c:grouping val=\"standard\"/><c:varyColors val=\"0\"/>{}<c:marker val=\"1\"/><c:axId val=\"{}\"/><c:axId val=\"{}\"/></c:lineChart>", sers, ax.0, ax.1),
        "radar" => format!("<c:radarChart><c:radarStyle val=\"marker\"/><c:varyColors val=\"0\"/>{}<c:axId val=\"{}\"/><c:axId val=\"{}\"/></c:radarChart>", sers, ax.0, ax.1),
        "area" => format!("<c:areaChart><c:grouping val=\"{}\"/><c:varyColors val=\"0\"/>{}<c:axId val=\"{}\"/><c:axId val=\"{}\"/></c:areaChart>", c.grouping, sers, ax.0, ax.1),
        "pie" => format!("<c:pieChart><c:varyColors val=\"1\"/>{}<c:firstSliceAng val=\"0\"/></c:pieChart>", sers),
        _ => format!("<c:doughnutChart><c:varyColors val=\"1\"/>{}<c:firstSliceAng val=\"0\"/><c:holeSize val=\"55\"/></c:doughnutChart>", sers),
    };
    let first: String = c.series.iter().enumerate().filter(|(i, _)| !c.secondary.contains(i)).map(|(i, s)| ser_xml(i, s, c.kind)).collect();
    let second_kind = if c.second_kind.is_empty() { c.kind } else { c.second_kind };
    let second: String = c.series.iter().enumerate().filter(|(i, _)| c.secondary.contains(i)).map(|(i, s)| ser_xml(i, s, second_kind)).collect();
    let mut groups = group(c.kind, &first, (111, 112));
    if !second.is_empty() {
        groups.push_str(&group(second_kind, &second, (113, 114)));
    }
    let axes = if is_round(c.kind) {
        String::new()
    } else {
        let (cat_pos, val_pos) = if c.horizontal { ("l", "b") } else { ("b", "l") };
        let title = |u: &str| if u.is_empty() || c.mini { String::new() } else { format!("<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:rPr lang=\"en-US\" sz=\"{}\" b=\"0\"/><a:t>{}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val=\"0\"/></c:title>", size - 100, esc(u)) };
        let del = if c.mini { 1 } else { 0 };
        let grid = if c.mini { String::new() } else { "<c:majorGridlines><c:spPr><a:ln w=\"6350\"><a:solidFill><a:srgbClr val=\"E1E0D9\"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>".to_string() };
        // a bullet's axis is fixed: the width of its ticks is a share of it
        // bars and areas start at zero: left to itself, PowerPoint starts higher when the values are close, and a small difference looks large
        let from_zero = |second: bool| c.series.iter().enumerate().filter(|(i, _)| c.secondary.contains(i) == second).all(|(_, s)| s.values.iter().flatten().all(|v| *v >= 0.0));
        let zero = !c.mini && matches!(c.kind, "bar" | "area");
        let ends = match &c.bullet {
            Some(b) => format!("<c:max val=\"{}\"/><c:min val=\"{}\"/>", b.hi, b.lo),
            None => format!("{}{}", c.fit.top.map(|t| format!("<c:max val=\"{t}\"/>")).unwrap_or_default(), if zero && from_zero(false) { "<c:min val=\"0\"/>" } else { "" }),
        };
        let ends2 = if zero && from_zero(true) { "<c:min val=\"0\"/>" } else { "" };
        let (turn, cross) = if c.horizontal && c.fit.first_on_top { ("maxMin", "max") } else { ("minMax", "autoZero") };
        let (numfmt, step) = match &c.fit.numfmt {
            Some(f) => (f.clone(), c.fit.major),
            None => {
                let (f, step) = plain_axis(c, false, c.numfmt);
                (f, Some(c.fit.major.unwrap_or(step)))
            }
        };
        let mut x = format!(
            "<c:catAx><c:axId val=\"111\"/><c:scaling><c:orientation val=\"{turn}\"/></c:scaling><c:delete val=\"{del}\"/><c:axPos val=\"{cp}\"/><c:numFmt formatCode=\"General\" sourceLinked=\"0\"/><c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"low\"/><c:crossAx val=\"112\"/><c:crosses val=\"autoZero\"/><c:auto val=\"1\"/><c:lblAlgn val=\"ctr\"/><c:lblOffset val=\"100\"/>{skip}<c:noMultiLvlLbl val=\"0\"/></c:catAx><c:valAx><c:axId val=\"112\"/><c:scaling><c:orientation val=\"minMax\"/>{ends}</c:scaling><c:delete val=\"{del}\"/><c:axPos val=\"{vp}\"/>{grid}{title}<c:numFmt formatCode=\"{fmt}\" sourceLinked=\"0\"/><c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"nextTo\"/><c:crossAx val=\"111\"/><c:crosses val=\"{cross}\"/><c:crossBetween val=\"between\"/>{major}</c:valAx>",
            del = del,
            cp = cat_pos,
            vp = val_pos,
            grid = grid,
            title = title(&c.unit),
            fmt = esc(&numfmt),
            skip = if c.fit.skip > 1 { format!("<c:tickLblSkip val=\"{}\"/>", c.fit.skip) } else { String::new() },
            major = step.map(|m| format!("<c:majorUnit val=\"{}\"/>", m)).unwrap_or_default()
        );
        if !second.is_empty() {
            let (fmt2, step2) = plain_axis(c, true, if c.unit2 == "%" { "#,##0.0" } else if c.unit2.is_empty() { "#,##0" } else { "#,##0.00" });
            x.push_str(&format!(
                "<c:catAx><c:axId val=\"113\"/><c:scaling><c:orientation val=\"minMax\"/></c:scaling><c:delete val=\"1\"/><c:axPos val=\"b\"/><c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"nextTo\"/><c:crossAx val=\"114\"/><c:crosses val=\"autoZero\"/><c:auto val=\"1\"/><c:lblAlgn val=\"ctr\"/><c:lblOffset val=\"100\"/><c:noMultiLvlLbl val=\"0\"/></c:catAx><c:valAx><c:axId val=\"114\"/><c:scaling><c:orientation val=\"minMax\"/>{ends2}</c:scaling><c:delete val=\"0\"/><c:axPos val=\"r\"/>{}<c:numFmt formatCode=\"{}\" sourceLinked=\"0\"/><c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"nextTo\"/><c:crossAx val=\"113\"/><c:crosses val=\"max\"/><c:crossBetween val=\"between\"/><c:majorUnit val=\"{}\"/></c:valAx>",
                title(&c.unit2),
                fmt2,
                step2
            ));
        }
        x
    };
    let hide_legend = c.mini || (c.series.len() == 1 && !is_round(c.kind)) || c.series.iter().any(|s| s.hidden);
    let legend = if hide_legend { String::new() } else { "<c:legend><c:legendPos val=\"b\"/><c:overlay val=\"0\"/></c:legend>".to_string() };
    format!(
        "{XML}<c:chartSpace xmlns:c=\"{NS_C}\" xmlns:a=\"{NS_A}\" xmlns:r=\"{NS_R}\"><c:roundedCorners val=\"0\"/><c:chart><c:autoTitleDeleted val=\"1\"/><c:plotArea><c:layout/>{groups}{axes}</c:plotArea>{legend}<c:plotVisOnly val=\"1\"/><c:dispBlanksAs val=\"gap\"/></c:chart><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz=\"{size}\"/></a:pPr><a:endParaRPr lang=\"en-US\"/></a:p></c:txPr><c:externalData r:id=\"rId1\"><c:autoUpdate val=\"0\"/></c:externalData></c:chartSpace>"
    )
}

/// The workbook behind a chart: the categories in column A, one series per column from B, the header in row 1 (what the chart's
/// `Sheet1!$B$2:$B$n` references point at).
pub(crate) fn workbook(c: &ChartPart) -> Result<Vec<u8>> {
    crate::exporters::excel_temp_check()?;
    let mut wb = rust_xlsxwriter::Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("Sheet1")?;
    for (j, s) in c.series.iter().enumerate() {
        ws.write_string(0, (j + 1) as u16, s.name.as_str())?;
    }
    for (i, cat) in c.categories.iter().enumerate() {
        ws.write_string((i + 1) as u32, 0, cat.as_str())?;
        for (j, s) in c.series.iter().enumerate() {
            if let Some(Some(v)) = s.values.get(i) {
                ws.write_number((i + 1) as u32, (j + 1) as u16, *v)?;
            }
        }
    }
    Ok(wb.save_to_buffer()?)
}

fn text_box(id: usize, name: &str, x: i64, y: i64, w: i64, h: i64, paras: &str) -> String {
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"square\" rtlCol=\"0\"><a:normAutofit/></a:bodyPr><a:lstStyle/>{paras}</p:txBody></p:sp>",
        id = id,
        name = esc(name),
        x = x,
        y = y,
        w = w,
        h = h,
        paras = paras
    )
}

pub(crate) fn para(text: &str, size: u32, bold: bool, colour: Option<u32>, algn: &str) -> String {
    let fill = colour.map(|c| format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", hex6(c))).unwrap_or_default();
    format!("<a:p><a:pPr algn=\"{}\"/><a:r><a:rPr lang=\"en-US\" sz=\"{}\" b=\"{}\" dirty=\"0\">{}</a:rPr><a:t>{}</a:t></a:r></a:p>", algn, size, bold as u8, fill, esc(text))
}

const MARGIN: i64 = 457_200;
const TITLE_H: i64 = 640_080;
const FOOT_H: i64 = 420_000;

/// The text sizes of a table slide: the first that lets every column fit.
const TABLE_SIZES: [f32; 4] = [12.0, 11.0, 10.0, 9.0];
/// The air of a cell: left and right together, and above and below together.
const CELL_W: i64 = 182_880;
const CELL_H: i64 = 72_000;
/// The room a table has on its slide.
const TABLE_W: i64 = SLIDE_W - 2 * MARGIN;
const TABLE_H: i64 = SLIDE_H - MARGIN - TITLE_H - MARGIN / 2 - FOOT_H;

/// The width of a text on a slide, in EMU. PowerPoint draws it in its own font, so this is a careful guess: a wide letter for each.
pub(crate) fn text_w(t: &str, pt: f32, bold: bool) -> f32 {
    t.chars().map(|c| if c.is_ascii_digit() || c.is_lowercase() { 0.54 } else if ",. ()'".contains(c) { 0.32 } else { 0.66 }).sum::<f32>() * pt * 12_700.0 * if bold { 1.06 } else { 1.0 }
}

/// One slide's part of a table: some of its columns (the label column always) and rows, at a size at which they fit.
struct TablePart {
    head: Vec<String>,
    rows: Vec<Vec<String>>,
    indent: Vec<usize>,
    bold: Vec<bool>,
    pt: f32,
    widths: Vec<i64>,
    head_h: i64,
    row_h: Vec<i64>,
}

/// A table as slides: a table too wide for one goes on with its next columns, one too tall with its next rows.
fn table_parts(head: &[String], rows: &[Vec<String>], indent: &[usize], bold: &[bool]) -> Vec<TablePart> {
    let mut out = Vec::new();
    let mut from = 1usize;
    loop {
        let cols: Vec<usize> = std::iter::once(0).chain(from..head.len()).filter(|c| *c < head.len()).collect();
        let pick = |r: &[String]| -> Vec<String> { cols.iter().map(|c| r.get(*c).cloned().unwrap_or_default()).collect() };
        let (h, body) = (pick(head), rows.iter().map(|r| pick(r)).collect::<Vec<_>>());
        let measured: Vec<Vec<String>> = body.iter().enumerate().map(|(i, r)| r.iter().enumerate().map(|(j, c)| if j == 0 { format!("{}{c}", "\u{2003}".repeat(indent.get(i).copied().unwrap_or(0))) } else { c.clone() }).collect()).collect();
        let fit = crate::table_fit::fit(&h, &measured, TABLE_W as f32, &TABLE_SIZES, CELL_W as f32, &text_w);
        let n = fit.widths.len();
        // the table is as wide as the slide
        let spare = ((TABLE_W as f32 - fit.widths.iter().sum::<f32>()) / n.max(1) as f32).max(0.0);
        let widths: Vec<i64> = fit.widths.iter().map(|w| (w + spare) as i64).collect();
        let line = |lines: usize| (fit.pt * 1.2 * 12_700.0) as i64 * lines as i64 + CELL_H + 40_000;
        let head_h = line(fit.head_lines());
        let row_h: Vec<i64> = measured.iter().map(|r| line(crate::charts::axis::wrap_text(r.first().map(String::as_str).unwrap_or(""), (widths.first().copied().unwrap_or(TABLE_W) - CELL_W) as f32, &|t| text_w(t, fit.pt, false)).len().max(1))).collect();
        let mut lo = 0;
        loop {
            let (mut hi, mut tall) = (lo, head_h);
            while hi < body.len() && hi - lo < TABLE_ROWS_PER_SLIDE && (hi == lo || tall + row_h[hi] <= TABLE_H) {
                tall += row_h[hi];
                hi += 1;
            }
            out.push(TablePart {
                head: h[..n].to_vec(),
                rows: body[lo..hi].iter().map(|r| r[..n].to_vec()).collect(),
                indent: indent.get(lo..hi).unwrap_or_default().to_vec(),
                bold: bold.get(lo..hi).unwrap_or_default().to_vec(),
                pt: fit.pt,
                widths: widths.clone(),
                head_h,
                row_h: row_h[lo..hi].to_vec(),
            });
            lo = hi;
            if lo >= body.len() {
                break;
            }
        }
        from += n.saturating_sub(1).max(1);
        if from >= head.len() {
            return out;
        }
    }
}

fn table_frame(id: usize, t: &TablePart) -> String {
    let grid: String = t.widths.iter().map(|w| format!("<a:gridCol w=\"{w}\"/>")).collect();
    let size = (t.pt * 100.0) as u32;
    let cell = |text: &str, b: bool, right: bool, ind: usize, fill: bool| {
        format!(
            "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn=\"{}\" marL=\"{}\"/>{}<a:endParaRPr lang=\"en-US\" sz=\"{size}\"/></a:p></a:txBody><a:tcPr marL=\"91440\" marR=\"91440\" marT=\"36000\" marB=\"36000\"{}>{}</a:tcPr></a:tc>",
            if right { "r" } else { "l" },
            ind as i64 * 182_880,
            // an empty cell has no run: PowerPoint would give it the usual 18 points, and a taller row
            if text.is_empty() { String::new() } else { format!("<a:r><a:rPr lang=\"en-US\" sz=\"{size}\" b=\"{}\" dirty=\"0\"/><a:t>{}</a:t></a:r>", b as u8, esc(text)) },
            if fill { " anchor=\"b\"" } else { "" },
            if fill { "<a:solidFill><a:srgbClr val=\"E1E0D9\"/></a:solidFill>" } else { "<a:noFill/>" }
        )
    };
    let mut trs = format!("<a:tr h=\"{}\">{}</a:tr>", t.head_h, t.head.iter().enumerate().map(|(i, h)| cell(h, true, i > 0, 0, true)).collect::<String>());
    for (r, (row, h)) in t.rows.iter().zip(&t.row_h).enumerate() {
        trs.push_str(&format!("<a:tr h=\"{h}\">{}</a:tr>", row.iter().enumerate().map(|(i, v)| cell(v, t.bold.get(r).copied().unwrap_or(false), i > 0, if i == 0 { t.indent.get(r).copied().unwrap_or(0) } else { 0 }, false)).collect::<String>()));
    }
    format!(
        "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{id}\" name=\"Table\"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></p:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr firstRow=\"1\"/><a:tblGrid>{grid}</a:tblGrid>{trs}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>",
        id = id,
        x = MARGIN,
        y = MARGIN + TITLE_H,
        w = t.widths.iter().sum::<i64>(),
        h = t.head_h + t.row_h.iter().sum::<i64>(),
        grid = grid,
        trs = trs
    )
}

pub(crate) fn chart_frame(id: usize, rel: &str, alt: &str, rect: (i64, i64, i64, i64)) -> String {
    format!(
        "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{id}\" name=\"Chart\" descr=\"{alt}\"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></p:xfrm><a:graphic><a:graphicData uri=\"{NS_C}\"><c:chart xmlns:c=\"{NS_C}\" r:id=\"{rel}\"/></a:graphicData></a:graphic></p:graphicFrame>",
        id = id,
        alt = esc(alt),
        x = rect.0,
        y = rect.1,
        w = rect.2,
        h = rect.3,
        NS_C = NS_C
    )
}

struct SlideOut {
    xml: String,
    chart: Option<ChartPart>,
    /// The PNG of a picture slide.
    image: Option<Vec<u8>>,
}

fn slide_xml(title: &str, foot: &str, body: &str, background: bool) -> String {
    let bg = if background { "<p:bg><p:bgPr><a:blipFill><a:blip r:embed=\"rId3\"/><a:stretch><a:fillRect/></a:stretch></a:blipFill><a:effectLst/></p:bgPr></p:bg>" } else { "" };
    let title_box = text_box(2, "Title", MARGIN, MARGIN / 2, SLIDE_W - 2 * MARGIN, TITLE_H, &para(title, 2400, true, None, "l"));
    let foot_box = text_box(3, "Footnote", MARGIN, SLIDE_H - MARGIN / 2 - FOOT_H, SLIDE_W - 2 * MARGIN, FOOT_H, &para(foot, 1100, false, Some(0x52514E), "l"));
    format!(
        "{XML}<p:sld xmlns:a=\"{NS_A}\" xmlns:r=\"{NS_R}\" xmlns:p=\"{NS_P}\"><p:cSld>{bg}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{title_box}{body}{foot_box}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )
}

fn rag_hex(r: crate::target::Rag) -> u32 {
    match r {
        crate::target::Rag::Green => crate::charts::tokens::STATUS_GOOD,
        crate::target::Rag::Amber => crate::charts::tokens::STATUS_WARNING,
        crate::target::Rag::Red => crate::charts::tokens::STATUS_CRITICAL,
    }
}

pub(crate) fn shape_xml(id: usize, name: &str, descr: &str, geom: &str, av: &str, rect: (i64, i64, i64, i64), fill: Option<(u32, u32)>, flip_v: bool) -> String {
    let fill = match fill {
        Some((c, alpha)) => format!("<a:solidFill><a:srgbClr val=\"{:06X}\"><a:alpha val=\"{}\"/></a:srgbClr></a:solidFill><a:ln><a:noFill/></a:ln>", c, alpha),
        None => "<a:ln w=\"28575\"><a:solidFill><a:srgbClr val=\"0B0B0B\"/></a:solidFill></a:ln>".to_string(),
    };
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{}\" descr=\"{}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm{}><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm><a:prstGeom prst=\"{}\"><a:avLst>{}</a:avLst></a:prstGeom>{}</p:spPr></p:sp>",
        id,
        esc(name),
        esc(descr),
        if flip_v { " flipV=\"1\"" } else { "" },
        rect.0,
        rect.1,
        rect.2.max(0),
        rect.3.max(0),
        geom,
        av,
        fill
    )
}

/// The bullet bar or gauge of a card as native PowerPoint shapes (so they stay editable): light zones, a dark bar or needle, a target tick.
/// `rect` is where it goes; `first_id` the shape id of the first piece.
fn graphic_shapes(g: &crate::kpi::Graphic, first_id: usize, rect: (i64, i64, i64, i64)) -> String {
    use crate::kpi::KpiVisual;
    let alpha = 35_000;
    let descr = format!("{} against a target of {} (scale {} to {})", g.value_text, g.target_text, g.lo_text, g.hi_text);
    let mut out = String::new();
    let mut id = first_id;
    match g.kind {
        KpiVisual::Gauge => {
            // the dial is the top half of a square of side d, centred at the middle of the bottom edge of the visible half
            let d = rect.2.min(rect.3 * 2);
            let (cx, cy) = (rect.0 + rect.2 / 2, rect.1 + d / 2);
            let (x0, y0) = (cx - d / 2, cy - d / 2);
            for (from, to, rag) in &g.bands {
                let ang = |f: f64| -> i64 { ((10_800_000.0 + 10_800_000.0 * f) as i64) % 21_600_000 };
                let av = format!("<a:gd name=\"adj1\" fmla=\"val {}\"/><a:gd name=\"adj2\" fmla=\"val {}\"/><a:gd name=\"adj3\" fmla=\"val 19000\"/>", ang(g.frac(*from)), ang(g.frac(*to)));
                out.push_str(&shape_xml(id, &format!("Gauge {}", rag.word()), &descr, "blockArc", &av, (x0, y0, d, d), Some((rag_hex(*rag), alpha)), false));
                id += 1;
            }
            let tip = |f: f64, r: f64| -> (i64, i64) {
                let a = std::f64::consts::PI * (1.0 - f);
                (cx + (r * a.cos()) as i64, cy - (r * a.sin()) as i64)
            };
            let line = |id: usize, name: &str, a: (i64, i64), b: (i64, i64)| -> String {
                let (x, y) = (a.0.min(b.0), a.1.min(b.1));
                // a preset line runs from the top left to the bottom right; the other slant is the same line flipped
                let up_right = (b.0 - a.0) * (b.1 - a.1) < 0;
                shape_xml(id, name, &descr, "line", "", (x, y, (a.0 - b.0).abs(), (a.1 - b.1).abs()), None, up_right)
            };
            out.push_str(&line(id, "Gauge needle", (cx, cy), tip(g.frac(g.value), d as f64 / 2.0 * 0.92)));
            out.push_str(&line(id + 1, "Gauge target", tip(g.frac(g.target), d as f64 / 2.0 * 0.58), tip(g.frac(g.target), d as f64 / 2.0 * 1.04)));
        }
        _ => {
            let h = rect.3.min(450_000);
            let y = rect.1;
            let x = |f: f64| rect.0 + (rect.2 as f64 * f) as i64;
            for (from, to, rag) in &g.bands {
                out.push_str(&shape_xml(id, &format!("Bullet {}", rag.word()), &descr, "rect", "", (x(g.frac(*from)), y, x(g.frac(*to)) - x(g.frac(*from)), h), Some((rag_hex(*rag), alpha)), false));
                id += 1;
            }
            out.push_str(&shape_xml(id, "Bullet value", &descr, "rect", "", (rect.0, y + h * 3 / 10, x(g.frac(g.value)) - rect.0, h * 4 / 10), Some((0x0B0B0B, 100_000)), false));
            out.push_str(&shape_xml(id + 1, "Bullet target", &descr, "line", "", (x(g.frac(g.target)), y + h / 20, 0, h * 9 / 10), None, false));
        }
    }
    out
}

fn slides_of(s: &PptxSlide, background: bool) -> Vec<SlideOut> {
    let body = body_for(&s.data, &s.scale, &s.kpi);
    match body {
        Body::Chart(c) => {
            let alt = format!("{}: chart of {} categories", s.title, c.categories.len());
            vec![SlideOut { xml: slide_xml(&s.title, &s.footnote, &chart_frame(4, "rId2", &alt, (MARGIN, MARGIN + TITLE_H, SLIDE_W - 2 * MARGIN, SLIDE_H - 2 * MARGIN - TITLE_H - FOOT_H)), background), chart: Some(c), image: None }]
        }
        Body::Table { head, rows, indent, bold, note } => {
            let parts = table_parts(&head, &rows, &indent, &bold);
            let pages = parts.len();
            parts
                .iter()
                .enumerate()
                .map(|(p, part)| {
                    let title = if pages > 1 { format!("{} ({} of {})", s.title, p + 1, pages) } else { s.title.clone() };
                    let mut foot = s.footnote.clone();
                    if let Some(n) = &note {
                        foot = format!("{} \u{b7} {}", foot, n);
                    }
                    let frame = table_frame(4, part);
                    SlideOut { xml: slide_xml(&title, &foot, &frame, background), chart: None, image: None }
                })
                .collect()
        }
        Body::Kpi { value, value_colour, change, change_colour, words, period, reason, spark, target, graphic } => {
            let pal = crate::design::active_palette(false);
            let ink_sec = pal.text.secondary.u32_rgb();
            let ink_ter = pal.text.tertiary.u32_rgb();
            let mut paras = para(&value, 6000, true, value_colour, "l");
            if !change.is_empty() {
                paras.push_str(&para(&change, 2800, false, change_colour, "l"));
            }
            if !words.is_empty() {
                paras.push_str(&para(&words, 1800, false, Some(ink_sec), "l"));
            }
            if let Some(r) = &reason {
                paras.push_str(&para(r, 1800, false, Some(ink_sec), "l"));
            }
            if !target.is_empty() {
                paras.push_str(&para(&target, 2000, false, Some(ink_sec), "l"));
            }
            if !period.is_empty() {
                paras.push_str(&para(&period, 1800, false, Some(ink_ter), "l"));
            }
            let card = format!(
                "<p:sp><p:nvSpPr><p:cNvPr id=\"4\" name=\"KPI card\" descr=\"{}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm><a:prstGeom prst=\"roundRect\"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:ln></p:spPr><p:txBody><a:bodyPr wrap=\"square\" lIns=\"365760\" anchor=\"ctr\"><a:normAutofit/></a:bodyPr><a:lstStyle/>{}</p:txBody></p:sp>",
                esc(&format!("{} {} {}", value, change, words)),
                MARGIN,
                MARGIN + TITLE_H,
                SLIDE_W - 2 * MARGIN,
                SLIDE_H - 2 * MARGIN - TITLE_H - FOOT_H,
                pal.surfaces.surface.hex_no_hash(),
                pal.lines.border_subtle.hex_no_hash(),
                paras
            );
            // a bullet bar or a gauge for a card with a target, drawn from native shapes (top right of the card)
            let card = match &graphic {
                Some(g) => format!("{}{}", card, graphic_shapes(g, 10, (SLIDE_W - MARGIN - 4_200_000, MARGIN + TITLE_H + 500_000, 3_800_000, 1_500_000))),
                None => card,
            };
            // the sparkline is a small native line chart on the card, bottom right
            let (body, chart) = match spark {
                Some(c) => {
                    let frame = chart_frame(5, "rId2", &format!("{}: the last {} periods", s.title, c.categories.len()), (SLIDE_W - MARGIN - 4_200_000, SLIDE_H - MARGIN - FOOT_H - 1_900_000, 3_800_000, 1_500_000));
                    (format!("{}{}", card, frame), Some(c))
                }
                None => (card, None),
            };
            vec![SlideOut { xml: slide_xml(&s.title, &s.footnote, &body, background), chart, image: None }]
        }
        Body::Text { text, size_hundredths_pt, bold, algn } => {
            let paras: String = text.split('\n').map(|line| para(line, size_hundredths_pt, bold, None, algn)).collect();
            let b = text_box(4, "Text", MARGIN, MARGIN + TITLE_H, SLIDE_W - 2 * MARGIN, SLIDE_H - 2 * MARGIN - TITLE_H - FOOT_H, &paras);
            vec![SlideOut { xml: slide_xml(&s.title, &s.footnote, &b, background), chart: None, image: None }]
        }
        Body::Image { png, w, h, alt } => {
            let (aw, ah) = ((SLIDE_W - 2 * MARGIN) as f64, (SLIDE_H - 2 * MARGIN - TITLE_H - FOOT_H) as f64);
            let k = (aw / w.max(1) as f64).min(ah / h.max(1) as f64);
            let (pw, ph) = ((w as f64 * k) as i64, (h as f64 * k) as i64);
            let (x, y) = (MARGIN + ((aw as i64 - pw) / 2), MARGIN + TITLE_H + ((ah as i64 - ph) / 2));
            let pic = format!(
                "<p:pic><p:nvPicPr><p:cNvPr id=\"4\" name=\"Picture\" descr=\"{}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"rId4\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>",
                esc(&alt), x, y, pw, ph
            );
            vec![SlideOut { xml: slide_xml(&s.title, &s.footnote, &pic, background), chart: None, image: Some(png) }]
        }
        Body::Drawing(e) => {
            let pt = |v: i64| v as f32 / 12_700.0;
            let room = egui::Rect::from_min_size(egui::pos2(pt(MARGIN), pt(MARGIN + TITLE_H)), egui::vec2(pt(SLIDE_W - 2 * MARGIN), pt(SLIDE_H - 2 * MARGIN - TITLE_H - FOOT_H)));
            let shapes = crate::slides::scene::extended_in(&e, room).map_err(anyhow::Error::msg).and_then(|l| crate::slides::pptx::drawing_xml(&format!("{} chart: {}", e.chart.kind, s.title), &l, room, 4));
            let b = shapes.unwrap_or_else(|m| text_box(4, "Message", MARGIN, MARGIN + TITLE_H, SLIDE_W - 2 * MARGIN, 1_000_000, &para(&format!("{m:#}"), 2000, false, None, "l")));
            vec![SlideOut { xml: slide_xml(&s.title, &s.footnote, &b, background), chart: None, image: None }]
        }
        Body::Note(m) => {
            let ink_sec = crate::design::active_palette(false).text.secondary.u32_rgb();
            let b = text_box(4, "Message", MARGIN, MARGIN + TITLE_H, SLIDE_W - 2 * MARGIN, 1_000_000, &para(&m, 2000, false, Some(ink_sec), "l"));
            vec![SlideOut { xml: slide_xml(&s.title, &s.footnote, &b, background), chart: None, image: None }]
        }
    }
}

pub fn theme_xml() -> String {
    let p = crate::design::active_palette(false);
    let c = [p.text.primary, p.surfaces.surface, p.text.secondary, p.surfaces.canvas, p.brand.brand, p.data.series[1], p.data.series[2], p.data.series[3], p.data.series[4], p.data.series[5], p.text.link];
    theme_xml_with(c.map(|c| c.hex_no_hash()), "Segoe UI")
}

/// A theme of these colours (two darks and lights in turn, six accents, the links) and this font.
pub(crate) fn theme_xml_with(colours: [String; 11], font: &str) -> String {
    let app = crate::edition::APP_NAME;
    let font = esc(font);
    let [dk1, lt1, dk2, lt2, a1, a2, a3, a4, a5, a6, hl] = colours;
    format!(
        r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="{app}"><a:themeElements><a:clrScheme name="{app}"><a:dk1><a:srgbClr val="{dk1}"/></a:dk1><a:lt1><a:srgbClr val="{lt1}"/></a:lt1><a:dk2><a:srgbClr val="{dk2}"/></a:dk2><a:lt2><a:srgbClr val="{lt2}"/></a:lt2><a:accent1><a:srgbClr val="{a1}"/></a:accent1><a:accent2><a:srgbClr val="{a2}"/></a:accent2><a:accent3><a:srgbClr val="{a3}"/></a:accent3><a:accent4><a:srgbClr val="{a4}"/></a:accent4><a:accent5><a:srgbClr val="{a5}"/></a:accent5><a:accent6><a:srgbClr val="{a6}"/></a:accent6><a:hlink><a:srgbClr val="{hl}"/></a:hlink><a:folHlink><a:srgbClr val="{a6}"/></a:folHlink></a:clrScheme><a:fontScheme name="{app}"><a:majorFont><a:latin typeface="{font}"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="{font}"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="{app}"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#
    )
}

pub(crate) fn rels(items: &[(&str, &str, &str)]) -> String {
    format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}</Relationships>", items.iter().map(|(id, ty, target)| format!("<Relationship Id=\"{}\" Type=\"{}/{}\" Target=\"{}\"/>", id, REL, ty, target)).collect::<String>())
}

/// The package. `stored` writes every entry uncompressed (to show what Deflate saves).
pub fn build_pptx_with(plan: &PptxPlan, stored: bool) -> Result<Vec<u8>> {
    if plan.slides.is_empty() {
        bail!("The dashboard has no items to put on slides. Add a chart, a pivot or a card first.");
    }
    let has_bg = plan.background.is_some();
    let mut slides: Vec<SlideOut> = Vec::new();
    for s in &plan.slides {
        slides.extend(slides_of(s, has_bg));
    }
    let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
    let mut put = |name: &str, data: Vec<u8>| parts.push((name.to_string(), data));
    let n = slides.len();
    let mut ct = format!("{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"xlsx\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/><Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/><Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>");
    let mut charts = 0usize;
    for (i, s) in slides.iter().enumerate() {
        ct.push_str(&format!("<Override PartName=\"/ppt/slides/slide{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>", i + 1));
        if s.chart.is_some() {
            charts += 1;
            ct.push_str(&format!("<Override PartName=\"/ppt/charts/chart{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawingml.chart+xml\"/>", charts));
        }
    }
    ct.push_str("</Types>");
    put("[Content_Types].xml", ct.into_bytes());
    put("_rels/.rels", rels(&[("rId1", "officeDocument", "ppt/presentation.xml"), ("rId2", "metadata/core-properties", "docProps/core.xml")]).replace(&format!("{}/metadata/core-properties", REL), "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties").into_bytes());
    put("docProps/core.xml", format!("{XML}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator></cp:coreProperties>", esc(&plan.title), crate::edition::APP_NAME).into_bytes());
    let sld_ids: String = (0..n).map(|i| format!("<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 256 + i, i + 2)).collect();
    put("ppt/presentation.xml", format!("{XML}<p:presentation xmlns:a=\"{NS_A}\" xmlns:r=\"{NS_R}\" xmlns:p=\"{NS_P}\"><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>{sld_ids}</p:sldIdLst><p:sldSz cx=\"{SLIDE_W}\" cy=\"{SLIDE_H}\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>").into_bytes());
    let mut prels: Vec<(String, &str, String)> = vec![("rId1".into(), "slideMaster", "slideMasters/slideMaster1.xml".into())];
    for i in 0..n {
        prels.push((format!("rId{}", i + 2), "slide", format!("slides/slide{}.xml", i + 1)));
    }
    prels.push((format!("rId{}", n + 2), "theme", "theme/theme1.xml".into()));
    let prels_ref: Vec<(&str, &str, &str)> = prels.iter().map(|(a, b, c)| (a.as_str(), *b, c.as_str())).collect();
    put("ppt/_rels/presentation.xml.rels", rels(&prels_ref).into_bytes());
    put("ppt/theme/theme1.xml", format!("{XML}{}", theme_xml()).into_bytes());
    put("ppt/slideMasters/slideMaster1.xml", format!("{XML}<p:sldMaster xmlns:a=\"{NS_A}\" xmlns:r=\"{NS_R}\" xmlns:p=\"{NS_P}\"><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld><p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/><p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst></p:sldMaster>").into_bytes());
    put("ppt/slideMasters/_rels/slideMaster1.xml.rels", rels(&[("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml"), ("rId2", "theme", "../theme/theme1.xml")]).into_bytes());
    put("ppt/slideLayouts/slideLayout1.xml", format!("{XML}<p:sldLayout xmlns:a=\"{NS_A}\" xmlns:r=\"{NS_R}\" xmlns:p=\"{NS_P}\" type=\"blank\" preserve=\"1\"><p:cSld name=\"Blank\"><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>").into_bytes());
    put("ppt/slideLayouts/_rels/slideLayout1.xml.rels", rels(&[("rId1", "slideMaster", "../slideMasters/slideMaster1.xml")]).into_bytes());
    if let Some(png) = &plan.background {
        put("ppt/media/image1.png", png.clone());
    }
    let mut chart_no = 0usize;
    for (i, s) in slides.iter().enumerate() {
        put(&format!("ppt/slides/slide{}.xml", i + 1), s.xml.clone().into_bytes());
        let mut r: Vec<(String, &str, String)> = vec![("rId1".into(), "slideLayout", "../slideLayouts/slideLayout1.xml".into())];
        if let Some(c) = &s.chart {
            chart_no += 1;
            r.push(("rId2".into(), "chart", format!("../charts/chart{}.xml", chart_no)));
            put(&format!("ppt/charts/chart{}.xml", chart_no), chart_xml(c).into_bytes());
            put(&format!("ppt/charts/_rels/chart{}.xml.rels", chart_no), rels(&[("rId1", "package", &format!("../embeddings/Microsoft_Excel_Sheet{}.xlsx", chart_no))]).into_bytes());
            put(&format!("ppt/embeddings/Microsoft_Excel_Sheet{}.xlsx", chart_no), workbook(c).with_context(|| format!("The workbook behind the chart on slide {} could not be written", i + 1))?);
        }
        if has_bg {
            r.push(("rId3".into(), "image", "../media/image1.png".into()));
        }
        if let Some(png) = &s.image {
            put(&format!("ppt/media/slide{}.png", i + 1), png.clone());
            r.push(("rId4".into(), "image", format!("../media/slide{}.png", i + 1)));
        }
        let rr: Vec<(&str, &str, &str)> = r.iter().map(|(a, b, c)| (a.as_str(), *b, c.as_str())).collect();
        put(&format!("ppt/slides/_rels/slide{}.xml.rels", i + 1), rels(&rr).into_bytes());
    }
    let total: u64 = parts.iter().map(|(_, d)| d.len() as u64).sum();
    if total > MAX_PACKAGE_BYTES {
        bail!("The presentation would be {:.1} GB, over the 4 GB a PowerPoint file can hold. Put fewer items or fewer pivot rows in it.", total as f64 / 1_073_741_824.0);
    }
    let method = if stored { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
    let opts = zip::write::SimpleFileOptions::default().compression_method(method);
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in &parts {
        z.start_file(name.as_str(), opts).with_context(|| format!("The part {} could not be added to the presentation", name))?;
        z.write_all(data)?;
    }
    Ok(z.finish()?.into_inner())
}

pub fn build_pptx(plan: &PptxPlan) -> Result<Vec<u8>> {
    build_pptx_with(plan, false)
}

/// Writes the presentation to `path` through a temporary file, so a failure leaves no half-written file.
pub fn write_pptx(path: &std::path::Path, plan: &PptxPlan) -> Result<()> {
    let bytes = build_pptx(plan)?;
    let tmp = path.with_extension("pptx.part");
    std::fs::write(&tmp, &bytes).with_context(|| format!("The file {} could not be written. Close it in PowerPoint and try again.", path.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("The file {} could not be replaced. Close it in PowerPoint and try again.", path.display()))?;
    Ok(())
}
