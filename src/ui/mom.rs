//! Month-on-month variance (Phase 6 P3): Banking ▸ Treasury & ALM ▸ "MoM variance". Choose the two
//! months' tabs, one or two key columns, the balance (and optionally the rate and a count) and the
//! materiality thresholds; the tool makes the variance table and the commentary as two tabs.

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::models::MomView;
use micro_parquet::mom::{mom_formats, MomSpec, COMMENTARY_COLUMN};

/// What the dialog drew, for the render tests.
#[derive(Clone, Debug, Default)]
pub struct MomRects {
    pub combos: Vec<(String, egui::Rect)>,
    pub fields: Vec<(String, egui::Rect)>,
    pub buttons: Vec<(String, egui::Rect)>,
    /// The commentary box of a commentary tab.
    pub text_box: Option<egui::Rect>,
    pub copy: Option<egui::Rect>,
}

pub struct MomState {
    pub prev_tab: usize,
    pub curr_tab: usize,
    pub key1: String,
    /// Empty: one key only.
    pub key2: String,
    pub bal: String,
    pub rate: String,
    pub count: String,
    pub amount_text: String,
    pub pct_text: String,
    pub scale: NumberDisplayFormat,
    /// The spec a saved run came with (its decimals); the dialog's choices replace the rest.
    pub spec: MomSpec,
    pub rects: MomRects,
}

impl Default for MomState {
    fn default() -> Self {
        let d = MomSpec::default();
        Self { prev_tab: 0, curr_tab: 0, key1: String::new(), key2: String::new(), bal: String::new(), rate: String::new(), count: String::new(), amount_text: format!("{}", d.material_amount), pct_text: format!("{}", d.material_pct), scale: d.scale, spec: d, rects: MomRects::default() }
    }
}

fn guess(cols: &[String], words: &[&str]) -> String {
    cols.iter().find(|c| words.iter().any(|w| c.to_lowercase().contains(w))).cloned().unwrap_or_default()
}

fn number(t: &str) -> Option<f64> {
    t.trim().replace(',', "").parse::<f64>().ok().filter(|v| v.is_finite())
}

impl MicroParquetApp {
    /// Opens the dialog with the open tab as the current month and the one before it as the previous.
    pub(crate) fn open_mom(&mut self) {
        let n = self.tabs.len();
        let curr = self.active_tab.min(n.saturating_sub(1));
        let prev = if curr > 0 { curr - 1 } else { 1.min(n.saturating_sub(1)) };
        self.mom.prev_tab = prev;
        self.mom.curr_tab = curr;
        self.mom_pick_columns();
        // a rate column is the usual wish: pick one when the months have one
        let common = self.mom_common_columns();
        if self.mom.rate.is_empty() {
            self.mom.rate = guess(&common, &["rate", "roi"]);
        }
        self.active_tool = ActiveToolModal::MomVariance;
    }

    fn mom_common_columns(&self) -> Vec<String> {
        let a = self.tabs.get(self.mom.prev_tab).map(|t| t.available_columns()).unwrap_or_default();
        let b = self.tabs.get(self.mom.curr_tab).map(|t| t.available_columns()).unwrap_or_default();
        a.into_iter().filter(|c| b.contains(c)).collect()
    }

    /// Keeps the columns that both months have; guesses the ones that are empty.
    fn mom_pick_columns(&mut self) {
        let common = self.mom_common_columns();
        let keep = |cur: &str, guess: String, allow_empty: bool| -> String {
            if (cur.is_empty() && allow_empty) || common.iter().any(|c| c == cur) {
                cur.to_string()
            } else {
                guess
            }
        };
        let m = &self.mom;
        let key1 = keep(&m.key1, guess(&common, &["product", "scheme", "segment"]), false);
        let bal = keep(&m.bal, guess(&common, &["balance", "outstanding", "amount"]), false);
        let key2 = keep(&m.key2, String::new(), true);
        let rate = keep(&m.rate, String::new(), true);
        let count = keep(&m.count, String::new(), true);
        self.mom.key1 = key1;
        self.mom.key2 = key2;
        self.mom.bal = bal;
        self.mom.rate = rate;
        self.mom.count = count;
    }

    /// The settings the dialog holds, or the first thing that is missing.
    pub(crate) fn mom_spec(&self) -> Result<MomSpec, String> {
        let m = &self.mom;
        let amount = number(&m.amount_text).filter(|v| *v >= 0.0).ok_or_else(|| "Type the materiality amount as a number (for example 50).".to_string())?;
        let pct = number(&m.pct_text).filter(|v| *v >= 0.0).ok_or_else(|| "Type the materiality percentage as a number (for example 5).".to_string())?;
        let opt = |s: &String| if s.trim().is_empty() { None } else { Some(s.clone()) };
        let mut keys = vec![m.key1.clone()];
        if !m.key2.trim().is_empty() {
            keys.push(m.key2.clone());
        }
        let spec = MomSpec { key_cols: keys, bal_col: m.bal.clone(), rate_col: opt(&m.rate), count_col: opt(&m.count), material_amount: amount, material_pct: pct, scale: m.scale, decimals: m.spec.decimals };
        spec.check().map_err(|e| format!("{:#}", e))?;
        Ok(spec)
    }

    /// The two tabs the dialog would make ("MoM commentary", then "MoM variance"), or why it cannot yet.
    pub(crate) fn mom_sources(&self) -> Result<Vec<(String, TabSource)>, String> {
        if self.tabs.len() < 2 {
            return Err("Open the previous month and the current month in two tabs first.".to_string());
        }
        let (Some(p), Some(c)) = (self.tabs.get(self.mom.prev_tab), self.tabs.get(self.mom.curr_tab)) else {
            return Err("The selected previous or current tab no longer exists. Pick both tabs again.".to_string());
        };
        if self.mom.prev_tab == self.mom.curr_tab {
            return Err("Choose two different tabs: the previous month and the current month.".to_string());
        }
        let spec = self.mom_spec()?;
        let make = |view| TabSource::MomVariance { prev_source: Box::new(p.source.clone()), prev_steps: p.steps.clone(), curr_source: Box::new(c.source.clone()), curr_steps: c.steps.clone(), spec: spec.clone(), view };
        let mut tabs = vec![("MoM commentary".to_string(), make(MomView::Commentary)), ("MoM variance".to_string(), make(MomView::Variance))];
        // Phase 11: the bridge (volume, mix and rate; or the balance bridge without a rate column)
        tabs.push(("MoM bridge".to_string(), make(MomView::Bridge)));
        Ok(tabs)
    }

    pub(crate) fn render_mom_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let (mut open, mut close, mut build) = (true, false, false);
        let mut rects = MomRects::default();
        self.mom_pick_columns();
        let made = self.mom_sources();
        let problem = made.as_ref().err().cloned();
        // the variance table is the one shown: the commentary and the bridge are worked out from it
        let view = self.live_result(ctx, made.and_then(|tabs| Ok((tabs.into_iter().nth(1).map(|(_, s)| s).ok_or("Choose the two months.")?, mom_formats(&self.mom_spec()?)))));
        let title = format!("{}  MoM variance", theme::ph::CHART_LINE);
        theme::modal(&title).large().open(&mut open).show(ctx, |d| {
            let titles: Vec<(usize, String)> = self.tabs.iter().enumerate().map(|(i, t)| (i, t.title.clone())).collect();
            let common = self.mom_common_columns();
            d.split(
                None,
                true,
                |ui| {
                    if titles.len() < 2 {
                        kit::strip(ui, kit::Tone::Look, "Open the previous month and the current month in two tabs first.");
                        return;
                    }
                    kit::side_by_side(ui, 2, |cols| {
                        let r = kit::choice_box(&mut cols[0], "mom_prev", "Previous month", &mut self.mom.prev_tab, &titles);
                        rects.combos.push(("Previous-month tab:".to_string(), r.rect));
                        let r = kit::choice_box(&mut cols[1], "mom_curr", "Current month", &mut self.mom.curr_tab, &titles);
                        rects.combos.push(("Current-month tab:".to_string(), r.rect));
                    });
                    kit::gap(ui);
                    let mut pick = |ui: &mut egui::Ui, name: &str, id: &str, cur: &mut String, optional: bool| {
                        let r = kit::column_box(ui, id, name, cur, &common, optional.then_some(kit::words::NONE));
                        rects.combos.push((format!("{name}:"), r.rect));
                    };
                    kit::side_by_side(ui, 2, |cols| {
                        pick(&mut cols[0], "Key", "mom_key1", &mut self.mom.key1, false);
                        pick(&mut cols[1], "Second key (optional)", "mom_key2", &mut self.mom.key2, true);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 3, |cols| {
                        pick(&mut cols[0], "Balance", "mom_bal", &mut self.mom.bal, false);
                        pick(&mut cols[1], "Rate % (optional)", "mom_rate", &mut self.mom.rate, true);
                        pick(&mut cols[2], "Account count (optional)", "mom_cnt", &mut self.mom.count, true);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 3, |cols| {
                        rects.fields.push(("Amount".to_string(), kit::mono_box(&mut cols[0], "Material when it moves by", &mut self.mom.amount_text).rect));
                        let units: Vec<(NumberDisplayFormat, String)> = NumberDisplayFormat::all().iter().map(|f| (*f, f.label().to_string())).collect();
                        rects.combos.push(("Scale".to_string(), kit::choice_box(&mut cols[1], "mom_scale", "In", &mut self.mom.scale, &units).rect));
                        rects.fields.push(("Percent".to_string(), kit::mono_box(&mut cols[2], "or by % of last month", &mut self.mom.pct_text).rect));
                    });
                    kit::gap(ui);
                    kit::note(ui, "Makes three tabs. Variance: balance, rate and yearly interest of each month, with the change split into volume, rate and mix. Commentary: one sentence for each material key. Bridge: the parts that add up to the change (draw it with Chart this).");
                },
                |ui| view.show_with(ui, |r| format!("Variance table: {} rows", kit::number(r.rows_after))),
            );
            d.footer_note("Opens three new tabs. Nothing else changes.", |ui| {
                if titles.len() >= 2 {
                    let b = ui.add_enabled_ui(problem.is_none(), |ui| theme::primary_button(ui, "Build MoM variance")).inner.on_disabled_hover_text(problem.clone().unwrap_or_default());
                    rects.buttons.push(("Build MoM variance".to_string(), b.rect));
                    build = b.clicked();
                }
                let c = ui.button(kit::words::CANCEL);
                rects.buttons.push(("Cancel".to_string(), c.rect));
                close = c.clicked();
            });
        });
        close |= !open;
        self.mom.rects.combos = rects.combos;
        self.mom.rects.fields = rects.fields;
        self.mom.rects.buttons = rects.buttons;
        if build {
            if let Ok(sources) = self.mom_sources() {
                if let Ok(spec) = self.mom_spec() {
                    let formats = mom_formats(&spec);
                    for (title, source) in sources {
                        self.create_tab_from_source_with(title, source, Vec::new(), formats.clone(), None);
                    }
                    close = true;
                }
            }
        }
        ModalOutcome { close, step: None }
    }

    #[cfg(test)]
    pub(crate) fn mom_commentary_text_for_test(&self) -> Option<(String, usize, usize)> {
        self.mom_commentary_text()
    }

    /// The commentary of the active tab as one text, for the box above its table.
    fn mom_commentary_text(&self) -> Option<(String, usize, usize)> {
        let tab = self.tabs.get(self.active_tab)?;
        if !matches!(&tab.source, TabSource::MomVariance { view: MomView::Commentary, .. }) {
            return None;
        }
        // slice-ok: shows the commentary lines of the page; the tab is a small generated table
        let col = tab.cached_slice.column(COMMENTARY_COLUMN).ok()?.str().ok()?;
        let lines: Vec<String> = col.into_iter().flatten().map(str::to_string).collect();
        Some((lines.join("\n"), lines.len(), tab.total_rows))
    }

    /// The commentary tab's text box: the lines in one selectable text and a Copy button.
    pub(crate) fn render_mom_commentary(&mut self, ui: &mut egui::Ui) {
        let Some((text, shown, total)) = self.mom_commentary_text() else {
            return;
        };
        let tk = *theme::tokens(self.dark_mode);
        let mut rects = MomRects::default();
        egui::Frame::NONE.stroke(theme::line(tk.border)).corner_radius(theme::RADIUS_CONTROL).inner_margin(theme::SPACE_S).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::semibold("Commentary"));
                let b = ui.button("Copy");
                rects.copy = Some(b.rect);
                if b.on_hover_text("Copy the commentary to the clipboard").clicked() {
                    ui.ctx().copy_text(text.clone());
                    self.status_message = "Copied the commentary.".to_string();
                }
                if total > shown {
                    ui.label(egui::RichText::new(format!("Showing {} of {} lines; the table below has the rest.", shown, total)).color(tk.muted).size(theme::TEXT_LABEL));
                }
            });
            let mut shown_text = text.as_str();
            let r = ui.add(egui::TextEdit::multiline(&mut shown_text).desired_width(f32::INFINITY).desired_rows(theme::MOM_BOX_ROWS.min(shown.max(1))));
            rects.text_box = Some(r.rect);
        });
        self.mom.rects.text_box = rects.text_box;
        self.mom.rects.copy = rects.copy;
    }
}
