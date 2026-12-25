//! The liquidity gap ladder dialog (Phase 4 V3): choose the tabs that hold assets (inflows) and
//! liabilities (outflows), their amount and maturity columns, a bucket preset and the cutoff date,
//! and build the ladder in a new tab.

use crate::ui::prelude::*;
use crate::ui::pick::{footer, notes, table_card, Pressed};
use crate::ui::window_kit as kit;
use micro_parquet::banking::{gap_limits_path, load_gap_limits, GapInputSpec, GapLimitsFile, GapRole};

/// How one tab counts in the ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleChoice {
    Asset,
    Liability,
    Side,
}

impl RoleChoice {
    pub fn label(self) -> &'static str {
        match self {
            RoleChoice::Asset => "Asset / inflow",
            RoleChoice::Liability => "Liability / outflow",
            RoleChoice::Side => "Side column (A / L)",
        }
    }
}

/// One tab of the ladder.
#[derive(Clone, Debug)]
pub struct GapRow {
    pub tab: usize,
    pub role: RoleChoice,
    pub side_col: String,
    pub amount_col: String,
    pub maturity_col: String,
    /// The product code column (read against the behaviour profile).
    pub product_col: String,
}

/// What the dialog drew, for the render tests.
#[derive(Clone, Debug)]
pub struct GapRects {
    pub grid: egui::Rect,
    pub row_controls: Vec<(usize, String, egui::Rect)>,
    pub settings: Vec<(String, egui::Rect)>,
    pub notes: egui::Rect,
    pub buttons: Vec<(String, egui::Rect)>,
}

impl Default for GapRects {
    fn default() -> Self {
        Self { grid: egui::Rect::NOTHING, row_controls: Vec::new(), settings: Vec::new(), notes: egui::Rect::NOTHING, buttons: Vec::new() }
    }
}

pub struct GapState {
    pub rows: Vec<GapRow>,
    pub presets: Vec<CustomBucketDef>,
    pub preset_idx: usize,
    pub cutoff: String,
    pub null_as_sight: bool,
    /// The limits file of the chosen preset: read again when the preset or the dialog changes.
    pub limits: Option<(usize, Result<Option<GapLimitsFile>, String>)>,
    /// "Apply behaviour profile" (Phase 5 R2): off gives the Phase 4 ladder.
    pub apply_behaviour: bool,
    /// "Stress: early withdrawal (TDRR)" (Phase 6 P6).
    pub stress_tdrr: bool,
    pub behaviour_files: Vec<String>,
    pub behaviour_sel: String,
    pub behaviour: Option<(String, Result<micro_parquet::behaviour::BehaviourFile, String>)>,
    pub rects: GapRects,
}

impl Default for GapState {
    fn default() -> Self {
        Self { rows: Vec::new(), presets: Vec::new(), preset_idx: 0, cutoff: String::new(), null_as_sight: true, limits: None, apply_behaviour: false, stress_tdrr: false, behaviour_files: Vec::new(), behaviour_sel: String::new(), behaviour: None, rects: GapRects::default() }
    }
}

/// The last day of the month before `today`, as YYYY-MM-DD.
fn last_month_end(today: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let first = today.with_day(1).unwrap_or(today);
    (first - chrono::Duration::days(1)).format("%Y-%m-%d").to_string()
}

fn guess(columns: &[String], words: &[&str]) -> Option<String> {
    columns.iter().find(|c| words.iter().any(|w| c.to_lowercase().contains(w))).cloned()
}

impl MicroParquetApp {
    /// Opens the dialog with the open tab as its first line.
    pub(crate) fn open_gap_ladder(&mut self) {
        self.gap.presets = CustomBucketDef::load_all_presets(&self.paths.buckets_file);
        if self.gap.preset_idx >= self.gap.presets.len() {
            self.gap.preset_idx = 0;
        }
        if self.gap.cutoff.trim().is_empty() {
            self.gap.cutoff = last_month_end(chrono::Local::now().date_naive());
        }
        self.gap.limits = None;
        self.gap.behaviour_files = micro_parquet::behaviour::list_behaviour_files(&micro_parquet::rules::behaviour_dir());
        if !self.gap.behaviour_files.contains(&self.gap.behaviour_sel) {
            self.gap.behaviour_sel.clear();
        }
        self.gap.behaviour = None;
        self.gap.rows = vec![self.gap_row_for(self.active_tab)];
        self.active_tool = ActiveToolModal::GapLadder;
    }

    /// A line for tab `tab`, with the columns guessed from their names.
    fn gap_row_for(&self, tab: usize) -> GapRow {
        let cols = self.tabs.get(tab).map(|t| t.available_columns()).unwrap_or_default();
        let side = guess(&cols, &["side", "direction", "al_type", "asset_liab"]);
        GapRow {
            tab,
            role: if side.is_some() { RoleChoice::Side } else { RoleChoice::Asset },
            side_col: side.unwrap_or_default(),
            amount_col: guess(&cols, &["balance", "outstanding", "amount"]).unwrap_or_default(),
            maturity_col: guess(&cols, &["matdat", "maturity", "mat_date"]).unwrap_or_default(),
            product_col: guess(&cols, &["product", "scheme", "prod_code"]).unwrap_or_default(),
        }
    }

    /// What the dialog would build, or the first thing that is missing.
    pub(crate) fn gap_ladder_source(&self) -> Result<(String, TabSource), String> {
        let g = &self.gap;
        if self.tabs.is_empty() {
            return Err("Open a tab with assets or liabilities first.".to_string());
        }
        if g.rows.is_empty() {
            return Err("Add at least one tab (assets or liabilities).".to_string());
        }
        let Some(preset) = g.presets.get(g.preset_idx).cloned() else {
            return Err("Choose a bucket preset.".to_string());
        };
        if chrono::NaiveDate::parse_from_str(g.cutoff.trim(), "%Y-%m-%d").is_err() {
            return Err("Type the cutoff date as YYYY-MM-DD (for example 2026-10-31).".to_string());
        }
        let mut inputs = Vec::new();
        for (i, r) in g.rows.iter().enumerate() {
            let Some(tab) = self.tabs.get(r.tab) else {
                return Err(format!("Line {}: that tab no longer exists. Choose it again.", i + 1));
            };
            let cols = tab.available_columns();
            let mut need: Vec<(&str, &String)> = vec![("amount", &r.amount_col), ("maturity", &r.maturity_col)];
            if r.role == RoleChoice::Side {
                need.push(("side", &r.side_col));
            }
            for (what, c) in need {
                if c.trim().is_empty() || !cols.contains(c) {
                    return Err(format!("Line {} ({}): choose the {} column.", i + 1, tab.title, what));
                }
            }
            let role = match r.role {
                RoleChoice::Asset => GapRole::Asset,
                RoleChoice::Liability => GapRole::Liability,
                RoleChoice::Side => GapRole::Side(r.side_col.clone()),
            };
            inputs.push(GapTabInput { source: tab.source.clone(), steps: tab.steps.clone(), spec: GapInputSpec { role, amount_col: r.amount_col.clone(), maturity_col: r.maturity_col.clone() } });
        }
        let limits = match &g.limits {
            Some((idx, Ok(l))) if *idx == g.preset_idx => l.clone(),
            Some((idx, Err(e))) if *idx == g.preset_idx => return Err(e.clone()),
            _ => None,
        };
        let behaviour = if g.apply_behaviour {
            let file = match &g.behaviour {
                Some((n, Ok(f))) if *n == g.behaviour_sel => f.clone(),
                Some((n, Err(e))) if *n == g.behaviour_sel => return Err(e.clone()),
                _ => return Err("Choose the behaviour profile to apply.".to_string()),
            };
            let mut product_cols = Vec::new();
            for (i, r) in g.rows.iter().enumerate() {
                let cols = self.tabs.get(r.tab).map(|t| t.available_columns()).unwrap_or_default();
                if r.product_col.trim().is_empty() || !cols.contains(&r.product_col) {
                    return Err(format!("Line {}: choose the product column (the behaviour profile is read against it).", i + 1));
                }
                product_cols.push(r.product_col.clone());
            }
            Some(micro_parquet::banking::GapBehaviour { file_name: g.behaviour_sel.clone(), file, product_cols, stress_tdrr: g.stress_tdrr })
        } else {
            None
        };
        let title = if g.apply_behaviour && g.stress_tdrr { format!("Gap ladder ({}) (stressed)", preset.name) } else { format!("Gap ladder ({})", preset.name) };
        Ok((title, TabSource::GapLadder { inputs, preset, cutoff_date: g.cutoff.trim().to_string(), null_as_sight: g.null_as_sight, limits, behaviour }))
    }

    fn refresh_gap_limits(&mut self) {
        if matches!(&self.gap.limits, Some((i, _)) if *i == self.gap.preset_idx) {
            return;
        }
        let Some(p) = self.gap.presets.get(self.gap.preset_idx) else {
            return;
        };
        let r = load_gap_limits(&self.paths.gap_limits_dir(), p).map_err(|e| format!("{:#}", e));
        self.gap.limits = Some((self.gap.preset_idx, r));
    }

    /// The formats of the ladder: the percentages as percentages.
    fn gap_formats(&self) -> HashMap<String, ColumnFormatSpec> {
        let pct = ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals: 2 };
        [micro_parquet::banking::GAP_COLUMNS[5], micro_parquet::banking::GAP_COLUMNS[6], micro_parquet::banking::GAP_LIMIT_COLUMN].iter().map(|n| (n.to_string(), pct)).collect()
    }

    /// The limits in use, or where a file of them would go.
    fn gap_limits_line(&self) -> String {
        let g = &self.gap;
        let path = |i: usize| gap_limits_path(std::path::Path::new("gap_limits"), g.presets.get(i).map(|p| p.name.as_str()).unwrap_or("")).display().to_string();
        match &g.limits {
            Some((i, Ok(Some(l)))) if *i == g.preset_idx => {
                let from = if l.source.is_empty() { String::new() } else { format!(" ({})", l.source) };
                format!("Limits: {} bucket(s) from {}{from}. A row whose cumulative gap % is below its limit is marked BREACH.", l.limits.len(), path(*i))
            }
            Some((i, Ok(None))) if *i == g.preset_idx => format!("No limits for these buckets: add portable_data/{} to get a Limit and a Breach column.", path(*i)),
            _ => String::new(),
        }
    }

    pub(crate) fn render_gap_ladder_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        let mut rects = GapRects::default();
        self.refresh_gap_limits();
        let sel = if self.gap.apply_behaviour { self.gap.behaviour_sel.clone() } else { String::new() };
        crate::ui::cashflow_ladder::refresh_behaviour(&sel, &mut self.gap.behaviour);
        let made = self.gap_ladder_source();
        let problem = made.as_ref().err().cloned();
        let formats = self.gap_formats();
        let view = self.live_result(ctx, made.as_ref().map(|(_, s)| (s.clone(), formats.clone())).map_err(String::clone));
        let limits_line = self.gap_limits_line();
        let titles: Vec<(usize, String)> = self.tabs.iter().enumerate().map(|(i, t)| (i, t.title.clone())).collect();
        let tab_columns: Vec<Vec<String>> = self.tabs.iter().map(|t| t.available_columns()).collect();
        let title = format!("{}  Liquidity gap ladder", theme::ph::CHART_BAR);
        theme::modal(&title).large().open(&mut open).show(ctx, |d| {
            d.split(
                None,
                true,
                |ui| {
                    if titles.is_empty() {
                        kit::strip(ui, kit::Tone::Look, "Open a tab with assets or liabilities first.");
                        return;
                    }
                    let mut put = |name: &str, r: egui::Rect| rects.settings.push((name.to_string(), r));
                    let sets: Vec<(usize, String)> = self.gap.presets.iter().enumerate().map(|(i, p)| (i, p.name.clone())).collect();
                    kit::side_by_side(ui, 2, |c| {
                        put("Bucket preset", kit::choice_box(&mut c[0], "gap_preset", "Buckets", &mut self.gap.preset_idx, &sets).rect);
                        put("Cutoff date", kit::mono_box(&mut c[1], "Cutoff date (YYYY-MM-DD)", &mut self.gap.cutoff).rect);
                    });
                    kit::gap(ui);
                    let apply_b = self.gap.apply_behaviour;
                    let mut remove: Option<usize> = None;
                    let grid = ui.scope(|ui| {
                        for i in 0..self.gap.rows.len() {
                            let Some(mut row) = self.gap.rows.get(i).cloned() else { continue };
                            let before = row.tab;
                            let cols = tab_columns.get(row.tab).cloned().unwrap_or_default();
                            let mut push = |name: &str, r: egui::Rect| rects.row_controls.push((i, name.to_string(), r));
                            let (_, x) = table_card(ui, i + 1, |ui| {
                                kit::side_by_side(ui, 2, |c| {
                                    push("Tab", kit::choice_box(&mut c[0], &format!("gap_tab{i}"), "Tab", &mut row.tab, &titles).rect);
                                    let roles = [RoleChoice::Asset, RoleChoice::Liability, RoleChoice::Side].map(|r| (r, r.label().to_string()));
                                    push("Counts as", kit::choice_box(&mut c[1], &format!("gap_role{i}"), "Counts as", &mut row.role, &roles).rect);
                                });
                                kit::gap(ui);
                                let side = row.role == RoleChoice::Side;
                                kit::side_by_side(ui, 2 + usize::from(side) + usize::from(apply_b), |c| {
                                    let mut c = c.iter_mut();
                                    let mut pick = |on: bool, name: &str, id: &str, value: &mut String| {
                                        if let Some(ui) = on.then(|| c.next()).flatten() {
                                            push(name, kit::column_box(ui, &format!("{id}{i}"), name, value, &cols, None).rect);
                                        }
                                    };
                                    pick(true, "Amount", "gap_amt", &mut row.amount_col);
                                    pick(true, "Maturity date", "gap_mat", &mut row.maturity_col);
                                    pick(side, "Side column", "gap_side", &mut row.side_col);
                                    pick(apply_b, "Product", "gap_prod", &mut row.product_col);
                                });
                            });
                            push("Remove", x.rect);
                            if x.clicked() {
                                remove = Some(i);
                            }
                            if row.tab != before {
                                // another tab: its columns are guessed again
                                let fresh = self.gap_row_for(row.tab);
                                row = GapRow { tab: row.tab, role: row.role, ..fresh };
                            }
                            if let Some(slot) = self.gap.rows.get_mut(i) {
                                *slot = row;
                            }
                            kit::gap(ui);
                        }
                    });
                    rects.grid = grid.response.rect;
                    if let Some(i) = remove {
                        self.gap.rows.remove(i);
                    }
                    if theme::xs_button(ui, "+ Add tab").clicked() {
                        let next = (self.gap.rows.last().map(|r| r.tab + 1).unwrap_or(0)).min(self.tabs.len().saturating_sub(1));
                        let mut row = self.gap_row_for(next);
                        row.role = if row.role == RoleChoice::Side { RoleChoice::Side } else { RoleChoice::Liability };
                        self.gap.rows.push(row);
                    }
                    kit::gap(ui);
                    let g = &mut self.gap;
                    put("Blank maturity", crate::ui::kit::controls::checkbox(ui, &mut g.null_as_sight, "A blank maturity counts as sight (otherwise the longest bucket)").rect);
                    put("Apply behaviour profile", crate::ui::kit::controls::checkbox(ui, &mut g.apply_behaviour, "Apply a behaviour profile").rect);
                    if g.apply_behaviour {
                        let files: Vec<(String, String)> = g.behaviour_files.iter().map(|f| (f.clone(), f.clone())).collect();
                        put("Behaviour profile", kit::choice_box(ui, "gap_behaviour", "Behaviour profile", &mut g.behaviour_sel, &files).rect);
                        let r = crate::ui::kit::controls::checkbox(ui, &mut g.stress_tdrr, "Stress: early withdrawal (TDRR)").on_hover_text("For each term-deposit product of the behaviour profile, TDRR \u{d7} its balance moves from its maturity bucket to the first bucket. The tab's name gets \"(stressed)\".");
                        put("Stress TDRR", r.rect);
                    }
                    kit::gap(ui);
                    rects.notes = notes(ui, &[
                        &limits_line,
                        "Inflows are the amounts of asset rows, outflows those of liability rows, by the bucket of their maturity. Percentages are of total assets. The cumulative gap is the running sum of the net gap.",
                        "A behaviour profile (Treasury & ALM \u{25b8} Behaviour profile) puts the volatile part of each deposit product in the first bucket and its core part in the bucket of its average maturity.",
                    ]);
                },
                |ui| view.show_with(ui, |r| format!("{} rows", kit::number(r.rows_after))),
            );
            pressed = footer(d, kit::words::NEW_TAB, "Build gap ladder", problem.as_deref(), None);
        });
        rects.buttons = pressed.rects;
        self.gap.rects = rects;
        if pressed.main {
            if let Ok((title, source)) = made {
                self.create_tab_from_source_with(title, source, Vec::new(), formats, None);
            }
        }
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: None }
    }
}
