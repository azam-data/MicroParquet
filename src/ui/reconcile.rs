//! Screen module `reconcile` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct ReconcileState {
    pub prev_tab: usize,
    pub curr_tab: usize,
    pub key_col: String,
    pub bal_col: String,
    pub rate_col: String,
    pub cl_col: String,
    /// The six boxes drawn in the last frame (tests read them).
    pub boxes: Vec<egui::Rect>,
}

impl Default for ReconcileState {
    fn default() -> Self {
        Self {
            prev_tab: 0,
            curr_tab: 0,
            key_col: "Actnum".to_string(),
            bal_col: "Balance".to_string(),
            rate_col: "Int Rate".to_string(),
            cl_col: String::new(),
            boxes: Vec::new(),
        }
    }
}

impl MicroParquetApp {
    #[allow(unused_variables)]
    pub(crate) fn render_reconcile_modal(&mut self, ctx: &egui::Context, avail_cols: Vec<String>) -> ModalOutcome {
        let mut close_modal = false;
        let step_to_apply: Option<(TransformStep, bool)> = None;
        let boxes = std::cell::RefCell::new(Vec::new());
        theme::modal("\u{E750} Two-Period Variance & Loan CL Migration Reconciler")
            .collapsible(false)
            .show(ctx, |dlg| {
                dlg.body(|ui| {
                    if self.tabs.len() < 2 {
                        ui.label(
                            "Open Previous Period (e.g. Sep) and Current Period (e.g. Oct) in 2 tabs first.",
                        );
                    } else {
                        let prev_title = self
                            .tabs
                            .get(self.recon.prev_tab)
                            .map(|t| t.title.clone())
                            .unwrap_or_default();
                        let curr_title = self
                            .tabs
                            .get(self.recon.curr_tab)
                            .map(|t| t.title.clone())
                            .unwrap_or_default();
                        let tab_titles: Vec<(usize, String)> = self
                            .tabs
                            .iter()
                            .enumerate()
                            .map(|(i, t)| (i, t.title.clone()))
                            .collect();

                        // two columns of equal width, each label over its box: nothing runs past the window's edge
                        let tab_box = |ui: &mut egui::Ui, id: &str, shown: &str, tab: &mut usize| {
                            let r = crate::ui::kit::controls::combo::from_id_salt(id).width(ui.available_width()).truncate().selected_text(shown).show_ui(ui, |ui| {
                                for (i, title) in &tab_titles {
                                    ui.selectable_value(tab, *i, title);
                                }
                            });
                            boxes.borrow_mut().push(r.response.rect);
                        };
                        let text_box = |ui: &mut egui::Ui, label: &str, text: &mut String| {
                            ui.label(label);
                            let r = ui.add(egui::TextEdit::singleline(text).id_salt(label).desired_width(f32::INFINITY));
                            boxes.borrow_mut().push(r.rect);
                        };
                        ui.columns(2, |cols| {
                            let [left, right] = cols else { return };
                            left.label("Previous Period Tab:");
                            tab_box(left, "rec_p", &prev_title, &mut self.recon.prev_tab);
                            right.label("Current Period Tab:");
                            tab_box(right, "rec_c", &curr_title, &mut self.recon.curr_tab);
                            text_box(left, "Primary Key (e.g. Actnum):", &mut self.recon.key_col);
                            text_box(right, "Balance Col:", &mut self.recon.bal_col);
                            text_box(left, "Optional Rate Col (Int Rate):", &mut self.recon.rate_col);
                            text_box(right, "Optional Loan CL Col (CL_Status):", &mut self.recon.cl_col);
                        });
                    }
                });
                dlg.footer(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        if self.tabs.len() >= 2 {
                            if theme::primary_button(ui, "\u{E3FE} Reconcile Periods into New Tab").clicked() {
                                let (Some(p_tab), Some(c_tab)) = (
                                    self.tabs.get(self.recon.prev_tab).cloned(),
                                    self.tabs.get(self.recon.curr_tab).cloned(),
                                ) else {
                                    self.status_message =
                                        "Reconcile: the selected previous or current tab no longer exists. Pick both tabs again.".to_string();
                                    return;
                                };
                                let r_col = if self.recon.rate_col.trim().is_empty() {
                                    None
                                } else {
                                    Some(self.recon.rate_col.trim().to_string())
                                };
                                let cl_col = if self.recon.cl_col.trim().is_empty() {
                                    None
                                } else {
                                    Some(self.recon.cl_col.trim().to_string())
                                };
                                let r_col_used = r_col.is_some();
                                self.create_tab_from_source_with(
                                    format!("Reconcile({} vs {})", p_tab.title, c_tab.title),
                                    TabSource::PeriodReconcile {
                                        prev_source: Box::new(p_tab.source),
                                        prev_steps: p_tab.steps,
                                        curr_source: Box::new(c_tab.source),
                                        curr_steps: c_tab.steps,
                                        key_col: self.recon.key_col.trim().to_string(),
                                        bal_col: self.recon.bal_col.trim().to_string(),
                                        rate_col: r_col,
                                        cl_status_col: cl_col,
                                    },
                                    Vec::new(),
                                    HashMap::new(),
                                    Some(r_col_used),
                                );
                                close_modal = true;
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            close_modal = true;
                        }
                    });
                });
            });
        self.recon.boxes = boxes.into_inner();
        ModalOutcome { close: close_modal, step: step_to_apply }
    }
}
