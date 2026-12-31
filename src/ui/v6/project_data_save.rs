//! A project with its data in one locked file: the window that saves one, its writing, and what happens when one is unlocked (the
//! password window is `viewer_file_page`'s). The file itself is `micro_parquet::project_data`.

use super::viewer_file_page::PasswordBox;
use super::viewer_file_save::password_problem;
use super::words::{project_data as w, viewer_file as lock_words};
use crate::ui::prelude::*;
use crate::ui::project::{DataSave, DataWriting, OpenData, SaveDraft, SourcesDraft};
use crate::ui::window_kit as kit;
use micro_parquet::jobs::JobKey;
use micro_parquet::project::{project_name, push_recent};
use micro_parquet::project_data::{self, ending, Opened, Saved};

#[derive(Debug, Default)]
pub struct DataSaveDlg {
    /// The files that go in, by name, with their size (`None`: not there now), and the tables with masked columns.
    pub files: Vec<(String, Option<u64>)>,
    pub masked: Vec<String>,
    pub password: PasswordBox,
    pub again: PasswordBox,
    /// The controls drawn in the last frame, and the file a test picks in place of the file dialog.
    pub rects: Vec<(String, egui::Rect)>,
    pub test_path: Option<PathBuf>,
}

impl MicroParquetApp {
    /// A file with the data is being made or written.
    pub(crate) fn project_data_writing(&self) -> bool {
        self.project.saving && (self.project.data_save.is_some() || self.project.data_writing.is_some())
    }

    pub(crate) fn open_data_save(&mut self) {
        if self.shell6.mode.is_read_only() {
            self.status_message = w::AUTHOR_ONLY.to_string();
            return;
        }
        if self.project.saving || self.project.opening.is_some() {
            self.status_message = w::BUSY.to_string();
            return;
        }
        let mut seen = std::collections::HashSet::new();
        let mut d = DataSaveDlg::default();
        for t in self.tabs.iter().filter(|t| !self.chart_tabs.contains_key(&t.id)) {
            for f in t.source.files() {
                if !seen.insert(f.clone()) {
                    continue;
                }
                let own = self.project.data.as_ref().is_some_and(|o| f.starts_with(o.folder.path()));
                // a table the app keeps itself (a query's result) goes by the name of its tab
                let name = if f.starts_with(&self.paths.temp_dir) && !own { t.title.clone() } else { f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() };
                d.files.push((name, std::fs::metadata(&f).ok().map(|m| m.len())));
            }
            if micro_parquet::engine::source_masks_pii(&t.source) {
                d.masked.push(t.title.clone());
            }
        }
        if self.tabs.is_empty() {
            self.status_message = w::NOTHING.to_string();
            return;
        }
        self.shell6.data_save = Some(d);
    }

    pub(crate) fn render_data_save(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.shell6.data_save.take() else { return };
        let (mut open, mut save, mut cancel) = (true, false, super::small_window::esc_closes(ctx));
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let size = crate::ui::status::format_bytes;
        let copy = if self.project.data.is_some() { w::AGAIN_NOTE } else { w::COPY_NOTE };
        theme::modal(w::SAVE_WINDOW).medium().open(&mut open).show(ctx, |m| {
            // the explanations wait behind a "?" (owner, 31 Dec 2026): on hover, and on a click for as long as it is wanted
            let help = m.header_buttons(|ui| {
                let about = |ui: &mut egui::Ui| {
                    ui.set_max_width(theme::SMALL_DIALOG_W);
                    for (i, t) in [w::LEAD, copy, w::ALL_ROWS, w::WHILE_OPEN].into_iter().enumerate() {
                        if i > 0 {
                            kit::gap(ui);
                        }
                        ui.add(egui::Label::new(t).wrap());
                    }
                };
                let r = ui.add(egui::Button::new(theme::ph::QUESTION).frame(false));
                egui::Popup::from_toggle_button_response(&r).show(about);
                r.on_hover_ui(about).rect
            });
            rects.push(("Help".into(), help));
            m.body(|ui| {
                kit::side_by_side(ui, 2, |cols| {
                    if let [a, b] = cols {
                        rects.push(("Password".into(), d.password.show(a, lock_words::PASSWORD).rect));
                        rects.push(("Password again".into(), d.again.show(b, lock_words::PASSWORD_AGAIN).rect));
                    }
                });
                kit::gap(ui);
                kit::strip(ui, kit::Tone::Look, lock_words::NO_RECOVERY);
                kit::gap(ui);
                kit::label(ui, &format!("{} ({})", w::FILES, size(d.files.iter().filter_map(|f| f.1).sum())));
                let rows: Vec<Vec<kit::Cell>> = d.files.iter().map(|(name, n)| vec![kit::Cell::text(name), kit::Cell::text(n.map_or_else(|| w::GONE.to_string(), size))]).collect();
                kit::grid(ui, &["File", "Size"], &rows, None);
                if !d.masked.is_empty() {
                    kit::gap(ui);
                    kit::strip(ui, kit::Tone::Look, &format!("{} {}.", w::MASKED, d.masked.join(", ")));
                }
            });
            m.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    save = kit::main_button(ui, w::SAVE, password_problem(&d.password, &d.again));
                    rects.push(("Main".into(), ui.min_rect()));
                    let b = ui.button(kit::words::CANCEL);
                    cancel |= b.clicked();
                    rects.push(("Cancel".into(), b.rect));
                });
            });
        });
        d.rects = rects;
        if cancel || !open {
            return;
        }
        if save && self.data_save_confirmed(&mut d) {
            return;
        }
        self.shell6.data_save = Some(d);
    }

    /// The window's button: asks where, and starts the save. `false` when no file was picked.
    fn data_save_confirmed(&mut self, d: &mut DataSaveDlg) -> bool {
        let name = if self.project.name.trim().is_empty() { "Project".to_string() } else { self.project.name.clone() };
        let picked = d.test_path.take().or_else(|| {
            let ask = rfd::FileDialog::new().add_filter(w::FILE_TYPE, &[ending()]).set_title(w::SAVE_WINDOW);
            ask.set_file_name(format!("{}.{}", micro_parquet::paths::sanitize_file_name(&name), ending())).save_file()
        });
        let Some(mut path) = picked else { return false };
        if !project_data::is_data_file(&path) {
            path = PathBuf::from(format!("{}.{}", path.display(), ending()));
        }
        let copy = self.project.data.is_none();
        self.project_write_with(path, None, Some(DataSave { password: d.password.clone(), copy }));
        true
    }

    /// The project is ready: it and its files are written on the worker.
    pub(crate) fn project_data_write(&mut self, draft: SaveDraft, how: DataSave) {
        for (id, key) in &draft.keys {
            self.project.keys.insert(*id, key.clone());
        }
        self.project.saving = true;
        self.project.data_writing = Some(DataWriting { how: how.clone(), project: draft.project.clone(), fp: self.project_fingerprint(), left_out: draft.excluded.len() });
        self.status_message = "Saving the project\u{2026}".to_string();
        let (path, project) = (draft.path, draft.project);
        self.jobs.submit(JobKey::unique(JobKind::ProjectSave), "Saving the project with its data", true, move |ctx| {
            let saved = project_data::save(&path, &project, &how.password.0, ctx)?;
            Ok(JobOutput::ProjectDataSaved(path, saved))
        });
    }

    pub(crate) fn apply_project_data_saved(&mut self, path: PathBuf, saved: Saved) {
        self.project.saving = false;
        let Some(done) = self.project.data_writing.take() else { return };
        push_recent(&mut self.settings.recent_projects, &path);
        self.save_settings();
        let mut line = format!("{} {} ({}).", w::SAVED, path.display(), crate::ui::status::format_bytes(saved.bytes));
        if done.left_out > 0 {
            line.push_str(&format!(" {} left out.", if done.left_out == 1 { "1 tab".to_string() } else { format!("{} tabs", done.left_out) }));
        }
        if !saved.missing.is_empty() {
            line.push_str(&format!(" {} {}.", w::NOT_THERE, saved.missing.join(", ")));
        }
        self.status_message = line;
        if !done.how.copy {
            self.project.name = project_name(&path);
            self.project.path = Some(path);
            self.project.saved_fp = done.fp;
            self.project.dirty = self.project_unsaved();
            if let Some(o) = self.project.data.as_mut() {
                (o.password, o.project) = (done.how.password, done.project);
            }
        }
        if let Some(a) = self.project.after_save.take() {
            // (more was changed while the file was written: that is asked about, not dropped)
            self.project_request(a);
        }
    }

    /// The file is unlocked and its data unpacked: the project opens on it, with no files to look for.
    pub(crate) fn apply_project_data_opened(&mut self, o: Opened) {
        // (cancelled while it was being unlocked)
        let Some(ask) = self.shell6.viewer_ask.take() else { return };
        let data = OpenData { folder: o.folder, password: ask.password, project: o.project.clone() };
        self.active_tool = ActiveToolModal::None;
        self.project_open_or_ask(SourcesDraft { project: o.project, path: ask.path, relinks: Default::default(), rows: Vec::new(), note: String::new(), data: Some(data) });
    }
}
