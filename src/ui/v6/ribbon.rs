//! v6 D1: the Data page's ribbon, drawn as the v6 prototype draws it (Pivotry-v6.html, renderDataStudio,
//! renderDataRibbonActions, popMenu and openRoundMenu): the tab row (30 px, on the surface) with Filter Bar, Sources and
//! Steps & Column at its right end, then the action row (38 px, on --bg-elevated) with the open tab's buttons and menus.
//! What each tab holds comes from `micro_parquet::ribbon`; this file only lays it out and runs the commands.
//!
//! Menus are drawn as the prototype's popMenu (a titled card under the button), not as egui menus, so their sizes match.
//! An item the app does not do yet is drawn dimmed, with a note on hover, and does nothing.

use super::ShellColours;
use crate::ui::prelude::*;
use crate::ui::top_bar::BarRects;
use micro_parquet::commands::CommandId;
use micro_parquet::ribbon::{self as rb, Act, Item, Line, MenuSize, RibbonTab, Style};
use micro_parquet::round::{RoundMode, MAX_PLACES};
use polars::prelude::DataType;

/// What is open under the ribbon: a menu (by its index in the tab's items) or the Round menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    Menu(usize),
    Round,
}

/// The ribbon's own state.
#[derive(Debug)]
pub struct RibbonUi {
    pub tab: RibbonTab,
    pub open: Option<Popup>,
    /// The button the open popup hangs from (last frame's).
    pub anchor: Option<egui::Rect>,
    /// The Round menu's choices (the prototype starts on Round, 2 places).
    pub round_mode: RoundMode,
    pub round_places: u8,
    /// Every item drawn last frame, by its label (tests click them).
    pub rects: BarRects,
}

impl Default for RibbonUi {
    fn default() -> Self {
        Self { tab: RibbonTab::default(), open: None, anchor: None, round_mode: RoundMode::Nearest, round_places: 2, rects: Vec::new() }
    }
}

fn galley(ui: &egui::Ui, s: &str, size: f32, family: egui::FontFamily, colour: egui::Color32) -> std::sync::Arc<egui::Galley> {
    ui.fonts_mut(|f| f.layout_no_wrap(s.to_owned(), egui::FontId::new(size, family), colour))
}

/// The height of a pv-btn-xs: 11 px text at line-height 1.5, 2 px padding above and below, a 1 px border.
fn xs_h() -> f32 {
    theme::TEXT_RIBBON_BTN * theme::SHELL_LINE + 2.0 * theme::SHELL_BTN_PAD.y + 2.0
}

fn xs_w(ui: &egui::Ui, label: &str) -> f32 {
    galley(ui, label, theme::TEXT_RIBBON_BTN, theme::family_medium(), egui::Color32::WHITE).size().x + 2.0 * theme::SHELL_BTN_PAD.x + 2.0
}

fn dim(c: egui::Color32) -> egui::Color32 {
    c.gamma_multiply(theme::RIBBON_LATER_ALPHA)
}

fn menu_w(size: MenuSize) -> f32 {
    match size {
        MenuSize::Standard => theme::RIBBON_MENU_W,
        MenuSize::Analyse => theme::RIBBON_MENU_W_ANALYSE,
        MenuSize::Macros => theme::RIBBON_MENU_W_MACROS,
        MenuSize::ExportTabs => theme::RIBBON_MENU_W_EXPORT_TABS,
    }
}

#[allow(clippy::too_many_arguments)]
/// Draws a pv-btn-xs in `rect`. `on`: the toggled look (accent border). `enabled` false: dimmed, no hover change.
fn paint_xs(ui: &egui::Ui, rect: egui::Rect, label: &str, style: Style, on: bool, enabled: bool, hovered: bool, c: &ShellColours, dark: bool) {
    let p = micro_parquet::design::active_palette(dark);
    let (mut fill, mut stroke, mut text, family) = match style {
        Style::Primary => {
            let fill = if hovered && enabled { theme::rgb(p.brand.hover) } else { c.accent };
            let text = if dark { theme::RIBBON_PRIMARY_DARK_TEXT } else { egui::Color32::WHITE };
            (fill, fill, text, if dark { theme::family_semibold() } else { theme::family_medium() })
        }
        Style::Accent => (if hovered && enabled { c.hover } else { c.surface }, c.accent, c.accent, theme::family_medium()),
        Style::Plain => {
            let hover = hovered && enabled;
            (if hover { c.hover } else { c.surface }, if on { c.accent } else if hover { c.border_strong } else { c.border }, c.text, theme::family_medium())
        }
    };
    if !enabled {
        text = dim(text);
        if style == Style::Primary {
            fill = dim(fill);
            stroke = fill;
        }
    }
    ui.painter().rect(rect, theme::SHELL_BTN_RADIUS, fill, theme::line(stroke), egui::StrokeKind::Middle);
    let g = galley(ui, label, theme::TEXT_RIBBON_BTN, family, text);
    ui.painter().galley(egui::pos2(rect.center().x - g.size().x * theme::HALF, rect.center().y - g.size().y * theme::HALF), g, text);
}

/// A <select>: the surface with a 1 px border and 6 px corners, the value at px-2, a small chevron at the right.
fn paint_select(ui: &egui::Ui, r: egui::Rect, value: &str, hovered: bool, c: &ShellColours) {
    ui.painter().rect(r, theme::ROUND_SELECT_RADIUS, c.surface, theme::line(if hovered { c.border_strong } else { c.border }), egui::StrokeKind::Middle);
    let g = galley(ui, value, theme::TEXT_RIBBON_MENU, egui::FontFamily::Proportional, c.text);
    ui.painter().galley(egui::pos2(r.left() + theme::ROUND_SELECT_PAD.x, r.center().y - g.size().y * theme::HALF), g, c.text);
    let chev = galley(ui, theme::ph::CARET_DOWN, theme::TEXT_ROUND_HINT, egui::FontFamily::Proportional, c.text);
    ui.painter().galley(egui::pos2(r.right() - theme::ROUND_SELECT_PAD.x - chev.size().x, r.center().y - chev.size().y * theme::HALF), chev, c.text);
}

impl MicroParquetApp {
    /// Why a ribbon item cannot run now (`None` when it can), with the note of an item that is not built yet.
    fn ribbon_block(&self, act: Act) -> Option<String> {
        match act {
            Act::Cmd(id) => self.command_unavailable(id),
            Act::Cmds(ids) => ids.iter().find_map(|id| self.command_unavailable(*id)),
            Act::Later(l) => Some(l.note().to_string()),
        }
    }

    fn ribbon_run(&mut self, ctx: &egui::Context, act: Act) {
        match act {
            Act::Cmd(id) => self.run_command(ctx, id),
            Act::Cmds(ids) => ids.iter().for_each(|id| self.run_command(ctx, *id)),
            Act::Later(_) => {}
        }
    }

    /// The selected column of the active tab and its type, when the tab shows it.
    pub(crate) fn selected_column_type(&self) -> Option<(String, DataType)> {
        let c = self.selected_column.clone()?;
        let dt = self.tabs.get(self.active_tab)?.cached_slice.column(&c).ok()?.dtype().clone();
        Some((c, dt))
    }

    /// Why Round or Text → number cannot run on the selected column; `None` when they can.
    pub(crate) fn column_step_block(&self, id: CommandId) -> Option<String> {
        let Some((c, dt)) = self.selected_column_type() else {
            return Some(match id {
                CommandId::Round => rb::ROUND_NO_COLUMN,
                CommandId::TrimClean | CommandId::Uppercase => rb::TEXT_STEP_NO_COLUMN,
                CommandId::CheckTotal => rb::CHECK_TOTAL_NO_COLUMN,
                CommandId::FillDown => rb::FILL_DOWN_NO_COLUMN,
                _ => rb::TEXT_NUMBER_NO_COLUMN,
            }
            .to_string());
        };
        match id {
            CommandId::Round if !dt.is_numeric() => Some(format!("'{c}' holds {dt}, not numbers. Round works on number columns.")),
            CommandId::Round if dt.is_integer() => Some(format!("'{c}' holds whole numbers: there are no decimals to round.")),
            CommandId::TextToNumber if dt != DataType::String => Some(format!("'{c}' is already {dt}, not text.")),
            CommandId::TrimClean | CommandId::Uppercase if dt != DataType::String => Some(format!("'{c}' holds {dt}, not text.")),
            CommandId::CheckTotal if !dt.is_numeric() => Some(format!("'{c}' holds {dt}, not numbers. Check total adds up a number column.")),
            _ => None,
        }
    }

    /// Text → number: the selected text column read as numbers (a "Set to Number" step).
    pub(crate) fn text_to_number_selected(&mut self) {
        if let Some(why) = self.column_step_block(CommandId::TextToNumber) {
            self.status_message = why;
            return;
        }
        if let Some((c, _)) = self.selected_column_type() {
            self.push_step_to_active_tab(TransformStep::ConvertToNumber { columns: vec![c] }, false);
        }
    }

    /// v6 G3a: Trim & Clean, UPPERCASE or Check total on the selected column, as one step. Check total takes the column's
    /// total from the engine's column numbers (the Column inspector's), over every row of the result.
    pub(crate) fn column_step_selected(&mut self, id: CommandId) {
        if let Some(why) = self.column_step_block(id) {
            self.status_message = why;
            return;
        }
        let Some((c, _)) = self.selected_column_type() else { return };
        let step = match id {
            CommandId::TrimClean => TransformStep::TrimText { columns: vec![c] },
            CommandId::Uppercase => TransformStep::ChangeCase { columns: vec![c], case: micro_parquet::text_steps::TextCase::Upper },
            _ => {
                let Some(tab) = self.tabs.get(self.active_tab) else { return };
                let key = stats_key(&tab.source, &tab.steps[..tab.exec_steps.min(tab.steps.len())]);
                let total = tab.column_stats.as_ref().filter(|s| s.column == c && s.key == key).and_then(|s| s.number.as_ref()).map(|n| n.sum);
                let Some(expected) = total else {
                    self.submit_column_stats(self.active_tab);
                    self.status_message = format!("The total of '{c}' is still being worked out. Press Check total again in a moment.");
                    return;
                };
                TransformStep::CheckTotal { column: c, expected, tolerance: micro_parquet::text_steps::DEFAULT_TOLERANCE }
            }
        };
        self.push_step_to_active_tab(step, false);
    }

    /// The Round menu: from the ribbon it opens under its button; from Ctrl+K the ribbon switches to Transform first.
    pub(crate) fn open_round_menu(&mut self) {
        self.ws.ribbon.tab = RibbonTab::Transform;
        self.ws.ribbon.open = Some(Popup::Round);
        self.ws.ribbon.anchor = None;
    }

    fn apply_round(&mut self) {
        let (mode, places) = (self.ws.ribbon.round_mode, self.ws.ribbon.round_places);
        if let Some(why) = self.column_step_block(CommandId::Round) {
            self.status_message = why;
            return;
        }
        if let Some((column, _)) = self.selected_column_type() {
            self.push_step_to_active_tab(TransformStep::RoundColumn { column, mode, places }, false);
        }
    }

    /// Draws the ribbon above the Data page's tab strip. Returns every item drawn.
    pub(crate) fn render_data_ribbon(&mut self, ui: &mut egui::Ui) -> BarRects {
        let ctx = &ui.ctx().clone();
        let c = super::shell_colours(self.dark_mode);
        let mut rects: BarRects = Vec::new();
        egui::Panel::top("ribbon_tabs")
            .exact_size(theme::snap_px(ctx, theme::RIBBON_TABS_H))
            .frame(egui::Frame::NONE.fill(c.surface))
            .show_separator_line(false)
            .show(ui, |ui| {
                theme::bottom_border(ui, c.border);
                self.ribbon_tab_row(ui, ctx, &c, &mut rects);
            });
        egui::Panel::top("ribbon_actions")
            .exact_size(theme::snap_px(ctx, theme::RIBBON_ACTIONS_H))
            .frame(egui::Frame::NONE.fill(c.elevated))
            .show_separator_line(false)
            .show(ui, |ui| {
                theme::bottom_border(ui, c.border);
                self.ribbon_action_row(ui, ctx, &c, &mut rects);
            });
        self.ribbon_popup(ctx, &c, &mut rects);
        self.ws.ribbon.rects = rects.clone();
        rects
    }

    fn ribbon_tab_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, c: &ShellColours, rects: &mut BarRects) {
        let full = ui.max_rect();
        let content_h = full.height() - 1.0;
        let mut x = full.left() + theme::RIBBON_PAD_X;
        for tab in RibbonTab::all() {
            let active = self.ws.ribbon.tab == tab;
            let family = if active { theme::family_semibold() } else { theme::family_medium() };
            let w = galley(ui, tab.label(), theme::TEXT_RIBBON_TAB, family.clone(), egui::Color32::WHITE).size().x + 2.0 * theme::RIBBON_TAB_PAD_X;
            let r = egui::Rect::from_min_size(egui::pos2(x, full.top() + content_h - theme::RIBBON_TAB_H), egui::vec2(w, theme::RIBBON_TAB_H));
            x = r.right() + theme::RIBBON_TAB_GAP;
            let resp = ui.interact(r, egui::Id::unique(("ribbon_tab", tab.label())), egui::Sense::click());
            let colour = if active { c.accent } else if resp.hovered() { c.text } else { c.text2 };
            let g = galley(ui, tab.label(), theme::TEXT_RIBBON_TAB, family, colour);
            let text_mid = r.top() + (theme::RIBBON_TAB_H - theme::RIBBON_TAB_LINE) * theme::HALF;
            ui.painter().galley(egui::pos2(r.center().x - g.size().x * theme::HALF, text_mid - g.size().y * theme::HALF), g, colour);
            if active {
                ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom() - theme::RIBBON_TAB_LINE), r.max), 0.0, c.accent);
            }
            if resp.clicked() {
                self.ws.ribbon.tab = tab;
                self.ws.ribbon.open = None;
            }
            rects.push((format!("Tab {}", tab.label()), r));
        }
        // Filter Bar, Sources, Steps & Column at the right end
        let h = xs_h();
        let cy = full.top() + content_h * theme::HALF;
        let mut right = full.right() - theme::RIBBON_PAD_X;
        for (label, act) in rb::SIDE_TOGGLES.iter().rev() {
            let w = xs_w(ui, label);
            let r = egui::Rect::from_min_size(egui::pos2(right - w, cy - h * theme::HALF), egui::vec2(w, h));
            right = r.left() - theme::RIBBON_TOGGLE_GAP;
            let on = match act {
                Act::Cmd(CommandId::TogglePanel) => self.show_steps_sidebar,
                Act::Cmd(CommandId::ToggleFilterBar) => self.shell6.data.filter_bar,
                Act::Cmd(CommandId::ToggleSources) => self.shell6.data.sources,
                _ => false,
            };
            self.ribbon_button(ui, ctx, r, label, *act, Style::Plain, on, c, rects);
        }
    }

    /// One button: drawn, its hover text, and its command run on a click.
    #[allow(clippy::too_many_arguments)]
    fn ribbon_button(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, r: egui::Rect, label: &str, act: Act, style: Style, on: bool, c: &ShellColours, rects: &mut BarRects) -> egui::Response {
        let block = self.ribbon_block(act);
        let resp = ui.interact(r, egui::Id::unique(("ribbon_btn", label)), egui::Sense::click());
        paint_xs(ui, r, label, style, on, block.is_none(), resp.hovered(), c, self.dark_mode);
        let resp = match &block {
            Some(why) => resp.on_hover_text(why.as_str()),
            None => resp,
        };
        if resp.clicked() {
            match &block {
                // Q3b: a click on an item that cannot run says why (a hover alone was easy to miss)
                Some(why) => self.status_message = why.clone(),
                None => {
                    self.ws.ribbon.open = None;
                    self.ribbon_run(ctx, act);
                }
            }
        }
        rects.push((label.to_string(), r));
        resp
    }

    fn ribbon_action_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, c: &ShellColours, rects: &mut BarRects) {
        let full = ui.max_rect();
        let row = egui::Rect::from_min_max(egui::pos2(full.left() + theme::RIBBON_PAD_X, full.top()), egui::pos2(full.right() - theme::RIBBON_PAD_X, full.bottom() - 1.0));
        let items = rb::items(self.ws.ribbon.tab);
        let h = xs_h();
        let cy = row.center().y;
        // the row scrolls sideways when it is wider than the window (overflow-x-auto)
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
        egui::ScrollArea::horizontal().id_salt("ribbon_actions_scroll").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut ui, |ui| {
            ui.spacing_mut().item_spacing.x = theme::RIBBON_ITEM_GAP;
            ui.set_min_height(row.height());
            for (i, item) in items.iter().enumerate() {
                match item {
                    Item::Button { label, act, style } => {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(xs_w(ui, label), h), egui::Sense::hover());
                        self.ribbon_button(ui, ctx, r, label, *act, *style, false, c, rects);
                    }
                    Item::Menu { label, lines, style, .. } => {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(xs_w(ui, label), h), egui::Sense::hover());
                        let all_later = lines.iter().all(|l| matches!(l, Line::Item(_, Act::Later(_)) | Line::Sep));
                        let open = self.ws.ribbon.open == Some(Popup::Menu(i));
                        // the menu opens even when every line waits for later, so its lines can be read
                        let resp = ui.interact(r, egui::Id::unique(("ribbon_menu", *label)), egui::Sense::click());
                        paint_xs(ui, r, label, *style, false, true, resp.hovered() || open, c, self.dark_mode);
                        if all_later {
                            resp.clone().on_hover_text(rb::Later::NotBuilt.note());
                        }
                        if resp.clicked() {
                            self.ws.ribbon.open = if open { None } else { Some(Popup::Menu(i)) };
                        }
                        if open {
                            self.ws.ribbon.anchor = Some(r);
                        }
                        rects.push((label.to_string(), r));
                    }
                    Item::Round => {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(xs_w(ui, rb::ROUND_LABEL), h), egui::Sense::hover());
                        let open = self.ws.ribbon.open == Some(Popup::Round);
                        let resp = ui.interact(r, egui::Id::unique("ribbon_round"), egui::Sense::click());
                        paint_xs(ui, r, rb::ROUND_LABEL, Style::Plain, false, true, resp.hovered() || open, c, self.dark_mode);
                        if resp.clicked() {
                            self.ws.ribbon.open = if open { None } else { Some(Popup::Round) };
                        }
                        if open {
                            self.ws.ribbon.anchor = Some(r);
                        }
                        rects.push((rb::ROUND_LABEL.to_string(), r));
                    }
                    Item::Sep => {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(1.0 + 2.0 * theme::RIBBON_SEP_MARGIN, theme::RIBBON_SEP_H), egui::Sense::hover());
                        ui.painter().vline(r.center().x, egui::Rangef::new(cy - theme::RIBBON_SEP_H * theme::HALF, cy + theme::RIBBON_SEP_H * theme::HALF), theme::line(c.border));
                    }
                    Item::Badge(text) => {
                        let g = galley(ui, text, theme::TEXT_RIBBON_BADGE, theme::family_semibold(), c.accent);
                        let size = g.size() + 2.0 * theme::RIBBON_BADGE_PAD;
                        let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                        ui.painter().rect_filled(r, theme::RIBBON_BADGE_RADIUS, c.accent_soft);
                        ui.painter().galley(r.min + theme::RIBBON_BADGE_PAD, g, c.accent);
                        rects.push((text.to_string(), r));
                    }
                    Item::Check { label, act } => {
                        let g = galley(ui, label, theme::TEXT_RIBBON_CHECK, egui::FontFamily::Proportional, c.text);
                        let w = 2.0 * theme::RIBBON_CHECK_PAD_X + theme::RIBBON_CHECK_BOX + theme::RIBBON_CHECK_GAP + g.size().x;
                        let (r, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
                        let block = self.ribbon_block(*act);
                        let enabled = block.is_none();
                        let resp = ui.interact(r, egui::Id::unique(("ribbon_check", *label)), egui::Sense::click());
                        let bx = egui::Rect::from_min_size(egui::pos2(r.left() + theme::RIBBON_CHECK_PAD_X, cy - theme::RIBBON_CHECK_BOX * theme::HALF), egui::vec2(theme::RIBBON_CHECK_BOX, theme::RIBBON_CHECK_BOX));
                        let stroke = if enabled { c.border_strong } else { dim(c.border_strong) };
                        let on = self.view_check(*act);
                        let (fill, stroke) = if on { (c.accent, c.accent) } else { (c.surface, stroke) };
                        ui.painter().rect(bx.shrink(theme::RIBBON_CHECK_STROKE * theme::HALF), theme::RIBBON_CHECK_RADIUS, fill, egui::Stroke::new(theme::RIBBON_CHECK_STROKE, stroke), egui::StrokeKind::Middle);
                        if on {
                            // the prototype's tick: an 8 x 5 corner turned 45 degrees, 1.8 px
                            let tick = if self.dark_mode { theme::CHECK_TICK_DARK } else { egui::Color32::WHITE };
                            let m = bx.center();
                            let pts = vec![m + egui::vec2(-3.5, 0.0), m + egui::vec2(-1.0, 2.5), m + egui::vec2(3.5, -2.0)];
                            ui.painter().add(egui::Shape::line(pts, egui::Stroke::new(theme::RIBBON_TICK_STROKE, tick)));
                        }
                        let tc = if enabled { c.text } else { dim(c.text) };
                        let g = galley(ui, label, theme::TEXT_RIBBON_CHECK, egui::FontFamily::Proportional, tc);
                        ui.painter().galley(egui::pos2(bx.right() + theme::RIBBON_CHECK_GAP, cy - g.size().y * theme::HALF), g, tc);
                        match block {
                            Some(why) => {
                                resp.on_hover_text(why);
                            }
                            None if resp.clicked() => self.ribbon_run(ui.ctx(), *act),
                            None => {}
                        }
                        rects.push((label.to_string(), r));
                    }
                    Item::GridZoom => self.ribbon_grid_zoom(ui, c, rects),
                }
            }
        });
    }

    /// Whether a View check box is ticked.
    fn view_check(&self, act: Act) -> bool {
        let view = &self.shell6.data.view;
        match act {
            Act::Cmd(CommandId::ToggleQuality) => view.quality,
            Act::Cmd(CommandId::ToggleDistribution) => view.distribution,
            Act::Cmd(CommandId::ToggleFormulaBar) => view.formula_bar,
            _ => false,
        }
    }

    /// Grid Zoom: the prototype's "Grid Zoom − 100% +" box (px-1 py-0.5, gap-1); the list offers its seven steps.
    fn ribbon_grid_zoom(&mut self, ui: &mut egui::Ui, c: &ShellColours, rects: &mut BarRects) {
        let gap = theme::RIBBON_ZOOM_PAD.x;
        let zoom = self.shell6.data.view.zoom;
        let parts = [
            galley(ui, rb::GRID_ZOOM, theme::TEXT_RIBBON_ZOOM_LABEL, egui::FontFamily::Proportional, c.muted),
            galley(ui, "\u{2212}", theme::TEXT_RIBBON_BTN, theme::family_bold(), c.text2),
            galley(ui, &format!("{zoom}%  {}", theme::ph::CARET_DOWN), theme::TEXT_RIBBON_BTN, theme::family_mono_semibold(), c.text),
            galley(ui, "+", theme::TEXT_RIBBON_BTN, theme::family_bold(), c.text2),
        ];
        // each part's slot: the label with px-1, the ghost buttons with their xs padding, the select with px-1
        let pads = [gap, theme::SHELL_BTN_PAD.x + 1.0, gap, theme::SHELL_BTN_PAD.x + 1.0];
        let slots: Vec<f32> = parts.iter().zip(pads).map(|(g, p)| g.size().x + 2.0 * p).collect();
        let inner_w = slots.iter().sum::<f32>() + gap * (slots.len() - 1) as f32;
        let (r, _) = ui.allocate_exact_size(egui::vec2(inner_w + 2.0 * theme::RIBBON_ZOOM_PAD.x + 2.0, xs_h() + 2.0 * theme::RIBBON_ZOOM_PAD.y + 2.0), egui::Sense::hover());
        ui.painter().rect(r, theme::RIBBON_ZOOM_RADIUS, c.surface, theme::line(c.border), egui::StrokeKind::Middle);
        ui.interact(r, egui::Id::unique("ribbon_grid_zoom"), egui::Sense::hover()).on_hover_text(rb::GRID_ZOOM_TIP);
        let names = ["", "ribbon_zoom_out", "ribbon_zoom_pick", "ribbon_zoom_in"];
        let mut x = r.left() + 1.0 + theme::RIBBON_ZOOM_PAD.x;
        let mut next: Option<i64> = None;
        for (i, (g, w)) in parts.into_iter().zip(slots).enumerate() {
            let slot = egui::Rect::from_min_size(egui::pos2(x, r.top() + 2.0), egui::vec2(w, r.height() - 4.0));
            let colour = g.job.sections.first().map(|s| s.format.color).unwrap_or(c.text);
            let resp = (i > 0).then(|| ui.interact(slot, egui::Id::unique(names.get(i).copied().unwrap_or_default()), egui::Sense::click()));
            if resp.as_ref().is_some_and(|r| r.hovered()) {
                ui.painter().rect_filled(slot, theme::RIBBON_ZOOM_RADIUS, c.hover);
            }
            ui.painter().galley(egui::pos2(x + (w - g.size().x) * theme::HALF, r.center().y - g.size().y * theme::HALF), g, colour);
            if let Some(resp) = resp {
                match i {
                    1 if resp.clicked() => next = Some(i64::from(zoom) - i64::from(super::data_view::ZOOM_STEP)),
                    3 if resp.clicked() => next = Some(i64::from(zoom) + i64::from(super::data_view::ZOOM_STEP)),
                    2 => {
                        let id = egui::Id::unique("ribbon_zoom_list");
                        if resp.clicked() {
                            egui::Popup::toggle_id(ui, id);
                        }
                        crate::ui::kit::overlays::popup_beside(id, &resp, false, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                            for step in rb::GRID_ZOOM_STEPS {
                                if ui.selectable_label(step == zoom, format!("{step}%")).clicked() {
                                    next = Some(i64::from(step));
                                }
                            }
                        });
                    }
                    _ => {}
                }
                rects.push((names.get(i).copied().unwrap_or_default().to_string(), slot));
            }
            x += w + gap;
        }
        if let Some(n) = next {
            self.shell6.data.view.set_zoom(n);
        }
        rects.push((rb::GRID_ZOOM.to_string(), r));
    }

    /// The open menu or the Round menu, under its button, above everything; a click outside or Esc closes it.
    fn ribbon_popup(&mut self, ctx: &egui::Context, c: &ShellColours, rects: &mut BarRects) {
        let Some(open) = self.ws.ribbon.open else {
            return;
        };
        // a click in the places list (its own popup) is not a click outside
        let list_open = egui::Popup::is_any_open(ctx);
        let items = rb::items(self.ws.ribbon.tab);
        // the button it hangs from (from Ctrl+K the Round button is found once the row is drawn)
        let anchor = self.ws.ribbon.anchor.or_else(|| rects.iter().find(|(n, _)| n == rb::ROUND_LABEL && open == Popup::Round).map(|(_, r)| *r));
        let Some(anchor) = anchor else {
            return;
        };
        let w = match open {
            Popup::Round => theme::ROUND_MENU_W,
            Popup::Menu(i) => match items.get(i) {
                Some(Item::Menu { size, .. }) => menu_w(*size),
                _ => {
                    self.ws.ribbon.open = None;
                    return;
                }
            },
        };
        let screen = ctx.content_rect();
        let x = anchor.left().min(screen.right() - w - theme::RIBBON_MENU_SCREEN_PAD);
        let pos = egui::pos2(x, anchor.bottom() + theme::RIBBON_MENU_DROP);
        let pad = if open == Popup::Round { theme::ROUND_MENU_PAD } else { theme::RIBBON_MENU_PAD };
        let area = egui::Area::new(egui::Id::unique("ribbon_popup")).order(egui::Order::Foreground).fade_in(false).fixed_pos(pos).show(ctx, |ui| {
            egui::Frame::NONE
                .fill(c.surface)
                .stroke(theme::line(c.border))
                .corner_radius(theme::RIBBON_MENU_RADIUS)
                .shadow(theme::palette_shadow())
                .inner_margin(pad)
                .show(ui, |ui| {
                    ui.set_width(theme::framed_inner_w(w, pad));
                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                    match open {
                        Popup::Round => self.round_menu_body(ui, ctx, c, rects),
                        Popup::Menu(i) => {
                            if let Some(Item::Menu { title, lines, .. }) = items.get(i) {
                                self.ribbon_menu_body(ui, ctx, title, lines, c, rects);
                            }
                        }
                    }
                });
        });
        let card = area.response.rect;
        rects.push(("Popup".to_string(), card));
        let (clicked, pos) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
        let outside = clicked && !list_open && pos.is_some_and(|p| !card.contains(p) && !anchor.contains(p));
        if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.ws.ribbon.open = None;
        }
    }

    /// popMenu's body: the title over a line, then the lines (a dimmed line waits for later work).
    fn ribbon_menu_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, title: &str, lines: &[Line], c: &ShellColours, rects: &mut BarRects) {
        let w = ui.available_width();
        let g = galley(ui, &title.to_uppercase(), theme::TEXT_RIBBON_MENU_TITLE, theme::family_semibold(), c.muted);
        let th = g.size().y.max(theme::TEXT_RIBBON_MENU_TITLE * theme::SHELL_LINE) + 2.0 * theme::RIBBON_MENU_TITLE_PAD.y;
        let (r, _) = ui.allocate_exact_size(egui::vec2(w, th + 1.0), egui::Sense::hover());
        ui.painter().galley(egui::pos2(r.left() + theme::RIBBON_MENU_TITLE_PAD.x, r.top() + (th - g.size().y) * theme::HALF), g, c.muted);
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, theme::line(c.border));
        ui.add_space(theme::RIBBON_MENU_TITLE_GAP);
        let row_h = theme::TEXT_RIBBON_MENU * theme::SHELL_LINE + 2.0 * theme::RIBBON_MENU_ITEM_PAD.y;
        for line in lines {
            match line {
                Line::Sep => {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(w, 1.0 + 2.0 * theme::RIBBON_MENU_SEP_MARGIN), egui::Sense::hover());
                    ui.painter().hline(r.x_range(), r.center().y, theme::line(c.border));
                }
                Line::Item(label, act) => {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, row_h), egui::Sense::click());
                    let block = self.ribbon_block(*act);
                    if resp.hovered() && block.is_none() {
                        ui.painter().rect_filled(r, theme::RIBBON_MENU_ITEM_RADIUS, c.hover);
                    }
                    let tc = if block.is_none() { c.text } else { dim(c.text) };
                    let g = galley(ui, label, theme::TEXT_RIBBON_MENU, egui::FontFamily::Proportional, tc);
                    ui.painter().galley(egui::pos2(r.left() + theme::RIBBON_MENU_ITEM_PAD.x, r.center().y - g.size().y * theme::HALF), g, tc);
                    rects.push((label.to_string(), r));
                    match block {
                        Some(why) => {
                            if resp.clicked() {
                                self.status_message = why.clone();
                            }
                            resp.on_hover_text(why);
                        }
                        None => {
                            if resp.clicked() {
                                self.ws.ribbon.open = None;
                                self.ribbon_run(ctx, *act);
                            }
                        }
                    }
                }
            }
        }
    }

    /// openRoundMenu's body: the three ways to round, the decimal places, Cancel and Apply.
    fn round_menu_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, c: &ShellColours, rects: &mut BarRects) {
        let w = ui.available_width();
        let g = galley(ui, &rb::ROUND_TITLE.to_uppercase(), theme::TEXT_RIBBON_MENU_TITLE, theme::family_semibold(), c.muted);
        let (r, _) = ui.allocate_exact_size(egui::vec2(w, theme::TEXT_RIBBON_MENU_TITLE * theme::SHELL_LINE + theme::ROUND_ROW_PAD), egui::Sense::hover());
        ui.painter().galley(egui::pos2(r.left() + theme::ROUND_ROW_PAD, r.top() + (theme::TEXT_RIBBON_MENU_TITLE * theme::SHELL_LINE - g.size().y) * theme::HALF), g, c.muted);
        for mode in RoundMode::ALL {
            let name = galley(ui, mode.label(), theme::TEXT_RIBBON_MENU, theme::family_medium(), c.text);
            let hint = galley(ui, mode.hint(), theme::TEXT_ROUND_HINT, egui::FontFamily::Proportional, c.muted);
            // the name and the hint are two lines of one inline span, so both lines are 11.5 px × 1.5 high
            let name_h = theme::TEXT_RIBBON_MENU * theme::SHELL_LINE;
            let hint_h = name_h;
            let h = name_h + hint_h + 2.0 * theme::ROUND_ROW_PAD;
            let (r, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, theme::RIBBON_MENU_ITEM_RADIUS, c.hover);
            }
            let on = self.ws.ribbon.round_mode == mode;
            let radio = egui::Rect::from_min_size(egui::pos2(r.left() + theme::ROUND_ROW_PAD, r.top() + theme::ROUND_ROW_PAD + theme::ROUND_RADIO_TOP), egui::vec2(theme::ROUND_RADIO, theme::ROUND_RADIO));
            ui.painter().circle(radio.center(), theme::ROUND_RADIO * theme::HALF - theme::RIBBON_CHECK_STROKE * theme::HALF, c.surface, egui::Stroke::new(theme::RIBBON_CHECK_STROKE, if on { c.accent } else { c.border_strong }));
            if on {
                ui.painter().circle_filled(radio.center(), theme::ROUND_RADIO_DOT * theme::HALF, c.accent);
            }
            let tx = radio.right() + theme::ROUND_RADIO_GAP;
            let ty = r.top() + theme::ROUND_ROW_PAD;
            ui.painter().galley(egui::pos2(tx, ty + (name_h - name.size().y) * theme::HALF), name, c.text);
            ui.painter().galley(egui::pos2(tx, ty + name_h + (hint_h - hint.size().y) * theme::HALF), hint, c.muted);
            if resp.clicked() {
                self.ws.ribbon.round_mode = mode;
            }
            rects.push((mode.label().to_string(), r));
        }
        // Decimal places
        ui.add_space(theme::ROUND_SECTION_MARGIN);
        let sel_h = theme::TEXT_RIBBON_MENU * theme::SHELL_LINE + 2.0 * theme::ROUND_SELECT_PAD.y + 2.0;
        let (r, _) = ui.allocate_exact_size(egui::vec2(w, theme::ROUND_SECTION_GAP + sel_h), egui::Sense::hover());
        ui.painter().hline(r.x_range(), r.top() + 0.5, theme::line(c.border));
        let label = galley(ui, rb::ROUND_PLACES, theme::TEXT_RIBBON_MENU, egui::FontFamily::Proportional, c.text);
        let body = egui::Rect::from_min_max(egui::pos2(r.left() + theme::ROUND_ROW_PAD, r.top() + theme::ROUND_SECTION_GAP), egui::pos2(r.right() - theme::ROUND_ROW_PAD, r.bottom()));
        ui.painter().galley(egui::pos2(body.left(), body.center().y - label.size().y * theme::HALF), label, c.text);
        let sel = egui::Rect::from_min_size(egui::pos2(body.right() - theme::ROUND_SELECT_W, body.top()), egui::vec2(theme::ROUND_SELECT_W, sel_h));
        let resp = ui.interact(sel, egui::Id::unique("round_places"), egui::Sense::click());
        paint_select(ui, sel, &self.ws.ribbon.round_places.to_string(), resp.hovered(), c);
        let list = egui::Id::unique("round_places_list");
        if resp.clicked() {
            egui::Popup::toggle_id(ui, list);
        }
        let mut places = self.ws.ribbon.round_places;
        crate::ui::kit::overlays::popup_beside(list, &resp, false, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_min_width(theme::ROUND_SELECT_W);
            for d in 0..=MAX_PLACES {
                ui.selectable_value(&mut places, d, egui::RichText::new(d.to_string()).size(theme::TEXT_RIBBON_MENU));
            }
        });
        self.ws.ribbon.round_places = places;
        rects.push((rb::ROUND_PLACES.to_string(), sel));
        // Cancel and Apply, at the right
        let h = xs_h();
        let (r, _) = ui.allocate_exact_size(egui::vec2(w, theme::ROUND_SECTION_GAP + h), egui::Sense::hover());
        let apply_w = xs_w(ui, rb::ROUND_APPLY);
        let cancel_w = xs_w(ui, rb::ROUND_CANCEL);
        let apply = egui::Rect::from_min_size(egui::pos2(r.right() - apply_w, r.bottom() - h), egui::vec2(apply_w, h));
        let cancel = egui::Rect::from_min_size(egui::pos2(apply.left() - theme::RIBBON_ITEM_GAP - cancel_w, apply.top()), egui::vec2(cancel_w, h));
        let resp = ui.interact(cancel, egui::Id::unique("round_cancel"), egui::Sense::click());
        paint_xs(ui, cancel, rb::ROUND_CANCEL, Style::Plain, false, true, resp.hovered(), c, self.dark_mode);
        if resp.clicked() {
            self.ws.ribbon.open = None;
        }
        rects.push((rb::ROUND_CANCEL.to_string(), cancel));
        let block = self.column_step_block(CommandId::Round).or_else(|| self.command_unavailable(CommandId::Round));
        let resp = ui.interact(apply, egui::Id::unique("round_apply"), egui::Sense::click());
        paint_xs(ui, apply, rb::ROUND_APPLY, Style::Primary, false, block.is_none(), resp.hovered(), c, self.dark_mode);
        rects.push((rb::ROUND_APPLY.to_string(), apply));
        match block {
            Some(why) => {
                resp.on_hover_text(why);
            }
            None => {
                if resp.clicked() {
                    self.ws.ribbon.open = None;
                    self.apply_round();
                }
            }
        }
        let _ = ctx;
    }
}
