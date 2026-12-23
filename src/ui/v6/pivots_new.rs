//! v6: "+ New Pivot" (the prototype's `addNewPivotTab`): a pivot tab named "Pivot N" is made from a table, blank, and
//! built in the Pivots page's inspector. The pivot dialog of the Classic layout is not
//! opened in the new shell: every way in (the button, the Data ribbon's Group By, Ctrl+K, a hint card) comes here.
//!
//! A pivot tab is the data tab's source and steps with the pivot step after them; the data tab it was made from is found again by
//! those (`pivot_origin_tab`), so its model links, date link and measures are offered while the pivot is edited.

use crate::ui::prelude::*;
use micro_parquet::shell6::Panel6;

/// What a pivot is called before it is renamed: "Pivot 1", "Pivot 2" … (the first number no tab uses).
pub fn next_pivot_title(titles: &[String]) -> String {
    (1..).map(|n| format!("Pivot {n}")).find(|t| !titles.iter().any(|x| x == t)).unwrap_or_else(|| "Pivot".to_string())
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
        // blank (U2, the owner's choice over the prototype, which starts with two fields)
        let display = micro_parquet::models::PivotDisplay { data_bars: true, hide_repeats: true, ..Default::default() };
        let spec = PivotSpec { row_totals: true, column_totals: true, layout: PivotLayout::Outline, display, data_tab: self.pivot_data_tab(tab.id), ..Default::default() };
        self.editing = None;
        let step = TransformStep::from_pivot_spec(spec);
        let formats = tab.col_formats.clone();
        let titles: Vec<String> = self.tabs.iter().map(|t| t.title.clone()).collect();
        let title = next_pivot_title(&titles);
        let mut steps = tab.steps.clone();
        steps.push(step);
        self.create_tab_from_source_with(title.clone(), tab.source.clone(), steps, formats, None);
        self.apply(crate::ui::change::Change::no_undo(Panel6::Pivots, format!("New pivot '{title}' from '{}'", tab.title)));
        self.activate_panel6(Panel6::Pivots);
        self.status_message = format!("New pivot '{title}' from '{}': drag fields into Rows, Columns and Values on the right.", tab.title);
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
}
