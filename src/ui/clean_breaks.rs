//! "Clean line breaks": replaces the line breaks inside quoted text values with spaces. Opened from
//! the Transform menu, Ctrl+K, and the "Replace with spaces" button of the row-count warning.

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;

/// The settings of the dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct CleanBreaksState {
    /// All text columns (the default) or only `picked`.
    pub all: bool,
    pub picked: Vec<String>,
    /// "Trim spaces on all text values" (off from the Transform menu).
    pub trim_all: bool,
}

impl Default for CleanBreaksState {
    fn default() -> Self {
        Self { all: true, picked: Vec::new(), trim_all: false }
    }
}

impl MicroParquetApp {
    /// The step the dialog would make; `None` when "Only these columns" has none ticked.
    pub(crate) fn clean_breaks_step(&self) -> Option<TransformStep> {
        let s = &self.clean_breaks;
        if s.all {
            Some(TransformStep::CleanLineBreaks { columns: Vec::new(), trim_all: s.trim_all })
        } else if s.picked.is_empty() {
            None
        } else {
            Some(TransformStep::CleanLineBreaks { columns: s.picked.clone(), trim_all: s.trim_all })
        }
    }

    /// True when the active tab already cleans line breaks (a step that is on).
    pub(crate) fn tab_cleans_line_breaks(tab: &TabState) -> bool {
        tab.steps.iter().any(|s| matches!(s, TransformStep::CleanLineBreaks { .. }))
    }

    /// The "Replace with spaces" button of the row-count warning: adds the step to the active tab,
    /// for all text columns. Nothing is cleaned until it is pressed.
    pub(crate) fn replace_line_breaks_with_spaces(&mut self) {
        self.push_step_to_active_tab(TransformStep::CleanLineBreaks { columns: Vec::new(), trim_all: false }, false);
    }

    pub(crate) fn render_clean_breaks_modal(&mut self, ctx: &egui::Context, avail_cols: Vec<String>) -> ModalOutcome {
        let mut close = false;
        let mut step: Option<(TransformStep, bool)> = None;
        let tk = *theme::tokens(self.dark_mode);
        // the text columns: by the type of the columns the tab shows (a column that is not shown is listed too)
        let text_cols: Vec<String> = {
            // slice-ok: column types only
            let slice = self.tabs.get(self.active_tab).map(|t| &t.cached_slice);
            avail_cols
                .iter()
                .filter(|c| match slice.and_then(|df| df.column(c.as_str()).ok()) {
                    Some(s) => matches!(s.dtype(), polars::prelude::DataType::String),
                    None => true,
                })
                .cloned()
                .collect()
        };
        const TICK_ONE: &str = "Tick at least one column, or choose All text columns.";
        let mut open = true;
        let made = self.clean_breaks_step().ok_or_else(|| TICK_ONE.to_string());
        let view = self.live_step(ctx, made.clone());
        theme::modal(&format!("{}  Clean line breaks", theme::ph::BROOM)).large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            d.split(
                None,
                true,
                |ui| {
                    kit::note(ui, "A line break inside a value becomes one space, and the ends of that value are trimmed. Values without a line break stay as they are.");
                    kit::gap(ui);
                    kit::switch(ui, "Clean", &mut self.clean_breaks.all, &[(true, "All text columns"), (false, "Only these columns")]);
                    if !self.clean_breaks.all {
                        kit::gap(ui);
                        if text_cols.is_empty() {
                            ui.label(egui::RichText::new("This table has no text column.").color(tk.muted));
                        }
                        kit::tick_list(ui, "clean_cols", &text_cols, &mut self.clean_breaks.picked);
                    }
                    kit::gap(ui);
                    crate::ui::kit::controls::checkbox(ui, &mut self.clean_breaks.trim_all, "Trim spaces on all text values")
                        .on_hover_text("Also trims the spaces at both ends of values that have no line break.");
                },
                |ui| view.show_with(ui, |r| if r.is_empty() { "No value has a line break. Nothing would change.".to_string() } else { "The first rows this changes, cleaned:".to_string() }),
            );
            d.footer_note(kit::words::UNDO, |ui| {
                if kit::main_button(ui, "Clean line breaks", made.as_ref().err().map(String::as_str)) {
                    step = made.ok().map(|s| (s, false));
                    close = true;
                }
                if ui.button(kit::words::CANCEL).clicked() {
                    close = true;
                }
            });
        });
        ModalOutcome { close: close || !open, step }
    }
}
