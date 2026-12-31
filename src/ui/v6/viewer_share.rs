//! v6 S3: the Share menu of Viewer mode (the prototype's `openViewerShare`): what a reader can send on: the dashboard as PDF,
//! PowerPoint or HTML, the numbers in Excel, a copy of the project file, and the saved file shown in its folder. The app sends no
//! email: the file is attached by the person. Also the window that says what a viewer copy is before it is made (Projects ▾ in Author
//! mode, Share ▾ in Viewer mode).

use super::words::viewer as w;
use crate::ui::dashboard_export::{ExportDlg, ExportFormat};
use crate::ui::prelude::*;
use crate::ui::project::AfterPrompt;
use crate::ui::window_kit as kit;
use micro_parquet::shell6::Panel6;

/// Where the copy of a project goes: next to it, with "(viewer copy)" in the name and the ending of new projects. Never over the project itself.
pub fn viewer_copy_path(project: &std::path::Path) -> Option<std::path::PathBuf> {
    let stem = project.file_stem()?.to_string_lossy().to_string();
    let ext = micro_parquet::edition::PROJECT_EXT;
    let dir = project.parent()?;
    let mut n = 1;
    loop {
        let name = if n == 1 {
            format!("{stem} {}.{ext}", w::COPY_SUFFIX)
        } else {
            format!("{stem} {} {n}.{ext}", w::COPY_SUFFIX)
        };
        let p = dir.join(name);
        if !p.exists() {
            return Some(p);
        }
        n += 1;
    }
}

impl MicroParquetApp {
    /// The entries of the Share menu.
    pub(crate) fn viewer_share_entries(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        ui.label(
            egui::RichText::new(w::MENU_TITLE)
                .color(shell_muted(self.dark_mode))
                .size(theme::TEXT_SHELL_SAVE),
        );
        for (label, hint, format) in [
            (w::PDF, ".pdf", ExportFormat::Pdf),
            (w::PPTX, ".pptx", ExportFormat::Pptx),
            (w::HTML, ".html", ExportFormat::Html),
        ] {
            if ui.button(format!("{label}   {hint}")).clicked() {
                ui.close();
                self.activate_panel6(Panel6::DashboardStudio);
                self.dashboard_ui.export = Some(ExportDlg {
                    format,
                    ..Default::default()
                });
            }
        }
        if ui.button(format!("{}   .xlsx", w::XLSX)).clicked() {
            ui.close();
            self.activate_panel6(Panel6::DashboardStudio);
            self.dashboard_ui.export = Some(ExportDlg { format: ExportFormat::Excel, ..Default::default() });
        }
        ui.separator();
        if ui
            .button(format!(
                "{}\u{2026}   .{}",
                w::COPY,
                micro_parquet::edition::PROJECT_EXT
            ))
            .clicked()
        {
            ui.close();
            self.open_viewer_copy();
        }
        if ui.button(w::SHOW_FOLDER).clicked() {
            ui.close();
            self.show_project_in_folder();
        }
    }

    /// Opens the window that comes before a viewer copy.
    pub(crate) fn open_viewer_copy(&mut self) {
        // code being typed is part of the work
        self.code_keep();
        self.slides_keep();
        self.project.dirty = self.project.active && self.project_unsaved();
        self.shell6.viewer_copy_open = true;
    }

    /// The window before a viewer copy: what it is, that it holds no data, and its name. In Author mode unsaved work is saved first.
    pub(crate) fn render_viewer_copy(&mut self, ctx: &egui::Context) {
        if !self.shell6.viewer_copy_open {
            return;
        }
        let read_only = self.shell6.mode.is_read_only();
        let saved = self.project.path.clone().filter(|_| self.project.active);
        let unsaved = self.project.dirty || saved.is_none();
        let problem = match (read_only, &saved) {
            _ if self.project.data.is_some() => Some(super::words::project_data::NO_VIEWER_COPY),
            (true, None) => Some(w::NEED_PROJECT),
            (true, Some(_)) if self.project.dirty => Some(w::NEED_SAVED),
            _ => None,
        };
        let (mut open, mut save, mut cancel) = (true, false, super::small_window::esc_closes(ctx));
        let mut rects = Vec::new();
        theme::modal(w::WINDOW).medium().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                ui.add(egui::Label::new(w::WINDOW_LEAD).wrap());
                kit::gap(ui);
                kit::strip(ui, kit::Tone::Look, w::WINDOW_NO_DATA);
                kit::gap(ui);
                kit::note(ui, w::WINDOW_ONLY_FIGURES);
                if let Some(to) = saved.as_deref().and_then(viewer_copy_path) {
                    kit::gap(ui);
                    kit::label(ui, w::WINDOW_NAME);
                    let name = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    ui.add(egui::Label::new(theme::mono(name)).truncate()).on_hover_text(to.display().to_string());
                }
                if let Some(why) = problem {
                    kit::gap(ui);
                    kit::strip(ui, kit::Tone::Stopped, why);
                } else if unsaved {
                    kit::gap(ui);
                    kit::note(ui, if saved.is_none() { w::WINDOW_NEW_FIRST } else { w::WINDOW_SAVES_FIRST });
                }
            });
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    save = kit::main_button(ui, if unsaved && problem.is_none() { w::WINDOW_SAVE_BOTH } else { w::WINDOW_SAVE }, problem);
                    let b = ui.button(kit::words::CANCEL);
                    cancel |= b.clicked();
                    rects.push(("Cancel".to_string(), b.rect));
                });
            });
        });
        self.shell6.viewer_copy_rects = rects;
        self.shell6.viewer_copy_open = open && !cancel && !save;
        if save {
            self.viewer_copy_confirmed();
        }
    }

    /// The window's button: the copy, after the project is saved when it has changes (or no file yet).
    pub(crate) fn viewer_copy_confirmed(&mut self) {
        let unsaved = self.project.dirty || !self.project.active || self.project.path.is_none();
        if unsaved && !self.shell6.mode.is_read_only() {
            self.project_save(Some(AfterPrompt::ViewerCopy));
        } else {
            self.save_viewer_copy();
        }
    }

    /// A copy of the saved project file, beside it, that opens in Viewer mode. It holds no data, as the project itself holds none,
    /// and whoever opens it can switch to Author mode.
    pub(crate) fn save_viewer_copy(&mut self) {
        let Some(path) = self.project.path.clone().filter(|_| self.project.active) else {
            self.status_message = w::NEED_PROJECT.to_string();
            return;
        };
        if self.project.dirty {
            self.status_message = w::NEED_SAVED.to_string();
            return;
        }
        let Some(to) = viewer_copy_path(&path) else {
            self.status_message = w::NEED_PROJECT.to_string();
            return;
        };
        // the saved file with the viewer flag on: whoever opens it lands in Viewer mode
        let made = micro_parquet::project::load_project(&path).and_then(|mut p| {
            p.viewer_only = true;
            micro_parquet::project::write_project(&to, &p)
        });
        self.status_message = match made {
            Ok(()) => format!("{} {}", w::COPY_DONE, to.display()),
            Err(e) => format!("{} {e:#}", w::COPY_FAILED),
        };
    }

    /// Opens the project file's folder in the system's file manager.
    pub(crate) fn show_project_in_folder(&mut self) {
        let Some(path) = self
            .project
            .path
            .clone()
            .filter(|p| self.project.active && p.exists())
        else {
            self.status_message = w::NEED_PROJECT.to_string();
            return;
        };
        let Some(dir) = path.parent() else {
            return;
        };
        let opener = if cfg!(target_os = "windows") {
            "explorer"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        // (tests never open a window)
        let opened = if cfg!(test) {
            Ok(())
        } else {
            std::process::Command::new(opener)
                .arg(dir)
                .spawn()
                .map(|_| ())
        };
        if let Err(e) = opened {
            self.status_message = format!("{} {e}", w::FOLDER_FAILED);
            return;
        }
        let done = if self.project.data.is_some() { super::words::project_data::FOLDER_DONE } else { w::FOLDER_DONE };
        self.status_message = format!("{done} {}", dir.display());
    }
}

fn shell_muted(dark: bool) -> egui::Color32 {
    super::shell_colours(dark).muted
}
