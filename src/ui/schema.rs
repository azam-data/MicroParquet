//! Screen module `schema` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::treat_as::TreatAs;

pub const SCHEMA_TITLE_PARQUET: &str = "Columns and types";
/// The column headings of the types list. Pivotry uses plain words and shows "Dr/Cr sign" only
/// when a column of the file carries Dr/Cr.
pub fn schema_headers(show_sign: bool) -> Vec<&'static str> {
    let mut v = vec!["Keep", "Column Name", "Rename to"];
    if micro_parquet::edition::HAS_BANKING {
        v.extend(["Target Data Type", "Treat as", "PII Anonymizer"]);
    } else {
        v.extend(["Type", "Treat as", "Hide personal data"]);
    }
    if show_sign {
        v.push("Dr/Cr Sign");
    }
    v.extend(["Reverse sign", "Parse Failures", "Sample Values"]);
    v
}

pub const SCHEMA_TITLE_CSV: &str = "Columns and types";

pub struct PendingCsvModal {
    pub csv_path: PathBuf,
    pub raw_preview_df: DataFrame,
    pub config: IngestionConfig,
    pub direct_convert_only: bool,
    /// Set when the modal edits the schema of an open tab instead of opening a new one.
    pub target_tab: Option<usize>,
    /// Parse failures of that tab's last load (empty for a new file).
    pub parse_failures: Vec<ParseFailure>,
    /// The file is Parquet: CSV reading options are hidden and file types are shown.
    pub is_parquet: bool,
    /// The dialog is shown in its own native window (an egui immediate viewport) instead of
    /// inside the app window.
    pub popped_out: bool,
    /// A saved schema was applied to this file when it opened (Phase 6 U1): the dialog says so
    /// and offers Undo.
    pub applied: Option<AppliedTemplate>,
    /// What SQL and Python will call the table.
    pub nick: crate::ui::v6::nicknames::NickDraft,
}

/// Several saved schemas match the file that was opened: the choice is asked for.
pub struct TemplatePick {
    pub path: PathBuf,
    pub direct_convert_only: bool,
    pub detected: IngestionConfig,
    pub candidates: Vec<micro_parquet::schema_templates::SchemaTemplate>,
    /// Where the buttons were drawn, for the render tests.
    pub rects: Vec<(String, egui::Rect)>,
}

/// The saved schema a file opened with, and the schema it had before (for Undo).
#[derive(Clone, Debug)]
pub struct AppliedTemplate {
    pub name: String,
    pub columns: usize,
    pub before: IngestionConfig,
}

/// What the user asked for in one frame of the schema dialog (header buttons, Enter, Esc).
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct SchemaOutcome {
    pub reread: bool,
    /// "Lock Schema & Open" (or "Apply Schema to This Tab" when the dialog edits an open tab).
    pub lock: bool,
    pub convert: bool,
    pub cancel: bool,
    pub toggle_pop: bool,
}

impl SchemaOutcome {
    pub fn any(&self) -> bool {
        *self != Self::default()
    }
}

/// The keys of this frame, read before the dialog is drawn: a text field or an open list that
/// takes Enter or Esc itself must not also close the dialog.
#[derive(Clone, Copy, Debug)]
pub struct SchemaKeys {
    pub enter: bool,
    pub esc: bool,
}

impl SchemaKeys {
    pub fn read(ctx: &egui::Context) -> Self {
        let busy = ctx.egui_wants_keyboard_input() || egui::Popup::is_any_open(ctx);
        let focused = ctx.memory(|m| m.focused().is_some());
        let (enter, esc) = ctx.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
        // a focused button takes Enter itself
        Self { enter: enter && !busy && !focused, esc: esc && !busy }
    }

    /// No keys while another overlay (the Ctrl+K search) has them.
    pub fn unless(self, overlay_open: bool) -> Self {
        if overlay_open {
            Self { enter: false, esc: false }
        } else {
            self
        }
    }

    /// Enter is "Lock Schema & Open" (the conversion when that is all the dialog offers), Esc is
    /// Cancel. A click on a button in the same frame wins.
    pub fn apply(&self, modal: &PendingCsvModal, out: &mut SchemaOutcome) {
        if out.any() {
            return;
        }
        if self.esc {
            out.cancel = true;
        } else if self.enter {
            if schema_problem(modal).is_some() {
                // Enter does not apply a schema with a bad name or separator
            } else if modal.direct_convert_only && !modal.is_parquet {
                out.convert = true;
            } else {
                out.lock = true;
            }
        }
    }
}

/// The buttons at the right of the dialog's header, in the order they read left to right (the prototype's):
/// [Pop out] [Convert to Parquet…] [Cancel] [Lock schema & open]. Returns the row's rectangle.
pub fn schema_header(ui: &mut egui::Ui, modal: &PendingCsvModal, can_pop: bool, out: &mut SchemaOutcome) -> egui::Rect {
    // a name that is empty or used twice: nothing is applied until it is fixed (U1)
    let problem = schema_problem(modal);
    let why = problem.clone().unwrap_or_default();
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = theme::DIALOG_HEADER_GAP;
            // added right to left
            if modal.target_tab.is_some() {
                if ui
                    .add_enabled_ui(problem.is_none(), |ui| theme::primary_button(ui, words::APPLY_TO_TAB))
                    .inner
                    .on_hover_text("Apply and reload the tab (Enter)")
                    .on_disabled_hover_text(&why)
                    .clicked()
                {
                    out.lock = true;
                }
            } else if !modal.direct_convert_only
                && ui
                    .add_enabled_ui(problem.is_none(), |ui| theme::primary_button(ui, words::LOCK))
                    .inner
                    .on_hover_text("Lock this schema and open the file in a viewer tab (Enter)")
                    .on_disabled_hover_text(&why)
                    .clicked()
            {
                out.lock = true;
            }
            if ui.button("Cancel").on_hover_text("Close without changes (Esc)").clicked() {
                out.cancel = true;
            }
            if !modal.is_parquet
                && ui
                    .add_enabled(problem.is_none(), egui::Button::new(words::CONVERT))
                    .on_hover_text("Convert the file to Parquet now, without opening a tab")
                    .on_disabled_hover_text(&why)
                    .clicked()
            {
                out.convert = true;
            }
            if can_pop || modal.popped_out {
                let (label, tip) = if modal.popped_out {
                    (format!("{} Dock", egui_phosphor::regular::ARROW_SQUARE_IN), "Put the dialog back inside the app window")
                } else {
                    (format!("{} Pop out", egui_phosphor::regular::ARROW_SQUARE_OUT), "Show this dialog in its own window, which you can move to another monitor or maximise")
                };
                if ui.button(label).on_hover_text(tip).clicked() {
                    out.toggle_pop = true;
                }
            }
        });
    })
    .response
    .rect
}

/// The words of the dialog (the prototype's `openSchemaDialog`).
pub mod words {
    pub const LOCK: &str = "\u{2713} Lock schema & open";
    pub const APPLY_TO_TAB: &str = "\u{2713} Apply schema to this tab";
    pub const CONVERT: &str = "\u{26A1} Convert to Parquet\u{2026}";
    pub const READING: &str = "Reading options";
    pub const KEEP_ALL: &str = "Keep all";
    pub const SEPARATOR_OTHER: &str = "Other (type it)";
    pub const TEMPLATE: &str = "Template & privacy";
    pub const PREVIEW: &str = "Preview";
    pub const SAVE_TEMPLATE: &str = "Save template";
    pub const LOAD_TEMPLATE: &str = "Load template";
    pub const AUTO_APPLY: &str = "Apply the template without asking next time";
    pub const KEY_NOTE: &str = "The key is made the first time a column is hidden.";
    pub const FOOTNOTE: &str = "Enter = lock and open \u{b7} Esc = close without changes \u{b7} a value that can't be converted is listed under Parse failures and left empty, never set to 0.";
}

/// The line under the title: the file, how many rows the preview read, and what happens next.
pub fn schema_subtitle(modal: &PendingCsvModal) -> String {
    let file = modal.csv_path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    let rows = modal.raw_preview_df.height();
    let next = if modal.target_tab.is_some() { "changes apply to the open tab" } else { "nothing is loaded until you open it" };
    format!("{file} \u{b7} {rows} rows read for the preview \u{b7} {next}")
}

pub(crate) const STEPS_STOP_TITLE: &str = "Steps would stop working";

impl MicroParquetApp {
    pub(crate) fn render_csv_schema_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.pending_csv_modal.take() else {
            return;
        };

        let mut out = SchemaOutcome::default();
        let title = if modal.is_parquet { SCHEMA_TITLE_PARQUET } else { SCHEMA_TITLE_CSV };
        if modal.popped_out {
            self.show_schema_viewport(ctx, &mut modal, title, &mut out);
        } else {
            let keys = SchemaKeys::read(ctx).unless(self.command_open);
            // a backend that cannot open native windows keeps the dialog in the app
            let can_pop = !ctx.embed_viewports();
            theme::modal(title)
                .subtitle(schema_subtitle(&modal))
                .resizable(true)
                .default_width(theme::SCHEMA_DIALOG_W)
                .min_width(theme::SCHEMA_DIALOG_MIN_W)
                .fill_height()
                .show(ctx, |d| {
                    d.header_buttons(|ui| schema_header(ui, &modal, can_pop, &mut out));
                    let view_h = d.body_max_h();
                    d.body_scroll(|ui| {
                        self.schema_cards(ui, &mut modal, &mut out.reread, view_h);
                    });
                });
            keys.apply(&modal, &mut out);
        }

        let action_reread = out.reread;
        let action_apply_to_tab = out.lock && modal.target_tab.is_some();
        let action_open_tab = out.lock && modal.target_tab.is_none();
        let action_direct_convert = out.convert;
        let keep_open = !(out.lock || out.convert || out.cancel);
        if out.toggle_pop && keep_open {
            modal.popped_out = !modal.popped_out;
        }

        if action_reread {
            match (
                preview_csv_with(&modal.csv_path, 5, &modal.config),
                auto_detect_smart_schema_with(&modal.csv_path, &modal.config),
            ) {
                (Ok(preview), Ok(cfg)) => {
                    modal.raw_preview_df = preview;
                    modal.config = cfg;
                    modal.parse_failures.clear();
                    self.status_message = "Re-read the file with the new settings.".into();
                }
                (Err(e), _) | (_, Err(e)) => {
                    self.status_message = format!("Could not re-read the file: {:#}", e);
                }
            }
            self.pending_csv_modal = Some(modal);
        } else if action_apply_to_tab {
            if let Some(idx) = modal.target_tab {
                if let Some((id, title)) = self.tabs.get(idx).map(|t| (t.id, t.title.clone())) {
                    if let Err(why) = self.set_nickname(id, &title, modal.nick.nick()) {
                        self.status_message = why;
                    }
                }
                self.apply_schema_to_tab(idx, modal.config);
            }
        } else if action_open_tab {
            let title = modal
                .csv_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let mut config = modal.config;
            let mut steps = Vec::new();
            hoist_clean_line_breaks(&mut config, modal.is_parquet, &mut steps);
            self.show_opened_file();
            let id = self.create_tab_from_source_with(
                title.clone(),
                TabSource::SingleFile {
                    path: modal.csv_path,
                    is_parquet: modal.is_parquet,
                    config,
                },
                steps,
                HashMap::new(),
                None,
            );
            self.nickname_at_import(id, &title, modal.nick.nick());
        } else if action_direct_convert {
            if let Some(out_dir) = rfd::FileDialog::new().pick_folder() {
                let stem = modal
                    .csv_path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy();
                let out_path = out_dir.join(format!("{}.parquet", stem));
                let (csv_path, config) = (modal.csv_path.clone(), modal.config);
                let (temp, dialect) = (self.paths.temp_dir.clone(), self.parquet_dialect);
                let label = format!("Converting {}", crate::ui::export::file_label(&csv_path));
                self.jobs.submit(JobKey::unique(JobKind::Export), label, true, move |ctx| {
                    convert_csv_to_parquet(&csv_path, config, &temp, &out_path, dialect, ctx)
                        .map(JobOutput::Exported)
                });
                self.status_message = "Conversion started…".to_string();
            }
        } else if keep_open {
            self.pending_csv_modal = Some(modal);
        }
    }

    /// The dialog in its own native window (an immediate viewport): the same header, cards and
    /// keys as the in-app dialog. Closing the window docks the dialog back into the app.
    fn show_schema_viewport(&mut self, ctx: &egui::Context, modal: &mut PendingCsvModal, title: &str, out: &mut SchemaOutcome) {
        let builder = egui::ViewportBuilder::default()
            .with_title(title.to_string())
            .with_inner_size(theme::SCHEMA_POPOUT_SIZE)
            .with_min_inner_size(theme::SCHEMA_POPOUT_MIN_SIZE)
            .with_resizable(true)
            .with_maximize_button(true)
            .with_minimize_button(true);
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("schema_popout"), builder, |ui, class| {
            if class == egui::ViewportClass::EmbeddedWindow || ui.input(|i| i.viewport().close_requested()) {
                // no native windows on this backend, or the window was closed: back into the app
                out.toggle_pop = true;
                return;
            }
            self.schema_viewport_ui(ui, modal, out);
        });
    }

    /// What fills the pop-out window: the header buttons, then the cards in a middle that
    /// scrolls. (Tests draw it in a headless window the size of the pop-out.)
    pub(crate) fn schema_viewport_ui(&mut self, ui: &mut egui::Ui, modal: &mut PendingCsvModal, out: &mut SchemaOutcome) -> SchemaCardRects {
        let ctx = &ui.ctx().clone();
        let keys = SchemaKeys::read(ctx).unless(self.command_open);
        let mut rects = SchemaCardRects { reading: egui::Rect::NOTHING, preview: egui::Rect::NOTHING, columns: egui::Rect::NOTHING };
        egui::CentralPanel::default().show(ui, |ui| {
            schema_header(ui, modal, true, out);
            ui.add_space(theme::SPACE_S);
            let view_h = ui.available_height();
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show(ui, |ui| {
                    rects = self.schema_cards(ui, modal, &mut out.reread, view_h);
                });
        });
        keys.apply(modal, out);
        rects
    }

    /// The list of saved schemas that match a file (several do): one button each, or none of them.
    pub(crate) fn render_template_picker(&mut self, ctx: &egui::Context) {
        let Some(mut pick) = self.template_pick.take() else {
            return;
        };
        let file = pick.path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let mut chosen: Option<usize> = None;
        let mut none = false;
        let mut cancel = false;
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let mut open = true;
        theme::modal("\u{E434}  Which saved schema?").small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                ui.add(egui::Label::new(format!("{} saved schemas have the same columns as {}.", pick.candidates.len(), file)).wrap());
                kit::gap(ui);
                for (i, t) in pick.candidates.iter().enumerate() {
                    kit::list_row(ui, &t.name, &format!("{} columns", t.config.columns.len()), None, |ui| {
                        let r = ui.button("Use this");
                        rects.push((t.name.clone(), r.rect));
                        if r.clicked() {
                            chosen = Some(i);
                        }
                    });
                }
            });
            d.footer_note("The schema sets the column names and types.", |ui| {
                let r = ui.button("None of these");
                rects.push(("None of these".to_string(), r.rect));
                none = r.clicked();
                let r = ui.button(kit::words::CANCEL);
                rects.push(("Cancel".to_string(), r.rect));
                cancel = r.clicked();
            });
        });
        cancel |= !open;
        pick.rects = rects;
        if let Some(i) = chosen {
            let t = pick.candidates[i].clone();
            self.open_with_template(pick.path, pick.direct_convert_only, pick.detected, &t, true);
        } else if none {
            let (path, direct) = (pick.path, pick.direct_convert_only);
            // as if no saved schema matched: today's way in
            let is_parquet = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("parquet"));
            if is_parquet {
                let title = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                self.show_opened_file();
                self.create_tab_from_source(title, TabSource::SingleFile { path, is_parquet: true, config: IngestionConfig::default() }, Vec::new(), HashMap::new());
            } else if let (Ok(preview_df), Ok(config)) = (preview_csv_raw(&path, 5), auto_detect_smart_schema(&path)) {
                self.pending_csv_modal = Some(PendingCsvModal { csv_path: path, raw_preview_df: preview_df, config, direct_convert_only: direct, target_tab: None, parse_failures: Vec::new(), is_parquet: false, popped_out: false, applied: None, nick: Default::default() });
            }
        } else if !cancel {
            self.template_pick = Some(pick);
        }
    }

    /// The question before a schema that would break steps is applied: the steps are listed.
    pub(crate) fn render_schema_confirm(&mut self, ctx: &egui::Context) {
        let Some(c) = self.schema_confirm.take() else {
            return;
        };
        let broken: Vec<Vec<kit::Cell>> = match self.tab_position(c.tab_id).and_then(|i| self.tabs.get(i)) {
            Some(tab) => c.new_breaks.iter().map(|(i, why)| vec![kit::Cell::number((i + 1).to_string()), kit::Cell::text(tab.steps.get(*i).map(|s| s.short_label()).unwrap_or_default()), kit::Cell::toned(why, kit::Tone::Stopped)]).collect(),
            None => Vec::new(),
        };
        let (mut open, mut apply, mut cancel) = (true, false, false);
        theme::modal(STEPS_STOP_TITLE).small().beside(format!("{} step{}", broken.len(), if broken.len() == 1 { "" } else { "s" })).open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                ui.add(egui::Label::new("Your new column names or types change what these steps need. Nothing has been changed yet.").wrap());
                kit::gap(ui);
                kit::grid(ui, &["", "Step", "Why"], &broken, None);
                kit::gap(ui);
                kit::note(ui, "If you apply anyway, these steps stay in the list, marked as broken, until you edit them.");
            });
            d.footer_left(|ui| apply = theme::danger_button(ui, "Apply anyway").clicked(), |ui| cancel = kit::main_button(ui, "Go back", None));
        });
        cancel |= !open;
        if apply {
            self.finish_schema_applied(c);
        } else if cancel {
            self.status_message = "The schema was not applied: the steps keep working as they were.".to_string();
        } else {
            self.schema_confirm = Some(c);
        }
    }

    /// Reopens the schema modal for the active single-file tab, with its parse failures.
    pub(crate) fn open_schema_modal_for_active_tab(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return;
        };
        let TabSource::SingleFile {
            path,
            is_parquet,
            config,
        } = &tab.source
        else {
            return;
        };
        let loaded = if *is_parquet {
            // Parquet: list every column with the file's own type. A saved schema keeps the
            // user's choices; the file types and samples are always read fresh.
            preview_parquet_raw(path, 5).and_then(|preview| {
                let detected = auto_detect_parquet_schema(path)?;
                let cfg = if config.columns.is_empty() {
                    detected
                } else {
                    let mut cfg = config.clone();
                    for c in cfg.columns.iter_mut() {
                        if let Some(d) = detected.columns.iter().find(|d| d.name == c.name) {
                            c.source_dtype = d.source_dtype.clone();
                            c.sample_values = d.sample_values.clone();
                        }
                    }
                    cfg
                };
                Ok((preview, cfg))
            })
        } else {
            // the box is ticked while the tab has the recorded "Clean line breaks" first step
            let mut shown = config.clone();
            shown.sanitize_linebreaks = config.sanitize_linebreaks || tab.steps.first().is_some_and(is_box_clean_step);
            preview_csv_with(path, 5, &shown).map(|p| (p, shown))
        };
        match loaded {
            Ok((preview, cfg)) => {
                self.pending_csv_modal = Some(PendingCsvModal {
                    csv_path: path.clone(),
                    raw_preview_df: preview,
                    config: cfg,
                    direct_convert_only: false,
                    target_tab: Some(self.active_tab),
                    parse_failures: tab.parse_failures.clone(),
                    is_parquet: *is_parquet,
                    popped_out: false,
                    applied: None,
                    nick: crate::ui::v6::nicknames::NickDraft { text: self.project.nicknames.get(&tab.id).cloned().unwrap_or_default(), problem: None },
                });
            }
            Err(e) => self.status_message = format!("Error reading the file preview: {:#}", e),
        }
    }

    /// Replaces the ingestion settings of an open tab, keeping its steps, and reloads it. The
    /// check runs on the worker thread; the tab is only changed when it passes.
    pub(crate) fn apply_schema_to_tab(&mut self, idx: usize, config: IngestionConfig) {
        let Some(tab) = self.tabs.get(idx) else {
            return;
        };
        let TabSource::SingleFile {
            path, is_parquet, ..
        } = &tab.source
        else {
            return;
        };
        let mut config = config;
        let mut steps = tab.steps.clone();
        hoist_clean_line_breaks(&mut config, *is_parquet, &mut steps);
        let new_source = TabSource::SingleFile {
            path: path.clone(),
            is_parquet: *is_parquet,
            config,
        };
        let req = SchemaRequest {
            tab_id: tab.id,
            new_source,
            steps,
            temp_dir: self.paths.temp_dir.clone(),
            already_broken: tab.issues.iter().map(|i| i.index).collect(),
        };
        let key = JobKey::tab(JobKind::Schema, tab.id);
        self.jobs.submit(key, "Applying schema", true, move |ctx| {
            check_schema_for_tab(req, ctx).map(|s| JobOutput::Schema(Box::new(s)))
        });
        self.status_message = "Applying the schema…".to_string();
    }
}

/// The grid id of the schema preview: no tab uses it.
pub const PREVIEW_GRID: u64 = u64::MAX;

/// What stops the schema being applied: the typed separator, or a column name. `None` when nothing does.
pub fn schema_problem(modal: &PendingCsvModal) -> Option<String> {
    let sep = (!modal.is_parquet).then(|| micro_parquet::schema_templates::separator_problem(modal.config.separator)).flatten();
    sep.or_else(|| modal.nick.problem.clone()).or_else(|| modal.config.rename_problems().first().map(|(i, why)| format!("Column {}: {}", i + 1, why)))
}

/// Where the three cards of the schema dialog were drawn (tests check how they share the height).
#[derive(Clone, Copy, Debug)]
pub struct SchemaCardRects {
    pub reading: egui::Rect,
    pub preview: egui::Rect,
    pub columns: egui::Rect,
}

impl MicroParquetApp {
    /// The schema dialog's middle: "Reading options", "Preview" (a fixed 5 rows) and "Columns",
    /// which takes the height that is left, with its heading row fixed while the rows scroll.
    pub(crate) fn schema_cards(&mut self, ui: &mut egui::Ui, modal: &mut PendingCsvModal, reread: &mut bool, view_h: f32) -> SchemaCardRects {
        let tk = *theme::tokens(ui.visuals().dark_mode);
        let none = egui::Rect::NOTHING;
        let mut rects = SchemaCardRects { reading: none, preview: none, columns: none };

        // ---- Reading options (8 of 12 columns) and Template & privacy (4 of 12), side by side (`grid grid-cols-12 gap-3`),
        // both as tall as the taller one (measured in the last frame)
        let gap_x = theme::SCHEMA_CARD_GAP;
        let full_w = ui.available_width();
        let left_w = ((full_w - gap_x) * theme::SCHEMA_READING_SHARE).floor();
        let right_w = full_w - gap_x - left_w;
        let top = ui.cursor().min;
        let inner_h_id = egui::Id::unique("schema_top_cards_inner_h");
        let inner_h = ui.ctx().data(|d| d.get_temp::<f32>(inner_h_id)).unwrap_or(0.0);
        let pad = 2.0 * theme::SPACE_M + 2.0;
        let card_at = |x: f32, w: f32| egui::Rect::from_min_size(egui::pos2(x, top.y), egui::vec2(w, f32::INFINITY));
        let mut left_ui = ui.new_child(egui::UiBuilder::new().max_rect(card_at(top.x, left_w)).layout(egui::Layout::top_down(egui::Align::Min)));
        let left = theme::section_frame(&tk).show(&mut left_ui, |ui| {
            ui.set_width(left_w - pad);
            // (the height of what is drawn: the cursor, not the rectangle, which the minimum height has stretched)
            let top = ui.cursor().top();
            ui.set_min_height(inner_h);
            ui.label(theme::caption(words::READING).color(tk.muted));
            self.reading_options(ui, modal, reread);
            if !modal.direct_convert_only {
                let file = modal.csv_path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                let own = modal.target_tab.and_then(|i| self.tabs.get(i)).map(|t| t.id);
                crate::ui::v6::nicknames::nickname_row(ui, &mut modal.nick, &file, &self.nickname_others(own));
            }
            ui.cursor().top() - top - ui.spacing().item_spacing.y
        });
        let mut right_ui = ui.new_child(egui::UiBuilder::new().max_rect(card_at(top.x + left_w + gap_x, right_w)).layout(egui::Layout::top_down(egui::Align::Min)));
        let right = theme::section_frame(&tk).show(&mut right_ui, |ui| {
            ui.set_width(right_w - pad);
            // (the height of what is drawn: the cursor, not the rectangle, which the minimum height has stretched)
            let top = ui.cursor().top();
            ui.set_min_height(inner_h);
            ui.label(theme::caption(words::TEMPLATE).color(tk.muted));
            self.template_and_privacy(ui, modal);
            ui.cursor().top() - top - ui.spacing().item_spacing.y
        });
        let natural = left.inner.max(right.inner);
        if (natural - inner_h).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(inner_h_id, natural));
            ui.ctx().request_repaint();
        }
        let tallest = left.response.rect.height().max(right.response.rect.height());
        ui.allocate_rect(egui::Rect::from_min_size(top, egui::vec2(full_w, tallest)), egui::Sense::hover());
        rects.reading = left.response.rect.union(right.response.rect);

        ui.add_space(theme::SPACE_S);

        // ---- the saved schema that was applied, and a name that can't be used (above the list)
        let bad: Vec<(usize, String)> = modal.config.rename_problems();
        if let Some(a) = modal.applied.clone() {
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(format!("Applied saved schema '{}' (all {} columns matched)", a.name, a.columns)).color(tk.accent_dark)).truncate());
                if theme::xs_button(ui, "Undo").on_hover_text("Go back to the types the file was detected with").clicked() {
                    modal.config = a.before.clone();
                    modal.applied = None;
                }
            });
        }
        if let Some((i, why)) = bad.first() {
            let more = if bad.len() > 1 { format!(" (and {} more)", bad.len() - 1) } else { String::new() };
            ui.add(egui::Label::new(egui::RichText::new(format!("\u{E4E0} Column {}: {}{}", i + 1, why, more)).color(theme::danger(ui))).truncate());
        }

        // ---- the columns (`rounded-xl border overflow-hidden`): the rest of the visible height, never less than a list worth
        // looking at; the Preview card under it keeps its own height
        let used = ui.cursor().top() - ui.min_rect().top();
        let preview_id = egui::Id::unique("schema_preview_card_h");
        let preview_h = ui.ctx().data(|d| d.get_temp::<f32>(preview_id)).unwrap_or_else(|| {
            // until the card has been drawn once: its padding, heading row and grid
            2.0 * theme::SPACE_M + 2.0 + ui.spacing().interact_size.y + ui.spacing().item_spacing.y + theme::PREVIEW_GRID_H
        });
        let note_h = ui.text_style_height(&egui::TextStyle::Small) + ui.spacing().item_spacing.y;
        let gap = theme::SPACE_S + ui.spacing().item_spacing.y; // between two cards
        let columns_h = (view_h - used - gap - preview_h - note_h).max(theme::SCHEMA_COLUMNS_MIN_H);
        let n = modal.config.columns.len();
        let is_parquet = modal.is_parquet;
        let failures = &modal.parse_failures;
        let columns = &mut modal.config.columns;
        // Pivotry shows the Dr/Cr column only for a file whose values carry Dr/Cr
        let show_sign = micro_parquet::edition::HAS_BANKING || columns.iter().any(|c| c.has_dr_cr || c.sign_convention != SignConvention::Unset);
        let inner_w = ui.available_width() - 2.0;
        rects.columns = egui::Frame::NONE
            .fill(tk.surface)
            .stroke(theme::line(tk.border))
            .corner_radius(theme::DIALOG_RADIUS)
            .inner_margin(egui::epaint::MarginF32::same(1.0))
            .show(ui, |ui| {
                ui.set_width(inner_w - 2.0);
                ui.set_min_height(columns_h - theme::SCHEMA_LIST_EDGE);
                ui.set_max_height(columns_h - theme::SCHEMA_LIST_EDGE);
                // the list's own sizes: `text-[11.5px]`, compact selects and boxes
                for st in [egui::TextStyle::Body, egui::TextStyle::Button] {
                    ui.style_mut().text_styles.insert(st, egui::FontId::proportional(theme::SCHEMA_LIST_PT));
                }
                ui.spacing_mut().button_padding = theme::SCHEMA_SELECT_PAD;
                ui.spacing_mut().interact_size.y = theme::SCHEMA_SELECT_H;
                ui.push_id("schema_columns", |ui| {
                  // a list wider than the card scrolls sideways inside it; the heading row stays above the rows that scroll
                  egui::ScrollArea::horizontal().id_salt("schema_columns_x").auto_shrink([false, false]).show(ui, |ui| {
                    let limit = ui.clip_rect();
                    let x_span = ui.max_rect().x_range();
                    let rule = theme::line(tk.border);
                    // the prototype's list has no lines between its columns: the resize handles show only under the pointer
                    ui.visuals_mut().widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
                    let mut tb = TableBuilder::new(ui)
                        .min_scrolled_height(0.0)
                        .striped(false)
                        .resizable(true)
                        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                        .column(Column::initial(theme::SCHEMA_COL_KEEP_W).at_least(theme::SCHEMA_COL_KEEP_W))
                        .column(Column::initial(theme::SCHEMA_COL_NAME_W).at_least(theme::SCHEMA_COL_NAME_MIN_W).clip(true))
                        .column(Column::initial(theme::SCHEMA_COL_RENAME_W).at_least(theme::SCHEMA_COL_MIN_W))
                        .column(Column::initial(theme::SCHEMA_COL_TYPE_W).at_least(theme::SCHEMA_COL_MIN_W))
                        .column(Column::initial(theme::SCHEMA_COL_TREAT_W).at_least(theme::SCHEMA_COL_MIN_W))
                        .column(Column::initial(theme::SCHEMA_COL_PII_W).at_least(theme::SCHEMA_COL_MIN_W));
                    if show_sign {
                        tb = tb.column(Column::initial(theme::SCHEMA_COL_SIGN_W).at_least(theme::SCHEMA_COL_MIN_W));
                    }
                    tb.column(Column::initial(theme::SCHEMA_COL_REVERSE_W).at_least(theme::SCHEMA_COL_REVERSE_W))
                        .column(Column::initial(theme::SCHEMA_COL_FAIL_W).at_least(theme::SCHEMA_COL_MIN_W))
                        .column(Column::remainder().at_least(theme::SCHEMA_COL_MIN_W).clip(true))
                        .header(theme::SCHEMA_HEAD_H, |mut header| {
                            for (i, title) in schema_headers(show_sign).into_iter().enumerate() {
                                header.col(|ui| {
                                    ui.add_space(theme::SCHEMA_CELL_PAD);
                                    if i == 0 {
                                        theme::paint_header_bg(ui, ui.max_rect(), tk.header_bg, limit);
                                        let mut all = columns.iter().all(|c| !c.drop);
                                        if crate::ui::kit::controls::checkbox(ui, &mut all, "").on_hover_text("Keep all: tick or untick every column at once").changed() {
                                            columns.iter_mut().for_each(|c| c.drop = !all);
                                        }
                                        ui.label(theme::caption(words::KEEP_ALL).color(tk.muted));
                                    } else {
                                        theme::header_cell(ui, title, limit);
                                    }
                                });
                            }
                        })
                        .body(|body| {
                            body.rows(theme::SCHEMA_ROW_H, n, |mut row| {
                                let i = row.index();
                                let Some(col_cfg) = columns.get_mut(i) else {
                                    return;
                                };
                                row.col(|ui| {
                                    // `border-t`: a line over the whole row
                                    let top = ui.max_rect().top();
                                    ui.painter().with_clip_rect(egui::Rect::from_x_y_ranges(x_span, ui.clip_rect().y_range())).hline(x_span, top, rule);
                                    ui.add_space(theme::SCHEMA_CELL_PAD);
                                    let mut keep = !col_cfg.drop;
                                    if crate::ui::kit::controls::checkbox(ui, &mut keep, "")
                                        .on_hover_text("Ticked: the column is in the table. Unticked: it is left out when the file opens (it is still in the file).")
                                        .changed()
                                    {
                                        col_cfg.drop = !keep;
                                    }
                                });
                                row.col(|ui| {
                                    if col_cfg.drop {
                                        ui.add(egui::Label::new(egui::RichText::new(format!("{}  (left out)", col_cfg.name)).color(tk.muted).strikethrough()).truncate());
                                    } else if col_cfg.has_dr_cr && col_cfg.sign_convention == SignConvention::Unset {
                                        ui.colored_label(theme::warning(ui), format!("\u{E4E0} {} (has Dr/Cr)", col_cfg.name))
                                            .on_hover_text("Values carry Dr/Cr. Choose 'Dr is +' or 'Cr is +' or the load stops.");
                                    } else if is_parquet {
                                        let mut job = egui::text::LayoutJob::default();
                                        let font = egui::FontId::new(theme::SCHEMA_LIST_PT, theme::family_medium());
                                        job.append(&col_cfg.name, 0.0, egui::TextFormat { font_id: font.clone(), color: tk.ink, ..Default::default() });
                                        job.append(&format!("  [{}]", col_cfg.source_dtype), 0.0, egui::TextFormat { font_id: egui::FontId::proportional(theme::SCHEMA_SAMPLE_PT), color: tk.muted, ..Default::default() });
                                        ui.add(egui::Label::new(job).truncate());
                                    } else {
                                        ui.add(egui::Label::new(theme::medium(&col_cfg.name).color(tk.ink)).truncate());
                                    }
                                });
                                row.col(|ui| {
                                    let problem = bad.iter().find(|(j, _)| *j == i).map(|(_, why)| why.clone());
                                    let mut text = col_cfg.rename_to.clone().unwrap_or_default();
                                    let mut edit = egui::TextEdit::singleline(&mut text).desired_width(ui.available_width().min(theme::SCHEMA_RENAME_W)).hint_text("keep the name");
                                    if problem.is_some() {
                                        edit = edit.text_color(theme::danger(ui));
                                    }
                                    let r = ui.add(edit);
                                    let r = match &problem {
                                        Some(why) => r.on_hover_text(why),
                                        None => r.on_hover_text("Blank keeps the file's name. A new name is used by every step, filter and export."),
                                    };
                                    if problem.is_some() {
                                        ui.painter().rect_stroke(r.rect, theme::RADIUS_SMALL, theme::line(theme::danger(ui)), egui::StrokeKind::Middle);
                                    }
                                    if r.changed() {
                                        col_cfg.rename_to = if text.is_empty() { None } else { Some(text) };
                                    }
                                });
                                // Parquet types with no counterpart here (Boolean, List...) stay as they are.
                                let convertible = !is_parquet || parquet_native_type(&col_cfg.source_dtype).is_some();
                                row.col(|ui| {
                                    ui.add_enabled_ui(convertible, |ui| {
                                        crate::ui::kit::controls::combo::from_id_salt(format!("dtype_{}", i))
                                            .width(theme::SCHEMA_COMBO_W)
                                            .selected_text(if micro_parquet::edition::HAS_BANKING { col_cfg.dtype.label() } else { col_cfg.dtype.plain_label() })
                                            .show_ui(ui, |ui| {
                                                for dt in ColDataType::all() {
                                                    ui.selectable_value(&mut col_cfg.dtype, *dt, if micro_parquet::edition::HAS_BANKING { dt.label() } else { dt.plain_label() });
                                                }
                                            });
                                    });
                                });
                                row.col(|ui| {
                                    // v6 D2 "Treat as": stored only when it differs from the app's guess from the name
                                    let guess = TreatAs::guess(&col_cfg.name);
                                    let mut shown = TreatAs::shown(col_cfg.treat_as, &col_cfg.name);
                                    ui.add_enabled_ui(!col_cfg.drop, |ui| {
                                        crate::ui::kit::controls::combo::from_id_salt(format!("treat_{}", i))
                                            .width(theme::SCHEMA_COMBO_W)
                                            .selected_text(shown.label())
                                            .show_ui(ui, |ui| {
                                                for t in TreatAs::ALL {
                                                    ui.selectable_value(&mut shown, t, t.label());
                                                }
                                            })
                                            .response
                                            .on_hover_text(format!("How the numbers are read: Rate % is averaged with a weight, ID / key is counted, Balance and Plain add up. Guess from the name: {}.", guess.label()));
                                    });
                                    col_cfg.treat_as = TreatAs::to_store(shown, &col_cfg.name);
                                });
                                row.col(|ui| {
                                    ui.add_enabled_ui(convertible, |ui| {
                                        crate::ui::kit::controls::combo::from_id_salt(format!("pii_{}", i))
                                            .width(theme::SCHEMA_COMBO_W)
                                            .selected_text(if micro_parquet::edition::HAS_BANKING { col_cfg.pii_mask.label() } else { col_cfg.pii_mask.plain_label() })
                                            .show_ui(ui, |ui| {
                                                for mode in [PiiMaskMode::None, PiiMaskMode::ClientNameHash, PiiMaskMode::AccountNumber] {
                                                    ui.selectable_value(&mut col_cfg.pii_mask, mode, if micro_parquet::edition::HAS_BANKING { mode.label() } else { mode.plain_label() });
                                                }
                                            });
                                    });
                                });
                                if show_sign {
                                    row.col(|ui| {
                                        if col_cfg.dtype == ColDataType::Float64 {
                                            crate::ui::kit::controls::combo::from_id_salt(format!("sign_{}", i))
                                                .width(theme::SCHEMA_COMBO_W)
                                                .selected_text(col_cfg.sign_convention.label())
                                                .show_ui(ui, |ui| {
                                                    for sc in SignConvention::all() {
                                                        ui.selectable_value(&mut col_cfg.sign_convention, *sc, sc.label());
                                                    }
                                                });
                                        } else {
                                            ui.label(egui::RichText::new("\u{2014}").color(tk.muted));
                                        }
                                    });
                                }
                                row.col(|ui| {
                                    // `text-center`; only number columns have it (or one that still has it ticked, to untick it)
                                    let number = matches!(col_cfg.dtype, ColDataType::Float64 | ColDataType::Int64);
                                    if number || col_cfg.reverse_sign {
                                        ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                                            ui.add_enabled_ui(!col_cfg.drop, |ui| {
                                                crate::ui::kit::controls::checkbox(ui, &mut col_cfg.reverse_sign, "").on_hover_text(
                                                    "Multiplies every value of this column by -1 after it is read (for example advance balances that come in negative). Zero stays zero.",
                                                );
                                            });
                                        });
                                    }
                                });
                                row.col(|ui| {
                                    // `text-right mono`: the count, muted when 0
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.add_space(theme::SCHEMA_CELL_PAD);
                                        if let Some(f) = failures.iter().find(|f| f.column == col_cfg.final_name() || f.column == col_cfg.name) {
                                            ui.colored_label(theme::warning(ui), theme::mono(format!("\u{E4E0} {}", f.count)).size(theme::SCHEMA_LIST_PT))
                                                .on_hover_text(format!("Could not be converted (now empty), e.g.:\n{}", f.examples.join("\n")));
                                        } else {
                                            ui.label(theme::mono("0").size(theme::SCHEMA_LIST_PT).color(tk.muted));
                                        }
                                    });
                                });
                                row.col(|ui| {
                                    let text = col_cfg.sample_values.iter().take(3).cloned().collect::<Vec<_>>().join(" | ");
                                    let r = ui.add(egui::Label::new(theme::mono(text.clone()).size(theme::SCHEMA_SAMPLE_PT).color(tk.ink2)).truncate());
                                    if !text.is_empty() {
                                        r.on_hover_text(text);
                                    }
                                });
                            });
                        });
                  });
                });
            })
            .response
            .rect;
        ui.label(egui::RichText::new(words::FOOTNOTE).size(theme::TEXT_CONTROL_SMALL).color(tk.muted));

        // ---- Preview: always 5 rows high, last
        ui.add_space(theme::SPACE_S);
        rects.preview = theme::card_with(
            ui,
            words::PREVIEW,
            |ui| {
                ui.add(egui::Label::new(egui::RichText::new(modal.csv_path.display().to_string()).color(tk.muted)).truncate())
                    .on_hover_text(modal.csv_path.display().to_string());
            },
            |ui| {
                // exactly this high, whatever the file has
                let (area, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), theme::PREVIEW_GRID_H),
                    egui::Sense::hover(),
                );
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)),
                    |ui| {
                        ui.data_mut(|d| d.insert_temp(egui::Id::unique(("grid_centred", PREVIEW_GRID)), true));
                        Self::render_data_grid(
                            ui,
                            &modal.raw_preview_df,
                            &HashMap::new(),
                            0,
                            NumberDisplayFormat::Raw,
                            2,
                            PREVIEW_GRID,
                            None,
                            &HashMap::new(),
                            None,
                        );
                    },
                );
            },
        );
        ui.ctx().data_mut(|d| d.insert_temp(preview_id, rects.preview.height()));
        rects
    }
}

impl MicroParquetApp {
    /// "Reading options": the CSV switches, the separator, title lines, encoding and Re-read (Parquet: accounting negatives).
    fn reading_options(&mut self, ui: &mut egui::Ui, modal: &mut PendingCsvModal, reread: &mut bool) {
        if modal.is_parquet {
            ui.horizontal_wrapped(|ui| {
                crate::ui::kit::controls::checkbox(ui, &mut modal.config.parse_accounting_negatives, "Accounting negatives")
                    .on_hover_text("Parse Accounting Negatives (1,234.50 -> -1234.50)"); // not a size: example text
                theme::info_icon(ui, "Columns keep their Parquet type unless you change it. Text columns can be set to a number or date type; masks apply to any column.");
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            // `gap-x-4 gap-y-2`
            ui.spacing_mut().item_spacing = egui::vec2(theme::SCHEMA_OPTION_GAP, theme::SCHEMA_OPTION_GAP_Y);
            crate::ui::kit::controls::checkbox(ui, &mut modal.config.sanitize_linebreaks, "Clean line breaks").on_hover_text("Sanitize Linebreaks (\\r, \\n) & Trim Whitespace");
            crate::ui::kit::controls::checkbox(ui, &mut modal.config.parse_accounting_negatives, "Accounting negatives")
                .on_hover_text("Parse Accounting Negatives (1,234.50 -> -1234.50)"); // not a size: example text
            crate::ui::kit::controls::checkbox(ui, &mut modal.config.heal_broken_csv_lines, "Heal broken lines").on_hover_text("Pre-Heal Broken Unquoted CSV Lines");
        });
        // the second row: how the text is read
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(theme::CHECK_GAP, theme::SCHEMA_OPTION_GAP_Y);
            let between = theme::SCHEMA_OPTION_GAP - theme::CHECK_GAP;
            let standard = [',', '|', ';', '\t'];
            let sep_label = |c: char| match c {
                ',' => "Comma ,",
                '|' => "Pipe |",
                ';' => "Semicolon ;",
                '\t' => "Tab",
                _ => words::SEPARATOR_OTHER,
            };
            let sep = modal.config.separator;
            theme::row_label(ui, egui::RichText::new("Separator"));
            crate::ui::kit::controls::combo::from_id_salt("csv_separator").width(theme::SCHEMA_COMBO_W).selected_text(sep_label(sep)).show_ui(ui, |ui| {
                for c in standard {
                    ui.selectable_value(&mut modal.config.separator, c, sep_label(c));
                }
                if ui.selectable_label(!standard.contains(&sep), words::SEPARATOR_OTHER).clicked() && standard.contains(&sep) {
                    // nothing typed yet: the dialog asks for it and nothing is applied until then
                    modal.config.separator = '\0';
                }
            });
            if !standard.contains(&modal.config.separator) {
                let old = modal.config.separator;
                let mut text = if old == '\0' { String::new() } else { old.to_string() };
                let edit = egui::TextEdit::singleline(&mut text).id_salt("csv_custom_separator").desired_width(theme::SCHEMA_NUMBER_W).hint_text("type it");
                if ui.add(edit).on_hover_text("The one character between columns, for example ^ or ~").changed() {
                    // one character: the newly typed one replaces what was there
                    modal.config.separator = text.chars().find(|c| *c != old).or_else(|| text.chars().last()).unwrap_or('\0');
                }
            }
            ui.add_space(between);
            theme::row_label(ui, egui::RichText::new("Title lines"));
            ui.add_sized([theme::SCHEMA_NUMBER_W, ui.spacing().interact_size.y], egui::DragValue::new(&mut modal.config.skip_rows).range(0..=100))
                .on_hover_text("Lines above the header row that are skipped");
            ui.add_space(between);
            theme::row_label(ui, egui::RichText::new("Encoding"));
            crate::ui::kit::controls::combo::from_id_salt("csv_encoding").width(theme::SCHEMA_COMBO_W).selected_text(modal.config.encoding.label()).show_ui(ui, |ui| {
                for enc in [CsvTextEncoding::Utf8, CsvTextEncoding::Windows1252] {
                    ui.selectable_value(&mut modal.config.encoding, enc, enc.label());
                }
            });
            ui.add_space(between);
            if theme::xs_button(ui, "\u{21BB} Re-read").on_hover_text("Reloads the preview and re-detects the columns and their types with these settings").clicked() {
                *reread = true;
            }
        });
        if let Some(why) = micro_parquet::schema_templates::separator_problem(modal.config.separator) {
            ui.add(egui::Label::new(egui::RichText::new(why).color(theme::danger(ui))).wrap());
        }
    }

    /// "Template & privacy": save or load a schema template, apply it without asking, and the masking key.
    fn template_and_privacy(&mut self, ui: &mut egui::Ui, modal: &mut PendingCsvModal) {
        let tk = *theme::tokens(ui.visuals().dark_mode);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SCHEMA_XS_GAP;
            let bad_names = !modal.config.rename_problems().is_empty();
            if ui
                .add_enabled_ui(!bad_names, |ui| theme::xs_button(ui, words::SAVE_TEMPLATE))
                .inner
                .on_hover_text("Save Schema Template (.schema.json) in portable_data/schemas")
                .on_disabled_hover_text("Fix the column names marked in red first.")
                .clicked()
            {
                let _ = std::fs::create_dir_all(&self.paths.schemas_dir);
                if let Some(save_path) = crate::ui::save_dialog::choose_save_path(
                    &crate::ui::save_dialog::SaveSpec::new("Schema template (*.schema.json)", "json", "wb_schema.schema.json").in_dir(&self.paths.schemas_dir),
                ) {
                    let saved = serde_json::to_string_pretty(&modal.config).map_err(|e| e.to_string()).and_then(|json| micro_parquet::whole_file::save(&save_path, json).map_err(|e| e.to_string()));
                    self.status_message = match saved {
                        Ok(()) => "Saved schema template.".to_string(),
                        Err(e) => format!("The schema template could not be saved to {}: {e}", save_path.display()),
                    };
                }
            }
            if theme::xs_button(ui, words::LOAD_TEMPLATE).on_hover_text("Load Saved Schema Template").clicked() {
                if let Some(load_path) = rfd::FileDialog::new().set_directory(&self.paths.schemas_dir).add_filter("Schema JSON", &["json"]).pick_file() {
                    match std::fs::read_to_string(&load_path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<IngestionConfig>(&t).map_err(|e| e.to_string())) {
                        Ok(loaded) => {
                            modal.config = loaded;
                            modal.applied = None;
                        }
                        Err(e) => self.status_message = format!("{} is not a schema template that can be read: {e}", load_path.display()),
                    }
                }
            }
        });
        crate::ui::kit::controls::checkbox(ui, &mut modal.config.auto_apply, words::AUTO_APPLY)
            .on_hover_text("Saved with the template: a file whose columns match it opens with this schema straight away, without this dialog.");
        // PII masks use the per-install key (the schema's old salt is not used).
        let key_path = pii_key_path();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SCHEMA_XS_GAP;
            let small = |t: &str| egui::RichText::new(t).size(theme::TEXT_CONTROL_SMALL);
            ui.label(small("Masking key:").color(tk.muted));
            match read_pii_key(&key_path) {
                Ok(Some(k)) => {
                    ui.label(theme::mono(pii_key_fingerprint(&k)).size(theme::TEXT_CONTROL_SMALL));
                }
                Ok(None) => {
                    ui.label(small("not created")).on_hover_text("It is created the first time a column is masked.");
                }
                Err(e) => {
                    ui.colored_label(theme::danger(ui), format!("{:#}", e));
                }
            }
            if theme::xs_button(ui, "Export")
                .on_hover_text("Saves the 32-byte key file. Keep it as safe as the data: anyone with it can check guesses against the masks.")
                .clicked()
            {
                if let Some(dest) = crate::ui::save_dialog::choose_save_path(&crate::ui::save_dialog::SaveSpec::new("Key file (*.bin)", "bin", "pii_key.bin")) {
                    self.status_message = match export_pii_key(&key_path, &dest) {
                        Ok(_) => format!("Exported the PII key to {:?}. Keep it safe.", dest),
                        Err(e) => format!("Key export failed: {:#}", e),
                    };
                }
            }
            if theme::xs_button(ui, "Import").on_hover_text("Replaces this install's key (the current one is backed up next to it).").clicked() {
                if let Some(src) = rfd::FileDialog::new().pick_file() {
                    self.status_message = match import_pii_key(&key_path, &src) {
                        Ok(bak) => format!(
                            "Imported the PII key from {:?}.{} Open tabs use it on their next refresh.",
                            src,
                            bak.map(|b| format!(" The previous key was saved as {:?}.", b)).unwrap_or_default()
                        ),
                        Err(e) => format!("Key import failed: {:#}", e),
                    };
                }
            }
        });
        ui.label(egui::RichText::new(words::KEY_NOTE).size(theme::CAPTION_PT).color(tk.muted)).on_hover_text(
            "Mask Name / Mask Acct use this install's secret key (it is not a salt in the schema).\n\nMasks made with different keys don't match. To get the same masks on another PC, export the key here and import it there.",
        );
    }
}
