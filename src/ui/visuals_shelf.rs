//! R4: the Visuals shelves give the right numbers. The shelves make one pivot (`Shell6Ui::shelf_spec`): each Values field with the
//! aggregation it picked, each Filters field with the values it keeps. "Build Pivot from Shelves" opens that pivot, and the chart
//! under the shelves is drawn from the same pivot on the worker (`charts::calc::chart_from_pivot`), over every row of the tab.

use crate::ui::prelude::*;
use std::hash::{Hash, Hasher};


impl MicroParquetApp {

}

// ------------------------------------------------------------------------------------------------ closing balance on a plain table

/// The start of the key of a plain table (outside a project) in the model the workers read: "plain:<tab id>".
pub(crate) use micro_parquet::steps_lang::pages::PLAIN_KEY;

/// The date columns of a table, in its order.
pub(crate) fn date_columns(tab: &TabState) -> Vec<String> {
    tab.cached_slice.get_columns().iter().filter(|c| matches!(c.dtype(), polars::prelude::DataType::Date | polars::prelude::DataType::Datetime(_, _))).map(|c| c.name().to_string()).collect()
}

pub(crate) use micro_parquet::measures::snapshot_column;

impl MicroParquetApp {
    /// The plain table's snapshot date column, when the app is outside a project and Pivotry's plain balances are on.
    pub(crate) fn plain_date_column(&self, tab_id: u64) -> Option<String> {
        // a project with a model calendar keeps the Phase 9 rule (its own date links); without one (a plain file, or the unsaved
        // project Auto-Explore makes) the table links itself to its snapshot date column
        if self.project.model.calendar.is_some() || !self.plain_time_scope {
            return None;
        }
        let tab = self.tabs.iter().find(|t| t.id == tab_id)?;
        if self.chart_tabs.contains_key(&tab_id) || matches!(tab.source, TabSource::Unavailable { .. } | TabSource::Calendar { .. }) {
            return None;
        }
        snapshot_column(&date_columns(tab), self.shell6.shelf_date_cols.get(&tab_id))
    }

    /// The key of a plain table in the workers' model once its snapshot dates have been read; `None` otherwise.
    pub(crate) fn plain_data_tab(&self, tab_id: u64) -> Option<String> {
        let column = self.plain_date_column(tab_id)?;
        let key = format!("{PLAIN_KEY}{tab_id}");
        let rt = self.project.model_ui.date_info.get(&key)?;
        (rt.column == column && matches!(rt.info, Some(Ok(_)))).then_some(key)
    }

    /// Outside a project: reads the snapshot dates of each plain table that has a snapshot date column, and makes the model the
    /// workers read from them: each table linked to its date column, the as-of date its last date, and the tags the column names
    /// suggest (Balance, Outstanding: a balance). Called every frame; it rebuilds only when something changed.
    pub(crate) fn plain_scope_parts(&mut self) -> Option<(micro_parquet::model::CalendarScope, Vec<micro_parquet::measures::ColumnKind>)> {
        use micro_parquet::model::{CalendarScope, DateLink};
        let mut links: Vec<(String, String, String)> = Vec::new();
        for i in 0..self.tabs.len() {
            let id = self.tabs[i].id;
            let Some(column) = self.plain_date_column(id) else { continue };
            let tab = &self.tabs[i];
            let key = format!("{PLAIN_KEY}{id}");
            let exec = tab.exec_steps.min(tab.steps.len());
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (micro_parquet::steps_edit::pipeline_hash(&tab.source, &tab.steps[..exec]), column.clone()).hash(&mut h);
            let fp = h.finish();
            let rt = self.project.model_ui.date_info.entry(key.clone()).or_insert(crate::ui::model_calendar::DateInfoRuntime { column: column.clone(), fingerprint: None, in_flight: false, info: None });
            if rt.fingerprint != Some(fp) && !rt.in_flight {
                rt.in_flight = true;
                rt.column = column.clone();
                rt.info = None;
                let req = micro_parquet::tab_jobs::DateInfoRequest { tab_key: key.clone(), column: column.clone(), source: tab.source.clone(), steps: tab.steps[..exec].to_vec(), fingerprint: fp, temp_dir: self.paths.temp_dir.clone() };
                self.jobs.submit(JobKey::unique(JobKind::DateInfo), "Reading the snapshot dates", false, move |ctx| micro_parquet::tab_jobs::compute_date_info(req, ctx).map(|r| JobOutput::DateInfo(Box::new(r))));
            }
            if self.plain_data_tab(id).is_some() {
                links.push((key, column, tab.title.clone()));
            }
        }
        if links.is_empty() {
            return None;
        }
        // one as-of date for the model: the latest snapshot date of the plain tables
        let as_of = links.iter().filter_map(|(k, _, _)| self.project.model_ui.date_info.get(k).and_then(|r| r.info.as_ref()).and_then(|i| i.as_ref().ok()).and_then(|i| i.last)).max();
        let kinds: Vec<micro_parquet::measures::ColumnKind> = links
            .iter()
            .filter_map(|(k, _, _)| self.tabs.iter().find(|t| format!("{PLAIN_KEY}{}", t.id) == *k).map(|t| (k, t)))
            .flat_map(|(k, t)| {
                let roles = micro_parquet::treat_as::Roles::of_source(&t.source);
                t.cached_slice
                    .get_columns()
                    .iter()
                    .filter(|c| c.dtype().is_numeric())
                    .filter_map(|c| roles.tag(c.name()).map(|kind| micro_parquet::measures::ColumnKind { tab: k.clone(), column: c.name().to_string(), kind }))
                    .collect::<Vec<_>>()
            })
            .collect();
        let calendar = CalendarScope {
            settings: self.settings.calendar,
            tab: String::new(),
            date_links: links.iter().map(|(k, c, _)| DateLink { data_tab: k.clone(), column: c.clone() }).collect(),
            as_of,
            titles: links.iter().map(|(k, _, t)| (k.clone(), t.clone())).collect(),
        };
        Some((calendar, kinds))
    }
}
