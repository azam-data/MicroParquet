//! v6 S1: renaming the project from the top bar's name box (the prototype's editable session title). The project's name is its
//! file's name, so a saved project's file is renamed in its folder; a project with no file yet keeps the name for its first save.

use super::words as w;
use crate::ui::prelude::*;
use micro_parquet::project::{project_called, with_project_ext};

/// The characters a file name can't hold on Windows.
const BAD_CHARS: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];

/// The name as typed, trimmed, or why it can't be a project's name.
pub fn check_project_name(typed: &str) -> Result<String, String> {
    let name = typed.trim();
    if name.is_empty() {
        return Err(w::NAME_EMPTY.to_string());
    }
    if name.chars().any(|c| BAD_CHARS.contains(&c) || c.is_control()) {
        return Err(w::NAME_BAD_CHARS.to_string());
    }
    Ok(name.to_string())
}

impl MicroParquetApp {
    /// Renames the open project to `typed`. A saved project's file is renamed in its folder (refused when a file of that name
    /// is already there). Logged in the step log; not undone by Undo, as renaming the file again brings the old name back.
    pub(crate) fn rename_project(&mut self, typed: &str) -> Result<(), String> {
        let name = check_project_name(typed)?;
        if !self.project.active || name == self.project.name {
            return Ok(());
        }
        if self.project.saving {
            return Err(w::NAME_SAVING.to_string());
        }
        let old = self.project.name.clone();
        if let Some(path) = self.project.path.clone() {
            // only the name changes: an older project keeps its ending
            let target = match path.extension() {
                Some(ext) => path.with_file_name(format!("{name}.{}", ext.to_string_lossy())),
                None => with_project_ext(path.with_file_name(&name)),
            };
            let dir = path.parent().unwrap_or(std::path::Path::new(""));
            if target.exists() || project_called(dir, &name).is_some() {
                return Err(format!("A project called '{name}' is already in {}. Pick another name.", dir.display()));
            }
            std::fs::rename(&path, &target).map_err(|e| format!("Could not rename the project file to '{name}': {e}. Check that the file is not open elsewhere and the folder can be written to."))?;
            self.settings.recent_projects.retain(|r| std::path::Path::new(r) != path);
            micro_parquet::project::push_recent(&mut self.settings.recent_projects, &target);
            self.project.path = Some(target);
        } else {
            self.project.dirty = true;
        }
        self.project.name = name.clone();
        let page = self.shell6.active_panel;
        self.apply(crate::ui::change::Change::no_undo(page, format!("Rename the project from '{old}' to '{name}'")));
        self.status_message = format!("Project renamed to {name}");
        Ok(())
    }
}
