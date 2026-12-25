//! Screen module `reconcile` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::pick::{common_columns, footer, need, settle, settle_optional, Pressed};
use crate::ui::window_kit as kit;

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
    /// Opens the window with the open tab as the current period and the one before it as the previous.
    pub(crate) fn open_reconcile(&mut self) {
        let last = self.tabs.len().saturating_sub(1);
        self.recon.curr_tab = self.active_tab.min(last);
        self.recon.prev_tab = if self.recon.curr_tab > 0 { self.recon.curr_tab - 1 } else { 1.min(last) };
        self.active_tool = ActiveToolModal::ReconcilePeriods;
    }

    /// The tab the window would open (its name, its source, and whether it has a rate), or the first thing that is missing.
    fn reconcile_source(&self, common: &[String]) -> Result<(String, TabSource, bool), String> {
        let s = &self.recon;
        if self.tabs.len() < 2 {
            return Err("Open the previous and the current period in two tabs first.".to_string());
        }
        let (Some(p), Some(c)) = (self.tabs.get(s.prev_tab), self.tabs.get(s.curr_tab)) else {
            return Err("One of the two tabs is not open any more. Choose both again.".to_string());
        };
        if s.prev_tab == s.curr_tab {
            return Err("Choose two different tabs: the previous period and the current one.".to_string());
        }
        need(common, &[("key", &s.key_col), ("balance", &s.bal_col)])?;
        let given = |c: &String| (!c.trim().is_empty()).then(|| c.trim().to_string());
        let rate_col = given(&s.rate_col);
        let has_rate = rate_col.is_some();
        let source = TabSource::PeriodReconcile {
            prev_source: Box::new(p.source.clone()),
            prev_steps: p.steps.clone(),
            curr_source: Box::new(c.source.clone()),
            curr_steps: c.steps.clone(),
            key_col: s.key_col.trim().to_string(),
            bal_col: s.bal_col.trim().to_string(),
            rate_col,
            cl_status_col: given(&s.cl_col),
        };
        Ok((format!("Reconcile({} vs {})", p.title, c.title), source, has_rate))
    }

    pub(crate) fn render_reconcile_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        let mut boxes = Vec::new();
        let titles: Vec<(usize, String)> = self.tabs.iter().enumerate().map(|(i, t)| (i, t.title.clone())).collect();
        let common = common_columns(&self.tabs, self.recon.prev_tab, self.recon.curr_tab);
        settle(&mut self.recon.key_col, &common, &["actnum", "account", "acc", "key"]);
        settle(&mut self.recon.bal_col, &common, &["balance", "outstanding", "amount"]);
        settle_optional(&mut self.recon.rate_col, &common);
        settle_optional(&mut self.recon.cl_col, &common);
        let made = self.reconcile_source(&common);
        let problem = made.as_ref().err().cloned();
        let view = self.live_result(ctx, made.as_ref().map(|(_, s, _)| (s.clone(), HashMap::new())).map_err(String::clone));
        theme::modal("Reconcile two files").large().open(&mut open).show(ctx, |d| {
            let s = &mut self.recon;
            d.split(
                None,
                true,
                |ui| {
                    kit::side_by_side(ui, 2, |c| {
                        boxes.push(kit::choice_box(&mut c[0], "rec_p", "Previous period", &mut s.prev_tab, &titles).rect);
                        boxes.push(kit::choice_box(&mut c[1], "rec_c", "Current period", &mut s.curr_tab, &titles).rect);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        boxes.push(kit::column_box(&mut c[0], "rec_key", "Key (the account number)", &mut s.key_col, &common, None).rect);
                        boxes.push(kit::column_box(&mut c[1], "rec_bal", "Balance", &mut s.bal_col, &common, None).rect);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        boxes.push(kit::column_box(&mut c[0], "rec_rate", "Interest rate (optional)", &mut s.rate_col, &common, Some(kit::words::NONE)).rect);
                        boxes.push(kit::column_box(&mut c[1], "rec_cl", "Loan CL status (optional)", &mut s.cl_col, &common, Some(kit::words::NONE)).rect);
                    });
                    kit::gap(ui);
                    kit::note(ui, "Only columns that both tabs have are listed.");
                },
                |ui| view.show_with(ui, |r| format!("{} rows", kit::number(r.rows_after))),
            );
            pressed = footer(d, kit::words::NEW_TAB, "Reconcile", problem.as_deref(), None);
        });
        self.recon.boxes = boxes;
        if pressed.main {
            if let Ok((title, source, has_rate)) = made {
                self.create_tab_from_source_with(title, source, Vec::new(), HashMap::new(), Some(has_rate));
            }
        }
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: None }
    }
}
