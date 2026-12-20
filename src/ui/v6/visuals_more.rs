//! v6 V1: "More charts and maps" (the extended chart studio) on the Visuals page. It is reached from the chart gallery and
//! the library; the page draws it in place of the visual while it is open, with a way back.

use crate::app::MicroParquetApp;
use crate::ui::theme;

impl MicroParquetApp {
    /// The extended chart studio, drawn over the visual's canvas while `charts_abc.open` is set.
    pub(crate) fn render_more_charts(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button(super::visuals::words::BACK_TO_VISUAL).clicked() {
                self.shell6.charts_abc.open = false;
            }
        });
        ui.add_space(theme::VIS_HEAD_GAP);
        egui::ScrollArea::vertical().id_salt("visuals_more_charts").auto_shrink([false, false]).show(ui, |ui| {
            if let Some(tab) = self.tabs.get(self.active_tab) {
                let c = &self.shell6.charts_abc;
                let sig = format!("{}:{}:{}:{}|{}|{}|{}|{:?}", tab.id, tab.exec_steps, tab.total_rows, tab.steps.len(), c.cat_col, c.val_col, c.val2_col, c.top_n);
                if c.pairs_sig != sig && !c.pairs_loading {
                    let (cat_col, val_col, val2_col, top_n) = (c.cat_col.clone(), c.val_col.clone(), c.val2_col.clone(), c.top_n);
                    self.shell6.charts_abc.pairs_loading = true;
                    let req = micro_parquet::tab_jobs::ChartsAbcRequest {
                        tab_id: tab.id,
                        sig,
                        source: tab.source.clone(),
                        steps: tab.steps[..tab.exec_steps].to_vec(),
                        temp_dir: self.paths.temp_dir.clone(),
                        cat_col,
                        val_col,
                        val2_col,
                        top_n,
                    };
                    self.jobs.submit(
                        micro_parquet::jobs::JobKey::tab(micro_parquet::jobs::JobKind::ChartsAbc, tab.id),
                        format!("Work out the chart: {}", tab.title),
                        true,
                        move |ctx| {
                            micro_parquet::tab_jobs::compute_charts_abc_full(req, ctx)
                                .map(|r| micro_parquet::tab_jobs::JobOutput::ChartsAbc(Box::new(r)))
                        },
                    );
                }
            } else {
                self.shell6.charts_abc.pairs = None;
                self.shell6.charts_abc.pairs_sig.clear();
                self.shell6.charts_abc.pairs_loading = false;
            }
            // only numbers worked out for the columns asked for now are drawn; after a change they are worked out again
            let current = match (self.tabs.get(self.active_tab), &self.shell6.charts_abc) {
                (Some(tab), c) => format!("{}:{}:{}:{}|{}|{}|{}|{:?}", tab.id, tab.exec_steps, tab.total_rows, tab.steps.len(), c.cat_col, c.val_col, c.val2_col, c.top_n) == c.pairs_sig,
                _ => false,
            };
            let pairs = if current { self.shell6.charts_abc.pairs.clone() } else { None };
            let data_dir = self.paths.root_dir.clone();
            let saved_charts = self.project.extended_charts.clone();
                        // R20: the page scrolls, so the studio is drawn straight onto it
            let chart_action = crate::ui::charts_abc::render_charts_abc_studio(ui, &mut self.shell6.charts_abc, pairs.as_ref(), &data_dir, &saved_charts);
            if let Some(act) = chart_action {
                if self.shell6.mode.is_read_only() {
                    let msg = "Viewer mode is read-only. Switch to Author mode to save charts.".to_string();
                    self.shell6.charts_abc.status = Some(msg.clone());
                    self.status_message = msg;
                } else {
                    match act {
                        crate::ui::charts_abc::ChartsAbcAction::SaveToProject(chart) => {
                            // R14: a saved chart keeps the table and the columns the preview drew, so "Send to" works from the library
                            let title = chart.title.clone();
                            let (chart, note) = match self.pin_extended_chart(chart.clone(), pairs.as_ref()) {
                                Ok(p) => (p, ""),
                                Err(_) => (chart, " Open its table and save it again before sending it to a dashboard or report."),
                            };
                            self.upsert_extended_chart(chart);
                            self.shell6.charts_abc.status = Some(format!("Saved chart '{title}' to project.{note}"));
                        }
                        crate::ui::charts_abc::ChartsAbcAction::AddToDashboard(chart) => {
                            // the chart keeps the tab it reads and the columns the preview drew, so the tile shows the same chart
                            let msg = match self.pin_extended_chart(chart, pairs.as_ref()) {
                                Ok(chart) => {
                                    let title = chart.title.clone();
                                    match self.add_extended_chart_to_dashboard(chart) {
                                        Ok(_) => format!("Added '{title}' to the dashboard."),
                                        Err(e) => e,
                                    }
                                }
                                Err(e) => e,
                            };
                            self.shell6.charts_abc.status = Some(msg.clone());
                            self.status_message = msg;
                        }
                        crate::ui::charts_abc::ChartsAbcAction::AddToReport(chart) => {
                            let msg = match self.pin_extended_chart(chart, pairs.as_ref()) {
                                Ok(chart) => self.send_visual_to_report(&crate::ui::library::VisualRef::Extended(chart)).unwrap_or_else(|e| e),
                                Err(e) => e,
                            };
                            self.shell6.charts_abc.status = Some(msg.clone());
                            self.status_message = msg;
                        }
                    }
                }
            }
        });
    }
}
