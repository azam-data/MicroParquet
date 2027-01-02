//! v6: "Promote to Chart" on the Pivots page (the prototype's `promotePivotToChart`): a visual named "<pivot> Chart" that draws the
//! pivot's numbers from the table the pivot was made from: its first Rows field on the X axis (else its first Columns field), its
//! first Columns field as the series, its values as the chart's values (two at most: the second makes it a Combo), each with the
//! pivot's own aggregation (a rate stays a weighted average). What a chart can't show the same way is refused with the reason,
//! never drawn with other numbers.

use crate::ui::prelude::*;
use micro_parquet::charts::spec::{ChartAgg, ChartSpec, MeasureSpec};
use micro_parquet::charts::visual as vis;
use micro_parquet::shell6::Panel6;

/// The chart's aggregation for a pivot value, or why the chart can't show it.
pub fn chart_measure(v: &PivotValue, is_rate: bool) -> Result<MeasureSpec, String> {
    let agg = match v.agg {
        _ if v.time.is_some() => ChartAgg::Sum,
        PivotAgg::Sum => ChartAgg::Sum,
        PivotAgg::Count => ChartAgg::Count,
        PivotAgg::Average => ChartAgg::Average,
        PivotAgg::WeightedAvg => ChartAgg::WeightedAvg,
        PivotAgg::Min => ChartAgg::Min,
        PivotAgg::Max => ChartAgg::Max,
        other => return Err(format!("Promote to Chart: a chart can't show '{}' ({}). Change the value's Calculation first.", v.field, other.label())),
    };
    if agg == ChartAgg::WeightedAvg && v.weight_col.is_none() {
        return Err(format!("Promote to Chart: '{}' is a weighted average with no weight column. Pick one in its Value Settings first.", v.field));
    }
    Ok(MeasureSpec { column: Some(v.field.clone()), agg, weight: v.weight_col.clone(), pct: is_rate, time: v.time, ..Default::default() })
}

/// The chart of a pivot, or why it can't be made. `columns` are the data table's columns.
pub fn chart_of_pivot(spec: &PivotSpec, columns: &[String], is_rate: &dyn Fn(&str) -> bool) -> Result<ChartSpec, String> {
    if spec.filters.iter().any(|f| !f.values.is_empty()) {
        return Err("Promote to Chart: a chart can't keep the pivot's filters yet. Set the filters to All, or chart the pivot from Visuals.".to_string());
    }
    let category = spec.rows.first().or(spec.columns.first()).cloned().ok_or_else(|| "Promote to Chart: the pivot has no Rows or Columns field.".to_string())?;
    let series = if spec.rows.is_empty() { None } else { spec.columns.first().cloned() };
    for f in std::iter::once(&category).chain(series.iter()) {
        if !columns.iter().any(|c| c == f) {
            return Err(format!("Promote to Chart: '{f}' is a date part or a linked table's field, which a chart can't use yet. Use a column of the table."));
        }
    }
    let first = spec.values.first().ok_or_else(|| "Promote to Chart: the pivot has no value.".to_string())?;
    let mut chart = ChartSpec { category, by_value: false, ..Default::default() };
    chart.labels.mode = micro_parquet::charts::spec::LabelMode::All;
    vis::set_value(&mut chart, 0, chart_measure(first, is_rate(&first.field))?)?;
    if series.is_some() {
        chart.series = series;
    } else if let Some(second) = spec.values.get(1) {
        vis::set_value(&mut chart, 1, chart_measure(second, is_rate(&second.field))?)?;
    }
    Ok(chart)
}

impl MicroParquetApp {
    /// "Promote to Chart": makes the visual and shows it on the Visuals page.
    pub(crate) fn promote_active_pivot(&mut self) {
        if self.shell6.mode.is_read_only() {
            self.status_message = super::pivots::words::READ_ONLY.to_string();
            return;
        }
        let Some((_, spec)) = self.active_pivot() else { return };
        let Some((pivot_id, title)) = self.tabs.get(self.active_tab).map(|t| (t.id, t.title.clone())) else { return };
        let Some(src) = self.pivot_origin_tab(pivot_id).and_then(|id| self.tab_position(id)) else {
            self.status_message = "Promote to Chart: the table this pivot was made from is not open, or it has changed since. Press Refresh, then try again.".to_string();
            return;
        };
        let src_id = self.tabs[src].id;
        let columns: Vec<String> = self.visual_fields_of(src_id).into_iter().map(|(n, _)| n).collect();
        let roles = micro_parquet::treat_as::Roles::of_source(&self.tabs[src].source);
        let chart = match chart_of_pivot(&spec, &columns, &|n| roles.is_rate(n)) {
            Ok(c) => c,
            Err(e) => {
                self.status_message = e;
                return;
            }
        };
        // with a model calendar a time value reads the pivot's own dates; on a plain file a closing balance is what a chart shows by itself
        let data_tab = self.pivot_data_tab(src_id);
        let plain = data_tab.starts_with(crate::ui::visuals_shelf::PLAIN_KEY);
        let mut chart = ChartSpec { data_tab: if plain { String::new() } else { data_tab }, ..chart };
        if plain {
            for (slot, m) in chart.measure_list().into_iter().enumerate().filter(|(_, m)| m.time == Some(micro_parquet::models::TimeValue::of(micro_parquet::models::TimeAgg::ClosingBalance))) {
                if let Err(e) = vis::set_value(&mut chart, slot, MeasureSpec { time: None, ..m }) {
                    self.status_message = e;
                    return;
                }
            }
        }
        let name = format!("{title} Chart");
        match self.visual_create(src, name.clone(), chart) {
            Ok(_) => {
                self.apply(crate::ui::change::Change::no_undo(Panel6::Visuals, format!("Promote pivot '{title}' to chart '{name}'")));
                let more = if spec.values.len() > 2 || (spec.values.len() > 1 && !spec.columns.is_empty() && !spec.rows.is_empty()) { " The chart shows the pivot's first values only." } else { "" };
                self.status_message = format!("Made '{name}' from the pivot.{more}");
                self.activate_panel6(Panel6::Visuals);
            }
            Err(e) => self.status_message = e,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(rows: &[&str], cols: &[&str], values: Vec<PivotValue>) -> PivotSpec {
        PivotSpec { rows: rows.iter().map(|s| s.to_string()).collect(), columns: cols.iter().map(|s| s.to_string()).collect(), values, ..Default::default() }
    }

    fn v(field: &str, agg: PivotAgg, w: Option<&str>) -> PivotValue {
        PivotValue { field: field.into(), agg, weight_col: w.map(str::to_string), time: None, ..Default::default() }
    }

    #[test]
    fn a_pivot_becomes_a_chart_with_its_own_aggregations_and_a_rate_stays_weighted() {
        let cols: Vec<String> = ["Region", "Segment", "Balance", "Rate_Pct"].iter().map(|s| s.to_string()).collect();
        let s = spec(&["Region"], &[], vec![v("Balance", PivotAgg::Sum, None), v("Rate_Pct", PivotAgg::WeightedAvg, Some("Balance"))]);
        let c = chart_of_pivot(&s, &cols, &|n| n.contains("Rate")).expect("a chart");
        let ms = c.measure_list();
        assert_eq!((c.category.as_str(), ms.len()), ("Region", 2));
        assert_eq!((ms[1].agg, ms[1].weight.as_deref(), ms[1].pct), (ChartAgg::WeightedAvg, Some("Balance"), true));
        // a Columns field is the series
        let c = chart_of_pivot(&spec(&["Region"], &["Segment"], vec![v("Balance", PivotAgg::Sum, None)]), &cols, &|_| false).expect("a chart");
        assert_eq!(c.series.as_deref(), Some("Segment"));
    }

    #[test]
    fn what_a_chart_cannot_show_is_refused_with_the_reason() {
        let cols: Vec<String> = vec!["Region".into(), "Balance".into()];
        let mut s = spec(&["Region"], &[], vec![v("Balance", PivotAgg::CountDistinct, None)]);
        assert!(chart_of_pivot(&s, &cols, &|_| false).is_err());
        s.values = vec![v("Balance", PivotAgg::Sum, None)];
        s.filters = vec![PivotFilter { field: "Region".into(), values: vec![Some("Dhaka".into())] }];
        assert!(chart_of_pivot(&s, &cols, &|_| false).unwrap_err().contains("filters"));
        s.filters.clear();
        s.rows = vec!["Open Date \u{b7} Month".into()];
        assert!(chart_of_pivot(&s, &cols, &|_| false).unwrap_err().contains("date part"));
    }
}
