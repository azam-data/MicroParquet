//! Screen module `normaliser` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;

pub const TITLE: &str = "Normalise names";

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct NormState {
    pub source_col: String,
    pub new_col: String,
}

impl Default for NormState {
    fn default() -> Self {
        Self {
            source_col: "Acttit".to_string(),
            new_col: "Normalized_Entity".to_string(),
        }
    }
}

impl MicroParquetApp {
    pub(crate) fn render_normaliser_modal(&mut self, ctx: &egui::Context, avail_cols: Vec<String>) -> ModalOutcome {
        let mut close_modal = false;
        let mut step_to_apply: Option<(TransformStep, bool)> = None;
        let mut open = true;
        let name = self.normaliser.new_col.trim().to_string();
        let step = match self.tool_step(&ActiveToolModal::NormalizeEntity) {
            _ if !avail_cols.contains(&self.normaliser.source_col) => Err("Pick the column that holds the names.".to_string()),
            _ if name.is_empty() => Err("Give the new column a name.".to_string()),
            Some(s) => Ok(s),
            None => Err("Pick the column that holds the names.".to_string()),
        };
        let view = self.live_step(ctx, step.clone());
        theme::modal(TITLE).medium().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                kit::note(ui, "Writes the same company the same way: LIMITED becomes LTD, dots and commas go, spaces are evened out.");
                kit::gap(ui);
                kit::side_by_side(ui, 2, |cols| {
                    if let [a, b] = cols {
                        let source = &mut self.normaliser.source_col;
                        let mut shown = if avail_cols.contains(source) { source.clone() } else { String::new() };
                        kit::column_box(a, "norm_src", "Column with the names", &mut shown, &avail_cols, None);
                        if !shown.is_empty() {
                            *source = shown;
                        }
                        kit::text_box(b, "New column", &mut self.normaliser.new_col);
                    }
                });
                kit::gap(ui);
                view.show(ui);
            });
            d.footer_note(kit::words::UNDO, |ui| {
                if kit::main_button(ui, "Normalise names", step.as_ref().err().map(String::as_str)) {
                    step_to_apply = step.ok().map(|s| (s, false));
                    close_modal = true;
                }
                if ui.button(kit::words::CANCEL).clicked() {
                    close_modal = true;
                }
            });
        });
        ModalOutcome { close: close_modal || !open, step: step_to_apply }
    }
}
