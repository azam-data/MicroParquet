//! Screen module `steps` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;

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

/// What the head of one row of the steps list shows.
pub(crate) struct StepRowSpec<'a> {
    pub title: &'a str,
    pub struck: bool,
    pub title_color: egui::Color32,
    /// A status word ("Off", "Error", "Not run") and its colour.
    pub tag: Option<(&'a str, egui::Color32)>,
    /// The row count ("1,234,567", or "…" while it is being counted).
    pub count: &'a str,
    pub detail: &'a str,
    pub detail_color: egui::Color32,
}

/// Where the parts of a step row were drawn.
/// Read only by the screen tests (R17: kept out of the zero-warnings count without hiding anything else).
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug)]
pub struct StepRowRects {
    pub title: egui::Rect,
    /// The tag, where it was drawn.
    pub tag: Option<egui::Rect>,
    /// The tag is on the title line (it fits there); otherwise it starts the detail line.
    pub tag_on_title: bool,
    pub count: egui::Rect,
    pub detail: egui::Rect,
    /// The title and the detail line were cut with "…".
    pub title_cut: bool,
    pub detail_cut: bool,
}

/// The steps panel as drawn in the last frame.
/// Read only by the screen tests (R17: kept out of the zero-warnings count without hiding anything else).
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug)]
pub struct StepsReport {
    /// What the panel leaves inside its margins: nothing may reach past its right edge.
    pub inner: egui::Rect,
    pub rows: Vec<StepRowRects>,
    pub cards: Vec<egui::Rect>,
    /// The button rows of the selected step.
    pub buttons: Vec<egui::Rect>,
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
    ctx.data(|d| d.get_temp::<RightPanelReport>(egui::Id::new("right_panel_report")))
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
    ctx.data(|d| d.get_temp::<InspectorReport>(egui::Id::new("inspector_report")))
}

#[cfg(test)]
pub fn steps_report(ctx: &egui::Context) -> Option<StepsReport> {
    ctx.data(|d| d.get_temp::<StepsReport>(egui::Id::new("steps_report")))
}

/// The title line (title, status tag, row count) and the detail line of a step row. The count
/// is at the right edge. The tag is on the title line only if title, tag and count all fit; if
/// not, it moves to the front of the detail line. A title or detail that is still too long ends
/// in "…" and shows its whole text on hover. Nothing passes the width `ui` has.
pub(crate) fn step_row_head(ui: &mut egui::Ui, s: &StepRowSpec) -> StepRowRects {
    let tk = *theme::tokens(ui.visuals().dark_mode);
    let w = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let width_of = |ui: &egui::Ui, rt: egui::RichText| {
        egui::WidgetText::from(rt).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body).size().x
    };
    let mut title_rt = theme::bold(s.title).color(s.title_color);
    if s.struck {
        title_rt = title_rt.strikethrough();
    }
    let count_rt = theme::mono(s.count).size(theme::TEXT_COUNT).color(tk.muted);
    let tag_rt = s.tag.map(|(t, c)| theme::semibold(t).size(theme::TEXT_SMALL).color(c));
    let (title_w, count_w) = (width_of(ui, title_rt.clone()), width_of(ui, count_rt.clone()));
    let tag_w = tag_rt.as_ref().map_or(0.0, |t| width_of(ui, t.clone()));
    let tag_on_title = tag_rt.is_some() && title_w + gap + tag_w + gap + count_w <= w;
    let title_max = (w - count_w - gap - if tag_on_title { tag_w + gap } else { 0.0 }).max(0.0);
    let mut rects = StepRowRects {
        title: egui::Rect::NOTHING,
        tag: None,
        tag_on_title,
        count: egui::Rect::NOTHING,
        detail: egui::Rect::NOTHING,
        title_cut: title_w > title_max + 0.5,
        detail_cut: false,
    };
    ui.horizontal(|ui| {
        let r = ui
            .scope(|ui| {
                ui.set_max_width(title_max);
                ui.add(egui::Label::new(title_rt).truncate())
            })
            .inner;
        rects.title = if rects.title_cut { r.clone().on_hover_text(s.title).rect } else { r.rect };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            rects.count = ui.label(count_rt).rect;
            if let (true, Some(t)) = (tag_on_title, tag_rt.clone()) {
                rects.tag = Some(ui.label(t).rect);
            }
        });
    });
    if !s.detail.is_empty() || (tag_rt.is_some() && !tag_on_title) {
        let detail_rt = egui::RichText::new(s.detail).size(theme::TEXT_SMALL).color(s.detail_color);
        ui.horizontal(|ui| {
            if let (false, Some(t)) = (tag_on_title, tag_rt) {
                rects.tag = Some(ui.label(t).rect);
            }
            let (avail, dw) = (ui.available_width(), width_of(ui, detail_rt.clone()));
            let r = ui.add(egui::Label::new(detail_rt).truncate());
            rects.detail_cut = dw > avail + 0.5;
            rects.detail = if rects.detail_cut { r.on_hover_text(s.detail).rect } else { r.rect };
        });
    }
    rects
}

impl MicroParquetApp {
    #[allow(unused_variables)]
    pub(crate) fn render_save_macro_modal(&mut self, ctx: &egui::Context, avail_cols: Vec<String>) -> ModalOutcome {
        let mut close_modal = false;
        let step_to_apply: Option<(TransformStep, bool)> = None;
        theme::modal("\u{E248} Save Portable Macro Recipe (.mpq.json)")
            .collapsible(false)
            .show(ctx, |d| {
                d.body(|ui| {
                    ui.horizontal(|ui| {
                        ui.label("Macro Name:");
                        ui.text_edit_singleline(&mut self.macros.name);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Description:");
                        ui.text_edit_singleline(&mut self.macros.desc);
                    });
                    ui.checkbox(
                        &mut self.macros.enforce_ctrl,
                        "Enforce Control Column Reconciliation Check during replay",
                    );
                    ui.checkbox(
                        &mut self.macros.include_schema,
                        "Embed CSV Ingestion Schema Rules inside Macro",
                    );
                });
                d.footer(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("\u{E248} Save .mpq.json File...").clicked() {
                            if let Some(tab) = self.tabs.get(self.active_tab) {
                                let opt_schema = if self.macros.include_schema {
                                    match &tab.source {
                                        TabSource::SingleFile { config, .. } => {
                                            Some(config.clone())
                                        }
                                        _ => None,
                                    }
                                } else {
                                    None
                                };
                                let recipe = MacroRecipe {
                                    name: self.macros.name.clone(),
                                    description: self.macros.desc.clone(),
                                    created_at: chrono::Local::now()
                                        .format("%Y-%m-%d %H:%M")
                                        .to_string(),
                                    enforce_balance_control: self.macros.enforce_ctrl,
                                    control_column: tab.control_col.clone(),
                                    optional_ingestion_schema: opt_schema,
                                    steps: tab.steps.clone(),
                                    summary: tab.summary.clone(),
                                };
                                let macro_filter = format!("{} Macro (*.mpq.json)", micro_parquet::edition::APP_NAME);
                                if let Some(save_path) = crate::ui::save_dialog::choose_save_path(
                                    &crate::ui::save_dialog::SaveSpec::new(&macro_filter, "mpq.json", micro_parquet::paths::default_export_file_name(&self.macros.name, "mpq.json")).in_dir(&self.paths.macros_dir),
                                ) {
                                    match save_macro_to_file(&recipe, &save_path) {
                                        Ok(_) => {
                                            self.status_message =
                                                format!("Saved macro to {:?}", save_path);
                                        }
                                        Err(e) => {
                                            self.status_message =
                                                format!("Failed to save macro: {}", e);
                                        }
                                    }
                                }
                            }
                            close_modal = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close_modal = true;
                        }
                    });
                });
            });
        ModalOutcome { close: close_modal, step: step_to_apply }
    }

    #[allow(unused_variables)]
    pub(crate) fn render_python_preview_modal(&mut self, ctx: &egui::Context, avail_cols: Vec<String>) -> ModalOutcome {
        let mut close_modal = false;
        let step_to_apply: Option<(TransformStep, bool)> = None;
        theme::modal("\u{EB2C} Export GUI Pipeline as Python Polars Jupyter Code")
            .collapsible(false)
            .default_width(theme::DIALOG_W_PYTHON)
            .show(ctx, |d| {
                d.body(|ui| {
                    egui::ScrollArea::vertical()
                        .max_height(theme::PYTHON_PREVIEW_MAX_H)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut self.macros.python_code)
                                    .code_editor()
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(18),
                            );
                        });
                });
                d.footer(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("\u{E198} Copy Python Code to Clipboard").clicked() {
                            ctx.copy_text(self.macros.python_code.clone());
                            self.status_message = format!(
                                "Copied Python Polars code to clipboard!{}",
                                self.macros.python_warning
                            );
                        }
                        if ui.button("\u{E248} Save as .py Script...").clicked() {
                            if let Some(p) = crate::ui::save_dialog::choose_save_path(&crate::ui::save_dialog::SaveSpec::new("Python script (*.py)", "py", "micro_parquet_pipeline.py")) {
                                self.status_message =
                                    match std::fs::write(&p, &self.macros.python_code) {
                                        Ok(()) => format!(
                                            "Saved Python script to {:?}{}",
                                            p, self.macros.python_warning
                                        ),
                                        Err(e) => format!(
                                            "Could not save Python script to {:?}: {}",
                                            p, e
                                        ),
                                    };
                            }
                        }
                        if ui.button("Close").clicked() {
                            close_modal = true;
                        }
                    });
                });
            });
        ModalOutcome { close: close_modal, step: step_to_apply }
    }

    pub(crate) fn load_and_apply_macro_interactive(&mut self, into_new_tab: bool) {
        let macro_filter = format!("{} Macro (.mpq.json)", micro_parquet::edition::APP_NAME);
        let Some(path) = rfd::FileDialog::new()
            .set_directory(&self.paths.macros_dir)
            .add_filter(&macro_filter, &["json"])
            .pick_file()
        else {
            return;
        };

        match load_macro_from_file(&path) {
            Ok(recipe) => {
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

    /// The right panel: "Steps . N", "Column" and "SQL". It is as wide as its left edge was dragged
    /// to (from today's width up to half the window), and each tab scrolls when its content is
    /// taller than the panel (Phase 6 U2).
    pub(crate) fn render_right_panel(&mut self, ctx: &egui::Context) {
        self.ws.panel_toggle_rect = None;
        let view_has_panel = !self.tabs.is_empty() && !matches!(self.ws.view, micro_parquet::workspace::View::Model | micro_parquet::workspace::View::Dashboard) && self.active_tab_in_view() && self.side_panel_panel();
        if view_has_panel && !self.show_steps_sidebar && !self.visible_side_tabs().is_empty() {
            self.render_panel_show_arrow(ctx);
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
        let max_w = (ctx.screen_rect().width() * theme::RIGHT_PANEL_MAX_SHARE).max(theme::RIGHT_PANEL_W);
        // the width is ours (the panel is drawn at exactly this width): dragging the left edge sets it
        let width = self.right_panel_w.clamp(theme::RIGHT_PANEL_W, max_w);
        self.right_panel_w = width;
        let mut grab: Option<egui::Response> = None;
        let mut hide_panel = false;
        let out = egui::SidePanel::right("right_panel")
            .exact_width(width)
            .resizable(false)
            .frame(egui::Frame::none().fill(tk.surface))
            .show(ctx, |ui| {
                theme::left_border(ui, tk.border);
                // a thin row with the button that hides the panel, so the tabs below keep their whole width
                let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::PANEL_HEAD_H), egui::Sense::hover());
                let hide_rect = egui::Rect::from_min_size(egui::pos2(row.right() - theme::PANEL_HEAD_H - theme::SPACE_S, row.top()), egui::Vec2::splat(theme::PANEL_HEAD_H));
                let hide = ui.interact(hide_rect, egui::Id::new("side_panel_hide"), egui::Sense::click()).on_hover_text("Hide the side panel. The page widens to the right edge.");
                if hide.hovered() {
                    ui.painter().rect_filled(hide_rect, theme::RADIUS_CONTROL, tk.grid);
                }
                ui.painter().text(hide_rect.center(), egui::Align2::CENTER_CENTER, theme::ph::CARET_DOUBLE_RIGHT, egui::FontId::proportional(theme::TEXT_BASE), tk.ink2);
                self.ws.panel_toggle_rect = Some(hide_rect);
                if hide.clicked() {
                    hide_panel = true;
                }
                egui::Frame::none()
                    .fill(tk.grid)
                    .rounding(egui::Rounding::same(theme::RADIUS_PANEL))
                    .inner_margin(theme::MARGIN_SEGMENTED)
                    .outer_margin(theme::MARGIN_SEGMENTED_OUTER)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = theme::SPACE_XS;
                            let labels: Vec<(RightTab, String)> = visible.iter().map(|t| (*t, if *t == RightTab::Steps { format!("Steps \u{b7} {}", n_steps) } else { t.name().to_string() })).collect();
                            let room = ui.available_width() - (visible.len() as f32 - 1.0) * theme::SPACE_XS;
                            let even = room / visible.len() as f32;
                            // R6: the new shell's panel has five tabs (Analytics too): each is as wide as its name, and the room
                            // left is shared; the Classic layout keeps equal tabs
                            let text_w: Vec<f32> = labels
                                .iter()
                                .map(|(_, l)| egui::WidgetText::from(theme::semibold(l.clone())).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body).size().x + 2.0 * theme::SIDE_TAB_PAD_X)
                                .collect();
                            let spare = (room - text_w.iter().sum::<f32>()).max(0.0) / visible.len() as f32;
                            let widths: Vec<f32> = if self.use_shell6_rail { text_w.iter().map(|w| w + spare).collect() } else { vec![even; visible.len()] };
                            if self.use_shell6_rail {
                                ui.spacing_mut().button_padding.x = theme::SIDE_TAB_PAD_X;
                            }
                            for (i, (tab, label)) in labels.into_iter().enumerate() {
                                let w = widths.get(i).copied().unwrap_or(even);
                                let on = self.right_tab == tab;
                                let text = theme::semibold(label).color(if on { tk.ink } else { tk.muted });
                                let btn = egui::Button::new(text)
                                    .fill(if on { tk.surface } else { egui::Color32::TRANSPARENT })
                                    .stroke(egui::Stroke::NONE)
                                    .rounding(egui::Rounding::same(theme::RADIUS_CONTROL));
                                if ui.add_sized([w, theme::SEGMENT_BTN_H], btn).clicked() {
                                    self.right_tab = tab;
                                }
                            }
                        });
                    });
                // the tab under the switch: it scrolls when it is taller than what is left
                let panel_h = ui.available_height();
                let tab = self.right_tab;
                // a bar that takes its own room: it never covers a button at the panel's right edge
                ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                let area = egui::ScrollArea::vertical()
                    .id_salt(("right_panel_scroll", tab as u8))
                    .max_height(panel_h)
                    .auto_shrink([false, false])
                    // a click on a control must never scroll the panel (the wheel and the bar do)
                    .drag_to_scroll(false)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| match tab {
                        RightTab::Steps => self.render_steps_tab(ui, panel_h),
                        RightTab::Column => self.render_column_tab(ui),
                        RightTab::Sql => self.render_sql_tab(ui, panel_h),
                        // U3: the studio is drawn once: while the chart dialog is open this tab points to it
                        RightTab::Chart if self.active_tool == ActiveToolModal::ChartBuilder => {
                            ui.add(egui::Label::new(egui::RichText::new("The chart is open in the Chart dialog.").color(theme::tokens(self.dark_mode).muted)).wrap());
                        }
                        RightTab::Chart => self.render_chart_tab(ui),
                        RightTab::Analytics => self.render_analytics_tab(ui),
                    });
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("right_panel_report"), RightPanelReport { scroll: area.inner_rect, tab }));
                // the left edge: drag to resize, double-click for today's width (added last, so it is on top)
                let panel = ui.max_rect();
                let strip = egui::Rect::from_min_max(panel.min, egui::pos2(panel.min.x + theme::RIGHT_PANEL_GRAB, panel.max.y));
                let r = ui.interact(strip, egui::Id::new("right_panel_grab"), egui::Sense::click_and_drag());
                if r.hovered() || r.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    ui.painter().rect_filled(egui::Rect::from_min_max(panel.min, egui::pos2(panel.min.x + theme::LINE_THICK_W, panel.max.y)), 0.0, if r.dragged() { tk.accent } else { tk.border });
                }
                grab = Some(r);
            });
        let _ = out;
        if hide_panel {
            self.show_steps_sidebar = false;
            ctx.request_repaint();
        }
        if let Some(r) = grab {
            if r.double_clicked() {
                self.set_right_panel_width(None);
            } else if r.dragged() {
                if let Some(p) = r.interact_pointer_pos() {
                    let w = (ctx.screen_rect().right() - p.x).clamp(theme::RIGHT_PANEL_W, max_w);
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
                let new = if w > theme::RIGHT_PANEL_W + 0.5 { Some(w) } else { None };
                if self.settings.right_panel_width != new {
                    self.settings.right_panel_width = new;
                    self.save_settings();
                }
            }
        }
    }

    /// While the side panel is hidden: a small arrow at the right edge of the page that brings it back at the width it had.
    fn render_panel_show_arrow(&mut self, ctx: &egui::Context) {
        let tk = *theme::tokens(self.dark_mode);
        let area = ctx.available_rect();
        let size = egui::vec2(theme::SHOW_ARROW_W, theme::SHOW_ARROW_H);
        // U2: the panel now starts folded, so the arrow keeps a strip of its own: the page (its pager, the grid's last
        // column) ends left of it instead of under it. The strip is as wide as the button was drawn (egui's padding can make it
        // wider than asked).
        let width_id = egui::Id::new("panel_show_arrow_w");
        let strip_w = ctx.data(|d| d.get_temp::<f32>(width_id)).unwrap_or(size.x).max(size.x);
        let pos = egui::pos2(area.right() - strip_w, area.top() + theme::SPACE_L);
        egui::SidePanel::right("panel_show_strip").exact_width(strip_w).resizable(false).show_separator_line(false).frame(egui::Frame::none()).show(ctx, |_| {});
        let mut show = false;
        let mut rect = None;
        egui::Area::new(egui::Id::new("panel_show_arrow")).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
            let b = ui
                .add_sized(size, egui::Button::new(egui::RichText::new(theme::ph::CARET_DOUBLE_LEFT).color(tk.ink2)).fill(tk.surface).stroke(egui::Stroke::new(1.0_f32, tk.border)).rounding(egui::Rounding { nw: theme::RADIUS_CONTROL, sw: theme::RADIUS_CONTROL, ne: 0.0, se: 0.0 }))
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

    /// R6: the side panel is part of the Data panel and is shown nowhere else (the Classic layout keeps it in Data and Report).
    pub(crate) fn side_panel_panel(&self) -> bool {
        !self.use_shell6_rail || (self.shell6.active_panel == micro_parquet::shell6::Panel6::Data && self.ws.view == micro_parquet::workspace::View::Data)
    }

    /// The side-panel tabs that are switched on, in order. In the new shell the panel is in Data only, so it has all of
    /// its tabs there (Analytics too).
    pub(crate) fn visible_side_tabs(&self) -> Vec<RightTab> {
        RightTab::ALL
            .iter()
            .copied()
            .filter(|t| (self.use_shell6_rail || t.in_view(self.ws.view)) && !self.settings.side_panel_hidden.iter().any(|n| n == t.name()))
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
    fn edit_steps(&mut self, status: &str, f: impl FnOnce(&mut Vec<TransformStep>) -> Option<Option<usize>>) {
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
        self.shell6.restore_undo_snapshot(snap);
    }

    /// Ctrl+Z undoes and Ctrl+Y (or Ctrl+Shift+Z) redoes changes across panels (using
    /// the pages undo stack on Measures/Visuals/Report/Model/Home panels, and tab step history on Data),
    /// unless the keyboard is busy in a text box or the app is in read-only Viewer mode.
    pub(crate) fn handle_step_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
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
        (self.use_shell6_rail && self.shell6.active_panel != micro_parquet::shell6::Panel6::Data) || self.tabs.is_empty()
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
    fn edit_step_dialog(&mut self, i: usize) {
        if !self.open_step_editor(i) {
            self.status_message = "This step has no editor (Set to Number, SQL): delete it and add it again.".to_string();
        }
    }

    fn render_steps_tab(&mut self, ui: &mut egui::Ui, panel_h: f32) {
        let tk = *theme::tokens(self.dark_mode);
        // a chart tab has no steps of its own: they are the source tab's (Phase 8 W5)
        if let Some(note) = self.chart_tab_steps_note() {
            egui::Frame::none().inner_margin(theme::MARGIN_PANEL_STEPS).show(ui, |ui| {
                ui.label(theme::bold("Source").color(tk.ink));
                ui.add(egui::Label::new(egui::RichText::new(note).color(tk.muted)).wrap());
            });
            return;
        }
        // the model's Calendar is made by the model (Phase 9 M2)
        if let Some(note) = self.calendar_tab_note() {
            egui::Frame::none().inner_margin(theme::MARGIN_PANEL_STEPS).show(ui, |ui| {
                ui.label(theme::bold("Calendar").color(tk.ink));
                ui.add(egui::Label::new(egui::RichText::new(note).color(tk.muted)).wrap());
            });
            return;
        }
        let mut open_schema = false;
        let mut select: Option<usize> = None;
        let mut do_edit: Option<usize> = None;
        let mut do_up: Option<usize> = None;
        let mut do_down: Option<usize> = None;
        let mut do_skip: Option<usize> = None;
        let mut do_dup: Option<usize> = None;
        let mut ask_delete: Option<usize> = None;
        let mut do_delete: Option<usize> = None;
        let mut cancel_delete = false;
        let mut insert_tool: Option<ActiveToolModal> = None;
        let mut insert_filter = false;
        let selected = self.selected_step;
        let confirm = self.confirm_delete_step;
        let mut row_rects: Vec<StepRowRects> = Vec::new();
        let mut card_rects: Vec<egui::Rect> = Vec::new();
        let mut button_rects: Vec<egui::Rect> = Vec::new();
        let mut named_buttons: Vec<(String, egui::Rect)> = Vec::new();
        let mut inner_rect = egui::Rect::NOTHING;
        egui::Frame::none().inner_margin(theme::MARGIN_PANEL_STEPS).show(ui, |ui| {
            inner_rect = ui.available_rect_before_wrap();
            let Some(tab) = self.tabs.get(self.active_tab) else {
                return;
            };
            let count_text = |c: Option<Option<usize>>| match c.flatten() {
                Some(n) => format_with_commas(n as f64, 0),
                None => "\u{2026}".to_string(),
            };
            // Source
            ui.horizontal(|ui| {
                ui.label(theme::bold("Source").color(tk.ink));
                if matches!(tab.source, TabSource::SingleFile { .. })
                    && ui
                        .small_button("\u{E434} Schema")
                        .on_hover_text("Schema & Ingestion: column types, Dr/Cr sign and parse failures")
                        .clicked()
                {
                    open_schema = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(theme::mono(count_text(tab.step_counts.first().copied())).size(theme::TEXT_COUNT).color(tk.muted));
                });
            });
            let list_height = (panel_h - theme::MARGIN_PANEL_STEPS.sum().y - theme::STEPS_FOOTER_RESERVE - ui.min_rect().height()).max(theme::STEPS_LIST_MIN_H);
            egui::ScrollArea::vertical().max_height(list_height).show(ui, |ui| {
                for (i, step) in tab.steps.iter().enumerate() {
                    let is_sel = selected == Some(i);
                    let issue = tab.issues.iter().find(|x| x.index == i);
                    let skipped = step.is_skipped();
                    let unavailable = step.is_unavailable();
                    let beyond = tab.issues.first().is_some_and(|f| i > f.index);
                    let title_color = if issue.is_some() {
                        tk.danger
                    } else if skipped || beyond || unavailable {
                        tk.muted
                    } else {
                        tk.ink
                    };
                    let out = ui.horizontal_top(|ui| {
                        ui.add_space(theme::STEP_LIST_INDENT);
                        let card = egui::Frame::none()
                            .fill(if is_sel { tk.accent_soft } else { egui::Color32::TRANSPARENT })
                            .rounding(egui::Rounding::same(theme::RADIUS_PANEL))
                            .inner_margin(theme::MARGIN_STEP_ROW)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                // (the card sits in a left-to-right row: its lines stack in their own column)
                                ui.vertical(|ui| {
                                let tag = if issue.is_some() {
                                    Some(("Error", tk.danger))
                                } else if skipped {
                                    Some(("Off", tk.muted))
                                } else if unavailable {
                                    Some(("Banking", tk.muted))
                                } else if beyond {
                                    Some(("Not run", tk.muted))
                                } else {
                                    None
                                };
                                let c = if beyond { None } else { tab.step_counts.get(i + 1).copied() };
                                let detail = if let TransformStep::Unavailable { kind, .. } = step.inner() {
                                    format!("Unavailable step (needs the Banking add-on): {}", kind)
                                } else {
                                    step.short_label()
                                };
                                let spec = StepRowSpec {
                                    title: step.title(),
                                    struck: skipped,
                                    title_color,
                                    tag,
                                    count: &count_text(c),
                                    detail: &detail,
                                    detail_color: if issue.is_some() { tk.danger } else { tk.muted },
                                };
                                row_rects.push(step_row_head(ui, &spec));
                                if let Some(x) = issue {
                                    ui.label(egui::RichText::new(&x.reason).size(theme::TEXT_SMALL).color(tk.danger));
                                } else if beyond {
                                    ui.label(
                                        egui::RichText::new("Not run: an earlier step is broken.")
                                            .size(theme::TEXT_SMALL)
                                            .color(tk.muted),
                                    );
                                }
                                if is_sel {
                                    ui.add_space(theme::SPACE_XS);
                                    // one row of small icon buttons, delete at the right end; each has a tooltip
                                    let buttons = ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = theme::SPACE_XS;
                                        ui.spacing_mut().interact_size.y = theme::STEP_BTN_H;
                                        ui.spacing_mut().button_padding = egui::vec2(theme::SPACE_XS, 2.0);
                                        let mut small = |ui: &mut egui::Ui, name: &str, icon: &str, color: Option<egui::Color32>, enabled: bool, tip: &str, off_tip: &str| -> egui::Response {
                                            let mut rt = egui::RichText::new(icon).size(theme::TEXT_SMALL);
                                            if let Some(c) = color {
                                                rt = rt.color(c);
                                            }
                                            let r = ui.add_enabled(enabled, egui::Button::new(rt).min_size(egui::vec2(theme::STEP_BTN_W, theme::STEP_BTN_H)));
                                            named_buttons.push((name.to_string(), r.rect));
                                            r.on_hover_text(tip).on_disabled_hover_text(off_tip)
                                        };
                                        if confirm == Some(i) {
                                            if theme::danger_button(ui, "Delete step?").clicked() {
                                                do_delete = Some(i);
                                            }
                                            if ui.button("No").clicked() {
                                                cancel_delete = true;
                                            }
                                            return;
                                        }
                                        let editable = !skipped && !unavailable && crate::ui::step_edit::step_is_editable(step);
                                        let why = if unavailable {
                                            "This step needs the Banking add-on to edit; keeping it here preserves it when saving."
                                        } else if skipped {
                                            "Turn the step on to edit it."
                                        } else {
                                            "Set to Number and SQL steps have no editor: delete the step and add it again."
                                        };
                                        if small(ui, "edit", theme::ph::PENCIL_SIMPLE, None, editable, "Edit", why).clicked() {
                                            do_edit = Some(i);
                                        }
                                        if small(ui, "up", theme::ph::ARROW_UP, None, i > 0, "Move up", "Already the first step").clicked() {
                                            do_up = Some(i);
                                        }
                                        if small(ui, "down", theme::ph::ARROW_DOWN, None, i + 1 < tab.steps.len(), "Move down", "Already the last step").clicked() {
                                            do_down = Some(i);
                                        }
                                        let (icon, tip) = if skipped { (theme::ph::EYE, "Turn on") } else { (theme::ph::EYE_SLASH, "Turn off (skip)") };
                                        if small(ui, "hide", icon, None, !unavailable, tip, "Unavailable steps cannot be toggled here.").clicked() {
                                            do_skip = Some(i);
                                        }
                                        if small(ui, "duplicate", theme::ph::COPY, None, !unavailable, "Duplicate", "Unavailable steps cannot be duplicated.").clicked() {
                                            do_dup = Some(i);
                                        }
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if small(ui, "delete", theme::ph::TRASH, Some(tk.danger), true, "Delete (asks first)", "Delete").clicked() {
                                                ask_delete = Some(i);
                                            }
                                        });
                                    });
                                    button_rects.push(buttons.response.rect);
                                }
                                });
                            });
                        card_rects.push(card.response.rect);
                        card.response
                    });
                    let rect = out.inner.rect;
                    // A click on the card selects it, unless it is on the step's buttons. (The card's click
                    // area is not registered over the buttons: a widget added after them would take their
                    // clicks, which is what made them do nothing.)
                    let on_buttons = is_sel && button_rects.last().is_some_and(|b| ui.rect_contains_pointer(*b));
                    if ui.input(|inp| inp.pointer.primary_clicked()) && ui.rect_contains_pointer(rect) && !on_buttons {
                        select = Some(i);
                    }
                    // timeline: dot, and the line down to the next step
                    let x = rect.left() - theme::STEP_RAIL_X;
                    let dot_y = rect.top() + theme::STEP_DOT_Y;
                    let dot_color = if issue.is_some() {
                        tk.danger
                    } else if skipped || beyond || unavailable {
                        tk.muted
                    } else {
                        tk.accent
                    };
                    let painter = ui.painter();
                    painter.line_segment(
                        [egui::pos2(x, dot_y), egui::pos2(x, rect.bottom() + theme::SPACE_XS)],
                        theme::line_thick(tk.border),
                    );
                    painter.circle(egui::pos2(x, dot_y), theme::STEP_DOT_R, tk.surface, theme::line_thick(dot_color));
                }
                // The line above the first step starts at the source.
            });

            // + Insert step after <selected>
            let label = match selected.and_then(|i| tab.steps.get(i).map(|s| (i, s))) {
                Some((i, s)) => format!("+ Insert step after \"{}\" ({})", s.title(), i + 1),
                None => "+ Add step at the end".to_string(),
            };
            ui.add_space(theme::SPACE_S);
            let insert = egui::menu::menu_custom_button(
                ui,
                egui::Button::new(egui::RichText::new(&label).size(theme::TEXT_SMALL).color(tk.ink2)).truncate(),
                |ui| {
                ui.label(theme::label_text("The next step you apply goes here").color(tk.muted));
                if ui.button(format!("{}  Filter", theme::ph::FUNNEL)).clicked() {
                    insert_filter = true;
                    ui.close_menu();
                }
                for (icon, name, tool) in [
                    (theme::ph::CALCULATOR, "Calc column", ActiveToolModal::MathFormula),
                    (theme::ph::PLUS, "Conditional column", ActiveToolModal::ConditionalCol),
                    (theme::ph::TABLE, "Pivot", ActiveToolModal::PivotBuilder),
                    (theme::ph::BUILDINGS, "Normalise names", ActiveToolModal::NormalizeEntity),
                    (theme::ph::BROOM, "Clean line breaks", ActiveToolModal::CleanLineBreaks),
                    #[cfg(feature = "banking")]
                    (theme::ph::CALENDAR, "Maturity buckets", ActiveToolModal::MaturityBucket),
                    #[cfg(feature = "banking")]
                    (theme::ph::PERCENT, "Rate profile", ActiveToolModal::RateBand),
                    #[cfg(feature = "banking")]
                    (theme::ph::CHART_LINE, "Rate shock", ActiveToolModal::RateShockSim),
                    #[cfg(feature = "banking")]
                    (theme::ph::TIMER, "Duration / \u{394}EVE", ActiveToolModal::DurationAnalysis),
                    #[cfg(feature = "banking")]
                    (theme::ph::CALCULATOR, "FTP", ActiveToolModal::FtpCurveMap),
                    #[cfg(feature = "banking")]
                    (theme::ph::BANK, "Provision", ActiveToolModal::LoanProvision),
                    #[cfg(feature = "banking")]
                    (theme::ph::CALENDAR, "Classify by overdue", ActiveToolModal::ClassifyOverdue),
                    #[cfg(feature = "banking")]
                    (theme::ph::CHART_LINE, "IFRS 9 ECL", ActiveToolModal::IfrsEcl),
                    #[cfg(feature = "banking")]
                    (theme::ph::CREDIT_CARD, "Limits", ActiveToolModal::LoanLimitUtil),
                    #[cfg(feature = "banking")]
                    (theme::ph::SHIELD_CHECK, "Hygiene audit", ActiveToolModal::BankingAudit),
                ] {
                    if ui.button(format!("{}  {}", icon, name)).clicked() {
                        insert_tool = Some(tool);
                        ui.close_menu();
                    }
                }
            },
            );
            insert.response.on_hover_text(&label);
            if tab.history.can_undo() || tab.history.can_redo() {
                ui.horizontal(|ui| {
                    if ui.add_enabled(tab.history.can_undo(), egui::Button::new("Undo")).on_hover_text("Ctrl+Z").clicked() {
                        select = Some(usize::MAX - 1);
                    }
                    if ui.add_enabled(tab.history.can_redo(), egui::Button::new("Redo")).on_hover_text("Ctrl+Y").clicked() {
                        select = Some(usize::MAX);
                    }
                });
            }
            // the three buttons sit at the foot of the panel when it is tall enough, else right after the rest
            let left = panel_h - theme::MARGIN_PANEL_STEPS.sum().y - ui.min_rect().height() - theme::PANEL_BTN_H - ui.spacing().item_spacing.y;
            if left > 0.0 {
                ui.add_space(left);
            }
            ui.horizontal(|ui| {
                // (the gaps between them are the item spacing: a wider total would push the panel wider)
                let w = (ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0; // not a size: three buttons, two gaps
                if ui.add_sized([w, theme::PANEL_BTN_H], egui::Button::new(theme::semibold("Save macro").size(theme::TEXT_SMALL))).clicked() {
                    self.active_tool = ActiveToolModal::SaveMacro;
                }
                if ui.add_sized([w, theme::PANEL_BTN_H], egui::Button::new(theme::semibold("Load").size(theme::TEXT_SMALL))).clicked() {
                    self.load_and_apply_macro_interactive(false);
                }
                if ui.add_sized([w, theme::PANEL_BTN_H], egui::Button::new(theme::semibold("To .py").size(theme::TEXT_SMALL))).clicked() {
                    self.prepare_python_preview_for_active_tab();
                }
            });
        });

        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("steps_report"), StepsReport { inner: inner_rect, rows: row_rects, cards: card_rects, buttons: button_rects, named_buttons }));

        if open_schema {
            self.open_schema_modal_for_active_tab();
        }
        match select {
            Some(x) if x == usize::MAX - 1 => self.undo_steps(),
            Some(usize::MAX) => self.redo_steps(),
            Some(i) => {
                self.selected_step = Some(i);
                self.confirm_delete_step = None;
            }
            None => {}
        }
        if let Some(i) = do_edit {
            self.edit_step_dialog(i);
        }
        if let Some(i) = do_up {
            self.edit_steps("Step moved up.", |s| micro_parquet::steps_edit::move_up(s, i).map(Some));
        }
        if let Some(i) = do_down {
            self.edit_steps("Step moved down.", |s| micro_parquet::steps_edit::move_down(s, i).map(Some));
        }
        if let Some(i) = do_skip {
            self.edit_steps("Step turned on or off.", |s| micro_parquet::steps_edit::toggle_skip(s, i).map(|_| Some(i)));
        }
        if let Some(i) = do_dup {
            self.edit_steps("Step duplicated.", |s| micro_parquet::steps_edit::duplicate_step(s, i).map(Some));
        }
        if let Some(i) = ask_delete {
            self.confirm_delete_step = Some(i);
        }
        if cancel_delete {
            self.confirm_delete_step = None;
        }
        if let Some(i) = do_delete {
            self.edit_steps("Step deleted.", |s| micro_parquet::steps_edit::delete_step(s, i).map(|_| None));
        }
        if insert_filter {
            self.insert_after = self.selected_step;
            self.open_filter_editor(None, false);
        }
        if let Some(tool) = insert_tool {
            self.insert_after = self.selected_step;
            self.init_tool_defaults_from_active_tab();
            self.active_tool = tool;
        }
    }

    /// The Column tab (inspector): name, type and format, counts, statistics, a histogram or the
    /// most frequent values, and actions for the column.
    fn render_column_tab(&mut self, ui: &mut egui::Ui) {
        use micro_parquet::column_stats::ColumnKind;
        let tk = *theme::tokens(self.dark_mode);
        let mut do_filter: Option<String> = None;
        let mut do_sort: Option<String> = None;
        let mut do_summary: Option<(String, SummarySpec)> = None;
        let mut do_format = false;
        let mut do_type = false;
        let mut do_split: Option<String> = None;
        let (num_format, decimals) = (self.num_format, self.global_decimals);
        let self_log = self.inspector_log;
        let mut new_log = self_log;
        let mut tile_rects: Vec<(String, String, egui::Rect)> = Vec::new();
        let mut bar_rects: Vec<egui::Rect> = Vec::new();
        let mut panel_inner = egui::Rect::NOTHING;
        ui.scope(|ui| {
            panel_inner = ui.available_rect_before_wrap();
            egui::Frame::none().inner_margin(theme::MARGIN_PANEL_COLUMN).show(ui, |ui| {
                let Some(tab) = self.tabs.get(self.active_tab) else {
                    return;
                };
                let cols = tab.available_columns();
                let Some(name) = self.selected_column.clone().filter(|c| cols.contains(c)) else {
                    ui.label(egui::RichText::new("Click a column header to see its statistics.").color(tk.muted));
                    return;
                };
                let dtype = tab.cached_slice.column(&name).map(|c| c.dtype().clone()).ok();
                let spec = tab.col_formats.get(&name);
                let key = stats_key(&tab.source, &tab.steps[..tab.exec_steps.min(tab.steps.len())]);
                let stats = tab.column_stats.as_ref().filter(|s| s.column == name);
                let stale = stats.is_none_or(|s| s.key != key);

                ui.label(theme::bold(name.clone()).size(theme::TEXT_INSPECTOR_TITLE));
                if let Some(original) = tab.source.file_name_of(&name) {
                    ui.add(egui::Label::new(egui::RichText::new(format!("From file: {}", original)).size(theme::TEXT_LABEL).color(tk.muted)).truncate()).on_hover_text(format!("From file: {}", original));
                }
                let kind_label = match stats.map(|s| &s.kind) {
                    Some(ColumnKind::Number) => "Number",
                    Some(ColumnKind::Date) => "Date",
                    Some(ColumnKind::Text) => "Text",
                    Some(ColumnKind::Other) => "Other",
                    None => match &dtype {
                        Some(d) if d.is_numeric() => "Number",
                        Some(d) if d.is_temporal() => "Date",
                        Some(_) => "Text",
                        None => "",
                    },
                };
                let is_number = kind_label == "Number";
                let format_text = if is_number {
                    let scale = resolved_scale(&name, spec, num_format);
                    let dec = spec.map(|s| s.decimals).unwrap_or(decimals);
                    match scale {
                        Some(s) => format!("{} \u{b7} {} \u{b7} {} dp", kind_label, s.suffix, dec),
                        None => format!("{} \u{b7} {} dp", kind_label, dec),
                    }
                } else {
                    kind_label.to_string()
                };
                ui.label(egui::RichText::new(format_text).color(tk.muted));
                ui.add_space(theme::SPACE_M);

                if stale {
                    ui.label(theme::semibold("Updating\u{2026}").size(theme::TEXT_SMALL).color(tk.accent));
                }
                if let Some(st) = stats {
                    ui.scope(|ui| {
                        if stale {
                            ui.set_opacity(theme::DISABLED_OPACITY);
                        }
                        let count = |n: u64| format_with_commas(n as f64, 0);
                        let fails = tab.parse_failures.iter().find(|f| f.column == name).map(|f| f.count as u64).unwrap_or(0);
                        let num = |v: f64| format_metric_value(v, &name, spec, num_format, decimals);
                        let mut tiles: Vec<(&str, String, Option<egui::Color32>)> = vec![
                            ("Rows", count(st.rows), None),
                            ("Blanks", count(st.blanks), None),
                            ("Parse failures", count(fails), Some(if fails == 0 { tk.success } else { tk.warning })),
                        ];
                        if let Some(n) = &st.number {
                            tiles.push(("Sum", num(n.sum), None));
                            tiles.push(("Min", num(n.min), None));
                            tiles.push(("Max", num(n.max), None));
                            tiles.push(("Mean", num(n.mean), None));
                            tiles.push(("Distinct", count(n.distinct), None));
                        }
                        if let Some(d) = &st.date {
                            tiles.push(("Min", micro_parquet::summary::date_text(d.min), None));
                            tiles.push(("Max", micro_parquet::summary::date_text(d.max), None));
                        }
                        if let Some(t) = &st.text {
                            tiles.push(("Distinct", count(t.distinct), None));
                        }
                        // Stat cards: two to a row; a value that does not fit a half card is never cut:
                        // its card takes the whole row. Every card shows the full value on hover.
                        let width_of = |ui: &egui::Ui, rt: egui::RichText| egui::WidgetText::from(rt).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body).size().x;
                        let mut card_rows: Vec<Vec<usize>> = Vec::new();
                        let mut current: Vec<usize> = Vec::new();
                        for (i, (k, v, _)) in tiles.iter().enumerate() {
                            let fits = width_of(ui, theme::mono_semibold(v.clone())) <= theme::TILE_W && width_of(ui, theme::semibold(*k).size(theme::TEXT_LABEL)) <= theme::TILE_W;
                            if fits {
                                current.push(i);
                                if current.len() == 2 {
                                    card_rows.push(std::mem::take(&mut current));
                                }
                            } else {
                                if !current.is_empty() {
                                    card_rows.push(std::mem::take(&mut current));
                                }
                                card_rows.push(vec![i]);
                            }
                        }
                        if !current.is_empty() {
                            card_rows.push(current);
                        }
                        for row in &card_rows {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = theme::SPACE_S;
                                for &i in row {
                                    let (k, v, color) = &tiles[i];
                                    let whole_row = width_of(ui, theme::mono_semibold(v.clone())) > theme::TILE_W || width_of(ui, theme::semibold(*k).size(theme::TEXT_LABEL)) > theme::TILE_W;
                                    let inner_w = if whole_row { ui.available_width() - 2.0 * theme::MARGIN_TILE.left } else { theme::TILE_W };
                                    let card = egui::Frame::none().fill(tk.bg).rounding(egui::Rounding::same(theme::RADIUS_PANEL)).inner_margin(theme::MARGIN_TILE).show(ui, |ui| {
                                        ui.set_width(inner_w);
                                        // (the row is left to right: the key and the value stack in their own column)
                                        ui.vertical(|ui| {
                                            ui.label(theme::semibold(*k).size(theme::TEXT_LABEL).color(tk.muted));
                                            ui.add(egui::Label::new(theme::mono_semibold(v.clone()).color(color.unwrap_or(tk.ink))).wrap_mode(egui::TextWrapMode::Extend));
                                        });
                                    });
                                    card.response.clone().on_hover_text(format!("{}: {}", k, v));
                                    tile_rects.push((k.to_string(), v.clone(), card.response.rect));
                                }
                            });
                            ui.add_space(theme::SPACE_XS);
                        }
                        // a bar chart: bars scale with the count, or with its logarithm; each bar says what it holds
                        let mut chart = |ui: &mut egui::Ui, title: &str, bars: &[(u64, String)], caption: String, extra: Option<String>, log: &mut bool| {
                            ui.add_space(theme::SPACE_M);
                            ui.horizontal(|ui| {
                                ui.label(theme::semibold(title).size(theme::TEXT_LABEL).color(tk.muted));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.checkbox(log, "Log scale").on_hover_text("Bar heights follow the logarithm of the count, so a few large bars do not hide the small ones");
                                });
                            });
                            let scale = |c: u64| if *log { (1.0 + c as f32).ln() } else { c as f32 };
                            let max = bars.iter().map(|b| scale(b.0)).fold(f32::MIN_POSITIVE, f32::max);
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::HISTOGRAM_H), egui::Sense::hover());
                            let w = rect.width() / bars.len().max(1) as f32;
                            for (i, (c, tip)) in bars.iter().enumerate() {
                                let h = (scale(*c) / max) * rect.height();
                                let slot = egui::Rect::from_min_max(egui::pos2(rect.left() + i as f32 * w, rect.top()), egui::pos2(rect.left() + (i as f32 + 1.0) * w, rect.bottom()));
                                let bar = egui::Rect::from_min_max(egui::pos2(slot.left() + theme::HISTOGRAM_BAR_GAP, rect.bottom() - h), egui::pos2(slot.right() - theme::HISTOGRAM_BAR_GAP, rect.bottom()));
                                ui.painter().rect_filled(bar, theme::ROUNDING_BAR_TOP, tk.accent.gamma_multiply(theme::HISTOGRAM_BAR_ALPHA));
                                // the whole slot answers the pointer, also where the bar is short or empty
                                let id = ui.id().with(("bar", title, i));
                                ui.interact(slot, id, egui::Sense::hover()).on_hover_text(tip.clone());
                                bar_rects.push(slot);
                            }
                            ui.add(egui::Label::new(egui::RichText::new(caption).size(theme::TEXT_LABEL).color(tk.muted)).wrap());
                            if let Some(e) = extra {
                                ui.add(egui::Label::new(egui::RichText::new(e).size(theme::TEXT_LABEL).color(tk.ink)).wrap());
                            }
                        };
                        let mut log = self_log;
                        if let Some(n) = &st.number {
                            let nb = n.histogram.len();
                            let step = (n.range_hi - n.range_lo) / nb as f64;
                            let bars: Vec<(u64, String)> = n
                                .histogram
                                .iter()
                                .enumerate()
                                .map(|(i, c)| {
                                    let (a, b) = if step > 0.0 { (n.range_lo + step * i as f64, n.range_lo + step * (i + 1) as f64) } else { (n.range_lo, n.range_hi) };
                                    (*c, format!("{} to {}: {} value{}", num(a), num(b), count(*c), if *c == 1 { "" } else { "s" }))
                                })
                                .collect();
                            let caption = if n.range_hi > n.range_lo {
                                format!("{} bars from {} to {} (the 1st to the 99th percentile)", nb, num(n.range_lo), num(n.range_hi))
                            } else {
                                format!("{} bar: every value in range is {}", 1, num(n.range_lo))
                            };
                            let plural = |c: u64| if c == 1 { "value" } else { "values" };
                            let extra = if n.below + n.above > 0 {
                                Some(format!("{} {} below range, {} {} above range", count(n.below), plural(n.below), count(n.above), plural(n.above)))
                            } else {
                                None
                            };
                            chart(ui, "Distribution", &bars, caption, extra, &mut log);
                        }
                        if let Some(dt) = &st.date {
                            let shown: &[(i32, u32, u64)] = if dt.months.len() > theme::INSPECTOR_MAX_MONTHS { &dt.months[dt.months.len() - theme::INSPECTOR_MAX_MONTHS..] } else { &dt.months };
                            if !shown.is_empty() {
                                let bars: Vec<(u64, String)> = shown.iter().map(|(y, m, c)| (*c, format!("{:04}-{:02}: {} value{}", y, m, count(*c), if *c == 1 { "" } else { "s" }))).collect();
                                let first = shown[0];
                                let last = shown[shown.len() - 1];
                                let mut caption = format!("{} month{} from {:04}-{:02} to {:04}-{:02}", dt.months.len(), if dt.months.len() == 1 { "" } else { "s" }, dt.months[0].0, dt.months[0].1, dt.months[dt.months.len() - 1].0, dt.months[dt.months.len() - 1].1);
                                if shown.len() < dt.months.len() {
                                    caption.push_str(&format!("; the bars show the last {} ({:04}-{:02} to {:04}-{:02})", shown.len(), first.0, first.1, last.0, last.1));
                                }
                                chart(ui, "Values per month", &bars, caption, None, &mut log);
                            }
                        }
                        new_log = log;
                        if let Some(t) = &st.text {
                            ui.add_space(theme::SPACE_M);
                            ui.label(theme::semibold(format!("Most frequent (top {})", t.top.len().min(micro_parquet::column_stats::TOP_VALUES))).size(theme::TEXT_LABEL).color(tk.muted));
                            for (v, c) in &t.top {
                                ui.horizontal(|ui| {
                                    ui.add(egui::Label::new(egui::RichText::new(v.clone()).color(tk.ink)).truncate()).on_hover_text(v.clone());
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(theme::mono(count(*c)).size(theme::TEXT_COUNT).color(tk.muted));
                                    });
                                });
                            }
                        }
                    });
                }

                // actions
                ui.add_space(theme::SPACE_M);
                let wide = |ui: &mut egui::Ui, text: String| ui.add_sized([ui.available_width(), theme::WIDE_BTN_H], egui::Button::new(theme::semibold(text)));
                if wide(ui, format!("{}  Filter on this column\u{2026}", theme::ph::FUNNEL)).clicked() {
                    do_filter = Some(name.clone());
                }
                if wide(ui, format!("{}  Add as sort level", theme::ph::SORT_ASCENDING)).clicked() {
                    do_sort = Some(name.clone());
                }
                // a Date or Datetime column can be split into its parts (W1)
                if dtype.as_ref().is_some_and(micro_parquet::dates::is_date_type) && wide(ui, format!("{}  Split date\u{2026}", theme::ph::CALENDAR)).clicked() {
                    do_split = Some(name.clone());
                }
                // Summary: the choice for this column, and the weight of a weighted average
                let current = tab.summary.get(&name).cloned().unwrap_or_else(|| match dtype.as_ref() {
                    Some(d) => micro_parquet::summary::default_spec_for(d, &name, tab.control_col.as_deref()),
                    None => SummarySpec::default(),
                });
                ui.horizontal(|ui| {
                    ui.label(theme::semibold("Summary").size(theme::TEXT_SMALL).color(tk.muted));
                    egui::ComboBox::from_id_salt("insp_summary")
                        .selected_text(current.agg.label())
                        .show_ui(ui, |ui| {
                            for agg in SummaryAgg::all() {
                                let needs_numbers = matches!(agg, SummaryAgg::Sum | SummaryAgg::Average | SummaryAgg::WeightedAvg);
                                if ui.add_enabled(!needs_numbers || is_number, egui::SelectableLabel::new(current.agg == *agg, agg.label())).clicked() {
                                    do_summary = Some((name.clone(), SummarySpec { agg: *agg, weight_col: current.weight_col.clone() }));
                                }
                            }
                        });
                });
                if current.agg == SummaryAgg::WeightedAvg {
                    ui.horizontal(|ui| {
                        ui.label(theme::semibold("Weight").size(theme::TEXT_SMALL).color(tk.muted));
                        crate::ui::colpick::SearchCombo::from_id_salt("insp_weight")
                            .selected_text(current.weight_col.clone().unwrap_or_else(|| "pick a column".to_string()))
                            .show_ui(ui, cols.len(), |ui, pick_q| {
                                for c in cols.iter().filter(|pick_c| crate::ui::colpick::hit(pick_q, pick_c)) {
                                    if c != &name && ui.selectable_label(current.weight_col.as_deref() == Some(c.as_str()), c).clicked() {
                                        do_summary = Some((
                                            name.clone(),
                                            SummarySpec { agg: SummaryAgg::WeightedAvg, weight_col: Some(c.clone()) },
                                        ));
                                    }
                                }
                            });
                    });
                }
                let single = matches!(tab.source, TabSource::SingleFile { .. });
                ui.menu_button(
                    theme::semibold(format!("{}  Change type or format\u{2026}", theme::ph::SLIDERS_HORIZONTAL)),
                    |ui| {
                        if ui.button("Number format and decimals (Columns)\u{2026}").clicked() {
                            do_format = true;
                            ui.close_menu();
                        }
                        let t = ui.add_enabled(single, egui::Button::new("Column type (Schema & Ingestion)\u{2026}"));
                        if t.on_disabled_hover_text("Types are set on the file; this tab is not a single file.").clicked() {
                            do_type = true;
                            ui.close_menu();
                        }
                    },
                );
            });
        });

        self.inspector_log = new_log;
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("inspector_report"), InspectorReport { inner: panel_inner, tiles: tile_rects, bars: bar_rects }));
        if let Some(c) = do_filter {
            self.open_filter_editor_for_column(&c);
        }
        if let Some(c) = do_sort {
            self.sort_from_header(&c, false, true);
        }
        if let Some((c, spec)) = do_summary {
            self.set_summary(&c, spec);
        }
        if do_format {
            self.init_tool_defaults_from_active_tab();
            self.active_tool = ActiveToolModal::ManageColumns;
        }
        if do_type {
            self.open_schema_modal_for_active_tab();
        }
        if let Some(c) = do_split {
            self.open_split_date(Some(c));
        }
    }
}

/// The tabs of the right panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RightTab {
    Steps,
    Column,
    Sql,
    Chart,
    /// The placeholder pane of the Report view.
    Analytics,
}

impl RightTab {
    pub const ALL: [RightTab; 5] = [RightTab::Steps, RightTab::Column, RightTab::Sql, RightTab::Chart, RightTab::Analytics];

    /// The tabs a view lists (SQL belongs to the Data view, Analytics to the Report view).
    pub fn in_view(self, view: micro_parquet::workspace::View) -> bool {
        use micro_parquet::workspace::View;
        match self {
            RightTab::Sql => view != View::Report,
            RightTab::Analytics => view == View::Report,
            _ => true,
        }
    }

    /// The name the View menu and settings.json use.
    pub fn name(self) -> &'static str {
        match self {
            RightTab::Steps => "Steps",
            RightTab::Column => "Column",
            RightTab::Sql => "SQL",
            RightTab::Chart => "Chart",
            RightTab::Analytics => "Analytics",
        }
    }
}
