//! v6 V1: the rules the Visuals page applies to a chart. Its type (the eight of the prototype), the X hierarchy (the drill
//! levels), the left and right values, Sort and Top N, and the analytics (the average line, the trend, the callout). The page
//! only lays out and calls these; every number (the average, the trend, the largest bar) is worked out here.

use std::borrow::Cow;

use super::data::ChartData;
use super::layout::{ChartLayout, Face, LText, Measure, Prim, Role};
use super::spec::{ChartAgg, ChartKind, ChartNote, ChartSpec, DrillLevel, MeasureSpec, PanelSpec, RefLine, Status, DEFAULT_TOP_N};
use super::tokens as t;
use crate::chart::OTHER_LABEL;
use crate::sort_lists::SortOrder;
use egui::{pos2, Color32, Pos2};

/// The chart types of the inspector's grid, in the prototype's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualType {
    Column,
    Bar,
    Combo,
    Line,
    Donut,
    Treemap,
    Waterfall,
    Bullet,
}

impl VisualType {
    pub const ALL: [VisualType; 8] = [VisualType::Column, VisualType::Bar, VisualType::Combo, VisualType::Line, VisualType::Donut, VisualType::Treemap, VisualType::Waterfall, VisualType::Bullet];

    pub fn label(self) -> &'static str {
        match self {
            VisualType::Column => "Column",
            VisualType::Bar => "Bar",
            VisualType::Combo => "Combo",
            VisualType::Line => "Line",
            VisualType::Donut => "Donut",
            VisualType::Treemap => "Treemap",
            VisualType::Waterfall => "Waterfall",
            VisualType::Bullet => "Bullet",
        }
    }

    /// Why the app cannot draw this type in a visual; `None` when it can (v6 Q3: all eight are drawn).
    pub fn unavailable(self) -> Option<&'static str> {
        None
    }
}

/// The type a chart is, as the inspector names it; `None` for the forms of the gallery that are not one of the eight.
pub fn type_of(spec: &ChartSpec) -> Option<VisualType> {
    if is_combo(spec) {
        return Some(VisualType::Combo);
    }
    match spec.kind {
        ChartKind::Bar if spec.horizontal && spec.bullet => Some(VisualType::Bullet),
        ChartKind::Bar if spec.horizontal => Some(VisualType::Bar),
        ChartKind::Bar => Some(VisualType::Column),
        ChartKind::Line => Some(VisualType::Line),
        ChartKind::Donut => Some(VisualType::Donut),
        ChartKind::Treemap => Some(VisualType::Treemap),
        ChartKind::Waterfall => Some(VisualType::Waterfall),
        _ => None,
    }
}

/// The type's word for the card ("Column", or the gallery's own name for the other forms).
pub fn type_word(spec: &ChartSpec) -> &'static str {
    type_of(spec).map(VisualType::label).unwrap_or_else(|| spec.kind.label())
}

/// A combo is columns of the first value with a line of the second. With a Style Preset (every visual) it is one chart, the bars on
/// the left axis and the line on the right (v6 Q3, the owner's choice); the chart studio draws the same spec as two linked panels.
pub fn is_combo(spec: &ChartSpec) -> bool {
    spec.panels.len() == 2 && spec.panels[0].kind == ChartKind::Bar && spec.panels[1].kind == ChartKind::Line && spec.measures.len() >= 2
}

/// A bullet chart: a second value, when it has one, is its target (one number for each bar).
pub fn is_bullet(spec: &ChartSpec) -> bool {
    type_of(spec) == Some(VisualType::Bullet)
}

/// What a visual still needs before it can be drawn (U2): a field on the X axis, a Left Y value, and a combo's Right Y value. `None` when it can be drawn; a Python chart always can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// Nothing is on the chart: a new visual, or one with every field taken out.
    All,
    X,
    LeftY,
    RightY,
}

pub fn missing(spec: &ChartSpec) -> Option<Missing> {
    if spec.python.is_some() {
        return None;
    }
    let has = |m: &MeasureSpec| m.column.as_deref().is_some_and(|c| !c.trim().is_empty()) || m.agg == ChartAgg::Count;
    let ms = spec.measure_list();
    if spec.kind == ChartKind::Histogram {
        // a histogram counts the values of one column, taken from either box
        let named = !spec.category.trim().is_empty() || ms.first().is_some_and(|m| m.column.as_deref().is_some_and(|c| !c.trim().is_empty()));
        return if named { None } else { Some(Missing::All) };
    }
    let no_x = spec.category.trim().is_empty();
    let no_left = !ms.first().is_some_and(has);
    if no_x && no_left && !ms.iter().any(has) {
        Some(Missing::All)
    } else if no_x {
        Some(Missing::X)
    } else if no_left {
        Some(Missing::LeftY)
    } else if ms.iter().any(|m| !has(m)) {
        Some(Missing::RightY)
    } else {
        None
    }
}

/// Turns the chart into `t`. A combo needs a second value: the one it has, or `y2` (the page offers the first rate column).
pub fn set_type(spec: &mut ChartSpec, t: VisualType, y2: Option<MeasureSpec>) -> Result<(), String> {
    if let Some(why) = t.unavailable() {
        return Err(why.to_string());
    }
    if t == VisualType::Combo {
        let mut ms = spec.measure_list();
        if ms.len() < 2 {
            match y2 {
                Some(m) => ms.push(m),
                None => return Err("A combo chart needs a second number for its line: press Y2 on a number field first.".to_string()),
            }
        }
        ms.truncate(2);
        spec.kind = ChartKind::Bar;
        spec.horizontal = false;
        spec.bullet = false;
        set_measures(spec, ms);
        spec.panels = vec![PanelSpec { kind: ChartKind::Bar, measures: vec![0], title: String::new(), single: false }, PanelSpec { kind: ChartKind::Line, measures: vec![1], title: String::new(), single: false }];
        return Ok(());
    }
    // the line of a combo and the target of a bullet belong to their own type
    if is_combo(spec) || (is_bullet(spec) && t != VisualType::Bullet) {
        spec.panels.clear();
        let mut ms = spec.measure_list();
        ms.truncate(1);
        set_measures(spec, ms);
    }
    let (kind, horizontal) = match t {
        VisualType::Column => (ChartKind::Bar, false),
        VisualType::Bar => (ChartKind::Bar, true),
        VisualType::Line => (ChartKind::Line, false),
        VisualType::Donut => (ChartKind::Donut, false),
        VisualType::Waterfall => (ChartKind::Waterfall, false),
        VisualType::Treemap => (ChartKind::Treemap, false),
        VisualType::Bullet => (ChartKind::Bar, true),
        VisualType::Combo => return Err("A combo is set above.".to_string()),
    };
    spec.kind = kind;
    spec.horizontal = horizontal;
    spec.bullet = t == VisualType::Bullet;
    // what the new type can't draw goes with the old one (Undo brings it back): a forecast needs a line, a target line an axis
    if t != VisualType::Line {
        spec.forecast = None;
    }
    if matches!(t, VisualType::Donut | VisualType::Treemap | VisualType::Waterfall) {
        spec.target = None;
    }
    // the prototype's waterfall: the first bar, every step after it, and the total worked out at the end
    if t == VisualType::Waterfall {
        spec.waterfall = super::spec::WaterfallMode::StartSteps;
    }
    Ok(())
}

/// Puts the measures back with the first one also in the Phase 6 fields (the titles read those), and the list itself only when
/// there is more than one.
fn set_measures(spec: &mut ChartSpec, ms: Vec<MeasureSpec>) {
    if let Some(m0) = ms.first() {
        spec.value = m0.column.clone();
        spec.agg = m0.agg;
        spec.weight = m0.weight.clone();
        spec.time = m0.time;
    }
    // one plain measure is the old fields; a rate keeps its place in the list, which says it is a percentage
    spec.measures = if ms.len() > 1 || ms.first().is_some_and(|m| m.pct) { ms } else { Vec::new() };
    spec.value_models = spec.value_model_fields();
}

// ------------------------------------------------------------------------------------------ the X hierarchy

/// The level the chart's category is when it has no drill levels.
fn base_level(spec: &ChartSpec) -> DrillLevel {
    DrillLevel {
        name: spec.category.clone(),
        part: spec.category_part.clone().filter(|p| p.name == spec.category),
        model: spec.category_model.clone().filter(|m| m.name == spec.category),
    }
}

/// The X hierarchy, top first: the drill levels, or the one category.
pub fn x_levels(spec: &ChartSpec) -> Vec<DrillLevel> {
    if spec.has_drill() {
        spec.drill.clone()
    } else if spec.category.is_empty() {
        Vec::new()
    } else {
        vec![base_level(spec)]
    }
}

/// Adds `level` under the hierarchy. Returns false when it is already in it. The chart goes back to the top level.
pub fn add_x(spec: &mut ChartSpec, level: DrillLevel) -> bool {
    let mut levels = x_levels(spec);
    if levels.iter().any(|l| l.name == level.name) {
        return false;
    }
    levels.push(level);
    apply_levels(spec, levels);
    true
}

/// Takes level `i` out of the hierarchy. The last one can go too: the visual then waits for a field (`missing`).
pub fn remove_x(spec: &mut ChartSpec, i: usize) -> Result<(), String> {
    let mut levels = x_levels(spec);
    if i >= levels.len() {
        return Err("That field is no longer on the X axis.".to_string());
    }
    levels.remove(i);
    if levels.is_empty() {
        // what was drilled into, picked or highlighted belonged to the field that went
        levels.push(DrillLevel::default());
        spec.highlight = None;
    }
    apply_levels(spec, levels);
    Ok(())
}

fn apply_levels(spec: &mut ChartSpec, levels: Vec<DrillLevel>) {
    if levels.len() == 1 {
        let l = levels.into_iter().next().unwrap_or_default();
        spec.drill.clear();
        spec.drill_path.clear();
        spec.drill_expand = false;
        spec.category = l.name;
        spec.category_part = l.part;
        spec.category_model = l.model;
    } else {
        spec.set_drill(levels);
    }
}

/// "↑ Drill up": one level back up. Returns false at the top.
pub fn drill_up(spec: &mut ChartSpec) -> bool {
    if spec.depth() == 0 {
        return false;
    }
    spec.drill_to(spec.depth() - 1);
    true
}

/// The prototype's messages when there is no level below.
pub const AT_LOWEST: &str = "Already at lowest hierarchy level";
pub const NO_CHILD: &str = "No child level to expand";

/// "Next level": the chart by the level below, with every value of this one.
pub fn next_level(spec: &mut ChartSpec) -> Result<bool, String> {
    can_drill(spec)?;
    if spec.next_level() { Ok(true) } else { Err(AT_LOWEST.to_string()) }
}

/// "Expand all": this level and the one below together; pressed again, back to one level.
pub fn toggle_expand(spec: &mut ChartSpec) -> Result<bool, String> {
    can_drill(spec)?;
    if spec.toggle_expand() { Ok(true) } else { Err(NO_CHILD.to_string()) }
}

fn can_drill(spec: &ChartSpec) -> Result<(), String> {
    spec.kind.drill_reason().map_or(Ok(()), |why| Err(why.to_string()))
}

/// "Level: Region" with the value drilled into: "Level: Branch (Dhaka)"; both levels when expanded.
pub fn level_text(spec: &ChartSpec) -> String {
    let name = spec.current_level().cloned().unwrap_or_else(|| base_level(spec)).short().to_string();
    if let Some(child) = spec.expand_child() {
        return format!("{name} \u{203a} {}", child.short());
    }
    match spec.drill_path.last() {
        Some((_, Some(v))) => format!("{name} ({v})"),
        _ => name,
    }
}

// ------------------------------------------------------------------------------------------ the values

/// How a number column is added up when it is put on an axis: a rate is averaged weighted by `weight` (the owner's rule: never a
/// plain average of rates), anything else is summed. A rate with no balance column to weight it by is refused.
pub fn measure_for(column: &str, is_rate: bool, weight: Option<String>) -> Result<MeasureSpec, String> {
    if is_rate {
        let Some(w) = weight else {
            return Err(format!("'{column}' is a rate, so it is averaged weighted by a balance, and this table has no balance column. Mark one as Balance in Manage columns."));
        };
        return Ok(MeasureSpec { column: Some(column.to_string()), agg: ChartAgg::WeightedAvg, weight: Some(w), pct: true, ..Default::default() });
    }
    Ok(MeasureSpec { column: Some(column.to_string()), agg: ChartAgg::Sum, ..Default::default() })
}

/// The left (`slot` 0) or right (1) value from the linked column `field` (v6 T4), or from the chart's own table (`None`).
pub fn set_value_from(spec: &mut ChartSpec, slot: usize, m: MeasureSpec, field: Option<crate::model::ModelFieldRef>) -> Result<(), String> {
    if let Some(f) = field {
        if x_levels(spec).iter().any(|l| l.name == f.name) {
            return Err(format!("'{}' is on the X axis already. Take it off there first.", f.name));
        }
        spec.value_models.retain(|x| x.name != f.name);
        spec.value_models.push(f);
    }
    set_value(spec, slot, m)
}

/// The name of a value for the page: a linked column without its table ("Limit"), as the prototype writes it.
pub fn value_word(spec: &ChartSpec, m: &MeasureSpec) -> String {
    let Some(c) = &m.column else { return "Rows".to_string() };
    spec.value_models.iter().find(|f| f.name == *c).map(|f| f.column.clone()).unwrap_or_else(|| c.clone())
}

/// The left (`slot` 0) or right (1) value. Setting the right one makes the chart a combo; on a bullet chart it is the target.
pub fn set_value(spec: &mut ChartSpec, slot: usize, m: MeasureSpec) -> Result<(), String> {
    let mut ms = spec.measure_list();
    if slot == 0 {
        if let Some(first) = ms.first_mut() {
            *first = m;
        }
        set_measures(spec, ms);
        return Ok(());
    }
    if ms.len() >= 2 {
        ms[1] = m;
    } else {
        ms.push(m);
    }
    set_measures(spec, ms);
    if is_bullet(spec) {
        return Ok(());
    }
    set_type(spec, VisualType::Combo, None)
}

/// The × of the left value: the axis waits for a field (`missing`); a combo keeps its line's value.
pub fn clear_left(spec: &mut ChartSpec) {
    let mut ms = spec.measure_list();
    if let Some(first) = ms.first_mut() {
        *first = MeasureSpec::default();
    }
    set_measures(spec, ms);
}

/// "Clear" on the right value: the chart is columns again.
pub fn clear_right(spec: &mut ChartSpec) {
    if is_combo(spec) {
        let _ = set_type(spec, VisualType::Column, None);
    } else {
        let mut ms = spec.measure_list();
        ms.truncate(1);
        set_measures(spec, ms);
    }
}

/// The value on the left (0) or right (1) axis, if any.
pub fn value_of(spec: &ChartSpec, slot: usize) -> Option<MeasureSpec> {
    let ms = spec.measure_list();
    if slot == 1 && !is_combo(spec) && !is_bullet(spec) {
        return None;
    }
    ms.get(slot).cloned().filter(|m| m.column.is_some() || m.agg == ChartAgg::Count)
}

/// The aggregations the prototype offers on each axis, with their words.
pub fn agg_choices(slot: usize) -> &'static [(ChartAgg, &'static str)] {
    if slot == 0 {
        &[(ChartAgg::Sum, "Sum"), (ChartAgg::WeightedAvg, "WAVG"), (ChartAgg::Average, "Avg"), (ChartAgg::Count, "Count")]
    } else {
        &[(ChartAgg::WeightedAvg, "WAVG"), (ChartAgg::Average, "Avg"), (ChartAgg::Sum, "Sum")]
    }
}

/// The word for a balance's total: its closing balance, as the pivot calls it.
pub const CLOSING: &str = "Closing";

/// The word of an aggregation on the page ("WAVG").
pub fn agg_word(a: ChartAgg) -> &'static str {
    match a {
        ChartAgg::Sum => "Sum",
        ChartAgg::WeightedAvg => "WAVG",
        ChartAgg::Average => "Avg",
        ChartAgg::Count => "Count",
        ChartAgg::Min => "Min",
        ChartAgg::Max => "Max",
    }
}

/// Changes how value `slot` is added up. A weighted average takes `weight` (the balance column); without one it is refused.
pub fn set_agg(spec: &mut ChartSpec, slot: usize, agg: ChartAgg, weight: Option<String>) -> Result<(), String> {
    let mut ms = spec.measure_list();
    let Some(m) = ms.get_mut(slot) else {
        return Err("There is no value on that axis.".to_string());
    };
    if agg == ChartAgg::WeightedAvg {
        let Some(w) = weight.or_else(|| m.weight.clone()) else {
            return Err("A weighted average needs a balance column to weight by, and this table has none. Mark one as Balance in Manage columns.".to_string());
        };
        m.weight = Some(w);
    }
    m.agg = agg;
    m.time = None;
    set_measures(spec, ms);
    Ok(())
}

// ------------------------------------------------------------------------------------------ sort and Top N

/// "Sort ▼" (largest first) or "Sort ▲" (smallest first).
pub fn sorted_ascending(spec: &ChartSpec) -> bool {
    spec.by_value && spec.sort_ascending
}

/// The Sort button: largest first, then smallest first, then largest first again.
pub fn toggle_sort(spec: &mut ChartSpec) {
    if spec.by_value && !spec.sort_ascending {
        spec.sort_ascending = true;
    } else {
        spec.by_value = true;
        spec.sort_ascending = false;
    }
}

/// The categories by their names: natural, a sort list or a built-in order, as it is or turned round.
pub fn order_by_name(spec: &mut ChartSpec, order: SortOrder, descending: bool) {
    spec.by_value = false;
    spec.sort_ascending = false;
    spec.order = order;
    spec.order_descending = descending;
}

/// The categories by the first value.
pub fn order_by_value(spec: &mut ChartSpec, descending: bool) {
    spec.by_value = true;
    spec.sort_ascending = !descending;
}

/// The Top N choices of the toolbar: 0 is "All Items" (the engine's limit of categories before the rest are "Other").
pub const TOP_CHOICES: [(usize, &str); 3] = [(0, "All Items"), (3, "Top 3 + Other"), (5, "Top 5 + Other")];

/// The Top N choice the chart is on.
pub fn top_choice(spec: &ChartSpec) -> usize {
    match spec.top_n {
        3 => 3,
        5 => 5,
        _ => 0,
    }
}

pub fn set_top(spec: &mut ChartSpec, n: usize) {
    // on a date axis "All" is every period: none may be folded into "Other"
    let dates = x_levels(spec).first().is_some_and(|l| l.part.is_some());
    spec.top_n = match n {
        0 if dates => FORECAST_MONTHS,
        0 => DEFAULT_TOP_N,
        n => n,
    };
}

// ------------------------------------------------------------------------------------------ analytics

/// The forms a reference line is drawn on: bars, columns and lines on one value axis.
fn reference_form(spec: &ChartSpec) -> bool {
    matches!(spec.kind, ChartKind::Bar | ChartKind::Line | ChartKind::Area) && spec.facet.is_none()
}

/// The forms the trend is drawn on: columns and lines, left to right.
fn trend_form(spec: &ChartSpec) -> bool {
    reference_form(spec) && !spec.horizontal
}

/// Why a reference line (the average or a target) cannot be drawn on this chart; `None` when it can.
pub fn reference_reason(spec: &ChartSpec) -> Option<&'static str> {
    (!reference_form(spec)).then_some("A reference line is drawn on column, bar, bullet, line and combo charts (not on donuts, treemaps, waterfalls or small multiples).")
}

/// Why the trend cannot be drawn on this chart; `None` when it can.
pub fn trend_reason(spec: &ChartSpec) -> Option<&'static str> {
    (!trend_form(spec)).then_some("The trend is drawn on column, line and combo charts (not on bars, donuts, treemaps, waterfalls or small multiples).")
}

/// Why a forecast cannot be drawn on this chart as it is; `None` when it can be tried (the engine checks the months).
pub fn forecast_reason(spec: &ChartSpec) -> Option<&'static str> {
    if spec.kind != ChartKind::Line || !spec.panels.is_empty() {
        Some("A forecast continues a line. Pick the Line chart, with a date's Month-Year on the X axis.")
    } else if spec.measure_list().len() > 1 || spec.facet.is_some() {
        Some("A forecast works on one value and no small multiples.")
    } else {
        None
    }
}

/// The most months a line with a forecast reads before the rest would be folded into "Other" (which is not a month).
pub const FORECAST_MONTHS: usize = 240;

/// Each category's total over the series as shown, with "Other" left out (it folds many categories into one).
fn category_totals(data: &ChartData) -> Vec<Option<f64>> {
    (0..data.categories.len())
        .map(|c| {
            if data.categories.get(c).is_some_and(|n| n == OTHER_LABEL) {
                return None;
            }
            let vals: Vec<f64> = data.values.iter().filter_map(|s| s.get(c).copied().flatten()).collect();
            if vals.is_empty() {
                None
            } else {
                Some(vals.iter().sum())
            }
        })
        .collect()
}

/// The average of the bars (or points) shown: the plain mean of each category's value, "Other" left out.
pub fn average_of(data: &ChartData) -> Option<f64> {
    let v: Vec<f64> = category_totals(data).into_iter().flatten().collect();
    if v.is_empty() {
        None
    } else {
        Some(v.iter().sum::<f64>() / v.len() as f64)
    }
}

/// The straight line (least squares over the category positions) through `values`; `None` with fewer than two numbers.
pub fn trend_values(values: &[Option<f64>]) -> Option<Vec<f64>> {
    let pts: Vec<(f64, f64)> = values.iter().enumerate().filter_map(|(i, v)| v.map(|v| (i as f64, v))).collect();
    if pts.len() < 2 {
        return None;
    }
    let n = pts.len() as f64;
    let mx = pts.iter().map(|p| p.0).sum::<f64>() / n;
    let my = pts.iter().map(|p| p.1).sum::<f64>() / n;
    let sxx: f64 = pts.iter().map(|p| (p.0 - mx) * (p.0 - mx)).sum();
    if sxx == 0.0 {
        return None;
    }
    let sxy: f64 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let slope = sxy / sxx;
    Some((0..values.len()).map(|i| my + slope * (i as f64 - mx)).collect())
}

/// The data with the average line among its reference lines when the chart asks for one (the layout draws it like any
/// reference line, so the screen, the PDF and the pictures all have it).
pub fn with_average_line(data: &ChartData) -> Cow<'_, ChartData> {
    if !data.spec.average_line || !reference_form(&data.spec) {
        return Cow::Borrowed(data);
    }
    let Some(avg) = average_of(data) else {
        return Cow::Borrowed(data);
    };
    let mut d = data.clone();
    d.spec.ref_lines.push(RefLine { value: avg, label: "Average".to_string(), status: Status::Neutral, panel: 0 });
    Cow::Owned(d)
}

/// The trend line over the marks of the first series of the first panel, dashed, with "Trend" at its end.
pub fn trend_overlay(mut out: ChartLayout, data: &ChartData, opts: &super::layout::LayoutOpts, m: &dyn Measure) -> ChartLayout {
    if !data.spec.trend || !trend_form(&data.spec) || out.message.is_some() {
        return out;
    }
    let Some(panel) = out.panels.first().cloned() else { return out };
    if panel.horizontal || panel.hi <= panel.lo {
        return out;
    }
    let first: Vec<Option<f64>> = category_totals(data).iter().enumerate().map(|(c, v)| v.and(data.values.first().and_then(|s| s.get(c).copied().flatten()))).collect();
    let Some(trend) = trend_values(&first) else { return out };
    let mut pts: Vec<Pos2> = Vec::new();
    for (c, tv) in trend.iter().enumerate() {
        if first.get(c).copied().flatten().is_none() {
            continue;
        }
        let Some(mk) = out.marks.iter().find(|mk| mk.panel == 0 && mk.series == 0 && mk.category == c) else { continue };
        // in the units the axis shows (a money axis in Crore divides by its divisor, as the bars do)
        let v = super::layout::scaled(*tv, super::layout::value_kind(&data.spec, 0), opts);
        let y = panel.coord(v).clamp(panel.plot.top(), panel.plot.bottom());
        pts.push(pos2(mk.rect.center().x, y));
    }
    if pts.len() < 2 {
        return out;
    }
    let ink = t::ink(out.dark);
    let col = Color32::from_rgb((ink.ink >> 16) as u8, (ink.ink >> 8) as u8, ink.ink as u8);
    // the prototype's look (teal, 1.8 wide, dashed 6 3) on a chart with a Style Preset, scaled with the chart as its other lines are
    let proto = super::visual_draw::applies(data);
    let k = if proto { (panel.plot.height() / (t::proto::VIEW_H - t::proto::PAD_T - t::proto::PAD_B)).max(0.5) } else { 1.0 };
    let col = if proto { Color32::from_rgb((t::proto::TREND >> 16) as u8, (t::proto::TREND >> 8) as u8, t::proto::TREND as u8) } else { col };
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let len = a.distance(b);
    let (w, dash, gap) = if proto { (t::proto::TREND_W * k, t::proto::TREND_DASH * k, t::proto::TREND_GAP * k) } else { (1.5, 6.0, 4.0) };
    let mut s = 0.0_f32;
    while s < len {
        let e = (s + dash).min(len);
        out.prims.push(Prim::Line { a: a.lerp(b, s / len), b: a.lerp(b, e / len), w, col });
        s = e + gap;
    }
    let pt = t::LABEL_PT;
    let size = m.size("Trend", pt, true);
    // right of the line's end, clear of the last bar's own label; below the end when the plot has no room there
    let at = if b.x + 6.0 + size.x <= panel.plot.right() { pos2(b.x + 6.0, (b.y - size.y / 2.0).max(panel.plot.top())) } else { pos2((b.x - size.x).max(panel.plot.left()), (b.y + 4.0).min(panel.plot.bottom() - size.y)) };
    out.texts.push(LText { text: "Trend".to_string(), rect: egui::Rect::from_min_size(at, size), pt, face: Face::Semibold, colour: col, role: Role::Reference, angle: 0.0 });
    out
}

/// The category the callout points at: the largest value of the first series ("Other" left out).
pub fn callout_category(data: &ChartData) -> Option<String> {
    let first = data.values.first()?;
    let mut best: Option<(usize, f64)> = None;
    for (c, v) in first.iter().enumerate() {
        if data.categories.get(c).is_some_and(|n| n == OTHER_LABEL) {
            continue;
        }
        if let Some(v) = v {
            if best.is_none_or(|(_, b)| *v > b) {
                best = Some((c, *v));
            }
        }
    }
    best.and_then(|(c, _)| data.categories.get(c).cloned())
}

/// The callout as the chart's one note (empty text takes it away).
pub fn set_callout(spec: &mut ChartSpec, category: Option<String>, text: &str) {
    // v6 Q3: the callout is the first note; the Format tab's other notes stay
    match category.filter(|_| !text.trim().is_empty()) {
        Some(category) => {
            let note = ChartNote { category, text: text.trim().to_string() };
            match spec.annotations.first_mut() {
                Some(first) => *first = note,
                None => spec.annotations.push(note),
            }
        }
        None => {
            if !spec.annotations.is_empty() {
                spec.annotations.remove(0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> ChartSpec {
        ChartSpec { category: "Region".into(), value: Some("Balance".into()), ..Default::default() }
    }

    #[test]
    fn a_chart_says_which_field_it_waits_for() {
        let col = |c: &str| MeasureSpec { column: Some(c.into()), ..Default::default() };
        let mut s = ChartSpec::default();
        assert_eq!(missing(&s), Some(Missing::All));
        set_measures(&mut s, vec![col("Balance")]);
        assert_eq!(missing(&s), Some(Missing::X));
        s.category = "Region".into();
        assert_eq!(missing(&s), None);
        clear_left(&mut s);
        assert_eq!(missing(&s), Some(Missing::LeftY));
        // a histogram needs one column, in either box
        s.kind = ChartKind::Histogram;
        assert_eq!(missing(&s), None);
        s.category.clear();
        assert_eq!(missing(&s), Some(Missing::All));
        // a count needs no column
        let s = ChartSpec { category: "Region".into(), agg: ChartAgg::Count, ..Default::default() };
        assert_eq!(missing(&s), None);
    }

    #[test]
    fn combo_is_one_chart_on_two_axes_and_clears_back_to_columns() {
        let mut s = spec();
        assert!(set_type(&mut s, VisualType::Combo, None).is_err());
        let rate = measure_for("Rate", true, Some("Balance".into())).unwrap();
        set_type(&mut s, VisualType::Combo, Some(rate)).unwrap();
        assert!(is_combo(&s));
        assert_eq!(type_of(&s), Some(VisualType::Combo));
        assert_eq!(s.measures[1].agg, ChartAgg::WeightedAvg);
        assert_eq!(s.measures[1].weight.as_deref(), Some("Balance"));
        clear_right(&mut s);
        assert_eq!(type_of(&s), Some(VisualType::Column));
        assert!(s.measures.is_empty() && s.panels.is_empty());
        assert_eq!(s.value.as_deref(), Some("Balance"));
    }

    #[test]
    fn rate_without_balance_is_refused() {
        assert!(measure_for("Rate", true, None).is_err());
        assert_eq!(measure_for("Balance", false, None).unwrap().agg, ChartAgg::Sum);
    }

    #[test]
    fn x_hierarchy_adds_and_removes_levels() {
        let mut s = spec();
        assert!(add_x(&mut s, DrillLevel::column("Branch")));
        assert!(!add_x(&mut s, DrillLevel::column("Branch")));
        assert_eq!(x_levels(&s).iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Region", "Branch"]);
        assert!(s.drill_down("Dhaka"));
        assert_eq!(level_text(&s), "Branch (Dhaka)");
        assert!(drill_up(&mut s));
        assert_eq!(s.category, "Region");
        remove_x(&mut s, 0).unwrap();
        assert_eq!(s.category, "Branch");
        assert!(!s.has_drill());
        // the last level can go too (U2): the visual then waits for a field
        remove_x(&mut s, 0).unwrap();
        assert!(s.category.is_empty() && x_levels(&s).is_empty() && !s.has_drill());
        assert!(remove_x(&mut s, 0).is_err(), "there is nothing left to take off");
    }

    #[test]
    fn trend_and_average() {
        let t = trend_values(&[Some(1.0), None, Some(3.0), Some(4.0)]).unwrap();
        // (0, 1), (2, 3), (3, 4) lie on y = x + 1: the gap at 1 is filled from the line
        assert!(t.iter().enumerate().all(|(i, v)| (v - (i as f64 + 1.0)).abs() < 1e-9), "{t:?}");
        assert!(trend_values(&[Some(2.0)]).is_none());
        let d = ChartData { categories: vec!["A".into(), "B".into(), OTHER_LABEL.into()], values: vec![vec![Some(10.0), Some(30.0), Some(1000.0)]], ..Default::default() };
        assert_eq!(average_of(&d), Some(20.0));
        assert_eq!(callout_category(&d).as_deref(), Some("B"));
    }

    #[test]
    fn sort_and_top() {
        let mut s = spec();
        toggle_sort(&mut s);
        assert!(s.by_value && !sorted_ascending(&s));
        toggle_sort(&mut s);
        assert!(sorted_ascending(&s));
        set_top(&mut s, 3);
        assert_eq!(top_choice(&s), 3);
        set_top(&mut s, 0);
        assert_eq!(s.top_n, DEFAULT_TOP_N);
    }
}
