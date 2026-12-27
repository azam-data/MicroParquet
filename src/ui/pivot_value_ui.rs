//! The settings of one pivot value, shared by the pivot dialog (a saved pivot's re-run) and the Pivots page's Value Settings box (v6):
//! the aggregations a field can have, the time options of a time aggregation, and how a changed choice is written back.

use crate::ui::prelude::*;
use micro_parquet::models::{Smooth, TimeAgg, TimePartial, TimeShift, TimeShow, TimeValue, TimeWindow};

/// The aggregation list of a value: the plain ones the field can have (a count for text), then, on a date-linked data tab, the
/// aggregations over time. A formula or a named measure is not changed here: the list says where it is edited. Returns where each
/// choice was drawn, by its words (for the screen tests).
pub(crate) fn agg_choices(ui: &mut egui::Ui, numeric: bool, time_choices: bool, agg: &mut PivotAgg, time: &mut Option<TimeValue>, muted: egui::Color32) -> Vec<(String, egui::Rect)> {
    let mut drawn = Vec::new();
    let is_formula = time.is_none() && *agg == PivotAgg::Formula;
    let is_measure = is_formula || time.is_some_and(|t| t.agg == TimeAgg::Measure);
    if is_formula {
        ui.label(egui::RichText::new("A formula measure: edit it in Measures").color(muted));
        return drawn;
    }
    if is_measure {
        ui.label(egui::RichText::new("A named measure: edit it with Ctrl+K \u{25b8} Model measures").color(muted));
        return drawn;
    }
    for a in PivotAgg::all() {
        if numeric || matches!(a, PivotAgg::Count | PivotAgg::CountDistinct) {
            let r = ui.selectable_label(time.is_none() && *agg == *a, a.label());
            drawn.push((a.label().to_string(), r.rect));
            if r.clicked() {
                *agg = *a;
                *time = None;
            }
        }
    }
    // on a date-linked data tab: the aggregations over time (Phase 9 M3)
    if time_choices {
        ui.separator();
        for t in TimeAgg::all() {
            if numeric || !t.needs_number() {
                let r = ui.selectable_label(time.map(|x| x.agg) == Some(*t), t.label());
                drawn.push((t.label().to_string(), r.rect));
                if r.clicked() {
                    *time = Some(TimeValue { agg: *t, ..time.unwrap_or_default() });
                }
            }
        }
    }
    drawn
}

/// What the aggregation box shows.
pub(crate) fn agg_shown(agg: PivotAgg, time: Option<TimeValue>) -> &'static str {
    let is_measure = (time.is_none() && agg == PivotAgg::Formula) || time.is_some_and(|t| t.agg == TimeAgg::Measure);
    match time {
        Some(_) if is_measure => "Measure",
        Some(t) => t.agg.label(),
        None => agg.label(),
    }
}

/// The window, average, shift, show and partial-period choices of a time aggregation. `choices` gets each choice's rectangle
/// ("window:MTD"), for the screen tests.
pub(crate) fn time_options(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, t: &mut TimeValue, muted: egui::Color32, choices: &mut Vec<(String, egui::Rect)>) {
    let pick = |ui: &mut egui::Ui, group: &str, label: &str, on: bool, enabled: bool, choices: &mut Vec<(String, egui::Rect)>| -> bool {
        let r = ui.add_enabled(enabled, egui::Button::selectable(on, label));
        choices.push((format!("{group}:{label}"), r.rect));
        r.clicked()
    };
    egui::Grid::new(("pivot_time_grid", salt)).num_columns(2).spacing(egui::vec2(theme::SPACE_M, theme::SPACE_XS)).show(ui, |ui| {
        for (heading, rolling) in [("Window", false), ("Rolling", true)] {
            ui.label(egui::RichText::new(heading).color(muted));
            ui.horizontal(|ui| {
                for w in TimeWindow::all().iter().filter(|w| w.rolling_months().is_some() == rolling) {
                    if pick(ui, "window", w.label(), t.window == *w, true, choices) {
                        t.window = *w;
                        if *w != TimeWindow::Period {
                            t.smooth = Smooth::None;
                        }
                    }
                }
            });
            ui.end_row();
        }
        ui.label(egui::RichText::new("Average").color(muted));
        ui.horizontal(|ui| {
            for x in Smooth::all() {
                let label = if *x == Smooth::None { "None" } else { x.label().trim_start_matches("Moving average of ") };
                if pick(ui, "average", label, t.smooth == *x, *x == Smooth::None || (t.window == TimeWindow::Period && t.shift == TimeShift::None), choices) {
                    t.smooth = *x;
                }
            }
        });
        ui.end_row();
        ui.label(egui::RichText::new("Shift").color(muted));
        ui.horizontal(|ui| {
            for x in TimeShift::all() {
                if pick(ui, "shift", x.label(), t.shift == *x, true, choices) {
                    t.shift = *x;
                    if *x == TimeShift::None {
                        t.show = TimeShow::Value;
                    } else {
                        t.smooth = Smooth::None;
                    }
                }
            }
        });
        ui.end_row();
        ui.label(egui::RichText::new("Show").color(muted));
        ui.horizontal(|ui| {
            for x in TimeShow::all() {
                if pick(ui, "show", x.label(), t.show == *x, *x == TimeShow::Value || t.shift != TimeShift::None, choices) {
                    t.show = *x;
                }
            }
        });
        ui.end_row();
        ui.label(egui::RichText::new("Partial period").color(muted));
        ui.horizontal(|ui| {
            for x in TimePartial::all() {
                if pick(ui, "partial", x.label(), t.partial == *x, t.shift != TimeShift::None, choices) {
                    t.partial = *x;
                }
            }
        });
        ui.end_row();
    });
    ui.label(egui::RichText::new("YTD is the running total that starts again each fiscal year; Rolling 3M and 12M read the calendar months ending with the row; Average 3, 6 or 12 is a moving average of the periods.").size(theme::TEXT_LABEL).color(muted));
    ui.label(egui::RichText::new(if t.shift == TimeShift::None { "A difference or % change needs a shift." } else { "Same days: the shifted window has the same day numbers; Full period: all of it." }).size(theme::TEXT_LABEL).color(muted));
}

/// Writes a changed aggregation into a value: a weighted average keeps its weight column (the first other number column when it
/// had none); any other aggregation has none.
pub(crate) fn settle_value(slot: &mut PivotValue, agg: PivotAgg, time: Option<TimeValue>, mut weight: Option<String>, numbers: &[String]) {
    slot.agg = agg;
    slot.time = time;
    let wavg = time.map(|t| t.agg == TimeAgg::WAvgAtClosing).unwrap_or(agg == PivotAgg::WeightedAvg);
    if wavg && weight.is_none() {
        weight = numbers.iter().find(|n| **n != slot.field).cloned();
    }
    slot.weight_col = if wavg { weight } else { None };
}

/// True when the value is a weighted average (plain or at closing), so it needs a weight column.
pub(crate) fn is_wavg(agg: PivotAgg, time: Option<TimeValue>) -> bool {
    time.map(|t| t.agg == TimeAgg::WAvgAtClosing).unwrap_or(agg == PivotAgg::WeightedAvg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weighted_average_gets_a_weight_and_other_aggregations_lose_it() {
        let numbers = vec!["Rate_Pct".to_string(), "Balance".to_string()];
        let mut v = PivotValue { field: "Rate_Pct".into(), agg: PivotAgg::Sum, weight_col: None, time: None, ..Default::default() };
        settle_value(&mut v, PivotAgg::WeightedAvg, None, None, &numbers);
        assert_eq!(v.weight_col.as_deref(), Some("Balance"), "never the field itself");
        settle_value(&mut v, PivotAgg::Average, None, Some("Balance".into()), &numbers);
        assert_eq!(v.weight_col, None);
        assert_eq!(agg_shown(PivotAgg::Max, None), "Max");
    }
}
