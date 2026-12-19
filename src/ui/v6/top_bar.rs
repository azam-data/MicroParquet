//! v6 S1: the top bar of the shell, as the v6 prototype. Left: logo, app name, the project, the Saved / Unsaved dot, then
//! (Author mode) Projects ▾, Save, Undo and Redo. Right: the search (Ctrl+K) beside the Author / Viewer switch, the theme and
//! the settings menu. Every item is placed at a measured spot, so nothing overlaps at any window width: the search narrows
//! first, then the project name.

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
        let tk = theme::active_tokens(self.dark_mode);
        let mut rects: BarRects = Vec::new();
        egui::TopBottomPanel::top("top_bar")
            .exact_height(theme::SHELL_TOP_BAR_H)
            .frame(egui::Frame::none().fill(tk.surface).inner_margin(egui::Margin::symmetric(theme::SPACE_M, 0.0)))
            .show(ctx, |ui| {
                theme::bottom_border(ui, tk.border);
                let full = ui.max_rect();
                let gap = theme::SHELL_BAR_GAP;
                let bgap = theme::SHELL_BTN_GAP;
                let cy = full.center().y;
                let icon = egui::Vec2::splat(theme::SHELL_ICON_BTN);
                let author = !self.shell6.mode.is_read_only();

                // right to left: settings, theme, mode
                let gear_rect = egui::Rect::from_center_size(egui::pos2(full.right() - icon.x * theme::HALF, cy), icon);
                let theme_rect = gear_rect.translate(egui::vec2(-(icon.x + theme::SPACE_XS), 0.0));
                let seg_labels = [(AppMode::Author, "Author", "Build and edit"), (AppMode::Viewer, "Viewer", "What a manager sees: dashboards, KPIs and reports, read-only")];
                let seg_pad = theme::SPACE_M;
                let seg_w: Vec<f32> = seg_labels.iter().map(|(_, t, _)| text_w(ui, t) + 2.0 * seg_pad).collect();
                let seg_total: f32 = seg_w.iter().sum();
                let seg_rect = egui::Rect::from_min_max(
                    egui::pos2(theme_rect.left() - gap - seg_total, cy - theme::SEGMENT_BTN_H * theme::HALF),
                    egui::pos2(theme_rect.left() - gap, cy + theme::SEGMENT_BTN_H * theme::HALF),
                );

                // left: logo and name
                let logo = egui::Rect::from_min_size(egui::pos2(full.left(), cy - theme::SHELL_LOGO * theme::HALF), egui::Vec2::splat(theme::SHELL_LOGO));
                theme::paint_app_logo(ui.painter(), logo);
                rects.push(("Mark".to_string(), logo));
                let name_font = egui::FontId::new(theme::TEXT_HEADING, egui::FontFamily::Proportional);
                let name_g = ui.painter().layout_no_wrap(micro_parquet::edition::APP_NAME.to_string(), name_font, tk.ink);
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

                // the search takes what is left after the name, a short project label and the items, up to its share
                let left_end = name_rect.right() + gap;
                let room = seg_rect.left() - gap - left_end - items_w - gap;
                let search_w = shell_search_w(full.width()).min((room - theme::SHELL_PROJECT_MIN_W - gap).max(theme::SEARCH_ICON_W));
                let search_rect = egui::Rect::from_min_max(egui::pos2(seg_rect.left() - gap - search_w, full.top()), egui::pos2(seg_rect.left() - gap, full.bottom()));
                let items_right = search_rect.left() - gap;
                let items_left = (items_right - items_w).max(left_end);
                let proj_rect = egui::Rect::from_min_max(egui::pos2(left_end, full.top()), egui::pos2((items_left - gap).max(left_end), full.bottom()));
                if proj_rect.width() > theme::SPACE_M {
                    let label = self.shell_project_label();
                    let r = ui
                        .allocate_new_ui(egui::UiBuilder::new().max_rect(proj_rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                            ui.add(egui::Label::new(theme::semibold(&label).color(tk.ink2)).truncate()).on_hover_text(&label)
                        })
                        .inner;
                    rects.push(("Project".to_string(), r.rect));
                }

                let mut x = items_left;
                if let Some(s) = save {
                    let r = egui::Rect::from_min_max(egui::pos2(x, cy - theme::SEGMENT_BTN_H * theme::HALF), egui::pos2(x + pill_w, cy + theme::SEGMENT_BTN_H * theme::HALF));
                    let colour = if s == SaveState::Saved { tk.success } else { tk.warning };
                    let dot = egui::pos2(r.left() + theme::SHELL_SAVE_DOT * theme::HALF, cy);
                    ui.painter().circle_filled(dot, theme::SHELL_SAVE_DOT * theme::HALF, colour);
                    ui.painter().text(egui::pos2(r.left() + theme::SHELL_SAVE_DOT + theme::SPACE_XS, cy), egui::Align2::LEFT_CENTER, s.label(), egui::FontId::proportional(small), tk.muted);
                    ui.interact(r, egui::Id::new("shell_save_state"), egui::Sense::hover()).on_hover_text(s.tip());
                    rects.push(("Saved".to_string(), r));
                    x = r.right() + bgap;
                }
                let mut undo_clicked: Option<bool> = None;
                if author {
                    let at = |x: f32, wd: f32| egui::Rect::from_min_max(egui::pos2(x, full.top()), egui::pos2(x + wd, full.bottom()));
                    let r = ui
                        .allocate_new_ui(egui::UiBuilder::new().max_rect(at(x, projects_w)).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                            ui.menu_button(projects_text.clone(), |ui| self.draw_menu_entries(ui, ctx, MenuKind::Project)).response.on_hover_text(w::PROJECTS_TIP)
                        })
                        .inner;
                    rects.push(("Projects".to_string(), r.rect));
                    x += projects_w + bgap;
                    let r = ui
                        .allocate_new_ui(egui::UiBuilder::new().max_rect(at(x, save_w)).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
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
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(theme::TEXT_HEADING), if can { tk.ink2 } else { tk.muted.gamma_multiply(theme::HALF) });
                        let resp = resp.on_hover_text(if can { tip } else { off });
                        if resp.clicked() {
                            undo_clicked = Some(redo);
                        }
                        rects.push((name.to_string(), r));
                        x = r.right() + theme::SPACE_XS;
                    }
                }
                if let Some(redo) = undo_clicked {
                    self.undo_or_redo(redo);
                }

                let r = ui
                    .allocate_new_ui(egui::UiBuilder::new().max_rect(search_rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| self.command_box(ui, search_w))
                    .inner;
                rects.push(("Search".to_string(), r.rect));

                // Author / Viewer
                ui.painter().rect(seg_rect, theme::RADIUS_CONTROL, tk.surface, theme::line(tk.border));
                let mut x = seg_rect.left();
                let mut picked: Option<AppMode> = None;
                for ((mode, label, tip), wd) in seg_labels.iter().zip(&seg_w) {
                    let r = egui::Rect::from_min_size(egui::pos2(x, seg_rect.top()), egui::vec2(*wd, seg_rect.height()));
                    x += wd;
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
                ui.painter().text(theme_rect.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(theme::TEXT_HEADING), if resp.hovered() { tk.ink } else { tk.muted });
                rects.push(("Theme".to_string(), theme_rect));
                if resp.clicked() {
                    self.run_command(ctx, CommandId::ToggleTheme);
                }

                // settings: a menu with the dialog, the zoom, help and about
                let r = ui
                    .allocate_new_ui(egui::UiBuilder::new().max_rect(gear_rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                        ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                        ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;
                        let btn = egui::Button::new(egui::RichText::new(theme::ph::GEAR_SIX).size(theme::TEXT_HEADING).color(tk.muted)).min_size(icon);
                        egui::menu::menu_custom_button(ui, btn, |ui| self.shell_settings_menu(ui, ctx)).response.on_hover_text("Settings")
                    })
                    .inner;
                rects.push(("Settings".to_string(), r.rect));
            });
        rects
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
