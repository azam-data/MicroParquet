//! The window that saves a protected viewer file: the pages and filters it carries, whether its reader may export, its password, and,
//! before anything is written, its size and the names of customers found in it.

use super::viewer_file_page::PasswordBox;
use super::words::viewer_file as w;
use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::dashboard::{DashItemKind, Dashboard};
use micro_parquet::jobs::JobKey;
use micro_parquet::viewer_file::build::{build, can_carry, Built, ItemPlan, Plan};
use micro_parquet::viewer_file::crypt::LEAST_PASSWORD;
use micro_parquet::viewer_file::file::{self, ending, key, Shown};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default)]
pub struct SaveDlg {
    /// The ids of the ticked pages, and the ticked filters by page and filter.
    pub pages: BTreeSet<String>,
    pub filters: BTreeSet<String>,
    pub exports: bool,
    pub password: PasswordBox,
    pub again: PasswordBox,
    /// The contents as they were last checked; a changed choice throws them away.
    pub built: Option<Built>,
    pub busy: bool,
    pub message: String,
    /// The controls drawn in the last frame, and the file a test picks in place of the file dialog.
    pub rects: Vec<(String, egui::Rect)>,
    pub test_path: Option<std::path::PathBuf>,
}

impl SaveDlg {
    fn password_problem(&self) -> Option<&'static str> {
        password_problem(&self.password, &self.again)
    }
}

/// Why a new password, typed twice, can't be used yet.
pub(super) fn password_problem(password: &PasswordBox, again: &PasswordBox) -> Option<&'static str> {
    if password.0.is_empty() {
        Some(w::TYPE_PASSWORD)
    } else if password.0.chars().count() < LEAST_PASSWORD {
        Some(w::SHORT)
    } else if password.0 != again.0 {
        Some(w::NOT_SAME)
    } else {
        None
    }
}

/// The filters of the ticked pages: the key, the name, what it is set to now, and whether the reader can have it.
fn filters_of(dash: &Dashboard, pages: &BTreeSet<String>) -> Vec<(String, String, String, bool)> {
    let many = pages.len() > 1;
    let mut out = Vec::new();
    for p in dash.pages.iter().filter(|p| pages.contains(&p.id)) {
        let picks = p.active_picks();
        for f in &p.filters {
            let now = picks.iter().find(|(_, g, _)| g.id == f.id).map_or_else(|| w::ALL.to_string(), |(_, g, v)| micro_parquet::slicers::pick_words(g.kind, v));
            out.push((key(&p.id, &f.id), if many { format!("{} ({})", f.label, p.title) } else { f.label.clone() }, now, can_carry(f)));
        }
    }
    out
}

impl MicroParquetApp {
    pub(crate) fn open_viewer_save(&mut self) {
        if self.shell6.mode.is_read_only() {
            self.status_message = w::AUTHOR_ONLY.to_string();
            return;
        }
        let Some(dash) = self.project.dashboard.as_ref().filter(|d| d.pages.iter().any(|p| !p.items.is_empty())) else {
            self.status_message = w::NO_DASHBOARD.to_string();
            return;
        };
        let pages: BTreeSet<String> = dash.pages.iter().filter(|p| !p.items.is_empty()).map(|p| p.id.clone()).collect();
        let filters = filters_of(dash, &pages).into_iter().filter(|f| f.3).map(|f| f.0).collect();
        self.shell6.viewer_save = Some(SaveDlg { pages, filters, ..Default::default() });
    }

    /// The dashboard as the pages resolve it, with the author's choices.
    fn viewer_plan(&self, d: &SaveDlg) -> Option<Plan> {
        let dash = self.project.dashboard.clone()?;
        let pages: Vec<_> = dash.pages.iter().filter(|p| d.pages.contains(&p.id)).cloned().collect();
        let mut items = BTreeMap::new();
        for p in &pages {
            for i in p.items.iter().filter(|i| !matches!(i.kind, DashItemKind::Text(_) | DashItemKind::Image(_) | DashItemKind::Slicer(_))) {
                let made = self.dash_resolve(i).map(|r| {
                    let label = super::dashboard_canvas::card_title(i, Some(&r), None);
                    let table_title = r.data_tab.as_deref().and_then(|k| self.dash_index_of_key(k)).map(|n| self.tabs[n].title.clone()).unwrap_or_default();
                    ItemPlan { label: if label.trim().is_empty() { p.title.clone() } else { label }, source: r.source, data_tab: r.data_tab, table_title, scale: r.scale, title: r.title }
                });
                items.insert(key(&p.id, &i.id), made);
            }
        }
        let offered: BTreeSet<String> = filters_of(&dash, &d.pages).into_iter().map(|f| f.0).collect();
        Some(Plan {
            title: if self.project.active && !self.project.name.trim().is_empty() { self.project.name.clone() } else { dash.title.clone() },
            pages,
            filters: d.filters.intersection(&offered).cloned().collect(),
            items,
            dashboard: dash,
            exports: d.exports,
            shown: Shown { currency: micro_parquet::numfmt::currency(), decimals: self.global_decimals },
            temp_dir: self.paths.temp_dir.clone(),
        })
    }

    pub(crate) fn render_viewer_save(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.shell6.viewer_save.take() else { return };
        let Some(dash) = self.project.dashboard.as_ref() else { return };
        let pages: Vec<(String, String)> = dash.pages.iter().filter(|p| !p.items.is_empty()).map(|p| (p.id.clone(), p.title.clone())).collect();
        let filters = filters_of(dash, &d.pages);
        let before = (d.pages.clone(), d.filters.clone(), d.exports);
        let (mut open, mut check, mut save, mut cancel) = (true, false, false, super::small_window::esc_closes(ctx));
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        theme::modal(w::SAVE_WINDOW).medium().open(&mut open).show(ctx, |m| {
            m.body(|ui| {
                ui.add(egui::Label::new(w::LEAD).wrap());
                kit::note(ui, w::NOT_IN_FILE);
                kit::gap(ui);
                // (while the file is being made its choices stand still)
                ui.add_enabled_ui(!d.busy, |ui| {
                    let tick = |ui: &mut egui::Ui, set: &mut BTreeSet<String>, id: &str, label: String, rects: &mut Vec<(String, egui::Rect)>, name: String| {
                        let mut on = set.contains(id);
                        let r = crate::ui::kit::controls::checkbox(ui, &mut on, label);
                        rects.push((name, r.rect));
                        if r.changed() {
                            if on {
                                set.insert(id.to_string());
                            } else {
                                set.remove(id);
                            }
                        }
                    };
                    kit::label(ui, w::PAGES);
                    for (id, title) in &pages {
                        tick(ui, &mut d.pages, id, title.clone(), &mut rects, format!("Page {title}"));
                    }
                    kit::gap(ui);
                    kit::label(ui, w::FILTERS);
                    if filters.is_empty() {
                        kit::note(ui, w::NO_FILTERS);
                    }
                    for (id, name, now, can) in &filters {
                        ui.add_enabled_ui(*can, |ui| tick(ui, &mut d.filters, id, format!("{name}: {now}"), &mut rects, format!("Filter {name}")));
                    }
                    if filters.iter().any(|f| !f.3) {
                        kit::note(ui, w::AMOUNTS_NOTE);
                    }
                    if !filters.is_empty() {
                        kit::note(ui, w::FILTERS_NOTE);
                    }
                    kit::gap(ui);
                    let r = crate::ui::kit::controls::checkbox(ui, &mut d.exports, w::EXPORTS);
                    rects.push(("Exports".into(), r.rect));
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |cols| {
                        if let [a, b] = cols {
                            rects.push(("Password".into(), d.password.show(a, w::PASSWORD).rect));
                            rects.push(("Password again".into(), d.again.show(b, w::PASSWORD_AGAIN).rect));
                        }
                    });
                });
                kit::gap(ui);
                kit::strip(ui, kit::Tone::Look, w::NO_RECOVERY);
                kit::gap(ui);
                kit::note(ui, w::NOT_COVERED);
                if let Some(b) = &d.built {
                    kit::gap(ui);
                    kit::strip(ui, kit::Tone::Good, &format!("{} {}", w::SIZE, crate::ui::status::format_bytes(b.bytes.len() as u64)));
                    kit::gap(ui);
                    if b.warnings.is_empty() {
                        kit::note(ui, w::NOTHING_FOUND);
                    } else {
                        kit::label(ui, w::WARNINGS);
                        for s in &b.warnings {
                            kit::strip(ui, kit::Tone::Look, s);
                            kit::gap(ui);
                        }
                    }
                    if !b.limits.is_empty() {
                        kit::label(ui, w::LIMITS);
                        for s in &b.limits {
                            kit::note(ui, format!("\u{2022} {s}"));
                        }
                    }
                }
                if !d.message.is_empty() {
                    kit::gap(ui);
                    kit::strip(ui, kit::Tone::Stopped, &d.message);
                }
            });
            let busy = d.busy.then_some(w::WORKING);
            m.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if d.built.is_some() {
                        save = kit::main_button(ui, w::SAVE, busy.or(d.password_problem()));
                    } else {
                        check = kit::main_button(ui, if d.busy { w::WORKING } else { w::CHECK }, busy.or(d.pages.is_empty().then_some(w::PICK_PAGE)));
                    }
                    rects.push(("Main".into(), ui.min_rect()));
                    let b = ui.button(kit::words::CANCEL);
                    cancel |= b.clicked();
                    rects.push(("Cancel".into(), b.rect));
                });
            });
        });
        if before != (d.pages.clone(), d.filters.clone(), d.exports) {
            d.built = None;
            d.message.clear();
        }
        d.rects = rects;
        if cancel || !open {
            if let Some(id) = self.shell6.viewer_job.take().filter(|_| d.busy) {
                self.jobs.cancel(id);
            }
            return;
        }
        if check {
            self.viewer_check(&mut d);
        }
        if save {
            self.viewer_write(&mut d);
        }
        self.shell6.viewer_save = Some(d);
    }

    /// Makes the contents: nothing is written yet.
    pub(crate) fn viewer_check(&mut self, d: &mut SaveDlg) {
        let Some(plan) = self.viewer_plan(d) else { return };
        d.busy = true;
        d.message.clear();
        self.shell6.viewer_job = Some(self.jobs.submit(JobKey::unique(JobKind::ViewerFile), "Making the viewer file", true, move |ctx| Ok(JobOutput::ViewerBuilt(Box::new(build(&plan, ctx)?)))));
    }

    /// Locks the checked contents into the file the author picks.
    pub(crate) fn viewer_write(&mut self, d: &mut SaveDlg) {
        let (Some(built), None) = (&d.built, d.password_problem()) else { return };
        let name = self.project.name.trim();
        let title = if self.project.active && !name.is_empty() { name.to_string() } else { self.project.dashboard.as_ref().map(|x| x.title.clone()).unwrap_or_default() };
        let stem = micro_parquet::charts::echarts::file_stem(&title);
        let picked = d.test_path.take().or_else(|| rfd::FileDialog::new().add_filter(w::FILE_TYPE, &[ending()]).set_file_name(format!("{stem}.{}", ending())).set_title(w::SAVE_WINDOW).save_file());
        let Some(path) = picked else { return };
        let (bytes, password) = (built.bytes.clone(), d.password.0.clone());
        d.busy = true;
        d.message.clear();
        self.shell6.viewer_job = Some(self.jobs.submit(JobKey::unique(JobKind::ViewerFile), "Saving the viewer file", true, move |ctx| file::save(&path, &bytes, &password, ctx).map(|n| JobOutput::ViewerSaved(path, n))));
    }

    pub(crate) fn apply_viewer_built(&mut self, b: Built) {
        if let Some(d) = self.shell6.viewer_save.as_mut() {
            d.busy = false;
            d.built = Some(b);
        }
    }

    pub(crate) fn apply_viewer_saved(&mut self, path: &std::path::Path, bytes: u64) {
        self.shell6.viewer_save = None;
        self.status_message = format!("{} {} ({}).", w::SAVED, path.display(), crate::ui::status::format_bytes(bytes));
    }

    /// A job of the save or the password window failed: the window says why and stays.
    pub(crate) fn viewer_file_failed(&mut self, why: String) {
        if let Some(a) = self.shell6.viewer_ask.as_mut() {
            a.busy = false;
            a.password = Default::default();
            a.message = why;
        } else if let Some(d) = self.shell6.viewer_save.as_mut() {
            d.busy = false;
            d.message = format!("{} {why}", w::FAILED);
        } else {
            self.status_message = why;
        }
    }
}
