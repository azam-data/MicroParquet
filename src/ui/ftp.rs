//! Screen module `ftp` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::pick::{choices, footer, need, settle, Pressed};
use crate::ui::window_kit as kit;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct FtpState {
    pub opn_col: String,
    pub mat_col: String,
    pub bal_col: String,
    pub rate_col: String,
    pub is_liability: bool,
    pub curve: Vec<FtpPoint>,
    pub interpolation: FtpInterpolation,
    /// Where the curve comes from (Phase 4 V4).
    pub curve_source: CurveSource,
    pub fixed_date: String,
    pub use_earliest: bool,
    /// The currency of the curves the step reads (default BDT).
    pub currency: String,
    /// The curves of `portable_data/curves`, read when the dialog opens.
    pub store: micro_parquet::curves::CurveStore,
}

/// The three ways an FTP step gets its curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveSource {
    /// The points typed in the dialog.
    Typed,
    /// The curve of the store on or before one date.
    FixedDate,
    /// Each deal's own curve, by its open date.
    Origination,
}

impl FtpState {
    pub fn curve_mode(&self) -> FtpCurveMode {
        match self.curve_source {
            CurveSource::Typed => FtpCurveMode::Inline,
            CurveSource::FixedDate => FtpCurveMode::FixedDate { date: self.fixed_date.trim().to_string() },
            CurveSource::Origination => FtpCurveMode::OriginationDate { use_earliest_for_older: self.use_earliest },
        }
    }

    pub fn set_curve_mode(&mut self, mode: &FtpCurveMode) {
        match mode {
            FtpCurveMode::Inline => self.curve_source = CurveSource::Typed,
            FtpCurveMode::FixedDate { date } => {
                self.curve_source = CurveSource::FixedDate;
                self.fixed_date = date.clone();
            }
            FtpCurveMode::OriginationDate { use_earliest_for_older } => {
                self.curve_source = CurveSource::Origination;
                self.use_earliest = *use_earliest_for_older;
            }
        }
    }

    /// True when the curve folder holds any curve file (readable or not).
    pub fn has_curve_files(&self) -> bool {
        !self.store.curves.is_empty() || !self.store.problems.is_empty()
    }

    /// The dialog of a new step opens on the stored curves when there are curve files, else on the ad-hoc curve.
    pub fn choose_default_source(&mut self) {
        self.curve_source = if self.has_curve_files() { CurveSource::Origination } else { CurveSource::Typed };
    }

    /// Reads the curve folder again.
    pub fn reload_store(&mut self) {
        self.store = micro_parquet::curves::CurveStore::load(&micro_parquet::curves::curves_dir());
    }
}

impl Default for FtpState {
    fn default() -> Self {
        Self {
            opn_col: "Opndat".to_string(),
            mat_col: "Matdat".to_string(),
            bal_col: "Balance".to_string(),
            rate_col: "Int Rate".to_string(),
            is_liability: true,
            curve: default_bd_ftp_curve(),
            interpolation: FtpInterpolation::Linear,
            curve_source: CurveSource::Typed,
            fixed_date: String::new(),
            use_earliest: false,
            currency: micro_parquet::models::default_ftp_currency(),
            store: micro_parquet::curves::CurveStore::default(),
        }
    }
}

impl MicroParquetApp {
    fn ftp_step(&self, cols: &[String]) -> Result<TransformStep, String> {
        let s = &self.ftp;
        need(cols, &[("open date", &s.opn_col), ("maturity date", &s.mat_col), ("balance", &s.bal_col), ("interest rate", &s.rate_col)])?;
        if let Some(p) = self.ftp_curve_problem() {
            return Err(p);
        }
        self.tool_step(&ActiveToolModal::FtpCurveMap).ok_or_else(|| "Choose the columns first.".to_string())
    }

    pub(crate) fn render_ftp_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        let mut open_curves = false;
        if self.editing.is_none() {
            let s = &mut self.ftp;
            settle(&mut s.opn_col, &cols, &["opndat", "open"]);
            settle(&mut s.mat_col, &cols, &["matdat", "matur"]);
            settle(&mut s.bal_col, &cols, &["balance", "outstanding", "amount"]);
            settle(&mut s.rate_col, &cols, &["rate"]);
        }
        let made = self.ftp_step(&cols);
        let problem = made.as_ref().err().cloned();
        let view = self.live_step_first(ctx, made.clone(), &["Benchmark_FTP_Rate", "FTP_Spread_Pct", "Annual_FTP_Margin_BDT"]);
        theme::modal("FTP yield curve mapper").large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            let s = &mut self.ftp;
            d.split(
                None,
                true,
                |ui| {
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "ftp_opn", "Open date", &mut s.opn_col, &cols, None);
                        kit::column_box(&mut c[1], "ftp_mat", "Maturity date", &mut s.mat_col, &cols, None);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "ftp_bal", "Balance", &mut s.bal_col, &cols, None);
                        kit::column_box(&mut c[1], "ftp_rt", "Interest rate", &mut s.rate_col, &cols, None);
                    });
                    kit::gap(ui);
                    choices(ui, "The rows are", &mut s.is_liability, &[(true, "Deposits and borrowings"), (false, "Loans and investments")]);
                    kit::note(ui, if s.is_liability { "Spread = FTP rate \u{2212} account rate." } else { "Spread = account rate \u{2212} FTP rate." });
                    kit::gap(ui);
                    choices(ui, "Yield curve", &mut s.curve_source, &[(CurveSource::Origination, "Of each deal's open date"), (CurveSource::FixedDate, "Of one date"), (CurveSource::Typed, "Typed here")]);
                    if s.curve_source == CurveSource::Typed {
                        kit::gap(ui);
                        kit::side_by_side(ui, 2, |c| {
                            kit::label(&mut c[0], "Tenor (days)");
                            kit::label(&mut c[1], "FTP rate (%)");
                        });
                        for pt in &mut s.curve {
                            kit::side_by_side(ui, 2, |c| {
                                let size = egui::vec2(c[0].available_width(), theme::CONTROL_H);
                                c[0].add_sized(size, egui::DragValue::new(&mut pt.tenor_days));
                                c[1].add_sized(size, egui::DragValue::new(&mut pt.ftp_rate).speed(0.05)); // not a size: drag speed
                            });
                        }
                        kit::note(ui, "Before the first point its rate is used, after the last point the last rate. FTP_Method says which rule each row used.");
                    } else {
                        let st = &s.store;
                        kit::note(
                            ui,
                            match (st.curves.first(), st.curves.last()) {
                                (Some(a), Some(b)) => format!("{} curve(s) in portable_data/curves, dated {} to {}. FTP_Curve_Date says which one priced each deal.", st.curves.len(), a.date, b.date),
                                _ => "There are no curves in portable_data/curves yet.".to_string(),
                            },
                        );
                        open_curves = theme::xs_button(ui, "Yield curves\u{2026}").clicked();
                        kit::gap(ui);
                        kit::side_by_side(ui, 2, |c| {
                            kit::mono_box(&mut c[0], "Currency", &mut s.currency);
                            if s.curve_source == CurveSource::FixedDate {
                                kit::mono_box(&mut c[1], "Curve on or before (YYYY-MM-DD)", &mut s.fixed_date);
                            }
                        });
                        if s.curve_source == CurveSource::Origination {
                            kit::gap(ui);
                            crate::ui::kit::controls::checkbox(ui, &mut s.use_earliest, "Use the earliest curve for older deals");
                        }
                    }
                    kit::gap(ui);
                    let between = [FtpInterpolation::Linear, FtpInterpolation::NextPointUp].map(|m| (m, m.label().to_string()));
                    kit::choice_box(ui, "ftp_between", "Rate between two points of the curve", &mut s.interpolation, &between);
                },
                |ui| view.show(ui),
            );
            pressed = footer(d, kit::words::UNDO, "Add FTP rates", problem.as_deref(), None);
        });
        if open_curves {
            self.open_yield_curves();
        }
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: if pressed.main { made.ok().map(|s| (s, false)) } else { None } }
    }

    /// What is wrong with the curve choice, or `None`: a fixed date that is not a date or that no
    /// curve is dated before, or an empty store.
    pub(crate) fn ftp_curve_problem(&self) -> Option<String> {
        let f = &self.ftp;
        match f.curve_source {
            CurveSource::Typed => None,
            CurveSource::Origination => {
                if let Some((file, reason)) = f.store.problems.first() {
                    return Some(format!("The curve file {} cannot be used: {}", file, reason));
                }
                if f.store.curves.is_empty() {
                    Some("There are no curves yet. Add one in Yield curves, or type the curve.".to_string())
                } else {
                    f.store.for_currency(&f.currency).err().map(|e| format!("{:#}", e))
                }
            }
            CurveSource::FixedDate => {
                if let Some((file, reason)) = f.store.problems.first() {
                    return Some(format!("The curve file {} cannot be used: {}", file, reason));
                }
                let Ok(d) = chrono::NaiveDate::parse_from_str(f.fixed_date.trim(), "%Y-%m-%d") else {
                    return Some("Type the curve date as YYYY-MM-DD (for example 2026-06-30).".to_string());
                };
                let used = match f.store.for_currency(&f.currency) {
                    Ok((used, _)) => used,
                    Err(e) => return Some(format!("{:#}", e)),
                };
                match used.iter().rev().find(|c| c.date <= d) {
                    Some(_) => None,
                    None => Some(format!("No {} curve is dated on or before {}. Add one in Yield curves.", f.currency.trim().to_uppercase(), d)),
                }
            }
        }
    }
}
