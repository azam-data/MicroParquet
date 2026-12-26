//! The pivot on screen (its last step), the values its filters offer and the values chosen (the Pivots page's filter boxes).

use crate::ui::prelude::*;
use micro_parquet::pivot_table::BLANK_LABEL;
use std::collections::HashSet;

/// The most characters of a value shown in a picker button.
const BAR_VALUE_MAX_CHARS: usize = 28;

/// The text of a filter's picker: "Segment: All", "Segment: CMSME", "Segment: CMSME (+2)".
pub fn filter_label(f: &PivotFilter) -> String {
    let cut = |s: String| -> String {
        if s.chars().count() > BAR_VALUE_MAX_CHARS {
            let mut t: String = s.chars().take(BAR_VALUE_MAX_CHARS - 1).collect();
            t.push('\u{2026}');
            t
        } else {
            s
        }
    };
    match f.values.split_first() {
        None => format!("{}: All", f.field),
        Some((first, rest)) => {
            let first = cut(first.clone().unwrap_or_else(|| BLANK_LABEL.to_string()));
            if rest.is_empty() {
                format!("{}: {}", f.field, first)
            } else {
                format!("{}: {} (+{})", f.field, first, rest.len())
            }
        }
    }
}

/// The open checklist of one filter.
#[derive(Clone, Debug)]
pub struct BarPopup {
    pub tab_id: u64,
    pub step_index: usize,
    pub field: String,
    pub search: String,
    /// `None` while loading.
    pub values: Option<Result<(Vec<Option<String>>, bool), String>>,
    pub checked: HashSet<Option<String>>,
}

#[derive(Default)]
pub struct PivotBarState {
    pub popup: Option<BarPopup>,
}

impl MicroParquetApp {
    /// The pivot step of the active tab (its last step, when it is a pivot and is on) and its index.
    pub(crate) fn active_pivot(&self) -> Option<(usize, PivotSpec)> {
        let tab = self.tabs.get(self.active_tab)?;
        let i = tab.steps.len().checked_sub(1)?;
        let spec = tab.steps.get(i)?.as_pivot_spec()?;
        if tab.steps[i].is_skipped() {
            return None;
        }
        Some((i, spec))
    }

    /// A finished job that lists the values of a field, for the bar's checklist. True when it was theirs.
    pub(crate) fn apply_pivot_bar_values(&mut self, r: &micro_parquet::tab_jobs::PivotValuesResult) -> bool {
        let current: Vec<Option<String>> = self.active_pivot().and_then(|(_, s)| s.filters.iter().find(|f| f.field == r.field).map(|f| f.values.clone())).unwrap_or_default();
        let Some(p) = self.pivot_bar.popup.as_mut() else {
            return false;
        };
        if p.tab_id != r.tab_id || p.field != r.field || self.pivot_builder.open {
            return false;
        }
        if let Ok((values, _)) = &r.values {
            // no restriction: every value ticked
            p.checked = if current.is_empty() { values.iter().cloned().collect() } else { current.into_iter().collect() };
        }
        p.values = Some(r.values.clone());
        true
    }

    pub(crate) fn open_bar_popup(&mut self, field: &str) {
        let Some((i, _)) = self.active_pivot() else {
            return;
        };
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return;
        };
        let mut steps = tab.steps[..i].to_vec();
        // a date field of the pivot (W2): its part as a column first
        if let Some(d) = tab.steps.get(i).and_then(|s| s.as_pivot_spec()).and_then(|s| s.date_fields.into_iter().find(|d| d.name == field)) {
            steps.push(TransformStep::date_field_step(&d));
        }
        let lookup = tab.steps.get(i).and_then(|s| s.as_pivot_spec()).and_then(|s| s.model_fields.into_iter().find(|m| m.name == field));
        let req = micro_parquet::tab_jobs::PivotValuesRequest {
            tab_id: tab.id,
            source: tab.source.clone(),
            steps,
            field: field.to_string(),
            temp_dir: self.paths.temp_dir.clone(),
            lookup,
        };
        self.pivot_bar.popup = Some(BarPopup { tab_id: tab.id, step_index: i, field: field.to_string(), search: String::new(), values: None, checked: HashSet::new() });
        let key = JobKey::tab(JobKind::PivotValues, tab.id);
        self.jobs.submit(key, "Values of a field", false, move |ctx| micro_parquet::tab_jobs::compute_pivot_values(req, ctx).map(|r| JobOutput::PivotValues(Box::new(r))));
    }

    /// Sets the chosen values of one filter of the pivot step, in place: the step is replaced, the
    /// tab refreshes, an undo takes it back. An empty list is "All".
    pub(crate) fn set_pivot_filter_values(&mut self, field: &str, values: Vec<Option<String>>) {
        let Some((i, mut spec)) = self.active_pivot() else {
            return;
        };
        let Some(f) = spec.filters.iter_mut().find(|f| f.field == field) else {
            return;
        };
        if f.values == values {
            return;
        }
        let label = filter_label(&PivotFilter { field: field.to_string(), values: values.clone() });
        f.values = values;
        let step = TransformStep::from_pivot_spec(spec);
        self.replace_step_in_active_tab(i, step, &format!("Pivot filter {}.", label));
        self.selected_step = Some(i);
    }
}
