//! v6 T2: the Data page's View tools: Quality and Distribution under the headings, the Formula Bar, the grid's own zoom,
//! Refresh (read the table's files again) and Parameters. Every figure comes from the engine, over the whole table.

use micro_parquet::file_open::{AgainAsk, OpenAsk, SheetCopy};
use super::ShellColours;
use crate::app::{ActiveToolModal, MicroParquetApp};
use crate::ui::theme;
use crate::ui::ModalOutcome;
use micro_parquet::column_profile::ColumnProfile;
use micro_parquet::jobs::{JobKey, JobKind};
use micro_parquet::model::AsOf;
use micro_parquet::model_calendar as mc;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub mod words {
    pub const ZOOM_STATUS: &str = "Grid Zoom:";
    pub const FX: &str = "fx";
    pub const PARAMETERS_TITLE: &str = "Query Parameters";
    pub const AS_OF: &str = "As-of Date";
    pub const AS_OF_LATEST: &str = "Leave blank for the latest data.";
    pub const NO_CALENDAR: &str = "The as-of date is used by the model calendar. Turn it on and link a date column first.";
    pub const OPEN_CALENDAR: &str = "Set up the calendar\u{2026}";
    pub const APPLY: &str = "Apply";
    pub const CANCEL: &str = "Cancel";
    pub const CANNOT_REFRESH: &str = "was copied in when it was opened, so there is nothing to read again. Open the file again to pick up changes.";
}

pub const ZOOM_MIN: u32 = 50;
pub const ZOOM_MAX: u32 = 150;
pub const ZOOM_STEP: u32 = 10;

/// The counts of one tab's columns (`columns` is `None` while they are being counted).
#[derive(Debug)]
pub struct TabProfile {
    pub distinct: bool,
    pub columns: Option<Result<Vec<ColumnProfile>, String>>,
}

#[derive(Debug)]
pub struct DataView {
    pub quality: bool,
    pub distribution: bool,
    pub formula_bar: bool,
    /// The grid's zoom in percent.
    pub zoom: u32,
    pub profiles: HashMap<u64, TabProfile>,
    /// The Parameters window's As-of Date box and its complaint.
    pub as_of_text: String,
    pub as_of_error: String,
}

impl Default for DataView {
    fn default() -> Self {
        // the prototype opens with Quality on and the others off
        Self { quality: true, distribution: false, formula_bar: false, zoom: 100, profiles: HashMap::new(), as_of_text: String::new(), as_of_error: String::new() }
    }
}

impl DataView {
    /// The zoom as a scale factor (1.0 = 100%).
    pub fn factor(&self) -> f32 {
        self.zoom as f32 / 100.0
    }

    pub fn set_zoom(&mut self, percent: i64) {
        self.zoom = percent.clamp(i64::from(ZOOM_MIN), i64::from(ZOOM_MAX)) as u32;
    }
}

/// A snapshot the app made when it opened an Excel, JSON or PDF table (the tab reads this copy, not the file).
fn is_snapshot(path: &Path, temp_dir: &Path) -> bool {
    path.starts_with(temp_dir)
}

/// The files a refresh reads again.
#[derive(Default)]
pub(super) struct FilesToRead {
    pub read: Vec<PathBuf>,
    /// Tables that are a copy with no file to read again, by title.
    pub copies: Vec<String>,
    /// Excel sheets that have to be read into their copies first.
    pub sheets: Vec<SheetCopy>,
}

impl MicroParquetApp {
    /// Counts the active tab's columns on the worker when Quality or Distribution is on and no count is current.
    pub(crate) fn ensure_profile(&mut self) {
        let view = &self.shell6.data.view;
        if !view.quality && !view.distribution {
            return;
        }
        let want = view.distribution;
        let Some(tab) = self.tabs.get(self.active_tab) else { return };
        if view.profiles.get(&tab.id).is_some_and(|p| p.distinct || !want) {
            return;
        }
        let (id, source, temp) = (tab.id, tab.source.clone(), self.paths.temp_dir.clone());
        let steps = tab.steps.get(..tab.exec_steps.min(tab.steps.len())).map(<[_]>::to_vec).unwrap_or_default();
        self.shell6.data.view.profiles.insert(id, TabProfile { distinct: want, columns: None });
        self.jobs.submit(JobKey::tab(JobKind::Profile, id), "Column quality", false, move |ctx| micro_parquet::tab_jobs::compute_profile(id, source, steps, want, temp, ctx));
    }

    /// The Formula Bar (`h-[28px]`): the written form of the last step that ran, to read and copy.
    pub(crate) fn render_formula_bar6(&mut self, ui: &mut egui::Ui, c: &ShellColours) {
        let Some(tab) = self.tabs.get(self.active_tab) else { return };
        let code = match tab.exec_steps.min(tab.steps.len()).checked_sub(1).and_then(|i| tab.steps.get(i)) {
            Some(step) => micro_parquet::steps_lang::write_step(step),
            None => {
                let files: Vec<String> = tab.source.files().iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
                let name = match &tab.import_source_path {
                    Some(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    None => files.join(", "),
                };
                format!("Source = \"{name}\"")
            }
        };
        let (bar, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::DP_FX_H), egui::Sense::hover());
        ui.painter().rect_filled(bar, 0.0, c.surface);
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
        let inner = bar.shrink2(egui::vec2(theme::DP_FX_PAD_X, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = theme::DP_FX_GAP;
            ui.label(egui::RichText::new(words::FX).font(egui::FontId::new(theme::DP_FX_TEXT, theme::family_mono_semibold())).color(c.accent));
            // selectable, so the step can be copied
            ui.add(egui::Label::new(egui::RichText::new(code.as_str()).font(egui::FontId::monospace(theme::DP_FX_CODE_TEXT)).color(c.text)).selectable(true).truncate());
        });
    }

    /// Refresh: reads the active table's files again (an Excel sheet is read into its copy again), then rebuilds every tab that
    /// reads any of them, with the control total taken again from the source.
    pub(crate) fn refresh_data(&mut self) {
        // a table made from other tables takes their steps as they are now
        if let Some(id) = self.tabs.get(self.active_tab).map(|t| t.id) {
            let (done, not) = self.refresh_derived(&self.derived_chain(id));
            self.rebuild_tabs(&done);
            self.shell6.refresh.checked_at = None;
            if let Some(why) = not.first() {
                self.status_message = format!("Not refreshed. {why}");
                return;
            }
        }
        let web = self.web_files(self.active_tab);
        match self.tabs.get(self.active_tab) {
            // a table from the web is read from its page first
            Some(t) if !web.is_empty() => self.start_web_update(web, Some(t.id)),
            _ => self.refresh_after(None),
        }
    }

    /// Reads the files of tab `at` again, whichever tab is open now; `says` takes the place of "Refreshed".
    pub(crate) fn refresh_files(&mut self, at: usize, says: Option<String>) {
        self.refresh_from(at, None, says);
    }

    /// `done`: the Excel sheets that were read again for this refresh. Without it they are read first, on the worker.
    pub(crate) fn refresh_after(&mut self, done: Option<&AgainAsk>) {
        if done.is_some_and(|d| d.all) {
            return self.refresh_all_after(done);
        }
        let at = done.map_or(Some(self.active_tab), |d| self.tab_position(d.tab));
        self.refresh_from(at.unwrap_or(usize::MAX), done, None);
    }

    fn refresh_from(&mut self, active: usize, done: Option<&AgainAsk>, says: Option<String>) {
        let Some(tab) = self.tabs.get(active) else {
            // a tab that was closed meanwhile needs no refresh
            if done.is_none() {
                self.status_message = "Open a table first.".to_string();
            }
            return;
        };
        let (id, title, files) = (tab.id, tab.title.clone(), tab.source.files());
        let FilesToRead { read, copies, sheets } = match self.files_to_read(&title, &files, done) {
            Ok(f) => f,
            Err(why) => {
                self.status_message = format!("Could not refresh {why}");
                return;
            }
        };
        let again = AgainAsk { tab: id, title: title.clone(), sheets, all: false };
        if !again.sheets.is_empty() {
            self.open_on_worker(OpenAsk::Again(again));
            return;
        }
        if read.is_empty() {
            self.status_message = format!("'{}' {}", copies.first().unwrap_or(&title), words::CANNOT_REFRESH);
            return;
        }
        let mut message = format!("Refreshed '{title}'.");
        if let Some(name) = copies.first() {
            message = format!("Refreshed '{title}', but '{name}' {}", words::CANNOT_REFRESH);
        }
        let message = says.unwrap_or(message);
        let others: Vec<usize> = (0..self.tabs.len()).filter(|i| *i != active && self.tabs.get(*i).is_some_and(|t| t.source.files().iter().any(|f| read.contains(f)))).collect();
        for i in others {
            self.refresh_tab_at(i, true, None);
        }
        self.refresh_tab_at(active, true, Some(message));
        self.forget_worked_out();
    }

    /// What a refresh of a table reads. `Err`: a file is not there ("'Loans': C:\\... is not there. ...").
    pub(super) fn files_to_read(&self, title: &str, files: &[PathBuf], done: Option<&AgainAsk>) -> Result<FilesToRead, String> {
        let gone = |f: &std::path::Path| format!("'{title}': {} is not there. Put the file back, or use Projects \u{25b8} Sources and next month to point to it.", f.display());
        let mut out = FilesToRead::default();
        for file in files {
            if is_snapshot(file, &self.paths.temp_dir) {
                let origin = self
                    .tabs
                    .iter()
                    .find(|t| t.import_source_path.is_some() && matches!(&t.source, micro_parquet::models::TabSource::SingleFile { path, .. } if path == file))
                    .and_then(|t| Some((t.import_source_path.clone()?, t.import_sheet_name.clone(), t.title.clone())));
                match origin {
                    Some((from, sheet, _)) if from.extension().is_some_and(|e| e.eq_ignore_ascii_case("xlsx")) => {
                        if !done.is_some_and(|d| d.sheets.iter().any(|s| s.copy == *file)) {
                            if !from.is_file() {
                                return Err(gone(&from));
                            }
                            out.sheets.push(SheetCopy { origin: from, sheet, copy: file.clone() });
                        }
                        out.read.push(file.clone());
                    }
                    Some((_, _, name)) => out.copies.push(name),
                    None => out.copies.push(title.to_string()),
                }
            } else if file.is_file() {
                out.read.push(file.clone());
            } else {
                return Err(gone(file));
            }
        }
        Ok(out)
    }

    pub(crate) fn open_parameters(&mut self) {
        let view = &mut self.shell6.data.view;
        view.as_of_error.clear();
        view.as_of_text = match &self.project.model.as_of {
            AsOf::Date(t) => mc::parse_date(t).map(|d| d.format("%d/%m/%Y").to_string()).unwrap_or_else(|_| t.clone()),
            AsOf::Latest => String::new(),
        };
        self.active_tool = ActiveToolModal::Parameters;
    }

    pub(crate) fn render_parameters_modal(&mut self, ctx: &egui::Context) -> ModalOutcome {
        let tk = *theme::tokens(self.dark_mode);
        let has_calendar = self.project.model.calendar.is_some();
        let mut text = std::mem::take(&mut self.shell6.data.view.as_of_text);
        let error = self.shell6.data.view.as_of_error.clone();
        let now = self.model_as_of_text();
        let (mut close, mut apply, mut calendar) = (false, false, false);
        let mut open = true;
        theme::modal(words::PARAMETERS_TITLE).small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                ui.label(egui::RichText::new(words::AS_OF).size(theme::TEXT_CONTROL_SMALL).color(tk.muted));
                if has_calendar {
                    let e = ui.add(egui::TextEdit::singleline(&mut text).margin(theme::SMALL_BOX_PAD).desired_width(f32::INFINITY).hint_text("24/11/2026"));
                    apply |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.label(egui::RichText::new(words::AS_OF_LATEST).size(theme::TEXT_LABEL).color(tk.muted));
                    if let Some(now) = &now {
                        ui.label(egui::RichText::new(now).size(theme::TEXT_LABEL).color(tk.ink));
                    }
                    if !error.is_empty() {
                        theme::error_label(ui, &error);
                    }
                } else {
                    ui.add(egui::Label::new(egui::RichText::new(words::NO_CALENDAR).color(tk.ink)).wrap());
                    calendar = ui.button(words::OPEN_CALENDAR).clicked();
                }
            });
            d.footer(|ui| {
                ui.horizontal(|ui| {
                    if ui.add_enabled_ui(has_calendar, |ui| theme::primary_button(ui, words::APPLY)).inner.clicked() {
                        apply = true;
                    }
                    if ui.button(words::CANCEL).clicked() {
                        close = true;
                    }
                });
            });
        });
        close |= !open;
        if apply {
            let next = if text.trim().is_empty() { Ok(AsOf::Latest) } else { mc::parse_date(&text).map(|d| AsOf::Date(d.format("%Y-%m-%d").to_string())) };
            match next {
                Ok(next) => {
                    close = true;
                    if next != self.project.model.as_of {
                        let before = self.model_undo_state();
                        self.project.model.as_of = next;
                        self.apply_model_change("Set the as-of date", before);
                        self.status_message = self.model_as_of_text().map(|t| format!("{t}.")).unwrap_or_else(|| "As-of date set.".to_string());
                    }
                }
                Err(e) => self.shell6.data.view.as_of_error = format!("{e:#}"),
            }
        }
        self.shell6.data.view.as_of_text = text;
        if calendar {
            // the calendar step is its own window, so this one closes first
            self.active_tool = ActiveToolModal::None;
            self.run_command(ctx, micro_parquet::commands::CommandId::ModelCalendar);
        }
        ModalOutcome { close: close && !calendar, step: None }
    }
}
