//! Screen module `duration` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::pick::{footer, need, need_date, settle, Pressed};
use crate::ui::rate_shock::SIDE_NOTE;
use crate::ui::window_kit as kit;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct DurationState {
    pub bal_col: String,
    pub rate_col: String,
    pub mat_col: String,
    pub freq: usize,
    pub shock_bps: f64,
    pub sight_yrs: f64,
}

impl Default for DurationState {
    fn default() -> Self {
        Self {
            bal_col: "Balance".to_string(),
            rate_col: "Int Rate".to_string(),
            mat_col: "Matdat".to_string(),
            freq: 4,
            shock_bps: 200.0, // not a size: a rate or a drag speed
            sight_yrs: 0.0833, // not a size: a rate or a drag speed
        }
    }
}

impl MicroParquetApp {
    fn duration_step(&self, cols: &[String]) -> Result<TransformStep, String> {
        let s = &self.duration;
        need(cols, &[("balance", &s.bal_col), ("rate", &s.rate_col), ("maturity date", &s.mat_col)])?;
        need_date(&self.buckets.cutoff)?;
        self.tool_step(&ActiveToolModal::DurationAnalysis).ok_or_else(|| "Choose the columns first.".to_string())
    }

    pub(crate) fn render_duration_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        if self.editing.is_none() {
            settle(&mut self.duration.bal_col, &cols, &["balance", "outstanding", "amount"]);
            settle(&mut self.duration.rate_col, &cols, &["rate", "yield"]);
            settle(&mut self.duration.mat_col, &cols, &["matdat", "matur"]);
        }
        let made = self.duration_step(&cols);
        let problem = made.as_ref().err().cloned();
        let view = self.live_step_first(ctx, made.clone(), &["Delta_EVE_Impact_BDT", "DV01_BPV_BDT", "Modified_Duration"]);
        theme::modal("Duration, DV01 and \u{394}EVE").large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            let s = &mut self.duration;
            let (cutoff, side) = (&mut self.buckets.cutoff, &mut self.shock.side_col);
            d.split(
                None,
                true,
                |ui| {
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "dur_bal", "Balance", &mut s.bal_col, &cols, None);
                        kit::column_box(&mut c[1], "dur_rt", "Interest rate or yield (%)", &mut s.rate_col, &cols, None);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "dur_mat", "Maturity date", &mut s.mat_col, &cols, None);
                        kit::mono_box(&mut c[1], "Cutoff date (YYYY-MM-DD)", cutoff);
                    });
                    kit::gap(ui);
                    let per_year = [(1, "Once a year"), (2, "Twice a year"), (4, "Every quarter"), (12, "Every month")].map(|(n, t)| (n, t.to_string()));
                    let mut options = per_year.to_vec();
                    if !options.iter().any(|(n, _)| *n == s.freq) {
                        options.push((s.freq, format!("{} times a year", s.freq)));
                    }
                    kit::side_by_side(ui, 3, |c| {
                        kit::choice_box(&mut c[0], "dur_freq", "Interest is paid", &mut s.freq, &options);
                        kit::number_box(&mut c[1], "Rate shock", &mut s.shock_bps, f64::MIN..=f64::MAX, 10.0, " bp"); // not a size: drag speed
                        kit::number_box(&mut c[2], "Blank maturity counts as", &mut s.sight_yrs, f64::MIN..=f64::MAX, 0.05, " years"); // not a size: drag speed
                    });
                    kit::gap(ui);
                    kit::column_box(ui, "dur_side", "Asset or liability", side, &cols, Some("(none: every row is an asset)"));
                    kit::note(ui, SIDE_NOTE);
                    kit::gap(ui);
                    kit::note(ui, "Adds the years to maturity, Macaulay and modified duration, DV01 and the \u{394}EVE of the shock for every row.");
                },
                |ui| view.show(ui),
            );
            pressed = footer(d, kit::words::UNDO, "Add duration columns", problem.as_deref(), None);
        });
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: if pressed.main { made.ok().map(|s| (s, false)) } else { None } }
    }
}
