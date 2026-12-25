//! The data-quality scorecard (Phase 6 P4): rules over the open tab, a pass percentage for each,
//! the overall score with its Green, Amber or Red, the first failing rows of each failing rule, and
//! the scorecard (or a rule's failing rows) as a tab.

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::dq::*;
use micro_parquet::models::DqView;
use micro_parquet::tab_jobs::{DqJobResult, DqRequest, DqShown};

#[derive(Clone, Debug, Default)]
pub struct DqRects {
    pub fields: Vec<(String, egui::Rect)>,
    pub buttons: Vec<(String, egui::Rect)>,
    pub rows: Vec<(String, egui::Rect)>,
    pub banner: Option<egui::Rect>,
    pub result: Option<egui::Rect>,
}

/// The rule being typed before "Add rule".
#[derive(Clone, Debug)]
pub struct DqDraft {
    pub kind: usize,
    pub name: String,
    pub col: String,
    pub col2: String,
    pub op: DqCompare,
    pub min: String,
    pub max: String,
    pub values: String,
    pub use_map: bool,
    pub gl: String,
    pub tol: String,
}

impl Default for DqDraft {
    fn default() -> Self {
        Self { kind: 0, name: String::new(), col: String::new(), col2: String::new(), op: DqCompare::Ge, min: String::new(), max: String::new(), values: String::new(), use_map: false, gl: String::new(), tol: "0.1".to_string() }
    }
}

/// The kinds in the order of the "Kind" list.
pub const DQ_KINDS: [&str; 7] = ["Completeness", "Uniqueness", "Type validity", "Range", "Consistency", "Allowed values", "Control total"];

pub struct DqState {
    pub set: DqRuleSet,
    pub opened_from: String,
    pub saved: Vec<String>,
    pub draft: DqDraft,
    pub green_text: String,
    pub amber_text: String,
    /// The last checks: the tab they ran on and what they found.
    pub shown: Option<(u64, DqShown)>,
    pub token: u64,
    pub waiting: bool,
    pub message: Option<(bool, String)>,
    pub rects: DqRects,
}

impl Default for DqState {
    fn default() -> Self {
        let set = DqRuleSet::default();
        Self { green_text: format!("{}", set.green_min), amber_text: format!("{}", set.amber_min), set, opened_from: String::new(), saved: Vec::new(), draft: DqDraft::default(), shown: None, token: 0, waiting: false, message: None, rects: DqRects::default() }
    }
}

fn number(t: &str) -> Option<f64> {
    t.trim().replace(',', "").parse::<f64>().ok().filter(|v| v.is_finite())
}

impl MicroParquetApp {
    pub(crate) fn open_dq(&mut self) {
        self.dq.saved = list_rulesets(&dq_dir());
        if self.dq.set.rules.is_empty() && self.dq.opened_from.is_empty() {
            // start from the sample set, so the first run has something to show
            if let Ok(s) = load_ruleset(&dq_dir(), "sample") {
                self.dq_take_set(s);
            }
        }
        self.dq.message = None;
        self.active_tool = ActiveToolModal::DqScorecard;
    }

    fn dq_take_set(&mut self, s: DqRuleSet) {
        self.dq.green_text = format!("{}", s.green_min);
        self.dq.amber_text = format!("{}", s.amber_min);
        self.dq.opened_from = s.name.clone();
        self.dq.set = s;
        self.dq.shown = None;
    }

    fn dq_msg(&mut self, error: bool, text: impl Into<String>) {
        self.dq.message = Some((error, text.into()));
    }

    /// The set as the dialog holds it (the thresholds as typed), checked.
    fn dq_current(&self) -> Result<DqRuleSet, String> {
        let mut s = self.dq.set.clone();
        s.green_min = number(&self.dq.green_text).ok_or_else(|| "Type the Green threshold as a number (for example 98).".to_string())?;
        s.amber_min = number(&self.dq.amber_text).ok_or_else(|| "Type the Amber threshold as a number (for example 95).".to_string())?;
        s.check().map_err(|e| format!("{:#}", e))?;
        Ok(s)
    }

    fn dq_draft_rule(&self) -> Result<DqRule, String> {
        let d = &self.dq.draft;
        let need = |c: &String, what: &str| if c.trim().is_empty() { Err(format!("Choose the {} column.", what)) } else { Ok(c.clone()) };
        let opt = |t: &str, what: &str| -> Result<Option<f64>, String> { if t.trim().is_empty() { Ok(None) } else { number(t).map(Some).ok_or_else(|| format!("The {} must be a number.", what)) } };
        let kind = match d.kind {
            0 => DqKind::Completeness { column: need(&d.col, "")? },
            1 => {
                let mut cols = vec![need(&d.col, "key")?];
                if !d.col2.trim().is_empty() {
                    cols.push(d.col2.clone());
                }
                DqKind::Uniqueness { columns: cols }
            }
            2 => DqKind::TypeValidity { column: need(&d.col, "")? },
            3 => DqKind::Range { column: need(&d.col, "")?, min: opt(&d.min, "minimum")?, max: opt(&d.max, "maximum")? },
            4 => DqKind::Consistency { left: need(&d.col, "first")?, op: d.op, right: need(&d.col2, "second")? },
            5 => DqKind::AllowedValues { column: need(&d.col, "")?, values: d.values.split(['\n', ';', ',']).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect(), code_map: if d.use_map { Some("cl_code_map".to_string()) } else { None }, case_insensitive: true },
            _ => DqKind::ControlTotal { column: need(&d.col, "")?, gl_total: number(&d.gl).ok_or_else(|| "Type the GL figure as a number.".to_string())?, tolerance_pct: number(&d.tol).filter(|v| *v >= 0.0).ok_or_else(|| "Type the tolerance in percent (0 or more).".to_string())? },
        };
        let rule = DqRule { name: d.name.trim().to_string(), kind };
        let mut one = DqRuleSet { rules: vec![rule.clone()], ..Default::default() };
        one.name = "x".to_string();
        one.check().map_err(|e| format!("{:#}", e))?;
        Ok(rule)
    }

    fn dq_run(&mut self) {
        let set = match self.dq_current() {
            Ok(s) => s,
            Err(e) => return self.dq_msg(true, e),
        };
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return self.dq_msg(true, "Open the tab to check first.");
        };
        self.dq.token += 1;
        self.dq.waiting = true;
        let req = DqRequest { tab_id: tab.id, token: self.dq.token, source: tab.source.clone(), steps: Vec::new(), rules: set, temp_dir: self.paths.temp_dir.clone() };
        self.jobs.submit(JobKey::tab(JobKind::Dq, tab.id), "Checking the data quality", false, move |ctx| micro_parquet::tab_jobs::compute_dq_job(req, ctx).map(|r| JobOutput::Dq(Box::new(r))));
        self.dq_msg(false, "Checking\u{2026}");
    }

    pub(crate) fn apply_dq_result(&mut self, r: DqJobResult) {
        if r.token != self.dq.token {
            return;
        }
        self.dq.waiting = false;
        match r.shown {
            Ok(s) => {
                let tail = match (&s.result.overall, s.result.rating.as_str()) {
                    (Some(o), g) => format!("Overall score {}% ({}).", format_with_commas(*o, 2), g),
                    _ => "No rule had rows to check.".to_string(),
                };
                self.dq.shown = Some((r.tab_id, s));
                self.dq_msg(false, tail);
            }
            Err(e) => {
                self.dq.shown = None;
                self.dq_msg(true, e);
            }
        }
    }

    pub(crate) fn dq_failed(&mut self, msg: String) {
        self.dq.waiting = false;
        self.dq_msg(true, msg);
    }

    /// A tab for the scorecard or the failing rows of one rule, from the rules that were run.
    fn dq_open_tab(&mut self, view: DqView) {
        let Some((tab_id, _)) = &self.dq.shown else {
            return;
        };
        let Some(tab) = self.tabs.iter().find(|t| t.id == *tab_id) else {
            return self.dq_msg(true, "The tab that was checked is not open any more. Run the checks again.");
        };
        let set = match self.dq_current() {
            Ok(s) => s,
            Err(e) => return self.dq_msg(true, e),
        };
        let source = TabSource::DqScorecard { source: Box::new(tab.source.clone()), steps: Vec::new(), rules: Box::new(set.clone()), view };
        let (title, formats) = match view {
            DqView::Scorecard => ("Data-quality scorecard".to_string(), [("Pass %".to_string(), ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals: 2 })].into_iter().collect()),
            DqView::Failing(i) => (format!("Failing: {}", set.rules.get(i).map(|r| r.title()).unwrap_or_default()), HashMap::new()),
        };
        self.create_tab_from_source_with(title, source, Vec::new(), formats, None);
    }

    fn dq_save(&mut self) {
        match self.dq_current() {
            Ok(mut s) => {
                s.name = self.dq.set.name.clone();
                match save_ruleset(&dq_dir(), &s) {
                    Ok(p) => {
                        self.dq.opened_from = s.name.clone();
                        self.dq.set = s;
                        self.dq.saved = list_rulesets(&dq_dir());
                        self.dq_msg(false, format!("Saved the rule set as {}.", p.display()));
                    }
                    Err(e) => self.dq_msg(true, format!("{:#}", e)),
                }
            }
            Err(e) => self.dq_msg(true, e),
        }
    }

    pub(crate) fn render_dq_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut rects = DqRects::default();
        let (mut open, mut close) = (true, false);
        #[derive(Clone)]
        enum Act {
            Add,
            Remove(usize),
            Save,
            Open(String),
            Run,
            OpenScorecard,
            OpenFailing(usize),
        }
        let mut act: Option<Act> = None;
        let title = format!("{}  Data-quality scorecard", theme::ph::SCALES);
        let no_table = self.tabs.is_empty();
        theme::modal(&title).large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            // the two halves both ask for things
            let act = std::cell::RefCell::new(&mut act);
            let rects = std::cell::RefCell::new(&mut rects);
            let field = |name: &str, r: egui::Response| rects.borrow_mut().fields.push((name.to_string(), r.rect));
            let button = |name: &str, r: egui::Response, what: Act| {
                rects.borrow_mut().buttons.push((name.to_string(), r.rect));
                if r.clicked() {
                    **act.borrow_mut() = Some(what);
                }
            };
            let (set, draft, saved) = (&mut self.dq.set, &mut self.dq.draft, &self.dq.saved);
            let (green, amber, opened, shown, message) = (&mut self.dq.green_text, &mut self.dq.amber_text, &self.dq.opened_from, &self.dq.shown, &self.dq.message);
            d.split(
                None,
                true,
                |ui| {
                    if set.sample {
                        let r = ui.scope(|ui| kit::strip(ui, kit::Tone::Look, "Sample parameters: this rule set is marked sample. Confirm its rules and thresholds before the score goes into a paper."));
                        rects.borrow_mut().banner = Some(r.response.rect);
                        kit::gap(ui);
                    }
                    kit::side_by_side(ui, 2, |cols| {
                        field("Rule set name", kit::text_box(&mut cols[0], "Rule set", &mut set.name));
                        let ui = &mut cols[1];
                        kit::label(ui, "Saved rule sets");
                        let w = ui.available_width();
                        let r = crate::ui::kit::controls::combo::from_id_salt("dq_open").width(w).selected_text("Open a rule set").show_ui(ui, |ui| {
                            for n in saved {
                                if ui.selectable_label(n == opened, n).clicked() {
                                    **act.borrow_mut() = Some(Act::Open(n.clone()));
                                }
                            }
                        });
                        rects.borrow_mut().buttons.push(("Open a rule set".to_string(), r.response.rect));
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |cols| {
                        field("Green", kit::mono_box(&mut cols[0], "Green from (%)", green));
                        field("Amber", kit::mono_box(&mut cols[1], "Amber from (%)", amber));
                    });
                    kit::gap(ui);
                    kit::label(ui, "Rules");
                    if set.rules.is_empty() {
                        kit::note(ui, "No rule yet. Add one below.");
                    }
                    for (i, rule) in set.rules.iter_mut().enumerate() {
                        let row = ui.horizontal(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                button(&format!("Remove rule {}", i + 1), ui.button("Remove"), Act::Remove(i));
                                let hint = rule.kind.describe();
                                field(&format!("Rule name {}", i + 1), ui.add(egui::TextEdit::singleline(&mut rule.name).desired_width(ui.available_width()).hint_text(hint)));
                            });
                        });
                        kit::note(ui, format!("{}: {}", rule.kind.label(), rule.kind.describe()));
                        rects.borrow_mut().rows.push((format!("Rule {}", i + 1), row.response.rect));
                    }
                    kit::gap(ui);
                    kit::label(ui, "Add a rule");
                    egui::Frame::NONE.stroke(theme::line(theme::tokens(ui.visuals().dark_mode).border)).corner_radius(theme::AC_CARD_RADIUS).inner_margin(theme::AC_CARD_PAD).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        let kinds: Vec<(usize, String)> = DQ_KINDS.iter().enumerate().map(|(i, k)| (i, k.to_string())).collect();
                        kit::side_by_side(ui, 2, |c| {
                            field("Kind", kit::choice_box(&mut c[0], "dq_kind", "Kind", &mut draft.kind, &kinds));
                            field("Rule name", kit::text_box(&mut c[1], "Name (optional)", &mut draft.name));
                        });
                        kit::gap(ui);
                        let column = |ui: &mut egui::Ui, id: &str, name: &str, cur: &mut String, none: Option<&str>| field(name, kit::column_box(ui, id, name, cur, &cols, none));
                        match draft.kind {
                            0 | 2 | 6 => column(ui, "dq_c1", "Column", &mut draft.col, None),
                            1 => kit::side_by_side(ui, 2, |c| {
                                column(&mut c[0], "dq_c1", "Key", &mut draft.col, None);
                                column(&mut c[1], "dq_c2", "Second key", &mut draft.col2, Some(kit::words::NONE));
                            }),
                            3 => kit::side_by_side(ui, 3, |c| {
                                column(&mut c[0], "dq_c1", "Column", &mut draft.col, None);
                                field("Minimum", kit::mono_box(&mut c[1], "Minimum", &mut draft.min));
                                field("Maximum", kit::mono_box(&mut c[2], "Maximum", &mut draft.max));
                            }),
                            4 => kit::side_by_side(ui, 3, |c| {
                                column(&mut c[0], "dq_c1", "Column", &mut draft.col, None);
                                let ops: Vec<(DqCompare, String)> = [DqCompare::Ge, DqCompare::Le, DqCompare::Eq].map(|o| (o, o.label().to_string())).to_vec();
                                field("Comparison", kit::choice_box(&mut c[1], "dq_op", "Must be", &mut draft.op, &ops));
                                column(&mut c[2], "dq_c2", "Than column", &mut draft.col2, None);
                            }),
                            5 => {
                                kit::side_by_side(ui, 2, |c| {
                                    column(&mut c[0], "dq_c1", "Column", &mut draft.col, None);
                                    field("Allowed values", kit::text_box(&mut c[1], "Allowed values, a comma between", &mut draft.values));
                                });
                                field("CL code map", crate::ui::kit::controls::checkbox(ui, &mut draft.use_map, "Or the codes of the CL code map"));
                            }
                            _ => kit::side_by_side(ui, 3, |c| {
                                column(&mut c[0], "dq_c1", "Column", &mut draft.col, None);
                                field("GL figure", kit::mono_box(&mut c[1], "GL figure", &mut draft.gl));
                                field("Tolerance", kit::mono_box(&mut c[2], "Tolerance %", &mut draft.tol));
                            }),
                        }
                        kit::gap(ui);
                        button("Add rule", ui.button("Add rule"), Act::Add);
                    });
                },
                |ui| {
                    kit::label(ui, "RESULT");
                    if let Some((is_err, text)) = message {
                        kit::strip(ui, if *is_err { kit::Tone::Stopped } else { kit::Tone::Good }, text);
                        kit::gap(ui);
                    }
                    let Some((_, shown)) = shown else {
                        kit::note(ui, "Press Run checks to see how many rows pass each rule. Every rule is measured on the table as loaded from its file, before its steps.");
                        return;
                    };
                    let r = ui.scope(|ui| {
                        let res = &shown.result;
                        let dash = || "\u{2014}".to_string();
                        let percent = |p: Option<f64>| p.map(|p| format!("{}%", format_with_commas(p, 2))).unwrap_or_else(dash);
                        let tone = |rating: &str| match rating {
                            "Green" => kit::Tone::Good,
                            "Red" => kit::Tone::Stopped,
                            _ => kit::Tone::Look,
                        };
                        kit::strip(ui, tone(&res.rating), &format!("{OVERALL_LABEL}: {}  \u{b7}  {}", percent(res.overall), res.rating));
                        kit::gap(ui);
                        let rows: Vec<Vec<kit::Cell>> = res
                            .rules
                            .iter()
                            .map(|r| {
                                let end = match &r.control {
                                    Some(c) if c.pass => kit::Cell::toned("Pass", kit::Tone::Good),
                                    Some(c) => kit::Cell::toned(format!("Fail ({})", format_with_commas(c.difference, 2)), kit::Tone::Stopped),
                                    None => kit::Cell::text(""),
                                };
                                let failing = if r.control.is_some() { dash() } else { format_with_commas(r.failing as f64, 0) };
                                vec![kit::Cell::text(&r.name), kit::Cell::number(r.checked.map(|c| format_with_commas(c as f64, 0)).unwrap_or_else(dash)), kit::Cell::number(failing), kit::Cell::number(percent(r.pass_pct)), end]
                            })
                            .collect();
                        kit::grid(ui, &["Rule", "Rows checked", "Rows failing", "Pass %", "Result"], &rows, None);
                        kit::gap(ui);
                        button("Open scorecard as tab", ui.button("Open scorecard as tab"), Act::OpenScorecard);
                        for (i, preview) in &shown.previews {
                            let Some(rr) = res.rules.get(*i) else { continue };
                            kit::gap(ui);
                            kit::label(ui, &format!("{}: first {} of {} failing row(s)", rr.name, preview.height(), rr.failing_rows.len()));
                            for r in 0..preview.height() {
                                let line = preview.get_columns().iter().map(|c| format!("{}={}", c.name(), c.get(r).map(|v| v.to_string().trim_matches('"').to_string()).unwrap_or_default())).collect::<Vec<_>>().join("  \u{b7}  ");
                                ui.add(egui::Label::new(theme::mono(line)).truncate());
                            }
                            button(&format!("Open failing rows {}", i + 1), ui.button("Open failing rows as tab"), Act::OpenFailing(*i));
                        }
                        for rr in res.rules.iter().filter(|r| r.failing_rows.is_empty() && !r.examples.is_empty()) {
                            kit::gap(ui);
                            kit::note(ui, format!("{}: values that could not be read: {}", rr.name, rr.examples.join(" | ")));
                        }
                    });
                    rects.borrow_mut().result = Some(r.response.rect);
                },
            );
            d.footer_note("Only reads the table. Nothing is changed.", |ui| {
                let b = ui.add_enabled_ui(!no_table, |ui| theme::primary_button(ui, "Run checks")).inner.on_disabled_hover_text("Open a table first.");
                button("Run checks", b, Act::Run);
                button("Save rule set", ui.button("Save rule set"), Act::Save);
                let c = ui.button("Close");
                rects.borrow_mut().buttons.push(("Close".to_string(), c.rect));
                close = c.clicked();
            });
        });
        close |= !open;
        match act {
            Some(Act::Add) => match self.dq_draft_rule() {
                Ok(r) => {
                    self.dq.set.rules.push(r);
                    self.dq.shown = None;
                    self.dq.draft.name.clear();
                    self.dq_msg(false, "Added the rule.");
                }
                Err(e) => self.dq_msg(true, e),
            },
            Some(Act::Remove(i)) => {
                if i < self.dq.set.rules.len() {
                    self.dq.set.rules.remove(i);
                    self.dq.shown = None;
                }
            }
            Some(Act::Save) => self.dq_save(),
            Some(Act::Open(n)) => match load_ruleset(&dq_dir(), &n) {
                Ok(s) => {
                    self.dq_take_set(s);
                    self.dq_msg(false, format!("Opened the rule set '{}'.", n));
                }
                Err(e) => self.dq_msg(true, format!("{:#}", e)),
            },
            Some(Act::Run) => self.dq_run(),
            Some(Act::OpenScorecard) => self.dq_open_tab(DqView::Scorecard),
            Some(Act::OpenFailing(i)) => self.dq_open_tab(DqView::Failing(i)),
            None => {}
        }
        self.dq.rects = rects;
        ModalOutcome { close, step: None }
    }
}
