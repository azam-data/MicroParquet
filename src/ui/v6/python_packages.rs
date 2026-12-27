//! v6 P4: the Python packages dialog (Settings ▸ Tools & help ▸ Python packages). The prototype has no such dialog, so it is built from the
//! About dialog's sizes: a list of what the Python pack holds, "Add from files…" (wheels or a folder of them, no internet),
//! "Remove" for what was added, and a plain message for every refusal. Python is looked for (files only) when it is opened.

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::python::{self, packages, PackStatus};

/// What the open dialog holds.
#[derive(Debug)]
pub struct PackagesDialog {
    pub folder: Option<std::path::PathBuf>,
    pub problem: Option<String>,
    pub list: Vec<packages::Package>,
    /// `(is_error, text)` of the last Add or Remove.
    pub say: Option<(bool, String)>,
}

impl PackagesDialog {
    fn load() -> Self {
        match python::check() {
            PackStatus::Ready { .. } => {
                let folder = python::pack_dir();
                let list = packages::list(&folder);
                Self { folder: Some(folder), problem: None, list, say: None }
            }
            other => Self { folder: None, problem: python::message(&other), list: Vec::new(), say: None },
        }
    }
}

pub mod words {
    pub const TITLE: &str = "Python packages";
    pub const LEAD: &str = "Packages the Python pack holds. Add more from wheel (.whl) files, with no internet.";
    pub const ADD_FILES: &str = "Add from files\u{2026}";
    pub const ADD_FOLDER: &str = "Add from folder\u{2026}";
    pub const CLOSE: &str = "Close";
    pub const REMOVE: &str = "Remove";
    pub const IN_PACK: &str = "in the pack";
}

impl MicroParquetApp {
    /// Opens the dialog (Python is looked for now, files only).
    pub(crate) fn open_python_packages(&mut self) {
        self.shell6.python_packages = Some(PackagesDialog::load());
    }

    pub(crate) fn render_python_packages(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.shell6.python_packages.take() else { return };
        let mut open = true;
        let mut close = false;
        let mut pick: Option<Vec<std::path::PathBuf>> = None;
        let mut remove: Option<String> = None;
        theme::modal(words::TITLE).medium().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                if let Some(p) = &dlg.problem {
                    kit::strip(ui, kit::Tone::Stopped, p);
                    return;
                }
                if let Some((bad, text)) = &dlg.say {
                    kit::strip(ui, if *bad { kit::Tone::Stopped } else { kit::Tone::Good }, text);
                    kit::gap(ui);
                }
                kit::note(ui, words::LEAD);
                kit::note(ui, packages::fit_text());
                kit::gap(ui);
                for p in &dlg.list {
                    kit::list_row(ui, &format!("{} {}", p.name, p.version), "", None, |ui| {
                        if p.in_pack {
                            kit::note(ui, words::IN_PACK);
                        } else if ui.button(words::REMOVE).clicked() {
                            remove = Some(p.name.clone());
                        }
                    });
                }
            });
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if dlg.problem.is_none() {
                        if theme::primary_button(ui, words::ADD_FILES).clicked() {
                            pick = rfd::FileDialog::new().add_filter("Python wheel", &["whl"]).pick_files();
                        }
                        if ui.button(words::ADD_FOLDER).clicked() {
                            pick = rfd::FileDialog::new().pick_folder().map(|f| vec![f]);
                        }
                    }
                    close = ui.button(words::CLOSE).clicked();
                });
            });
        });
        if let Some(folder) = dlg.folder.clone() {
            if let Some(picks) = pick {
                dlg.say = Some(match packages::collect_wheels(&picks).and_then(|w| packages::add(&folder, &w)) {
                    Ok(a) => (false, format!("Added {}.", a.installed.join(", "))),
                    Err(e) => (true, format!("{e:#}")),
                });
            }
            if let Some(name) = remove {
                dlg.say = Some(match packages::remove(&folder, &name) {
                    Ok(()) => (false, format!("Removed {name}.")),
                    Err(e) => (true, format!("{e:#}")),
                });
            }
            dlg.list = packages::list(&folder);
        }
        if open && !close {
            self.shell6.python_packages = Some(dlg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::render_tests::screen;
    use crate::ui::tests::test_app;

    fn painted(app: &mut MicroParquetApp) -> String {
        let (ctx, input) = screen(1.25, 1536.0 / 1.25, 864.0 / 1.25);
        theme::apply_ui_theme(&ctx, false, 1.0);
        let mut out = Vec::new();
        for _ in 0..4 {
            let o = ctx.run_pass(input.clone(), |c| app.render_python_packages(c));
            out = crate::ui::layout_tests::collect_painted(&o.shapes).texts.into_iter().map(|(t, _, _)| t).collect();
        }
        out.join(" | ")
    }

    #[test]
    fn dialog_opens_and_says_why_when_python_is_not_there() {
        let mut app = test_app("p4dlg");
        assert!(painted(&mut app).is_empty(), "closed draws nothing");
        app.open_python_packages();
        let t = painted(&mut app);
        assert!(t.contains(words::TITLE) && t.contains("Python"), "{t}");
        assert!(app.shell6.python_packages.is_some());
    }
}
