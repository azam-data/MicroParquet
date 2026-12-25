//! Screen module `limits` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::pick::{footer, need, settle, Pressed};
use crate::ui::window_kit as kit;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct LimitState {
    pub col: String,
    pub bal_col: String,
    pub ccf_pct: f64,
}

impl Default for LimitState {
    fn default() -> Self {
        Self {
            col: "Sanctioned_Limit".to_string(),
            bal_col: "Balance".to_string(),
            ccf_pct: 20.0, // not a size: a percentage
        }
    }
}

impl MicroParquetApp {
    pub(crate) fn render_limits_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        if self.editing.is_none() {
            settle(&mut self.limits.col, &cols, &["limit", "sanction"]);
            settle(&mut self.limits.bal_col, &cols, &["balance", "outstanding", "amount"]);
        }
        let made = need(&cols, &[("sanctioned limit", &self.limits.col), ("outstanding balance", &self.limits.bal_col)])
            .and_then(|()| self.tool_step(&ActiveToolModal::LoanLimitUtil).ok_or_else(|| "Choose the columns first.".to_string()));
        let problem = made.as_ref().err().cloned();
        let view = self.live_step(ctx, made.clone());
        theme::modal("Limit utilisation").large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            let s = &mut self.limits;
            d.split(
                None,
                true,
                |ui| {
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "lm_lim", "Sanctioned limit", &mut s.col, &cols, None);
                        kit::column_box(&mut c[1], "lm_bal", "Outstanding balance", &mut s.bal_col, &cols, None);
                    });
                    kit::gap(ui);
                    kit::number_box(ui, "Credit conversion factor of the undrawn part (CCF)", &mut s.ccf_pct, f64::MIN..=f64::MAX, 1.0, " %"); // not a size: drag speed
                    kit::gap(ui);
                    kit::note(ui, "Adds the share of the limit that is used, the amount over the limit, and the undrawn part after the CCF.");
                },
                |ui| view.show(ui),
            );
            pressed = footer(d, kit::words::UNDO, "Add limit columns", problem.as_deref(), None);
        });
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: if pressed.main { made.ok().map(|s| (s, false)) } else { None } }
    }
}
