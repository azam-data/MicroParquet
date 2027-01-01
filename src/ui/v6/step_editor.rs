//! v6 E2: the step log editor (Data ▸ View ▸ Advanced Step Editor, Ctrl+K). A full-screen dialog as the prototype's
//! `openIdeEditor('steps')`: the pages list, the log as text (each table's steps, then every change as a note), the helper,
//! and the Check and audit pane. Check, Export, Import, Audit CSV and Replay call the engine (`steps_lang::log`,
//! `step_replay`); Apply changes goes through the one change path, one change per table whose steps changed.

use crate::ui::prelude::*;
use crate::ui::theme_steplog as t;
use crate::ui::v6::model::{button, button_size, caps, colours, galley, line_h, Look, Mc};
use crate::ui::v6::words::steplog as w;
use micro_parquet::models::MacroRecipe;
use micro_parquet::step_replay::{StepLogDone, TableCheck};
use micro_parquet::steps_lang::complete;
use micro_parquet::steps_lang::log as slog;
use super::editor_window::Panel;
use super::step_editor_pages::PagesRead;

/// What the right-hand pane shows.
#[derive(Clone, Debug)]
pub(crate) enum Pane {
    Intro,
    Busy(&'static str),
    Message { ok: bool, text: String },
    Check(Vec<TableCheck>),
    Replay,
    /// E4: plain text before the first run.
    Ready(String),
    /// E4: the first rows of a SQL query.
    Sql(Box<micro_parquet::sql_run::SqlPreview>),
    /// v6 P2: a Python run's result or why it stopped, with what it printed.
    Python(Box<super::python_editor::PyPane>),
    /// The project was changed in the app window since the steps' text was written: nothing was applied.
    Outdated,
}

/// Where the editor is drawn: over the app window (with a Pop out button where windows work), or in a window of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Docked { can_pop: bool },
    Own,
}

/// Which editor the dialog is: the step log, (E4) the SQL editor or (P2) the Python editor. They share the dialog, the
/// editor and the panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Steps,
    Sql,
    Python,
}

/// The editor while it is open.
#[derive(Clone, Debug)]
pub(crate) struct StepEditor {
    pub kind: Kind,
    /// The Python editor in cells (a notebook) instead of one script.
    pub notebook: bool,
    /// E4: Ctrl+Enter was pressed in the SQL editor this frame.
    pub run_now: bool,
    /// E4: the SQL editor's snippets (made from the open table).
    pub snippets: Vec<(String, String)>,
    /// "All" or a page name.
    pub page: String,
    pub text: String,
    /// The text as the app last wrote it: the editor has changes when `text` differs.
    pub shown: String,
    /// The panels that show now.
    pub show: micro_parquet::settings::EditorPanels,
    /// The steps and pages as they were when the step editor's text was written (`step_editor_mark`).
    pub base: String,
    pub pane: Pane,
    pub res_w: f32,
    pub ref_h: f32,
    /// E5: the reference panel shows the guide of the page's commands instead of its snippets.
    pub guide: bool,
    /// E5: the command whose guide is open.
    pub guide_cmd: Option<String>,
    /// E3: what the suggestions offer now, the one chosen, and the word start where they were dismissed.
    pub ac: Option<complete::Completion>,
    pub ac_pick: usize,
    pub ac_off: Option<usize>,
    /// P2: the Python run in progress (Run Script turns into Cancel).
    pub job: Option<micro_parquet::jobs::JobId>,
    /// v6 P3: the Python editor is open on a Python chart.
    pub py_chart: Option<super::python_editor::PyChart>,
    /// The text the step numbers were read from, and the numbers: (line, number).
    pub numbers: (String, Vec<(usize, usize)>),
    /// The saved code this is (`None`: new, and kept under `draft` once it is changed), and the table it is for.
    pub note: Option<String>,
    pub draft: String,
    pub table: (u64, String),
    /// The saved code list: the row being renamed and its new name, and the row that asks whether to delete.
    pub renaming: Option<(String, String)>,
    pub deleting: Option<String>,
    /// What Save said, shown under the list until the text (as it was then) changes.
    pub said: Option<(String, String)>,
    /// The table a notebook cell showed, sent on now: the new one is held against it.
    pub sent: Option<micro_parquet::sql_run::SqlPreview>,
    /// What the result pane says before a run.
    pub first_pane: Pane,
}

impl StepEditor {
    pub(crate) fn new(kind: Kind, text: String) -> Self {
        StepEditor { kind, notebook: false, run_now: false, snippets: Vec::new(), page: "All".to_string(), shown: text.clone(), text, show: Default::default(), base: String::new(), pane: Pane::Intro, res_w: t::SLOG_RES_W, ref_h: t::SLOG_REF_H, guide: false, guide_cmd: None, ac: None, ac_pick: 0, ac_off: None, job: None, py_chart: None, numbers: Default::default(), note: None, draft: String::new(), table: Default::default(), renaming: None, deleting: None, said: None, sent: None, first_pane: Pane::Intro }
    }

    /// Unsaved text matters only in the step log editor; the other two keep their code in the project when they close.
    pub(crate) fn dirty(&self) -> bool {
        self.kind == Kind::Steps && self.text != self.shown
    }
}

/// A button press (or other act) in the editor this frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Act {
    Check,
    Export,
    Import,
    Audit,
    Tidy,
    Copy,
    /// G1: insert the clipboard's text at the cursor.
    Paste,
    /// Show or hide a panel.
    Panel(Panel),
    /// To a window of its own (true), or back into the app window.
    Pop(bool),
    /// The step editor's text again from the project.
    Reload,
    Replay,
    ChooseReplayFile,
    Apply,
    Close,
    Page(String),
    Insert(String),
    Guide(bool),
    GuideCmd(String),
    /// E4, the SQL editor's buttons.
    Run,
    SaveStep,
    OpenTab,
    ImportSql,
    ExportSql,
    /// P2: stop the Python run.
    Cancel,
    /// v6 P3: keep the script as a Python chart (Save as Chart / Save Chart).
    SaveChart,
    ExportJupyter,
    /// The saved code list's buttons, and the notebook's.
    Code(super::saved_code::CodeAct),
    Notebook(super::notebook::NbAct),
    /// Script (false) or Notebook (true).
    Style(bool),
    /// The notebook's code cells as a new script.
    ToScript,
    /// Give this table a nickname.
    Nickname(u64),
    /// The message over the cells was read.
    CloseMessage,
}

/// The tables the helper lists: what the code can read (how it names each, and its columns; the open table first), the open
/// table's own nickname, and the open tables it can't read yet.
#[derive(Default)]
pub(super) struct EditorTables {
    pub list: Vec<(String, Vec<String>)>,
    pub own: Option<String>,
    pub unnamed: Vec<(u64, String)>,
}

const KEYWORDS: &[&str] = &["Table", "Text", "Data", "Bank", "Step", "Check", "Model", "Measure", "Pivot", "Visual", "Kpi", "Dashboard", "Report"];

/// The editor's colours: the prototype's `.tok-*` classes.
fn highlight(text: &str, dark: bool, ink: egui::Color32) -> egui::text::LayoutJob {
    let pick = |c: (egui::Color32, egui::Color32)| if dark { c.1 } else { c.0 };
    let size = t::SLOG_CODE_TEXT;
    let fmt = |colour: egui::Color32, italic: bool| egui::TextFormat { font_id: egui::FontId::new(size, egui::FontFamily::Monospace), color: colour, italics: italic, line_height: Some(size * t::SLOG_CODE_LINE), ..Default::default() };
    let mut job = egui::text::LayoutJob::default();
    let b = text.as_bytes();
    let mut i = 0;
    let mut plain_from = 0;
    let flush = |job: &mut egui::text::LayoutJob, from: usize, to: usize| {
        if to > from {
            job.append(&text[from..to], 0.0, fmt(ink, false));
        }
    };
    while i < b.len() {
        let c = b[i];
        let prev_word = i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
        let (end, colour, italic) = if c == b'/' && b.get(i + 1) == Some(&b'/') {
            (text[i..].find('\n').map_or(b.len(), |n| i + n), pick(t::SLOG_TOK_CMT), true)
        } else if c == b'"' {
            let mut j = i + 1;
            while j < b.len() && b[j] != b'"' && b[j] != b'\n' {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            ((j + 1).min(b.len()), pick(t::SLOG_TOK_STR), false)
        } else if c.is_ascii_digit() && !prev_word {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_digit() || b[j] == b'.') {
                j += 1;
            }
            (j, pick(t::SLOG_TOK_NUM), false)
        } else if c.is_ascii_alphabetic() && !prev_word {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            if b.get(j) == Some(&b'.') && KEYWORDS.contains(&&text[i..j]) {
                (j, pick(t::SLOG_TOK_KW), false)
            } else {
                i = j;
                continue;
            }
        } else {
            i += 1;
            continue;
        };
        flush(&mut job, plain_from, i);
        let mut f = fmt(colour, italic);
        if colour == pick(t::SLOG_TOK_KW) {
            f.font_id.family = theme::family_mono_semibold();
        }
        job.append(&text[i..end], 0.0, f);
        i = end;
        plain_from = end;
    }
    flush(&mut job, plain_from, b.len());
    job.wrap.max_width = f32::INFINITY;
    job
}

/// A paragraph that wraps at `width`, with the line height `lead` × size.
fn para(ui: &egui::Ui, s: &str, size: f32, family: egui::FontFamily, colour: egui::Color32, width: f32, lead: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), egui::FontId::new(size, family), colour, width.max(1.0));
    for sec in &mut job.sections {
        sec.format.line_height = Some(size * lead);
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

impl MicroParquetApp {
    /// The open tables (not chart tabs) as sections with only a name and steps.
    pub(crate) fn step_log_tables(&self) -> Vec<MacroRecipe> {
        self.tabs.iter().filter(|t| !self.chart_tabs.contains_key(&t.id)).map(|t| slog::bare_recipe(&t.title, t.steps.clone())).collect()
    }

    pub(super) fn step_log_text(&self, page: &str) -> String {
        let page = (page != "All").then_some(page);
        slog::write_log(&self.step_log_tables(), &self.page_states(), &self.project.step_log, page, false)
    }

    /// Opens the editor on every page.
    pub(crate) fn open_step_log_editor(&mut self) {
        if self.editor_stays(Kind::Steps, None, None) {
            return;
        }
        let mut ed = StepEditor::new(Kind::Steps, self.step_log_text("All"));
        ed.show = *self.editor_panels(Kind::Steps);
        self.shell6.step_editor = Some(ed);
        self.step_editor_mark();
    }

    pub(crate) fn step_editor_set_pane(&mut self, pane: Pane) {
        self.step_editor_pane(pane);
    }

    pub(crate) fn step_editor_busy(&mut self, text: &'static str) {
        self.step_editor_pane(Pane::Busy(text));
    }

    fn step_editor_pane(&mut self, pane: Pane) {
        if let Some(e) = self.shell6.step_editor.as_mut() {
            // something to read opens the result for now; whether it opens with the editor stays the user's choice
            e.show.result |= !e.notebook && !matches!(pane, Pane::Intro | Pane::Ready(_));
            e.pane = pane;
        }
    }

    pub(crate) fn step_editor_say(&mut self, ok: bool, text: impl Into<String>) {
        self.step_editor_pane(Pane::Message { ok, text: text.into() });
    }

    /// The index of the open table named `name`; two tables with that name is a mistake (the text could not say which).
    fn step_log_tab(&self, name: &str, line: usize) -> Result<usize, String> {
        let found: Vec<usize> = self.tabs.iter().enumerate().filter(|(_, t)| !self.chart_tabs.contains_key(&t.id) && t.title == name).map(|(i, _)| i).collect();
        match found.as_slice() {
            [i] => Ok(*i),
            [] => Err(format!("Line {line}: no open table is named \"{name}\". Open it, or change the name on the Data.Table line.")),
            _ => Err(format!("Line {line}: {} open tables are named \"{name}\". Rename one so the steps say which table they are for.", found.len())),
        }
    }

    /// The editor's sections, each with its table, or the first mistake.
    fn step_log_sections(&self, text: &str) -> Result<Vec<(usize, slog::Section)>, String> {
        Ok(self.step_log_read(text, "All")?.0)
    }

    /// v6 G3a: the editor's sections, each with its table, and the other pages it shows (`page`: the list's page), read and
    /// checked; or the first mistake.
    fn step_log_read(&self, text: &str, page: &str) -> Result<(Vec<(usize, slog::Section)>, PagesRead), String> {
        let log = slog::read_log(text, false).map_err(|e| format!("{e:#}"))?;
        let pages = self.read_pages(&log, page)?;
        let sections = log.sections.into_iter().map(|s| self.step_log_tab(&s.recipe.name, s.line).map(|i| (i, s))).collect::<Result<Vec<_>, String>>()?;
        Ok((sections, pages))
    }

    fn step_editor_check(&mut self, text: &str) {
        let page = self.shell6.step_editor.as_ref().map_or_else(|| "All".to_string(), |e| e.page.clone());
        let (sections, pages) = match self.step_log_read(text, &page) {
            Ok(r) => r,
            Err(e) => return self.step_editor_say(false, e),
        };
        if sections.is_empty() {
            return match pages.any() {
                true => self.step_editor_say(true, super::step_editor_pages::pages_ok_text(&pages)),
                false => self.step_editor_say(false, w::NO_TABLES),
            };
        }
        let jobs: Vec<(TabSource, Option<String>, slog::Section)> = sections.into_iter().filter_map(|(i, s)| self.tabs.get(i).map(|t| (t.source.clone(), t.control_col.clone(), s))).collect();
        let temp = self.paths.temp_dir.clone();
        self.step_editor_pane(Pane::Busy(w::CHECKING));
        self.jobs.submit(micro_parquet::jobs::JobKey::unique(micro_parquet::jobs::JobKind::StepLog), "Checking the steps", true, move |ctx| {
            let mut out = Vec::new();
            for (source, control, section) in &jobs {
                ctx.check()?;
                out.push(micro_parquet::step_replay::check_table(source, control.as_deref(), section, &temp)?);
            }
            Ok(micro_parquet::tab_jobs::JobOutput::StepLog(Box::new(StepLogDone::Check(out))))
        });
    }

    fn step_editor_apply(&mut self, text: &str) {
        let page = self.shell6.step_editor.as_ref().map_or_else(|| "All".to_string(), |e| e.page.clone());
        let (sections, pages) = match self.step_log_read(text, &page) {
            Ok(r) => r,
            Err(e) => return self.step_editor_say(false, e),
        };
        if let Some(s) = sections.iter().find(|(_, s)| s.has_recipe_fields) {
            return self.step_editor_say(false, format!("Line {}: Apply changes takes steps only. A recipe's settings (control column, file types) are loaded with Data \u{25b8} Share \u{25b8} Macros \u{25b8} Load macro.", s.1.line));
        }
        if self.shell6.editor_window.out && self.step_editor_outdated() {
            return;
        }
        let mut changed = 0;
        for (idx, s) in sections {
            let steps = s.recipe.steps;
            let same = self.tabs.get(idx).is_some_and(|t| serde_json::to_value(&t.steps).ok() == serde_json::to_value(&steps).ok());
            if same {
                continue;
            }
            if self.edit_tab(idx, "Change the steps in the step log editor", |t| {
                t.steps = steps;
                true
            }) {
                self.refresh_tab_at(idx, true, None);
                changed += 1;
            }
        }
        let pages_changed = self.apply_pages(pages);
        self.shell6.step_editor = None;
        self.status_message = match (changed, pages_changed) {
            (0, 0) => w::NO_CHANGE.to_string(),
            (t, 0) => format!("Applied the step log editor's changes to {t} table(s)."),
            (t, p) => format!("Applied the step log editor's changes to {t} table(s) and {p} page(s)."),
        };
    }

    fn step_editor_export(&mut self, text: &str) {
        let Some((recipes, states)) = self.step_log_tidy(text) else { return };
        let body = format!("// {} step log, saved {}\n{}", micro_parquet::edition::APP_NAME, micro_parquet::change::time_now(), slog::write_log(&recipes, &states, &self.project.step_log, None, true));
        let ext = micro_parquet::edition::LOG_EXT;
        let spec = crate::ui::save_dialog::SaveSpec::new(&format!("{} step log (*.{ext})", micro_parquet::edition::APP_NAME), ext, &format!("project_steps.{ext}"));
        if let Some(p) = crate::ui::save_dialog::choose_save_path(&spec) {
            match micro_parquet::whole_file::save(&p, body) {
                Ok(()) => self.step_editor_say(true, format!("Exported the log to {}.", p.display())),
                Err(e) => self.step_editor_say(false, format!("Could not write {}: {e}", p.display())),
            }
        }
    }

    /// The text's tables and pages, written again in the app's own form (Tidy, Export); on a mistake the pane says it.
    fn step_log_tidy(&mut self, text: &str) -> Option<(Vec<MacroRecipe>, Vec<slog::PageText<'static>>)> {
        let page = self.shell6.step_editor.as_ref().map_or_else(|| "All".to_string(), |e| e.page.clone());
        let read = slog::read_log(text, false).map_err(|e| format!("{e:#}")).and_then(|log| self.read_pages(&log, &page).map(|p| (log.sections, p)));
        match read {
            Ok((sections, pages)) => Some((sections.into_iter().map(|s| s.recipe).collect(), self.page_states_from(&pages))),
            Err(e) => {
                self.step_editor_say(false, e);
                None
            }
        }
    }

    fn step_editor_audit(&mut self) {
        let spec = crate::ui::save_dialog::SaveSpec::new("CSV (*.csv)", "csv", "project_audit_trail.csv");
        if let Some(p) = crate::ui::save_dialog::choose_save_path(&spec) {
            match micro_parquet::whole_file::save(&p, slog::audit_csv(&self.project.step_log)) {
                Ok(()) => self.step_editor_say(true, format!("Exported {} changes to {}.", self.project.step_log.len(), p.display())),
                Err(e) => self.step_editor_say(false, format!("Could not write {}: {e}", p.display())),
            }
        }
    }

    pub(crate) fn pick_file(&mut self, filter: &str, exts: &[&str]) -> Option<std::path::PathBuf> {
        #[cfg(test)]
        {
            let _ = (filter, exts);
            self.test_pick.take()
        }
        #[cfg(not(test))]
        {
            rfd::FileDialog::new().add_filter(filter, exts).pick_file()
        }
    }

    fn step_editor_import(&mut self) {
        let filter = format!("{} step log or recipe", micro_parquet::edition::APP_NAME);
        let Some(path) = self.pick_file(&filter, micro_parquet::edition::ACCEPTED_LOG_EXTS) else { return };
        let read = std::fs::read_to_string(&path).map_err(|e| format!("Could not read {}: {e}", path.display())).and_then(|text| {
            if text.trim_start().starts_with('{') {
                return Err(format!("{} is a macro file of an older version (JSON); it cannot be imported.", path.display()));
            }
            slog::read_sections(&text, true).map_err(|e| format!("{}: {e:#}", path.display()))
        });
        let mut sections = match read {
            Ok(s) if s.is_empty() => return self.step_editor_say(false, w::NO_TABLES),
            Ok(s) => s,
            Err(e) => return self.step_editor_say(false, e),
        };
        for s in &sections {
            if !self.recipe_python_allowed(&s.recipe.name, &s.recipe.steps) {
                return;
            }
        }
        let mut note = String::new();
        // one table whose name is not open: its steps are for the open table
        if let ([s], Some(tab)) = (sections.as_mut_slice(), self.tabs.get(self.active_tab)) {
            if self.step_log_tab(&s.recipe.name, s.line).is_err() {
                note = format!(" Its table \"{}\" is not open, so its steps are put on \"{}\".", s.recipe.name, tab.title);
                s.recipe.name = tab.title.clone();
            }
        }
        if sections.iter().any(|s| s.has_recipe_fields) {
            note.push_str(" The recipe's settings (control column, file types) are left out: load them with Data \u{25b8} Share \u{25b8} Macros.");
        }
        let n = sections.len();
        let recipes: Vec<MacroRecipe> = sections.into_iter().map(|s| slog::bare_recipe(&s.recipe.name, s.recipe.steps)).collect();
        let text = slog::write_log(&recipes, &self.page_states(), &self.project.step_log, None, false);
        if let Some(e) = self.shell6.step_editor.as_mut() {
            e.page = "All".to_string();
            e.text = text;
        }
        self.step_editor_mark();
        self.step_editor_say(true, format!("Imported the steps of {n} table(s) from {}.{note} Press \u{2713} Check, then Apply changes.", path.display()));
    }

    fn step_editor_replay(&mut self, text: &str) {
        let sections = match self.step_log_sections(text) {
            Ok(s) => s,
            Err(e) => return self.step_editor_say(false, e),
        };
        // the open table's steps, else the first table's
        let Some((idx, section)) = sections.iter().find(|(i, _)| *i == self.active_tab).or(sections.first()).cloned() else {
            return self.step_editor_say(false, w::NO_TABLES);
        };
        let Some(path) = self.pick_file("CSV or Parquet", &["csv", "txt", "parquet"]) else { return };
        let like = self.tabs.get(idx).map(|t| t.source.clone());
        let temp = self.paths.temp_dir.clone();
        self.step_editor_pane(Pane::Busy(w::REPLAYING));
        self.jobs.submit(micro_parquet::jobs::JobKey::unique(micro_parquet::jobs::JobKind::StepLog), "Replaying the steps", true, move |_ctx| {
            let steps = section.recipe.steps;
            let result = micro_parquet::step_replay::check_replay(&path, like.as_ref(), &steps, &section.step_lines, &temp)?;
            Ok(micro_parquet::tab_jobs::JobOutput::StepLog(Box::new(StepLogDone::Replay { table: section.recipe.name, path, steps, result })))
        });
    }

    /// The editor's job finished.
    pub(crate) fn step_editor_done(&mut self, r: StepLogDone) {
        match r {
            StepLogDone::Sql(r) => self.sql_editor_done(r),
            StepLogDone::Python { tab_id, script, save, result } => self.python_editor_done(tab_id, script, save, result),
            StepLogDone::Check(v) => self.step_editor_pane(Pane::Check(v)),
            StepLogDone::Replay { table, path, steps, result } => match result {
                Err(stop) => self.step_editor_say(false, format!("Replay of \"{table}\" on {} stopped. {} No tab was opened.", path.display(), stop.text())),
                Ok(source) => {
                    let like = self.tabs.iter().find(|t| t.title == table);
                    let (formats, summary) = like.map(|t| (t.col_formats.clone(), t.summary.clone())).unwrap_or_default();
                    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| table.clone());
                    let n = steps.len();
                    let id = self.create_tab_from_source_with(name.clone(), source, steps, formats, None);
                    if !summary.is_empty() {
                        self.pending_summary.insert(id, summary);
                    }
                    self.step_editor_say(true, format!("Every step of \"{table}\" runs on {}. It is open as the new tab \"{name}\" with the same {n} steps.", path.display()));
                }
            },
        }
    }

    /// The editor's job failed or was stopped.
    pub(crate) fn step_editor_failed(&mut self, msg: &str) {
        if let Some(e) = self.shell6.step_editor.as_mut() {
            e.job = None;
        }
        self.step_editor_say(false, msg.to_string());
    }

    fn step_editor_act(&mut self, ctx: &egui::Context, act: Act) {
        let Some(ed) = self.shell6.step_editor.clone() else { return };
        if act == Act::Paste {
            return match read_clipboard_text() {
                Ok(text) => self.step_editor_insert(ctx, &text),
                Err(msg) => self.step_editor_say(false, msg),
            };
        }
        match act {
            Act::Panel(p) => return self.editor_panel_toggle(p),
            Act::Pop(out) => return self.editor_pop(out),
            _ => {}
        }
        if ed.kind != Kind::Steps {
            return match act {
                Act::Close => {
                    self.code_keep();
                    self.editor_drop();
                }
                Act::Insert(s) => self.step_editor_insert(ctx, &s),
                Act::Code(a) => self.code_act(a),
                Act::Notebook(a) => self.notebook_act(ctx, a),
                Act::Style(notebook) => self.code_style(notebook),
                Act::ToScript => self.code_to_script(),
                Act::Nickname(id) => self.open_nickname(id),
                Act::CloseMessage => {
                    if let Some(e) = self.shell6.step_editor.as_mut() {
                        e.pane = e.first_pane.clone();
                    }
                }
                other if ed.kind == Kind::Sql => self.sql_editor_act(ctx, &other, &ed.text),
                Act::Cancel => {
                    self.python_editor_act(ctx, &Act::Cancel, &ed.text);
                    self.step_editor_say(false, crate::ui::v6::words::pyeditor::CANCELLED);
                }
                other => self.python_editor_act(ctx, &other, &ed.text),
            };
        }
        match act {
            Act::Check => self.step_editor_check(&ed.text),
            Act::Export => self.step_editor_export(&ed.text),
            Act::Import => self.step_editor_import(),
            Act::Audit => self.step_editor_audit(),
            Act::Tidy => {
                if let Some((recipes, states)) = self.step_log_tidy(&ed.text) {
                    let page = (ed.page != "All").then_some(ed.page.as_str());
                    let text = slog::write_log(&recipes, &states, &self.project.step_log, page, false);
                    if let Some(e) = self.shell6.step_editor.as_mut() {
                        e.text = text;
                    }
                }
            }
            Act::Copy => {
                ctx.copy_text(ed.text.clone());
                self.status_message = "Copied the step log.".to_string();
            }
            Act::Reload => self.step_editor_reload(),
            Act::Replay => self.step_editor_pane(Pane::Replay),
            Act::ChooseReplayFile => self.step_editor_replay(&ed.text),
            Act::Apply => self.step_editor_apply(&ed.text),
            Act::Close => self.shell6.step_editor = None,
            Act::Page(p) => {
                if ed.dirty() {
                    return self.step_editor_say(false, w::DIRTY_PAGE);
                }
                let text = self.step_log_text(&p);
                if let Some(e) = self.shell6.step_editor.as_mut() {
                    e.page = p;
                    e.shown = text.clone();
                    e.text = text;
                }
                self.step_editor_mark();
            }
            Act::Guide(on) => {
                if let Some(e) = self.shell6.step_editor.as_mut() {
                    e.guide = on;
                }
            }
            Act::GuideCmd(name) => {
                if let Some(e) = self.shell6.step_editor.as_mut() {
                    e.guide_cmd = Some(name);
                }
            }
            Act::Insert(s) => self.step_editor_insert(ctx, &s),
            Act::Paste => {}
            Act::Run | Act::SaveStep | Act::OpenTab | Act::ImportSql | Act::ExportSql | Act::Cancel | Act::SaveChart | Act::Panel(_) | Act::Pop(_) | Act::ExportJupyter | Act::Code(_) | Act::Notebook(_) | Act::Style(_) | Act::ToScript | Act::Nickname(_) | Act::CloseMessage => {}
        }
    }

    /// Puts `s` in the text at the cursor.
    fn step_editor_insert(&mut self, ctx: &egui::Context, s: &str) {
        if let Some(e) = self.shell6.step_editor.as_mut() {
            if let (true, Some(nb)) = (e.notebook, self.shell6.notebook.as_mut()) {
                nb.insert(ctx, s);
                e.text = nb.script();
                return;
            }
            let id = egui::Id::unique("slog_text");
            let at = egui::TextEdit::load_state(ctx, id).and_then(|st| st.cursor.char_range()).map(|r| r.primary.index.0).unwrap_or_else(|| e.text.chars().count());
            let byte = e.text.char_indices().nth(at).map_or(e.text.len(), |(b, _)| b);
            e.text.insert_str(byte, s);
        }
    }

    /// The editor as a dialog over the app window.
    pub(super) fn editor_docked(&mut self, ctx: &egui::Context, can_pop: bool) {
        let m = colours(self.dark_mode);
        let screen = ctx.content_rect();
        // the scrim: a plain tint that takes the clicks outside the dialog (a click there closes it, as in the prototype,
        // unless there are changes that are not applied)
        let outside = egui::Area::new(egui::Id::unique("slog_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.painter().rect_filled(screen, 0.0, theme::search_scrim(self.dark_mode));
                ui.allocate_rect(screen, egui::Sense::click()).clicked()
            })
            .inner;
        let size = egui::vec2((screen.width() * t::SLOG_W_FRAC).min(screen.width() - 2.0 * t::SLOG_SCRIM_PAD), (screen.height() * t::SLOG_H_FRAC).min(screen.height() - 2.0 * t::SLOG_SCRIM_PAD));
        let rect = egui::Rect::from_center_size(screen.center(), size);
        let mut acts = Vec::new();
        egui::Area::new(egui::Id::unique("slog_dialog")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
            ui.set_clip_rect(rect.expand(f32::from(m.shadow_lg.blur) + f32::from(m.shadow_lg.offset[1])));
            let p = ui.painter();
            p.add(m.shadow_lg.as_shape(rect, egui::epaint::CornerRadiusF32::same(t::SLOG_RADIUS)));
            p.rect(rect, egui::epaint::CornerRadiusF32::same(t::SLOG_RADIUS), m.c.surface, egui::Stroke::new(1.0_f32, m.c.border), egui::StrokeKind::Middle);
            ui.allocate_rect(rect, egui::Sense::hover());
            acts = self.editor_draw(ui, rect, Place::Docked { can_pop });
        });
        let dirty = self.shell6.step_editor.as_ref().is_some_and(StepEditor::dirty);
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || (outside && !dirty) {
            acts.push(Act::Close);
        }
        self.editor_finish(ctx, acts);
    }

    /// Draws the bar and the panels in `rect`; gives what was pressed.
    pub(super) fn editor_draw(&mut self, ui: &mut egui::Ui, rect: egui::Rect, place: Place) -> Vec<Act> {
        let m = colours(self.dark_mode);
        let mut acts: Vec<Act> = Vec::new();
        let tables = self.editor_tables();
        let Some(mut ed) = self.shell6.step_editor.take() else { return acts };
        let counts = slog::page_counts(&self.project.step_log);
        let codes = (ed.kind != Kind::Steps && ed.shows(Panel::List)).then(|| self.code_list(&ed));
        let mut nb = ed.notebook.then(|| self.shell6.notebook.take().unwrap_or_default());
        if let Some(nb) = &mut nb {
            nb.read(&ed.text);
            nb.poll();
        }
        let mut rects = Vec::new();
        let bar = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), t::SLOG_BAR_H));
        toolbar(ui, bar, &ed, place, &m, &mut acts, &mut rects);
        let mut body = egui::Rect::from_min_max(egui::pos2(rect.left(), bar.bottom()), rect.max);
        if ed.shows(Panel::Help) {
            let help = egui::Rect::from_min_max(egui::pos2(body.right() - t::PY_HELP_W, body.top()), body.max);
            if super::python_help::panel(ui, help, &m) {
                self.open_python_packages();
            }
            rects.push(("python help".to_string(), help));
            body.max.x = help.left();
        }
        body_ui(ui, body, &mut ed, nb.as_mut(), codes.as_ref(), &counts, &tables, &m, &mut acts, &mut rects);
        if let Some(mut nb) = nb {
            ed.text = nb.script();
            self.shell6.notebook = Some(nb);
        }
        if std::mem::take(&mut ed.run_now) {
            acts.push(Act::Run);
        }
        self.shell6.step_editor_rects = rects;
        self.shell6.step_editor = Some(ed);
        acts
    }

    /// Does what was pressed. A name being typed is kept before what the click asked for; closing comes last.
    pub(super) fn editor_finish(&mut self, ctx: &egui::Context, mut acts: Vec<Act>) {
        acts.sort_by_key(|a| match a {
            Act::Code(super::saved_code::CodeAct::Rename(..)) => 0,
            Act::Close => 2,
            _ => 1,
        });
        for a in acts {
            self.step_editor_act(ctx, a);
        }
    }
}

/// G1: the clipboard's text, read directly (egui has no read call). A plain message when it cannot be read.
fn read_clipboard_text() -> Result<String, &'static str> {
    let mut cb = arboard::Clipboard::new().map_err(|_| w::PASTE_BLOCKED)?;
    match cb.get_text() {
        Ok(t) if !t.is_empty() => Ok(t),
        Ok(_) | Err(arboard::Error::ContentNotAvailable) => Err(w::PASTE_EMPTY),
        Err(_) => Err(w::PASTE_BLOCKED),
    }
}

/// The buttons from the right edge leftwards: `None` is a divider.
fn bar_buttons(ed: &StepEditor) -> Vec<Option<(&'static str, Look, Act, Option<&'static str>)>> {
    if ed.kind == Kind::Python {
        use crate::ui::v6::words::pyeditor as y;
        let cancel = Some((y::CANCEL, Look::Primary, Act::Cancel, None));
        let mut v = vec![Some((y::IMPORT, Look::Plain, Act::ImportSql, None)), Some((y::EXPORT, Look::Plain, Act::ExportSql, None))];
        if ed.notebook {
            v.push(Some((y::EXPORT_JUPYTER, Look::Plain, Act::ExportJupyter, None)));
        }
        v.extend([
            None,
            Some((w::TIDY, Look::Plain, Act::Tidy, None)),
            Some((w::COPY, Look::Plain, Act::Copy, None)),
            Some((w::PASTE, Look::Plain, Act::Paste, None)),
            None,
        ]);
        if ed.notebook {
            // the cells run from their own bar; here only a result being sent on can be stopped
            v.extend(ed.job.is_some().then_some(cancel));
            v.push(Some((y::TO_SCRIPT, Look::Plain, Act::ToScript, None)));
            return v;
        }
        v.push(if ed.job.is_some() { cancel } else { Some((y::RUN, Look::Primary, Act::Run, None)) });
        // v6 P3: on a Python chart, Save Chart keeps the script; elsewhere the script is kept as a step or as a new chart
        if ed.py_chart.is_some() {
            v.push(Some((y::SAVE_CHART, Look::Plain, Act::SaveChart, None)));
        } else {
            v.extend([Some((y::SAVE_STEP, Look::Plain, Act::SaveStep, None)), Some((y::SAVE_AS_CHART, Look::Plain, Act::SaveChart, None))]);
        }
        return v;
    }
    if ed.kind == Kind::Sql {
        use crate::ui::v6::words::sqleditor as q;
        return vec![
            Some((q::IMPORT, Look::Plain, Act::ImportSql, None)),
            Some((q::EXPORT, Look::Plain, Act::ExportSql, None)),
            None,
            Some((w::TIDY, Look::Plain, Act::Tidy, None)),
            Some((w::COPY, Look::Plain, Act::Copy, None)),
            Some((w::PASTE, Look::Plain, Act::Paste, None)),
            None,
            Some((q::RUN, Look::Primary, Act::Run, None)),
            Some((q::SAVE_STEP, Look::Plain, Act::SaveStep, None)),
            Some((q::OPEN_TAB, Look::Plain, Act::OpenTab, None)),
        ];
    }
    vec![
        Some((w::CHECK, Look::Plain, Act::Check, None)),
        Some((w::EXPORT, Look::Plain, Act::Export, None)),
        Some((w::IMPORT, Look::Plain, Act::Import, None)),
        Some((w::AUDIT, Look::Plain, Act::Audit, None)),
        None,
        Some((w::TIDY, Look::Plain, Act::Tidy, None)),
        Some((w::COPY, Look::Plain, Act::Copy, None)),
        Some((w::PASTE, Look::Plain, Act::Paste, None)),
        None,
        Some((w::REPLAY, Look::Plain, Act::Replay, None)),
        Some((w::APPLY, Look::Primary, Act::Apply, None)),
    ]
}

fn badge_of(ed: &StepEditor) -> &'static str {
    use crate::ui::v6::words::{pyeditor, sqleditor};
    match ed.kind {
        Kind::Sql => sqleditor::BADGE,
        Kind::Python => pyeditor::BADGE,
        Kind::Steps => w::BADGE,
    }
}

/// The width the badge and Script | Notebook need at the left of the bar (a title gives way to the buttons).
fn left_width(ui: &egui::Ui, ed: &StepEditor) -> f32 {
    use crate::ui::v6::words::pyeditor;
    let badge = t::SLOG_BAR_PAD_X + galley(ui, badge_of(ed), t::SLOG_BADGE_TEXT, theme::family_semibold(), egui::Color32::WHITE, None).size().x + 2.0 * t::SLOG_BADGE_PAD.x + t::SLOG_BAR_GAP;
    let style = ed.kind == Kind::Python && ed.py_chart.is_none();
    badge + if style { t::SLOG_TITLE_GAP + super::top_bar::seg_width(ui, &[pyeditor::SCRIPT, pyeditor::NOTEBOOK]) } else { 0.0 }
}

fn toolbar(ui: &mut egui::Ui, bar: egui::Rect, ed: &StepEditor, place: Place, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let c = &m.c;
    ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
    // right: the close button, then the groups
    let mut x = bar.right() - t::SLOG_BAR_PAD_X;
    let cs = button_size(ui, theme::ph::X, true);
    let close = egui::Rect::from_min_size(egui::pos2(x - cs.x, bar.center().y - cs.y * 0.5), cs);
    let hot = ui.rect_contains_pointer(close);
    let resp = ui.interact(close, ui.scope_id().with("slog_close"), egui::Sense::click());
    ui.painter().rect_filled(close, egui::epaint::CornerRadiusF32::same(theme::XS_BTN_RADIUS), if hot { c.hover } else { egui::Color32::TRANSPARENT });
    // the prototype's "✕" in the Phosphor X (the text fonts have no ✕)
    let g = galley(ui, theme::ph::X, theme::XS_BTN_TEXT, egui::FontFamily::Proportional, if hot { c.text } else { c.text2 }, None);
    ui.painter().galley(close.center() - g.size() * 0.5, g, c.text);
    if resp.clicked() {
        acts.push(Act::Close);
    }
    rects.push((w::CLOSE.to_string(), close));
    x = close.left() - t::SLOG_CLOSE_ML - t::SLOG_BTN_GAP;
    // the owner's buttons: its own window, and the panels
    let window = match place {
        Place::Docked { can_pop: true } => Some((theme::ph::ARROW_SQUARE_OUT, w::POP_OUT, w::POP_OUT_TIP, true)),
        Place::Docked { can_pop: false } => None,
        Place::Own => Some((theme::ph::ARROW_SQUARE_IN, w::DOCK, w::DOCK_TIP, false)),
    };
    let buttons = bar_buttons(ed);
    let window_w = |words: bool| window.map_or(0.0, |(icon, name, ..)| button_size(ui, if words { name } else { icon }, true).x + t::SLOG_BTN_GAP);
    let divider_w = 2.0 * t::SLOG_DIVIDER_MX + 1.0 + t::SLOG_BTN_GAP;
    let left_w = left_width(ui, ed);
    let taken: f32 = buttons.iter().map(|b| b.as_ref().map_or(divider_w, |(label, ..)| button_size(ui, label, true).x + t::SLOG_BTN_GAP)).sum::<f32>() + divider_w;
    // their words where there is room for them, else icons
    let words = bar.left() + left_w + taken + super::editor_window::panel_buttons_width(ui, ed, true) + window_w(true) <= x;
    // the badge gives way last (the editor's own window says the same in its title)
    let badge_fits = words || bar.left() + left_w + taken + super::editor_window::panel_buttons_width(ui, ed, false) + window_w(false) <= x;
    if let Some((icon, name, tip, out)) = window {
        let label = if words { name } else { icon };
        let s = button_size(ui, label, true);
        let r = egui::Rect::from_min_size(egui::pos2(x - s.x, bar.center().y - s.y * 0.5), s);
        if super::editor_window::bar_toggle(ui, r, label, name, false, tip, m) {
            acts.push(Act::Pop(out));
        }
        rects.push((name.to_string(), r));
        x = r.left() - t::SLOG_BTN_GAP;
    }
    x = super::editor_window::panel_buttons(ui, bar, x, ed, words, m, acts, rects);
    for item in std::iter::once(None).chain(buttons.into_iter().rev()) {
        match item {
            None => {
                x -= t::SLOG_DIVIDER_MX;
                ui.painter().vline(x, egui::Rangef::new(bar.center().y - t::SLOG_DIVIDER_H * 0.5, bar.center().y + t::SLOG_DIVIDER_H * 0.5), egui::Stroke::new(1.0_f32, c.border));
                x -= t::SLOG_DIVIDER_MX + 1.0 + t::SLOG_BTN_GAP;
            }
            Some((label, look, act, off)) => {
                let s = button_size(ui, label, true);
                let r = egui::Rect::from_min_size(egui::pos2(x - s.x, bar.center().y - s.y * 0.5), s);
                if button(ui, r, label, look, true, off, m).clicked() {
                    acts.push(act);
                }
                rects.push((label.to_string(), r));
                x = r.left() - t::SLOG_BTN_GAP;
            }
        }
    }
    // left: the badge and the title, cut where the buttons start
    let left = bar.left() + t::SLOG_BAR_PAD_X;
    use crate::ui::v6::words::{pyeditor, sqleditor};
    let badge_text = badge_of(ed);
    let title_text = ed.name_shown().unwrap_or_else(|| match ed.kind {
        Kind::Sql => sqleditor::TITLE.to_string(),
        Kind::Python => String::new(),
        Kind::Steps => w::TITLE.to_string(),
    });
    let bg = galley(ui, badge_text, t::SLOG_BADGE_TEXT, theme::family_semibold(), c.accent, None);
    let badge = egui::Rect::from_min_size(egui::pos2(left, bar.center().y - (bg.size().y + 2.0 * t::SLOG_BADGE_PAD.y) * 0.5), bg.size() + 2.0 * t::SLOG_BADGE_PAD);
    let mut title_x = left;
    if badge_fits {
        ui.painter().rect_filled(badge, egui::epaint::CornerRadiusF32::same(t::SLOG_BADGE_RADIUS), c.accent_soft);
        ui.painter().galley(badge.min + t::SLOG_BADGE_PAD, bg, c.accent);
        title_x = badge.right() + t::SLOG_TITLE_GAP;
    }
    if ed.kind == Kind::Python && ed.py_chart.is_none() {
        // the owner's choice over the prototype's title: Script or Notebook
        let words = [pyeditor::SCRIPT, pyeditor::NOTEBOOK];
        let size = egui::vec2(super::top_bar::seg_width(ui, &words), super::top_bar::seg_height());
        let seg = egui::Rect::from_min_size(egui::pos2(title_x, bar.center().y - size.y * 0.5), size);
        if let Some(i) = super::top_bar::seg(ui, "py_style", seg, &[(words[0], !ed.notebook), (words[1], ed.notebook)], pyeditor::STYLE_TIP, c) {
            acts.push(Act::Style(i == 1));
        }
        rects.push(("style".to_string(), seg));
        title_x = seg.right() + t::SLOG_TITLE_GAP;
    }
    let room = x - t::SLOG_BAR_GAP - title_x;
    if room > t::SLOG_TITLE_MIN_W && !title_text.is_empty() {
        let tg = galley(ui, &title_text, t::SLOG_TITLE_TEXT, theme::family_semibold(), c.text, Some(room));
        ui.painter().galley(egui::pos2(title_x, bar.center().y - tg.size().y * 0.5), tg, c.text);
    }
}

#[allow(clippy::too_many_arguments)]
fn body_ui(ui: &mut egui::Ui, body: egui::Rect, ed: &mut StepEditor, nb: Option<&mut super::notebook::Notebook>, codes: Option<&super::saved_code::CodeList>, counts: &[(String, usize)], tables: &EditorTables, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let c = &m.c;
    let columns = tables.list.as_slice();
    // the pages list
    let steps_side = ed.kind == Kind::Steps && ed.shows(Panel::List);
    let side = egui::Rect::from_min_size(body.min, egui::vec2(if codes.is_some() { t::CODE_SIDE_W } else if steps_side { t::SLOG_SIDE_W } else { 0.0 }, body.height()));
    if let Some(list) = codes {
        super::saved_code::side(ui, side, ed, list, m, acts, rects);
    }
    if side.width() > 0.0 {
        ui.painter().vline(side.right() - 0.5, side.y_range(), egui::Stroke::new(1.0_f32, c.border));
    }
    let mut y = side.top() + t::SLOG_SIDE_PAD_Y;
    if steps_side {
        let lg = caps(ui, w::PAGES, t::SLOG_SIDE_LABEL, c.muted);
        ui.painter().galley(egui::pos2(side.left() + t::SLOG_SIDE_LABEL_PAD.x, y), lg.clone(), c.muted);
        y += lg.size().y + t::SLOG_SIDE_LABEL_PAD.y;
    }
    for (page, n) in counts.iter().filter(|_| steps_side) {
        let on = *page == ed.page;
        let h = line_h(t::SLOG_SIDE_TEXT) + 2.0 * t::SLOG_ROW_PAD.y;
        let r = egui::Rect::from_min_max(egui::pos2(side.left() + t::SLOG_ROW_MX, y), egui::pos2(side.right() - t::SLOG_ROW_MX, y + h));
        let resp = ui.interact(r, ui.scope_id().with(("slog_page", page.as_str())), egui::Sense::click());
        if on {
            ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(t::SLOG_ROW_RADIUS), c.accent_soft);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(t::SLOG_ROW_RADIUS), c.elevated);
        }
        let ink = if on { c.accent } else { c.text };
        let ng = galley(ui, page, t::SLOG_SIDE_TEXT, if on { theme::family_semibold() } else { egui::FontFamily::Proportional }, ink, None);
        ui.painter().galley(egui::pos2(r.left() + t::SLOG_ROW_PAD.x, r.center().y - ng.size().y * 0.5), ng, ink);
        let cg = galley(ui, &n.to_string(), t::SLOG_COUNT_TEXT, egui::FontFamily::Proportional, c.muted, None);
        ui.painter().galley(egui::pos2(r.right() - t::SLOG_ROW_PAD.x - cg.size().x, r.center().y - cg.size().y * 0.5), cg, c.muted);
        if resp.clicked() && !on {
            acts.push(Act::Page(page.clone()));
        }
        rects.push((format!("page:{page}"), r));
        y = r.bottom();
    }
    if steps_side {
        let ng = para(ui, w::SIDE_NOTE, t::SLOG_SIDE_NOTE, egui::FontFamily::Proportional, c.muted, side.width() - 2.0 * t::SLOG_SIDE_NOTE_PAD, t::SLOG_SNUG);
        let note_y = (side.bottom() - t::SLOG_SIDE_PAD_Y - ng.size().y).max(y + t::SLOG_SIDE_NOTE_PAD);
        ui.painter().galley(egui::pos2(side.left() + t::SLOG_SIDE_NOTE_PAD, note_y), ng, c.muted);
    }

    // the result pane on the right, and its splitter; a notebook has none: its results are under its cells
    let split_x = if ed.shows(Panel::Result) { result_side(ui, body, side.right(), ed, counts, m, acts, rects) } else { body.right() };

    // the editor and, under it, the helper
    let mid = egui::Rect::from_min_max(egui::pos2(side.right(), body.top()), egui::pos2(split_x, body.bottom()));
    let helper = ed.shows(Panel::Helper);
    let ref_h = if helper { ed.ref_h.clamp(t::SLOG_REF_MIN_H, (mid.height() * t::SLOG_REF_MAX_FRAC).max(t::SLOG_REF_MIN_H)) } else { 0.0 };
    ed.ref_h = if helper { ref_h } else { ed.ref_h };
    let code = if helper { egui::Rect::from_min_max(mid.min, egui::pos2(mid.right(), mid.bottom() - ref_h - t::SLOG_SPLIT)) } else { mid };
    let names: Vec<String> = columns.iter().flat_map(|(_, c)| c.iter().cloned()).fold(Vec::new(), |mut v, c| {
        if !v.contains(&c) {
            v.push(c);
        }
        v
    });
    match nb {
        Some(nb) => super::notebook::body(ui, code, ed, nb, columns, m, acts, rects),
        None => editor(ui, code, ed, &names, columns, m),
    }
    rects.push(("editor".to_string(), code));
    if helper {
        let row = egui::Rect::from_min_max(egui::pos2(mid.left(), code.bottom()), egui::pos2(mid.right(), code.bottom() + t::SLOG_SPLIT));
        let rr = ui.interact(row, ui.scope_id().with("slog_split_row"), egui::Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeRow);
        if rr.dragged() {
            ed.ref_h -= rr.drag_delta().y;
        }
        ui.painter().rect_filled(row, 0.0, if rr.hovered() || rr.dragged() { c.accent } else { c.border });
        let pane = egui::Rect::from_min_max(egui::pos2(mid.left(), row.bottom()), mid.max);
        super::step_editor_helper::helper(ui, pane, ed, tables, m, acts, rects);
    }
}

fn editor(ui: &mut egui::Ui, r: egui::Rect, ed: &mut StepEditor, names: &[String], tables: &[(String, Vec<String>)], m: &Mc) {
    let c = &m.c;
    let line = t::SLOG_CODE_TEXT * t::SLOG_CODE_LINE;
    // the step log also shows each step's number
    let stepno_w = if ed.kind == Kind::Steps { t::SLOG_STEPNO_W } else { 0.0 };
    let gutter_w = t::SLOG_GUTTER_W + stepno_w;
    if ed.kind == Kind::Steps && ed.numbers.0 != ed.text {
        ed.numbers = (ed.text.clone(), slog::step_numbers(&ed.text));
    }
    let gutter = egui::Rect::from_min_size(r.min, egui::vec2(gutter_w, r.height()));
    ui.painter().rect_filled(gutter, 0.0, c.elevated);
    ui.painter().vline(gutter.right() - 0.5, gutter.y_range(), egui::Stroke::new(1.0_f32, c.border));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(r);
    let dark = m.dark;
    let ink = c.text;
    let text_id = egui::Id::unique("slog_text");
    // E3: the keys that choose a suggestion are taken before the text box sees them (Escape closes the suggestions, not the
    // editor)
    // E4: Ctrl+Enter runs the query (the prototype's `handleIdeKeydown`)
    if ed.kind != Kind::Steps && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)) {
        ed.run_now = true;
    }
    if let Some(i) = suggestion_keys(ui, ed) {
        let (text, ac) = (&mut ed.text, &mut ed.ac);
        accept_suggestion(ui.ctx(), text, ac, text_id, i);
    }
    let mut after: Option<(egui::Rect, Option<usize>, bool)> = None;
    let mut galley_at: Option<(std::sync::Arc<egui::Galley>, egui::Pos2)> = None;
    egui::ScrollArea::vertical().id_salt("slog_scroll_v").auto_shrink([false, false]).show(&mut child, |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            // the line numbers, level with the lines (the prototype's py-3 would sit 2.6 px above them)
            let n = ed.text.split('\n').count();
            let nums: String = (1..=n).map(|i| i.to_string()).collect::<Vec<_>>().join("\n");
            let mut job = egui::text::LayoutJob::simple(nums, egui::FontId::new(t::SLOG_GUTTER_TEXT, egui::FontFamily::Monospace), c.muted, f32::INFINITY);
            job.halign = egui::Align::RIGHT;
            for s in &mut job.sections {
                s.format.line_height = Some(line);
            }
            let g = ui.fonts_mut(|f| f.layout_job(job));
            let (gr, _) = ui.allocate_exact_size(egui::vec2(gutter_w, g.size().y + 2.0 * t::SLOG_CODE_PAD.y), egui::Sense::hover());
            ui.painter().galley(egui::pos2(gr.left() + t::SLOG_GUTTER_W - t::SLOG_GUTTER_PAD_X, gr.top() + t::SLOG_CODE_PAD.y), g, c.muted);
            for (at, n) in ed.numbers.1.iter().filter(|_| stepno_w > 0.0) {
                let y = gr.top() + t::SLOG_CODE_PAD.y + (*at as f32 - 0.5) * line;
                if ui.is_rect_visible(egui::Rect::from_center_size(egui::pos2(gr.center().x, y), egui::vec2(gr.width(), line))) {
                    let sg = galley(ui, &w::step_no(*n), t::SLOG_STEPNO_TEXT, theme::family_medium(), c.accent, None);
                    ui.painter().galley(egui::pos2(gr.right() - t::SLOG_GUTTER_PAD_X - sg.size().x, y - sg.size().y * 0.5), sg, c.accent);
                }
            }
            egui::ScrollArea::horizontal().id_salt("slog_scroll_h").auto_shrink([false, true]).show(ui, |ui| {
                let kind = ed.kind;
                let mut layouter = |ui: &egui::Ui, s: &dyn egui::TextBuffer, _wrap: f32| {
                    let s = s.as_str();
                    ui.fonts_mut(|f| {
                        f.layout_job(match kind {
                            Kind::Sql => super::sql_editor::highlight(s, dark, ink),
                            Kind::Python => super::python_editor::highlight(s, dark, ink),
                            Kind::Steps => highlight(s, dark, ink),
                        })
                    })
                };
                let out = egui::TextEdit::multiline(&mut ed.text)
                        .id(text_id)
                        .font(egui::FontId::new(t::SLOG_CODE_TEXT, egui::FontFamily::Monospace))
                        // the frame carries the padding: egui 0.38 ignores `margin` when a frame is given, which left the lines 12 px
                        // above their numbers
                        .frame(egui::Frame::NONE.inner_margin(egui::epaint::MarginF32::symmetric(t::SLOG_CODE_PAD.x, t::SLOG_CODE_PAD.y)))
                        .desired_width(f32::INFINITY)
                        .desired_rows(((r.height() - 2.0 * t::SLOG_CODE_PAD.y) / line).floor().max(1.0) as usize)
                        .lock_focus(true)
                        .layouter(&mut layouter)
                        .show(ui);
                let cursor = out.state.cursor.char_range().map(|r| r.primary.index.0);
                // E5: pointing at a command shows its guide (the same text as the reference panel)
                if let Some(pos) = out.response.hover_pos() {
                    let at = out.galley.cursor_from_pos(pos - out.galley_pos).index.0;
                    if let Some(cmd) = complete::word_at(&ed.text, at).as_deref().and_then(micro_parquet::steps_lang::command) {
                        out.response.response.clone().on_hover_ui_at_pointer(|ui| {
                            ui.set_max_width(t::SLOG_TIP_W);
                            ui.label(egui::RichText::new(micro_parquet::steps_lang::guide::command_text(cmd)).font(egui::FontId::new(t::SLOG_SNIP_CODE, egui::FontFamily::Monospace)));
                        });
                    }
                }
                after = Some((out.response.rect, cursor, out.response.has_focus()));
                galley_at = Some((out.galley.clone(), out.galley_pos));
                if out.response.changed() {
                    ui.ctx().request_repaint();
                }
            });
        });
    });
    // E3: what to offer now, from the cursor after this frame's typing
    let now = match after {
        Some((_, Some(cur), true)) => match ed.kind {
            Kind::Steps => {
                let open: Vec<String> = tables.iter().map(|(n, _)| n.clone()).collect();
                complete::complete_with_tables(&ed.text, cur, names, &open)
            }
            Kind::Sql => micro_parquet::steps_lang::complete_code::complete_code(micro_parquet::steps_lang::complete_code::Lang::Sql, &ed.text, cur, tables),
            Kind::Python => micro_parquet::steps_lang::complete_code::complete_code(micro_parquet::steps_lang::complete_code::Lang::Python, &ed.text, cur, tables),
        }
        .filter(|c| ed.ac_off != Some(c.start)),
        _ => None,
    };
    let word = galley_at.as_ref().zip(now.as_ref()).map(|((g, pos), ac)| g.pos_from_cursor(egui::text::CCursor::new(ac.start)).translate(pos.to_vec2()));
    if let Some(i) = suggestion_box(ui, ed, now, r, word, m) {
        let (text, ac) = (&mut ed.text, &mut ed.ac);
        accept_suggestion(ui.ctx(), text, ac, text_id, i);
        ui.ctx().memory_mut(|mem| mem.request_focus(text_id));
    }
}

/// E3: the keys that choose a suggestion, taken before the text box sees them (Escape closes the suggestions, not the editor).
/// Gives the one that was accepted.
pub(super) fn suggestion_keys(ui: &mut egui::Ui, ed: &mut StepEditor) -> Option<usize> {
    let ac = ed.ac.clone()?;
    let n = ac.items.len();
    let mut accept = None;
    ui.input_mut(|i| {
        if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
            ed.ac_pick = (ed.ac_pick + 1) % n;
        }
        if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
            ed.ac_pick = (ed.ac_pick + n - 1) % n;
        }
        if i.consume_key(egui::Modifiers::NONE, egui::Key::Tab) || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
            accept = Some(ed.ac_pick.min(n - 1));
        }
        if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
            ed.ac_off = Some(ac.start);
        }
    });
    accept
}

/// Shows the suggestions `now` by the word at `word`, inside `r`; gives the one that was clicked.
pub(super) fn suggestion_box(ui: &egui::Ui, ed: &mut StepEditor, now: Option<complete::Completion>, r: egui::Rect, word: Option<egui::Rect>, m: &Mc) -> Option<usize> {
    let c = &m.c;
    if now.as_ref().map(|c| &c.items) != ed.ac.as_ref().map(|c| &c.items) {
        ed.ac_pick = 0;
    }
    ed.ac = now;
    if let Some(ac) = ed.ac.clone() {
        // G4: the box opens under the word being typed, and stays inside the editor (above the line when there is no room below)
        let row_h = line_h(t::SLOG_AC_TEXT) + 2.0 * t::SLOG_AC_ROW_PAD.y;
        let box_h = 2.0 * t::SLOG_AC_PAD + 2.0 + line_h(t::SLOG_AC_LABEL) + 2.0 * t::SLOG_AC_LABEL_PAD.y + ac.items.len() as f32 * row_h;
        let at = match word {
            Some(cur) => {
                let (x, below, top) = (cur.left(), cur.bottom() + t::SLOG_AC_GAP, cur.top() - t::SLOG_AC_GAP);
                let y = if below + box_h > r.bottom() && top - box_h >= r.top() { top - box_h } else { below };
                egui::pos2(x.min(r.right() - t::SLOG_AC_W - t::SLOG_AC_GAP).max(r.left()), y.min(r.bottom() - box_h).max(r.top()))
            }
            None => r.min,
        };
        let mut clicked = None;
        egui::Area::new(egui::Id::unique("slog_ac")).order(egui::Order::Tooltip).fixed_pos(at).show(ui.ctx(), |ui| {
            let n = ac.items.len() as f32;
            let label = caps(ui, w::SUGGESTIONS, t::SLOG_AC_LABEL, c.muted);
            let row_h = line_h(t::SLOG_AC_TEXT) + 2.0 * t::SLOG_AC_ROW_PAD.y;
            let label_h = label.size().y + 2.0 * t::SLOG_AC_LABEL_PAD.y;
            let box_ = egui::Rect::from_min_size(at, egui::vec2(t::SLOG_AC_W, label_h + n * row_h + 2.0 * t::SLOG_AC_PAD + 2.0));
            ui.painter().add(m.shadow_lg.as_shape(box_, egui::epaint::CornerRadiusF32::same(t::SLOG_AC_RADIUS)));
            ui.painter().rect(box_, egui::epaint::CornerRadiusF32::same(t::SLOG_AC_RADIUS), c.surface, egui::Stroke::new(1.0_f32, c.border), egui::StrokeKind::Middle);
            ui.allocate_rect(box_, egui::Sense::hover());
            let inner = box_.shrink(1.0 + t::SLOG_AC_PAD);
            ui.painter().galley(inner.min + t::SLOG_AC_LABEL_PAD, label, c.muted);
            let mut y = inner.top() + label_h;
            for (i, item) in ac.items.iter().enumerate() {
                let row = egui::Rect::from_min_size(egui::pos2(inner.left(), y), egui::vec2(inner.width(), row_h));
                let resp = ui.interact(row, egui::Id::unique(("slog_ac_row", i)), egui::Sense::click());
                let on = resp.hovered() || i == ed.ac_pick;
                if on {
                    ui.painter().rect_filled(row, egui::epaint::CornerRadiusF32::same(t::SLOG_AC_ROW_RADIUS), c.accent_soft);
                }
                let ink = if on { c.accent } else { c.text };
                let g = galley(ui, item, t::SLOG_AC_TEXT, egui::FontFamily::Monospace, ink, Some(row.width() - 2.0 * t::SLOG_AC_ROW_PAD.x));
                ui.painter().galley(egui::pos2(row.left() + t::SLOG_AC_ROW_PAD.x, row.center().y - g.size().y * 0.5), g, ink);
                if resp.clicked() {
                    clicked = Some(i);
                }
                y = row.bottom();
            }
        });
        return clicked;
    }
    None
}

/// Puts suggestion `i` in place of the word typed so far and the cursor after it.
pub(super) fn accept_suggestion(ctx: &egui::Context, text: &mut String, offered: &mut Option<complete::Completion>, id: egui::Id, i: usize) {
    let Some(ac) = offered.clone() else { return };
    let Some(item) = ac.items.get(i) else { return };
    let Some(mut st) = egui::TextEdit::load_state(ctx, id) else { return };
    let Some(cur) = st.cursor.char_range().map(|r| r.primary.index.0) else { return };
    let chars: Vec<char> = text.chars().collect();
    let (start, cur) = (ac.start.min(chars.len()), cur.min(chars.len()));
    if start > cur {
        return;
    }
    *text = chars[..start].iter().collect();
    text.push_str(item);
    text.extend(chars[cur..].iter());
    st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(start + item.chars().count()))));
    st.store(ctx, id);
    *offered = None;
    ctx.request_repaint();
}

/// The result pane at the right of `body` and the splitter before it; gives the splitter's left edge.
#[allow(clippy::too_many_arguments)]
fn result_side(ui: &mut egui::Ui, body: egui::Rect, side_right: f32, ed: &mut StepEditor, counts: &[(String, usize)], m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) -> f32 {
    let c = &m.c;
    // the text keeps some room beside the list and the help
    let max_res = (body.width() * t::SLOG_RES_MAX_FRAC).min(body.right() - side_right - t::SLOG_SPLIT - t::SLOG_CODE_MIN_W).max(t::SLOG_RES_MIN_W);
    ed.res_w = ed.res_w.clamp(t::SLOG_RES_MIN_W, max_res);
    let res = egui::Rect::from_min_max(egui::pos2(body.right() - ed.res_w, body.top()), body.max);
    let split = egui::Rect::from_min_max(egui::pos2(res.left() - t::SLOG_SPLIT, body.top()), egui::pos2(res.left(), body.bottom()));
    let sr = ui.interact(split, ui.scope_id().with("slog_split_col"), egui::Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeColumn);
    if sr.dragged() {
        ed.res_w -= sr.drag_delta().x;
    }
    ui.painter().rect_filled(split, 0.0, if sr.hovered() || sr.dragged() { c.accent } else { c.border });
    result_pane(ui, res, ed, counts, m, acts, rects);
    split.left()
}

fn result_pane(ui: &mut egui::Ui, res: egui::Rect, ed: &StepEditor, counts: &[(String, usize)], m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let c = &m.c;
    ui.painter().rect_filled(res, egui::epaint::CornerRadiusF32 { se: t::SLOG_RADIUS, ..Default::default() }, m.canvas);
    let sql = ed.kind != Kind::Steps;
    let meta = match &ed.pane {
        _ if ed.kind == Kind::Python => super::python_editor::pane_meta(&ed.pane),
        _ if sql => super::sql_editor::pane_meta(&ed.pane),
        Pane::Check(v) => {
            let steps: usize = v.iter().map(|t| t.steps).sum();
            let errors = v.iter().filter(|t| t.stop.is_some()).count();
            format!("{steps} steps \u{00b7} {errors} errors")
        }
        Pane::Replay => "Replay".to_string(),
        Pane::Busy(_) | Pane::Sql(_) | Pane::Ready(_) | Pane::Python(_) => String::new(),
        _ => w::RES_META.to_string(),
    };
    let tg = galley(ui, if sql { crate::ui::v6::words::sqleditor::RES_TITLE } else { w::RES_TITLE }, t::SLOG_PANE_HEAD_TEXT, theme::family_semibold(), c.text, None);
    let head = egui::Rect::from_min_size(res.min, egui::vec2(res.width(), tg.size().y + 2.0 * t::SLOG_RES_HEAD_PAD.y));
    ui.painter().rect_filled(head, 0.0, c.surface);
    ui.painter().hline(head.x_range(), head.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
    ui.painter().galley(egui::pos2(head.left() + t::SLOG_RES_HEAD_PAD.x, head.center().y - tg.size().y * 0.5), tg.clone(), c.text);
    let room = head.width() - 2.0 * t::SLOG_RES_HEAD_PAD.x - tg.size().x - t::SLOG_BAR_GAP;
    if room > 0.0 && !meta.is_empty() {
        let mg = galley(ui, &meta, t::SLOG_PANE_HEAD_TEXT, egui::FontFamily::Proportional, c.muted, Some(room));
        ui.painter().galley(egui::pos2(head.right() - t::SLOG_RES_HEAD_PAD.x - mg.size().x, head.center().y - mg.size().y * 0.5), mg, c.muted);
    }
    let inner = egui::Rect::from_min_max(head.left_bottom(), res.max).shrink(t::SLOG_RES_PAD);
    let wd = inner.width();
    let mut y = inner.top();
    let p = ui.painter().clone();
    let text = |s: &str, colour: egui::Color32, y: &mut f32| {
        let g = para(ui, s, t::SLOG_RES_TEXT, egui::FontFamily::Proportional, colour, wd, t::SLOG_RELAXED);
        let h = g.size().y;
        p.galley(egui::pos2(inner.left(), *y), g, colour);
        *y += h;
    };
    match &ed.pane {
        Pane::Intro => text(w::INTRO, c.muted, &mut y),
        Pane::Ready(s) => text(s, c.muted, &mut y),
        Pane::Sql(p) => super::sql_editor::result_table(ui, inner, p, m),
        Pane::Python(p) => super::python_editor::result(ui, inner, p, m, |ui, inner, y, s| boxed(ui, inner, y, s, m.bad_soft, m.bad)),
        Pane::Busy(s) => text(s, c.muted, &mut y),
        Pane::Message { ok, text: s } => {
            let (fill, ink) = if *ok { (c.accent_soft, c.accent) } else { (m.bad_soft, m.bad) };
            boxed(ui, inner, &mut y, s, fill, ink);
        }
        Pane::Check(v) => {
            let steps: usize = v.iter().map(|t| t.steps).sum();
            match v.iter().find_map(|t| t.stop.as_ref().map(|s| (t.name.as_str(), s))) {
                None => boxed(ui, inner, &mut y, &format!("\u{2713} All {steps} steps read back cleanly and run on their tables. Replaying them rebuilds these tables exactly."), c.accent_soft, c.accent),
                Some((name, stop)) => boxed(ui, inner, &mut y, &format!("\"{name}\": {}", stop.text()), m.bad_soft, m.bad),
            }
            // the changes on each page
            let row_h = line_h(t::SLOG_RES_TABLE_TEXT) + 2.0 * t::SLOG_RES_ROW_PAD;
            let cell = |s: &str, x: f32, y: f32, right: bool, colour: egui::Color32| {
                let g = galley(ui, s, t::SLOG_RES_TABLE_TEXT, egui::FontFamily::Proportional, colour, None);
                let px = if right { x - g.size().x } else { x };
                ui.painter().galley(egui::pos2(px, y + t::SLOG_RES_ROW_PAD), g, colour);
            };
            cell(w::PAGE_HEAD, inner.left(), y, false, c.muted);
            cell(w::STEPS_HEAD, inner.right(), y, true, c.muted);
            y += row_h;
            for (page, n) in counts.iter().skip(1).filter(|(_, n)| *n > 0) {
                ui.painter().hline(inner.x_range(), y, egui::Stroke::new(1.0_f32, c.border));
                cell(page, inner.left(), y, false, c.text);
                cell(&n.to_string(), inner.right(), y, true, c.text);
                y += row_h;
            }
            y += t::SLOG_OK_MB;
            for tc in v {
                let line = match (&tc.before, &tc.after) {
                    (Some(b), Some(a)) => {
                        let rows = format!("{} rows (file {})", a.rows, b.rows);
                        match (&tc.control, a.sum, b.sum) {
                            (Some(col), Some(after), Some(before)) => {
                                let same = (after - before).abs() < 0.005;
                                format!(
                                    "\"{}\": {col} total after step #{}: {} ({}). {rows}.",
                                    tc.name,
                                    tc.steps,
                                    format_with_commas(after, 2),
                                    if same { "matches the file".to_string() } else { format!("the file has {}", format_with_commas(before, 2)) }
                                )
                            }
                            _ => format!("\"{}\": {rows} after step #{}. No control column to total.", tc.name, tc.steps),
                        }
                    }
                    _ => continue,
                };
                text(&line, c.muted, &mut y);
            }
        }
        Pane::Outdated => {
            boxed(ui, inner, &mut y, w::PROJECT_CHANGED, m.bad_soft, m.bad);
            let r = egui::Rect::from_min_size(egui::pos2(inner.left(), y), button_size(ui, w::RELOAD, true));
            if button(ui, r, w::RELOAD, Look::Plain, true, None, m).clicked() {
                acts.push(Act::Reload);
            }
            rects.push((w::RELOAD.to_string(), r));
        }
        Pane::Replay => {
            let g = galley(ui, w::REPLAY_TITLE, t::SLOG_RES_TEXT, theme::family_semibold(), c.text, Some(wd));
            let h = g.size().y;
            ui.painter().galley(egui::pos2(inner.left(), y), g, c.text);
            y += h + t::SLOG_RES_ROW_PAD * 2.0;
            for (i, s) in w::REPLAY_STEPS.iter().enumerate() {
                text(&format!("{}. {s}", i + 1), c.muted, &mut y);
            }
            y += t::SLOG_OK_MB;
            let s = button_size(ui, w::CHOOSE_FILE, true);
            let r = egui::Rect::from_min_size(egui::pos2(inner.left(), y), s);
            if button(ui, r, w::CHOOSE_FILE, Look::Primary, true, None, m).clicked() {
                acts.push(Act::ChooseReplayFile);
            }
            rects.push((w::CHOOSE_FILE.to_string(), r));
        }
    }
}

/// The coloured box of a result (`p-2.5 rounded-lg mb-3 font-medium`).
fn boxed(ui: &egui::Ui, inner: egui::Rect, y: &mut f32, s: &str, fill: egui::Color32, ink: egui::Color32) {
    let g = para(ui, s, t::SLOG_RES_TEXT, theme::family_medium(), ink, inner.width() - 2.0 * t::SLOG_OK_PAD, t::SLOG_RELAXED);
    let r = egui::Rect::from_min_size(egui::pos2(inner.left(), *y), egui::vec2(inner.width(), g.size().y + 2.0 * t::SLOG_OK_PAD));
    ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(t::SLOG_SNIP_RADIUS), fill);
    ui.painter().galley(r.min + egui::vec2(t::SLOG_OK_PAD, t::SLOG_OK_PAD), g, ink);
    *y = r.bottom() + t::SLOG_OK_MB;
}
