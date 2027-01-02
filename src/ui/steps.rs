//! Screen module `steps` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct MacroState {
    pub name: String,
    pub desc: String,
    pub enforce_ctrl: bool,
    pub include_schema: bool,
    pub python_code: String,
    pub python_warning: String,
}

impl Default for MacroState {
    fn default() -> Self {
        Self {
            name: "Monthly_WB_ALCO_Pipeline".to_string(),
            desc: "Sanitizes dump, buckets maturities, and computes WAVG/Duration."
                        .to_string(),
            enforce_ctrl: true,
            include_schema: true,
            python_code: String::new(),
            python_warning: String::new(),
        }
    }
}

/// The steps panel as drawn in the last frame.
/// Read only by the screen tests (R17: kept out of the zero-warnings count without hiding anything else).
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug)]
pub struct StepsReport {
    pub cards: Vec<egui::Rect>,
    /// Each button of the selected step by name (edit, up, down, hide, duplicate, delete), where it was drawn.
    pub named_buttons: Vec<(String, egui::Rect)>,
}

/// The right panel's scrolling middle as drawn in the last frame (Phase 6 U2).
/// Read only by the screen tests (R17: kept out of the zero-warnings count without hiding anything else).
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug)]
pub struct RightPanelReport {
    /// The visible part of the tab.
    pub scroll: egui::Rect,
    pub tab: RightTab,
}

#[cfg(test)]
pub fn right_panel_report(ctx: &egui::Context) -> Option<RightPanelReport> {
    ctx.data(|d| d.get_temp::<RightPanelReport>(egui::Id::unique("right_panel_report")))
}

/// The Column tab as drawn in the last frame.
/// Read only by the screen tests (R17: kept out of the zero-warnings count without hiding anything else).
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug)]
pub struct InspectorReport {
    /// What the tab leaves inside its panel.
    pub inner: egui::Rect,
    /// Each stat card: its name, its value as text, where its card was drawn.
    pub tiles: Vec<(String, String, egui::Rect)>,
    /// The slot of each bar of the chart.
    pub bars: Vec<egui::Rect>,
}

#[cfg(test)]
pub fn inspector_report(ctx: &egui::Context) -> Option<InspectorReport> {
    ctx.data(|d| d.get_temp::<InspectorReport>(egui::Id::unique("inspector_report")))
}

#[cfg(test)]
pub fn steps_report(ctx: &egui::Context) -> Option<StepsReport> {
    ctx.data(|d| d.get_temp::<StepsReport>(egui::Id::unique("steps_report")))
}

const SAVE_MACRO_TITLE: &str = "Save steps as a macro";
const PYTHON_CODE_TITLE: &str = "Python code of the steps";

impl MicroParquetApp {
    /// "Save steps as a macro": a name, a line about it, and the steps the file holds.
    pub(crate) fn render_save_macro_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let ext = micro_parquet::edition::LOG_EXT;
        let steps: Vec<Vec<kit::Cell>> = self
            .tabs
            .get(self.active_tab)
            .map(|t| t.steps.iter().enumerate().map(|(i, s)| vec![kit::Cell::number((i + 1).to_string()), kit::Cell::text(s.short_label()), kit::Cell::muted(if s.is_skipped() { "Turned off" } else { "" })]).collect())
            .unwrap_or_default();
        let problem = if self.macros.name.trim().is_empty() {
            Some("Give the macro a name.")
        } else if steps.is_empty() {
            Some("This table has no steps to save yet.")
        } else {
            None
        };
        let (mut open, mut cancel, mut go) = (true, false, false);
        theme::modal(SAVE_MACRO_TITLE).small().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                kit::text_box(ui, "Name", &mut self.macros.name);
                kit::gap(ui);
                kit::text_box(ui, "Description", &mut self.macros.desc);
                kit::gap(ui);
                crate::ui::kit::controls::checkbox(ui, &mut self.macros.enforce_ctrl, "Check the control total each time it runs");
                crate::ui::kit::controls::checkbox(ui, &mut self.macros.include_schema, "Keep the CSV column types in it");
                kit::gap(ui);
                kit::label(ui, "Steps it saves");
                if steps.is_empty() {
                    kit::strip(ui, kit::Tone::Look, "This table has no steps to save yet.");
                } else {
                    kit::grid(ui, &["", "Step", ""], &steps, None);
                }
            });
            d.footer_note(&format!("Saved as a .{ext} file."), |ui| {
                go = kit::main_button(ui, "Save macro\u{2026}", problem);
                cancel = ui.button(kit::words::CANCEL).clicked();
            });
        });
        if go {
            self.save_macro_file();
        }
        ModalOutcome { close: go || cancel || !open, step: None }
    }

    fn save_macro_file(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return;
        };
        let schema = match &tab.source {
            TabSource::SingleFile { config, .. } if self.macros.include_schema => Some(config.clone()),
            _ => None,
        };
        let recipe = MacroRecipe {
            name: self.macros.name.clone(),
            description: self.macros.desc.clone(),
            created_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            enforce_balance_control: self.macros.enforce_ctrl,
            control_column: tab.control_col.clone(),
            optional_ingestion_schema: schema,
            steps: tab.steps.clone(),
            summary: tab.summary.clone(),
        };
        let ext = micro_parquet::edition::LOG_EXT;
        let filter = format!("{} recipe (*.{ext})", micro_parquet::edition::APP_NAME);
        let ask = crate::ui::save_dialog::SaveSpec::new(&filter, ext, micro_parquet::paths::default_export_file_name(&self.macros.name, ext)).in_dir(&self.paths.macros_dir);
        if let Some(path) = crate::ui::save_dialog::choose_save_path(&ask) {
            self.status_message = match save_recipe_file(&recipe, &path) {
                Ok(_) => format!("Saved macro to {:?}", path),
                Err(e) => format!("Failed to save macro: {}", e),
            };
        }
    }

    /// The table's steps as Python code, to copy or save.
    pub(crate) fn render_python_preview_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let (mut open, mut close, mut copy, mut save) = (true, false, false, false);
        theme::modal(PYTHON_CODE_TITLE).large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            d.body_scroll(|ui| {
                if !self.macros.python_warning.trim().is_empty() {
                    kit::strip(ui, kit::Tone::Look, self.macros.python_warning.trim());
                    kit::gap(ui);
                }
                let rows = (ui.available_height() / ui.text_style_height(&egui::TextStyle::Monospace)).max(1.0) as usize;
                ui.add(egui::TextEdit::multiline(&mut self.macros.python_code).code_editor().desired_width(f32::INFINITY).desired_rows(rows));
            });
            d.footer_note("Needs Python with the polars package.", |ui| {
                copy = kit::main_button(ui, "Copy code", None);
                save = ui.button("Save as .py\u{2026}").clicked();
                close = ui.button("Close").clicked();
            });
        });
        if copy {
            ctx.copy_text(self.macros.python_code.clone());
            self.status_message = format!("Copied Python Polars code to clipboard!{}", self.macros.python_warning);
        }
        if save {
            if let Some(p) = crate::ui::save_dialog::choose_save_path(&crate::ui::save_dialog::SaveSpec::new("Python script (*.py)", "py", "micro_parquet_pipeline.py")) {
                self.status_message = match micro_parquet::whole_file::save(&p, &self.macros.python_code) {
                    Ok(()) => format!("Saved Python script to {:?}{}", p, self.macros.python_warning),
                    Err(e) => format!("Could not save Python script to {:?}: {}", p, e),
                };
            }
        }
        ModalOutcome { close: close || !open, step: None }
    }

    pub(crate) fn load_and_apply_macro_interactive(&mut self, into_new_tab: bool) {
        let macro_filter = format!("{} recipe (.{})", micro_parquet::edition::APP_NAME, micro_parquet::edition::LOG_EXT);
        let Some(path) = rfd::FileDialog::new()
            .set_directory(&self.paths.macros_dir)
            .add_filter(&macro_filter, micro_parquet::edition::ACCEPTED_LOG_EXTS)
            .pick_file()
        else {
            return;
        };

        match load_recipe_file(&path) {
            Ok(recipe) => {
                if !self.recipe_python_allowed(&recipe.name, &recipe.steps) {
                    return;
                }
                let Some(curr) = self.tabs.get(self.active_tab).cloned() else {
                    self.status_message =
                        "Open a source file first before replaying a macro.".to_string();
                    return;
                };

                if into_new_tab {
                    let id = self.create_tab_from_source_with(
                        format!("Macro: {}", recipe.name),
                        curr.source,
                        recipe.steps,
                        curr.col_formats,
                        None,
                    );
                    if !recipe.summary.is_empty() {
                        self.pending_summary.insert(id, recipe.summary.clone());
                    }
                } else {
                    let label = format!("Run macro '{}'", recipe.name);
                    self.edit_tab(self.active_tab, label, |tab| {
                        tab.summary.extend(recipe.summary.clone());
                        tab.steps.extend(recipe.steps);
                        if recipe.enforce_balance_control && recipe.control_column.is_some() {
                            tab.control_col = recipe.control_column;
                        }
                        true
                    });
                    self.refresh_active_tab(true);
                }
                self.status_message = format!("Loaded and executed macro '{}'.", recipe.name);
            }
            Err(e) => {
                self.status_message = format!("Failed to load macro: {}", e);
            }
        }
    }

    pub(crate) fn prepare_python_preview_for_active_tab(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return;
        };
        let (path, is_parq, cfg) = match &tab.source {
            TabSource::SingleFile {
                path,
                is_parquet,
                config,
            } => (path.clone(), *is_parquet, config.clone()),
            _ => (
                PathBuf::from("combined_or_joined_source.parquet"),
                true,
                IngestionConfig::default(),
            ),
        };
        // Masked columns anywhere in the source (also inside stacks and joins) refuse the export.
        if source_masks_pii(&tab.source) {
            let mut masked: Vec<String> = Vec::new();
            collect_masked_columns(&tab.source, &mut masked);
            self.status_message = python_pii_refusal(&masked);
            return;
        }
        self.macros.python_code = match generate_python_polars_code(
            &path,
            is_parq,
            &cfg,
            &tab.steps,
            tab.control_col.as_deref(),
        ) {
            Ok(py) => py,
            Err(e) => {
                self.status_message = format!("{:#}", e);
                return;
            }
        };
        let missing = python_untranslated_steps(&tab.steps);
        self.macros.python_warning = if missing.is_empty() {
            String::new()
        } else {
            format!(
                " \u{E4E0} WARNING: {} has no Python translation; the script raises NotImplementedError there.",
                missing.join(", ")
            )
        };
        if !self.macros.python_warning.is_empty() {
            self.status_message = format!("Python preview ready.{}", self.macros.python_warning);
        }
        self.active_tool = ActiveToolModal::PythonCodePreview;
    }

    /// The right panel: "Steps . N", "Column" and "Chart". It is as wide as its left edge was dragged
    /// to (from today's width up to half the window), and each tab scrolls when its content is
    /// taller than the panel (Phase 6 U2).
    pub(crate) fn render_right_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        self.ws.panel_toggle_rect = None;
        let view_has_panel = !self.tabs.is_empty() && !matches!(self.ws.view, micro_parquet::workspace::View::Model | micro_parquet::workspace::View::Dashboard) && self.active_tab_in_view() && self.side_panel_panel();
        if view_has_panel && !self.show_steps_sidebar && !self.visible_side_tabs().is_empty() {
            self.render_panel_show_arrow(ui);
        }
        if !view_has_panel || !self.side_panel_shown() {
            return;
        }
        // a tab switched off in View ▸ Side panel is not the one shown
        let visible = self.visible_side_tabs();
        if !visible.contains(&self.right_tab) {
            self.right_tab = visible[0];
        }
        let tk = *theme::tokens(self.dark_mode);
        let n_steps = self.tabs.get(self.active_tab).map(|t| t.steps.len()).unwrap_or(0);
        // v6 D3: in the new shell the Steps and Column tabs are the prototype's 290 px inspector; the SQL, Chart and Analytics
        // tabs need today's 316. A width the owner dragged to (kept in settings.json) wins over both.
        let min_w = if matches!(self.right_tab, RightTab::Steps | RightTab::Column) { theme::INSP_W } else { theme::RIGHT_PANEL_W };
        let max_w = (ctx.content_rect().width() * theme::RIGHT_PANEL_MAX_SHARE).max(min_w);
        // the width is ours (the panel is drawn at exactly this width): dragging the left edge sets it
        let width = if self.settings.right_panel_width.is_none() && !self.right_panel_dragging { min_w } else { self.right_panel_w.clamp(min_w, max_w) };
        self.right_panel_w = width;
        let mut grab: Option<egui::Response> = None;
        let out = egui::Panel::right("right_panel")
            .show_separator_line(false)
            .exact_size(theme::snap_px(ctx, width))
            .resizable(false)
            .frame(egui::Frame::NONE.fill(tk.surface))
            .show(ui, |ui| {
                theme::left_border(ui, tk.border);
                // v6 D6: the prototype's switch (`p-2 border-b`, `.pv-seg`), no hide button (the ribbon's Steps & Column hides it)
                let head_top = ui.cursor().top();
                if let Some(t) = self.side_switch6(ui, &visible, n_steps + 1) {
                    self.right_tab = t;
                }
                // the panel is on screen (read by the tests and the hint layout; the ribbon's Steps & Column hides it)
                self.ws.panel_toggle_rect = Some(egui::Rect::from_min_max(egui::pos2(ui.max_rect().left(), head_top), egui::pos2(ui.max_rect().right(), ui.cursor().top())));
                // the tab under the switch: it scrolls when it is taller than what is left
                let panel_h = ui.available_height();
                let tab = self.right_tab;
                // a bar that takes its own room: it never covers a button at the panel's right edge
                ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                theme::no_scroll_effects(&mut ui.spacing_mut().scroll);
                let area = egui::ScrollArea::vertical()
                    .id_salt(("right_panel_scroll", tab as u8))
                    .max_height(panel_h)
                    .auto_shrink([false, false])
                    // a click on a control must never scroll the panel (the wheel and the bar do)
                    .scroll_source(egui::scroll_area::ScrollSource { drag: egui::scroll_area::DragScroll::Never, ..Default::default() })
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| match tab {
                        RightTab::Steps => self.render_steps_tab(ui, panel_h),
                        RightTab::Column => self.render_column_tab(ui),
                        // U3: the studio is drawn once: while the chart dialog is open this tab points to it
                        RightTab::Chart if self.active_tool == ActiveToolModal::ChartBuilder => {
                            ui.add(egui::Label::new(egui::RichText::new("The chart is open in the Chart dialog.").color(theme::tokens(self.dark_mode).muted)).wrap());
                        }
                        RightTab::Chart => self.render_chart_tab(ui),
                        RightTab::Analytics => self.render_analytics_tab(ui),
                    });
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("right_panel_report"), RightPanelReport { scroll: area.inner_rect, tab }));
                // the left edge: drag to resize, double-click for today's width (added last, so it is on top)
                let panel = ui.max_rect();
                let strip = egui::Rect::from_min_max(panel.min, egui::pos2(panel.min.x + theme::RIGHT_PANEL_GRAB, panel.max.y));
                let r = ui.interact(strip, egui::Id::unique("right_panel_grab"), egui::Sense::click_and_drag());
                if r.hovered() || r.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    ui.painter().rect_filled(egui::Rect::from_min_max(panel.min, egui::pos2(panel.min.x + theme::LINE_THICK_W, panel.max.y)), 0.0, if r.dragged() { tk.accent } else { tk.border });
                }
                grab = Some(r);
            });
        let _ = out;
        if let Some(r) = grab {
            if r.double_clicked() {
                self.set_right_panel_width(None);
            } else if r.dragged() {
                if let Some(p) = r.interact_pointer_pos() {
                    let w = (ctx.content_rect().right() - p.x).clamp(min_w, max_w);
                    if (w - self.right_panel_w).abs() > 0.01 { // not a size: a change that is not rounding
                        self.right_panel_w = w;
                        ctx.request_repaint();
                    }
                }
                self.right_panel_dragging = true;
            } else if self.right_panel_dragging {
                // the drag ended: the width is kept in settings.json
                self.right_panel_dragging = false;
                let w = self.right_panel_w;
                let new = if w > min_w + 0.5 { Some(w) } else { None };
                if self.settings.right_panel_width != new {
                    self.settings.right_panel_width = new;
                    self.save_settings();
                }
            }
        }
    }

    /// While the side panel is hidden: a small arrow at the right edge of the page that brings it back at the width it had.
    fn render_panel_show_arrow(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let tk = *theme::tokens(self.dark_mode);
        let area = ui.available_rect_before_wrap();
        let size = egui::vec2(theme::SHOW_ARROW_W, theme::SHOW_ARROW_H);
        // U2: the panel now starts folded, so the arrow keeps a strip of its own: the page (its pager, the grid's last
        // column) ends left of it instead of under it. The strip is as wide as the button was drawn (egui's padding can make it
        // wider than asked).
        let width_id = egui::Id::unique("panel_show_arrow_w");
        let strip_w = ctx.data(|d| d.get_temp::<f32>(width_id)).unwrap_or(size.x).max(size.x);
        let pos = egui::pos2(area.right() - strip_w, area.top() + theme::SPACE_L);
        egui::Panel::right("panel_show_strip").exact_size(theme::snap_px(ctx, strip_w)).resizable(false).show_separator_line(false).frame(egui::Frame::NONE.fill(theme::active_tokens(self.dark_mode).bg)).show(ui, |_| {});
        let mut show = false;
        let mut rect = None;
        egui::Area::new(egui::Id::unique("panel_show_arrow")).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
            let b = ui
                .add_sized(size, egui::Button::new(egui::RichText::new(theme::ph::CARET_DOUBLE_LEFT).color(tk.ink2)).fill(tk.surface).stroke(egui::Stroke::new(1.0_f32, tk.border)).corner_radius(egui::epaint::CornerRadiusF32 { nw: theme::RADIUS_CONTROL, sw: theme::RADIUS_CONTROL, ne: 0.0, se: 0.0 }))
                .on_hover_text("Show the side panel");
            rect = Some(b.rect);
            show = b.clicked();
        });
        if let Some(r) = rect {
            ctx.data_mut(|d| d.insert_temp(width_id, r.width()));
        }
        self.ws.panel_toggle_rect = rect;
        if show {
            self.show_steps_sidebar = true;
            ctx.request_repaint();
        }
    }

    /// R6: the side panel is part of the Data panel and is shown nowhere else.
    pub(crate) fn side_panel_panel(&self) -> bool {
        self.shell6.active_panel == micro_parquet::shell6::Panel6::Data && self.ws.view == micro_parquet::workspace::View::Data
    }

    /// The side-panel tabs that are switched on, in order.
    pub(crate) fn visible_side_tabs(&self) -> Vec<RightTab> {
        RightTab::ALL
            .iter()
            .copied()
            .filter(|t| !self.settings.side_panel_hidden.iter().any(|n| n == t.name()))
            .collect()
    }

    /// The panel is drawn when it is on and at least one of its tabs is switched on.
    pub(crate) fn side_panel_shown(&self) -> bool {
        self.show_steps_sidebar && !self.visible_side_tabs().is_empty()
    }

    /// View ▸ Side panel ▸ the tab: saved in settings.json. Switching a tab on shows the panel and that tab.
    pub(crate) fn set_side_tab_visible(&mut self, tab: RightTab, on: bool) {
        self.settings.side_panel_hidden.retain(|n| n != tab.name());
        if !on {
            self.settings.side_panel_hidden.push(tab.name().to_string());
            if tab == RightTab::Chart {
                self.chart_popped = false;
            }
        } else {
            self.show_steps_sidebar = true;
            self.right_tab = tab;
            // R6: the side panel lives in the Data panel: showing one of its tabs goes there
            if !self.side_panel_panel() {
                self.activate_panel6(micro_parquet::shell6::Panel6::Data);
            }
        }
        self.save_settings();
    }

    /// Sets the width of the right panel (clamped to today's width and half the window); `None` is
    /// today's width. The panel takes it from the next frame.
    pub(crate) fn set_right_panel_width(&mut self, width: Option<f32>) {
        self.settings.right_panel_width = width.map(|w| w.max(theme::RIGHT_PANEL_W)).filter(|w| *w > theme::RIGHT_PANEL_W + 0.5);
        self.right_panel_w = self.settings.right_panel_width.unwrap_or(theme::RIGHT_PANEL_W);
        self.right_panel_dragging = false;
        self.save_settings();
    }

    /// Applies a change to the active tab's steps (recorded for undo) and refreshes the view.
    /// `f` returns `None` when it changed nothing, or the step to select afterwards.
    pub(crate) fn edit_steps(&mut self, status: &str, f: impl FnOnce(&mut Vec<TransformStep>) -> Option<Option<usize>>) {
        let idx = self.active_tab;
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let (id, before) = (tab.id, tab.snapshot());
        let Some(sel) = f(&mut tab.steps) else {
            return;
        };
        tab.viewport_offset = 0;
        self.apply(crate::ui::change::Change::tab(id, before, status.trim_end_matches('.')));
        self.selected_step = sel;
        self.confirm_delete_step = None;
        self.status_message = status.to_string();
        self.refresh_tab_at(idx, false, Some(status.to_string()));
    }

    pub(crate) fn undo_steps(&mut self) {
        let idx = self.active_tab;
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let current = tab.snapshot();
        match tab.history.undo(current) {
            Some((label, state)) => {
                // Steps, control column, summary choices and formats go back together.
                let ctrl_changed = tab.restore(state);
                tab.summary_cells.clear();
                tab.viewport_offset = 0;
                self.selected_step = None;
                self.status_message = "Undone.".to_string();
                self.log_undo(micro_parquet::shell6::Panel6::Data, &label, false);
                self.refresh_tab_at(idx, ctrl_changed, Some("Undone.".to_string()));
                self.init_tool_defaults_from_active_tab();
            }
            None => self.status_message = "Nothing to undo.".to_string(),
        }
    }

    pub(crate) fn redo_steps(&mut self) {
        let idx = self.active_tab;
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let current = tab.snapshot();
        match tab.history.redo(current) {
            Some((label, state)) => {
                // Steps, control column, summary choices and formats go back together.
                let ctrl_changed = tab.restore(state);
                tab.summary_cells.clear();
                tab.viewport_offset = 0;
                self.selected_step = None;
                self.status_message = "Redone.".to_string();
                self.log_undo(micro_parquet::shell6::Panel6::Data, &label, true);
                self.refresh_tab_at(idx, ctrl_changed, Some("Redone.".to_string()));
                self.init_tool_defaults_from_active_tab();
            }
            None => self.status_message = "Nothing to redo.".to_string(),
        }
    }

    /// R9: Ctrl+Z outside Data: the last change to the shelves, the measures, the report or the dashboard (a tile moved, added or
    /// removed, a page, a filter). The dashboard is held by the app, so its state goes in and out of the undo step here.
    pub(crate) fn undo_across_panels(&mut self) {
        if self.shell6.mode.is_read_only() {
            self.status_message = "Viewer mode is read-only. Switch to Author mode to edit.".to_string();
            return;
        }
        self.apply_pending_changes();
        let mut cur = self.shell6.capture_undo_snapshot();
        cur.dashboard = Some(self.project.dashboard.clone());
        cur.measures = Some((self.project.model.formula_measures.clone(), self.project.model.measure_meta.clone()));
        cur.model = Some(self.model_undo_state());
        cur.visuals = Some(self.visual_specs());
        cur.extended = Some(self.project.extended_charts.clone());
        cur.slides = Some(self.shell6.slides.clone());
        match self.shell6.undo_stack.undo(cur) {
            Some((lbl, prev)) => {
                self.apply_cross_panel_snapshot(prev);
                self.log_undo(self.shell6.active_panel, &lbl, false);
                self.status_message = format!("Undid: {lbl}.");
            }
            None => self.status_message = "Nothing to undo.".to_string(),
        }
    }

    /// R9: Ctrl+Y outside Data (see `undo_across_panels`).
    pub(crate) fn redo_across_panels(&mut self) {
        if self.shell6.mode.is_read_only() {
            self.status_message = "Viewer mode is read-only. Switch to Author mode to edit.".to_string();
            return;
        }
        self.apply_pending_changes();
        let mut cur = self.shell6.capture_undo_snapshot();
        cur.dashboard = Some(self.project.dashboard.clone());
        cur.measures = Some((self.project.model.formula_measures.clone(), self.project.model.measure_meta.clone()));
        cur.model = Some(self.model_undo_state());
        cur.visuals = Some(self.visual_specs());
        cur.extended = Some(self.project.extended_charts.clone());
        cur.slides = Some(self.shell6.slides.clone());
        match self.shell6.undo_stack.redo(cur) {
            Some((lbl, next)) => {
                self.apply_cross_panel_snapshot(next);
                self.log_undo(self.shell6.active_panel, &lbl, true);
                self.status_message = format!("Redid: {lbl}.");
            }
            None => self.status_message = "Nothing to redo.".to_string(),
        }
    }

    fn apply_cross_panel_snapshot(&mut self, snap: crate::ui::shell6::Shell6UndoSnapshot) {
        if let Some(dash) = snap.dashboard.clone() {
            if dash != self.project.dashboard {
                self.project.dashboard = dash;
                self.project.dirty = true;
                self.dashboard_ui.selected = None;
                self.dashboard_ui.drag = None;
                self.dashboard_ui.undo_open = None;
                let pages = self.project.dashboard.as_ref().map_or(0, |d| d.pages.len());
                self.dashboard_ui.page = self.dashboard_ui.page.min(pages.saturating_sub(1));
            }
        }
        if let Some((formulas, meta)) = snap.measures.clone() {
            if formulas != self.project.model.formula_measures || meta != self.project.model.measure_meta {
                self.project.model.formula_measures = formulas;
                self.project.model.measure_meta = meta;
                self.project.dirty = true;
            }
        }
        if let Some(m) = snap.model.clone() {
            self.restore_model_undo_state(m);
        }
        if let Some(v) = snap.visuals.clone() {
            self.restore_visual_specs(v);
        }
        if let Some(x) = snap.extended.clone().filter(|x| *x != self.project.extended_charts) {
            self.project.extended_charts = x;
            self.project.dirty = true;
        }
        if let Some(b) = snap.slides.clone().filter(|b| *b != self.shell6.slides) {
            self.shell6.slides = b;
            self.shell6.slides_page.restored();
            self.project.dirty = true;
        }
        self.shell6.restore_undo_snapshot(snap);
    }

    /// Ctrl+Z undoes and Ctrl+Y (or Ctrl+Shift+Z) redoes changes across panels (using
    /// the pages undo stack on Measures/Visuals/Report/Model/Home panels, and tab step history on Data),
    /// unless the keyboard is busy in a text box or the app is in read-only Viewer mode.
    pub(crate) fn handle_step_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (redo, undo) = ctx.input_mut(|i| {
            let redo = i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z)
                || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y);
            let undo = !redo && i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z);
            (redo, undo)
        });
        if !redo && !undo {
            return;
        }
        self.undo_or_redo(redo);
    }

    /// Whether Undo goes to the pages' stack (outside Data, or with no tab) rather than the active tab's steps.
    fn undo_is_across_panels(&self) -> bool {
        self.shell6.active_panel != micro_parquet::shell6::Panel6::Data || self.tabs.is_empty()
    }

    /// v6 S1: Undo (or Redo) the last change on this page, from Ctrl+Z / Ctrl+Y or the top bar's buttons.
    pub(crate) fn undo_or_redo(&mut self, redo: bool) {
        if self.shell6.mode.is_read_only() {
            self.status_message = "Viewer mode is read-only. Switch to Author mode to edit.".to_string();
            return;
        }
        match (self.undo_is_across_panels(), redo) {
            (true, true) => self.redo_across_panels(),
            (true, false) => self.undo_across_panels(),
            (false, true) => self.redo_steps(),
            (false, false) => self.undo_steps(),
        }
    }

    /// v6 S1: whether the top bar's Undo (or Redo) has something to do on this page.
    pub(crate) fn can_undo_or_redo(&self, redo: bool) -> bool {
        if self.shell6.mode.is_read_only() {
            return false;
        }
        if self.undo_is_across_panels() {
            // a change screen code proposed this frame is applied before the undo
            let stack = &self.shell6.undo_stack;
            return if redo { stack.can_redo() } else { stack.can_undo() || !self.shell6.proposed.is_empty() };
        }
        self.tabs.get(self.active_tab).is_some_and(|t| if redo { t.history.can_redo() } else { t.history.can_undo() })
    }

    /// Opens the editor for step `i`, prefilled (its tool modal, the filter or the sort editor).
    pub(crate) fn edit_step_dialog(&mut self, i: usize) {
        if !self.open_step_editor(i) {
            self.status_message = "This step has no window of its own. Change it with Edit Full Pipeline Script, under the steps.".to_string();
        }
    }

    fn render_steps_tab(&mut self, ui: &mut egui::Ui, panel_h: f32) {
        let tk = *theme::tokens(self.dark_mode);
        // a chart tab has no steps of its own: they are the source tab's (Phase 8 W5)
        if let Some(note) = self.chart_tab_steps_note() {
            egui::Frame::NONE.inner_margin(theme::MARGIN_PANEL_STEPS).show(ui, |ui| {
                ui.label(theme::bold("Source").color(tk.ink));
                ui.add(egui::Label::new(egui::RichText::new(note).color(tk.muted)).wrap());
            });
            return;
        }
        // the model's Calendar is made by the model (Phase 9 M2)
        if let Some(note) = self.calendar_tab_note() {
            egui::Frame::NONE.inner_margin(theme::MARGIN_PANEL_STEPS).show(ui, |ui| {
                ui.label(theme::bold("Calendar").color(tk.ink));
                ui.add(egui::Label::new(egui::RichText::new(note).color(tk.muted)).wrap());
            });
            return;
        }
        // v6 D6: the prototype's numbered cards
        let ctx = ui.ctx().clone();
        self.render_step_cards6(ui, panel_h, &ctx);
    }
}

/// The tabs of the right panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RightTab {
    Steps,
    Column,
    Chart,
    Analytics,
}

impl RightTab {
    pub const ALL: [RightTab; 4] = [RightTab::Steps, RightTab::Column, RightTab::Chart, RightTab::Analytics];

    /// The name the View menu and settings.json use.
    pub fn name(self) -> &'static str {
        match self {
            RightTab::Steps => "Steps",
            RightTab::Column => "Column",
            RightTab::Chart => "Chart",
            RightTab::Analytics => "Analytics",
        }
    }
}
