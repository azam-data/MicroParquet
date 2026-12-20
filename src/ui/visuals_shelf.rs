//! R4: the Visuals shelves give the right numbers. The shelves make one pivot (`Shell6Ui::shelf_spec`): each Values field with the
//! aggregation it picked, each Filters field with the values it keeps. "Build Pivot from Shelves" opens that pivot, and the chart
//! under the shelves is drawn from the same pivot on the worker (`charts::calc::chart_from_pivot`), over every row of the tab.

use crate::ui::prelude::*;
use micro_parquet::pivot_table::BLANK_LABEL;
use micro_parquet::shell6::{shelf_stock_fix, ShelfField};
use std::collections::HashSet;
use std::hash::{Hash, Hasher};


impl MicroParquetApp {
    /// The fields of the active tab as the shelves see them: from its column types (the schema, not its rows), and on a date-linked
    /// data tab of the open project, the column tags.
    pub(crate) fn shelf_fields(&self) -> Vec<ShelfField> {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return Vec::new();
        };
        let key = self.pivot_data_tab(tab.id);
        let time_ok = !key.is_empty();
        let numeric: Vec<String> = tab.cached_slice.get_columns().iter().filter(|c| c.dtype().is_numeric()).map(|c| c.name().to_string()).collect();
        let roles = micro_parquet::treat_as::Roles::of_source(&tab.source);
        tab.cached_slice
            .get_columns()
            .iter()
            .map(|c| {
                let name = c.name().to_string();
                let tag = if time_ok { self.column_tag(&key, &name) } else { None };
                let weight = micro_parquet::measures::rate_weight_column(&numeric, tab.control_col.as_deref(), &name, &roles);
                ShelfField { number: c.dtype().is_numeric(), time_ok, tag, weight, chosen: roles.chosen(&name), name }
            })
            .collect()
    }

    /// "Build Pivot from Shelves": the Pivot Builder opens on the shelves' pivot (all Rows levels, Columns, each Values field with its
    /// aggregation, the Filters with their values).
    pub(crate) fn shelf_apply_to_pivot(&mut self) {
        if self.shell6.mode.is_read_only() {
            self.status_message = "Viewer mode is read-only. Switch to Author mode to build a pivot.".to_string();
            return;
        }
        let Some(tab_id) = self.tabs.get(self.active_tab).map(|t| t.id) else {
            return;
        };
        let fields = self.shelf_fields();
        let key = self.pivot_data_tab(tab_id);
        match self.shell6.shelf_spec(&fields, &key) {
            Ok(spec) => {
                self.init_tool_defaults_from_active_tab();
                self.open_pivot_builder(Some(spec), false);
                // R20: the footer asks whether the pivot is a data source too (by default it stays in Visuals)
                self.pivot_builder.from_shelves = true;
                self.active_tool = ActiveToolModal::PivotBuilder;
            }
            Err(e) => self.status_message = e,
        }
    }

    /// R20: "+ ▸ New view from the shelves": empty shelves on the data tab the visuals come from (a chart's source tab, a pivot's
    /// own table), so a new chart can be built after a pivot or a chart took the place of the shelf view. Undo puts the shelves back.
    pub(crate) fn fresh_shelf_view(&mut self) {
        if self.shell6.mode.is_read_only() {
            self.status_message = "Viewer mode is read-only. Switch to Author mode to build a new chart.".to_string();
            return;
        }
        let visual = |app: &Self, i: usize| app.tabs.get(i).is_some_and(|t| app.chart_tabs.contains_key(&t.id)) || app.tab_is_pivot(i);
        let home: Option<usize> = match self.tabs.get(self.active_tab) {
            None => None,
            Some(_) if !visual(self, self.active_tab) => Some(self.active_tab),
            Some(t) => {
                let from_chart = self.chart_tabs.get(&t.id).and_then(|c| c.source_tab).and_then(|id| self.tabs.iter().position(|x| x.id == id)).filter(|i| !visual(self, *i));
                let src = format!("{:?}", t.source);
                let same_source = (0..self.tabs.len()).rev().find(|i| !visual(self, *i) && self.tabs.get(*i).is_some_and(|x| format!("{:?}", x.source) == src));
                from_chart.or(same_source)
            }
        }
        .or_else(|| (0..self.tabs.len()).rev().find(|i| !visual(self, *i) && self.tabs.get(*i).is_some_and(|x| !matches!(x.source, TabSource::Unavailable { .. }))));
        let Some(home) = home else {
            self.status_message = "Open a data file first: the shelves build charts from a data table.".to_string();
            return;
        };
        let Some(home_id) = self.tabs.get(home).map(|t| t.id) else { return };
        self.shell6.propose_edit(micro_parquet::shell6::Panel6::Visuals, "New view from the shelves");
        // the shelves shown now are kept with their tab; the data tab starts with empty shelves
        let s6 = &mut self.shell6;
        if let Some(old) = s6.shelf_tab_id.filter(|id| *id != home_id) {
            let set = crate::ui::shell6::ShelfSet {
                rows: std::mem::take(&mut s6.shelf_rows),
                cols: std::mem::take(&mut s6.shelf_cols),
                vals: std::mem::take(&mut s6.shelf_vals),
                filters: std::mem::take(&mut s6.shelf_filters),
                val_aggs: std::mem::take(&mut s6.shelf_val_aggs),
                filter_values: std::mem::take(&mut s6.shelf_filter_values),
            };
            s6.shelves_by_tab.insert(old, set);
        }
        s6.shelves_by_tab.insert(home_id, Default::default());
        s6.shelf_rows.clear();
        s6.shelf_cols.clear();
        s6.shelf_vals.clear();
        s6.shelf_filters.clear();
        s6.shelf_val_aggs.clear();
        s6.shelf_filter_values.clear();
        s6.shelf_filter_popup = None;
        s6.shelf_tab_id = Some(home_id);
        s6.sync_shelves_to_chart_studio();
        self.activate_panel6(micro_parquet::shell6::Panel6::Visuals);
        self.active_tab = home;
        // the data tab is not one Visuals lists: without this the window would follow it to Data
        self.ws.last_active = Some(home_id);
        self.selected_column = None;
        self.init_tool_defaults_from_active_tab();
        let title = self.tabs.get(home).map(|t| t.title.clone()).unwrap_or_default();
        self.status_message = format!("New view from the shelves on '{title}': add fields to Rows or Columns and Values.");
    }

    /// Asks the worker for the shelf chart when the shelves, the tab or the model changed.
    pub(crate) fn shelf_chart_tick(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            self.shell6.shelf_chart = None;
            self.shell6.shelf_chart_sig.clear();
            return;
        };
        let fields = self.shelf_fields();
        let key = self.pivot_data_tab(tab.id);
        let spec = match self.shell6.shelf_spec(&fields, &key) {
            Ok(s) => s,
            Err(e) => {
                self.shell6.shelf_chart = Some(Err(e));
                self.shell6.shelf_chart_sig.clear();
                return;
            }
        };
        if spec.values.is_empty() || (spec.rows.is_empty() && spec.columns.is_empty()) {
            self.shell6.shelf_chart = None;
            self.shell6.shelf_chart_sig.clear();
            return;
        }
        let exec = tab.exec_steps.min(tab.steps.len());
        let m = &self.project.model;
        let sig = {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            format!("{:?}|{:?}|{:?}|{:?}|{:?}", spec, m.calendar, m.column_kinds, m.what_if.scope(), self.project.active).hash(&mut h);
            format!("{}:{}:{}", tab.id, micro_parquet::steps_edit::pipeline_hash(&tab.source, &tab.steps[..exec]), h.finish())
        };
        if self.shell6.shelf_chart_sig == sig {
            return;
        }
        self.shell6.shelf_chart_sig = sig.clone();
        self.shell6.shelf_chart_loading = true;
        let req = micro_parquet::tab_jobs::ShelfChartRequest { tab_id: tab.id, sig, source: tab.source.clone(), steps: tab.steps[..exec].to_vec(), spec, temp_dir: self.paths.temp_dir.clone() };
        self.jobs.submit(JobKey::tab(JobKind::ShelfChart, tab.id), "Chart from the shelves", false, move |ctx| {
            micro_parquet::tab_jobs::compute_shelf_chart(req, ctx).map(|r| JobOutput::ShelfChart(Box::new(r)))
        });
    }

    /// The worker's chart: kept when it is for the latest shelves.
    pub(crate) fn apply_shelf_chart(&mut self, r: micro_parquet::tab_jobs::ShelfChartResult) {
        if r.sig != self.shell6.shelf_chart_sig {
            return;
        }
        self.shell6.shelf_chart_loading = false;
        self.shell6.shelf_chart = Some(r.data);
    }

    /// The chart under the shelves, with the pivot's warnings (the stock warning has a one-click fix).
    pub(crate) fn render_shelf_chart(&mut self, ui: &mut egui::Ui) {
        self.shelf_chart_tick();
        let tk = *theme::tokens(self.dark_mode);
        self.render_plain_date_picker(ui);
        let Some(result) = self.shell6.shelf_chart.clone() else {
            // R20: on a chart or pivot tab the line would only take room from the tab's own visual
            if !self.active_tab_in_view() {
                ui.label(egui::RichText::new("Add a field to Rows or Columns and one to Values to see the chart.").color(tk.muted));
            }
            return;
        };
        if self.shell6.shelf_chart_loading {
            ui.label(egui::RichText::new("Working out the chart over the whole table\u{2026}").color(tk.muted));
        }
        let data = match result {
            Ok(d) => d,
            Err(e) => {
                ui.add(egui::Label::new(egui::RichText::new(e).color(tk.danger)).wrap());
                return;
            }
        };
        // the stock warning ("Sum of Balance adds 23 dates of balances ...") and the fix: Closing balance
        let fields = self.shelf_fields();
        let mut fix: Option<PivotValue> = None;
        for w in &data.notes {
            ui.horizontal_wrapped(|ui| {
                // the stock warning in the warning colour; a note (what a time value covers) in the muted one
                let colour = if w.contains(" adds ") { tk.warning } else { tk.muted };
                ui.add(egui::Label::new(egui::RichText::new(w).color(colour)).wrap());
            });
        }
        if !self.shell6.mode.is_read_only() {
            for f in &fields {
                if !self.shell6.shelf_vals.contains(&f.name) {
                    continue;
                }
                if let Some(v) = shelf_stock_fix(&self.shell6.shelf_value(f), f) {
                    if data.notes.iter().any(|n| n.contains(&format!(" of {} adds ", f.name))) && ui.button(format!("Use Closing balance of {}", f.name)).clicked() {
                        fix = Some(v);
                    }
                }
            }
        }
        if let Some(v) = fix {
            self.shell6.propose_edit(micro_parquet::shell6::Panel6::Visuals, format!("Closing balance of {}", v.field));
            self.shell6.shelf_val_aggs.insert(v.field.clone(), v);
        }
        let tab = self.tabs.get(self.active_tab);
        let money = self.chart_scale_of(&data.spec, tab);
        let opts = micro_parquet::charts::layout::LayoutOpts {
            dark: self.dark_mode,
            divisor: money.as_ref().map(|s| s.divisor).unwrap_or(1.0),
            decimals: self.global_decimals,
            unit: money.as_ref().map(crate::ui::chart::scale_word).unwrap_or("").to_string(),
            bare: false,
            colours: None,
        };
        crate::ui::tile::card_frame(self.dark_mode).inner_margin(egui::Margin::same(micro_parquet::design::spacing::XS)).show(ui, |ui| {
            let _ = crate::ui::chart_render::show_chart(ui, egui::Id::new("visuals_shelf_chart"), &data, &opts, Some(theme::SHELF_CHART_H));
        });
    }

    /// Opens the value checklist of a Filters field: its values over the whole tab, read on the worker.
    pub(crate) fn shelf_open_filter(&mut self, field: &str) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return;
        };
        let exec = tab.exec_steps.min(tab.steps.len());
        let req = micro_parquet::tab_jobs::PivotValuesRequest { tab_id: tab.id, source: tab.source.clone(), steps: tab.steps[..exec].to_vec(), field: field.to_string(), temp_dir: self.paths.temp_dir.clone(), lookup: None };
        self.shell6.shelf_filter_popup = Some(crate::ui::shell6::ShelfFilterPopup { tab_id: tab.id, field: field.to_string(), ..Default::default() });
        self.jobs.submit(JobKey::tab(JobKind::PivotValues, tab.id), "Values of a field", false, move |ctx| {
            micro_parquet::tab_jobs::compute_pivot_values(req, ctx).map(|r| JobOutput::PivotValues(Box::new(r)))
        });
    }

    /// The values of a Filters field arrived: `true` when they were for the shelf's checklist.
    pub(crate) fn apply_shelf_filter_values(&mut self, r: &micro_parquet::tab_jobs::PivotValuesResult) -> bool {
        let current = self.shell6.shelf_filter_values.get(&r.field).cloned().unwrap_or_default();
        let Some(p) = self.shell6.shelf_filter_popup.as_mut() else {
            return false;
        };
        if p.tab_id != r.tab_id || p.field != r.field || p.values.is_some() {
            return false;
        }
        if let Ok((values, _)) = &r.values {
            p.checked = if current.is_empty() { values.iter().cloned().collect() } else { current.into_iter().collect() };
        }
        p.values = Some(r.values.clone());
        true
    }

    /// The checklist of a Filters field, under its chip. Ticking changes the shelf's filter (an undo takes it back).
    pub(crate) fn shelf_filter_popup_ui(&mut self, ctx: &egui::Context) {
        let Some(mut popup) = self.shell6.shelf_filter_popup.clone() else {
            return;
        };
        let tk = *theme::tokens(self.dark_mode);
        let Some(anchor) = self.shell6.shelf_filter_rects.iter().find(|(f, _)| *f == popup.field).map(|(_, r)| *r) else {
            self.shell6.shelf_filter_popup = None;
            return;
        };
        let pos = egui::pos2(anchor.left(), anchor.bottom() + theme::SPACE_XS);
        let mut apply: Option<Vec<Option<String>>> = None;
        let mut close = false;
        let area = egui::Area::new(egui::Id::new("visuals_shelf_filter_popup")).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
            egui::Frame::none().fill(tk.surface).stroke(theme::line(tk.border)).rounding(theme::RADIUS_PANEL).inner_margin(theme::SPACE_M).show(ui, |ui| {
                ui.set_width(theme::PIVOT_POPUP_W);
                ui.label(egui::RichText::new(format!("Values of {}", popup.field)).color(tk.ink).strong());
                ui.add(egui::TextEdit::singleline(&mut popup.search).hint_text("Search values\u{2026}").desired_width(ui.available_width()));
                match popup.values.clone() {
                    None => {
                        ui.label(egui::RichText::new("Loading the values\u{2026}").color(tk.muted));
                    }
                    Some(Err(e)) => {
                        ui.label(egui::RichText::new(e).color(tk.danger));
                    }
                    Some(Ok((values, more))) => {
                        let all: HashSet<Option<String>> = values.iter().cloned().collect();
                        let is_all = !more && popup.checked == all;
                        ui.horizontal(|ui| {
                            let mut on = is_all;
                            if ui.checkbox(&mut on, "All").changed() {
                                if on && !more {
                                    popup.checked = all.clone();
                                    apply = Some(Vec::new());
                                } else if !on {
                                    // unticking All clears the list, so one value can be ticked on its own; the filter
                                    // changes only once a value is ticked
                                    popup.checked.clear();
                                }
                            }
                            ui.label(egui::RichText::new(format!("{} of {}{}", popup.checked.len(), values.len(), if more { "+" } else { "" })).size(theme::TEXT_LABEL).color(tk.muted));
                        });
                        let q = popup.search.trim().to_lowercase();
                        egui::ScrollArea::vertical().id_salt("visuals_shelf_values").max_height(theme::PIVOT_POPUP_LIST_H).auto_shrink([false, true]).show(ui, |ui| {
                            for v in values.iter().filter(|v| q.is_empty() || v.as_deref().unwrap_or(BLANK_LABEL).to_lowercase().contains(&q)) {
                                let mut on = popup.checked.contains(v);
                                if ui.checkbox(&mut on, v.clone().unwrap_or_else(|| BLANK_LABEL.to_string())).changed() {
                                    if on {
                                        popup.checked.insert(v.clone());
                                    } else {
                                        popup.checked.remove(v);
                                    }
                                    if !popup.checked.is_empty() {
                                        let mut chosen: Vec<Option<String>> = values.iter().filter(|x| popup.checked.contains(*x)).cloned().collect();
                                        chosen.extend(popup.checked.iter().filter(|x| !all.contains(*x)).cloned());
                                        apply = Some(if !more && popup.checked == all { Vec::new() } else { chosen });
                                    }
                                }
                            }
                        });
                        if more {
                            ui.label(egui::RichText::new("More values than are listed: search to find others.").size(theme::TEXT_LABEL).color(tk.muted));
                        }
                        if popup.checked.is_empty() {
                            ui.label(egui::RichText::new("Nothing ticked. Tick at least one value, or tick All.").size(theme::TEXT_LABEL).color(tk.danger));
                        }
                    }
                }
                if ui.button("Done").clicked() {
                    close = true;
                }
            });
        });
        let pressed_outside = ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).map(|p| !area.response.rect.contains(p) && !anchor.contains(p)).unwrap_or(false);
        if pressed_outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        let field = popup.field.clone();
        self.shell6.shelf_filter_popup = if close { None } else { Some(popup) };
        if let Some(values) = apply {
            self.shell6.propose_edit(micro_parquet::shell6::Panel6::Visuals, format!("Filter {field}"));
            if values.is_empty() {
                self.shell6.shelf_filter_values.remove(&field);
            } else {
                self.shell6.shelf_filter_values.insert(field, values);
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------ closing balance on a plain table

/// The start of the key of a plain table (outside a project) in the model the workers read: "plain:<tab id>".
pub(crate) const PLAIN_KEY: &str = "plain:";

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

    /// Outside a project: the date the balances close on ("Balances close on Process Date, last date 31 Oct 2026"), with a list
    /// to pick another date column; a table with several date columns and none named like a snapshot asks for one.
    pub(crate) fn render_plain_date_picker(&mut self, ui: &mut egui::Ui) {
        if self.project.model.calendar.is_some() || !self.plain_time_scope {
            return;
        }
        let Some(tab) = self.tabs.get(self.active_tab) else { return };
        let id = tab.id;
        let dates = date_columns(tab);
        if dates.is_empty() {
            return;
        }
        let tk = *theme::tokens(self.dark_mode);
        let current = self.plain_date_column(id);
        let last = self.plain_data_tab(id).and_then(|k| self.project.model_ui.date_info.get(&k).and_then(|r| r.info.clone())).and_then(|i| i.ok()).and_then(|i| i.last);
        let mut pick: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Balances close on").color(tk.muted));
            let shown = current.clone().unwrap_or_else(|| "Pick the date the balances are on".to_string());
            crate::ui::colpick::SearchCombo::from_id_salt(("plain_date_col", id)).selected_text(shown).show_ui(ui, dates.len(), |ui, q| {
                for d in dates.iter().filter(|d| crate::ui::colpick::hit(q, d)) {
                    if ui.selectable_label(current.as_ref() == Some(d), d).clicked() {
                        pick = Some(d.clone());
                    }
                }
            });
            match (&current, last) {
                (Some(_), Some(d)) => {
                    ui.label(egui::RichText::new(format!("last date {}", micro_parquet::model_calendar::long_date(d))).color(tk.muted));
                }
                (Some(_), None) => {
                    ui.label(egui::RichText::new("reading the dates\u{2026}").color(tk.muted));
                }
                (None, _) => {
                    ui.label(egui::RichText::new("Closing balance and Average balance need it.").color(tk.warning));
                }
            }
        });
        if let Some(p) = pick {
            self.shell6.shelf_date_cols.insert(id, p);
        }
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
