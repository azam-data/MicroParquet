//! Top movers (Phase 13): Banking ▸ Reports ▸ "Top movers". One click on a tab with a date column and a balance gives, for each
//! month, the lines whose balance moved most against the start of the year, the previous month or the same month last year. The date, balance and line columns are guessed from the tab;
//! the dialog only asks to confirm them.

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::movers::{guess, movers_formats, MoversSpec, DEFAULT_MONTHS, DEFAULT_TOP};

/// What the dialog drew, for the render tests.
#[derive(Clone, Debug, Default)]
pub struct MoversRects {
    pub combos: Vec<(String, egui::Rect)>,
    pub fields: Vec<(String, egui::Rect)>,
    pub buttons: Vec<(String, egui::Rect)>,
}

pub struct MoversState {
    pub date: String,
    pub bal: String,
    pub key1: String,
    /// Empty: one key only.
    pub key2: String,
    pub top_text: String,
    pub months_text: String,
    pub basis: micro_parquet::movers::Basis,
    /// The tab the columns were guessed for.
    pub guessed_for: Option<u64>,
    pub rects: MoversRects,
}

impl Default for MoversState {
    fn default() -> Self {
        MoversState { date: String::new(), bal: String::new(), key1: String::new(), key2: String::new(), top_text: DEFAULT_TOP.to_string(), months_text: DEFAULT_MONTHS.to_string(), basis: micro_parquet::movers::Basis::default(), guessed_for: None, rects: MoversRects::default() }
    }
}

fn whole(t: &str) -> Option<usize> {
    t.trim().parse::<usize>().ok()
}

impl MicroParquetApp {
    pub(crate) fn open_movers(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            self.status_message = "Open the tab with the balances first.".to_string();
            return;
        };
        // a new tab gets a new guess; the same tab keeps what the banker chose
        if self.movers.guessed_for != Some(tab.id) {
            let cols: Vec<(String, polars::prelude::DataType)> = tab.cached_slice.get_columns().iter().map(|c| (c.name().to_string(), c.dtype().clone())).collect();
            let g = guess(&cols);
            self.movers.date = g.date_col;
            self.movers.bal = g.bal_col;
            self.movers.key1 = g.key_cols.first().cloned().unwrap_or_default();
            self.movers.key2 = String::new();
            self.movers.guessed_for = Some(tab.id);
        }
        self.active_tool = ActiveToolModal::TopMovers;
    }

    /// The settings the dialog holds, or the first thing that is missing.
    pub(crate) fn movers_spec(&self) -> Result<MoversSpec, String> {
        let m = &self.movers;
        let top = whole(&m.top_text).ok_or_else(|| "Type how many movers to list for each month as a whole number (for example 10).".to_string())?;
        let months = whole(&m.months_text).ok_or_else(|| "Type how many months to list as a whole number (0 lists every month).".to_string())?;
        let mut keys = vec![m.key1.clone()];
        if !m.key2.trim().is_empty() {
            keys.push(m.key2.clone());
        }
        let spec = MoversSpec { date_col: m.date.clone(), bal_col: m.bal.clone(), key_cols: keys, top, months, basis: m.basis };
        spec.check().map_err(|e| format!("{:#}", e))?;
        Ok(spec)
    }

    /// The tab the dialog would make, or why it cannot yet.
    pub(crate) fn movers_source(&self) -> Result<TabSource, String> {
        let Some(t) = self.tabs.get(self.active_tab) else {
            return Err("Open the tab with the balances first.".to_string());
        };
        let spec = self.movers_spec()?;
        let exec = t.exec_steps.min(t.steps.len());
        Ok(TabSource::TopMovers { source: Box::new(t.source.clone()), steps: t.steps[..exec].to_vec(), spec })
    }

    pub(crate) fn render_movers_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let (mut open, mut close, mut build) = (true, false, false);
        let mut rects = MoversRects::default();
        let columns: Vec<String> = self.tabs.get(self.active_tab).map(|t| t.available_columns()).unwrap_or_default();
        let made = self.movers_source();
        let problem = made.as_ref().err().cloned();
        let view = self.live_result(ctx, made.map(|s| (s, movers_formats())));
        let title = format!("{}  Top movers", theme::ph::TREND_UP);
        theme::modal(&title).large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            d.split(
                None,
                true,
                |ui| {
                    let mut pick = |ui: &mut egui::Ui, name: &str, label: &str, id: &str, cur: &mut String, optional: bool| {
                        let r = kit::column_box(ui, id, label, cur, &columns, optional.then_some(kit::words::NONE));
                        rects.combos.push((name.to_string(), r.rect));
                    };
                    kit::side_by_side(ui, 2, |cols| {
                        pick(&mut cols[0], "Date:", "Date", "movers_date", &mut self.movers.date, false);
                        pick(&mut cols[1], "Balance:", "Balance", "movers_bal", &mut self.movers.bal, false);
                    });
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |cols| {
                        pick(&mut cols[0], "Line:", "Line", "movers_key1", &mut self.movers.key1, false);
                        pick(&mut cols[1], "Second line column (optional):", "Second line column (optional)", "movers_key2", &mut self.movers.key2, true);
                    });
                    kit::gap(ui);
                    kit::label(ui, "Compare each month with");
                    let options = micro_parquet::movers::Basis::ALL.map(|b| (b, b.label()));
                    let places = crate::ui::kit::buttons::segments(ui, &mut self.movers.basis, &options);
                    rects.combos.push(("Compare with:".to_string(), places.into_iter().fold(egui::Rect::NOTHING, |a, r| a.union(r))));
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |cols| {
                        rects.fields.push(("Top".to_string(), kit::mono_box(&mut cols[0], "Movers per month", &mut self.movers.top_text).rect));
                        rects.fields.push(("Months".to_string(), kit::mono_box(&mut cols[1], "Latest months (0 = all)", &mut self.movers.months_text).rect));
                    });
                    kit::gap(ui);
                    kit::note(ui, "Each line's balance on the month's last date with data is set against the date chosen above. A line that was not there before is marked New, one that is gone Closed.");
                },
                |ui| view.show_with(ui, |r| format!("{} movers", kit::number(r.rows_after))),
            );
            d.footer_note(kit::words::NEW_TAB, |ui| {
                let b = ui.add_enabled_ui(problem.is_none(), |ui| theme::primary_button(ui, "Show top movers")).inner.on_disabled_hover_text(problem.clone().unwrap_or_default());
                rects.buttons.push(("Show top movers".to_string(), b.rect));
                build = b.clicked();
                let c = ui.button(kit::words::CANCEL);
                rects.buttons.push(("Cancel".to_string(), c.rect));
                close = c.clicked();
            });
        });
        close |= !open;
        self.movers.rects = rects;
        if build {
            if let Ok(source) = self.movers_source() {
                self.create_tab_from_source_with("Top movers".to_string(), source, Vec::new(), movers_formats(), None);
                close = true;
            }
        }
        ModalOutcome { close, step: None }
    }
}
