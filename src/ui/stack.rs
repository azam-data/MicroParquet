//! Screen module `stack` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::v6::small_window::block;
use std::collections::BTreeMap;

mod words {
    pub const TITLE: &str = "Stack / merge several files";
    pub const LEAD: &str = "Rows of files with the same columns go under each other. A column Source_File says where each row came from.";
    pub const ADD: &str = "\u{E3D4} Add files\u{2026}";
    pub const NONE: &str = "No files yet. Add the files to stack.";
    pub const PICK_ONE: &str = "Add a file, or tick one, first";
    pub const STACK: &str = "Stack";
    pub const CLEAR: &str = "Clear list";
    pub const CANCEL: &str = "Cancel";
    pub const TYPES: &str = "Column types";

    pub fn cols(n: usize) -> String {
        format!("{n} col{}", if n == 1 { "" } else { "s" })
    }
    pub fn same(n: usize) -> String {
        format!("\u{2713} Same {n} column{} in all files", if n == 1 { "" } else { "s" })
    }
    pub fn lacks(file: &str, columns: &[&str]) -> String {
        let shown: Vec<&str> = columns.iter().copied().take(3).collect();
        let more = columns.len().saturating_sub(shown.len());
        let rest = if more > 0 { format!(" and {more} more") } else { String::new() };
        format!("{file} has no {}{rest}: blank for its rows.", shown.join(", "))
    }
    pub fn unread(file: &str, why: &str) -> String {
        format!("{file} could not be read: {why}")
    }
}

/// Whether the ticked files have the same columns: the line under the list, and whether it is good news.
fn columns_check(files: &[PathBuf], columns: &BTreeMap<PathBuf, Result<Vec<String>, String>>) -> Option<(bool, String)> {
    let name = |p: &PathBuf| p.file_name().unwrap_or_default().to_string_lossy().to_string();
    let mut read: Vec<(&PathBuf, &Vec<String>)> = Vec::new();
    for f in files {
        match columns.get(f)? {
            Ok(c) => read.push((f, c)),
            Err(e) => return Some((false, words::unread(&name(f), e))),
        }
    }
    if read.len() < 2 {
        return None;
    }
    let mut all: Vec<&String> = Vec::new();
    for (_, c) in &read {
        for n in c.iter() {
            if !all.contains(&n) {
                all.push(n);
            }
        }
    }
    for (f, c) in &read {
        let lacks: Vec<&str> = all.iter().filter(|n| !c.contains(n)).map(|n| n.as_str()).collect();
        if !lacks.is_empty() {
            return Some((false, words::lacks(&name(f), &lacks)));
        }
    }
    Some((true, words::same(all.len())))
}

/// A file's line (`flex items-center gap-2 p-1.5 rounded pv-elevated border`): tick, name, column count. The whole line ticks it.
fn file_row(ui: &mut egui::Ui, name: &str, count: &str, on: &mut bool, tk: &theme::Tokens) {
    let h = theme::CHECK_ROW_H + 2.0 * theme::STACK_ROW_PAD;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, name));
    ui.painter().rect(rect, theme::STACK_ROW_RADIUS, tk.header_bg, egui::Stroke::new(theme::LINE_W, tk.border), egui::StrokeKind::Inside);
    let mark = egui::Rect::from_center_size(egui::pos2(rect.left() + theme::STACK_ROW_PAD + theme::CHECK_BOX * theme::HALF, rect.center().y), egui::Vec2::splat(theme::CHECK_BOX));
    crate::ui::kit::controls::paint_check(ui, mark, *on);
    let g = ui.painter().layout_no_wrap(count.to_string(), egui::FontId::proportional(theme::TEXT_CONTROL), tk.muted);
    let count_left = rect.right() - theme::STACK_ROW_PAD - g.size().x;
    ui.painter().galley(egui::pos2(count_left, rect.center().y - g.size().y * theme::HALF), g, tk.muted);
    let left = mark.right() + theme::SPACE_S;
    let mut job = egui::text::LayoutJob::single_section(name.to_string(), egui::TextFormat { font_id: egui::FontId::monospace(theme::TEXT_CONTROL_SMALL), color: tk.ink, ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: (count_left - left - theme::SPACE_S).max(0.0), max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
    let g = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(egui::pos2(left, rect.center().y - g.size().y * theme::HALF), g, tk.ink);
}

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct StackState {
    pub files_list: Vec<PathBuf>,
    pub include_source: bool,
    /// 0 = each file's own schema, 1 = first file's schema for all, 2 = a saved .schema.json for all.
    pub schema_mode: u8,
    pub schema_path: Option<PathBuf>,
    /// Files of the list that are not ticked (left out of the stack).
    pub left_out: Vec<PathBuf>,
    /// Each listed file's column names, read once (or why it cannot be read).
    pub columns: BTreeMap<PathBuf, Result<Vec<String>, String>>,
}

impl Default for StackState {
    fn default() -> Self {
        Self {
            files_list: Vec::new(),
            include_source: true,
            schema_mode: 0,
            schema_path: None,
            left_out: Vec::new(),
            columns: BTreeMap::new(),
        }
    }
}

impl StackState {
    /// The files to stack: the ticked ones, in the order of the list.
    fn ticked(&self) -> Vec<PathBuf> {
        self.files_list.iter().filter(|f| !self.left_out.contains(f)).cloned().collect()
    }
}

impl MicroParquetApp {
    #[allow(unused_variables)]
    pub(crate) fn render_stack_modal(&mut self, ctx: &egui::Context, avail_cols: Vec<String>) -> ModalOutcome {
        let mut close_modal = false;
        let step_to_apply: Option<(TransformStep, bool)> = None;
        let tk = *theme::tokens(self.dark_mode);
        for f in &self.stack.files_list {
            if !self.stack.columns.contains_key(f) {
                let read = detect_file_schema(f).map(|c| c.columns.into_iter().map(|c| c.name).collect()).map_err(|e| format!("{e:#}"));
                self.stack.columns.insert(f.clone(), read);
            }
        }
        let mut open = true;
        theme::modal(words::TITLE)
            .small()
            .open(&mut open)
            .show(ctx, |d| {
                d.body(|ui| {
                    block(ui, |ui| ui.add(egui::Label::new(egui::RichText::new(words::LEAD).size(theme::SMALL_LEAD_PT).color(tk.ink2)).wrap()));
                    block(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = theme::STACK_ROW_GAP;
                        if self.stack.files_list.is_empty() {
                            ui.label(egui::RichText::new(words::NONE).color(tk.muted));
                        }
                        for f in &self.stack.files_list {
                            let mut on = !self.stack.left_out.contains(f);
                            let before = on;
                            let count = match self.stack.columns.get(f) {
                                Some(Ok(c)) => words::cols(c.len()),
                                _ => String::new(),
                            };
                            file_row(ui, &f.file_name().unwrap_or_default().to_string_lossy(), &count, &mut on, &tk);
                            if on != before {
                                if on {
                                    self.stack.left_out.retain(|p| p != f);
                                } else {
                                    self.stack.left_out.push(f.clone());
                                }
                            }
                        }
                    });
                    if let Some((good, line)) = columns_check(&self.stack.ticked(), &self.stack.columns) {
                        let colour = if good { tk.accent } else { tk.warning };
                        block(ui, |ui| ui.add(egui::Label::new(egui::RichText::new(line).size(theme::TEXT_CONTROL_SMALL).color(colour)).wrap()));
                    }
                    if ui.button(words::ADD).clicked() {
                        if let Some(files) = rfd::FileDialog::new()
                            .add_filter("Data Files", &["csv", "parquet"])
                            .pick_files()
                        {
                            for f in files {
                                if !self.stack.files_list.contains(&f) {
                                    self.stack.files_list.push(f);
                                }
                            }
                        }
                    }
                    ui.add_space(theme::SPACE_XS);
                    crate::ui::kit::controls::checkbox(ui, 
                        &mut self.stack.include_source,
                        "Add a column Source_File that says where each row came from",
                    );
                    ui.add_space(theme::SPACE_XS);
                    ui.label(words::TYPES);
                    crate::ui::kit::controls::radio_value(ui, &mut self.stack.schema_mode, 0, "Each file's own detected types (types must agree)");
                    crate::ui::kit::controls::radio_value(ui, &mut self.stack.schema_mode, 1, "Apply one schema to every file: the first file's");
                    ui.horizontal(|ui| {
                        crate::ui::kit::controls::radio_value(ui, &mut self.stack.schema_mode, 2, "Apply one schema to every file: saved .schema.json");
                        if ui.button("\u{E256} Pick\u{2026}").clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .set_directory(&self.paths.schemas_dir)
                                .add_filter("Schema JSON", &["json"])
                                .pick_file()
                            {
                                self.stack.schema_path = Some(p);
                                self.stack.schema_mode = 2;
                            }
                        }
                    });
                    if let Some(p) = &self.stack.schema_path {
                        ui.add(egui::Label::new(p.file_name().unwrap_or_default().to_string_lossy().to_string()).truncate());
                    }
                });
                d.footer(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        let needs_template =
                            self.stack.schema_mode == 2 && self.stack.schema_path.is_none();
                        let files = self.stack.ticked();
                        let run = ui
                            .add_enabled_ui(!needs_template && !files.is_empty(), |ui| theme::primary_button(ui, words::STACK))
                            .inner
                            .on_disabled_hover_text(if needs_template { "Pick the .schema.json to apply first" } else { words::PICK_ONE });
                        if run.clicked() {
                            let shared: anyhow::Result<Option<IngestionConfig>> =
                                match (self.stack.schema_mode, &self.stack.schema_path) {
                                    (1, _) => files
                                        .first()
                                        .map(|p| detect_file_schema(p))
                                        .transpose(),
                                    (2, Some(p)) => std::fs::read_to_string(p)
                                        .map_err(anyhow::Error::from)
                                        .and_then(|t| {
                                            serde_json::from_str::<IngestionConfig>(&t)
                                                .map_err(anyhow::Error::from)
                                        })
                                        .map(Some)
                                        .map_err(|e| {
                                            anyhow::anyhow!("Could not load the schema file {:?}: {}", p, e)
                                        }),
                                    _ => Ok(None),
                                };
                            match shared.and_then(|s| {
                                stack_file_configs(&files, s.as_ref())
                            }) {
                                Err(e) => {
                                    self.status_message = format!("Stack failed: {:#}", e);
                                }
                                Ok((specs, notes)) => {
                                    self.create_tab_from_source(
                                        format!("Stacked ({} files)", specs.len()),
                                        TabSource::VerticalStack {
                                            files: specs,
                                            include_source_col: self.stack.include_source,
                                        },
                                        Vec::new(),
                                        HashMap::new(),
                                    );
                                    if !notes.is_empty() {
                                        self.status_message
                                            .push_str(&format!(" \u{E4E0} {}", notes.join("; ")));
                                    }
                                    close_modal = true;
                                }
                            }
                        }
                        if ui.button(words::CLEAR).clicked() {
                            self.stack.files_list.clear();
                            self.stack.left_out.clear();
                            self.stack.columns.clear();
                        }
                        if ui.button(words::CANCEL).clicked() {
                            close_modal = true;
                        }
                    });
                });
            });
        close_modal |= !open;
        ModalOutcome { close: close_modal, step: step_to_apply }
    }
}
