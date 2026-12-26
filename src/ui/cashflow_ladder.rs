//! The IRRBB cash-flow ladder dialog (Phase 5 R1): choose the tabs that hold assets and liabilities,
//! say which column holds what, pick the cutoff date, the cash-flow mode and an optional
//! behaviour profile, and build the ladder (19 buckets by currency) in a new tab.
//!
//! The lines (one per tab) are shared with the IRRBB six-scenario dialog (R3).

use crate::ui::gap_ladder::RoleChoice;
use crate::ui::prelude::*;
use crate::ui::pick::{file_box, footer, notes, table_card, Pressed};
use crate::ui::window_kit as kit;
use micro_parquet::banking::GapRole;
use micro_parquet::behaviour::{list_behaviour_files, load_behaviour, BehaviourFile};
use micro_parquet::cashflow::{CashFlowMode, CfInputSpec, Frequency, RateType, Repayment, Scenario};

/// One tab of an IRRBB tool: which column holds which role. An empty text is "none".
#[derive(Clone, Debug)]
pub struct CfLine {
    pub tab: usize,
    pub role: RoleChoice,
    pub side_col: String,
    pub principal_col: String,
    pub maturity_col: String,
    pub rate_col: String,
    pub reprice_col: String,
    pub rate_type_col: String,
    pub default_rate_type: RateType,
    pub repay_col: String,
    pub default_repayment: Repayment,
    pub freq_col: String,
    pub default_frequency: Frequency,
    pub product_col: String,
    pub currency_col: String,
    pub default_currency: String,
}

fn guess(columns: &[String], words: &[&str]) -> String {
    columns.iter().find(|c| words.iter().any(|w| c.to_lowercase().contains(w))).cloned().unwrap_or_default()
}

impl CfLine {
    /// A line for tab `tab` with columns, the columns guessed from their names.
    pub fn for_columns(tab: usize, cols: &[String]) -> CfLine {
        let side = guess(cols, &["side", "direction", "al_type", "asset_liab"]);
        CfLine {
            tab,
            role: if side.is_empty() { RoleChoice::Asset } else { RoleChoice::Side },
            side_col: side,
            principal_col: guess(cols, &["balance", "outstanding", "amount"]),
            maturity_col: guess(cols, &["matdat", "maturity", "mat_date"]),
            rate_col: guess(cols, &["rate", "roi", "interest"]),
            reprice_col: guess(cols, &["reprice", "repricing", "reset"]),
            rate_type_col: guess(cols, &["rate_type", "ratetype", "fixed_float", "fix_flt"]),
            default_rate_type: RateType::Fixed,
            repay_col: guess(cols, &["repay", "amortis", "amortiz"]),
            default_repayment: Repayment::Bullet,
            freq_col: guess(cols, &["freq", "installment_type", "instalment_type"]),
            default_frequency: Frequency::AtMaturity,
            product_col: guess(cols, &["product", "scheme", "prod_code"]),
            currency_col: guess(cols, &["currency", "ccy", "curr"]),
            default_currency: "BDT".to_string(),
        }
    }

    /// The line of a saved run: the columns of `spec` on tab `tab` (the reverse of [`CfLine::spec`]).
    pub fn from_spec(tab: usize, s: &CfInputSpec) -> CfLine {
        let (role, side_col) = match &s.role {
            GapRole::Asset => (RoleChoice::Asset, String::new()),
            GapRole::Liability => (RoleChoice::Liability, String::new()),
            GapRole::Side(c) => (RoleChoice::Side, c.clone()),
        };
        let o = |c: &Option<String>| c.clone().unwrap_or_default();
        CfLine {
            tab,
            role,
            side_col,
            principal_col: s.principal_col.clone(),
            maturity_col: s.maturity_col.clone(),
            rate_col: o(&s.rate_col),
            reprice_col: o(&s.reprice_col),
            rate_type_col: o(&s.rate_type_col),
            default_rate_type: s.default_rate_type,
            repay_col: o(&s.repay_col),
            default_repayment: s.default_repayment,
            freq_col: o(&s.freq_col),
            default_frequency: s.default_frequency,
            product_col: o(&s.product_col),
            currency_col: o(&s.currency_col),
            default_currency: s.default_currency.clone(),
        }
    }

    /// The columns of a tab as the IRRBB tools read them, or the first thing that is missing.
    pub fn spec(&self, tab_title: &str, cols: &[String], n: usize) -> Result<CfInputSpec, String> {
        let has = |c: &String| !c.trim().is_empty() && cols.contains(c);
        let opt = |c: &String| -> Result<Option<String>, String> {
            if c.trim().is_empty() {
                Ok(None)
            } else if cols.contains(c) {
                Ok(Some(c.clone()))
            } else {
                Err(format!("Line {} ({}): the column '{}' is not in the tab any more. Choose it again.", n, tab_title, c))
            }
        };
        let mut need: Vec<(&str, &String)> = vec![("outstanding amount", &self.principal_col), ("maturity date", &self.maturity_col)];
        if self.role == RoleChoice::Side {
            need.push(("side", &self.side_col));
        }
        for (what, c) in need {
            if !has(c) {
                return Err(format!("Line {} ({}): choose the {} column.", n, tab_title, what));
            }
        }
        if self.default_currency.trim().is_empty() && self.currency_col.trim().is_empty() {
            return Err(format!("Line {} ({}): type the currency (for example BDT) or choose a currency column.", n, tab_title));
        }
        Ok(CfInputSpec {
            role: match self.role {
                RoleChoice::Asset => GapRole::Asset,
                RoleChoice::Liability => GapRole::Liability,
                RoleChoice::Side => GapRole::Side(self.side_col.clone()),
            },
            principal_col: self.principal_col.clone(),
            rate_col: opt(&self.rate_col)?,
            rate_type_col: opt(&self.rate_type_col)?,
            default_rate_type: self.default_rate_type,
            maturity_col: self.maturity_col.clone(),
            reprice_col: opt(&self.reprice_col)?,
            repay_col: opt(&self.repay_col)?,
            default_repayment: self.default_repayment,
            freq_col: opt(&self.freq_col)?,
            default_frequency: self.default_frequency,
            product_col: opt(&self.product_col)?,
            currency_col: opt(&self.currency_col)?,
            default_currency: self.default_currency.trim().to_uppercase(),
        })
    }
}

/// What the lines drew, for the render tests.
#[derive(Clone, Debug)]
pub struct CfLineRects {
    /// The card of each line.
    pub cards: Vec<egui::Rect>,
    /// (line, control name, rect).
    pub controls: Vec<(usize, String, egui::Rect)>,
    pub add_button: egui::Rect,
}

impl Default for CfLineRects {
    fn default() -> Self {
        Self { cards: Vec::new(), controls: Vec::new(), add_button: egui::Rect::NOTHING }
    }
}

/// The tabs a line can point at: their titles and columns.
pub struct CfTabs<'a> {
    pub titles: &'a [String],
    pub columns: &'a [Vec<String>],
}

/// Draws the lines (one card per tab).
pub fn cf_lines_ui(ui: &mut egui::Ui, lines: &mut Vec<CfLine>, tabs: &CfTabs, rects: &mut CfLineRects) {
    let titles: Vec<(usize, String)> = tabs.titles.iter().cloned().enumerate().collect();
    let columns = |tab: usize| tabs.columns.get(tab).map(|c| c.as_slice()).unwrap_or(&[]);
    let mut remove: Option<usize> = None;
    for (i, line) in lines.iter_mut().enumerate() {
        let before = line.tab;
        let cols = columns(line.tab);
        let mut put = |name: &str, r: egui::Response| rects.controls.push((i, name.to_string(), r.rect));
        let id = |name: &str| format!("cf_{name}{i}");
        let none = Some(kit::words::NONE);
        let (card, x) = table_card(ui, i + 1, |ui| {
            let side = line.role == RoleChoice::Side;
            kit::side_by_side(ui, if side { 3 } else { 2 }, |c| {
                put("Tab", kit::choice_box(&mut c[0], &id("tab"), "Tab", &mut line.tab, &titles));
                let roles = [RoleChoice::Asset, RoleChoice::Liability, RoleChoice::Side].map(|r| (r, r.label().to_string()));
                put("Counts as", kit::choice_box(&mut c[1], &id("role"), "Counts as", &mut line.role, &roles));
                if let Some(ui) = c.get_mut(2) {
                    put("Side column", kit::column_box(ui, &id("side"), "Side column", &mut line.side_col, cols, None));
                }
            });
            kit::gap(ui);
            kit::side_by_side(ui, 3, |c| {
                put("Outstanding amount", kit::column_box(&mut c[0], &id("prin"), "Outstanding amount", &mut line.principal_col, cols, None));
                put("Maturity date", kit::column_box(&mut c[1], &id("mat"), "Maturity date", &mut line.maturity_col, cols, None));
                put("Rate", kit::column_box(&mut c[2], &id("rate"), "Rate (%)", &mut line.rate_col, cols, none));
            });
            kit::gap(ui);
            kit::side_by_side(ui, 2, |c| {
                put("Next repricing date", kit::column_box(&mut c[0], &id("rep"), "Next repricing date", &mut line.reprice_col, cols, none));
                put("Product code", kit::column_box(&mut c[1], &id("prod"), "Product code", &mut line.product_col, cols, none));
            });
            // a column, or one answer for every row
            kit::gap(ui);
            kit::side_by_side(ui, 2, |c| {
                put("Rate type", kit::column_box(&mut c[0], &id("rtype"), "Rate type", &mut line.rate_type_col, cols, none));
                let options = [RateType::Fixed, RateType::Floating].map(|v| (v, v.label().to_string()));
                put("Rate type default", c[1].add_enabled_ui(line.rate_type_col.is_empty(), |ui| kit::choice_box(ui, &id("rtype_def"), "No column: every row is", &mut line.default_rate_type, &options)).inner);
            });
            kit::gap(ui);
            kit::side_by_side(ui, 2, |c| {
                put("Repayment type", kit::column_box(&mut c[0], &id("repay"), "Repayment type", &mut line.repay_col, cols, none));
                let options = Repayment::ALL.map(|v| (v, v.label().to_string()));
                put("Repayment default", c[1].add_enabled_ui(line.repay_col.is_empty(), |ui| kit::choice_box(ui, &id("repay_def"), "No column: every row is", &mut line.default_repayment, &options)).inner);
            });
            kit::gap(ui);
            kit::side_by_side(ui, 2, |c| {
                put("Frequency", kit::column_box(&mut c[0], &id("freq"), "Frequency", &mut line.freq_col, cols, none));
                let options = Frequency::ALL.map(|v| (v, v.label().to_string()));
                put("Frequency default", c[1].add_enabled_ui(line.freq_col.is_empty(), |ui| kit::choice_box(ui, &id("freq_def"), "No column: every row is", &mut line.default_frequency, &options)).inner);
            });
            kit::gap(ui);
            kit::side_by_side(ui, 2, |c| {
                put("Currency", kit::column_box(&mut c[0], &id("cur"), "Currency", &mut line.currency_col, cols, none));
                put("Currency default", c[1].add_enabled_ui(line.currency_col.is_empty(), |ui| kit::mono_box(ui, "No column: every row is", &mut line.default_currency)).inner);
            });
        });
        put("Remove", x.clone());
        rects.cards.push(card);
        if x.clicked() {
            remove = Some(i);
        }
        if line.tab != before {
            // another tab: its columns are guessed again
            *line = CfLine::for_columns(line.tab, columns(line.tab));
        }
        kit::gap(ui);
    }
    if let Some(i) = remove {
        lines.remove(i);
    }
    let add = theme::xs_button(ui, "+ Add tab");
    rects.add_button = add.rect;
    if add.clicked() {
        let next = (lines.last().map(|l| l.tab + 1).unwrap_or(0)).min(tabs.titles.len().saturating_sub(1));
        let mut line = CfLine::for_columns(next, columns(next));
        if line.role != RoleChoice::Side {
            line.role = RoleChoice::Liability;
        }
        lines.push(line);
    }
}

/// What the dialog drew, for the render tests.
#[derive(Clone, Debug)]
pub struct CfLadderRects {
    pub lines: CfLineRects,
    pub settings: Vec<(String, egui::Rect)>,
    pub notes: egui::Rect,
    pub buttons: Vec<(String, egui::Rect)>,
}

impl Default for CfLadderRects {
    fn default() -> Self {
        Self { lines: CfLineRects::default(), settings: Vec::new(), notes: egui::Rect::NOTHING, buttons: Vec::new() }
    }
}

pub struct CfLadderState {
    pub lines: Vec<CfLine>,
    pub cutoff: String,
    pub mode: CashFlowMode,
    pub scenario: Scenario,
    /// "Treat blank maturity as O/N".
    pub blank_on: bool,
    /// The behaviour files in `portable_data/behaviour`, newest first.
    pub behaviour_files: Vec<String>,
    /// The file chosen (empty = none) and what reading it gave.
    pub behaviour_sel: String,
    pub behaviour: Option<(String, Result<BehaviourFile, String>)>,
    pub rects: CfLadderRects,
}

impl Default for CfLadderState {
    fn default() -> Self {
        Self { lines: Vec::new(), cutoff: String::new(), mode: CashFlowMode::PrincipalAndInterest, scenario: Scenario::Base, blank_on: false, behaviour_files: Vec::new(), behaviour_sel: String::new(), behaviour: None, rects: CfLadderRects::default() }
    }
}

/// The last day of the month before `today`, as YYYY-MM-DD.
pub fn last_month_end(today: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let first = today.with_day(1).unwrap_or(today);
    (first - chrono::Duration::days(1)).format("%Y-%m-%d").to_string()
}

/// Reads the chosen behaviour file again when the choice changed.
pub fn refresh_behaviour(sel: &str, cache: &mut Option<(String, Result<BehaviourFile, String>)>) {
    if sel.is_empty() {
        *cache = None;
        return;
    }
    if matches!(cache, Some((n, _)) if n == sel) {
        return;
    }
    let r = load_behaviour(&micro_parquet::rules::behaviour_dir(), sel).map(|f| f.data).map_err(|e| format!("{:#}", e));
    *cache = Some((sel.to_string(), r));
}

impl MicroParquetApp {
    /// Opens the dialog with the open tab as its first line.
    pub(crate) fn open_cf_ladder(&mut self) {
        if self.cf.cutoff.trim().is_empty() {
            self.cf.cutoff = last_month_end(chrono::Local::now().date_naive());
        }
        self.cf.behaviour_files = list_behaviour_files(&micro_parquet::rules::behaviour_dir());
        if !self.cf.behaviour_sel.is_empty() && !self.cf.behaviour_files.contains(&self.cf.behaviour_sel) {
            self.cf.behaviour_sel.clear();
        }
        self.cf.behaviour = None;
        let cols = self.tabs.get(self.active_tab).map(|t| t.available_columns()).unwrap_or_default();
        self.cf.lines = vec![CfLine::for_columns(self.active_tab, &cols)];
        self.active_tool = ActiveToolModal::IrrbbLadder;
    }

    /// The tab inputs of the lines, or the first thing that is missing.
    pub(crate) fn cf_inputs(&self, lines: &[CfLine]) -> Result<Vec<CfTabInput>, String> {
        if self.tabs.is_empty() {
            return Err("Open a tab with assets or liabilities first.".to_string());
        }
        if lines.is_empty() {
            return Err("Add at least one tab (assets or liabilities).".to_string());
        }
        let mut inputs = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            let Some(tab) = self.tabs.get(l.tab) else {
                return Err(format!("Line {}: that tab no longer exists. Choose it again.", i + 1));
            };
            let spec = l.spec(&tab.title, &tab.available_columns(), i + 1)?;
            inputs.push(CfTabInput { source: tab.source.clone(), steps: tab.steps.clone(), spec });
        }
        Ok(inputs)
    }

    /// What the dialog would build, or the first thing that is missing.
    pub(crate) fn cf_ladder_source(&self) -> Result<(String, TabSource), String> {
        let g = &self.cf;
        let inputs = self.cf_inputs(&g.lines)?;
        if chrono::NaiveDate::parse_from_str(g.cutoff.trim(), "%Y-%m-%d").is_err() {
            return Err("Type the cutoff date as YYYY-MM-DD (for example 2026-10-31).".to_string());
        }
        let behaviour = match &g.behaviour {
            Some((n, Ok(f))) if *n == g.behaviour_sel => Some((n.clone(), f.clone())),
            Some((n, Err(e))) if *n == g.behaviour_sel => return Err(e.clone()),
            _ => None,
        };
        if !g.behaviour_sel.is_empty() && behaviour.is_none() {
            return Err("The behaviour profile has not been read yet.".to_string());
        }
        let title = "IRRBB cash-flow ladder".to_string();
        Ok((title, TabSource::IrrbbLadder { inputs, cutoff_date: g.cutoff.trim().to_string(), mode: g.mode, scenario: g.scenario, behaviour, blank_maturity_on: g.blank_on }))
    }

    pub(crate) fn render_cf_ladder_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        let mut rects = CfLadderRects::default();
        let sel = self.cf.behaviour_sel.clone();
        refresh_behaviour(&sel, &mut self.cf.behaviour);
        let made = self.cf_ladder_source();
        let problem = made.as_ref().err().cloned();
        let view = self.live_result(ctx, made.as_ref().map(|(_, s)| (s.clone(), HashMap::new())).map_err(String::clone));
        let titles: Vec<String> = self.tabs.iter().map(|t| t.title.clone()).collect();
        let columns: Vec<Vec<String>> = self.tabs.iter().map(|t| t.available_columns()).collect();
        let title = format!("{}  IRRBB cash-flow ladder", theme::ph::CHART_BAR);
        theme::modal(&title).large().open(&mut open).show(ctx, |d| {
            let g = &mut self.cf;
            d.split(
                None,
                true,
                |ui| {
                    if titles.is_empty() {
                        kit::strip(ui, kit::Tone::Look, "Open a tab with assets or liabilities first.");
                        return;
                    }
                    let mut put = |name: &str, r: egui::Rect| rects.settings.push((name.to_string(), r));
                    kit::side_by_side(ui, 2, |c| {
                        put("Cutoff date", kit::mono_box(&mut c[0], "Cutoff date (YYYY-MM-DD)", &mut g.cutoff).rect);
                        put("Cash-flow mode", kit::choice_box(&mut c[1], "cf_mode", "Cash flows", &mut g.mode, &[CashFlowMode::PrincipalAndInterest, CashFlowMode::PrincipalOnly].map(|m| (m, m.label().to_string()))).rect);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        put("Scenario", kit::choice_box(&mut c[0], "cf_scenario", "Scenario", &mut g.scenario, &Scenario::ALL.map(|s| (s, s.label().to_string()))).rect);
                        put("Behaviour profile", file_box(&mut c[1], "cf_behaviour", "Behaviour profile", &mut g.behaviour_sel, &g.behaviour_files).rect);
                    });
                    kit::gap(ui);
                    let r = crate::ui::kit::controls::checkbox(ui, &mut g.blank_on, "A blank maturity counts as O/N").on_hover_text("Rows with no maturity date go in O/N, principal only, and the ladder counts them. Without it a blank maturity stops the run. A non-maturity deposit of the behaviour profile needs no maturity date either way.");
                    put("Blank maturity", r.rect);
                    kit::gap(ui);
                    cf_lines_ui(ui, &mut g.lines, &CfTabs { titles: &titles, columns: &columns }, &mut rects.lines);
                    kit::gap(ui);
                    rects.notes = notes(ui, &[
                        "Each row's cash flows go into the 19 buckets of the Bangladesh Bank IRRBB guideline (Table 3) by years from the cutoff (days \u{f7} 365). Assets are positive, liabilities negative. All amounts must be in one currency: there is no currency conversion.",
                        "Interest of a period is the outstanding \u{d7} rate \u{f7} payments per year; a full period is used for the first period too. A floating row has one flow, on its next repricing date. A matured liability goes to O/N; a matured asset is left out and counted in the last row.",
                        "With a behaviour profile, deposits without a maturity put their core part at the average maturity and the rest in O/N, and loans and term deposits use their prepayment (CPR) and early-redemption (TDRR) rates, scaled by the scenario.",
                    ]);
                },
                |ui| view.show_with(ui, |r| format!("{} rows", kit::number(r.rows_after))),
            );
            pressed = footer(d, kit::words::NEW_TAB, "Build cash-flow ladder", problem.as_deref(), None);
        });
        rects.buttons = pressed.rects;
        self.cf.rects = rects;
        if pressed.main {
            if let Ok((title, source)) = made {
                self.create_tab_from_source_with(title, source, Vec::new(), HashMap::new(), None);
            }
        }
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: None }
    }
}
