//! Screen module `audit` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::pick::{footer, need, need_date, settle, Pressed};
use crate::ui::window_kit as kit;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct AuditState {
    pub opn_col: String,
    pub mat_col: String,
    pub cls_col: String,
    pub stat_col: String,
    pub bal_col: String,
    pub rate_col: String,
    pub key_col: String,
    pub only_exceptions: bool,
    /// Comma-separated status codes that mean active (hygiene audit).
    pub active_statuses: String,
    pub rate_min: f64,
    pub rate_max: f64,
}

impl Default for AuditState {
    fn default() -> Self {
        Self {
            opn_col: "Opndat".to_string(),
            mat_col: "Matdat".to_string(),
            cls_col: "Clsdat".to_string(),
            stat_col: "Acstat".to_string(),
            bal_col: "Balance".to_string(),
            rate_col: "Int Rate".to_string(),
            key_col: "Actnum".to_string(),
            only_exceptions: true,
            active_statuses: default_active_statuses().join(", "),
            rate_min: 0.0,
            rate_max: default_rate_max_pct(),
        }
    }
}

impl MicroParquetApp {
    fn audit_step(&self, cols: &[String]) -> Result<TransformStep, String> {
        let s = &self.audit;
        need(cols, &[("open date", &s.opn_col), ("maturity date", &s.mat_col), ("close date", &s.cls_col), ("status", &s.stat_col), ("balance", &s.bal_col), ("interest rate", &s.rate_col)])?;
        need_date(&self.buckets.cutoff)?;
        self.tool_step(&ActiveToolModal::BankingAudit).ok_or_else(|| "Choose the columns first.".to_string())
    }

    pub(crate) fn render_audit_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        if self.editing.is_none() {
            let s = &mut self.audit;
            settle(&mut s.opn_col, &cols, &["opndat", "open"]);
            settle(&mut s.mat_col, &cols, &["matdat", "matur"]);
            settle(&mut s.cls_col, &cols, &["clsdat", "clos"]);
            settle(&mut s.stat_col, &cols, &["acstat", "status"]);
            settle(&mut s.bal_col, &cols, &["balance", "outstanding", "amount"]);
            settle(&mut s.rate_col, &cols, &["rate"]);
        }
        let made = self.audit_step(&cols);
        let problem = made.as_ref().err().cloned();
        let view = self.live_step(ctx, made.clone());
        theme::modal("Dirty-data auditor").large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            let s = &mut self.audit;
            let cutoff = &mut self.buckets.cutoff;
            d.split(
                None,
                true,
                |ui| {
                    kit::side_by_side(ui, 3, |c| {
                        kit::column_box(&mut c[0], "aud_opn", "Open date", &mut s.opn_col, &cols, None);
                        kit::column_box(&mut c[1], "aud_mat", "Maturity date", &mut s.mat_col, &cols, None);
                        kit::column_box(&mut c[2], "aud_cls", "Close date", &mut s.cls_col, &cols, None);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "aud_stat", "Status", &mut s.stat_col, &cols, None);
                        kit::mono_box(&mut c[1], "Codes of an active account", &mut s.active_statuses);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "aud_bal", "Balance", &mut s.bal_col, &cols, None);
                        kit::column_box(&mut c[1], "aud_rate", "Interest rate", &mut s.rate_col, &cols, None);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 3, |c| {
                        kit::mono_box(&mut c[0], "Cutoff date (YYYY-MM-DD)", cutoff);
                        kit::number_box(&mut c[1], "Flag a rate below", &mut s.rate_min, f64::MIN..=f64::MAX, 0.1, " %"); // not a size: drag speed
                        kit::number_box(&mut c[2], "or above", &mut s.rate_max, f64::MIN..=f64::MAX, 0.1, " %"); // not a size: drag speed
                    });
                    kit::gap(ui);
                    crate::ui::kit::controls::checkbox(ui, &mut s.only_exceptions, "Keep only the rows with a problem");
                    kit::gap(ui);
                    kit::note(ui, "Audit_Exception_Flag has the first problem of a row; Audit_All_Flags lists them all. Put a comma between the codes; capitals do not matter.");
                },
                |ui| view.show(ui),
            );
            pressed = footer(d, kit::words::NEW_TAB, "Run audit", problem.as_deref(), None);
        });
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: if pressed.main { made.ok().map(|s| (s, true)) } else { None } }
    }
}
