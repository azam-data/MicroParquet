//! v6: "+ New Pivot" (the prototype's `addNewPivotTab`): a pivot tab named "Pivot N" is made from a table, started with one field
//! in Rows and one in Values, and built further in the Pivots page's inspector. The pivot dialog of the Classic layout is not
//! opened in the new shell: every way in (the button, the Data ribbon's Group By, Ctrl+K, a hint card) comes here.
//!
//! A pivot tab is the data tab's source and steps with the pivot step after them; the data tab it was made from is found again by
//! those (`pivot_origin_tab`), so its model links, date link and measures are offered while the pivot is edited.

use crate::ui::pivot_builder::Area;
use crate::ui::prelude::*;
use micro_parquet::shell6::Panel6;
use micro_parquet::tab_jobs::FieldKind;

/// What a pivot is called before it is renamed: "Pivot 1", "Pivot 2" … (the first number no tab uses).
pub fn next_pivot_title(titles: &[String]) -> String {
    (1..).map(|n| format!("Pivot {n}")).find(|t| !titles.iter().any(|x| x == t)).unwrap_or_else(|| "Pivot".to_string())
}

/// The field a new pivot starts with in Rows and in Values. Rows: the label with the fewest different values (at least two) in the
/// rows on screen, like the prototype's Segment; else the first label; else the first field. Values: the first number that is not a
/// rate, else the first number, else a count of the Rows field. `distinct` counts a field's values on screen (`None`: unknown).
pub fn starter_fields(fields: &[(String, FieldKind)], is_rate: &dyn Fn(&str) -> bool, distinct: &dyn Fn(&str) -> Option<usize>) -> Option<(String, String)> {
    let labels: Vec<&String> = fields.iter().filter(|(_, k)| *k != FieldKind::Number).map(|(n, _)| n).collect();
    let fewest = labels.iter().filter_map(|n| distinct(n).filter(|d| *d >= 2).map(|d| (d, *n))).min_by_key(|(d, _)| *d).map(|(_, n)| n);
    let row = fewest.or(labels.first().copied()).or(fields.first().map(|(n, _)| n))?.clone();
    let numbers: Vec<&String> = fields.iter().filter(|(n, k)| *k == FieldKind::Number && *n != row).map(|(n, _)| n).collect();
    let value = numbers.iter().find(|n| !is_rate(n)).or(numbers.first()).map(|n| (*n).clone()).unwrap_or_else(|| row.clone());
    Some((row, value))
}

impl MicroParquetApp {
    /// The data tab a pivot tab was made from: a table (not a pivot, not a chart) with the same source and the steps before the
    /// pivot step. `None` when it is closed or its steps have changed since.
    pub(crate) fn pivot_origin_tab(&self, tab_id: u64) -> Option<u64> {
        let tab = self.tabs.iter().find(|t| t.id == tab_id)?;
        let i = tab.steps.iter().rposition(|s| s.is_pivot())?;
        let want = micro_parquet::steps_edit::pipeline_hash(&tab.source, &tab.steps[..i]);
        self.tabs
            .iter()
            .enumerate()
            .find(|(j, t)| t.id != tab_id && !self.tab_is_pivot(*j) && !self.chart_tabs.contains_key(&t.id) && micro_parquet::steps_edit::pipeline_hash(&t.source, &t.steps) == want)
            .map(|(_, t)| t.id)
    }

    /// The table a new pivot is made from: the active table, else the table the active pivot was made from, else the first table.
    fn new_pivot_source(&self) -> Option<usize> {
        let plain = |i: usize| self.tabs.get(i).is_some_and(|t| !self.tab_is_pivot(i) && !self.chart_tabs.contains_key(&t.id) && !matches!(t.source, TabSource::Unavailable { .. }));
        if plain(self.active_tab) {
            return Some(self.active_tab);
        }
        let origin = self.tabs.get(self.active_tab).and_then(|t| self.pivot_origin_tab(t.id)).and_then(|id| self.tab_position(id));
        origin.filter(|i| plain(*i)).or_else(|| (0..self.tabs.len()).find(|i| plain(*i)))
    }

    /// "+ New Pivot": makes the pivot tab and shows the Pivots page; it opens there once the worker has built it. False (with the
    /// reason in the status line) when there is no table or the app is in Viewer mode.
    pub(crate) fn new_pivot(&mut self) -> bool {
        if self.shell6.mode.is_read_only() {
            self.status_message = super::pivots::words::READ_ONLY.to_string();
            return false;
        }
        let Some(src) = self.new_pivot_source() else {
            self.status_message = super::pivots::words::NEED_TABLE.to_string();
            return false;
        };
        let Some(tab) = self.tabs.get(src).cloned() else { return false };
        let fields: Vec<(String, FieldKind)> = match micro_parquet::engine::compile_tab_lazy(&tab.source, &tab.steps, &self.paths.temp_dir).and_then(|mut lf| Ok(lf.collect_schema()?)) {
            Ok(schema) => schema.iter().map(|(n, dt)| (n.to_string(), FieldKind::of(dt))).collect(),
            Err(e) => {
                self.status_message = format!("Could not read the columns of '{}' for a pivot ({e:#}).", tab.title);
                return false;
            }
        };
        let roles = micro_parquet::treat_as::Roles::of_source(&tab.source);
        // slice-ok: only picks which field a new pivot starts with (no number is shown from it)
        let distinct = |n: &str| tab.cached_slice.column(n).ok().and_then(|c| c.n_unique().ok());
        let Some((row, value)) = starter_fields(&fields, &|n| roles.is_rate(n), &distinct) else {
            self.status_message = format!("'{}' has no columns to make a pivot from.", tab.title);
            return false;
        };
        // the starting fields go in by the pivot rules (a rate is weighted, a date part keeps its order), read on the data tab
        let (was_active, was_after) = (self.active_tab, self.insert_after.take());
        self.active_tab = src;
        self.editing = None;
        let b = &mut self.pivot_builder;
        b.spec = PivotSpec { row_totals: true, column_totals: true, ..Default::default() };
        b.fields = fields;
        b.preview = None;
        b.popup = None;
        self.add_pivot_field(&row, Area::Rows);
        self.add_pivot_field(&value, Area::Values);
        let mut spec = std::mem::take(&mut self.pivot_builder.spec);
        let refusal = match self.pivot_builder.preview.take() {
            Some(Err(e)) => Some(e),
            _ => None,
        };
        self.pivot_builder.popup = None;
        spec.data_tab = self.pivot_data_tab(tab.id);
        self.active_tab = was_active;
        self.insert_after = was_after;
        if let Some(e) = refusal {
            self.status_message = e;
            return false;
        }
        let step = TransformStep::from_pivot_spec(spec);
        let mut formats = tab.col_formats.clone();
        for (c, f) in self.pivot_formats_for(&step) {
            formats.insert(c, f);
        }
        let titles: Vec<String> = self.tabs.iter().map(|t| t.title.clone()).collect();
        let title = next_pivot_title(&titles);
        let mut steps = tab.steps.clone();
        steps.push(step);
        self.create_tab_from_source_with(title.clone(), tab.source.clone(), steps, formats, None);
        self.apply(crate::ui::change::Change::no_undo(Panel6::Pivots, format!("New pivot '{title}' from '{}'", tab.title)));
        self.activate_panel6(Panel6::Pivots);
        self.status_message = format!("New pivot '{title}' from '{}': add fields with R C F V on the right.", tab.title);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_pivot_takes_the_first_free_number() {
        let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(next_pivot_title(&t(&["Deposits", "Pivot 1"])), "Pivot 2");
        assert_eq!(next_pivot_title(&t(&["Pivot 2"])), "Pivot 1");
    }

    #[test]
    fn a_new_pivot_starts_with_a_label_and_a_number_that_is_not_a_rate() {
        let f = |v: &[(&str, FieldKind)]| v.iter().map(|(n, k)| (n.to_string(), *k)).collect::<Vec<_>>();
        let fields = f(&[("Account_ID", FieldKind::Text), ("Rate_Pct", FieldKind::Number), ("Region", FieldKind::Text), ("Segment", FieldKind::Text), ("Balance", FieldKind::Number)]);
        let counts = |n: &str| match n {
            "Account_ID" => Some(36),
            "Region" => Some(3),
            "Segment" => Some(2),
            _ => None,
        };
        assert_eq!(starter_fields(&fields, &|n| n.contains("Rate"), &counts), Some(("Segment".into(), "Balance".into())), "the fewest values, never an id");
        assert_eq!(starter_fields(&fields, &|n| n.contains("Rate"), &|_| None), Some(("Account_ID".into(), "Balance".into())), "unknown counts: the first label");
        // only text: a count of the label
        assert_eq!(starter_fields(&f(&[("Region", FieldKind::Text)]), &|_| false, &|_| None), Some(("Region".into(), "Region".into())));
        assert_eq!(starter_fields(&[], &|_| false, &|_| None), None);
    }
}
