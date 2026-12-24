//! v6 T6: the target of a Bullet chart, worked out once for the screen and every export. The app draws one bar per category with a
//! dark tick at its target; Excel, PowerPoint, the web pages and the Python script draw the same tick from what is here, never the
//! target as a second set of bars.

use super::axis::ValueKind;
use super::data::ChartData;
use super::layout::value_kind;
use super::spec::{LimitTick, Status};

/// Where the ticks come from.
#[derive(Clone, Debug, PartialEq)]
enum Source {
    /// The chart's second value, one target per bar.
    Column { name: String, same_unit: bool },
    /// The chart's first line ("Budget"), the same for every bar.
    Line(String, f64),
    /// Neither: the average of the bars.
    Average(f64),
}

/// The targets of a bullet chart, in the numbers of the bars (not divided by the chart's unit).
#[derive(Clone, Debug, PartialEq)]
pub struct Bullet {
    from: Source,
    /// One per category; `None` where there is no target to draw.
    pub targets: Vec<Option<f64>>,
}

/// The targets of `data`, or `None` when it is not drawn as a bullet.
pub fn of(data: &ChartData) -> Option<Bullet> {
    if !data.spec.bullet || !super::visual::is_bullet(&data.spec) || !super::visual_draw::applies(data) {
        return None;
    }
    let n = data.categories.len();
    let bars: Vec<f64> = data.values.first().into_iter().flatten().filter_map(|v| *v).collect();
    let from = if data.measure_count() == 2 {
        Source::Column { name: data.measure_names.get(1).cloned().unwrap_or_default(), same_unit: value_kind(&data.spec, 1) == value_kind(&data.spec, 0) }
    } else if let Some(r) = data.spec.ref_lines.iter().find(|r| r.panel == 0) {
        Source::Line(if r.label.is_empty() { "Line".to_string() } else { r.label.clone() }, r.value)
    } else {
        Source::Average(if bars.is_empty() { 0.0 } else { bars.iter().sum::<f64>() / bars.len() as f64 })
    };
    let targets = match &from {
        Source::Column { same_unit: false, .. } => vec![None; n],
        Source::Column { .. } => {
            let row = data.extra.first().and_then(|e| e.values.first());
            (0..n).map(|i| row.and_then(|r| r.get(i)).copied().flatten()).collect()
        }
        Source::Line(_, v) | Source::Average(v) => vec![Some(*v); n],
    };
    Some(Bullet { from, targets })
}

impl Bullet {
    /// The target is the chart's own column (not a line or the average).
    pub fn own(&self) -> bool {
        matches!(self.from, Source::Column { .. })
    }

    /// What the tick is: "Target of Balance", "Budget" or "Average of the bars".
    pub fn name(&self) -> String {
        match &self.from {
            Source::Column { name, .. } => name.clone(),
            Source::Line(word, _) => word.clone(),
            Source::Average(_) => "Average of the bars".to_string(),
        }
    }

    /// The sentence under the chart; `fmt` writes a number of the bars.
    pub fn note(&self, fmt: impl Fn(f64) -> String) -> String {
        match &self.from {
            Source::Column { name, same_unit: false } => format!("{name} is not in the unit of the bars, so it is not drawn as their target"),
            Source::Column { name, .. } => format!("Target tick: {name}"),
            Source::Line(word, v) => format!("Tick: {word}, {}", fmt(*v)),
            Source::Average(v) => format!("Tick: the average of the bars, {}", fmt(*v)),
        }
    }

    /// The chart with its bars alone, the targets as ticks on the categories (`limit_ticks`), under the title it had. The chart's own
    /// lines stay when the target is a column.
    pub fn bars(&self, data: &ChartData) -> ChartData {
        let mut d = data.clone();
        d.spec.title = super::layout::chart_title(data);
        d.spec.measures = data.spec.measure_list().into_iter().take(1).collect();
        d.measure_names.truncate(1);
        d.extra.clear();
        if !self.own() {
            d.spec.ref_lines.clear();
        }
        d.spec.limit_ticks = data.categories.iter().zip(&self.targets).filter_map(|(c, t)| t.map(|value| LimitTick { panel: 0, category: c.clone(), value, status: Status::Neutral, breach: String::new() })).collect();
        d
    }

    /// The tick's lines of a bar's tooltip: the target, and the bar as a share of it.
    pub fn tip(&self, category: usize, bar: Option<f64>, fmt: impl Fn(f64) -> String) -> String {
        let Some(t) = self.targets.get(category).copied().flatten() else { return String::new() };
        let share = bar.filter(|_| t != 0.0).map(|v| format!("\n{}% of target", crate::models::format_with_commas(v / t * 100.0, 1))).unwrap_or_default();
        format!("\n{}: {}{share}", self.name(), fmt(t))
    }
}

/// How the bars' number is written in the note and the tooltip of an export that uses the chart's options.
pub fn number(v: f64, vk: ValueKind, opts: &super::layout::LayoutOpts) -> String {
    super::axis::value_text(super::layout::scaled(v, vk, opts), vk, opts.decimals, false)
}

/// How Excel and PowerPoint draw the ticks. The target is a second series that cannot be seen, lying over the bars and holding the real
/// numbers (so a changed target moves its tick, and pointing at it says it); its error bar is the tick: a very short, very thick line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OfficeTick {
    /// How far the error bar goes to each side of the target, in the axis's numbers.
    pub reach: f64,
    /// The thickness of its line in points: the height of the tick.
    pub height_pt: f64,
    /// The colour of the tick.
    pub colour: u32,
}

/// The gap between the bars of a chart in an Office file, in % of a bar.
pub const OFFICE_GAP: u16 = 80;

/// The ticks of `n` bars on an axis from `lo` to `hi`, in a plot about `plot_h_pt` points high: a little taller than a bar, never as
/// tall as the row, and about 3 px wide on a chart 700 px wide.
pub fn office_tick(n: usize, plot_h_pt: f64, lo: f64, hi: f64) -> OfficeTick {
    let row = plot_h_pt / n.max(1) as f64;
    let bar = row / (1.0 + OFFICE_GAP as f64 / 100.0);
    OfficeTick { reach: (hi - lo) * 0.0025, height_pt: (bar + 6.0).min(row * 0.85), colour: super::tokens::proto::LINE_LIGHT }
}
