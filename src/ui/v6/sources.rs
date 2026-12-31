//! The Sources and next month page (Projects ▸ Sources and next month…): every outside file the saved project reads, where it
//! is now, and a box for next month's file. "Change in every path" swaps words in all of them at once (Nov-2026 to Dec-2026),
//! "Change folder…" points all of them at one folder, Browse… picks one. "Update all" checks every file first, then opens the
//! project on next month's files through the one way a project opens, so every table, pivot, measure, KPI card, visual,
//! dashboard and report is worked out again; a confirmation lists what changed, with each table's rows and total before and
//! now. Nothing is saved until the person saves (Save as… keeps last month's project file as it was).
//!
//! The v6 prototype has no such page: it is built as a dialog from the app's other dialogs (docs/v6-sources-decisions.md).

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::next_month::{self as nm, Check, Count, Kind};
use std::path::PathBuf;

pub mod words {
    pub const TITLE: &str = "Sources and next month";
    pub const LEAD: &str = "Every outside file this project reads. Type or browse to next month's file, then Update all: every table, pivot, measure, KPI card, visual, dashboard and report is worked out again from the new files. Last month's project file is not changed until you save.";
    pub const NEED_FILE: &str = "Save the project first: this page reads the saved project file.";
    pub const NEED_SAVE: &str = "Save the project first, so this month's work is kept as it was. Then the page opens.";
    pub const NO_FILES: &str = "This project reads no outside files.";
    pub const CHANGE_IN_ALL: &str = "Change in every path";
    pub const TO: &str = "to";
    pub const CHANGE: &str = "Change";
    pub const FOLDER: &str = "Change folder\u{2026}";
    pub const NOW: &str = "Now";
    pub const NOTHING_SAVED: &str = "Nothing is saved until you save the project.";
    pub const NEXT: &str = "Next month";
    pub const BROWSE: &str = "Browse\u{2026}";
    pub const USED_BY: &str = "Used by";
    pub const UPDATE: &str = "Update all";
    pub const CHECK: &str = "Check files";
    pub const CANCEL: &str = "Cancel";
    pub const SAVE: &str = "Save project";
    pub const SAME: &str = "Same file as this month";
    pub const NOT_CHECKED: &str = "Not checked yet";
    pub const DONE_TITLE: &str = "Updated for next month";
    pub const WORKING: &str = "Working out every table again\u{2026}";
    pub const NOT_SAVED: &str = "Not saved yet. Save as\u{2026} keeps last month's project file as it was; Save writes next month's places into it.";
    pub const SAVE_AS: &str = "Save as\u{2026}";
    pub const CLOSE: &str = "Close";
    pub const TABLE: &str = "Table";
    pub const ROWS_BEFORE: &str = "Rows before";
    pub const ROWS_NOW: &str = "Rows now";
    pub const TOTAL_BEFORE: &str = "Total before";
    pub const TOTAL_NOW: &str = "Total now";
    pub const PICTURE: &str = "Picture";
    pub const DATA: &str = "Data file";
}

/// The open page.
#[derive(Debug, Default)]
pub struct NextMonth {
    /// The saved project the rows come from (`None` while the page asks for a save first).
    pub project: Option<micro_parquet::project::Project>,
    pub dir: PathBuf,
    pub rows: Vec<nm::Row>,
    pub checks: Vec<Option<Check>>,
    pub find: String,
    pub with: String,
    /// `(is_error, text)` of the last change, check or update.
    pub note: Option<(bool, String)>,
    /// Why the page cannot list the files yet.
    pub blocked: Option<String>,
}

/// The confirmation after "Update all".
#[derive(Debug, Default)]
pub struct NextMonthDone {
    pub changes: Vec<nm::Change>,
    /// Each table as it was, by its key in the project.
    pub before: Vec<(String, Count)>,
    pub worked: Vec<(&'static str, usize)>,
    pub failures: Vec<(String, String)>,
    /// The project is still opening.
    pub opening: bool,
}

impl MicroParquetApp {
    /// Projects ▸ Sources and next month…: lists the saved project's files, or says why it cannot yet.
    pub(crate) fn open_next_month(&mut self) {
        let mut page = NextMonth::default();
        self.next_month_load(&mut page);
        self.shell6.next_month = Some(page);
    }

    fn next_month_load(&mut self, page: &mut NextMonth) {
        let Some(path) = self.project.path.clone() else {
            page.blocked = Some(words::NEED_FILE.to_string());
            return;
        };
        if self.project_unsaved() || self.project.saving {
            page.blocked = Some(words::NEED_SAVE.to_string());
            return;
        }
        // (a project with its data was unlocked when it was opened)
        let saved = self.project.data.as_ref().map_or_else(|| micro_parquet::project::load_project(&path), |d| Ok(d.project.clone()));
        match saved {
            Err(e) => page.blocked = Some(format!("{:#}", e)),
            Ok(project) => {
                page.dir = micro_parquet::project::project_dir_of(&path);
                page.rows = nm::rows(&project, &page.dir);
                page.checks = vec![None; page.rows.len()];
                page.project = Some(project);
                page.blocked = None;
            }
        }
    }

    /// Each table of the open project now: its key, title, rows and control total (from the engine's totals of the tab).
    pub(crate) fn next_month_counts(&self) -> Vec<(String, Count)> {
        self.tabs
            .iter()
            .filter(|t| !self.chart_tabs.contains_key(&t.id))
            .filter_map(|t| self.project.keys.get(&t.id).map(|k| (k.clone(), Count { title: t.title.clone(), rows: t.totals.rows, total: t.control_col.as_ref().and(t.totals.sum) })))
            .collect()
    }

    /// Checks every row (the files' column names are read, nothing else).
    pub(crate) fn next_month_check(page: &mut NextMonth) {
        page.checks = page.rows.iter().map(|r| Some(nm::check(r, &page.dir))).collect();
        let bad = page.checks.iter().filter(|c| matches!(c, Some(Check::Problem(_)))).count();
        page.note = Some(if bad == 0 { (false, "Every file is there and has the columns the project uses.".to_string()) } else { (true, format!("{} {} cannot be used yet.", bad, if bad == 1 { "file" } else { "files" })) });
    }

    /// "Update all": every file is checked; when all fit, the project opens on next month's files and the confirmation waits for it.
    pub(crate) fn next_month_update(&mut self, mut page: NextMonth) {
        let (Some(project), Some(path)) = (page.project.clone(), self.project.path.clone()) else {
            self.shell6.next_month = Some(page);
            return;
        };
        match nm::plan(&project, &page.dir, &page.rows) {
            Err(problems) => {
                Self::next_month_check(&mut page);
                page.note = Some((true, problems.join("\n")));
                self.shell6.next_month = Some(page);
            }
            Ok(plan) => {
                let before = self.next_month_counts();
                let worked = nm::worked_out_again(&plan.project);
                self.shell6.next_month_done = Some(NextMonthDone { changes: plan.changes, before, worked, failures: Vec::new(), opening: true });
                let draft = crate::ui::project::SourcesDraft { project: plan.project, path, relinks: plan.relinks, rows: Vec::new(), note: String::new(), data: self.project.data.clone() };
                self.project_open_or_ask(draft);
            }
        }
    }

    /// Called when a project has opened: the confirmation gets the tabs that failed, and the project is marked unsaved
    /// (its files moved to next month's places).
    pub(crate) fn next_month_opened(&mut self, failures: &[(String, String)]) {
        if let Some(d) = self.shell6.next_month_done.as_mut().filter(|d| d.opening) {
            d.opening = false;
            d.failures = failures.to_vec();
            self.project.saved_fp = String::new();
            self.project.dirty = true;
            let n = d.changes.len();
            self.status_message = format!("Updated for next month: {} {} changed; every table was worked out again. Not saved yet.", n, if n == 1 { "file" } else { "files" });
        }
    }

    fn next_month_pick_picture(&mut self) -> Option<PathBuf> {
        #[cfg(test)]
        {
            self.project.dialog_requests += 1;
            self.project.test_pick.take()
        }
        #[cfg(not(test))]
        {
            rfd::FileDialog::new().add_filter("Pictures (PNG, JPEG)", &["png", "jpg", "jpeg"]).pick_file()
        }
    }

    pub(crate) fn render_next_month(&mut self, ctx: &egui::Context) {
        self.render_next_month_done(ctx);
        let Some(mut page) = self.shell6.next_month.take() else { return };
        // the save it asked for is done: the files are listed now
        if page.blocked.as_deref() == Some(words::NEED_SAVE) && !self.project_unsaved() && !self.project.saving {
            self.next_month_load(&mut page);
        }
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let (mut open, mut cancel, mut update, mut check, mut save, mut change, mut folder) = (true, false, false, false, false, false, false);
        cancel |= super::small_window::esc_closes(ctx);
        let mut browse: Option<usize> = None;
        let title = format!("{}  {}", theme::ph::FOLDER_OPEN, words::TITLE);
        let beside = if self.project.active { format!("Project: {}", self.project.name) } else { String::new() };
        let listed = page.blocked.is_none() && !page.rows.is_empty();
        let window = theme::modal(&title).beside(beside).open(&mut open);
        if listed { window.large() } else { window.small() }.show(ctx, |d| {
            d.body_scroll(|ui| {
                if let Some(b) = &page.blocked {
                    kit::strip(ui, kit::Tone::Look, b);
                    return;
                }
                if page.rows.is_empty() {
                    kit::empty(ui, words::NO_FILES);
                    return;
                }
                kit::note(ui, words::LEAD);
                kit::gap(ui);
                egui::Frame::NONE.stroke(theme::line(theme::tokens(ui.visuals().dark_mode).border)).corner_radius(theme::AC_CARD_RADIUS).inner_margin(theme::AC_CARD_PAD).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    kit::label(ui, words::CHANGE_IN_ALL);
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut page.find).desired_width(theme::SRC_FIND_W).font(egui::TextStyle::Monospace).hint_text("Nov-2026"));
                        kit::note(ui, words::TO);
                        ui.add(egui::TextEdit::singleline(&mut page.with).desired_width(theme::SRC_FIND_W).font(egui::TextStyle::Monospace).hint_text("Dec-2026"));
                        let b = ui.button(words::CHANGE);
                        rects.push((words::CHANGE.to_string(), b.rect));
                        change = b.clicked();
                        let f = ui.button(words::FOLDER);
                        rects.push((words::FOLDER.to_string(), f.rect));
                        folder = f.clicked();
                    });
                });
                kit::gap(ui);
                if let Some((bad, t)) = &page.note {
                    let m = ui.scope(|ui| kit::strip(ui, if *bad { kit::Tone::Stopped } else { kit::Tone::Good }, t));
                    rects.push(("Note".to_string(), m.response.rect));
                    kit::gap(ui);
                }
                for (i, r) in page.rows.iter_mut().enumerate() {
                    let (text, tone) = match page.checks.get(i).cloned().flatten() {
                        None => (words::NOT_CHECKED.to_string(), None),
                        Some(Check::Same) => (words::SAME.to_string(), None),
                        Some(Check::Ready(t)) => (t, Some(kit::Tone::Good)),
                        Some(Check::Problem(t)) => (t, Some(kit::Tone::Stopped)),
                    };
                    let row = ui.scope(|ui| {
                        kit::side_by_side(ui, 2, |cols| {
                            let left = &mut cols[0];
                            left.label(theme::semibold(&r.name));
                            kit::note(left, format!("{} \u{b7} {}: {}", if r.kind == Kind::Picture { words::PICTURE } else { words::DATA }, words::USED_BY, r.used_by.join(", ")));
                            left.add(egui::Label::new(theme::mono(r.now.display().to_string()).size(theme::AC_SMALL)).truncate()).on_hover_text(format!("{}: {}", words::NOW, r.now.display()));
                            let right = &mut cols[1];
                            kit::label(right, words::NEXT);
                            right.horizontal(|ui| {
                                let w = (ui.available_width() - theme::SRC_BROWSE_ROOM).max(theme::SRC_FIND_W);
                                let t = ui.add(egui::TextEdit::singleline(&mut r.next).font(egui::TextStyle::Monospace).desired_width(w));
                                rects.push((format!("Next {}", r.name), t.rect));
                                if t.changed() {
                                    if let Some(c) = page.checks.get_mut(i) {
                                        *c = None;
                                    }
                                }
                                let b = ui.button(words::BROWSE);
                                rects.push((format!("Browse {}", r.name), b.rect));
                                if b.clicked() {
                                    browse = Some(i);
                                }
                            });
                            rects.push((format!("Check {}", r.name), kit::said(right, tone, &text).rect));
                        });
                    });
                    rects.push((format!("Row {}", r.name), row.response.rect));
                    ui.separator();
                }
            });
            let bad = page.checks.iter().filter(|c| matches!(c, Some(Check::Problem(_)))).count();
            let note = match bad {
                _ if !listed => String::new(),
                0 => words::NOTHING_SAVED.to_string(),
                1 => "Fix 1 file to continue.".to_string(),
                n => format!("Fix {n} files to continue."),
            };
            d.footer_note(&note, |ui| {
                if page.blocked.as_deref() == Some(words::NEED_SAVE) {
                    let b = theme::primary_button(ui, words::SAVE);
                    rects.push((words::SAVE.to_string(), b.rect));
                    save = b.clicked();
                } else if listed {
                    let b = theme::primary_button(ui, words::UPDATE);
                    rects.push((words::UPDATE.to_string(), b.rect));
                    update = b.clicked();
                    let c = ui.button(words::CHECK);
                    rects.push((words::CHECK.to_string(), c.rect));
                    check = c.clicked();
                }
                let c = ui.button(words::CANCEL);
                rects.push((words::CANCEL.to_string(), c.rect));
                cancel = c.clicked();
            });
        });
        self.shell6.next_month_rects = rects;
        if let Some(i) = browse {
            let picked = if page.rows[i].kind == Kind::Picture { self.next_month_pick_picture() } else { self.project_pick_file_any() };
            if let Some(p) = picked {
                page.rows[i].next = p.display().to_string();
                page.checks[i] = Some(nm::check(&page.rows[i], &page.dir));
            }
        }
        if change {
            match nm::replace_in_all(&mut page.rows, &page.find, &page.with) {
                Err(e) => page.note = Some((true, e)),
                Ok(0) => page.note = Some((true, format!("No path has \u{201c}{}\u{201d}.", page.find))),
                Ok(n) => {
                    Self::next_month_check(&mut page);
                    let checked = page.note.take().map(|(_, t)| t).unwrap_or_default();
                    let bad = page.checks.iter().any(|c| matches!(c, Some(Check::Problem(_))));
                    page.note = Some((bad, format!("Changed {} {}. {}", n, if n == 1 { "path" } else { "paths" }, checked)));
                }
            }
        }
        if folder {
            if let Some(f) = self.project_pick_folder() {
                for r in page.rows.iter_mut() {
                    let name = PathBuf::from(r.next.trim()).file_name().map(|n| n.to_os_string()).unwrap_or_else(|| r.name.clone().into());
                    r.next = f.join(name).display().to_string();
                }
                Self::next_month_check(&mut page);
            }
        }
        if check {
            Self::next_month_check(&mut page);
        }
        if save {
            self.project_save(None);
            self.shell6.next_month = Some(page);
        } else if update {
            self.next_month_update(page);
        } else if !cancel && open {
            self.shell6.next_month = Some(page);
        }
    }

    fn render_next_month_done(&mut self, ctx: &egui::Context) {
        let Some(done) = self.shell6.next_month_done.take() else { return };
        // the opening was called off (a Python question answered No): there is nothing to confirm
        if done.opening && self.project.opening.is_none() && self.project.python_ask.is_none() {
            return;
        }
        let now: std::collections::HashMap<String, Count> = self.next_month_counts().into_iter().collect();
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let (mut open, mut close, mut save, mut save_as) = (true, false, false, false);
        close |= super::small_window::esc_closes(ctx);
        let title = format!("{}  {}", theme::ph::CHECK_CIRCLE, words::DONE_TITLE);
        let num = |v: Option<usize>| v.map(|n| micro_parquet::numfmt::format(n as f64, micro_parquet::numfmt::Unit::Plain, 0)).unwrap_or_else(|| "\u{2026}".to_string());
        let money = |v: Option<f64>| v.map(|n| micro_parquet::numfmt::format(n, micro_parquet::numfmt::Unit::Plain, 2)).unwrap_or_else(|| micro_parquet::numfmt::NO_NUMBER.to_string());
        theme::modal(&title).large().open(&mut open).show(ctx, |d| {
            d.body_scroll(|ui| {
                if done.opening {
                    kit::note(ui, words::WORKING);
                    return;
                }
                let n = done.changes.len();
                let worked: Vec<String> = done.worked.iter().map(|(w, n)| format!("{} {}", w, n)).collect();
                if done.failures.is_empty() {
                    kit::strip(ui, kit::Tone::Good, &format!("Worked out again from the new files: {}", worked.join(" \u{00b7} ")));
                } else {
                    let f = done.failures.len();
                    kit::strip(ui, kit::Tone::Stopped, &format!("{} {} not open:", f, if f == 1 { "table did" } else { "tables did" }));
                    for (t, why) in &done.failures {
                        let l = kit::said(ui, Some(kit::Tone::Stopped), &format!("{}: {}", t, why));
                        rects.push((format!("Failed {}", t), l.rect));
                    }
                    kit::note(ui, format!("Worked out again from the new files: {}", worked.join(" \u{00b7} ")));
                }
                if let Some(t) = micro_parquet::model_calendar::fixed_note(&self.project.model.as_of) {
                    let l = ui.scope(|ui| kit::strip(ui, kit::Tone::Look, &t));
                    rects.push(("As-of date is fixed".to_string(), l.response.rect));
                }
                if let Some(n) = self.split_check_lines().filter(|n| *n > 0) {
                    kit::strip(ui, kit::Tone::Look, &super::split_tables::check_says(n));
                }
                kit::gap(ui);
                kit::label(ui, &format!("{} {} now read from next month's place", n, if n == 1 { "file is" } else { "files are" }));
                for c in &done.changes {
                    let l = ui.add(egui::Label::new(theme::mono(format!("{}  \u{2192}  {}", c.from.display(), c.to.display())).size(theme::AC_SMALL)).wrap());
                    rects.push((format!("Change {}", c.to.display()), l.rect));
                }
                kit::gap(ui);
                let rows: Vec<Vec<kit::Cell>> = done
                    .before
                    .iter()
                    .map(|(key, b)| {
                        let a = now.get(key).cloned().unwrap_or_default();
                        vec![kit::Cell::text(&b.title), kit::Cell::number(num(b.rows)), kit::Cell::number(num(a.rows)), kit::Cell::number(money(b.total)), kit::Cell::number(money(a.total))]
                    })
                    .collect();
                let out = kit::grid(ui, &[words::TABLE, words::ROWS_BEFORE, words::ROWS_NOW, words::TOTAL_BEFORE, words::TOTAL_NOW], &rows, None);
                for ((key, b), cells) in done.before.iter().zip(&out.cells) {
                    let a = now.get(key).cloned().unwrap_or_default();
                    let said = [b.title.clone(), num(b.rows), num(a.rows), money(b.total), money(a.total)];
                    for ((place, text), what) in cells.iter().zip(&said).zip(["", "rows before", "rows now", "total before", "total now"]) {
                        rects.push((if what.is_empty() { format!("Table {text}") } else { format!("{} {}: {}", b.title, what, text) }, *place));
                    }
                }
                kit::gap(ui);
                kit::strip(ui, kit::Tone::Look, words::NOT_SAVED);
            });
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if !done.opening {
                        let b = theme::primary_button(ui, words::SAVE_AS);
                        rects.push((words::SAVE_AS.to_string(), b.rect));
                        save_as = b.clicked();
                        let s = ui.button(words::SAVE);
                        rects.push((words::SAVE.to_string(), s.rect));
                        save = s.clicked();
                    }
                    let c = ui.button(words::CLOSE);
                    rects.push((words::CLOSE.to_string(), c.rect));
                    close = c.clicked();
                });
            });
        });
        self.shell6.next_month_rects = rects;
        if save_as {
            self.project_save_as(None);
        } else if save {
            self.project_save(None);
        } else if open && !close {
            self.shell6.next_month_done = Some(done);
        }
    }
}
