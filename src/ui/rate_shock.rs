//! Screen module `rate_shock` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::pick::{footer, need, need_date, settle, settle_optional, Pressed};
use crate::ui::window_kit as kit;

/// How a column of sides is read, said under its box.
pub(crate) const SIDE_NOTE: &str = "A or ASSET is an asset; L, LIABILITY, DEPOSIT or BORROWING a liability.";

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct ShockState {
    pub side_col: String,
    pub side_cols_seen: Vec<String>,
    pub bal_col: String,
    pub rate_col: String,
    pub mat_col: String,
    pub bps: f64,
    /// Empty: no repricing date (the maturity is used).
    pub reprice_col: String,
    /// The beta file chosen (a name in `portable_data/betas`); empty: no betas.
    pub beta_file: String,
    pub product_col: String,
    pub use_floor: bool,
    /// The floor of the shocked rate, in percent.
    pub floor_pct: f64,
    /// The beta files that exist, read when the dialog opens.
    pub beta_files: Vec<String>,
}

impl ShockState {
    fn given(s: &str) -> Option<String> {
        let t = s.trim();
        if t.is_empty() {
            None
        } else {
            Some(t.to_string())
        }
    }
    pub fn reprice_choice(&self) -> Option<String> {
        Self::given(&self.reprice_col)
    }
    pub fn beta_choice(&self) -> Option<String> {
        Self::given(&self.beta_file)
    }
    pub fn product_choice(&self) -> Option<String> {
        if self.beta_choice().is_some() {
            Self::given(&self.product_col)
        } else {
            None
        }
    }
    pub fn floor_choice(&self) -> Option<f64> {
        self.use_floor.then_some(self.floor_pct)
    }
    pub fn reload_beta_files(&mut self) {
        self.beta_files = micro_parquet::betas::list_beta_files(&micro_parquet::betas::betas_dir());
    }
}

impl Default for ShockState {
    fn default() -> Self {
        Self {
            side_col: String::new(),
            side_cols_seen: Vec::new(),
            bal_col: "Balance".to_string(),
            rate_col: "Int Rate".to_string(),
            mat_col: "Matdat".to_string(),
            bps: 100.0, // not a size: basis points or a drag speed
            reprice_col: String::new(),
            beta_file: String::new(),
            product_col: String::new(),
            use_floor: false,
            floor_pct: 0.0,
            beta_files: Vec::new(),
        }
    }
}

/// Default for the asset/liability side picker: the first column with a "side" or "direction"
/// name token. "type" is not used: Account_Type or Collateral_Type are not sides.
pub(crate) fn default_side_column(cols: &[String]) -> String {
    cols.iter()
        .find(|c| {
            micro_parquet::models::column_name_tokens(c)
                .iter()
                .any(|t| t == "side" || t == "direction")
        })
        .cloned()
        .unwrap_or_default()
}

impl MicroParquetApp {
    fn rate_shock_step(&self, cols: &[String]) -> Result<TransformStep, String> {
        let s = &self.shock;
        need(cols, &[("balance", &s.bal_col), ("interest rate", &s.rate_col), ("maturity date", &s.mat_col)])?;
        need_date(&self.buckets.cutoff)?;
        if s.beta_choice().is_some() {
            need(cols, &[("product", &s.product_col)])?;
        }
        self.tool_step(&ActiveToolModal::RateShockSim).ok_or_else(|| "Choose the columns first.".to_string())
    }

    pub(crate) fn render_rate_shock_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        if self.editing.is_none() {
            let s = &mut self.shock;
            settle(&mut s.bal_col, &cols, &["balance", "outstanding", "amount"]);
            settle(&mut s.rate_col, &cols, &["rate"]);
            settle(&mut s.mat_col, &cols, &["matdat", "matur"]);
            settle_optional(&mut s.reprice_col, &cols);
            settle_optional(&mut s.product_col, &cols);
        }
        let made = self.rate_shock_step(&cols);
        let problem = made.as_ref().err().cloned();
        let view = self.live_step_first(ctx, made.clone(), &["NII_Impact_BDT"]);
        // a step that is being edited stays a step: the summary is a tab of its own
        let summary = self.editing.is_none().then_some(("Repricing gap summary", problem.as_deref()));
        theme::modal("Rate shock / \u{394}NII").large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            let s = &mut self.shock;
            let cutoff = &mut self.buckets.cutoff;
            d.split(
                None,
                true,
                |ui| {
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "shk_bal", "Balance", &mut s.bal_col, &cols, None);
                        kit::column_box(&mut c[1], "shk_rt", "Interest rate", &mut s.rate_col, &cols, None);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "shk_mat", "Maturity date", &mut s.mat_col, &cols, None);
                        kit::mono_box(&mut c[1], "Cutoff date (YYYY-MM-DD)", cutoff);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        kit::number_box(&mut c[0], "Rate shock (+100, \u{2212}150)", &mut s.bps, f64::MIN..=f64::MAX, 5.0, " bp"); // not a size: drag speed
                        kit::column_box(&mut c[1], "shk_side", "Asset or liability", &mut s.side_col, &cols, Some("(none: every row is an asset)"));
                    });
                    kit::note(ui, SIDE_NOTE);
                    kit::gap(ui);
                    kit::column_box(ui, "shk_rep", "Repricing date (optional)", &mut s.reprice_col, &cols, Some("(none: use the maturity)"));
                    kit::note(ui, "A deal reprices on the earlier of this date and its maturity.");
                    kit::gap(ui);
                    let files: Vec<(String, String)> = std::iter::once((String::new(), "(none: every product 100%)".to_string())).chain(s.beta_files.iter().map(|f| (f.clone(), f.clone()))).collect();
                    kit::side_by_side(ui, 2, |c| {
                        kit::choice_box(&mut c[0], "shk_beta", "Pass-through (beta file)", &mut s.beta_file, &files);
                        c[1].add_enabled_ui(!s.beta_file.is_empty(), |ui| kit::column_box(ui, "shk_prod", "Product", &mut s.product_col, &cols, None));
                    });
                    kit::note(ui, "Files are in portable_data/betas; a product that is not in the file passes 100%.");
                    kit::gap(ui);
                    crate::ui::kit::controls::checkbox(ui, &mut s.use_floor, "Floor the shocked rate");
                    if s.use_floor {
                        kit::number_box(ui, "A fall in the rate stops at", &mut s.floor_pct, f64::MIN..=f64::MAX, 0.05, " %"); // not a size: drag speed
                    }
                    kit::gap(ui);
                    kit::note(ui, "The change in net interest income over one year. NII_Impact_BDT is + for assets and \u{2212} for liabilities; Shocked_Annual_Int is the income or expense after the shock, without a sign.");
                },
                |ui| view.show(ui),
            );
            pressed = footer(d, kit::words::NEW_TAB, "Run rate shock", problem.as_deref(), summary);
        });
        let summary_opened = pressed.other && self.open_repricing_gap_tab();
        ModalOutcome { close: pressed.main || pressed.cancel || summary_opened || !open, step: if pressed.main { made.ok().map(|s| (s, true)) } else { None } }
    }

    /// The step the dialog would make, as the settings of the repricing-gap tab.
    pub(crate) fn rate_shock_spec(&self) -> Option<micro_parquet::banking::RateShockSpec> {
        match self.tool_step(&ActiveToolModal::RateShockSim)? {
            TransformStep::RateShockSim { bal_col, rate_col, mat_col, cutoff_date, shock_bps, side_col, reprice_col, beta_file, product_col, floor_pct } => {
                Some(micro_parquet::banking::RateShockSpec { bal_col, rate_col, mat_col, cutoff_date, shock_bps, side_col, reprice_col, beta_file, product_col, floor_pct })
            }
            _ => None,
        }
    }

    /// Opens the repricing-gap summary of the active tab (its steps that run) for these settings.
    pub(crate) fn open_repricing_gap_tab(&mut self) -> bool {
        let Some(spec) = self.rate_shock_spec() else {
            return false;
        };
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return false;
        };
        let exec = tab.exec_steps.min(tab.steps.len());
        let title = format!("Repricing gap ({})", tab.title);
        let source = TabSource::RepricingGap { source: Box::new(tab.source.clone()), steps: tab.steps[..exec].to_vec(), spec };
        self.create_tab_from_source_with(title, source, Vec::new(), HashMap::new(), None);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_picker_default_ignores_type() {
        let cols = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(default_side_column(&cols(&["Account_Type", "Balance", "AL_Side"])), "AL_Side");
        assert_eq!(default_side_column(&cols(&["Collateral_Type", "Balance"])), "");
        assert_eq!(default_side_column(&cols(&["Direction", "Side"])), "Direction");
        assert_eq!(default_side_column(&cols(&["BalanceSide"])), "BalanceSide");
    }
}
