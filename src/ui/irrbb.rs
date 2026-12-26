//! The IRRBB (six scenarios) dialog (Phase 5 R3): the tabs and their columns (as in the cash-flow
//! ladder), the cutoff date, Tier 1 capital, the curve compounding, the optional post-shock floor,
//! behaviour profile and betas, and two result tabs: "IRRBB results" and "IRRBB cash flows".

use crate::ui::cashflow_ladder::{cf_lines_ui, last_month_end, refresh_behaviour, CfLine, CfLineRects, CfTabs};
use crate::ui::prelude::*;
use crate::ui::pick::{file_box, footer, notes, sample_strip, Pressed};
use crate::ui::window_kit as kit;
use micro_parquet::behaviour::{list_behaviour_files, BehaviourFile};
use micro_parquet::betas::{betas_dir, list_beta_files, load_beta_rows};
use micro_parquet::cashflow::CashFlowMode;
use micro_parquet::curves::{curves_dir, CurveStore};
use micro_parquet::irrbb::{Compounding, IrrbbSpec};
use micro_parquet::rules::{load_shocks, RuleFile, ShockFile};

/// What the dialog drew, for the render tests.
#[derive(Clone, Debug)]
pub struct IrrbbRects {
    pub lines: CfLineRects,
    pub header: Vec<(String, egui::Rect)>,
    pub banner: egui::Rect,
    pub notes: egui::Rect,
    pub buttons: Vec<(String, egui::Rect)>,
}

impl Default for IrrbbRects {
    fn default() -> Self {
        Self { lines: CfLineRects::default(), header: Vec::new(), banner: egui::Rect::NOTHING, notes: egui::Rect::NOTHING, buttons: Vec::new() }
    }
}

pub struct IrrbbState {
    pub lines: Vec<CfLine>,
    pub cutoff: String,
    pub mode: CashFlowMode,
    /// "Treat blank maturity as O/N".
    pub blank_on: bool,
    pub tier1: String,
    pub compounding: Compounding,
    pub post_floor_on: bool,
    pub post_floor: String,
    pub nii_floor_on: bool,
    pub nii_floor: String,
    pub behaviour_files: Vec<String>,
    pub behaviour_sel: String,
    pub behaviour: Option<(String, Result<BehaviourFile, String>)>,
    pub beta_files: Vec<String>,
    pub beta_sel: String,
    /// The shock rule file in force at the cutoff date: the date it was read for and the result.
    pub shocks: Option<(String, Result<RuleFile<ShockFile>, String>)>,
    pub rects: IrrbbRects,
}

impl Default for IrrbbState {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            cutoff: String::new(),
            mode: CashFlowMode::PrincipalAndInterest,
            blank_on: false,
            tier1: String::new(),
            compounding: Compounding::Annual,
            post_floor_on: false,
            post_floor: "0".to_string(),
            nii_floor_on: false,
            nii_floor: "0".to_string(),
            behaviour_files: Vec::new(),
            behaviour_sel: String::new(),
            behaviour: None,
            beta_files: Vec::new(),
            beta_sel: String::new(),
            shocks: None,
            rects: IrrbbRects::default(),
        }
    }
}

fn parse_amount(t: &str) -> Option<f64> {
    t.trim().replace(',', "").parse::<f64>().ok().filter(|v| v.is_finite())
}

impl MicroParquetApp {
    pub(crate) fn open_irrbb(&mut self) {
        if self.irrbb.cutoff.trim().is_empty() {
            self.irrbb.cutoff = last_month_end(chrono::Local::now().date_naive());
        }
        self.irrbb.behaviour_files = list_behaviour_files(&micro_parquet::rules::behaviour_dir());
        if !self.irrbb.behaviour_files.contains(&self.irrbb.behaviour_sel) {
            self.irrbb.behaviour_sel.clear();
        }
        self.irrbb.beta_files = list_beta_files(&betas_dir());
        if !self.irrbb.beta_files.contains(&self.irrbb.beta_sel) {
            self.irrbb.beta_sel.clear();
        }
        self.irrbb.behaviour = None;
        self.irrbb.shocks = None;
        let cols = self.tabs.get(self.active_tab).map(|t| t.available_columns()).unwrap_or_default();
        self.irrbb.lines = vec![CfLine::for_columns(self.active_tab, &cols)];
        self.active_tool = ActiveToolModal::IrrbbSix;
    }

    /// Reads the shock file in force at the cutoff date again when the date changed.
    fn refresh_irrbb_shocks(&mut self) {
        let key = self.irrbb.cutoff.trim().to_string();
        if matches!(&self.irrbb.shocks, Some((k, _)) if *k == key) {
            return;
        }
        let r = match chrono::NaiveDate::parse_from_str(&key, "%Y-%m-%d") {
            Ok(d) => load_shocks(d).map_err(|e| format!("{:#}", e)),
            Err(_) => Err("Type the cutoff date as YYYY-MM-DD (for example 2026-10-31).".to_string()),
        };
        self.irrbb.shocks = Some((key, r));
    }

    /// The two tabs the dialog would build ("IRRBB results", then "IRRBB cash flows"), or the first thing that is missing.
    pub(crate) fn irrbb_sources(&self) -> Result<Vec<(String, TabSource)>, String> {
        let g = &self.irrbb;
        let inputs = self.cf_inputs(&g.lines)?;
        let cutoff = chrono::NaiveDate::parse_from_str(g.cutoff.trim(), "%Y-%m-%d").map_err(|_| "Type the cutoff date as YYYY-MM-DD (for example 2026-10-31).".to_string())?;
        let tier1 = parse_amount(&g.tier1).filter(|v| *v > 0.0).ok_or_else(|| "Type the Tier 1 capital (a number above 0, in the balances' currency): the outlier test is a percentage of it.".to_string())?;
        let shocks = match &g.shocks {
            Some((k, Ok(f))) if *k == g.cutoff.trim() => f.clone(),
            Some((k, Err(e))) if *k == g.cutoff.trim() => return Err(e.clone()),
            _ => return Err("The shock file has not been read yet.".to_string()),
        };
        let floor = |on: bool, text: &str, what: &str| -> Result<Option<f64>, String> {
            if !on {
                return Ok(None);
            }
            parse_amount(text).map(Some).ok_or_else(|| format!("Type the {} floor as a number in percent (for example 0).", what))
        };
        let post_floor = floor(g.post_floor_on, &g.post_floor, "post-shock")?;
        let nii_floor = floor(g.nii_floor_on, &g.nii_floor, "\u{394}NII rate")?;
        let behaviour = if g.behaviour_sel.is_empty() {
            None
        } else {
            match &g.behaviour {
                Some((n, Ok(f))) if *n == g.behaviour_sel => Some((n.clone(), f.clone())),
                Some((n, Err(e))) if *n == g.behaviour_sel => return Err(e.clone()),
                _ => return Err("The behaviour profile has not been read yet.".to_string()),
            }
        };
        let betas = if g.beta_sel.is_empty() { Vec::new() } else { load_beta_rows(&betas_dir(), &g.beta_sel).map_err(|e| format!("{:#}", e))? };
        let store = CurveStore::load(&curves_dir());
        let curves = store.strict().map_err(|e| format!("{:#}", e))?.to_vec();
        let spec = IrrbbSpec { cutoff, mode: g.mode, blank_maturity_on: g.blank_on, tier1, compounding: g.compounding, post_shock_floor_pct: post_floor, nii_floor_pct: nii_floor, shocks, curves, behaviour, betas, beta_file: g.beta_sel.clone() };
        let make = |view| TabSource::Irrbb { inputs: inputs.clone(), spec: Box::new(spec.clone()), view };
        Ok(vec![("IRRBB cash flows".to_string(), make(IrrbbView::CashFlows)), ("IRRBB results".to_string(), make(IrrbbView::Results))])
    }

    fn irrbb_formats() -> HashMap<String, ColumnFormatSpec> {
        let pct = ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals: 2 };
        [("Loss % of Tier 1".to_string(), pct)].into_iter().collect()
    }

    pub(crate) fn render_irrbb_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        let mut rects = IrrbbRects::default();
        self.refresh_irrbb_shocks();
        let sel = self.irrbb.behaviour_sel.clone();
        refresh_behaviour(&sel, &mut self.irrbb.behaviour);
        let made = self.irrbb_sources();
        let problem = made.as_ref().err().cloned();
        let (sample, shock_line) = match &self.irrbb.shocks {
            Some((_, Ok(f))) => {
                let sizes: Vec<String> = f.data.currencies.iter().map(|c| format!("{}: parallel {} bp, short {} bp, long {} bp", c.currency, c.parallel_bp, c.short_bp, c.long_bp)).collect();
                (f.meta.sample, format!("Shocks: {} ({}). {}. Outlier test: {}% of Tier 1.", f.meta.file, f.meta.source, sizes.join("; "), f.data.outlier_pct))
            }
            _ => (false, String::new()),
        };
        // the last tab is the one that opens in front: the results
        let results = made.as_ref().map_err(String::clone).and_then(|t| t.last().map(|(_, s)| (s.clone(), Self::irrbb_formats())).ok_or_else(|| "Nothing to work out yet.".to_string()));
        let view = self.live_result(ctx, results);
        let titles: Vec<String> = self.tabs.iter().map(|t| t.title.clone()).collect();
        let columns: Vec<Vec<String>> = self.tabs.iter().map(|t| t.available_columns()).collect();
        let title = format!("{}  IRRBB (six scenarios)", theme::ph::CHART_LINE);
        theme::modal(&title).large().open(&mut open).show(ctx, |d| {
            let g = &mut self.irrbb;
            d.split(
                None,
                true,
                |ui| {
                    if sample {
                        rects.banner = sample_strip(ui, "The shock file in use is a sample. Confirm its numbers before they go into a return.");
                    }
                    if titles.is_empty() {
                        kit::strip(ui, kit::Tone::Look, "Open a tab with assets or liabilities first.");
                        return;
                    }
                    let mut put = |name: &str, r: egui::Rect| rects.header.push((name.to_string(), r));
                    kit::side_by_side(ui, 2, |c| {
                        put("Cutoff date", kit::mono_box(&mut c[0], "Cutoff date (YYYY-MM-DD)", &mut g.cutoff).rect);
                        put("Tier 1 capital", kit::mono_box(&mut c[1], "Tier 1 capital", &mut g.tier1).rect);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        put("Cash-flow mode", kit::choice_box(&mut c[0], "irrbb_mode", "Cash flows", &mut g.mode, &[CashFlowMode::PrincipalAndInterest, CashFlowMode::PrincipalOnly].map(|m| (m, m.label().to_string()))).rect);
                        put("Compounding", kit::choice_box(&mut c[1], "irrbb_comp", "Curve rates are", &mut g.compounding, &[Compounding::Annual, Compounding::Continuous].map(|m| (m, m.label().to_string()))).rect);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        put("Behaviour profile", file_box(&mut c[0], "irrbb_behaviour", "Behaviour profile", &mut g.behaviour_sel, &g.behaviour_files).rect);
                        put("Beta file", file_box(&mut c[1], "irrbb_beta", "Beta file (for \u{394}NII)", &mut g.beta_sel, &g.beta_files).rect);
                    });
                    kit::gap(ui);
                    put("Blank maturity", crate::ui::kit::controls::checkbox(ui, &mut g.blank_on, "A blank maturity counts as O/N").rect);
                    put("Post-shock floor", crate::ui::kit::controls::checkbox(ui, &mut g.post_floor_on, "A shocked rate does not fall below a floor").rect);
                    if g.post_floor_on {
                        put("Post-shock floor value", kit::mono_box(ui, "Floor of the shocked rate (%)", &mut g.post_floor).rect);
                    }
                    put("NII floor", crate::ui::kit::controls::checkbox(ui, &mut g.nii_floor_on, "The \u{394}NII rate does not fall below a floor").rect);
                    if g.nii_floor_on {
                        put("NII floor value", kit::mono_box(ui, "Floor of the \u{394}NII rate (%)", &mut g.nii_floor).rect);
                    }
                    kit::gap(ui);
                    cf_lines_ui(ui, &mut g.lines, &CfTabs { titles: &titles, columns: &columns }, &mut rects.lines);
                    kit::gap(ui);
                    rects.notes = notes(ui, &[
                        &shock_line,
                        "Six scenarios (BB \u{a7}14.2): parallel up and down, short up and down, steepener and flattener. The EVE change is the present value of each bucket's net cash flow, discounted at its midpoint with e^(\u{2212}R\u{b7}t), after the shock less before it. R comes from the yield curve of the same currency dated on or before the cutoff, interpolated. Loss is the largest fall in EVE as a % of Tier 1; 15% or more makes the bank an outlier (BB \u{a7}13.1).",
                        "\u{394}NII uses the repricing date, the beta file and the floor of the rate shock tool, with the scenario's shock at each row's repricing time, for the year ahead. Each currency runs with its own curve and shocks; the losses of the currencies are added with no offsets (BB \u{a7}15.32). There is no currency conversion.",
                    ]);
                },
                |ui| view.show_with(ui, |r| format!("Results: {} rows", kit::number(r.rows_after))),
            );
            pressed = footer(d, "Opens two new tabs. Nothing else changes.", "Run IRRBB", problem.as_deref(), None);
        });
        rects.buttons = pressed.rects;
        self.irrbb.rects = rects;
        if pressed.main {
            for (title, source) in made.unwrap_or_default() {
                self.create_tab_from_source_with(title, source, Vec::new(), Self::irrbb_formats(), None);
            }
        }
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: None }
    }
}
