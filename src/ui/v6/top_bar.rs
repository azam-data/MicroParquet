//! v6 S1: the top bar of the shell, which is also the window's title bar. Left: logo, app name, the project, the Saved /
//! Unsaved dot, then (Author mode) Projects ▾, Save, Undo and Redo. Right: the search (Ctrl+K) beside the Author / Viewer
//! switch, the theme, the settings menu, and minimise, maximise and close (a Mac keeps its traffic lights on the left). The
//! empty room between drags the window. Every item is placed at a measured spot, so nothing overlaps at any window width: the
//! search narrows first, then the project name.

use super::words as w;
use crate::ui::prelude::*;
use crate::ui::top_bar::{button_w, text_w};
use micro_parquet::commands::CommandId;
use micro_parquet::shell6::AppMode;
use crate::ui::top_bar::BarRects;
use micro_parquet::workspace::MenuKind;

/// Whether the work is saved: a project with no changes, a project with changes, or open tables that are no project yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveState {
    Saved,
    Unsaved,
    NotSaved,
}

impl SaveState {
    pub fn label(self) -> &'static str {
        match self {
            SaveState::Saved => w::SAVED,
            SaveState::Unsaved => w::UNSAVED,
            SaveState::NotSaved => w::NOT_SAVED,
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            SaveState::Saved => w::SAVED_TIP,
            SaveState::Unsaved => w::UNSAVED_TIP,
            SaveState::NotSaved => w::NOT_SAVED_TIP,
        }
    }
}

/// v6 S1: the bar is the window's title bar. On Windows and Linux the system frame is off and the bar has its own minimise,
/// maximise and close buttons; on a Mac the system's traffic lights stay, over the bar's left end.
pub const WINDOW_BUTTONS: bool = cfg!(not(target_os = "macos"));

/// The room the Mac's traffic lights take at the bar's left end (none elsewhere).
pub const MAC_LIGHTS_W: f32 = if cfg!(target_os = "macos") { theme::SHELL_MAC_LIGHTS_W } else { 0.0 };

/// The window as the bar needs it: no system frame on Windows and Linux; on a Mac a hidden title bar with the content under it,
/// so the traffic lights sit on the bar.
pub fn own_title_bar(b: egui::ViewportBuilder) -> egui::ViewportBuilder {
    if WINDOW_BUTTONS {
        b.with_decorations(false)
    } else {
        b.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false)
    }
}

/// Turns the system frame off for the new shell and back on for the Classic layout (Windows and Linux).
pub fn sync_window_frame(ctx: &egui::Context, own_bar: bool) {
    if !WINDOW_BUTTONS {
        return;
    }
    let id = egui::Id::new("shell_own_title_bar");
    // the window starts with its frame off (`own_title_bar`)
    let now = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
    if now != own_bar {
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(!own_bar));
        ctx.data_mut(|d| d.insert_temp(id, own_bar));
    }
}

fn toggle_maximised(ctx: &egui::Context) {
    let maximised = ctx.input(|i| i.viewport().maximized).unwrap_or(false);
    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximised));
}

/// Buttons sized to the bar's controls.
fn compact_buttons(ui: &mut egui::Ui) {
    ui.spacing_mut().button_padding.y = 0.0;
    ui.spacing_mut().interact_size.y = theme::SHELL_CONTROL_H;
}

/// A window with no system frame is resized from a thin band along its edges (not when maximised).
fn window_edges(ctx: &egui::Context) {
    if !WINDOW_BUTTONS || ctx.input(|i| i.viewport().maximized).unwrap_or(false) {
        return;
    }
    let screen = ctx.screen_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let e = theme::SHELL_RESIZE_EDGE;
    let (w, east, n, s) = (pos.x <= screen.left() + e, pos.x >= screen.right() - e, pos.y <= screen.top() + e, pos.y >= screen.bottom() - e);
    use egui::ResizeDirection as D;
    let dir = match (n, s, w, east) {
        (true, _, true, _) => D::NorthWest,
        (true, _, _, true) => D::NorthEast,
        (_, true, true, _) => D::SouthWest,
        (_, true, _, true) => D::SouthEast,
        (true, _, _, _) => D::North,
        (_, true, _, _) => D::South,
        (_, _, true, _) => D::West,
        (_, _, _, true) => D::East,
        _ => return,
    };
    let icon = match dir {
        D::North | D::South => egui::CursorIcon::ResizeVertical,
        D::East | D::West => egui::CursorIcon::ResizeHorizontal,
        D::NorthWest | D::SouthEast => egui::CursorIcon::ResizeNwSe,
        D::NorthEast | D::SouthWest => egui::CursorIcon::ResizeNeSw,
    };
    ctx.set_cursor_icon(icon);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}

/// The width of the search box in a top bar `bar_w` wide.
pub fn shell_search_w(bar_w: f32) -> f32 {
    (bar_w * theme::SHELL_SEARCH_SHARE).clamp(theme::SEARCH_ICON_W, theme::SEARCH_MAX_W)
}

impl MicroParquetApp {
    /// The name the top bar shows next to the app's: the project, else the open file, else a plain line.
    pub(crate) fn shell_project_label(&self) -> String {
        if self.project.active {
            self.project.name.clone()
        } else if self.active_is_chart_tab() {
            // R19: a chart tab reads a scratch file ("chart_tab_<n>_<id>.parquet"); its own title is what the user knows
            self.tabs.get(self.active_tab).map(|t| t.title.clone()).unwrap_or_default()
        } else if let Some(f) = self.active_file_name() {
            f
        } else {
            "No project open".to_string()
        }
    }

    /// Saved, Unsaved, or not a project yet; `None` when nothing is open.
    pub(crate) fn save_state(&self) -> Option<SaveState> {
        if self.project.active {
            Some(if self.project.dirty { SaveState::Unsaved } else { SaveState::Saved })
        } else if self.tabs.is_empty() {
            None
        } else {
            Some(SaveState::NotSaved)
        }
    }

    pub(crate) fn render_shell_top_bar(&mut self, ctx: &egui::Context) -> BarRects {
        sync_window_frame(ctx, true);
        window_edges(ctx);
        let tk = theme::active_tokens(self.dark_mode);
        let mut rects: BarRects = Vec::new();
        let margin = egui::Margin { left: theme::SPACE_M + MAC_LIGHTS_W, right: if WINDOW_BUTTONS { 0.0 } else { theme::SPACE_M }, top: 0.0, bottom: 0.0 };
        egui::TopBottomPanel::top("top_bar")
            .exact_height(theme::SHELL_TOP_BAR_H)
            .frame(egui::Frame::none().fill(tk.surface).inner_margin(margin))
            .show(ctx, |ui| {
                theme::bottom_border(ui, tk.border);
                let full = ui.max_rect();
                // the bar is the window's title bar: drag it to move the window, double-click it to maximise or restore
                // (registered first, so every item on it takes its own clicks)
                let bar = ui.interact(ui.max_rect().expand2(egui::vec2(margin.left, 0.0)), egui::Id::new("shell_bar_drag"), egui::Sense::click_and_drag());
                if bar.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if bar.double_clicked() {
                    toggle_maximised(ctx);
                }
                let gap = theme::SHELL_BAR_GAP;
                let bgap = theme::SHELL_BTN_GAP;
                let cy = full.center().y;
                let icon = egui::Vec2::splat(theme::SHELL_ICON_BTN);
                let ctl_h = theme::SHELL_CONTROL_H;
                let author = !self.shell6.mode.is_read_only();

                // right to left: the window buttons, settings, theme, mode
                let mut right = full.right();
                if WINDOW_BUTTONS {
                    right = self.window_buttons(ui, ctx, full, &mut rects);
                }
                let gear_rect = egui::Rect::from_center_size(egui::pos2(right - theme::SPACE_XS - icon.x * theme::HALF, cy), icon);
                let theme_rect = gear_rect.translate(egui::vec2(-(icon.x + theme::SPACE_XS), 0.0));
                let seg_labels = [(AppMode::Author, "Author", "Build and edit"), (AppMode::Viewer, "Viewer", "What a manager sees: dashboards, KPIs and reports, read-only")];
                let seg_pad = theme::SPACE_S;
                let seg_w: Vec<f32> = seg_labels.iter().map(|(_, t, _)| text_w(ui, t) + 2.0 * seg_pad).collect();
                let seg_total: f32 = seg_w.iter().sum();
                let seg_rect = egui::Rect::from_min_max(egui::pos2(theme_rect.left() - gap - seg_total, cy - ctl_h * theme::HALF), egui::pos2(theme_rect.left() - gap, cy + ctl_h * theme::HALF));

                // left: logo and name
                let logo = egui::Rect::from_min_size(egui::pos2(full.left(), cy - theme::SHELL_LOGO * theme::HALF), egui::Vec2::splat(theme::SHELL_LOGO));
                theme::paint_app_logo(ui.painter(), logo);
                rects.push(("Mark".to_string(), logo));
                let name_g = ui.painter().layout_no_wrap(micro_parquet::edition::APP_NAME.to_string(), egui::FontId::proportional(theme::TEXT_BASE), tk.ink);
                let name_rect = egui::Rect::from_min_size(egui::pos2(logo.right() + theme::SPACE_S, cy - name_g.size().y * theme::HALF), name_g.size());
                ui.painter().galley(name_rect.min, name_g, tk.ink);
                rects.push(("Name".to_string(), name_rect));

                // the project's own items, measured: the dot, then Projects, Save, Undo, Redo (Author mode)
                let save = self.save_state();
                let small = theme::TEXT_SMALL;
                let pill_w = save.map_or(0.0, |s| theme::SHELL_SAVE_DOT + theme::SPACE_XS + theme::text_width(ui, s.label(), small));
                let projects_text = format!("{} {}", MenuKind::Project.label(), theme::ph::CARET_DOWN);
                let save_text = format!("{}  {}", theme::ph::FLOPPY_DISK, w::SAVE);
                let projects_w = if author { button_w(ui, &projects_text) } else { 0.0 };
                let save_w = if author { button_w(ui, &save_text) } else { 0.0 };
                let undo_w = if author { 2.0 * icon.x + theme::SPACE_XS } else { 0.0 };
                let items_w = pill_w + if author { 3.0 * bgap + projects_w + save_w + undo_w } else { 0.0 };

                // v6 S1: the items follow the project name; the search sits beside Author / Viewer. The room between them
                // is for dragging the window. When it runs out the search narrows first, then the project name.
                let label = self.shell_project_label();
                let label_w = theme::text_width(ui, &label, theme::TEXT_BASE) + theme::SPACE_XS;
                let left_end = name_rect.right() + gap;
                let mid = (seg_rect.left() - gap - left_end - items_w - gap).max(0.0);
                let search_w = shell_search_w(full.width()).min((mid - label_w.min(theme::SHELL_PROJECT_MIN_W) - gap).max(theme::SEARCH_ICON_W));
                let proj_w = label_w.min(theme::SHELL_PROJECT_MAX_W).min((mid - search_w - gap).max(0.0));
                let search_rect = egui::Rect::from_min_max(egui::pos2(seg_rect.left() - gap - search_w, cy - ctl_h * theme::HALF), egui::pos2(seg_rect.left() - gap, cy + ctl_h * theme::HALF));
                let mut x = left_end;
                if proj_w > theme::SPACE_M {
                    let proj_rect = egui::Rect::from_min_max(egui::pos2(x, full.top()), egui::pos2(x + proj_w, full.bottom()));
                    let r = ui
                        .allocate_new_ui(egui::UiBuilder::new().max_rect(proj_rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                            ui.add(egui::Label::new(theme::semibold(&label).color(tk.ink2)).truncate().selectable(false)).on_hover_text(&label)
                        })
                        .inner;
                    rects.push(("Project".to_string(), r.rect));
                    x = r.rect.right() + gap;
                }

                let ctl = |x: f32, wd: f32| egui::Rect::from_min_max(egui::pos2(x, cy - ctl_h * theme::HALF), egui::pos2(x + wd, cy + ctl_h * theme::HALF));
                if let Some(s) = save {
                    let r = ctl(x, pill_w);
                    let colour = if s == SaveState::Saved { tk.success } else { tk.warning };
                    ui.painter().circle_filled(egui::pos2(r.left() + theme::SHELL_SAVE_DOT * theme::HALF, cy), theme::SHELL_SAVE_DOT * theme::HALF, colour);
                    ui.painter().text(egui::pos2(r.left() + theme::SHELL_SAVE_DOT + theme::SPACE_XS, cy), egui::Align2::LEFT_CENTER, s.label(), egui::FontId::proportional(small), tk.muted);
                    ui.interact(r, egui::Id::new("shell_save_state"), egui::Sense::hover()).on_hover_text(s.tip());
                    rects.push(("Saved".to_string(), r));
                    x = r.right() + bgap;
                }
                let mut undo_clicked: Option<bool> = None;
                if author {
                    let r = ui
                        .allocate_new_ui(egui::UiBuilder::new().max_rect(ctl(x, projects_w)).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                            compact_buttons(ui);
                            ui.menu_button(projects_text.clone(), |ui| self.draw_menu_entries(ui, ctx, MenuKind::Project)).response.on_hover_text(w::PROJECTS_TIP)
                        })
                        .inner;
                    rects.push(("Projects".to_string(), r.rect));
                    x += projects_w + bgap;
                    let r = ui
                        .allocate_new_ui(egui::UiBuilder::new().max_rect(ctl(x, save_w)).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                            compact_buttons(ui);
                            ui.button(save_text.clone()).on_hover_text(w::SAVE_TIP)
                        })
                        .inner;
                    rects.push(("Save".to_string(), r.rect));
                    if r.clicked() {
                        self.run_command(ctx, CommandId::ProjectSave);
                    }
                    x += save_w + bgap;
                    for (redo, glyph, tip, off, name) in [(false, theme::ph::ARROW_U_UP_LEFT, w::UNDO_TIP, w::NOTHING_TO_UNDO, "Undo"), (true, theme::ph::ARROW_U_UP_RIGHT, w::REDO_TIP, w::NOTHING_TO_REDO, "Redo")] {
                        let r = egui::Rect::from_center_size(egui::pos2(x + icon.x * theme::HALF, cy), icon);
                        let can = self.can_undo_or_redo(redo);
                        let resp = ui.interact(r, egui::Id::new(("shell_undo", redo)), if can { egui::Sense::click() } else { egui::Sense::hover() });
                        if can && resp.hovered() {
                            ui.painter().rect_filled(r, theme::RADIUS_CONTROL, tk.zebra);
                        }
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(theme::TEXT_BASE), if can { tk.ink2 } else { tk.muted.gamma_multiply(theme::HALF) });
                        if resp.on_hover_text(if can { tip } else { off }).clicked() {
                            undo_clicked = Some(redo);
                        }
                        rects.push((name.to_string(), r));
                        x = r.right() + theme::SPACE_XS;
                    }
                }
                if let Some(redo) = undo_clicked {
                    self.undo_or_redo(redo);
                }

                let r = self.shell_search_box(ui, search_rect);
                rects.push(("Search".to_string(), r));

                // Author / Viewer
                ui.painter().rect(seg_rect, theme::RADIUS_CONTROL, tk.surface, theme::line(tk.border));
                let mut sx = seg_rect.left();
                let mut picked: Option<AppMode> = None;
                for ((mode, label, tip), wd) in seg_labels.iter().zip(&seg_w) {
                    let r = egui::Rect::from_min_size(egui::pos2(sx, seg_rect.top()), egui::vec2(*wd, seg_rect.height()));
                    sx += wd;
                    let on = self.shell6.mode == *mode;
                    let resp = ui.interact(r, egui::Id::new(("shell_mode", *label)), egui::Sense::click()).on_hover_text(*tip);
                    if on {
                        ui.painter().rect_filled(r.shrink(1.0), theme::RADIUS_CONTROL, tk.accent_soft);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(r.shrink(1.0), theme::RADIUS_CONTROL, tk.zebra);
                    }
                    let text = if on { theme::semibold(*label).color(tk.ink) } else { egui::RichText::new(*label).color(tk.muted) };
                    let g = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
                    ui.painter().galley(r.center() - g.size() * theme::HALF, g, tk.ink);
                    if resp.clicked() {
                        picked = Some(*mode);
                    }
                }
                rects.push(("Mode".to_string(), seg_rect));
                if let Some(m) = picked {
                    self.set_shell_mode(m);
                }

                // theme
                let resp = ui.interact(theme_rect, egui::Id::new("shell_theme"), egui::Sense::click()).on_hover_text("Switch light or dark");
                if resp.hovered() {
                    ui.painter().rect_filled(theme_rect, theme::RADIUS_CONTROL, tk.zebra);
                }
                let glyph = if self.dark_mode { theme::ph::SUN } else { theme::ph::MOON };
                ui.painter().text(theme_rect.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(theme::TEXT_BASE), if resp.hovered() { tk.ink } else { tk.muted });
                rects.push(("Theme".to_string(), theme_rect));
                if resp.clicked() {
                    self.run_command(ctx, CommandId::ToggleTheme);
                }

                // settings: a menu with the dialog, the zoom, help and about
                let r = ui
                    .allocate_new_ui(egui::UiBuilder::new().max_rect(gear_rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                        compact_buttons(ui);
                        ui.spacing_mut().button_padding = egui::Vec2::ZERO;
                        ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                        ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;
                        let btn = egui::Button::new(egui::RichText::new(theme::ph::GEAR_SIX).size(theme::TEXT_BASE).color(tk.muted)).min_size(icon);
                        egui::menu::menu_custom_button(ui, btn, |ui| self.shell_settings_menu(ui, ctx)).response.on_hover_text("Settings")
                    })
                    .inner;
                rects.push(("Settings".to_string(), r.rect));
            });
        rects
    }

    /// The search box (Ctrl+K), drawn to the bar's height: the icon, "Search…" and the Ctrl K key when there is room.
    fn shell_search_box(&mut self, ui: &mut egui::Ui, rect: egui::Rect) -> egui::Rect {
        let tk = theme::active_tokens(self.dark_mode);
        let resp = ui.interact(rect, egui::Id::new("shell_search"), egui::Sense::click()).on_hover_text("Search commands, columns and help (Ctrl+K)");
        ui.painter().rect(rect, theme::RADIUS_CONTROL, tk.accent_soft, theme::line(tk.accent_soft_border));
        let p = ui.painter_at(rect);
        let font = egui::FontId::proportional(theme::TEXT_SMALL);
        let icon_x = rect.left() + theme::SPACE_S;
        p.text(egui::pos2(icon_x, rect.center().y), egui::Align2::LEFT_CENTER, theme::ph::MAGNIFYING_GLASS, font.clone(), tk.accent);
        let hint = if rect.width() >= theme::SEARCH_LONG_HINT_W { "Search actions, columns, help\u{2026}" } else { "Search\u{2026}" };
        let mut hint_right = rect.right() - theme::SPACE_S;
        if rect.width() >= theme::SEARCH_BADGE_MIN_W {
            let g = p.layout_no_wrap("Ctrl K".to_string(), egui::FontId::monospace(theme::TEXT_KEYCAP), tk.muted);
            let key = egui::Rect::from_center_size(egui::pos2(rect.right() - theme::SPACE_S - g.size().x * theme::HALF - theme::SPACE_XS, rect.center().y), g.size() + egui::vec2(2.0 * theme::SPACE_XS, 2.0));
            p.rect(key, theme::RADIUS_SMALL, tk.surface, theme::line(tk.border));
            p.galley(key.center() - g.size() * theme::HALF, g, tk.muted);
            hint_right = key.left() - theme::SPACE_XS;
        }
        let hint_x = icon_x + theme::TEXT_SMALL + theme::SPACE_S;
        if hint_right - hint_x > theme::SPACE_M {
            ui.painter_at(egui::Rect::from_min_max(egui::pos2(hint_x, rect.top()), egui::pos2(hint_right, rect.bottom())))
                .text(egui::pos2(hint_x, rect.center().y), egui::Align2::LEFT_CENTER, hint, font, tk.accent);
        }
        self.command_box_rect = rect;
        if resp.clicked() {
            // the box opens the search and closes it again
            if self.command_open {
                self.command_open = false;
            } else {
                self.open_command_palette();
            }
        }
        rect
    }

    /// Minimise, maximise / restore and close, at the right end of the bar (Windows and Linux; a Mac has its traffic
    /// lights). Returns the left edge of the three.
    fn window_buttons(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, full: egui::Rect, rects: &mut BarRects) -> f32 {
        let tk = theme::active_tokens(self.dark_mode);
        let maximised = ctx.input(|i| i.viewport().maximized).unwrap_or(false);
        let bw = theme::SHELL_WINDOW_BTN_W;
        let buttons = [
            ("Minimise", theme::ph::MINUS, "Minimise"),
            ("Maximise", if maximised { theme::ph::COPY_SIMPLE } else { theme::ph::SQUARE }, if maximised { "Restore down" } else { "Maximise" }),
            ("Close", theme::ph::X, "Close"),
        ];
        let left = full.right() - bw * buttons.len() as f32;
        for (i, (name, glyph, tip)) in buttons.iter().enumerate() {
            let r = egui::Rect::from_min_max(egui::pos2(left + bw * i as f32, full.top()), egui::pos2(left + bw * (i + 1) as f32, full.bottom()));
            let resp = ui.interact(r, egui::Id::new(("shell_window", *name)), egui::Sense::click()).on_hover_text(*tip);
            let close = *name == "Close";
            let fg = if resp.hovered() {
                if close {
                    ui.painter().rect_filled(r, 0.0, theme::SHELL_CLOSE_HOVER);
                    egui::Color32::WHITE
                } else {
                    ui.painter().rect_filled(r, 0.0, tk.zebra);
                    tk.ink
                }
            } else {
                tk.ink2
            };
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *glyph, egui::FontId::proportional(theme::TEXT_BASE), fg);
            rects.push((name.to_string(), r));
            if resp.clicked() {
                match i {
                    0 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                    1 => toggle_maximised(ctx),
                    // the same path as the system's close: the unsaved-changes question still comes
                    _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                }
            }
        }
        left
    }

    /// Switches Author / Viewer. A page Viewer mode does not show is left for the dashboard.
    pub(crate) fn set_shell_mode(&mut self, mode: AppMode) {
        self.shell6.mode = mode;
        if !self.shell6.active_panel.visible_in(mode) {
            self.activate_panel6(micro_parquet::shell6::Panel6::DashboardStudio);
        }
    }

    /// The settings menu of the top bar.
    fn shell_settings_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.spacing_mut().interact_size.y = theme::MENU_ROW_H;
        self.command_menu_item(ui, ctx, CommandId::Settings);
        let zoom_title = format!("Zoom  {}", crate::ui::zoom::percent_text(self.ui_zoom));
        ui.menu_button(zoom_title, |ui| self.zoom_menu_contents(ui, ctx));
        #[cfg(feature = "banking")]
        {
            ui.separator();
            if ui.button("Switch to Classic layout").on_hover_text("The menu bar and side panel of earlier versions").clicked() {
                ui.close_menu();
                self.use_shell6_rail = false;
                self.show_steps_sidebar = true;
                self.status_message = "Switched to Classic layout. Settings \u{25b8} Switch to 6-panel layout brings this one back.".to_string();
            }
        }
        ui.separator();
        if ui.button(format!("{}  Assistant (F1)", theme::ph::CHAT_CIRCLE_TEXT)).clicked() {
            ui.close_menu();
            self.toggle_assistant();
        }
        if ui.button(format!("{}  Design kit", theme::ph::PALETTE)).clicked() {
            ui.close_menu();
            self.kit_gallery.open = true;
        }
        self.command_menu_item(ui, ctx, CommandId::About);
    }
}
