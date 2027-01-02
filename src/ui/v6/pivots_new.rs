//! v6: "+ New Pivot" (the prototype's `addNewPivotTab`): a pivot tab named "Pivot N" is made from a table, blank, and
//! built in the Pivots page's inspector: every way in (the button, the Data ribbon's Group By, Ctrl+K, a hint card) comes here.
//! The old pivot dialog opens only to re-run a saved pivot with changes.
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
    /// pivot step. `None` when it is closed or its steps have changed since
    /// (`pivot_table_of` still knows the table then).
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

    /// The table a new pivot or visual is made from: the active table (for a lookup, the data table linked to it, which offers the
    /// lookup's fields too), else the table the active pivot or visual was made from, else the model's first data table, else the
    /// first table.
    pub(crate) fn table_to_start_from(&self) -> Option<usize> {
        let plain = |i: usize| self.tabs.get(i).is_some_and(|t| !self.tab_is_pivot(i) && !self.chart_tabs.contains_key(&t.id) && !matches!(t.source, TabSource::Unavailable { .. }));
        let at = |key: &str| self.model_tab_id(key).and_then(|id| self.tab_position(id)).filter(|i| plain(*i));
        let links = &self.project.model.links;
        let active = self.tabs.get(self.active_tab)?;
        if plain(self.active_tab) {
            let key = self.project.keys.get(&active.id);
            let data = key.filter(|k| !self.project.model.is_data_tab(k)).and_then(|k| links.iter().find(|l| &l.lookup_tab == k)).and_then(|l| at(&l.data_tab));
            return Some(data.unwrap_or(self.active_tab));
        }
        let of_visual = self.chart_tabs.get(&active.id).and_then(|i| i.source_tab);
        let origin = of_visual.or_else(|| self.pivot_origin_tab(active.id)).and_then(|id| self.tab_position(id));
        origin.filter(|i| plain(*i)).or_else(|| links.iter().find_map(|l| at(&l.data_tab))).or_else(|| (0..self.tabs.len()).find(|i| plain(*i)))
    }

    /// The table Auto-Explore reads: the open one, or the table the open pivot or visual was made from.
    pub(crate) fn table_to_explore(&self) -> Option<usize> {
        let open = self.tabs.get(self.active_tab).filter(|t| !self.tab_is_pivot(self.active_tab) && !self.chart_tabs.contains_key(&t.id) && !matches!(t.source, TabSource::Unavailable { .. }));
        open.map(|_| self.active_tab).or_else(|| self.table_to_start_from())
    }

    /// "+ New Pivot": makes the pivot tab and shows the Pivots page; it opens there once the worker has built it. False (with the
    /// reason in the status line) when there is no table or the app is in Viewer mode.
    pub(crate) fn new_pivot(&mut self) -> bool {
        if self.shell6.mode.is_read_only() {
            self.status_message = super::pivots::words::READ_ONLY.to_string();
            return false;
        }
        let Some(src) = self.table_to_start_from() else {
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
        let id = self.create_tab_from_source_with(title.clone(), tab.source.clone(), steps, formats, None);
        self.shell6.refresh.made_from.insert(id, tab.id);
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
