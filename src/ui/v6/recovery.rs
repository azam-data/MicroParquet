//! Unsaved work after a crash (the owner's ask, 2 Jan 2027): while there is any, a copy is written about once a minute on a thread of
//! its own (`micro_parquet::recovery`), and the next start offers it in a window.

use crate::ui::prelude::*;
use crate::ui::project::SourcesDraft;
use crate::ui::window_kit as kit;
use micro_parquet::project::{build_project_for, project_dir_of, source_rows, SourceStatus};
use micro_parquet::recovery::{self, About, Left, Place};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

/// How long work is unsaved before it is copied, and between two copies.
pub(crate) const EVERY: Duration = Duration::from_secs(60);
/// How long closing the app waits for a copy that is being written.
const CLOSE_WAIT: Duration = Duration::from_secs(2);

pub mod words {
    pub const TITLE: &str = "Work that was not saved";
    pub const LEAD: &str = "The app stopped before this was saved:";
    pub const NO_NAME: &str = "Work without a project";
    pub const NOTE: &str = "It opens as a new project, not saved yet. Your own project file is as you last saved it.";
    pub const LEFT_OUT: &str = "Not in it, because these tables are in no file of yours (open or make them again):";
    pub const OPEN: &str = "Open it";
    pub const DELETE: &str = "Delete it";
    pub const LATER: &str = "Ask me next time";
    pub const DELETED: &str = "The recovery copy was deleted.";
    pub const NAME: &str = "Recovered work";
    pub const FAILED: &str = "No recovery copy of your unsaved work could be written, so save it yourself now and then.";
}

#[derive(Debug, Default)]
pub struct RecoveryUi {
    looked: bool,
    /// What earlier runs left, the newest first.
    pub left: Vec<Left>,
    /// The copy that is being opened; it is deleted when the work in it is saved, closed or copied again.
    taken: Option<Left>,
    /// Its tabs are open, or being opened (before that the person can still say no to the Sources window).
    taken_open: bool,
    place: Option<Place>,
    /// Since when there is unsaved work that is not in a copy.
    since: Option<Instant>,
    /// The person did something since the last copy was looked at.
    stirred: bool,
    /// The work that the last copy holds.
    pub copied: Option<String>,
    writing: Option<Receiver<Result<String, String>>>,
    told: bool,
    pub rects: Vec<(String, egui::Rect)>,
}

impl MicroParquetApp {
    /// Work that closing the app now would lose. A project with its data inside is left out: a copy of it would be without its lock.
    fn recovery_wanted(&self) -> bool {
        if self.project.data.is_some() {
            return false;
        }
        let made = || !self.chart_tabs.is_empty() || self.tabs.iter().any(|t| !t.steps.is_empty() || !matches!(t.source, TabSource::SingleFile { .. }));
        let changed = if self.project.active { self.project.dirty } else { made() };
        changed || self.code_as_typed() != self.project.saved_code
    }

    /// Called every frame.
    pub(crate) fn recovery_tick(&mut self, ctx: &egui::Context) {
        if !self.shell6.recovery.looked {
            self.shell6.recovery.looked = true;
            self.shell6.recovery.left = recovery::left(&self.paths.root_dir);
        }
        if let Some(went) = self.shell6.recovery.writing.as_ref().and_then(|w| w.try_recv().ok()) {
            self.shell6.recovery.writing = None;
            match went {
                Ok(work) => {
                    self.shell6.recovery.copied = Some(work);
                    // the work is in this run's own copy now
                    if let Some(l) = self.shell6.recovery.taken.take() {
                        l.delete();
                    }
                }
                Err(why) => self.recovery_failed(&why),
            }
        }
        // (while only looking, the copy stays as it is)
        let looking = self.shell6.mode.is_read_only() || self.shell6.viewer_file.is_some();
        // (a copy that is being opened is still to come)
        let asking = self.project.sources.is_some() || self.project.python_ask.is_some();
        if looking || asking || self.project.opening.is_some() || self.project.saving || self.shell6.recovery.writing.is_some() {
            return;
        }
        // the person said no to the Sources window: the copy is offered again
        let r = &mut self.shell6.recovery;
        if !r.taken_open {
            r.left.splice(0..0, r.taken.take());
        }
        if !self.recovery_wanted() {
            let r = &mut self.shell6.recovery;
            r.since = None;
            // saved, or closed: what is in the copy is not needed
            r.copied = None;
            r.place.take().into_iter().for_each(Place::delete);
            r.taken.take().into_iter().for_each(Left::delete);
            return;
        }
        self.shell6.recovery.stirred |= ctx.input(|i| !i.events.is_empty());
        let since = *self.shell6.recovery.since.get_or_insert_with(Instant::now);
        match EVERY.checked_sub(since.elapsed()) {
            // (one frame to write it if the person goes away now; an idle window with its copy made draws nothing)
            Some(rest) if !rest.is_zero() => {
                if self.shell6.recovery.stirred {
                    ctx.request_repaint_after(rest);
                }
            }
            _ => self.recovery_write(ctx),
        }
    }

    /// Starts a copy of the work as it is now, unless the last one holds it already.
    pub(crate) fn recovery_write(&mut self, ctx: &egui::Context) {
        (self.shell6.recovery.since, self.shell6.recovery.stirred) = (Some(Instant::now()), false);
        let code = self.code_as_typed();
        let work = format!("{} {code:?}", self.project_fingerprint());
        if self.shell6.recovery.copied.as_ref() == Some(&work) {
            return;
        }
        if self.shell6.recovery.place.is_none() {
            match Place::new(&self.paths.root_dir) {
                Ok(p) => self.shell6.recovery.place = Some(p),
                Err(e) => return self.recovery_failed(&format!("{e:#}")),
            }
        }
        let Some(folder) = self.shell6.recovery.place.as_ref().map(|p| p.folder().to_path_buf()) else { return };
        let snaps = self.project_snapshots();
        let active = self.tabs.get(self.active_tab).map(|t| t.id);
        let (paths, known) = (self.paths.clone(), self.project.hash_cache.clone());
        let mut pages = self.project_pages();
        pages.saved_code = code;
        let name = self.project.name.clone();
        let (tell, told) = channel();
        self.shell6.recovery.writing = Some(told);
        let ctx = ctx.clone();
        let started = std::thread::Builder::new().name("recovery".into()).spawn(move || {
            let went = (|| {
                let mut cache = recovery::no_hashing(&snaps, &known);
                let mut saved = build_project_for(&snaps, active, &folder, &paths, &mut cache, &|_, _, _| false, false)?;
                pages.put(&mut saved.project, &saved.keys);
                let about = About::new(name, chrono::Local::now(), saved.excluded.into_iter().map(|x| x.title).collect());
                recovery::write(&folder, &saved.project, &about)
            })();
            let _ = tell.send(went.map(|_| work).map_err(|e: anyhow::Error| format!("{e:#}")));
            ctx.request_repaint();
        });
        if let Err(e) = started {
            self.shell6.recovery.writing = None;
            self.recovery_failed(&e.to_string());
        }
    }

    /// Said once: the work itself goes on.
    fn recovery_failed(&mut self, why: &str) {
        if !std::mem::replace(&mut self.shell6.recovery.told, true) {
            self.status_message = format!("{} {why}", words::FAILED);
        }
    }

    /// The app closes. Work the person chose not to save goes; after any other end the copy stays for the next start.
    pub(crate) fn recovery_close(&mut self) {
        let keep = self.project_unsaved() && !self.project.close_confirmed;
        if let Some(w) = self.shell6.recovery.writing.take() {
            let _ = w.recv_timeout(CLOSE_WAIT);
        }
        let r = &mut self.shell6.recovery;
        if let (Some(p), false) = (r.place.take(), keep) {
            p.delete();
        }
        // one that was opened and not copied again yet
        if let (Some(l), false, true) = (r.taken.take(), keep, r.taken_open) {
            l.delete();
        }
    }

    /// Opens the newest copy: the files it reads are where they were, or the Sources window asks for them.
    pub(crate) fn recovery_open(&mut self) {
        let Some(left) = self.shell6.recovery.left.first() else { return };
        let (path, project) = match left.project() {
            Ok(p) => (left.file(), p),
            Err(e) => {
                self.shell6.recovery.left.remove(0);
                self.status_message = format!("{e:#}");
                return;
            }
        };
        let r = &mut self.shell6.recovery;
        (r.taken, r.taken_open) = (Some(r.left.remove(0)), false);
        let relinks = Default::default();
        let rows = source_rows(&project, &project_dir_of(&path), &relinks);
        let all_there = rows.iter().all(|r| r.status == SourceStatus::Found);
        let draft = SourcesDraft { project, path, relinks, rows, note: String::new(), data: None };
        if all_there {
            self.project_open_or_ask(draft);
        } else {
            self.project.sources = Some(draft);
            self.active_tool = ActiveToolModal::ProjectSources;
        }
    }

    /// The name of the recovered work, when `path` is the copy that is being opened.
    pub(crate) fn recovered_name(&self, path: &std::path::Path) -> Option<String> {
        let left = self.shell6.recovery.taken.as_ref().filter(|l| l.file() == path)?;
        Some(if left.about.name.is_empty() { words::NAME.to_string() } else { left.about.name.clone() })
    }

    /// A project starts to open: its name when it is recovered work.
    pub(crate) fn recovery_starting(&mut self, path: &std::path::Path) -> Option<String> {
        let name = self.recovered_name(path);
        let r = &mut self.shell6.recovery;
        // recovered work that was open until now was saved or let go
        if name.is_none() && r.taken_open {
            r.taken.take().into_iter().for_each(Left::delete);
        }
        r.taken_open = name.is_some();
        name
    }

    /// The window that offers what an earlier run left.
    pub(crate) fn render_recovery(&mut self, ctx: &egui::Context) {
        if self.active_tool != ActiveToolModal::None || self.project.opening.is_some() || self.project.python_ask.is_some() {
            return;
        }
        let Some(about) = self.shell6.recovery.left.first().map(|l| l.about.clone()) else { return };
        let (mut open, mut go, mut delete, mut later) = (true, false, false, false);
        let mut rects = Vec::new();
        theme::modal(words::TITLE).small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                ui.label(words::LEAD);
                kit::gap(ui);
                let name = if about.name.is_empty() { words::NO_NAME } else { &about.name };
                ui.label(theme::bold(format!("{name}, {}", about.when())));
                kit::gap(ui);
                if !about.left_out.is_empty() {
                    kit::strip(ui, kit::Tone::Look, &format!("{} {}.", words::LEFT_OUT, about.left_out.iter().map(|t| format!("'{t}'")).collect::<Vec<_>>().join(", ")));
                    kit::gap(ui);
                }
                kit::note(ui, words::NOTE);
            });
            d.footer(|ui| {
                ui.horizontal(|ui| {
                    let r = theme::primary_button(ui, words::OPEN);
                    let (x, l) = (ui.button(words::DELETE), ui.button(words::LATER));
                    (go, delete, later) = (r.clicked(), x.clicked(), l.clicked());
                    rects = vec![("Open".to_string(), r.rect), ("Delete".to_string(), x.rect), ("Later".to_string(), l.rect)];
                });
            });
        });
        self.shell6.recovery.rects = rects;
        if go {
            self.recovery_open();
        } else if delete {
            self.shell6.recovery.left.remove(0).delete();
            self.status_message = words::DELETED.to_string();
        } else if later || !open {
            // the locks go, and the next start finds them again
            self.shell6.recovery.left.clear();
        }
    }
}
