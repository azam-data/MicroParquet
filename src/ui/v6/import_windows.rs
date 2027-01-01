//! The small windows of bringing data in: which sheet of an Excel file, what the import noticed, and pasting a table.
//! Drawn in the shared window frame (`theme::modal`), sized as the prototype's small window (`#small-dialog`).

use micro_parquet::file_open::OpenAsk;
use crate::ui::prelude::*;
use crate::ui::theme;
use crate::ui::v6::nicknames::nickname_row;
use crate::ui::v6::small_window::esc_closes;

mod words {
    pub const SHEETS_TITLE: &str = "Select Excel Worksheet";
    pub const SHEETS_CANCELLED: &str = "Excel import cancelled.";
    pub const WARNINGS_TITLE: &str = "Import Warnings";
    pub const OK: &str = "OK";
    pub const PASTE_TITLE: &str = "Paste Table from Clipboard";
    pub const PASTE_LEAD: &str = "Paste tab-, comma-, semicolon-, or pipe-separated rows below (Ctrl+V):";
    pub const PASTE_HINT: &str = "Account\tBalance\n1001\t2500.50\n1002\t4100.00";
    pub const IMPORT: &str = "Import Table";
    pub const CANCEL: &str = "Cancel";

    pub fn sheets_lead(file: &str, n: usize) -> String {
        format!("'{file}' contains {n} worksheets. Choose one to open:")
    }
    pub fn warnings_lead(source: &str, n: usize) -> String {
        format!("{n} warning{} while importing '{source}':", if n == 1 { "" } else { "s" })
    }
}

/// Lines of the paste box.
const PASTE_ROWS: usize = 10;

impl MicroParquetApp {
    /// Which sheet of an Excel file to open (Group E).
    pub(crate) fn render_xlsx_sheet_picker(&mut self, ctx: &egui::Context) {
        let Some(mut pick) = self.pending_xlsx_sheet_pick.clone() else {
            return;
        };
        let mut chosen: Option<String> = None;
        let mut cancel = esc_closes(ctx);
        let mut open = true;
        let file_name = pick.path.file_name().and_then(|s| s.to_str()).unwrap_or("workbook.xlsx");
        let others = self.nickname_others(None);
        theme::modal(words::SHEETS_TITLE).small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                ui.add(egui::Label::new(words::sheets_lead(file_name, pick.sheets.len())).wrap());
                nickname_row(ui, &mut pick.nick, file_name, &others);
                ui.add_space(theme::SPACE_XS);
                for s in &pick.sheets {
                    let open = ui.add_enabled(pick.nick.problem.is_none(), egui::Button::new(&s.name).min_size(egui::vec2(ui.available_width(), 0.0)));
                    if open.clicked() {
                        chosen = Some(s.name.clone());
                    }
                }
            });
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    cancel |= ui.button(words::CANCEL).clicked();
                });
            });
        });
        if let Some(sheet) = chosen {
            self.pending_xlsx_sheet_pick = None;
            let nick = pick.nick.nick();
            self.open_on_worker(OpenAsk::Sheet { path: pick.path, sheet: Some(sheet), nick });
        } else if cancel || !open {
            self.pending_xlsx_sheet_pick = None;
            self.status_message = words::SHEETS_CANCELLED.to_string();
        } else {
            self.pending_xlsx_sheet_pick = Some(pick);
        }
    }

    /// What the import noticed: merged cells, numbers stored as text, skipped files (Group E).
    pub(crate) fn render_import_warnings_modal(&mut self, ctx: &egui::Context) {
        let Some(modal) = self.import_warnings_modal.clone() else {
            return;
        };
        let mut close = esc_closes(ctx);
        let mut open = true;
        let tk = *theme::tokens(self.dark_mode);
        theme::modal(words::WARNINGS_TITLE).small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                ui.add(egui::Label::new(theme::semibold(words::warnings_lead(&modal.source_label, modal.warnings.len())).size(theme::TEXT_CONTROL)).wrap());
                ui.add_space(theme::SPACE_XS);
                for w in &modal.warnings {
                    ui.add(egui::Label::new(egui::RichText::new(format!("\u{2022} {w}")).color(tk.ink2)).wrap());
                }
            });
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    close |= theme::primary_button(ui, words::OK).clicked();
                });
            });
        });
        if close || !open {
            self.import_warnings_modal = None;
        }
    }

    /// A pasted table, read by `connectors::parse_clipboard_table` (Group E).
    pub(crate) fn render_clipboard_paste_modal(&mut self, ctx: &egui::Context) {
        if !self.clipboard_paste_modal.open {
            return;
        }
        let mut do_import = false;
        let mut cancel = esc_closes(ctx);
        let mut open = true;
        let others = self.nickname_others(None);
        theme::modal(words::PASTE_TITLE).small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                ui.add(egui::Label::new(words::PASTE_LEAD).wrap());
                ui.add(
                    egui::TextEdit::multiline(&mut self.clipboard_paste_modal.text)
                        .font(egui::TextStyle::Monospace)
                        .desired_rows(PASTE_ROWS)
                        .desired_width(f32::INFINITY)
                        .hint_text(words::PASTE_HINT),
                );
                nickname_row(ui, &mut self.clipboard_paste_modal.nick, "Clipboard", &others);
                if let Some(err) = &self.clipboard_paste_modal.error {
                    theme::error_label(ui, err);
                }
            });
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    do_import = crate::ui::window_kit::main_button(ui, words::IMPORT, self.clipboard_paste_modal.nick.problem.as_deref());
                    cancel |= ui.button(words::CANCEL).clicked();
                });
            });
        });
        if do_import {
            let txt = self.clipboard_paste_modal.text.clone();
            let nick = self.clipboard_paste_modal.nick.nick();
            match self.import_clipboard_text(&txt, nick) {
                Ok(()) => {
                    self.clipboard_paste_modal.open = false;
                    self.clipboard_paste_modal.text.clear();
                    self.clipboard_paste_modal.nick = Default::default();
                    self.clipboard_paste_modal.error = None;
                }
                Err(e) => {
                    self.clipboard_paste_modal.error = Some(e);
                }
            }
        } else if cancel || !open {
            self.clipboard_paste_modal.open = false;
            self.clipboard_paste_modal.error = None;
        }
    }
}
