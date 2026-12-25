//! Screen module `provision` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::pick::{footer, need, need_date, settle, settle_optional, Pressed};
use crate::ui::window_kit as kit;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct ProvisionState {
    pub bal_col: String,
    pub cl_col: String,
    pub seg_col: String,
    pub susp_col: String,
    pub sec_col: String,
    pub coll_type_col: String,
    pub cutoff: String,
}

impl Default for ProvisionState {
    fn default() -> Self {
        Self {
            bal_col: "Balance".to_string(),
            cl_col: "CL_Status".to_string(),
            seg_col: "Sector".to_string(),
            susp_col: String::new(),
            sec_col: String::new(),
            coll_type_col: String::new(),
            cutoff: String::new(),
        }
    }
}

impl MicroParquetApp {
    fn provision_step(&self, cols: &[String]) -> Result<TransformStep, String> {
        let s = &self.provision;
        need(cols, &[("outstanding balance", &s.bal_col), ("CL status", &s.cl_col)])?;
        if !s.cutoff.trim().is_empty() {
            need_date(&s.cutoff)?;
        }
        self.tool_step(&ActiveToolModal::LoanProvision).ok_or_else(|| "Choose the columns first.".to_string())
    }

    pub(crate) fn render_provision_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        if self.editing.is_none() {
            let s = &mut self.provision;
            settle(&mut s.bal_col, &cols, &["balance", "outstanding", "amount"]);
            settle(&mut s.cl_col, &cols, &["cl_final", "cl_status", "classif", "cl status"]);
            for c in [&mut s.seg_col, &mut s.susp_col, &mut s.sec_col, &mut s.coll_type_col] {
                settle_optional(c, &cols);
            }
        }
        let made = self.provision_step(&cols);
        let problem = made.as_ref().err().cloned();
        let view = self.live_step_first(ctx, made.clone(), &["Required_Provision_BDT", "Statutory_Prov_Rate_Pct", "Base_For_Provision_BDT", "CL_Grade"]);
        theme::modal("Loan provision and BFP").large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            let s = &mut self.provision;
            d.split(
                None,
                true,
                |ui| {
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "ln_bal", "Outstanding balance", &mut s.bal_col, &cols, None);
                        kit::column_box(&mut c[1], "ln_cl", "CL status (UC, SMA, SS, DF, BL)", &mut s.cl_col, &cols, None);
                    });
                    kit::gap(ui);
                    let none = Some(kit::words::NONE);
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "ln_seg", "Segment or sector (optional)", &mut s.seg_col, &cols, none);
                        kit::column_box(&mut c[1], "ln_susp", "Interest suspense (optional)", &mut s.susp_col, &cols, none);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "ln_sec", "Eligible security (optional)", &mut s.sec_col, &cols, none);
                        kit::column_box(&mut c[1], "ln_coll", "Collateral type (optional)", &mut s.coll_type_col, &cols, none);
                    });
                    kit::gap(ui);
                    kit::mono_box(ui, "Cutoff date (YYYY-MM-DD, blank = today)", &mut s.cutoff);
                    kit::gap(ui);
                    kit::note(ui, "BFP = the base for provision. Rates, CL codes and segments come from cl_code_map.json, segment_map.json and provision_rules.json in portable_data.");
                },
                |ui| view.show(ui),
            );
            pressed = footer(d, kit::words::UNDO, "Calculate provision", problem.as_deref(), None);
        });
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: if pressed.main { made.ok().map(|s| (s, false)) } else { None } }
    }
}
