//! The model's set-up as one step-by-step window (UI revamp): Tables, Links, Key check, Calendar, As-of date, Measures. Each step is the
//! dialog it always was; they share one title (so one window position) and a strip of steps on top that says what is done and what is
//! still to do, with Back and Next at the bottom. Nothing about a link, a key check or a measure changed.

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::model::LinkStatus;
use micro_parquet::workspace::{self as ws, ModelProgress, ModelStep, StepInfo, StepState};

/// The title every step of the set-up has, so the window stays where it is when the step changes.
pub const MODEL_SETUP_TITLE: &str = "Model set-up";

/// The line at the left of the set-up's buttons.
pub const SAVED_WITH: &str = "Saved with the project.";

/// The set-up window at a step: the steps at the left, "Step 2 of 6" beside the title.
pub(crate) fn setup_window<'a>(step: ModelStep) -> theme::Dialog<'a> {
    let n = ModelStep::ALL.iter().position(|s| *s == step).unwrap_or(0) + 1;
    theme::modal(MODEL_SETUP_TITLE).large().beside(format!("Step {n} of {}", ModelStep::ALL.len()))
}

/// The steps at the left of the set-up window: done steps with a tick, a step with a problem with a warning.
pub(crate) struct FlowNav {
    infos: Vec<StepInfo>,
    pub(crate) current: ModelStep,
    goto: Option<ModelStep>,
    rects: Vec<(String, egui::Rect)>,
}

impl FlowNav {
    pub(crate) fn draw(&mut self, ui: &mut egui::Ui) {
        for info in &self.infos {
            let tone = match info.state {
                StepState::Done => Some(kit::Tone::Good),
                StepState::Problem => Some(kit::Tone::Look),
                StepState::Todo | StepState::Optional => None,
            };
            let on = info.step == self.current;
            let r = kit::nav_item(ui, info.step.label(), &info.note, tone, on);
            self.rects.push((info.step.label().to_string(), r.rect));
            if r.clicked() && !on {
                self.goto = Some(info.step);
            }
        }
    }
}

impl MicroParquetApp {
    /// How far the set-up has got (from the open tabs and the project's model).
    pub(crate) fn model_progress(&self) -> ModelProgress {
        let m = &self.project.model;
        let links = &m.links;
        let mut p = ModelProgress {
            tables: self.tabs.iter().filter(|t| !self.chart_tabs.contains_key(&t.id) && !matches!(t.source, TabSource::Unavailable { .. })).count(),
            links: links.len(),
            calendar: m.calendar.is_some(),
            as_of_chosen: m.as_of != micro_parquet::model::AsOf::Latest,
            measures: m.measures.len(),
            ..Default::default()
        };
        for l in links {
            let runtime = self.project.model_ui.runtime.get(&(l.data_tab.clone(), l.lookup_tab.clone()));
            if runtime.is_some_and(|r| !matches!(r.status, LinkStatus::Checking)) {
                p.checked += 1;
            }
            match self.model_status_of(l) {
                s if s.is_broken() => p.broken += 1,
                LinkStatus::OkUnmatched(_) => p.unmatched += 1,
                _ => {}
            }
        }
        p
    }

    pub(crate) fn model_step_infos(&self) -> Vec<StepInfo> {
        ws::model_steps(&self.model_progress())
    }

    fn model_step_tool(step: ModelStep) -> ActiveToolModal {
        match step {
            ModelStep::Tables => ActiveToolModal::ModelTables,
            ModelStep::Links => ActiveToolModal::ModelLinks,
            ModelStep::KeyCheck => ActiveToolModal::ModelKeyCheck,
            ModelStep::Calendar => ActiveToolModal::ModelCalendar,
            ModelStep::AsOf => ActiveToolModal::ModelAsOf,
            ModelStep::Measures => ActiveToolModal::ModelMeasures,
        }
    }

    /// Opens the set-up at a step (none: the first that still needs something). Without a project it says so, as the dialogs always did.
    pub(crate) fn open_model_flow(&mut self, step: Option<ModelStep>) {
        if !self.project.active {
            self.active_tool = ActiveToolModal::ModelNoProject;
            return;
        }
        let step = step.unwrap_or_else(|| ws::first_open_step(&self.model_step_infos()));
        self.project.model_ui.draft = None;
        self.active_tool = Self::model_step_tool(step);
    }

    /// The steps at the left of the set-up window, for the step it shows.
    pub(crate) fn flow_nav(&mut self, current: ModelStep) -> FlowNav {
        self.ws.flow_rects.clear();
        FlowNav { infos: self.model_step_infos(), current, goto: None, rects: Vec::new() }
    }

    /// After the window is drawn: the step that was pressed opens next.
    pub(crate) fn flow_done(&mut self, nav: FlowNav) {
        if nav.goto.is_some() {
            self.ws.flow_goto = nav.goto;
        }
        self.ws.flow_rects.extend(nav.rects);
    }

    /// Back and Next at the end of a step's buttons.
    /// Next first: a dialog's footer runs from the right (Close, Back, Next).
    pub(crate) fn model_flow_footer(&mut self, ui: &mut egui::Ui, current: ModelStep) {
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        if let Some(next) = current.next() {
            let b = theme::primary_button(ui, format!("Next: {} \u{203a}", next.label()));
            rects.push(("Next".to_string(), b.rect));
            if b.clicked() {
                self.ws.flow_goto = Some(next);
            }
        }
        if let Some(prev) = current.previous() {
            let b = ui.button(format!("\u{2039} Back: {}", prev.label()));
            rects.push(("Back".to_string(), b.rect));
            if b.clicked() {
                self.ws.flow_goto = Some(prev);
            }
        }
        self.ws.flow_rects.extend(rects);
    }

    /// The step the owner asked for with the strip or Back / Next (applied once the dialog is drawn).
    pub(crate) fn apply_flow_goto(&mut self) {
        if let Some(step) = self.ws.flow_goto.take() {
            self.open_model_flow(Some(step));
        }
    }

    /// Step 1: the tables the model works on.
    pub(crate) fn render_model_tables_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let tk = *theme::tokens(self.dark_mode);
        let mut close = false;
        let mut open_file = false;
        let rows: Vec<(String, usize, bool)> = self
            .tabs
            .iter()
            .filter(|t| !self.chart_tabs.contains_key(&t.id) && !matches!(t.source, TabSource::Unavailable { .. }))
            .map(|t| {
                let key = self.project.keys.get(&t.id).cloned();
                let linked = key.as_ref().is_some_and(|k| self.project.model.links.iter().any(|l| &l.data_tab == k || &l.lookup_tab == k));
                (t.title.clone(), t.total_rows, linked)
            })
            .collect();
        let mut nav = self.flow_nav(ModelStep::Tables);
        setup_window(ModelStep::Tables).show(ctx, |d| {
            d.split(
                Some(theme::NAV_W),
                false,
                |ui| nav.draw(ui),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label(theme::semibold("Tables").color(tk.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| open_file = theme::xs_button(ui, "Open a file\u{2026}").clicked());
                    });
                    kit::note(ui, "The model links the tables that are open: the data (trial balance, account snapshots) and the lookups (branch master, product master, GL map, customer master, rates).");
                    kit::gap(ui);
                    if rows.is_empty() {
                        kit::strip(ui, kit::Tone::Look, "No table is open yet. Open the data and the lookup files first.");
                    } else {
                        let lines = rows.iter().map(|(title, n, linked)| vec![kit::Cell::text(title), kit::Cell::number(format_with_commas(*n as f64, 0)), if *linked { kit::Cell::toned("Yes", kit::Tone::Good) } else { kit::Cell::muted("Not yet") }]).collect::<Vec<_>>();
                        kit::grid(ui, &["Table", "Rows", "In a link"], &lines, None);
                    }
                },
            );
            d.footer_note(SAVED_WITH, |ui| {
                self.model_flow_footer(ui, ModelStep::Tables);
                close = ui.button("Close").clicked();
            });
        });
        self.flow_done(nav);
        if open_file {
            self.active_tool = ActiveToolModal::None;
            self.switch_view(micro_parquet::workspace::View::Data);
            self.initiate_file_open(false);
        }
        if close {
            self.active_tool = ActiveToolModal::None;
        }
        ModalOutcome { close: false, step: None }
    }
}
