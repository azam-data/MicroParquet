//! The CL migration matrix dialog (Phase 4 V2): pick the previous and the current month's tabs,
//! the account key, balance and CL status columns (and a segment), and build the matrix in a new tab.

use crate::ui::prelude::*;
use crate::ui::pick::{choices, footer, notes, Pressed};
use crate::ui::window_kit as kit;
use micro_parquet::banking::{ClMigrationSpec, MigrationBasis, MigrationMeasure, MIGRATION_ALL_SEGMENTS, MIGRATION_CLOSED_COL};

/// What the dialog drew, for the render tests.
#[derive(Clone, Debug)]
pub struct MigrationRects {
    pub grid: egui::Rect,
    pub combos: Vec<(String, egui::Rect)>,
    pub legend: egui::Rect,
    pub buttons: Vec<(String, egui::Rect)>,
}

impl Default for MigrationRects {
    fn default() -> Self {
        Self { grid: egui::Rect::NOTHING, combos: Vec::new(), legend: egui::Rect::NOTHING, buttons: Vec::new() }
    }
}

/// The settings of the dialog.
pub struct ClMigrationState {
    pub prev_tab: usize,
    pub curr_tab: usize,
    pub key_col: String,
    pub bal_col: String,
    pub cl_col: String,
    /// Empty: no segment.
    pub segment_col: String,
    pub measure: MigrationMeasure,
    pub pct_of_row: bool,
    pub balance_basis: MigrationBasis,
    pub rects: MigrationRects,
}

impl Default for ClMigrationState {
    fn default() -> Self {
        Self {
            prev_tab: 0,
            curr_tab: 0,
            key_col: String::new(),
            bal_col: String::new(),
            cl_col: String::new(),
            segment_col: String::new(),
            measure: MigrationMeasure::Balance,
            pct_of_row: false,
            balance_basis: MigrationBasis::Previous,
            rects: MigrationRects::default(),
        }
    }
}

/// The first column whose name contains one of `words` (compared in lower case), else `None`.
fn guess_column(columns: &[String], words: &[&str]) -> Option<String> {
    columns.iter().find(|c| words.iter().any(|w| c.to_lowercase().contains(w))).cloned()
}

impl MicroParquetApp {
    /// Opens the dialog with the open tab as the current month and the one before it as the previous.
    pub(crate) fn open_cl_migration(&mut self) {
        let n = self.tabs.len();
        let curr = self.active_tab.min(n.saturating_sub(1));
        let prev = if curr > 0 { curr - 1 } else { 1.min(n.saturating_sub(1)) };
        self.cl_migration.prev_tab = prev;
        self.cl_migration.curr_tab = curr;
        self.pick_migration_columns();
        self.active_tool = ActiveToolModal::ClMigration;
    }

    /// The columns both months have.
    fn migration_common_columns(&self) -> Vec<String> {
        crate::ui::pick::common_columns(&self.tabs, self.cl_migration.prev_tab, self.cl_migration.curr_tab)
    }

    /// Chooses columns that exist in both months, keeping the user's choice when it still does.
    fn pick_migration_columns(&mut self) {
        let common = self.migration_common_columns();
        let keep = |cur: &str, guess: Option<String>| -> String {
            if !cur.is_empty() && common.iter().any(|c| c == cur) {
                cur.to_string()
            } else {
                guess.unwrap_or_default()
            }
        };
        let cl = &self.cl_migration;
        let key = keep(&cl.key_col, guess_column(&common, &["actnum", "account", "acct"]).or_else(|| common.first().cloned()));
        let bal = keep(&cl.bal_col, guess_column(&common, &["balance", "outstanding", "amount"]));
        let status = keep(&cl.cl_col, guess_column(&common, &["cl_status", "clstatus", "classification", "cl status", "status"]));
        let segment = if cl.segment_col.is_empty() || common.iter().any(|c| *c == cl.segment_col) { cl.segment_col.clone() } else { String::new() };
        self.cl_migration.key_col = key;
        self.cl_migration.bal_col = bal;
        self.cl_migration.cl_col = status;
        self.cl_migration.segment_col = segment;
    }

    /// The matrix tab the dialog would make, or why it cannot be made yet.
    pub(crate) fn cl_migration_source(&self) -> Result<(String, TabSource), String> {
        let s = &self.cl_migration;
        if self.tabs.len() < 2 {
            return Err("Open the previous month and the current month in two tabs first.".to_string());
        }
        let (Some(p), Some(c)) = (self.tabs.get(s.prev_tab), self.tabs.get(s.curr_tab)) else {
            return Err("The selected previous or current tab no longer exists. Pick both tabs again.".to_string());
        };
        if s.prev_tab == s.curr_tab {
            return Err("Choose two different tabs: the previous month and the current month.".to_string());
        }
        for (what, v) in [("account key", &s.key_col), ("balance", &s.bal_col), ("CL status", &s.cl_col)] {
            if v.trim().is_empty() {
                return Err(format!("Choose the {} column (both months need a column of that name).", what));
            }
        }
        let spec = ClMigrationSpec {
            key_col: s.key_col.clone(),
            bal_col: s.bal_col.clone(),
            cl_col: s.cl_col.clone(),
            segment_col: if s.segment_col.trim().is_empty() { None } else { Some(s.segment_col.clone()) },
            measure: s.measure,
            pct_of_row: s.pct_of_row,
            balance_basis: s.balance_basis,
        };
        let title = format!("CL migration ({} to {})", p.title, c.title);
        Ok((
            title,
            TabSource::ClMigration {
                prev_source: Box::new(p.source.clone()),
                prev_steps: p.steps.clone(),
                curr_source: Box::new(c.source.clone()),
                curr_steps: c.steps.clone(),
                spec,
            },
        ))
    }

    /// The formats of the matrix columns: money in the View scale, counts as whole numbers, shares as percentages.
    fn migration_formats(&self) -> HashMap<String, ColumnFormatSpec> {
        let fmt = if self.cl_migration.pct_of_row {
            Some(ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals: 2 })
        } else if self.cl_migration.measure == MigrationMeasure::Count {
            Some(ColumnFormatSpec { fmt_type: MetricFormatType::StandardCommas, decimals: 0 })
        } else {
            None
        };
        let mut out = HashMap::new();
        if let Some(f) = fmt {
            for g in micro_parquet::banking::cl_grades().iter().chain([MIGRATION_CLOSED_COL, "Total"].iter()) {
                out.insert(g.to_string(), f);
            }
        }
        out
    }

    pub(crate) fn render_cl_migration_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        let mut rects = MigrationRects::default();
        // columns may have changed (another tab chosen)
        self.pick_migration_columns();
        let made = self.cl_migration_source();
        let problem = made.as_ref().err().cloned();
        let formats = self.migration_formats();
        let view = self.live_result(ctx, made.as_ref().map(|(_, s)| (s.clone(), formats.clone())).map_err(String::clone));
        let titles: Vec<(usize, String)> = self.tabs.iter().enumerate().map(|(i, t)| (i, t.title.clone())).collect();
        let common = self.migration_common_columns();
        let title = format!("{}  CL migration matrix", theme::ph::ARROWS_LEFT_RIGHT);
        theme::modal(&title).large().open(&mut open).show(ctx, |d| {
            let s = &mut self.cl_migration;
            d.split(
                None,
                true,
                |ui| {
                    if titles.len() < 2 {
                        kit::strip(ui, kit::Tone::Look, "Open the previous month and the current month in two tabs first.");
                        return;
                    }
                    let grid = ui.scope(|ui| {
                        let mut put = |name: &str, r: egui::Response| rects.combos.push((name.to_string(), r.rect));
                        kit::side_by_side(ui, 2, |c| {
                            put("Previous-month tab:", kit::choice_box(&mut c[0], "clm_prev", "Previous month", &mut s.prev_tab, &titles));
                            put("Current-month tab:", kit::choice_box(&mut c[1], "clm_curr", "Current month", &mut s.curr_tab, &titles));
                        });
                        kit::gap(ui);
                        kit::side_by_side(ui, 2, |c| {
                            put("Account key:", kit::column_box(&mut c[0], "clm_key", "Account key", &mut s.key_col, &common, None));
                            put("Balance:", kit::column_box(&mut c[1], "clm_bal", "Balance", &mut s.bal_col, &common, None));
                        });
                        kit::gap(ui);
                        kit::side_by_side(ui, 2, |c| {
                            put("CL status:", kit::column_box(&mut c[0], "clm_cl", "CL status", &mut s.cl_col, &common, None));
                            put("Segment (optional):", kit::column_box(&mut c[1], "clm_seg", "Segment (optional)", &mut s.segment_col, &common, Some(kit::words::NONE)));
                        });
                        kit::gap(ui);
                        choices(ui, "Show", &mut s.measure, &[(MigrationMeasure::Balance, "Balance (BDT)"), (MigrationMeasure::Count, "Number of accounts")]);
                        kit::gap(ui);
                        choices(ui, "Balance of", &mut s.balance_basis, &[(MigrationBasis::Previous, "Previous month"), (MigrationBasis::Current, "Current month")]);
                        kit::gap(ui);
                        crate::ui::kit::controls::checkbox(ui, &mut s.pct_of_row, "As % of the previous grade's row total");
                    });
                    rects.grid = grid.response.rect;
                    kit::gap(ui);
                    let blocks = if s.segment_col.is_empty() { String::new() } else { format!("One block for each segment, and a last block \"{MIGRATION_ALL_SEGMENTS}\".") };
                    rects.legend = notes(ui, &[
                        &format!("Rows are last month's grades, columns this month's and {MIGRATION_CLOSED_COL}. Upgrades are green, downgrades amber."),
                        &format!("New accounts use this month's balance and closed ones last month's; the rest use the month chosen above (row \"{}\").", micro_parquet::banking::migration_prev_total_label(s.balance_basis)),
                        &blocks,
                    ]);
                },
                |ui| view.show_with(ui, |r| format!("{} rows", kit::number(r.rows_after))),
            );
            pressed = footer(d, kit::words::NEW_TAB, "Build migration matrix", problem.as_deref(), None);
        });
        rects.buttons = pressed.rects;
        self.cl_migration.rects = rects;
        if pressed.main {
            if let Ok((title, source)) = made {
                self.create_tab_from_source_with(title, source, Vec::new(), formats, None);
            }
        }
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: None }
    }
}
