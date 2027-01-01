//! A fault while the window is drawn does not close the app with the person's work in it: the open window is closed, Home is shown and a
//! plain message says what to do. Only when frame after frame fails does the app end, as it would have at once before.

use crate::ui::prelude::*;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};

pub(crate) mod words {
    pub const FAULT: &str = "Something went wrong on that screen, so it was closed. Your open tables and steps are still here: save the project now. The place of the fault is in problem_log.txt, next to the app's settings.";
}

/// This many frames in a row may fail; the next one ends the app.
pub(crate) const IN_A_ROW: u8 = 3;

impl MicroParquetApp {
    pub(crate) fn guarded_frame(&mut self, ui: &mut egui::Ui, draw: impl FnOnce(&mut Self, &mut egui::Ui)) {
        match catch_unwind(AssertUnwindSafe(|| draw(self, ui))) {
            Ok(()) => self.frame_faults = 0,
            Err(fault) => {
                self.frame_faults += 1;
                if self.frame_faults > IN_A_ROW {
                    resume_unwind(fault);
                }
                self.active_tool = ActiveToolModal::None;
                self.shell6.active_panel = micro_parquet::shell6::Panel6::Home;
                self.status_message = words::FAULT.to_string();
                ui.ctx().request_repaint();
            }
        }
    }
}
