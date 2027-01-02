//! Background jobs in the UI (Phase 3 R2): submitting work to the worker thread and applying the
//! results each frame. All Polars work runs in `micro_parquet::tab_jobs`.

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;

/// Carried from a refresh that a newer one replaced, so the newer one still does that work.
#[derive(Default, Clone)]
pub struct PendingRefresh {
    pub recalculate_baseline: bool,
    pub added_status: Option<String>,
}

/// What happens when the window is asked to close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseDecision {
    /// An export is running: ask "Export in progress — cancel and quit?" first.
    Ask,
    /// Jobs were cancelled and unfinished output files deleted: let the window close.
    Exit,
}

/// How long closing waits for a cancelled job to reach a safe point.
pub const CLOSE_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

impl MicroParquetApp {
    /// True while a job that writes files (an export, a conversion or a batch) is queued or running.
    pub(crate) fn export_running(&self) -> bool {
        self.jobs.kind_busy(JobKind::Export) || self.jobs.kind_busy(JobKind::Batch)
    }

    /// The window was asked to close. With an export running (and not yet confirmed), the question
    /// opens and the close is held; otherwise every job is cancelled and `.part` files are deleted.
    pub(crate) fn close_requested(&mut self) -> CloseDecision {
        // a project with its data is being written: the app closes when it is
        if self.project_data_writing() {
            self.project.after_save = Some(crate::ui::project::AfterPrompt::Quit);
            self.status_message = crate::ui::v6::words::project_data::QUIT_AFTER.to_string();
            return CloseDecision::Ask;
        }
        // unsaved changes of a project: Save / Don't save / Cancel comes first (Phase 8 W4)
        if self.project_unsaved() && !self.project.close_confirmed {
            self.project.prompt = Some(crate::ui::project::AfterPrompt::Quit);
            self.active_tool = ActiveToolModal::ProjectPrompt;
            return CloseDecision::Ask;
        }
        if self.export_running() && !self.quit_confirmed {
            self.quit_guard = true;
            return CloseDecision::Ask;
        }
        self.shutdown_jobs();
        CloseDecision::Exit
    }

    /// Cancels every job, waits a moment for the running one to stop, then deletes the `.part`
    /// files of unfinished outputs. Returns the text said about it (also printed to stderr).
    pub(crate) fn shutdown_jobs(&mut self) -> String {
        self.jobs.cancel_all();
        let idle = self.jobs.wait_idle(CLOSE_WAIT);
        let cleanup = micro_parquet::jobs::remove_part_files_recording(&self.paths.root_dir);
        let mut msg = format!("Closing: jobs cancelled, {} unfinished output file(s) deleted.", cleanup.removed);
        if !idle {
            msg.push_str(" A job was still running and is stopped with the program.");
        }
        if !cleanup.failed.is_empty() {
            msg.push_str(&format!(" Could not delete now: {}.", cleanup.failed.join("; ")));
            match &cleanup.record_error {
                None => msg.push_str(" They are listed in portable_data and will be deleted at the next start."),
                Some(e) => msg.push_str(&format!(" They could not be listed for the next start ({}); delete them by hand.", e)),
            }
        }
        eprintln!("[{}] {}", micro_parquet::edition::APP_NAME, msg);
        self.status_message = msg.clone();
        msg
    }

    /// The question shown when the window is closed during an export.
    pub(crate) fn render_quit_guard(&mut self, ctx: &egui::Context) {
        if !self.quit_guard {
            return;
        }
        let mut quit = false;
        let mut stay = false;
        theme::modal("Export in progress \u{2014} cancel and quit?").small().show(ctx, |d| {
            d.body(|ui| {
                ui.add(egui::Label::new("The export is stopped and its unfinished file is deleted; no partial file is left.").wrap());
            });
            d.footer_left(|ui| quit = theme::danger_button(ui, "Cancel export and quit").clicked(), |ui| stay = kit::main_button(ui, "Keep working", None));
        });
        if quit {
            self.quit_guard = false;
            self.quit_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if stay {
            self.quit_guard = false;
        }
    }

    /// Applies every finished job. Called at the start of each frame.
    pub(crate) fn poll_jobs(&mut self, ctx: &egui::Context) {
        let results = self.jobs.poll();
        if results.is_empty() {
            return;
        }
        for r in results {
            let line = r.status_line();
            let kind = r.key.kind;
            match r.outcome {
                Outcome::Done(out) => self.apply_job_output(out),
                Outcome::Failed(msg) => match kind {
                    JobKind::TextCheck => {
                        self.drop_pending_export();
                        self.status_message = format!("Export stopped: could not check the Text columns: {}", msg);
                    }
                    JobKind::Load => {
                        self.status_message = format!("Pipeline error: {}", msg);
                        self.split_table_failed(r.key.scope, &msg);
                    }
                    JobKind::PivotPreview => self.pivot_preview_failed(msg),
                    JobKind::PivotValues => {
                        if self.sort_lists.fill_wait.take().is_some() {
                            self.sort_lists.message = Some((true, format!("Could not read the values: {}", msg)));
                        } else if let Some(p) = self.pivot_bar.popup.as_mut().filter(|_| !self.pivot_builder.open) {
                            p.values = Some(Err(msg));
                        } else if let Some(p) = self.pivot_builder.popup.as_mut() {
                            p.values = Some(Err(msg));
                        }
                    }
                    // the field keeps today's order: auto order is only a default
                    JobKind::AutoOrder => self.auto_order_waits.clear(),
                    JobKind::Schema => self.status_message = format!("Schema not applied: {}", msg),
                    JobKind::ProjectTab => {
                        if let Some(id) = r.key.scope {
                            self.project_tab_failed(id, &msg);
                        }
                    }
                    JobKind::ProjectSave => self.project_save_failed(&msg),
                    JobKind::ChartTab => {
                        if let Some(id) = r.key.scope {
                            self.chart_tab_calc_failed(id, &msg);
                        }
                    }
                    JobKind::DashItem => {
                        if let Some(id) = r.key.scope {
                            self.dash_item_failed(id, &msg);
                        }
                    }
                    JobKind::DashPrepare => self.dash_prepare_failed(&msg),
                    JobKind::ViewerFile => self.viewer_file_failed(msg),
                    JobKind::DashValues => {
                        if let Some(id) = r.key.scope {
                            self.dash_values_failed(id, &msg);
                        }
                    }
                    JobKind::ShowRows | JobKind::OpenFile => self.status_message = msg.clone(),
                    JobKind::ModelCheck => self.model_check_failed(&msg),
                    JobKind::DateInfo => self.date_info_failed(&msg),
                    JobKind::ModelRows => self.status_message = msg.clone(),
                    JobKind::ProjectCheck => self.status_message = format!("The project's files could not be checked: {}", msg),
                    JobKind::PickerValues => self.picker_failed(msg.clone()),
                    JobKind::WindowPreview => self.window_preview.fail(msg.clone()),
                    JobKind::ChartPickerValues => self.chart_picker_failed(msg.clone()),
                    JobKind::Dq => self.dq_failed(msg.clone()),
                    JobKind::Chart => {
                        self.chart.busy = false;
                        self.chart.error = Some(msg.clone());
                    }
                    JobKind::SqlCheck => {
                        self.sql_editor_checked(Some(msg.as_str()), "", false);
                        self.status_message = format!("The query was not checked: {}", msg);
                    }
                    // The band must not keep values of an older result: "—" with the reason.
                    JobKind::Summary => {
                        if let Some(tab) = r.key.scope.and_then(|id| self.tabs.iter_mut().find(|t| t.id == id)) {
                            tab.summary_cells.clear();
                            tab.summary_error = Some(msg.clone());
                        }
                        if let Some(l) = line {
                            self.status_message = l;
                        }
                    }
                    #[cfg(feature = "banking")]
                    JobKind::BbFetch => self.bb_fetch_failed(msg),
                    JobKind::Web => self.web_failed(msg),
                    JobKind::Batch => {
                        self.batch_modal.last_report = None;
                        self.batch_modal.last_error = Some(msg);
                        if let Some(l) = line {
                            self.status_message = l;
                        }
                    }
                    JobKind::FormulaLive => {
                        self.shell6.formula_testing = false;
                        self.shell6.formula_preview = Some(format!("Error: {msg}"));
                        self.shell6.measure_explain = Some(Err(msg.clone()));
                        if let Some(l) = line {
                            self.status_message = l;
                        }
                    }
                    JobKind::MeasureValues => {
                        self.shell6.measures_page.values_loading = false;
                        self.shell6.measures_page.values.clear();
                        self.shell6.measures_page.value_errors = self.project.model.formula_measures.iter().map(|f| (f.name.clone(), msg.clone())).collect();
                    }
                    JobKind::ReportMeasures => {
                        self.shell6.report_live_loading = false;
                        self.shell6.report_status = Some(format!("Report measures failed: {msg}"));
                        if let Some(l) = line {
                            self.status_message = l;
                        }
                    }
                    JobKind::ReportBurst => {
                        self.shell6.report_burst_busy = false;
                        self.status_message = format!("Burst PDF failed: {msg}");
                    }
                    JobKind::StepLog => self.step_editor_failed(&msg),
                    JobKind::ReportTable => {
                        for v in self.report_tables.values_mut().filter(|v| v.pending) {
                            v.pending = false;
                            v.table = Some(Err(msg.clone()));
                        }
                        if let Some(l) = line {
                            self.status_message = l;
                        }
                    }
                    JobKind::Quick => self.shell6.quick.fail(msg.clone()),
                    JobKind::ChartsAbc => {
                        self.shell6.charts_abc.loading = false;
                        self.shell6.charts_abc.data = Some(Err(msg.clone()));
                        self.shell6.charts_abc.status = Some(format!("The chart could not be worked out: {msg}"));
                        if let Some(l) = line {
                            self.status_message = l;
                        }
                    }
                    _ => {
                        if let Some(l) = line {
                            self.status_message = l;
                        }
                    }
                },
                Outcome::Cancelled => {
                    if kind == JobKind::TextCheck {
                        self.drop_pending_export();
                    }
                    if kind == JobKind::ProjectSave {
                        self.project_save_failed("it was stopped.");
                    }
                    if kind == JobKind::ViewerFile {
                        self.viewer_file_failed("Stopped.".to_string());
                    }
                    if kind == JobKind::FormulaLive {
                        self.shell6.formula_testing = false;
                    }
                    if kind == JobKind::MeasureValues {
                        self.shell6.measures_page.values_loading = false;
                        self.shell6.measures_page.values_sig.clear();
                    }
                    if kind == JobKind::ReportMeasures {
                        self.shell6.report_live_loading = false;
                    }
                    if kind == JobKind::ReportBurst {
                        self.shell6.report_burst_busy = false;
                    }
                    if kind == JobKind::StepLog {
                        self.step_editor_failed("Stopped.");
                    }
                    if kind == JobKind::ReportTable {
                        // asked again on the next frame
                        self.report_tables.values_mut().filter(|v| v.pending).for_each(|v| {
                            v.pending = false;
                            v.sig.clear();
                        });
                    }
                    if kind == JobKind::ChartsAbc {
                        self.shell6.charts_abc.loading = false;
                    }
                    if kind == JobKind::Quick {
                        self.shell6.quick.pending = false;
                    }
                    if let Some(l) = line {
                        self.status_message = l;
                    }
                }
            }
        }
        self.run_late_pages();
        ctx.request_repaint();
    }

    pub(crate) fn tab_position(&self, tab_id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == tab_id)
    }

    fn apply_job_output(&mut self, out: JobOutput) {
        match out {
            JobOutput::ProjectTab(l) => self.apply_project_tab(*l),
            JobOutput::ProjectCheck(c) => self.apply_project_check(*c),
            JobOutput::ProjectSave(b) => self.apply_project_built(*b),
            JobOutput::ChartTab(c) => self.apply_chart_tab_calc(*c),
            JobOutput::DashItem(r) => self.apply_dash_item(*r),
            JobOutput::ViewerBuilt(b) => self.apply_viewer_built(*b),
            JobOutput::ViewerSaved(path, bytes) => self.apply_viewer_saved(&path, bytes),
            JobOutput::ViewerOpened(p) => self.apply_viewer_opened(*p),
            JobOutput::FileOpened(f) => self.apply_file_opened(*f),
            JobOutput::ProjectDataOpened(o) => self.apply_project_data_opened(*o),
            JobOutput::ProjectDataSaved(path, s) => self.apply_project_data_saved(path, s),
            JobOutput::DashHtml(p) => self.apply_dash_prepared(*p),
            JobOutput::DashValues(r) => self.apply_dash_values(*r),
            JobOutput::Explore(r) => self.apply_explore(*r),
            JobOutput::ShowRows(r) => self.apply_show_rows(*r),
            JobOutput::ChartPicker(r) => self.apply_chart_picker_result(*r),
            JobOutput::NestedView(r) => self.apply_nested_view(*r),
            JobOutput::PivotReport(r) => self.apply_pivot_report(*r),
            JobOutput::ModelCheck(r) => self.apply_model_check(*r),
            JobOutput::DateInfo(r) => self.apply_date_info(*r),
            JobOutput::ModelRows(r) => self.apply_model_rows(*r),
            JobOutput::FormulaLive(r) => {
                self.shell6.formula_testing = false;
                // a result for a measure the panel has moved on from is dropped
                if r.name == self.shell6.explain_for {
                    self.shell6.formula_preview = match &r.explained {
                        Ok(x) => Some(format!("{} = {}", r.name, x.value_text)),
                        Err(e) => Some(format!("Error: {e}")),
                    };
                    self.shell6.measure_explain = Some(r.explained);
                }
            }
            JobOutput::MeasureValues(r) => {
                let page = &mut self.shell6.measures_page;
                page.values_loading = false;
                if page.values_sig == r.sig {
                    page.values = r.numbers;
                    page.value_errors = r.errors;
                    page.value_errors.extend(r.blanks);
                }
            }
            JobOutput::ReportMeasures(r) => {
                self.shell6.report_live_loading = false;
                // (empty: a Refresh asked for them again while these were being worked out)
                if !self.shell6.report_live_sig.is_empty() {
                    self.shell6.report_live_sig = r.sig;
                }
                self.shell6.report_live_values = r.values;
                self.shell6.report_errors = r.errors;
                self.shell6.report_as_of = r.as_of;
            }
            JobOutput::StepLog(r) => self.step_editor_done(*r),
            JobOutput::ReportBurst(r) => {
                self.shell6.report_burst_busy = false;
                self.status_message = r.summary();
            }
            JobOutput::ReportTable(r) => {
                // a result for a table the block has moved on from is dropped
                if let Some(v) = self.report_tables.get_mut(&r.block_id) {
                    if v.sig == r.sig {
                        v.pending = false;
                        v.table = Some(r.table);
                    }
                }
            }
            JobOutput::ChartsAbc(r) => {
                self.shell6.charts_abc.loading = false;
                if !self.shell6.charts_abc.sig.is_empty() {
                    self.shell6.charts_abc.sig = r.sig;
                }
                self.shell6.charts_abc.columns = r.columns;
                self.shell6.charts_abc.data = Some(r.data);
            }
            JobOutput::Loaded(l) => {
                let LoadedTab { mut tab, status } = *l;
                let status = match self.open_notes.remove(&tab.id) {
                    Some(note) => format!("{} {}", note, status),
                    None => status,
                };
                // A macro replayed into a new tab brings its summary choices.
                if let Some(sum) = self.pending_summary.remove(&tab.id) {
                    tab.summary = sum;
                }
                if let Some((src_path, sheet_name)) = self.pending_import_provenance.remove(&tab.id) {
                    tab.import_source_path = Some(src_path);
                    tab.import_sheet_name = sheet_name;
                }
                tab.title = crate::ui::tabs::unique_tab_title(&self.tabs, &tab.title);
                // RS: a column marked Rate % shows as a percent
                micro_parquet::treat_as::Roles::of_source(&tab.source).apply_formats(&mut tab.col_formats);
                // a second tab on the same file (the rows behind a pivot cell) adds its rates up the same way
                for (name, spec) in summaries_of(&tab.source, tab.control_col.as_deref()) {
                    tab.summary.entry(name).or_insert(spec);
                }
                let explore_now = self.pending_explore.remove(&tab.id);
                let before = self.tabs.get(self.active_tab).map(|t| t.id);
                self.tabs.push(tab);
                self.active_tab = self.tabs.len() - 1;
                if explore_now {
                    self.explore_tab(self.active_tab);
                }
                self.init_tool_defaults_from_active_tab();
                let opened = self.tabs[self.active_tab].id;
                // a visual says what was made ("Added 'Visual 1': ..."), not how many rows its table has
                let said = self.chart_tabs.contains_key(&self.tabs[self.active_tab].id) && self.status_message != crate::ui::tabs::LOADING;
                if !said {
                    self.status_message = status;
                }
                if let Some(msg) = self.tabs.get(self.active_tab).and_then(broken_step_message) {
                    self.status_message = msg;
                }
                self.submit_summary(self.active_tab);
                self.submit_step_counts(self.active_tab);
                self.submit_nested(self.active_tab);
                self.notebook_table_ready(opened);
                self.split_table_ready(opened);
                // a visual whose closed table was reopened from it stays the one on screen
                let visual = before.filter(|id| self.chart_tabs.get(id).is_some_and(|i| i.source_tab == Some(opened)));
                if let Some(i) = visual.and_then(|id| self.tab_position(id)) {
                    self.active_tab = i;
                }
            }
            JobOutput::Profile(tab_id, distinct, columns) => {
                // a newer request (or a refresh) replaced the entry: its own result follows
                if let Some(p) = self.shell6.data.view.profiles.get_mut(&tab_id).filter(|p| p.distinct == distinct) {
                    p.columns = Some(columns);
                }
            }
            JobOutput::Refreshed(r) => {
                self.shell6.data.view.profiles.remove(&r.tab_id);
                let Some(idx) = self.tab_position(r.tab_id) else {
                    return;
                };
                self.pending_refresh.remove(&r.tab_id);
                if let Some(tab) = self.tabs.get_mut(idx) {
                    tab.issues = r.issues.clone();
                    tab.exec_steps = r.exec_steps;
                    if let Some(slice) = r.slice {
                        tab.cached_slice = slice;
                        tab.slice_offset = r.offset;
                        tab.page_error = None;
                    } else if let Some(e) = &r.page_error {
                        // The last page stays on screen, dimmed and marked "Out of date".
                        tab.page_error = Some(e.clone());
                    }
                    tab.total_rows = r.totals.rows.unwrap_or(0);
                    tab.control_sum = r.totals.sum;
                    tab.totals = r.totals;
                    if let Some(b) = r.baseline {
                        tab.baseline_control_sum = b;
                    }
                    if let Some(j) = r.join_status {
                        tab.join_status = j;
                    }
                }
                let pipeline_failed = r.error.is_some();
                match (r.error, r.status) {
                    (Some(e), _) => self.status_message = format!("Step execution failed: {}", e),
                    (None, Some(s)) => self.status_message = s,
                    (None, None) => {}
                }
                // A broken step is always said, whatever else the status was.
                if let Some(msg) = self.tabs.get(idx).and_then(broken_step_message) {
                    self.status_message = msg;
                }
                // A page that could not be read is said last, so it is never hidden.
                if !pipeline_failed {
                    if let Some(e) = &r.page_error {
                        self.status_message = page_error_message(e);
                    }
                }
                if idx == self.active_tab {
                    self.init_tool_defaults_from_active_tab();
                }
                // RS: a column marked Rate % shows as a percent (a pivot's own formats come after and win)
                if let Some(tab) = self.tabs.get_mut(idx) {
                    micro_parquet::treat_as::Roles::of_source(&tab.source).apply_formats(&mut tab.col_formats);
                }
                self.apply_pivot_formats(idx);
                // The summary row is of the whole result, so it follows every refresh.
                self.submit_summary(idx);
                self.submit_step_counts(idx);
                self.submit_column_stats(idx);
                self.submit_nested(idx);
            }
            JobOutput::PivotPreview(r) => self.apply_pivot_preview(*r),
            JobOutput::AutoOrder(r) => self.apply_auto_order(&r),
            JobOutput::PivotValues(r) => {
                if !self.apply_sort_list_fill(&r) && !self.apply_pivot_bar_values(&r) {
                    self.apply_pivot_values(*r)
                }
            }
            JobOutput::WindowPreview(r) => self.window_preview.take(*r),
            JobOutput::QuickStats(r) => self.apply_quick_stats(*r),
            JobOutput::ColumnStats(r) => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == r.tab_id) {
                    tab.column_stats = Some(r.stats);
                }
            }
            JobOutput::StepCounts(r) => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == r.tab_id) {
                    // Counts for steps that have changed since are dropped.
                    if tab.step_hashes == r.hashes {
                        tab.step_counts = r.counts;
                    }
                }
            }
            JobOutput::Summary(r) => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == r.tab_id) {
                    // A result for another pipeline (steps, settings, on/off, source) is
                    // dropped; the newer job follows.
                    let exec = tab.exec_steps.min(tab.steps.len());
                    if micro_parquet::steps_edit::pipeline_hash(&tab.source, &tab.steps[..exec]) == r.pipeline {
                        tab.summary_cells = r.cells;
                        tab.summary_error = None;
                    }
                }
            }
            JobOutput::Schema(s) => {
                if !s.new_breaks.is_empty() {
                    // steps that worked would stop working: the owner is asked first (U1)
                    self.schema_confirm = Some(*s);
                    return;
                }
                self.finish_schema_applied(*s);
            }
            JobOutput::SqlChecked(r) => self.apply_sql_checked(*r),
            JobOutput::Chart(r) => self.apply_chart_result(*r),
            JobOutput::Picker(r) => self.apply_picker_result(*r),
            JobOutput::Dq(r) => self.apply_dq_result(*r),
            JobOutput::TextCheck(r) => self.apply_text_check(*r),
            JobOutput::Exported(o) => {
                self.status_message = o.message;
            }
            #[cfg(feature = "banking")]
            JobOutput::BbFetched(done) => self.apply_bb_fetched(done),
            JobOutput::Web(done) => self.apply_web(*done),
            JobOutput::Batch(rep) => {
                if rep.cancelled {
                    self.status_message =
                        "Batch cancelled: files after the last one in batch_log.csv were not converted.".to_string();
                }
                self.batch_modal.last_report = Some(*rep);
                self.batch_modal.last_error = None;
            }
        }
    }

    /// The tab takes the new schema (and the steps that go with it) and reloads.
    pub(crate) fn finish_schema_applied(&mut self, s: SchemaApplied) {
        let SchemaApplied { tab_id, new_source, parse_failures, parse_note, row_check, mut status, steps, new_breaks: _ } = s;
        let Some(idx) = self.tab_position(tab_id) else {
            return;
        };
        if let Some(tab) = self.tabs.get_mut(idx) {
            // v6 D2: a "Treat as" the owner chose sets that column's summary; no choice leaves the name-based default
            for (name, spec) in summaries_of(&new_source, tab.control_col.as_deref()) {
                tab.summary.insert(name, spec);
            }
            tab.source = new_source;
            tab.steps = steps;
            tab.parse_failures = parse_failures;
            tab.row_check = row_check;
        }
        if let Some(n) = parse_note {
            status.push_str(&format!(" {}", n));
        }
        self.active_tab = idx;
        self.refresh_tab_at(idx, true, None);
        self.status_message = status;
    }
}

/// The summary of each column of `source` that has a "Treat as" choice.
fn summaries_of(source: &TabSource, control: Option<&str>) -> Vec<(String, SummarySpec)> {
    let TabSource::SingleFile { config, .. } = source else {
        return Vec::new();
    };
    let chosen = config.columns.iter().filter(|c| !c.drop).filter_map(|c| c.treat_as.map(|t| (c.final_name(), t)));
    chosen.map(|(name, t)| (name.clone(), t.summary(control, &name))).collect()
}

/// The status-bar text for a tab whose steps cannot all run: which step, why, and what is shown.
pub fn broken_step_message(tab: &TabState) -> Option<String> {
    let first = tab.issues.first()?;
    let step = tab.steps.get(first.index)?;
    Some(format!(
        "Step {} '{}' is broken: {} The table shows the result up to step {}.",
        first.index + 1,
        step.short_label(),
        first.reason,
        first.index
    ))
}

/// The status-bar text when a page could not be read.
pub fn page_error_message(reason: &str) -> String {
    format!("The page could not be read: {} The table shows an out-of-date page.", reason)
}
