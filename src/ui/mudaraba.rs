//! The Islamic window's Mudaraba profit distribution (Phase 6 P5): Banking ▸ Islamic window ▸
//! "Mudaraba profit distribution". A calculation only: the CRR, the depositors' PSR and the
//! weightages come from `portable_data/islamic/psr_<date>.json`, which the bank's Shariah
//! Supervisory Committee must have approved; a shipped file is a sample and the dialog says so.

use crate::ui::prelude::*;
use crate::ui::pick::{choices, footer, sample_strip, Pressed};
use crate::ui::window_kit as kit;
use micro_parquet::islamic::{load_psr, save_psr_new, MudarabaSpec, PsrFile, Weightage};
use micro_parquet::rules::RuleFile;

#[derive(Clone, Debug, Default)]
pub struct MudRects {
    pub combos: Vec<(String, egui::Rect)>,
    pub fields: Vec<(String, egui::Rect)>,
    pub buttons: Vec<(String, egui::Rect)>,
    pub banner: Option<egui::Rect>,
    pub params: Option<egui::Rect>,
}

/// The parameter editor: the numbers as typed. Saving writes a new file dated today.
#[derive(Clone, Debug, Default)]
pub struct PsrDraft {
    pub crr: String,
    pub psr: String,
    pub source: String,
    pub weightages: Vec<(String, String)>,
    pub message: Option<(bool, String)>,
}

pub struct MudState {
    /// Open while the parameters are being edited ("Edit parameters…").
    pub edit: Option<PsrDraft>,
    pub product_col: String,
    pub balance_col: String,
    /// The rows are daily balances (their sum ÷ the days) instead of an average balance.
    pub daily: bool,
    /// With daily balances: the column that holds the day of each balance.
    pub date_col: String,
    /// Count a missing day as a zero balance (off: a missing day stops the run).
    pub zero_fill: bool,
    pub start: String,
    pub end: String,
    pub income: String,
    pub other: String,
    /// The parameter file in force at the end date: the date it was read for and the result.
    pub params: Option<(String, Result<RuleFile<PsrFile>, String>)>,
    pub rects: MudRects,
}

impl Default for MudState {
    fn default() -> Self {
        Self { edit: None, product_col: String::new(), balance_col: String::new(), daily: false, date_col: String::new(), zero_fill: false, start: String::new(), end: String::new(), income: String::new(), other: "0".to_string(), params: None, rects: MudRects::default() }
    }
}

impl PsrDraft {
    fn from_file(f: Option<&PsrFile>) -> PsrDraft {
        match f {
            Some(f) => PsrDraft { crr: f.crr_pct.to_string(), psr: f.psr_pct.to_string(), source: String::new(), weightages: f.weightages.iter().map(|w| (w.product.clone(), w.weight.to_string())).collect(), message: None },
            None => PsrDraft { weightages: vec![(String::new(), String::new())], ..Default::default() },
        }
    }

    /// The numbers typed, or the first one that is not a number.
    fn to_file(&self) -> Result<PsrFile, String> {
        let num = |t: &str, what: &str| number(t).ok_or_else(|| format!("Type {} as a number.", what));
        let mut weightages = Vec::new();
        for (p, w) in &self.weightages {
            if p.trim().is_empty() && w.trim().is_empty() {
                continue;
            }
            weightages.push(Weightage { product: p.trim().to_string(), weight: num(w, &format!("the weightage of '{}'", p.trim()))? });
        }
        Ok(PsrFile { crr_pct: num(&self.crr, "the CRR (%)")?, psr_pct: num(&self.psr, "the depositors' PSR (%)")?, weightages })
    }
}

fn number(t: &str) -> Option<f64> {
    t.trim().replace(',', "").parse::<f64>().ok().filter(|v| v.is_finite())
}

fn guess(cols: &[String], words: &[&str]) -> String {
    cols.iter().find(|c| words.iter().any(|w| c.to_lowercase().contains(w))).cloned().unwrap_or_default()
}

/// The first and last day of the month before `today`.
fn last_month(today: chrono::NaiveDate) -> (String, String) {
    use chrono::Datelike;
    let first_this = today.with_day(1).unwrap_or(today);
    let last = first_this - chrono::Duration::days(1);
    let first = last.with_day(1).unwrap_or(last);
    (first.format("%Y-%m-%d").to_string(), last.format("%Y-%m-%d").to_string())
}

impl MicroParquetApp {
    pub(crate) fn open_mudaraba(&mut self) {
        let cols = self.tabs.get(self.active_tab).map(|t| t.available_columns()).unwrap_or_default();
        if self.mud.start.trim().is_empty() {
            let (s, e) = last_month(chrono::Local::now().date_naive());
            self.mud.start = s;
            self.mud.end = e;
        }
        if !cols.contains(&self.mud.product_col) {
            self.mud.product_col = guess(&cols, &["product", "scheme", "prod_code"]);
        }
        if !cols.contains(&self.mud.balance_col) {
            self.mud.balance_col = guess(&cols, &["avg", "average", "balance", "amount"]);
        }
        self.mud.params = None;
        self.active_tool = ActiveToolModal::Mudaraba;
    }

    fn refresh_mud_params(&mut self) {
        let key = self.mud.end.trim().to_string();
        if matches!(&self.mud.params, Some((k, _)) if *k == key) {
            return;
        }
        let r = match chrono::NaiveDate::parse_from_str(&key, "%Y-%m-%d") {
            Ok(d) => load_psr(d).map_err(|e| format!("{:#}", e)),
            Err(_) => Err("Type the end date as YYYY-MM-DD (for example 2026-10-31).".to_string()),
        };
        self.mud.params = Some((key, r));
    }

    /// What the dialog would build, or the first thing that is missing.
    pub(crate) fn mudaraba_source(&self) -> Result<(String, TabSource), String> {
        let m = &self.mud;
        let tab = self.tabs.get(self.active_tab).ok_or_else(|| "Open the deposit tab first.".to_string())?;
        let cols = tab.available_columns();
        for (what, c) in [("product code", &m.product_col), ("balance", &m.balance_col)] {
            if c.trim().is_empty() || !cols.contains(c) {
                return Err(format!("Choose the {} column.", what));
            }
        }
        if m.daily && (m.date_col.trim().is_empty() || !cols.contains(&m.date_col)) {
            return Err("Choose the column that holds the day of each balance.".to_string());
        }
        let income = number(&m.income).filter(|v| *v >= 0.0).ok_or_else(|| "Type the investment income of the period as a number (0 or more).".to_string())?;
        let other = number(&m.other).filter(|v| *v >= 0.0).ok_or_else(|| "Type the other investable funds as a number (0 or more).".to_string())?;
        let spec = MudarabaSpec { product_col: m.product_col.clone(), balance_col: m.balance_col.clone(), daily: m.daily, date_col: if m.daily { m.date_col.clone() } else { String::new() }, zero_fill_missing_days: m.daily && m.zero_fill, start: m.start.trim().to_string(), end: m.end.trim().to_string(), income, other_investable: other };
        spec.dates().map_err(|e| format!("{:#}", e))?;
        match &m.params {
            Some((k, Err(e))) if *k == spec.end => return Err(e.clone()),
            _ => {}
        }
        let exec = tab.exec_steps.min(tab.steps.len());
        Ok(("Mudaraba profit distribution".to_string(), TabSource::MudarabaPool { source: Box::new(tab.source.clone()), steps: tab.steps[..exec].to_vec(), spec }))
    }

    fn mudaraba_formats() -> HashMap<String, ColumnFormatSpec> {
        let fmt = |d| ColumnFormatSpec { fmt_type: MetricFormatType::StandardCommas, decimals: d };
        let rate = ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals: 4 };
        [("Average balance", fmt(2)), ("Weighted balance", fmt(2)), ("Profit", fmt(6)), ("Weightage", fmt(2)), ("Indicative rate % p.a.", rate)].into_iter().map(|(k, v)| (k.to_string(), v)).collect()
    }

    /// The parameters in force, and the boxes of new ones: they are saved as a new file dated today, never over an old one.
    fn mudaraba_parameters(&mut self, ui: &mut egui::Ui, rects: &mut MudRects) {
        let today = chrono::Local::now().date_naive();
        kit::label(ui, "Parameters in force");
        let shown = ui.scope(|ui| match &self.mud.params {
            Some((_, Ok(f))) => {
                kit::note(ui, format!("{} as of {}: CRR {}%, depositors' PSR {}%, {} weightage(s).", f.meta.file, f.meta.as_of.format("%Y-%m-%d"), f.data.crr_pct, f.data.psr_pct, f.data.weightages.len()));
                let list: Vec<String> = f.data.weightages.iter().map(|w| format!("{} {}", w.product, w.weight)).collect();
                kit::note(ui, format!("Weightages: {}", list.join(", ")));
                kit::note(ui, format!("Source: {}", f.meta.source));
            }
            Some((_, Err(e))) => kit::strip(ui, kit::Tone::Stopped, e),
            None => {}
        });
        rects.params = Some(shown.response.rect);
        let Some(draft) = self.mud.edit.as_mut() else {
            let b = theme::xs_button(ui, "New parameters\u{2026}").on_hover_text("Type new numbers; they are saved as a new file dated today, and the old files stay.");
            rects.buttons.push(("Edit parameters\u{2026}".to_string(), b.rect));
            if b.clicked() {
                let cur = match &self.mud.params {
                    Some((_, Ok(f))) => Some(f.data.clone()),
                    _ => None,
                };
                self.mud.edit = Some(PsrDraft::from_file(cur.as_ref()));
            }
            return;
        };
        kit::gap(ui);
        kit::side_by_side(ui, 2, |c| {
            rects.fields.push(("CRR (%)".to_string(), kit::mono_box(&mut c[0], "CRR (%)", &mut draft.crr).rect));
            rects.fields.push(("Depositors' PSR (%)".to_string(), kit::mono_box(&mut c[1], "Depositors' PSR (%)", &mut draft.psr).rect));
        });
        kit::gap(ui);
        rects.fields.push(("Source (who approved)".to_string(), kit::text_box(ui, "Source (who approved)", &mut draft.source).rect));
        kit::gap(ui);
        let mut remove: Option<usize> = None;
        kit::side_by_side(ui, 2, |c| {
            kit::label(&mut c[0], "Product code");
            kit::label(&mut c[1], "Weightage");
        });
        for (i, (p, w)) in draft.weightages.iter_mut().enumerate() {
            kit::side_by_side(ui, 2, |c| {
                let a = c[0].add(egui::TextEdit::singleline(p).desired_width(f32::INFINITY));
                rects.fields.push((format!("Product {}", i + 1), a.rect));
                c[1].with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let x = theme::xs_button(ui, "Remove");
                    rects.buttons.push((format!("Remove {}", i + 1), x.rect));
                    if x.clicked() {
                        remove = Some(i);
                    }
                    let b = ui.add(egui::TextEdit::singleline(w).desired_width(f32::INFINITY));
                    rects.fields.push((format!("Weight {}", i + 1), b.rect));
                });
            });
        }
        if let Some(i) = remove {
            draft.weightages.remove(i);
        }
        let (mut save, mut stop) = (false, false);
        ui.horizontal_wrapped(|ui| {
            let mut button = |ui: &mut egui::Ui, name: &str, text: &str| {
                let r = theme::xs_button(ui, text);
                rects.buttons.push((name.to_string(), r.rect));
                r.clicked()
            };
            if button(ui, "+ Add product", "+ Add product") {
                draft.weightages.push((String::new(), String::new()));
            }
            save = button(ui, "Save new file", &format!("Save as psr_{}.json", today.format("%Y-%m-%d")));
            stop = button(ui, "Cancel edit", "Close the new parameters");
        });
        kit::note(ui, format!("The new file applies to periods ending on or after {}; earlier periods keep the file in force then. An existing file of that date is never overwritten.", today.format("%Y-%m-%d")));
        if let Some((bad, m)) = &draft.message {
            kit::strip(ui, if *bad { kit::Tone::Stopped } else { kit::Tone::Good }, m);
        }
        if save {
            match draft.to_file().and_then(|f| save_psr_new(today, &f, &draft.source).map_err(|e| format!("{:#}", e))) {
                Ok(path) => {
                    self.status_message = format!("Saved the parameters as {}.", path.display());
                    self.mud.edit = None;
                    self.mud.params = None;
                }
                Err(e) => draft.message = Some((true, e)),
            }
        } else if stop {
            self.mud.edit = None;
        }
    }

    pub(crate) fn render_mudaraba_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        let mut rects = MudRects::default();
        self.refresh_mud_params();
        let made = self.mudaraba_source();
        let problem = made.as_ref().err().cloned();
        let sample = matches!(&self.mud.params, Some((_, Ok(f))) if f.meta.sample);
        let view = self.live_result(ctx, made.as_ref().map(|(_, s)| (s.clone(), Self::mudaraba_formats())).map_err(String::clone));
        let title = format!("{}  Mudaraba profit distribution", theme::ph::SCALES);
        theme::modal(&title).large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            d.split(
                None,
                true,
                |ui| {
                    if sample {
                        rects.banner = Some(sample_strip(ui, "The PSR file in use is a sample. The method, the weightages and the PSR must be those approved by the bank's Shariah Supervisory Committee before the figures are used."));
                    }
                    let m = &mut self.mud;
                    kit::side_by_side(ui, 2, |c| {
                        rects.combos.push(("Product code".to_string(), kit::column_box(&mut c[0], "mud_prod", "Product code", &mut m.product_col, &cols, None).rect));
                        rects.combos.push(("Balance".to_string(), kit::column_box(&mut c[1], "mud_bal", "Balance", &mut m.balance_col, &cols, None).rect));
                    });
                    kit::gap(ui);
                    let at = choices(ui, "The balance is", &mut m.daily, &[(false, "The average of the period"), (true, "A daily balance")]);
                    for (name, r) in ["Average of the period", "Daily balance"].iter().zip(at) {
                        rects.buttons.push((name.to_string(), r));
                    }
                    if m.daily {
                        kit::note(ui, "Average = sum \u{f7} days, so every day of the period is needed.");
                        rects.combos.push(("Day of the balance".to_string(), kit::column_box(ui, "mud_day", "Day of the balance", &mut m.date_col, &cols, None).rect));
                        let z = crate::ui::kit::controls::checkbox(ui, &mut m.zero_fill, "Count missing days as zero balance").on_hover_text("Off: a product with a missing day stops the run. On: those days count as 0 and the table lists each product with its zero-filled days.");
                        rects.buttons.push(("Count missing days as zero balance".to_string(), z.rect));
                    }
                    let mut pair = |ui: &mut egui::Ui, boxes: [(&str, &str, &mut String); 2]| {
                        kit::gap(ui);
                        kit::side_by_side(ui, 2, |c| {
                            for (ui, (name, label, value)) in c.iter_mut().zip(boxes) {
                                rects.fields.push((name.to_string(), kit::mono_box(ui, label, value).rect));
                            }
                        });
                    };
                    pair(ui, [("Period start (YYYY-MM-DD)", "Period start (YYYY-MM-DD)", &mut m.start), ("Period end (YYYY-MM-DD)", "Period end (YYYY-MM-DD)", &mut m.end)]);
                    pair(ui, [("Investment income of the period", "Investment income", &mut m.income), ("Other investable funds", "Other investable funds", &mut m.other)]);
                    kit::gap(ui);
                    self.mudaraba_parameters(ui, &mut rects);
                    kit::gap(ui);
                    kit::note(ui, "A product with no weightage in the file stops the run and is named.");
                },
                |ui| view.show_with(ui, |r| format!("{} rows", kit::number(r.rows_after))),
            );
            pressed = footer(d, kit::words::NEW_TAB, "Build distribution", problem.as_deref(), None);
        });
        rects.buttons.append(&mut pressed.rects);
        self.mud.rects = rects;
        if pressed.main {
            if let Ok((title, source)) = made {
                self.create_tab_from_source_with(title, source, Vec::new(), Self::mudaraba_formats(), None);
            }
        }
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: None }
    }
}
