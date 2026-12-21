//! v6 S3: the Share menu of Viewer mode (the prototype's `openViewerShare`): what a reader can send on: the dashboard as PDF,
//! PowerPoint or HTML, the numbers in Excel, a copy of the project file, and the saved file shown in its folder. The app sends no
//! email: the file is attached by the person.

use super::words::viewer as w;
use crate::ui::dashboard_export::{ExportDlg, ExportFormat};
use crate::ui::prelude::*;
use micro_parquet::shell6::Panel6;

/// Where the copy of a project goes: next to it, with "(viewer copy)" in the name. Never over the project itself.
pub fn viewer_copy_path(project: &std::path::Path) -> Option<std::path::PathBuf> {
    let stem = project.file_stem()?.to_string_lossy().to_string();
    let ext = project.extension()?.to_string_lossy().to_string();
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
                ui.close_menu();
                self.activate_panel6(Panel6::DashboardStudio);
                self.dashboard_ui.export = Some(ExportDlg {
                    format,
                    ..Default::default()
                });
            }
        }
        if ui.button(format!("{}   .xlsx", w::XLSX)).clicked() {
            ui.close_menu();
            self.activate_panel6(Panel6::DashboardStudio);
            self.dashboard_ui.export = Some(ExportDlg { format: ExportFormat::Excel, ..Default::default() });
        }
        ui.separator();
        if ui
            .button(format!(
                "{}   .{}",
                w::COPY,
                micro_parquet::edition::PROJECT_EXT
            ))
            .clicked()
        {
            ui.close_menu();
            self.save_viewer_copy();
        }
        if ui.button(w::SHOW_FOLDER).clicked() {
            ui.close_menu();
            self.show_project_in_folder();
        }
    }

    /// A copy of the saved project file, beside it. It is the same file: whoever opens it can switch to Viewer mode.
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
        self.status_message = format!("{} {}", w::FOLDER_DONE, dir.display());
    }
}

fn shell_muted(dark: bool) -> egui::Color32 {
    super::shell_colours(dark).muted
}
