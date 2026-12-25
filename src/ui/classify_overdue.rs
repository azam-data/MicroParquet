//! Banking ▸ Loans & credit ▸ "Classify by overdue" (Phase 5 R4): the loan category, the
//! overdue-since date or days-past-due column, an optional override grade column and the cutoff
//! date make the step that adds `Overdue_Months`, `CL_Objective`, `CL_Final` and `CL_Rule_File`.

use crate::ui::prelude::*;
use crate::ui::pick::{choices, footer, guess_column, notes, DialogRects, Pressed};
use crate::ui::window_kit as kit;
use micro_parquet::overdue::load_overdue_rules;

pub const OVERDUE_TITLE: &str = "Classify by overdue (BRPD 15/2024)";

pub struct OverdueState {
    /// The category comes from a column (through loan_category_map.json) instead of one category for all rows.
    pub category_by_col: bool,
    pub category_col: String,
    pub fixed_category: String,
    /// The overdue period is a days-past-due column instead of an overdue-since date column.
    pub use_dpd: bool,
    pub since_col: String,
    pub dpd_col: String,
    pub override_on: bool,
    pub override_col: String,
    pub amount_on: bool,
    pub amount_col: String,
    pub cutoff: String,
    /// The category names of the rule file in force at the cutoff date (the date they were read for).
    pub categories: Option<(String, Result<Vec<String>, String>)>,
    pub rects: DialogRects,
}

impl Default for OverdueState {
    fn default() -> Self {
        Self {
            category_by_col: false,
            category_col: String::new(),
            fixed_category: "Continuous".to_string(),
            use_dpd: false,
            since_col: String::new(),
            dpd_col: String::new(),
            override_on: false,
            override_col: String::new(),
            amount_on: false,
            amount_col: String::new(),
            cutoff: String::new(),
            categories: None,
            rects: DialogRects::default(),
        }
    }
}

impl OverdueState {
    /// The column choices guessed from the names of a table's columns.
    pub fn guess(&mut self, cols: &[String]) {
        self.category_col = guess_column(cols, &["category", "loan_type", "facility", "loantype", "product_type"]);
        self.category_by_col = !self.category_col.is_empty();
        self.since_col = guess_column(cols, &["overdue_since", "od_since", "overdue_date", "since"]);
        self.dpd_col = guess_column(cols, &["dpd", "days_past", "overdue_days", "days_overdue"]);
        self.use_dpd = self.since_col.is_empty() && !self.dpd_col.is_empty();
        self.override_col = guess_column(cols, &["override", "subjective", "judgemental", "judgmental"]);
        self.override_on = !self.override_col.is_empty();
        self.amount_col = guess_column(cols, &["overdue_amt", "overdue_amount", "arrear", "od_amount"]);
        self.amount_on = !self.amount_col.is_empty();
    }
}

impl MicroParquetApp {
    pub(crate) fn open_classify_overdue(&mut self) {
        let cols = self.tabs.get(self.active_tab).map(|t| t.available_columns()).unwrap_or_default();
        if self.overdue.cutoff.trim().is_empty() {
            self.overdue.cutoff = crate::ui::cashflow_ladder::last_month_end(chrono::Local::now().date_naive());
        }
        self.overdue.guess(&cols);
        self.overdue.categories = None;
        self.active_tool = ActiveToolModal::ClassifyOverdue;
    }

    /// The category names of the rule file for the typed cutoff date, read again when the date changed.
    fn refresh_overdue_categories(&mut self) {
        let key = self.overdue.cutoff.trim().to_string();
        if matches!(&self.overdue.categories, Some((k, _)) if *k == key) {
            return;
        }
        let r = match chrono::NaiveDate::parse_from_str(&key, "%Y-%m-%d") {
            Ok(d) => load_overdue_rules(d).map(|f| f.data.categories.iter().map(|c| c.name.clone()).collect()).map_err(|e| format!("{:#}", e)),
            Err(_) => Err("Type the cutoff date as YYYY-MM-DD (for example 2026-10-31).".to_string()),
        };
        self.overdue.categories = Some((key, r));
    }

    /// The step the dialog would make, or the first thing that is missing.
    pub(crate) fn classify_overdue_step(&self) -> Result<TransformStep, String> {
        let s = &self.overdue;
        let cutoff = s.cutoff.trim().to_string();
        if chrono::NaiveDate::parse_from_str(&cutoff, "%Y-%m-%d").is_err() {
            return Err("Type the cutoff date as YYYY-MM-DD (for example 2026-10-31).".to_string());
        }
        if let Some((k, Err(e))) = &s.categories {
            if *k == cutoff {
                return Err(e.clone());
            }
        }
        let some = |on: bool, v: &str| if on && !v.trim().is_empty() { Some(v.trim().to_string()) } else { None };
        if s.category_by_col && s.category_col.trim().is_empty() {
            return Err("Choose the loan category column, or choose the same category for every row.".to_string());
        }
        if !s.category_by_col && s.fixed_category.trim().is_empty() {
            return Err("Choose the loan category of the rows.".to_string());
        }
        if s.use_dpd && s.dpd_col.trim().is_empty() {
            return Err("Choose the days-past-due column.".to_string());
        }
        if !s.use_dpd && s.since_col.trim().is_empty() {
            return Err("Choose the overdue-since date column.".to_string());
        }
        if s.override_on && s.override_col.trim().is_empty() {
            return Err("Choose the override grade column, or untick it.".to_string());
        }
        if s.amount_on && s.amount_col.trim().is_empty() {
            return Err("Choose the overdue amount column, or untick it.".to_string());
        }
        Ok(TransformStep::ClassifyOverdue {
            category_col: some(s.category_by_col, &s.category_col),
            fixed_category: if s.category_by_col { String::new() } else { s.fixed_category.trim().to_string() },
            since_col: some(!s.use_dpd, &s.since_col),
            dpd_col: some(s.use_dpd, &s.dpd_col),
            override_col: some(s.override_on, &s.override_col),
            overdue_amount_col: some(s.amount_on, &s.amount_col),
            cutoff_date: cutoff,
        })
    }

    pub(crate) fn render_classify_overdue_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        let mut rects = DialogRects::default();
        self.refresh_overdue_categories();
        let made = self.classify_overdue_step();
        let problem = made.as_ref().err().cloned();
        let names: Vec<(String, String)> = match &self.overdue.categories {
            Some((_, Ok(n))) => n.iter().map(|n| (n.clone(), n.clone())).collect(),
            _ => Vec::new(),
        };
        let view = self.live_step(ctx, made.clone());
        let title = format!("{}  {}", theme::ph::BANK, OVERDUE_TITLE);
        theme::modal(&title).large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            let s = &mut self.overdue;
            d.split(
                None,
                true,
                |ui| {
                    let mut put = |name: &str, r: egui::Rect| rects.controls.push((name.to_string(), r));
                    put("Cutoff date", kit::mono_box(ui, "Cutoff date (YYYY-MM-DD)", &mut s.cutoff).rect);
                    kit::gap(ui);
                    let at = choices(ui, "Loan category", &mut s.category_by_col, &[(false, "The same for every row"), (true, "From a column")]);
                    for (name, r) in ["Same category", "Category from column"].iter().zip(at) {
                        put(name, r);
                    }
                    if s.category_by_col {
                        put("Category column", kit::column_box(ui, "ov_cat", "Column of the category", &mut s.category_col, &cols, None).rect);
                    } else {
                        put("Fixed category", kit::choice_box(ui, "ov_fixed", "Category", &mut s.fixed_category, &names).rect);
                    }
                    kit::gap(ui);
                    let at = choices(ui, "How long a loan is overdue", &mut s.use_dpd, &[(false, "From an overdue-since date"), (true, "From days past due")]);
                    for (name, r) in ["Use overdue-since", "Use days past due"].iter().zip(at) {
                        put(name, r);
                    }
                    if s.use_dpd {
                        put("Days-past-due column", kit::column_box(ui, "ov_dpd", "Days past due", &mut s.dpd_col, &cols, None).rect);
                    } else {
                        put("Overdue-since column", kit::column_box(ui, "ov_since", "Overdue since", &mut s.since_col, &cols, None).rect);
                    }
                    kit::gap(ui);
                    put("Override", crate::ui::kit::controls::checkbox(ui, &mut s.override_on, "A grade given by hand counts when it is worse").rect);
                    if s.override_on {
                        put("Override column", kit::column_box(ui, "ov_over", "Column of that grade", &mut s.override_col, &cols, None).rect);
                    }
                    put("Overdue amount", crate::ui::kit::controls::checkbox(ui, &mut s.amount_on, "Check: an overdue amount above 0 needs a date").rect);
                    if s.amount_on {
                        put("Overdue amount column", kit::column_box(ui, "ov_amt", "Overdue amount", &mut s.amount_col, &cols, None).rect);
                    }
                    kit::gap(ui);
                    rects.notes = notes(ui, &[
                        "Months are complete calendar months from the overdue-since date to the cutoff (31 Jan + 1 month is the end of February). With days past due, that date is the cutoff less those days. A blank counts as not overdue (STD-0).",
                        "The thresholds come from the dated rule file portable_data/rules/cl_overdue, the category codes from portable_data/loan_category_map.json. CL_Final uses the grade codes of cl_code_map.json, so the provision and the CL migration matrix run on it.",
                    ]);
                },
                |ui| view.show(ui),
            );
            pressed = footer(d, kit::words::UNDO, "Classify by overdue", problem.as_deref(), None);
        });
        rects.buttons = pressed.rects;
        self.overdue.rects = rects;
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: if pressed.main { made.ok().map(|s| (s, false)) } else { None } }
    }
}
