//! The Sources and next month page (Projects ▸ Sources and next month…): every outside file the saved project reads, where it
//! is now, and a box for next month's file. "Change in every path" swaps words in all of them at once (Nov-2026 to Dec-2026),
//! "Change folder…" points all of them at one folder, Browse… picks one. "Update all" checks every file first, then opens the
//! project on next month's files through the one way a project opens, so every table, pivot, measure, KPI card, visual,
//! dashboard and report is worked out again; a confirmation lists what changed, with each table's rows and total before and
//! now. Nothing is saved until the person saves (Save as… keeps last month's project file as it was).
//!
//! The v6 prototype has no such page: it is built as a dialog from the app's other dialogs (docs/v6-sources-decisions.md).

use crate::ui::prelude::*;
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
        match micro_parquet::project::load_project(&path) {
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
                let draft = crate::ui::project::SourcesDraft { project: plan.project, path, relinks: plan.relinks, rows: Vec::new(), note: String::new() };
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
        let tk = *theme::tokens(self.dark_mode);
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let (mut open, mut cancel, mut update, mut check, mut save, mut change, mut folder) = (true, false, false, false, false, false, false);
        let mut browse: Option<usize> = None;
        let title = format!("{}  {}", theme::ph::FOLDER_OPEN, words::TITLE);
        theme::modal(&title).open(&mut open).default_width(theme::SRC_DIALOG_W).show(ctx, |d| {
            d.body(|ui| {
                ui.set_max_width(ui.available_width());
                if let Some(b) = &page.blocked {
                    ui.add(egui::Label::new(egui::RichText::new(b).color(tk.warning)).wrap());
                    return;
                }
                ui.add(egui::Label::new(egui::RichText::new(words::LEAD).color(tk.muted)).wrap());
                ui.add_space(theme::SPACE_S);
                if page.rows.is_empty() {
                    ui.label(egui::RichText::new(words::NO_FILES).color(tk.muted));
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(words::CHANGE_IN_ALL).color(tk.ink));
                    ui.add(egui::TextEdit::singleline(&mut page.find).desired_width(theme::SRC_FIND_W).hint_text("Nov-2026"));
                    ui.label(egui::RichText::new(words::TO).color(tk.muted));
                    ui.add(egui::TextEdit::singleline(&mut page.with).desired_width(theme::SRC_FIND_W).hint_text("Dec-2026"));
                    let b = ui.button(words::CHANGE);
                    rects.push((words::CHANGE.to_string(), b.rect));
                    change = b.clicked();
                    let f = ui.button(words::FOLDER);
                    rects.push((words::FOLDER.to_string(), f.rect));
                    folder = f.clicked();
                });
                ui.add_space(theme::SPACE_S);
                egui::ScrollArea::vertical().id_salt("next_month_rows").max_height(theme::SRC_LIST_MAX_H).auto_shrink([false, true]).show(ui, |ui| {
                    for (i, r) in page.rows.iter_mut().enumerate() {
                        let row = ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(egui::RichText::new(&r.name).strong().color(tk.ink));
                                ui.label(egui::RichText::new(if r.kind == Kind::Picture { words::PICTURE } else { words::DATA }).size(theme::TEXT_LABEL).color(tk.muted));
                            });
                            ui.horizontal(|ui| {
                                ui.add_sized([theme::SRC_LABEL_W, ui.spacing().interact_size.y], egui::Label::new(egui::RichText::new(words::NOW).size(theme::TEXT_LABEL).color(tk.muted)));
                                ui.add(egui::Label::new(egui::RichText::new(r.now.display().to_string()).size(theme::TEXT_LABEL).color(tk.ink)).wrap());
                            });
                            ui.horizontal(|ui| {
                                ui.add_sized([theme::SRC_LABEL_W, ui.spacing().interact_size.y], egui::Label::new(egui::RichText::new(words::NEXT).size(theme::TEXT_LABEL).color(tk.muted)));
                                let w = (ui.available_width() - theme::SRC_BROWSE_ROOM).max(theme::SRC_FIND_W);
                                let t = ui.add(egui::TextEdit::singleline(&mut r.next).desired_width(w));
                                rects.push((format!("Next {}", r.name), t.rect));
                                if t.changed() {
                                    page.checks[i] = None;
                                }
                                let b = ui.button(words::BROWSE);
                                rects.push((format!("Browse {}", r.name), b.rect));
                                if b.clicked() {
                                    browse = Some(i);
                                }
                            });
                            let (text, colour) = match page.checks.get(i).cloned().flatten() {
                                None => (words::NOT_CHECKED.to_string(), tk.muted),
                                Some(Check::Same) => (words::SAME.to_string(), tk.muted),
                                Some(Check::Ready(t)) => (t, tk.success),
                                Some(Check::Problem(t)) => (t, tk.danger),
                            };
                            let s = ui.add(egui::Label::new(egui::RichText::new(&text).size(theme::TEXT_LABEL).color(colour)).wrap());
                            rects.push((format!("Check {}", r.name), s.rect));
                            ui.add(egui::Label::new(egui::RichText::new(format!("{}: {}", words::USED_BY, r.used_by.join(", "))).size(theme::TEXT_LABEL).color(tk.muted)).wrap());
                        });
                        rects.push((format!("Row {}", r.name), row.response.rect));
                        ui.add_space(theme::SPACE_XS);
                        ui.separator();
                    }
                });
                if let Some((bad, t)) = &page.note {
                    ui.add_space(theme::SPACE_XS);
                    let m = ui.add(egui::Label::new(egui::RichText::new(t).color(if *bad { tk.danger } else { tk.muted })).wrap());
                    rects.push(("Note".to_string(), m.rect));
                }
            });
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if page.blocked.as_deref() == Some(words::NEED_SAVE) {
                        let b = theme::primary_button(ui, words::SAVE);
                        rects.push((words::SAVE.to_string(), b.rect));
                        save = b.clicked();
                    } else if page.blocked.is_none() && !page.rows.is_empty() {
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
        let tk = *theme::tokens(self.dark_mode);
        let now: std::collections::HashMap<String, Count> = self.next_month_counts().into_iter().collect();
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let (mut open, mut close, mut save, mut save_as) = (true, false, false, false);
        let title = format!("{}  {}", theme::ph::CHECK_CIRCLE, words::DONE_TITLE);
        let num = |v: Option<usize>| v.map(|n| micro_parquet::numfmt::format(n as f64, micro_parquet::numfmt::Unit::Plain, 0)).unwrap_or_else(|| "\u{2026}".to_string());
        let money = |v: Option<f64>| v.map(|n| micro_parquet::numfmt::format(n, micro_parquet::numfmt::Unit::Plain, 2)).unwrap_or_else(|| micro_parquet::numfmt::NO_NUMBER.to_string());
        theme::modal(&title).open(&mut open).default_width(theme::SRC_DIALOG_W).show(ctx, |d| {
            d.body(|ui| {
                ui.set_max_width(ui.available_width());
                if done.opening {
                    ui.label(egui::RichText::new(words::WORKING).color(tk.muted));
                    return;
                }
                let n = done.changes.len();
                ui.label(egui::RichText::new(format!("{} {} now read from next month's place:", n, if n == 1 { "file is" } else { "files are" })).strong().color(tk.ink));
                for c in &done.changes {
                    let l = ui.add(egui::Label::new(egui::RichText::new(format!("{}  \u{2192}  {}", c.from.display(), c.to.display())).size(theme::TEXT_LABEL).color(tk.ink)).wrap());
                    rects.push((format!("Change {}", c.to.display()), l.rect));
                }
                ui.add_space(theme::SPACE_S);
                let worked: Vec<String> = done.worked.iter().map(|(w, n)| format!("{} {}", w, n)).collect();
                ui.add(egui::Label::new(egui::RichText::new(format!("Worked out again from the new files: {}", worked.join(" \u{00b7} "))).color(tk.success)).wrap());
                if !done.failures.is_empty() {
                    let f = done.failures.len();
                    ui.add(egui::Label::new(egui::RichText::new(format!("{} {} not open:", f, if f == 1 { "table did" } else { "tables did" })).strong().color(tk.danger)).wrap());
                    for (t, why) in &done.failures {
                        let l = ui.add(egui::Label::new(egui::RichText::new(format!("{}: {}", t, why)).size(theme::TEXT_LABEL).color(tk.danger)).wrap());
                        rects.push((format!("Failed {}", t), l.rect));
                    }
                }
                ui.add_space(theme::SPACE_S);
                egui::ScrollArea::vertical().id_salt("next_month_counts").max_height(theme::SRC_LIST_MAX_H).auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("next_month_grid").striped(true).show(ui, |ui| {
                        for (h, w) in [(words::TABLE, theme::SRC_TABLE_NAME_W), (words::ROWS_BEFORE, theme::SRC_TABLE_NUM_W), (words::ROWS_NOW, theme::SRC_TABLE_NUM_W), (words::TOTAL_BEFORE, theme::SRC_TABLE_NUM_W), (words::TOTAL_NOW, theme::SRC_TABLE_NUM_W)] {
                            ui.add_sized([w, ui.spacing().interact_size.y], egui::Label::new(egui::RichText::new(h).strong().color(tk.muted)));
                        }
                        ui.end_row();
                        for (key, b) in &done.before {
                            let a = now.get(key).cloned().unwrap_or_default();
                            let t = ui.add_sized([theme::SRC_TABLE_NAME_W, ui.spacing().interact_size.y], egui::Label::new(egui::RichText::new(&b.title).color(tk.ink)).truncate());
                            rects.push((format!("Table {}", b.title), t.rect));
                            for (v, key) in [(num(b.rows), "rows before"), (num(a.rows), "rows now"), (money(b.total), "total before"), (money(a.total), "total now")] {
                                let l = ui.add_sized([theme::SRC_TABLE_NUM_W, ui.spacing().interact_size.y], egui::Label::new(egui::RichText::new(&v).color(tk.ink)));
                                rects.push((format!("{} {}: {}", b.title, key, v), l.rect));
                            }
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(theme::SPACE_S);
                ui.add(egui::Label::new(egui::RichText::new(words::NOT_SAVED).color(tk.warning)).wrap());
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
