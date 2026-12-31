//! A protected viewer file on the screen: the window that asks its password, and the page that shows it. The file has the whole
//! window: its dashboard pages under a bar with its name and "Close file", and no Author mode, menu, save or data page.

use super::top_bar::{one_button, one_width, paint_shell_logo, seg_height, text, toggle_maximised, window_edges, xs_button, xs_button_rect, xs_button_w, MAC_LIGHTS_W, WINDOW_BUTTONS};
use super::words::viewer_file as w;
use crate::ui::dashboard::{DashboardUi, FilterValues, Resolved};
use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::dashboard::{DashItem, DashItemKind, ItemSource};
use micro_parquet::jobs::{JobId, JobKey};
use micro_parquet::shell6::{AppMode, Panel6};
use micro_parquet::viewer_file::{file, HeldItem};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// A password being typed: never shown, and never in a debug print.
#[derive(Default, Clone)]
pub struct PasswordBox(pub String);

impl std::fmt::Debug for PasswordBox {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("(password)")
    }
}

impl PasswordBox {
    pub fn show(&mut self, ui: &mut egui::Ui, name: &str) -> egui::Response {
        kit::label(ui, name);
        ui.add(egui::TextEdit::singleline(&mut self.0).password(true).desired_width(f32::INFINITY))
    }
}

/// The window that asks the password of a file.
#[derive(Debug, Default)]
pub struct AskDlg {
    pub path: PathBuf,
    pub password: PasswordBox,
    pub busy: bool,
    pub message: String,
    pub job: Option<JobId>,
    pub rects: Vec<(String, egui::Rect)>,
}

/// The file that is open, and what the app goes back to when it closes.
#[derive(Debug)]
pub struct OpenFile {
    pub title: String,
    pub saved_at: String,
    pub exports: bool,
    pub items: BTreeMap<String, Result<Arc<HeldItem>, String>>,
    mode: AppMode,
    currency: String,
    decimals: usize,
    pub rects: super::top_bar::BarRects,
}

impl MicroParquetApp {
    /// Asks for the password. What is open now stays open until the file is unlocked.
    pub(crate) fn ask_viewer_password(&mut self, path: PathBuf) {
        self.shell6.viewer_save = None;
        self.shell6.viewer_ask = Some(AskDlg { path, ..Default::default() });
    }

    pub(crate) fn render_viewer_ask(&mut self, ctx: &egui::Context) {
        let Some(mut a) = self.shell6.viewer_ask.take() else { return };
        let (mut open, mut go, mut cancel) = (true, false, super::small_window::esc_closes(ctx));
        let mut rects = Vec::new();
        let title = if micro_parquet::project_data::is_data_file(&a.path) { super::words::project_data::OPEN_WINDOW } else { w::OPEN_WINDOW };
        theme::modal(title).small().open(&mut open).show(ctx, |m| {
            m.body(|ui| {
                let name = a.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                ui.add(egui::Label::new(theme::mono(name)).truncate()).on_hover_text(a.path.display().to_string());
                kit::gap(ui);
                let r = ui.add_enabled_ui(!a.busy, |ui| a.password.show(ui, w::PASSWORD)).inner;
                rects.push(("Password".to_string(), r.rect));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    go = true;
                } else if !a.busy && ui.memory(|m| m.focused().is_none()) {
                    r.request_focus();
                }
                kit::gap(ui);
                if a.message.is_empty() {
                    kit::note(ui, w::ASK_AUTHOR);
                } else {
                    kit::strip(ui, kit::Tone::Stopped, &a.message);
                }
            });
            let problem = if a.busy { Some(w::WORKING) } else { a.password.0.is_empty().then_some(w::TYPE_PASSWORD) };
            m.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    go |= kit::main_button(ui, if a.busy { w::OPENING } else { w::OPEN }, problem);
                    rects.push(("Open".to_string(), ui.min_rect()));
                    let b = ui.button(kit::words::CANCEL);
                    cancel |= b.clicked();
                    rects.push(("Cancel".to_string(), b.rect));
                });
            });
        });
        a.rects = rects;
        if cancel || !open {
            if let Some(id) = a.job {
                self.jobs.cancel(id);
            }
            return;
        }
        if go && !a.busy && !a.password.0.is_empty() {
            self.viewer_unlock(&mut a);
        }
        self.shell6.viewer_ask = Some(a);
    }

    pub(crate) fn viewer_unlock(&mut self, a: &mut AskDlg) {
        a.busy = true;
        a.message.clear();
        let (path, password) = (a.path.clone(), a.password.0.clone());
        if micro_parquet::project_data::is_data_file(&path) {
            let temp = self.paths.temp_dir.clone();
            a.job = Some(self.jobs.submit(JobKey::unique(JobKind::ViewerFile), "Opening the project", true, move |ctx| Ok(JobOutput::ProjectDataOpened(Box::new(micro_parquet::project_data::open(&path, &password, &temp, ctx)?)))));
            return;
        }
        a.job = Some(self.jobs.submit(JobKey::unique(JobKind::ViewerFile), "Opening the viewer file", false, move |_| Ok(JobOutput::ViewerOpened(Box::new(file::open(&path, &password)?)))));
    }

    /// The file is unlocked: what was open closes, and the file's pages take the window.
    pub(crate) fn apply_viewer_opened(&mut self, pack: file::Pack) {
        // (cancelled while it was being unlocked)
        if self.shell6.viewer_ask.take().is_none() {
            return;
        }
        let (mode, currency, decimals) = (self.shell6.mode, micro_parquet::numfmt::currency(), self.global_decimals);
        self.project_close();
        let items = pack.items();
        let m = pack.manifest;
        self.active_tool = ActiveToolModal::None;
        self.command_open = false;
        self.dashboard_ui = DashboardUi { open: true, ..Default::default() };
        for (page, f) in m.dashboard.pages.iter().flat_map(|p| p.filters.iter().map(move |f| (p, f))) {
            // the values are in the file (none when no card of it follows the filter): nothing is read for them
            let v = m.filters.get(&file::key(&page.id, &f.id)).cloned().unwrap_or_default();
            self.dashboard_ui.values.insert(f.id.clone(), FilterValues { sig: w::FILE_TYPE.to_string(), values: v.values, truncated: v.truncated, ..Default::default() });
        }
        self.project.dashboard = Some(m.dashboard);
        micro_parquet::numfmt::set_currency(&m.shown.currency);
        self.global_decimals = m.shown.decimals;
        self.shell6.viewer_file = Some(OpenFile { title: m.title, saved_at: m.saved_at, exports: m.exports, items, mode, currency, decimals, rects: Vec::new() });
        self.shell6.mode = AppMode::Viewer;
        self.activate_panel6(Panel6::DashboardStudio);
        self.dashboard_ui.open = true;
        self.status_message = w::OPENED.to_string();
    }

    /// Back to an empty app, in the mode it was in before.
    pub(crate) fn close_viewer_file(&mut self) {
        let Some(f) = self.shell6.viewer_file.take() else { return };
        self.project.dashboard = None;
        self.dashboard_ui = Default::default();
        micro_parquet::numfmt::set_currency(&f.currency);
        self.global_decimals = f.decimals;
        self.shell6.mode = f.mode;
        self.activate_panel6(Panel6::Home);
        self.status_message = w::CLOSED.to_string();
    }

    /// Whether the dashboard may be exported: always, but for a viewer file whose author did not allow it.
    pub(crate) fn exports_allowed(&self) -> bool {
        self.shell6.viewer_file.as_ref().is_none_or(|f| f.exports)
    }

    /// While a viewer file is open: the item from the file, or why it is not in it.
    pub(crate) fn viewer_file_item(&self, item: &DashItem) -> Option<Result<Resolved, String>> {
        let f = self.shell6.viewer_file.as_ref()?;
        if matches!(item.kind, DashItemKind::Text(_) | DashItemKind::Image(_) | DashItemKind::Slicer(_)) {
            return None;
        }
        let page = self.project.dashboard.as_ref()?.pages.iter().find(|p| p.items.iter().any(|i| i.id == item.id))?;
        Some(match f.items.get(&file::key(&page.id, &item.id)) {
            Some(Ok(h)) => Ok(Resolved { data_tab: h.saved.data_tab.clone(), scale: h.saved.scale.clone(), title: h.saved.title.clone(), source: ItemSource::Protected(h.clone()) }),
            Some(Err(why)) => Err(why.clone()),
            None => Err(w::NOTHING_OPEN.to_string()),
        })
    }

    /// The whole window while a viewer file is open.
    pub(crate) fn render_viewer_file(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        self.update_window_title(ctx);
        let (rects, close) = self.viewer_file_bar(ui);
        if let Some(f) = self.shell6.viewer_file.as_mut() {
            f.rects = rects;
        }
        self.render_status_bar(ui);
        let mut area = ui.available_rect_before_wrap();
        area.set_top(area.top().max(theme::SHELL_TOP_BAR_H + theme::TAB_STRIP_H));
        theme::set_dialog_area(ctx, area);
        theme::set_central_area(ctx, ui.available_rect_before_wrap());
        let tk = theme::active_tokens(self.dark_mode);
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(tk.bg).inner_margin(theme::MARGIN_CENTRAL)).show(ui, |ui| self.render_dashboard_main(ui));
        self.render_messages(ctx);
        self.render_quit_guard(ctx);
        if close {
            self.close_viewer_file();
        }
    }

    /// The bar: the app's logo, the file's name and date, then "Close file", light or dark, and the window's buttons.
    fn viewer_file_bar(&mut self, ui: &mut egui::Ui) -> (super::top_bar::BarRects, bool) {
        let ctx = &ui.ctx().clone();
        window_edges(ctx);
        let c = super::shell_colours(self.dark_mode);
        let mut rects = Vec::new();
        let mut close = false;
        let (title, saved) = self.shell6.viewer_file.as_ref().map(|f| (f.title.clone(), f.saved_at.clone())).unwrap_or_default();
        let margin = egui::epaint::MarginF32 { left: theme::SHELL_PAD_X + MAC_LIGHTS_W, right: if WINDOW_BUTTONS { 0.0 } else { theme::SHELL_PAD_X }, top: 0.0, bottom: 0.0 };
        egui::Panel::top("top_bar").show_separator_line(false).exact_size(theme::snap_px(ctx, theme::SHELL_TOP_BAR_H)).frame(egui::Frame::NONE.fill(c.surface).inner_margin(margin)).show(ui, |ui| {
            theme::bottom_border(ui, c.border);
            let full = ui.max_rect();
            let bar = ui.interact(full.expand2(egui::vec2(margin.left, 0.0)), egui::Id::unique("shell_bar_drag"), egui::Sense::click_and_drag());
            if bar.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if bar.double_clicked() {
                toggle_maximised(ctx);
            }
            let gap = theme::SHELL_GAP;
            let cy = full.top() + theme::SHELL_TOP_BAR_H * theme::HALF;
            let mut right = if WINDOW_BUTTONS { self.window_buttons(ui, ctx, full, &mut rects) - gap } else { full.right() };
            let (sun, moon) = (theme::ph::SUN, theme::ph::MOON);
            let half = seg_height() * theme::HALF;
            let r = egui::Rect::from_min_max(egui::pos2(right - one_width(ui, &[sun, moon]), cy - half), egui::pos2(right, cy + half));
            if one_button(ui, "viewer_file_theme", r, if self.dark_mode { moon } else { sun }, w::THEME_TIP, &c) {
                self.dark_mode = !self.dark_mode;
                theme::apply_ui_theme(ctx, self.dark_mode, self.ui_zoom);
            }
            rects.push(("Theme".to_string(), r));
            right = r.left() - gap;
            let width = xs_button_w(ui, w::CLOSE);
            let r = xs_button_rect(right - width, cy, width);
            let b = ui
                .scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                    ui.spacing_mut().button_padding = theme::SHELL_BTN_PAD;
                    ui.spacing_mut().interact_size.y = 0.0;
                    ui.add(xs_button(ctx, w::CLOSE, &c).min_size(r.size()))
                })
                .inner;
            close = b.clicked();
            rects.push(("Close file".to_string(), b.rect));
            right = r.left() - gap;

            let logo = egui::Rect::from_min_size(egui::pos2(full.left() + theme::SHELL_LOGO_PAD.x, cy - theme::SHELL_LOGO * theme::HALF), egui::Vec2::splat(theme::SHELL_LOGO));
            paint_shell_logo(ui.painter(), logo, c.accent);
            let badge = text(ui, &format!("{} {saved}", w::BADGE), theme::TEXT_SHELL_SAVE, theme::family_medium(), c.muted);
            let left = logo.right() + gap;
            let room = (right - left - badge.size().x - gap).max(0.0);
            let mut job = egui::text::LayoutJob::simple_singleline(title, egui::FontId::new(theme::TEXT_SHELL_BRAND, theme::family_semibold()), c.text);
            job.wrap = egui::text::TextWrapping::truncate_at_width(room);
            let name = ui.fonts_mut(|f| f.layout_job(job));
            let nr = egui::Rect::from_min_size(egui::pos2(left, cy - name.size().y * theme::HALF), name.size());
            ui.painter().galley(nr.min, name, c.text);
            rects.push(("Name".to_string(), nr));
            let br = egui::Rect::from_min_size(egui::pos2(nr.right() + gap, cy - badge.size().y * theme::HALF), badge.size());
            if br.right() <= right {
                ui.painter().galley(br.min, badge, c.muted);
                ui.interact(br, egui::Id::unique("viewer_file_badge"), egui::Sense::hover()).on_hover_text(w::BADGE_TIP);
                rects.push(("Badge".to_string(), br));
            }
        });
        (rects, close)
    }
}
