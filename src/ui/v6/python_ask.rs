//! v6 P5: "This project runs Python". Asked once when a project holding Python scripts (steps or charts) that were not allowed
//! on this PC before is opened. Allow remembers these scripts on this PC (never in the project); "Keep Python off" opens the
//! project with its Python steps stopped and its Python charts showing their last picture. Built from the About dialog's sizes
//! (the prototype has no such dialog).

use crate::ui::prelude::*;
use micro_parquet::python::gate;

pub mod words {
    pub const TITLE: &str = "This project runs Python";
    pub const ALLOW: &str = "Allow Python";
    pub const KEEP_OFF: &str = "Keep Python off";
    pub const CANCEL: &str = "Cancel";
    pub const NOTE: &str = "Python scripts can read and change files on this PC. Allow them only if you trust who made this project. Allowing is remembered for these scripts only; a changed script asks again.";

    pub fn lead(count: usize) -> String {
        if count == 1 {
            "This project has 1 Python script (a step or a chart). It has not been allowed on this PC before.".to_string()
        } else {
            format!("This project has {count} Python scripts (steps or charts). They have not been allowed on this PC before.")
        }
    }
    pub fn lead_recipe(count: usize) -> String {
        format!("has {count} Python script{} that {} not been allowed on this PC before. Allow and use the recipe?", if count == 1 { "" } else { "s" }, if count == 1 { "has" } else { "have" })
    }
    pub fn allowed_line(count: usize) -> String {
        format!("Python allowed for this project ({count} script{})", if count == 1 { "" } else { "s" })
    }
    pub fn kept_off_line(count: usize) -> String {
        format!("Python kept off for this project ({count} script{} not run)", if count == 1 { "" } else { "s" })
    }
}

impl MicroParquetApp {
    /// v6 P5: a recipe file (.mplog / .pivlog) with Python steps not allowed on this PC before is asked about before it is used
    /// (loaded, replayed, imported or run by Batch). No: the recipe is not used. In tests the answer is no.
    pub(crate) fn recipe_python_allowed(&mut self, recipe_name: &str, steps: &[micro_parquet::models::TransformStep]) -> bool {
        let Some((count, fp)) = gate::needs_asking_steps(steps) else { return true };
        #[cfg(test)]
        let yes = false;
        #[cfg(not(test))]
        let yes = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title(words::TITLE)
            .set_description(format!("The recipe \"{recipe_name}\": {} {}", words::lead_recipe(count), words::NOTE))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes;
        if yes {
            gate::remember(&fp);
        } else {
            self.status_message = gate::refused_text(recipe_name);
        }
        yes
    }

    pub(crate) fn render_python_ask(&mut self, ctx: &egui::Context) {
        let Some((draft, count, fp)) = self.project.python_ask.take() else { return };
        let tk = *theme::tokens(self.dark_mode);
        let (mut allow, mut off, mut cancel) = (false, false, false);
        theme::modal(words::TITLE).default_width(theme::DIALOG_W_ABOUT).show(ctx, |d| {
            d.body(|ui| {
                ui.set_max_width(ui.available_width());
                ui.add(egui::Label::new(words::lead(count)).wrap());
                ui.add_space(theme::SPACE_S);
                ui.add(egui::Label::new(egui::RichText::new(words::NOTE).color(tk.muted)).wrap());
            });
            d.footer(|ui| {
                allow = theme::primary_button(ui, words::ALLOW).clicked();
                off = ui.button(words::KEEP_OFF).clicked();
                cancel = ui.button(words::CANCEL).clicked();
            });
        });
        if allow || off {
            gate::set_off(off);
            if allow {
                gate::remember(&fp);
            }
            self.project_start_opening(draft);
            let line = if allow { words::allowed_line(count) } else { words::kept_off_line(count) };
            self.apply(crate::ui::change::Change::no_undo(micro_parquet::shell6::Panel6::Data, line));
        } else if !cancel {
            self.project.python_ask = Some((draft, count, fp));
        }
    }
}
