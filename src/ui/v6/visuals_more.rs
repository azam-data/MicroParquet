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
            let c = &self.shell6.charts_abc;
            let chart = c.to_saved_chart(String::new());
            // only numbers worked out for the table and the picks on screen are drawn; after a change they are worked out again
            let sig = self.tabs.get(self.active_tab).map(|t| format!("{}:{}:{}:{}|{:?}|{:?}", t.id, t.exec_steps, t.total_rows, t.steps.len(), t.control_col, chart)).unwrap_or_default();
            if let Some(tab) = self.tabs.get(self.active_tab) {
                if c.sig != sig && !c.loading {
                    let req = micro_parquet::tab_jobs::ChartsAbcRequest {
                        tab_id: tab.id,
                        sig: sig.clone(),
                        source: tab.source.clone(),
                        steps: tab.steps[..tab.exec_steps].to_vec(),
                        temp_dir: self.paths.temp_dir.clone(),
                        chart,
                        control: tab.control_col.clone(),
                    };
                    // asked for once: a table that cannot be read says so and is not read again on every frame
                    self.shell6.charts_abc.sig = sig.clone();
                    self.shell6.charts_abc.data = None;
                    self.shell6.charts_abc.loading = true;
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
                self.shell6.charts_abc.data = None;
                self.shell6.charts_abc.columns.clear();
                self.shell6.charts_abc.sig.clear();
                self.shell6.charts_abc.loading = false;
            }
            let c = &self.shell6.charts_abc;
            let data = if !sig.is_empty() && sig == c.sig { c.data.clone() } else { None };
            let data_dir = self.paths.root_dir.clone();
            let saved_charts: Vec<_> = self.project.extended_charts.iter().filter(|c| !micro_parquet::charts::extended::is_design(&c.kind)).cloned().collect();
            // R20: the page scrolls, so the studio is drawn straight onto it
            let chart_action = crate::ui::charts_abc::render_charts_abc_studio(ui, &mut self.shell6.charts_abc, data.as_ref(), &data_dir, &saved_charts);
            if chart_action == Some(crate::ui::charts_abc::ChartsAbcAction::PickRecipe) {
                self.open_gallery(super::gallery::GalleryTab::Recipes);
            } else if let Some(act) = chart_action {
                if self.shell6.mode.is_read_only() {
                    let msg = "Viewer mode is read-only. Switch to Author mode to save charts.".to_string();
                    self.shell6.charts_abc.status = Some(msg.clone());
                    self.status_message = msg;
                } else {
                    match act {
                        crate::ui::charts_abc::ChartsAbcAction::PickRecipe => {}
                        crate::ui::charts_abc::ChartsAbcAction::SaveToProject(chart) => {
                            // R14: a saved chart keeps the table and the columns the preview drew, so "Send to" works from the library
                            let title = chart.title.clone();
                            let (chart, note) = match self.pin_extended_chart(chart.clone(), data.as_ref()) {
                                Ok(p) => (p, ""),
                                Err(_) => (chart, " Open its table and save it again before sending it to a dashboard or report."),
                            };
                            self.upsert_extended_chart(chart);
                            self.shell6.charts_abc.status = Some(format!("Saved chart '{title}' to project.{note}"));
                        }
                        crate::ui::charts_abc::ChartsAbcAction::AddToDashboard(chart) => {
                            // the chart keeps the tab it reads and the columns the preview drew, so the tile shows the same chart
                            match self.pin_extended_chart(chart, data.as_ref()) {
                                Ok(chart) => self.send_visual(&crate::ui::library::VisualRef::Extended(chart), true),
                                Err(e) => self.status_message = e,
                            }
                            self.shell6.charts_abc.status = Some(self.status_message.clone());
                        }
                        crate::ui::charts_abc::ChartsAbcAction::AddToSlides(chart) => {
                            match self.pin_extended_chart(chart, data.as_ref()) {
                                Ok(chart) => {
                                    let title = chart.title.clone();
                                    self.send_to_slides(micro_parquet::dashboard::DashItemKind::Extended(chart), &title);
                                }
                                Err(e) => self.status_message = e,
                            }
                            self.shell6.charts_abc.status = Some(self.status_message.clone());
                        }
                        crate::ui::charts_abc::ChartsAbcAction::AddToReport(chart) => {
                            match self.pin_extended_chart(chart, data.as_ref()) {
                                Ok(chart) => self.send_visual(&crate::ui::library::VisualRef::Extended(chart), false),
                                Err(e) => self.status_message = e,
                            }
                            self.shell6.charts_abc.status = Some(self.status_message.clone());
                        }
                    }
                }
            }
        });
    }
}
