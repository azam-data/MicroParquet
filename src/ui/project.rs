//! Project files in the UI (Phase 8 W4): File ▸ New project, Open project…, Open recent project, Save project,
//! Save project as… and Close project; the Sources dialog that comes before a project opens; the question asked
//! when there are unsaved changes; and the placeholder tab of a tab that did not open.
//!
//! The format and the rebuild rules are in `micro_parquet::project`; this file draws the dialogs and drives the
//! worker tab by tab ("Opening 4 of 9: Gap ladder").

use crate::ui::chart::{scale_word, tab_key, ChartTabInfo};
use crate::ui::prelude::*;
use crate::ui::v6::viewer_file_page::PasswordBox;
use crate::ui::window_kit as kit;
use micro_parquet::commands::CommandId;
use micro_parquet::project::{
    build_project_for, build_project_progress, changed_since_saved, hashing_text, load_project, look_in_folder, opened_summary, project_dir_of, project_name, push_recent, with_project_ext, source_rows, short_date, write_project, Excluded, HashCache, Opener,
    Prepared, Project, ProjectTab, SourceRow, SourceStatus, TabSnapshot,
};
use micro_parquet::tab_jobs::{ProjectBuilt, ProjectChecked, ProjectLoaded};
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

pub const SOURCES_TITLE: &str = "Sources";
pub const PROMPT_TITLE: &str = "Unsaved changes";
pub const SAVE_TITLE: &str = "Save project";
pub const RECENT_TITLE: &str = "Open recent project";

/// What waits for the answer to "Save / Don't save / Cancel".
#[derive(Clone, Debug, PartialEq)]
pub enum AfterPrompt {
    /// The window was asked to close.
    Quit,
    NewProject,
    /// Choose a project file, then open it.
    OpenProject,
    /// Open this project file.
    OpenPath(PathBuf),
    CloseProject,
    /// Save the viewer copy beside the project just saved.
    ViewerCopy,
}

/// What the project dialogs drew, for the render tests.
#[derive(Clone, Debug, Default)]
pub struct ProjectRects {
    pub buttons: Vec<(String, egui::Rect)>,
    /// One per file of the Sources dialog (its name) and its status text.
    pub rows: Vec<(String, egui::Rect)>,
    pub statuses: Vec<(String, egui::Rect)>,
    pub message: Option<egui::Rect>,
}

/// A project's pages and settings: all of it but the tabs, which are built on a worker.
pub(crate) struct ProjectPages {
    model: micro_parquet::model::Model,
    dashboard: Option<micro_parquet::dashboard::Dashboard>,
    extended_charts: Vec<micro_parquet::project::SavedExtendedChart>,
    report_design: Option<micro_parquet::report_studio::ReportDesign>,
    slides: micro_parquet::slides::SlideBook,
    report_ids: std::collections::HashSet<u64>,
    visual_only_ids: std::collections::HashSet<u64>,
    step_log: Vec<micro_parquet::change::LogLine>,
    pub saved_code: Vec<micro_parquet::saved_code::SavedCode>,
    viewer_only: bool,
}

impl ProjectPages {
    /// `keys`: the key each tab has in `project`.
    pub(crate) fn put(self, project: &mut Project, keys: &[(u64, String)]) {
        let of = |ids: std::collections::HashSet<u64>| {
            let mut v: Vec<String> = keys.iter().filter(|(id, _)| ids.contains(id)).map(|(_, k)| k.clone()).collect();
            v.sort();
            v
        };
        project.model = self.model;
        project.dashboard = self.dashboard;
        project.extended_charts = self.extended_charts;
        project.report_design = self.report_design;
        project.slides = self.slides;
        project.report_tabs = of(self.report_ids);
        project.visual_only_tabs = of(self.visual_only_ids);
        project.step_log = self.step_log;
        project.saved_code = self.saved_code;
        project.viewer_only = self.viewer_only;
    }
}

/// The Sources dialog: the project, and the files relinked so far.
pub struct SourcesDraft {
    pub project: Project,
    pub path: PathBuf,
    pub relinks: BTreeMap<String, PathBuf>,
    pub rows: Vec<SourceRow>,
    pub note: String,
    /// A project with its data inside: where that is now.
    pub data: Option<OpenData>,
}

/// An open project that has its data inside (`micro_parquet::project_data`).
#[derive(Clone, Debug)]
pub struct OpenData {
    pub folder: std::sync::Arc<micro_parquet::project_data::DataFolder>,
    /// Kept while the project is open, so Save can lock the file again.
    pub password: PasswordBox,
    /// The project as it was last opened or saved.
    pub project: Project,
}

/// A save with the data inside: its password, and whether it is a copy to send (the open project stays the one it is).
#[derive(Clone, Debug)]
pub struct DataSave {
    pub password: PasswordBox,
    pub copy: bool,
}

/// Such a file being written.
#[derive(Debug)]
pub struct DataWriting {
    pub how: DataSave,
    pub project: Project,
    /// What the project was like when the writing began.
    pub fp: String,
    pub left_out: usize,
}

/// The Save dialog that lists the tabs left out.
pub struct SaveDraft {
    pub project: Project,
    pub excluded: Vec<Excluded>,
    pub keys: Vec<(u64, String)>,
    pub path: PathBuf,
}

/// A project being opened: tabs are built one after the other, in dependency order.
pub struct Opening {
    pub opener: Opener,
    pub order: Vec<usize>,
    pub pos: usize,
    /// The tab on the worker: its id and its place in the project.
    pub in_flight: Option<(u64, usize)>,
    pub opened: usize,
    pub failures: Vec<(String, String)>,
    pub path: PathBuf,
    pub relinks: BTreeMap<String, PathBuf>,
}

#[derive(Default)]
pub struct ProjectState {
    /// A project is open (it may not have a file yet).
    pub active: bool,
    pub path: Option<PathBuf>,
    pub name: String,
    /// The key each tab has in the project, by tab id.
    pub keys: HashMap<u64, String>,
    /// The recipe of each tab that did not open, so saving the project again keeps it.
    pub kept: HashMap<u64, ProjectTab>,
    /// What the tabs looked like when the project was saved or opened.
    pub saved_fp: String,
    pub dirty: bool,
    pub fp_checked_at: f64,
    pub hash_cache: HashCache,
    pub sources: Option<SourcesDraft>,
    /// v6 P5: a project that holds Python scripts not allowed on this PC before, waiting for the person's answer: the project to open, how many scripts, their fingerprint.
    pub python_ask: Option<(SourcesDraft, usize, String)>,
    pub save: Option<SaveDraft>,
    pub opening: Option<Opening>,
    pub prompt: Option<AfterPrompt>,
    /// What to do once a save that the prompt asked for is done.
    pub after_save: Option<AfterPrompt>,
    /// The project is being built and hashed on the worker.
    pub saving: bool,
    /// The open project has its data inside; the save under way puts the data inside; that file is being written.
    pub data: Option<OpenData>,
    pub data_save: Option<DataSave>,
    pub data_writing: Option<DataWriting>,
    pub close_confirmed: bool,
    pub quit_now: bool,
    /// The line "9 tabs opened, 1 failed: …" of the last open.
    pub last_summary: String,
    pub rects: ProjectRects,
    /// The model of the project: its links (Phase 9 M0), saved in the project file.
    pub model: micro_parquet::model::Model,
    /// The project's dashboard (Phase 10); kept so saving the project again never drops it.
    pub dashboard: Option<micro_parquet::dashboard::Dashboard>,
    /// The tabs sent to the Report view with "Send to report" (by tab id), and the keys the project file listed for them while it opens.
    pub report_ids: std::collections::HashSet<u64>,
    pub report_pending: Vec<String>,
    /// R20: the pivots built from the Visuals shelves that stay in Visuals (not shown in Data), and the keys the project file
    /// listed for them while it opens.
    pub visual_only_ids: std::collections::HashSet<u64>,
    pub visual_only_pending: Vec<String>,
    /// v6 F2: the step log (every change, in order), saved in the project file. Only the one change path adds to it.
    pub step_log: Vec<micro_parquet::change::LogLine>,
    /// The named SQL queries and Python notebooks, saved in the project file.
    pub saved_code: Vec<micro_parquet::saved_code::SavedCode>,
    /// The nickname of each table that has one, by tab id: what SQL and Python call it (also with no project open).
    pub nicknames: HashMap<u64, String>,
    /// v6 S3: the project is a viewer copy (it opened in Viewer mode); saving keeps that until the author switches to Author mode.
    pub viewer_only: bool,
    /// Saved Extended Chart Studio charts (Group C), persisted in the project file.
    pub extended_charts: Vec<micro_parquet::project::SavedExtendedChart>,
    /// What the app knows of the links: the key checks, the open Links dialog.
    pub model_ui: crate::ui::model::ModelState,
    /// Tests: the file or folder the dialog would give, and how often a dialog was asked for.
    #[cfg(test)]
    pub test_pick: Option<PathBuf>,
    #[cfg(test)]
    pub test_dir: Option<PathBuf>,
    #[cfg(test)]
    pub dialog_requests: u32,
}

/// The window title: "MicroParquet v1.9.0 — Treasury Oct • — loans.csv".
pub fn project_window_title(project: Option<(&str, bool)>, file: Option<&str>) -> String {
    let mut t = format!("{} v{}", micro_parquet::edition::APP_NAME, micro_parquet::edition::APP_VERSION);
    if let Some((name, dirty)) = project {
        t.push_str(&format!(" \u{2014} {}{}", name, if dirty { " \u{2022}" } else { "" }));
    }
    if let Some(f) = file.map(str::trim).filter(|f| !f.is_empty()) {
        t.push_str(&format!(" \u{2014} {}", f));
    }
    t
}

fn status_text(r: &SourceRow) -> String {
    match &r.status {
        SourceStatus::Found => "Found".to_string(),
        SourceStatus::Changed { .. } => "Changed".to_string(),
        SourceStatus::Missing => "Missing".to_string(),
    }
}

fn status_detail(r: &SourceRow) -> Option<String> {
    match &r.status {
        SourceStatus::Changed { saved, now } => Some(format!(
            "Saved {} ({} bytes), now {} ({} bytes).",
            short_date(saved.1),
            format_with_commas(saved.0 as f64, 0),
            short_date(now.1),
            format_with_commas(now.0 as f64, 0)
        )),
        _ => None,
    }
}

impl MicroParquetApp {
    // ---------------------------------------------------------------------------- what the project is

    /// A short fingerprint of everything a project saves: the tabs in order, their steps and formats, and the chart tabs.
    pub(crate) fn project_fingerprint(&self) -> String {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for t in &self.tabs {
            t.id.hash(&mut h);
            t.title.hash(&mut h);
            // (nothing is hashed for a table without a nickname)
            if let Some(n) = self.project.nicknames.get(&t.id) {
                n.hash(&mut h);
            }
            // what the tab is made from, not the files' sizes and dates: a data file that changes is not a change to the project
            // (a chart tab's own table is made again from its source, so it is left out)
            if !self.chart_tabs.contains_key(&t.id) {
                format!("{:?}", t.source).hash(&mut h);
                // data kept inside the project is a part of it: a table fetched again is a change to save
                if let Some(data) = &self.project.data {
                    for f in t.source.files().iter().filter(|f| f.starts_with(data.folder.path())) {
                        micro_parquet::project::file_stamp(f).ok().hash(&mut h);
                    }
                }
            }
            for s in &t.steps {
                format!("{:?}", s).hash(&mut h);
            }
            format!("{:?}", t.col_formats.iter().collect::<BTreeMap<_, _>>()).hash(&mut h);
            format!("{:?}", t.summary.iter().collect::<BTreeMap<_, _>>()).hash(&mut h);
            t.control_col.hash(&mut h);
            if let Some(info) = self.chart_tabs.get(&t.id) {
                serde_json::to_string(&info.data.spec).unwrap_or_default().hash(&mut h);
            }
        }
        // the model's links are part of the project (nothing is hashed with no links: a project without a model hashes as before)
        if !self.project.model.is_empty() {
            format!("{:?}", self.project.model).hash(&mut h);
        }
        if !self.project.extended_charts.is_empty() {
            format!("{:?}", self.project.extended_charts).hash(&mut h);
        }
        // the dashboard is part of the project (nothing is hashed without one: a project without a dashboard hashes as before)
        if let Some(d) = &self.project.dashboard {
            format!("{:?}", d).hash(&mut h);
        }
        // R12: the report design (nothing is hashed while it is blank: a project without one hashes as before)
        if !self.shell6.report.is_blank() {
            format!("{:?}", self.shell6.report).hash(&mut h);
        }
        // the decks (nothing is hashed without one; which deck is open is not a change)
        if !self.shell6.slides.decks.is_empty() {
            format!("{:?}", self.shell6.slides.decks).hash(&mut h);
        }
        // the tabs sent to the report (nothing is hashed when there are none)
        if !self.project.report_ids.is_empty() {
            let mut ids: Vec<u64> = self.project.report_ids.iter().copied().collect();
            ids.sort_unstable();
            ids.hash(&mut h);
        }
        // R20: the pivots kept in Visuals only (nothing is hashed when there are none)
        if !self.project.visual_only_ids.is_empty() {
            let mut ids: Vec<u64> = self.project.visual_only_ids.iter().copied().collect();
            ids.sort_unstable();
            ("visual_only", ids).hash(&mut h);
        }
        // the saved queries and notebooks (nothing is hashed when there are none)
        if !self.project.saved_code.is_empty() {
            format!("{:?}", self.project.saved_code).hash(&mut h);
        }
        format!("{:016x}", h.finish())
    }

    /// The project has changes that are not saved.
    pub(crate) fn project_unsaved(&self) -> bool {
        self.project.active && self.project.opening.is_none() && self.project_fingerprint() != self.project.saved_fp
    }

    pub(crate) fn project_snapshots(&self) -> Vec<TabSnapshot> {
        self.tabs
            .iter()
            .map(|t| TabSnapshot {
                id: t.id,
                key: self.project.keys.get(&t.id).cloned(),
                title: t.title.clone(),
                nickname: self.project.nicknames.get(&t.id).cloned(),
                source: t.source.clone(),
                steps: t.steps.clone(),
                exec_steps: t.exec_steps,
                col_formats: t.col_formats.clone(),
                summary: t.summary.clone(),
                control_col: t.control_col.clone(),
                chart: self.settings.chart.get(&tab_key(t)).cloned(),
                chart_tab: self.chart_tabs.get(&t.id).and_then(|i| i.source_tab.map(|s| (i.next_spec.clone().unwrap_or_else(|| i.data.spec.clone()), s))),
                kept: self.project.kept.get(&t.id).cloned(),
                made: self.shell6.refresh.derived.get(&t.id).cloned(),
            })
            .collect()
    }

    /// Called every frame: keeps the "•" up to date and moves an opening project on.
    pub(crate) fn project_tick(&mut self, ctx: &egui::Context) {
        if self.project.quit_now {
            self.project.quit_now = false;
            self.project.close_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.model_scope_refresh();
        self.project_advance();
        self.model_tick();
        self.model_scope_refresh();
        self.pivot_report_tick();
        self.refresh_tick(ctx);
        self.recovery_tick(ctx);
        if self.project.active {
            let now = ctx.input(|i| i.time);
            if now - self.project.fp_checked_at > 0.4 { // not a size: seconds between two checks of the unsaved marker
                self.project.fp_checked_at = now;
                self.project.dirty = self.project_unsaved();
            }
        } else {
            self.project.dirty = false;
        }
    }

    // ---------------------------------------------------------------------------- commands

    pub(crate) fn run_project_command(&mut self, id: CommandId) {
        match id {
            CommandId::ProjectNew => self.project_request(AfterPrompt::NewProject),
            CommandId::ProjectOpen => self.project_request(AfterPrompt::OpenProject),
            CommandId::ProjectRecent => self.active_tool = ActiveToolModal::ProjectRecent,
            CommandId::ProjectSave => self.project_save(None),
            CommandId::ProjectSaveAs => self.project_save_as(None),
            CommandId::ProjectSaveData => self.open_data_save(),
            CommandId::ProjectViewerCopy => self.open_viewer_copy(),
            CommandId::ProjectViewerFile => self.open_viewer_save(),
            CommandId::ProjectClose => self.project_request(AfterPrompt::CloseProject),
            CommandId::ProjectNextMonth => self.open_next_month(),
            _ => {}
        }
    }

    /// Does `action`, after asking about unsaved changes when there are some.
    pub(crate) fn project_request(&mut self, action: AfterPrompt) {
        if action != AfterPrompt::Quit && self.editor_holds_project() {
            return;
        }
        if self.project_data_writing() {
            self.status_message = crate::ui::v6::words::project_data::BUSY.to_string();
            return;
        }
        // code being typed is part of the work
        self.code_keep();
        self.slides_keep();
        let unsaved = self.project_unsaved() || (!self.project.active && !self.tabs.is_empty() && !matches!(action, AfterPrompt::Quit));
        if unsaved && !(action == AfterPrompt::Quit && self.project.close_confirmed) {
            self.project.prompt = Some(action);
            self.active_tool = ActiveToolModal::ProjectPrompt;
        } else {
            self.project_do(action);
        }
    }

    fn project_do(&mut self, action: AfterPrompt) {
        match action {
            AfterPrompt::Quit => self.project.quit_now = true,
            AfterPrompt::NewProject => self.project_new_named(),
            AfterPrompt::OpenProject => {
                if let Some(p) = self.project_pick_file(None) {
                    self.project_open_path(p);
                }
            }
            AfterPrompt::OpenPath(p) => self.project_open_path(p),
            AfterPrompt::CloseProject => self.project_close(),
            AfterPrompt::ViewerCopy => self.save_viewer_copy(),
        }
    }

    /// The file dialog (or, in tests, the file the test picked). `save`: the name suggested for a file to write; `None` opens one.
    fn project_pick_file(&mut self, save: Option<&str>) -> Option<PathBuf> {
        #[cfg(test)]
        {
            self.project.dialog_requests += 1;
            let _ = save;
            self.project.test_pick.take()
        }
        #[cfg(not(test))]
        {
            let dir = micro_parquet::project::projects_dir();
            let d = rfd::FileDialog::new().set_directory(if dir.is_dir() { dir } else { self.paths.root_dir.clone() });
            if let Some(name) = save {
                let ext = micro_parquet::edition::PROJECT_EXT;
                d.add_filter(micro_parquet::edition::PROJECT_SAVE_LABEL, &[ext]).set_file_name(format!("{name}.{ext}")).save_file()
            } else {
                d.add_filter(micro_parquet::edition::PROJECT_FILTER_LABEL, &micro_parquet::edition::openable_exts()).pick_file()
            }
        }
    }

    pub(crate) fn project_pick_folder(&mut self) -> Option<PathBuf> {
        #[cfg(test)]
        {
            self.project.dialog_requests += 1;
            self.project.test_dir.take()
        }
        #[cfg(not(test))]
        {
            rfd::FileDialog::new().pick_folder()
        }
    }

    pub(crate) fn close_all_tabs(&mut self) {
        while !self.tabs.is_empty() {
            self.close_tab(0);
        }
        self.chart_tabs.clear();
        self.project.keys.clear();
        self.project.kept.clear();
        self.project.nicknames.clear();
        self.project.opening = None;
        self.project.model = micro_parquet::model::Model::default();
        self.shell6.reset_measures_ui();
        self.project.dashboard = None;
        self.shell6.report = Default::default();
        self.shell6.report_selected = None;
        self.shell6.slides = Default::default();
        self.shell6.slides_page = Default::default();
        self.shell6.report_errors.clear();
        // the undo steps belong to the project that closed (they would put its report or dashboard back into the next one)
        self.shell6.undo_stack = Default::default();
        self.shell6.proposed.clear();
        self.project.step_log.clear();
        self.editor_drop();
        self.project.saved_code.clear();
        self.shell6.code_last.clear();
        self.shell6.notebook = None;
        micro_parquet::python::gate::set_off(false);
        self.project.viewer_only = false;
        self.project.data = None;
        self.project.report_ids.clear();
        self.project.report_pending.clear();
        self.project.visual_only_ids.clear();
        self.project.visual_only_pending.clear();
        self.project.model_ui = crate::ui::model::ModelState::default();
    }

    /// New Project: the file window names the new project and saves it before the open one is closed, so Cancel (or a
    /// file that cannot be written) leaves everything as it was. In Viewer mode nothing can be saved, so no file is asked for.
    fn project_new_named(&mut self) {
        if self.shell6.mode.is_read_only() {
            self.project_new();
            return;
        }
        if self.project.saving {
            self.status_message = "The project is being saved. Wait for it to finish, then press New Project again.".to_string();
            return;
        }
        let Some(path) = self.project_pick_file(Some("Untitled")).map(with_project_ext) else {
            self.status_message = "No new project was started.".to_string();
            return;
        };
        if self.project.path.as_ref() == Some(&path) {
            self.status_message = "That file is the project you have open. Press New Project again and type another name.".to_string();
            return;
        }
        let empty = build_project_progress(&[], None, &project_dir_of(&path), &self.paths, &mut HashCache::default(), &|_: &str, _, _| false)
            .and_then(|built| write_project(&path, &built.project));
        if let Err(e) = empty {
            self.status_message = format!("No new project was started: {e:#}");
            return;
        }
        self.project_new();
        self.project.name = project_name(&path);
        self.project.saved_fp = self.project_fingerprint();
        push_recent(&mut self.settings.recent_projects, &path);
        self.status_message = format!("New project {} saved to {}.", self.project.name, path.display());
        self.project.path = Some(path);
        self.save_settings();
    }

    fn project_new(&mut self) {
        self.close_all_tabs();
        self.project.active = true;
        self.project.path = None;
        self.project.name = "Untitled".to_string();
        self.project.saved_fp = self.project_fingerprint();
        self.project.dirty = false;
        self.status_message = "New project. Open files, then File \u{25B8} Save project.".to_string();
    }

    pub(crate) fn project_close(&mut self) {
        self.close_all_tabs();
        self.project.active = false;
        self.project.path = None;
        self.project.name.clear();
        self.project.dirty = false;
        self.status_message = "Project closed.".to_string();
    }

    // ---------------------------------------------------------------------------- saving

    /// File ▸ Save project: to its file, or, when it has none yet, as a new file.
    pub(crate) fn project_save(&mut self, after: Option<AfterPrompt>) {
        if self.shell6.mode.is_read_only() {
            self.status_message = "Viewer mode is read-only. Switch to Author mode to save the project.".to_string();
            return;
        }
        match self.project.path.clone() {
            Some(p) => self.project_write(p, after),
            None => self.project_save_as(after),
        }
    }

    pub(crate) fn project_save_as(&mut self, after: Option<AfterPrompt>) {
        if self.shell6.mode.is_read_only() {
            self.status_message = "Viewer mode is read-only. Switch to Author mode to save the project.".to_string();
            return;
        }
        if self.project.data.is_some() {
            return self.open_data_save();
        }
        let suggested = if self.project.name.is_empty() { "Project".to_string() } else { self.project.name.clone() };
        let Some(path) = self.project_pick_file(Some(&suggested)).map(with_project_ext) else {
            return;
        };
        self.project_write(path, after);
    }

    /// Builds the project from the open tabs. Tabs that cannot be rebuilt are listed first; the file is written
    /// when the list is empty or the owner accepts it.
    fn project_write(&mut self, path: PathBuf, after: Option<AfterPrompt>) {
        // a project that has its data inside keeps it, under the same password
        let data = self.project.data.as_ref().map(|d| DataSave { password: d.password.clone(), copy: false });
        self.project_write_with(path, after, data);
    }

    pub(crate) fn project_write_with(&mut self, path: PathBuf, after: Option<AfterPrompt>, data: Option<DataSave>) {
        self.code_keep();
        self.slides_keep();
        if self.project.saving {
            self.status_message = "The project is being saved. Wait for it to finish.".to_string();
            return;
        }
        let snaps = self.project_snapshots();
        let active = self.tabs.get(self.active_tab).map(|t| t.id);
        let dir = project_dir_of(&path);
        let paths = self.paths.clone();
        let mut cache = self.project.hash_cache.clone();
        self.project.saving = true;
        let with_data = data.is_some();
        self.project.data_save = data;
        self.project.after_save = after;
        self.status_message = "Saving the project\u{2026}".to_string();
        // the recipes are built and the files hashed on the worker (reusing the cache): the window never waits
        self.jobs.submit(JobKey::unique(JobKind::ProjectSave), "Saving the project", false, move |ctx| {
            let last = std::cell::RefCell::new(String::new());
            let progress = |name: &str, read: u64, total: u64| {
                let (text, fraction) = hashing_text(name, read, total);
                // one report per whole percent of a file
                if *last.borrow() != text {
                    ctx.set_progress(text.clone(), Some(fraction));
                    *last.borrow_mut() = text;
                }
                ctx.is_cancelled()
            };
            let saved = build_project_for(&snaps, active, &dir, &paths, &mut cache, &progress, with_data)?;
            Ok(JobOutput::ProjectSave(Box::new(ProjectBuilt { saved, cache, path })))
        });
    }

    /// What a project file holds besides its tabs, as it is now.
    pub(crate) fn project_pages(&self) -> ProjectPages {
        ProjectPages {
            model: self.project.model.clone(),
            dashboard: self.project.dashboard.clone(),
            extended_charts: self.project.extended_charts.clone(),
            report_design: (!self.shell6.report.is_blank()).then(|| self.shell6.report.clone()),
            slides: self.shell6.slides.clone(),
            report_ids: self.project.report_ids.clone(),
            visual_only_ids: self.project.visual_only_ids.clone(),
            step_log: self.project.step_log.clone(),
            saved_code: self.project.saved_code.clone(),
            viewer_only: self.project.viewer_only,
        }
    }

    /// The worker built the project: written at once, or the tabs that were left out are listed first.
    pub(crate) fn apply_project_built(&mut self, b: ProjectBuilt) {
        self.project.saving = false;
        self.project.hash_cache.extend(b.cache);
        let mut project = b.saved.project;
        self.apply_pending_changes();
        self.project_pages().put(&mut project, &b.saved.keys);
        let draft = SaveDraft { project, excluded: b.saved.excluded, keys: b.saved.keys, path: b.path };
        if draft.excluded.is_empty() {
            self.project_commit(draft);
        } else {
            self.project.save = Some(draft);
            self.active_tool = ActiveToolModal::ProjectSave;
        }
    }

    pub(crate) fn project_save_failed(&mut self, msg: &str) {
        self.project.saving = false;
        self.project.data_save = None;
        self.project.data_writing = None;
        self.project.after_save = None;
        self.status_message = format!("The project was not saved: {}", msg);
    }

    fn project_commit(&mut self, draft: SaveDraft) {
        if let Some(how) = self.project.data_save.take() {
            return self.project_data_write(draft, how);
        }
        match write_project(&draft.path, &draft.project) {
            Err(e) => {
                self.project.after_save = None;
                self.status_message = format!("The project was not saved: {:#}", e);
            }
            Ok(()) => {
                for (id, key) in &draft.keys {
                    self.project.keys.insert(*id, key.clone());
                }
                self.project.active = true;
                self.project.name = project_name(&draft.path);
                self.project.path = Some(draft.path.clone());
                self.project.saved_fp = self.project_fingerprint();
                self.project.dirty = false;
                push_recent(&mut self.settings.recent_projects, &draft.path);
                self.save_settings();
                let n = draft.project.tabs.len();
                self.status_message = format!(
                    "Saved the project {} ({} tab{}{}).",
                    draft.path.display(),
                    n,
                    if n == 1 { "" } else { "s" },
                    if draft.excluded.is_empty() { String::new() } else { format!(", {} left out", draft.excluded.len()) }
                );
                if let Some(a) = self.project.after_save.take() {
                    self.project_do(a);
                }
            }
        }
    }

    // ---------------------------------------------------------------------------- opening

    /// Reads the project file and shows the Sources dialog; nothing runs before it is answered.
    pub(crate) fn project_open_path(&mut self, path: PathBuf) {
        if micro_parquet::viewer_file::file::is_viewer_file(&path) || micro_parquet::project_data::is_data_file(&path) {
            return self.ask_viewer_password(path);
        }
        match load_project(&path) {
            Err(e) => self.status_message = format!("{:#}", e),
            Ok(project) => {
                let dir = project_dir_of(&path);
                let relinks = BTreeMap::new();
                let rows = source_rows(&project, &dir, &relinks);
                self.project.sources = Some(SourcesDraft { project, path, relinks, rows, note: String::new(), data: None });
                self.active_tool = ActiveToolModal::ProjectSources;
            }
        }
    }

    /// v6 P5: opens the project, but first asks when it holds Python scripts that were not allowed on this PC before. Nothing
    /// of the current work is closed until the person has answered.
    pub(crate) fn project_open_or_ask(&mut self, draft: SourcesDraft) {
        match serde_json::to_value(&draft.project).ok().and_then(|v| micro_parquet::python::gate::needs_asking(&v)) {
            Some((count, fp)) => self.project.python_ask = Some((draft, count, fp)),
            None => {
                micro_parquet::python::gate::set_off(false);
                self.project_start_opening(draft);
            }
        }
    }

    /// "Open" of the Sources dialog: the current tabs close and the project's tabs are built one by one.
    pub(crate) fn project_start_opening(&mut self, draft: SourcesDraft) {
        self.close_all_tabs();
        self.project.model = draft.project.model.clone();
        self.shell6.reset_measures_ui();
        self.project.dashboard = draft.project.dashboard.clone();
        self.project.extended_charts = draft.project.extended_charts.clone();
        self.shell6.report = draft.project.report_design.clone().unwrap_or_default();
        self.shell6.slides = draft.project.slides.clone();
        self.shell6.report_selected = None;
        self.shell6.visuals_page.design = None;
        if let Some(first) = self.project.extended_charts.iter().find(|c| !micro_parquet::charts::extended::is_design(&c.kind)).cloned() {
            self.shell6.charts_abc.load_saved_chart(&first);
        }
        self.project.report_ids.clear();
        self.project.report_pending = draft.project.report_tabs.clone();
        self.project.visual_only_ids.clear();
        self.project.visual_only_pending = draft.project.visual_only_tabs.clone();
        self.project.step_log = draft.project.step_log.clone();
        self.project.saved_code = draft.project.saved_code.clone();
        self.project.viewer_only = draft.project.viewer_only;
        if draft.project.viewer_only {
            self.set_shell_mode(micro_parquet::shell6::AppMode::Viewer);
        }
        self.project.active = true;
        // work an earlier run did not save opens without a file: Save asks for one
        let recovered = self.recovery_starting(&draft.path);
        self.project.path = recovered.is_none().then(|| draft.path.clone());
        self.project.data = draft.data;
        self.project.name = recovered.clone().unwrap_or_else(|| project_name(&draft.path));
        self.project.dirty = false;
        self.project.last_summary.clear();
        if recovered.is_none() {
            push_recent(&mut self.settings.recent_projects, &draft.path);
        }
        self.save_settings();
        let opener = Opener::new(draft.project, &draft.path, draft.relinks.clone(), self.paths.clone());
        let order = opener.order();
        self.project.opening = Some(Opening { opener, order, pos: 0, in_flight: None, opened: 0, failures: Vec::new(), path: draft.path, relinks: draft.relinks });
        self.status_message = "Opening the project\u{2026}".to_string();
    }

    /// Builds the next tab (or the placeholder of one that cannot be built) until a tab is on the worker or all are done.
    pub(crate) fn project_advance(&mut self) {
        loop {
            let Some(op) = self.project.opening.as_mut() else { return };
            if op.in_flight.is_some() {
                return;
            }
            if op.pos >= op.order.len() {
                self.project_finish_opening();
                return;
            }
            let (n, total) = (op.pos + 1, op.order.len());
            let index = op.order[op.pos];
            op.pos += 1;
            let Some(pt) = op.opener.project.tabs.get(index).cloned() else { continue };
            let prepared = op.opener.prepare(index);
            let id = self.next_tab_id();
            match prepared {
                Err(reason) => self.project_placeholder(id, &pt, &reason),
                Ok(p) => {
                    let col_formats: HashMap<String, ColumnFormatSpec> = pt.col_formats.iter().map(|(k, v)| (k.clone(), *v)).collect();
                    let temp_dir = self.paths.temp_dir.clone();
                    let title = pt.title.clone();
                    let label = format!("Opening {} of {}: {}", n, total, title);
                    self.status_message = label.clone();
                    if let Some(op) = self.project.opening.as_mut() {
                        op.in_flight = Some((id, index));
                    }
                    match p {
                        Prepared::Table { source, mut steps } => {
                            self.relink_plain_pivots(&source, &mut steps);
                            let req = LoadRequest { tab_id: id, title, source, steps, col_formats, temp_dir, reconcile_rate_used: None };
                            self.jobs.submit(JobKey::tab(JobKind::ProjectTab, id), label, true, move |ctx| {
                                load_tab(req, ctx).map(|l| JobOutput::ProjectTab(Box::new(ProjectLoaded { loaded: l, chart: None, index })))
                            });
                        }
                        Prepared::Chart { source, steps, spec, .. } => {
                            self.jobs.submit(JobKey::tab(JobKind::ProjectTab, id), label, true, move |ctx| {
                                ctx.check()?;
                                let (data, src) = micro_parquet::project::chart_tab_source(&source, &steps, &spec, &temp_dir)?;
                                let req = LoadRequest { tab_id: id, title, source: src, steps: Vec::new(), col_formats, temp_dir, reconcile_rate_used: None };
                                load_tab(req, ctx).map(|l| JobOutput::ProjectTab(Box::new(ProjectLoaded { loaded: l, chart: Some(data), index })))
                            });
                        }
                    }
                    return;
                }
            }
        }
    }

    /// A pivot on a file with no model calendar reads its closing balance through its table's own number ("plain:3"), which is new
    /// each time the project opens: the pivot is given its table's number of this time.
    fn relink_plain_pivots(&self, source: &TabSource, steps: &mut [TransformStep]) {
        let plain = crate::ui::visuals_shelf::PLAIN_KEY;
        for at in 0..steps.len() {
            let (before, rest) = steps.split_at_mut(at);
            let Some(mut step) = rest.first_mut() else { continue };
            while let TransformStep::Skipped { step: inner } = step {
                step = &mut **inner;
            }
            let TransformStep::PivotTable { data_tab, .. } = step else { continue };
            if !data_tab.starts_with(plain) {
                continue;
            }
            let same = |t: &&TabState| !self.chart_tabs.contains_key(&t.id) && format!("{:?}", t.source) == format!("{source:?}") && !t.steps.iter().any(|s| s.is_pivot());
            let exact = |t: &&TabState| format!("{:?}", &t.steps[..t.exec_steps.min(t.steps.len())]) == format!("{before:?}");
            if let Some(t) = self.tabs.iter().filter(same).find(exact).or_else(|| self.tabs.iter().find(same)) {
                *data_tab = format!("{plain}{}", t.id);
            }
        }
    }

    /// A tab that cannot be built: a placeholder with the reason, and its recipe kept.
    fn project_placeholder(&mut self, id: u64, pt: &ProjectTab, reason: &str) {
        let tab = TabState::unavailable(id, pt.title.clone(), reason.to_string(), Vec::new());
        self.tabs.push(tab);
        self.project.keys.insert(id, pt.key.clone());
        if let Some(n) = &pt.nickname {
            self.project.nicknames.insert(id, n.clone());
        }
        if self.project.report_pending.contains(&pt.key) {
            self.project.report_ids.insert(id);
        }
        if self.project.visual_only_pending.contains(&pt.key) {
            self.project.visual_only_ids.insert(id);
        }
        self.project.kept.insert(id, pt.clone());
        if let Some(op) = self.project.opening.as_mut() {
            op.opener.failed(&pt.key, reason);
            op.failures.push((pt.title.clone(), reason.to_string()));
            op.in_flight = None;
        }
    }

    /// The worker built a tab of the project.
    pub(crate) fn apply_project_tab(&mut self, l: ProjectLoaded) {
        let ProjectLoaded { loaded, chart, index } = l;
        let LoadedTab { mut tab, .. } = loaded;
        let Some(op) = self.project.opening.as_mut() else { return };
        if op.in_flight.map(|(id, _)| id) != Some(tab.id) {
            return;
        }
        let Some(pt) = op.opener.project.tabs.get(index).cloned() else { return };
        op.in_flight = None;
        op.opened += 1;
        let exec = tab.exec_steps.min(tab.steps.len());
        op.opener.built(&pt.key, tab.source.clone(), tab.steps[..exec].to_vec());
        tab.summary = pt.summary.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        // the control column as it was saved, "none" too (a pivot has none, and the loader picks one by itself)
        let has = |c: &String| tab.cached_slice.get_column_names().iter().any(|n| n.as_str() == c.as_str());
        let control = (pt.control_col != tab.control_col && pt.control_col.as_ref().is_none_or(has)).then(|| pt.control_col.clone());
        let id = tab.id;
        self.project.keys.insert(id, pt.key.clone());
        if let Some(n) = &pt.nickname {
            self.project.nicknames.insert(id, n.clone());
        }
        if self.project.report_pending.contains(&pt.key) {
            self.project.report_ids.insert(id);
        }
        if self.project.visual_only_pending.contains(&pt.key) {
            self.project.visual_only_ids.insert(id);
        }
        if let Some(v) = &pt.chart {
            self.settings.chart.insert(tab_key(&tab), v.clone());
        }
        if let (Some(data), micro_parquet::project::Recipe::Chart(c)) = (chart, &pt.recipe) {
            let src_id = self.project.keys.iter().find(|(_, k)| **k == c.source).map(|(i, _)| *i);
            let src_tab = src_id.and_then(|i| self.tabs.iter().find(|t| t.id == i));
            let scale = self.chart_scale_of(&data.spec, src_tab);
            let sig = src_tab.map(|t| micro_parquet::tab_jobs::source_signature(&t.source, &t.steps[..t.exec_steps.min(t.steps.len())])).unwrap_or_default();
            let info = ChartTabInfo::linked(data, scale.map(|s| s.divisor).unwrap_or(1.0), self.global_decimals, scale.as_ref().map(scale_word).unwrap_or_default(), src_id, sig);
            self.chart_tabs.insert(id, info);
        }
        self.tabs.push(tab);
        let idx = self.tabs.len() - 1;
        if let Some(c) = control {
            self.tabs[idx].control_col = c;
            self.refresh_tab_at(idx, true, None);
        }
        self.submit_summary(idx);
        self.submit_step_counts(idx);
        self.submit_nested(idx);
    }

    /// The worker could not build a tab of the project.
    pub(crate) fn project_tab_failed(&mut self, tab_id: u64, msg: &str) {
        let Some(op) = self.project.opening.as_mut() else { return };
        let Some((id, index)) = op.in_flight else { return };
        if id != tab_id {
            return;
        }
        let Some(pt) = op.opener.project.tabs.get(index).cloned() else { return };
        self.project_placeholder(tab_id, &pt, msg);
    }

    fn project_finish_opening(&mut self) {
        let Some(op) = self.project.opening.take() else { return };
        let mut summary = opened_summary(op.opened, &op.failures);
        if op.opener.project.upgraded_from.is_some() {
            summary = format!("{summary} {}", micro_parquet::project::OLDER_NOTE);
        }
        let active_key = op.opener.project.active_tab.clone();
        if let Some(id) = self.project.keys.iter().find(|(_, k)| **k == active_key && !active_key.is_empty()).map(|(i, _)| *i) {
            if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                self.active_tab = i;
            }
        } else {
            self.active_tab = self.tabs.len().saturating_sub(1);
        }
        if !self.tabs.is_empty() {
            self.init_tool_defaults_from_active_tab();
        }
        self.selected_column = None;
        self.selected_step = None;
        let recovered = self.recovered_name(&op.path).is_some();
        self.project.saved_fp = if recovered { String::new() } else { self.project_fingerprint() };
        self.project.dirty = recovered;
        self.project.last_summary = summary.clone();
        self.status_message = summary.clone();
        // the broken links are added to this line when their key checks are back
        self.project.model_ui.open_base = if self.project.model.links.is_empty() { None } else { Some(summary) };
        // the files are compared with the hashes the project saved, on the worker, once the tabs are open
        let project = op.opener.project.clone();
        let (dir, relinks) = (project_dir_of(&op.path), op.relinks.clone());
        self.next_month_opened(&op.failures);
        self.jobs.submit(JobKey::unique(JobKind::ProjectCheck), "Checking the project's files", false, move |ctx| {
            let (warnings, hashes) = changed_since_saved(&project, &dir, &relinks, &|| ctx.check().is_err());
            Ok(JobOutput::ProjectCheck(Box::new(ProjectChecked { warnings, hashes })))
        });
    }

    pub(crate) fn apply_project_check(&mut self, c: ProjectChecked) {
        for (p, size, modified, h) in c.hashes {
            self.project.hash_cache.insert(p, (size, modified, h));
        }
        if !c.warnings.is_empty() {
            let base = self.project.last_summary.clone();
            self.status_message = if base.is_empty() { c.warnings.join("; ") } else { format!("{} {}", base, c.warnings.join("; ")) };
        }
    }

    // ---------------------------------------------------------------------------- the dialogs

    pub(crate) fn render_project_sources_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let Some(mut draft) = self.project.sources.take() else {
            self.active_tool = ActiveToolModal::None;
            return ModalOutcome { close: false, step: None };
        };
        let mut rects = ProjectRects::default();
        let (mut stay, mut open, mut cancel, mut folder) = (true, false, false, false);
        let mut browse: Option<usize> = None;
        let missing = draft.rows.iter().filter(|r| r.status == SourceStatus::Missing).count();
        let title = format!("{}  {}", theme::ph::FOLDER_OPEN, SOURCES_TITLE);
        theme::modal(&title).large().beside(format!("Project: {}", project_name(&draft.path))).open(&mut stay).show(ctx, |d| {
            d.body_scroll(|ui| {
                kit::note(ui, "The project reads these files. Browse\u{2026} points a file at another one: last month's project on this month's file. The columns the project uses must be in it.");
                kit::gap(ui);
                if missing > 0 {
                    let from = ui.cursor().min;
                    kit::strip(ui, kit::Tone::Look, &format!("{} missing. Their tabs open as placeholders with the reason; the others open as usual.", if missing == 1 { "1 file is".to_string() } else { format!("{missing} files are") }));
                    rects.message = Some(egui::Rect::from_min_max(from, ui.min_rect().max));
                    kit::gap(ui);
                }
                if !draft.note.is_empty() {
                    kit::strip(ui, kit::Tone::Good, &draft.note);
                    kit::gap(ui);
                }
                if draft.rows.is_empty() {
                    kit::empty(ui, "This project reads no data files.");
                }
                for (i, r) in draft.rows.iter().enumerate() {
                    let shown = if r.relinked { format!("{} (relinked from {})", r.path.display(), r.saved_path) } else { r.saved_path.clone() };
                    let mut under = format!("{shown}\nUsed by: {}", r.tabs.join(", "));
                    if let Some(t) = status_detail(r) {
                        under = format!("{under}\n{t}");
                    }
                    let tone = match r.status {
                        SourceStatus::Found => kit::Tone::Good,
                        SourceStatus::Changed { .. } => kit::Tone::Look,
                        SourceStatus::Missing => kit::Tone::Stopped,
                    };
                    let (row, _) = kit::file_row(ui, &r.name, &under, tone, &status_text(r), |ui, status| {
                        rects.statuses.push((r.name.clone(), status));
                        let b = ui.button("Browse\u{2026}");
                        rects.buttons.push((format!("Browse {}", r.name), b.rect));
                        if b.clicked() {
                            browse = Some(i);
                        }
                    });
                    rects.rows.push((r.name.clone(), row));
                }
            });
            d.footer_note("Checked before the project's tabs open.", |ui| {
                let b = theme::primary_button(ui, "Open");
                rects.buttons.push(("Open".to_string(), b.rect));
                open = b.clicked();
                let f = ui.button("Look in folder\u{2026}");
                rects.buttons.push(("Look in folder\u{2026}".to_string(), f.rect));
                folder = f.clicked();
                let c = ui.button(kit::words::CANCEL);
                rects.buttons.push(("Cancel".to_string(), c.rect));
                cancel = c.clicked();
            });
        });
        cancel |= !stay;
        self.project.rects = rects;
        let dir = project_dir_of(&draft.path);
        if let Some(i) = browse {
            if let Some(p) = self.project_pick_file_any() {
                let saved = draft.rows[i].saved_path.clone();
                draft.relinks.insert(saved, p);
                draft.rows = source_rows(&draft.project, &dir, &draft.relinks);
                draft.note.clear();
            }
        }
        if folder {
            if let Some(f) = self.project_pick_folder() {
                let found = look_in_folder(&draft.rows, &f, &mut draft.relinks);
                draft.rows = source_rows(&draft.project, &dir, &draft.relinks);
                draft.note = format!("Looked in {}: {} file{} found.", f.display(), found, if found == 1 { "" } else { "s" });
            }
        }
        if open {
            self.active_tool = ActiveToolModal::None;
            self.project_open_or_ask(draft);
        } else if cancel {
            self.active_tool = ActiveToolModal::None;
        } else {
            self.project.sources = Some(draft);
        }
        ModalOutcome { close: false, step: None }
    }

    /// A data file to relink to.
    pub(crate) fn project_pick_file_any(&mut self) -> Option<PathBuf> {
        #[cfg(test)]
        {
            self.project.dialog_requests += 1;
            self.project.test_pick.take()
        }
        #[cfg(not(test))]
        {
            rfd::FileDialog::new().add_filter("Data Files (CSV, Parquet)", &["csv", "parquet"]).pick_file()
        }
    }

    pub(crate) fn render_project_save_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let Some(draft) = self.project.save.take() else {
            self.active_tool = ActiveToolModal::None;
            return ModalOutcome { close: false, step: None };
        };
        let mut rects = ProjectRects::default();
        let (mut open, mut save, mut cancel) = (true, false, false);
        let title = format!("{}  {}", theme::ph::FLOPPY_DISK, SAVE_TITLE);
        theme::modal(&title).small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                let n = draft.excluded.len();
                kit::strip(ui, kit::Tone::Look, &format!("{} tab{} cannot be built again from a project, so {} left out of it.", n, if n == 1 { "" } else { "s" }, if n == 1 { "it is" } else { "they are" }));
                kit::gap(ui);
                let rows: Vec<Vec<kit::Cell>> = draft.excluded.iter().map(|e| vec![kit::Cell::mono(&e.title), kit::Cell::text(&e.reason)]).collect();
                let out = kit::grid(ui, &["Tab", "Why"], &rows, None);
                for (e, cells) in draft.excluded.iter().zip(out.cells) {
                    rects.rows.push((e.title.clone(), cells.into_iter().fold(egui::Rect::NOTHING, |a, c| a.union(c))));
                }
                kit::gap(ui);
                kit::note(ui, format!("Saved as {}", draft.path.display()));
            });
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    let b = theme::primary_button(ui, "Save the others");
                    rects.buttons.push(("Save the others".to_string(), b.rect));
                    save = b.clicked();
                    let c = ui.button(kit::words::CANCEL);
                    rects.buttons.push(("Cancel".to_string(), c.rect));
                    cancel = c.clicked();
                });
            });
        });
        cancel |= !open;
        self.project.rects = rects;
        if save {
            self.active_tool = ActiveToolModal::None;
            self.project_commit(draft);
        } else if cancel {
            self.active_tool = ActiveToolModal::None;
            self.project.after_save = None;
            self.project.data_save = None;
        } else {
            self.project.save = Some(draft);
        }
        ModalOutcome { close: false, step: None }
    }

    /// "Save / Don't save / Cancel".
    pub(crate) fn render_project_prompt_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let Some(action) = self.project.prompt.clone() else {
            self.active_tool = ActiveToolModal::None;
            return ModalOutcome { close: false, step: None };
        };
        let mut rects = ProjectRects::default();
        let (mut open, mut save, mut dont, mut cancel) = (true, false, false, false);
        let line = if self.project.active {
            format!("The project '{}' has changes that are not saved.", self.project.name)
        } else {
            "The tabs you have open are not saved in a project.".to_string()
        };
        let then = match &action {
            AfterPrompt::Quit => "before the program closes",
            AfterPrompt::NewProject => "before a new project starts",
            AfterPrompt::OpenProject | AfterPrompt::OpenPath(_) => "before another project opens",
            AfterPrompt::CloseProject => "before the project closes",
            AfterPrompt::ViewerCopy => "before the viewer copy is made",
        };
        theme::modal(PROMPT_TITLE).small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                ui.add(egui::Label::new(format!("{} Save them {}?", line, then)).wrap());
            });
            let mut left = egui::Rect::NOTHING;
            d.footer_left(
                |ui| {
                    let n = theme::danger_button(ui, "Don't save");
                    left = n.rect;
                    dont = n.clicked();
                },
                |ui| {
                    let s = theme::primary_button(ui, "Save");
                    rects.buttons.push(("Save".to_string(), s.rect));
                    save = s.clicked();
                    let c = ui.button(kit::words::CANCEL);
                    rects.buttons.push(("Cancel".to_string(), c.rect));
                    cancel = c.clicked();
                },
            );
            rects.buttons.push(("Don't save".to_string(), left));
        });
        cancel |= !open;
        self.project.rects = rects;
        if save {
            self.project.prompt = None;
            self.active_tool = ActiveToolModal::None;
            // the action follows the save (a file chosen, a list of left-out tabs answered)
            self.project_save(Some(action));
        } else if dont {
            self.project.prompt = None;
            self.active_tool = ActiveToolModal::None;
            if action == AfterPrompt::Quit {
                self.project.quit_now = true;
            } else {
                self.project_do(action);
            }
        } else if cancel {
            self.project.prompt = None;
            self.active_tool = ActiveToolModal::None;
        }
        ModalOutcome { close: false, step: None }
    }

    /// The recent projects, as a list.
    pub(crate) fn render_project_recent_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let mut rects = ProjectRects::default();
        let mut chosen: Option<PathBuf> = None;
        let (mut open, mut close) = (true, false);
        let recent = self.settings.recent_projects.clone();
        let title = format!("{}  {}", theme::ph::CLOCK_COUNTER_CLOCKWISE, RECENT_TITLE);
        theme::modal(&title).medium().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                if recent.is_empty() {
                    kit::empty(ui, "No recent projects yet. Save a project and it is listed here.");
                }
                for p in &recent {
                    let path = PathBuf::from(p);
                    let name = project_name(&path);
                    kit::list_row(ui, &name, p, None, |ui| {
                        let b = ui.button("Open");
                        rects.buttons.push((name.clone(), b.rect));
                        if b.clicked() {
                            chosen = Some(path.clone());
                        }
                    });
                }
            });
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    let c = ui.button("Close");
                    rects.buttons.push(("Close".to_string(), c.rect));
                    close = c.clicked();
                });
            });
        });
        close |= !open;
        self.project.rects = rects;
        if let Some(p) = chosen {
            self.active_tool = ActiveToolModal::None;
            self.project_request(AfterPrompt::OpenPath(p));
        } else if close {
            self.active_tool = ActiveToolModal::None;
        }
        ModalOutcome { close: false, step: None }
    }

    /// The main area of a tab that did not open: the reason, and what to do about it.
    pub(crate) fn render_unavailable_main(&mut self, ui: &mut egui::Ui) {
        let tk = *theme::tokens(self.dark_mode);
        let Some(tab) = self.tabs.get(self.active_tab) else { return };
        let TabSource::Unavailable { reason } = &tab.source else { return };
        ui.add_space(theme::SPACE_L);
        ui.add(egui::Label::new(egui::RichText::new(format!("'{}' could not be opened", tab.title)).heading().color(tk.ink)).wrap());
        ui.add_space(theme::SPACE_S);
        ui.add(egui::Label::new(egui::RichText::new(format!("Because {}.", reason.trim_end_matches('.'))).color(tk.ink)).wrap());
        ui.add_space(theme::SPACE_S);
        ui.add(egui::Label::new(egui::RichText::new("The project keeps how this tab is built. Fix the cause (relink the file in File \u{25B8} Open project\u{2026}, or open the project again) and it opens. Saving the project keeps it as it is.").color(tk.muted)).wrap());
    }

    pub(crate) fn active_is_unavailable(&self) -> bool {
        self.tabs.get(self.active_tab).is_some_and(|t| matches!(t.source, TabSource::Unavailable { .. }))
    }

    /// The window title for the active tab and the project.
    pub(crate) fn current_window_title(&self) -> String {
        if let Some(f) = &self.shell6.viewer_file {
            return project_window_title(Some((f.title.as_str(), false)), None);
        }
        let proj = self.project.active.then(|| (self.project.name.as_str(), self.project.dirty));
        project_window_title(proj, self.active_file_name().as_deref())
    }
}
