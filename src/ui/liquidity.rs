//! Banking ▸ Treasury & ALM ▸ "LCR / NSFR" (Phase 5 R6): a GL tab, a liquidity map file, and two
//! result tabs ("LCR/NSFR lines" and "LCR/NSFR summary").

use crate::ui::prelude::*;
use crate::ui::pick::{footer, guess_column, notes, sample_strip, DialogRects, Pressed};
use crate::ui::window_kit as kit;
use micro_parquet::liquidity::{export_unmapped_csv, list_maps, load_map, run_df, BalanceSign, LiqMap, LiqSpec, MaturityUnit, UnmappedError};

pub const LIQ_TITLE: &str = "LCR / NSFR";

pub struct LiqState {
    pub map_files: Vec<String>,
    pub map_sel: String,
    /// The map file read: its name and the result.
    pub map: Option<(String, Result<LiqMap, String>)>,
    pub gl_col: String,
    pub balance_col: String,
    pub sign: BalanceSign,
    pub maturity_col: String,
    pub maturity_unit: MaturityUnit,
    /// What the last Build found wrong (empty = nothing), and the unmapped GL codes with their balances.
    pub error: String,
    pub unmapped: Vec<(String, f64)>,
    pub rects: DialogRects,
}

impl Default for LiqState {
    fn default() -> Self {
        Self {
            map_files: Vec::new(),
            map_sel: String::new(),
            map: None,
            gl_col: String::new(),
            balance_col: String::new(),
            sign: BalanceSign::DebitPositive,
            maturity_col: String::new(),
            maturity_unit: MaturityUnit::Months,
            error: String::new(),
            unmapped: Vec::new(),
            rects: DialogRects::default(),
        }
    }
}

impl MicroParquetApp {
    pub(crate) fn open_liquidity(&mut self) {
        let cols = self.tabs.get(self.active_tab).map(|t| t.available_columns()).unwrap_or_default();
        let s = &mut self.liq;
        s.map_files = list_maps();
        if !s.map_files.contains(&s.map_sel) {
            s.map_sel = s.map_files.first().cloned().unwrap_or_default();
        }
        s.map = None;
        s.gl_col = guess_column(&cols, &["gl_code", "glcode", "gl_no", "gl", "account_code", "ledger"]);
        s.balance_col = guess_column(&cols, &["balance", "amount", "closing"]);
        s.maturity_col = guess_column(&cols, &["residual", "remaining", "maturity"]);
        s.error.clear();
        s.unmapped.clear();
        self.active_tool = ActiveToolModal::Liquidity;
    }

    fn refresh_liq_map(&mut self) {
        let sel = self.liq.map_sel.clone();
        if sel.is_empty() || matches!(&self.liq.map, Some((n, _)) if *n == sel) {
            return;
        }
        let r = load_map(&sel).map_err(|e| format!("{:#}", e));
        self.liq.map = Some((sel, r));
    }

    /// What the dialog would build, or the first thing that is missing.
    pub(crate) fn liquidity_inputs(&self) -> Result<(LiqMap, String, LiqSpec), String> {
        let s = &self.liq;
        let (name, map) = match &s.map {
            Some((n, Ok(m))) => (n.clone(), m.clone()),
            Some((_, Err(e))) => return Err(e.clone()),
            None => return Err("Choose the liquidity map.".to_string()),
        };
        let tab = self.tabs.get(self.active_tab).ok_or_else(|| "Open the tab with the GL balances first.".to_string())?;
        let cols = tab.available_columns();
        let has = |c: &str| !c.trim().is_empty() && cols.iter().any(|x| x == c);
        if !has(&s.gl_col) {
            return Err("Choose the GL code column.".to_string());
        }
        if !has(&s.balance_col) {
            return Err("Choose the balance column.".to_string());
        }
        if !s.maturity_col.trim().is_empty() && !has(&s.maturity_col) {
            return Err("The residual maturity column is not in the tab any more. Choose it again, or choose (none).".to_string());
        }
        let spec = LiqSpec { gl_col: s.gl_col.clone(), balance_col: s.balance_col.clone(), sign: s.sign, maturity_col: if s.maturity_col.trim().is_empty() { None } else { Some(s.maturity_col.clone()) }, maturity_unit: s.maturity_unit };
        Ok((map, name, spec))
    }

    /// Runs the map over the active tab. On success, the two tabs; on failure the message (and the unmapped codes) stay in the dialog.
    fn liquidity_summary_formats() -> HashMap<String, ColumnFormatSpec> {
        [("Value".to_string(), ColumnFormatSpec { fmt_type: MetricFormatType::StandardCommas, decimals: 2 })].into_iter().collect()
    }

    /// The summary the window would open, for its preview.
    fn liquidity_summary(&self) -> Result<TabSource, String> {
        let (map, map_file, spec) = self.liquidity_inputs()?;
        let tab = self.tabs.get(self.active_tab).ok_or("Open the tab with the GL balances first.")?;
        Ok(TabSource::Liquidity { source: Box::new(tab.source.clone()), steps: tab.steps.clone(), spec, map: Box::new(map), map_file, view: micro_parquet::models::LiquidityView::Summary })
    }

    fn build_liquidity(&mut self) -> bool {
        self.liq.error.clear();
        self.liq.unmapped.clear();
        let Ok((map, map_file, spec)) = self.liquidity_inputs() else {
            return false;
        };
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return false;
        };
        let (source, steps) = (tab.source.clone(), tab.steps.clone());
        // from the working copy of the opened file: the window waits for this
        let _screen = micro_parquet::fast_rows::on_screen();
        let df = match micro_parquet::engine::compile_tab_lazy(&source, &steps, &self.paths.temp_dir).and_then(|lf| Ok(lf.collect()?)) {
            Ok(df) => df,
            Err(e) => {
                self.liq.error = format!("{:#}", e);
                return false;
            }
        };
        if let Err(e) = run_df(&df, &spec, &map, &map_file) {
            if let Some(u) = e.downcast_ref::<UnmappedError>() {
                self.liq.unmapped = u.codes.clone();
            }
            self.liq.error = format!("{:#}", e);
            return false;
        }
        let make = |view| TabSource::Liquidity { source: Box::new(source.clone()), steps: steps.clone(), spec: spec.clone(), map: Box::new(map.clone()), map_file: map_file.clone(), view };
        let pct: HashMap<String, ColumnFormatSpec> = [("Factor %".to_string(), ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals: 2 })].into_iter().collect();
        self.create_tab_from_source_with("LCR/NSFR lines".to_string(), make(micro_parquet::models::LiquidityView::Lines), Vec::new(), pct, None);
        self.create_tab_from_source_with("LCR/NSFR summary".to_string(), make(micro_parquet::models::LiquidityView::Summary), Vec::new(), Self::liquidity_summary_formats(), None);
        true
    }

    /// "Export unmapped": the GL codes the map does not cover, with their balances, as a CSV file.
    pub(crate) fn export_unmapped(&mut self) {
        if self.liq.unmapped.is_empty() {
            return;
        }
        let Some(path) = crate::ui::save_dialog::choose_save_path(&crate::ui::save_dialog::SaveSpec::new("CSV (*.csv)", "csv", "unmapped_gl_codes.csv")) else {
            return;
        };
        self.export_unmapped_to(path);
    }

    pub(crate) fn export_unmapped_to(&mut self, path: std::path::PathBuf) {
        match export_unmapped_csv(&self.liq.unmapped, &path) {
            Ok(()) => self.status_message = format!("Wrote {} unmapped GL code(s) to {:?}.", self.liq.unmapped.len(), path),
            Err(e) => self.status_message = format!("{:#}", e),
        }
    }

    pub(crate) fn render_liquidity_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        let mut export_unmapped = false;
        let mut rects = DialogRects::default();
        self.refresh_liq_map();
        let made = self.liquidity_summary();
        let problem = made.as_ref().err().cloned();
        let (sample, map_line) = match &self.liq.map {
            Some((n, Ok(m))) => (m.sample, format!("Map: {} (as of {}). {}", n, m.as_of, m.source)),
            _ => (false, String::new()),
        };
        let view = self.live_result(ctx, made.map(|s| (s, Self::liquidity_summary_formats())));
        let title = format!("{}  {}", theme::ph::CHART_BAR, LIQ_TITLE);
        theme::modal(&title).large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            let s = &mut self.liq;
            d.split(
                None,
                true,
                |ui| {
                    if sample {
                        rects.banner = sample_strip(ui, "The liquidity map in use is a sample (Basel factors), not Bangladesh Bank's. Replace its factors before the ratios go into a return.");
                    }
                    let mut put = |name: &str, r: egui::Rect| rects.controls.push((name.to_string(), r));
                    let files: Vec<(String, String)> = s.map_files.iter().map(|f| (f.clone(), f.clone())).collect();
                    put("Liquidity map", kit::choice_box(ui, "liq_map", "Liquidity map", &mut s.map_sel, &files).rect);
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        put("GL code column", kit::column_box(&mut c[0], "liq_gl", "GL code", &mut s.gl_col, &cols, None).rect);
                        put("Balance column", kit::column_box(&mut c[1], "liq_bal", "Balance", &mut s.balance_col, &cols, None).rect);
                    });
                    kit::gap(ui);
                    let signs = [BalanceSign::DebitPositive, BalanceSign::NormalSide].map(|v| (v, v.label().to_string()));
                    put("Balance sign", kit::choice_box(ui, "liq_sign", "Sign of the balances", &mut s.sign, &signs).rect);
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |c| {
                        put("Residual maturity column", kit::column_box(&mut c[0], "liq_mat", "Residual maturity (for NSFR)", &mut s.maturity_col, &cols, Some(kit::words::NONE)).rect);
                        put("Maturity unit", kit::choice_box(&mut c[1], "liq_unit", "In", &mut s.maturity_unit, &MaturityUnit::ALL.map(|u| (u, u.label().to_string()))).rect);
                    });
                    if !s.error.is_empty() {
                        kit::gap(ui);
                        kit::strip(ui, kit::Tone::Stopped, &s.error);
                    }
                    if !s.unmapped.is_empty() {
                        kit::gap(ui);
                        let b = ui.button(format!("Export unmapped codes ({})\u{2026}", s.unmapped.len()));
                        put("Export unmapped", b.rect);
                        export_unmapped = b.clicked();
                    }
                    kit::gap(ui);
                    rects.notes = notes(ui, &[
                        &map_line,
                        "Each GL balance goes to the lines of the map by its rules. A GL code that is not in the map stops the run.",
                        "LCR = HQLA \u{f7} net cash outflows. HQLA is capped as in Basel (Level 2 at 40%, Level 2B at 15%, from the map); inflows count up to 75% of the outflows. NSFR = available \u{f7} required stable funding.",
                    ]);
                },
                |ui| view.show_with(ui, |r| format!("Summary: {} rows", kit::number(r.rows_after))),
            );
            pressed = footer(d, "Opens two new tabs. Nothing else changes.", "Calculate LCR and NSFR", problem.as_deref(), None);
        });
        rects.buttons = pressed.rects;
        self.liq.rects = rects;
        if export_unmapped {
            self.export_unmapped();
        }
        let built = pressed.main && self.build_liquidity();
        ModalOutcome { close: built || pressed.cancel || !open, step: None }
    }
}
