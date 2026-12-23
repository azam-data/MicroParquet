//! v6 S1: the top bar of the shell, which is also the window's title bar, drawn as the v6 prototype draws it (Pivotry-v6.html,
//! header). Left: the logo and app name (a click goes Home), "/", the project's name box, the Saved / Unsaved dot, then (Author
//! mode) Projects ▾, Save, Undo and Redo. Right: the round search (Ctrl+K), the Author / Viewer switch, the light / dark switch,
//! settings, and minimise, maximise and close (a Mac keeps its traffic lights on the left). The empty room between drags the
//! window. Every item is placed at a measured spot, so nothing overlaps at any window width: the search narrows first, then
//! the name box, then the app's name goes.

use super::words as w;
use crate::ui::emoji;
use crate::ui::prelude::*;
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
    let id = egui::Id::unique("shell_own_title_bar");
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

/// Text laid out in one of the prototype's fonts and sizes.
fn text(ui: &egui::Ui, s: &str, size: f32, family: egui::FontFamily, colour: egui::Color32) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_no_wrap(s.to_string(), egui::FontId::new(size, family), colour)
}

/// The name box's height: 12 px text with its line height, padding and border.
fn name_box_h() -> f32 {
    theme::TEXT_SHELL_NAME * theme::SHELL_LINE + 2.0 * theme::SHELL_NAME_PAD.y + 2.0
}

/// A pv-btn-xs (Projects ▾, Save): 11 px medium on the surface, a 1 px border, 5 px corners; the border darkens on hover.
fn xs_button<'a>(ctx: &egui::Context, label: &str, c: &super::ShellColours) -> egui::Button<'a> {
    // v6 G5: a label that starts with one of the prototype's emojis shows it as a colour picture
    let (lead, rest) = match emoji::lead(label) {
        Some((ch, rest)) => (Some(ch), rest),
        None => (None, label),
    };
    let words = egui::RichText::new(rest).size(theme::TEXT_SHELL_BTN).family(theme::family_medium()).color(c.text);
    let button = match lead.and_then(|ch| emoji::image(ctx, ch, emoji::width(theme::TEXT_SHELL_BTN))) {
        Some(img) => egui::Button::image_and_text(img, words),
        None => egui::Button::new(words),
    };
    button.fill(c.surface).stroke(theme::line(c.border)).corner_radius(theme::SHELL_BTN_RADIUS)
}

fn xs_button_w(ui: &egui::Ui, label: &str) -> f32 {
    let (lead, rest) = match emoji::lead(label) {
        Some((ch, rest)) => (Some(ch), rest),
        None => (None, label),
    };
    let ew = if lead.is_some() { emoji::width(theme::TEXT_SHELL_BTN) + ui.spacing().icon_spacing } else { 0.0 };
    text(ui, rest, theme::TEXT_SHELL_BTN, theme::family_medium(), egui::Color32::WHITE).size().x + ew + 2.0 * theme::SHELL_BTN_PAD.x + 2.0
}

fn xs_button_rect(x: f32, cy: f32, w: f32) -> egui::Rect {
    let h = theme::TEXT_SHELL_BTN * theme::SHELL_LINE + 2.0 * theme::SHELL_BTN_PAD.y + 2.0;
    egui::Rect::from_min_size(egui::pos2(x, cy - h * theme::HALF), egui::vec2(w, h))
}

/// The height of a pv-seg switch: its buttons' 11 px text with padding, the switch's padding and border.
pub(crate) fn seg_height() -> f32 {
    theme::TEXT_SHELL_BTN * theme::SHELL_LINE + 2.0 * theme::SHELL_SEG_BTN_PAD.y + 2.0 * theme::SHELL_SEG_PAD + 2.0
}

fn seg_button_w(ui: &egui::Ui, label: &str) -> f32 {
    let (lead, label) = match emoji::lead(label) {
        Some((ch, rest)) => (Some(ch), rest),
        None => (None, label),
    };
    let ew = if lead.is_some() { emoji::width(theme::TEXT_SHELL_BTN) + theme::EMOJI_GAP } else { 0.0 };
    ew + text(ui, label, theme::TEXT_SHELL_BTN, theme::family_medium(), egui::Color32::WHITE).size().x + 2.0 * theme::SHELL_SEG_BTN_PAD.x
}

pub(crate) fn seg_width(ui: &egui::Ui, labels: &[&str]) -> f32 {
    labels.iter().map(|l| seg_button_w(ui, l)).sum::<f32>() + theme::SHELL_SEG_GAP * (labels.len().saturating_sub(1)) as f32 + 2.0 * theme::SHELL_SEG_PAD + 2.0
}

/// A pv-seg switch in `rect`: the elevated track with a border, the active button on the surface with a small shadow. Returns
/// the button clicked, if any.
pub(crate) fn seg(ui: &mut egui::Ui, id: &str, rect: egui::Rect, items: &[(&str, bool)], tip: &str, c: &super::ShellColours) -> Option<usize> {
    seg_with(ui, id, rect, items, tip, c, false)
}

/// `seg`, where `on_too` also reports a click on the chosen item (the PDF page starts marking from it).
pub(crate) fn seg_with(ui: &mut egui::Ui, id: &str, rect: egui::Rect, items: &[(&str, bool)], tip: &str, c: &super::ShellColours, on_too: bool) -> Option<usize> {
    ui.painter().rect(rect, theme::SHELL_SEG_RADIUS, c.elevated, theme::line(c.border), egui::StrokeKind::Middle);
    let inner = rect.shrink(1.0 + theme::SHELL_SEG_PAD);
    let mut x = inner.left();
    let mut picked = None;
    ui.interact(rect, egui::Id::unique(id), egui::Sense::hover()).on_hover_text(tip);
    for (i, (label, on)) in items.iter().enumerate() {
        let r = egui::Rect::from_min_size(egui::pos2(x, inner.top()), egui::vec2(seg_button_w(ui, label), inner.height()));
        x = r.right() + theme::SHELL_SEG_GAP;
        let resp = ui.interact(r, egui::Id::unique((id, i)), egui::Sense::click());
        if *on {
            ui.painter().add(egui::epaint::Shadow { offset: [0, 1], blur: 2, spread: 0, color: c.shadow }.as_shape(r, theme::SHELL_SEG_BTN_RADIUS));
            ui.painter().rect_filled(r, theme::SHELL_SEG_BTN_RADIUS, c.surface);
        }
        let colour = if *on || resp.hovered() { c.text } else { c.text2 };
        match emoji::lead(label) {
            Some((ch, rest)) => {
                let side = emoji::width(theme::TEXT_SHELL_BTN);
                let g = text(ui, rest, theme::TEXT_SHELL_BTN, theme::family_medium(), colour);
                let x0 = r.center().x - (side + theme::EMOJI_GAP + g.size().x) * 0.5;
                emoji::paint(ui, ch, egui::Rect::from_min_size(egui::pos2(x0, r.center().y - side * 0.5), egui::vec2(side, side)));
                ui.painter().galley(egui::pos2(x0 + side + theme::EMOJI_GAP, r.center().y - g.size().y * 0.5), g, colour);
            }
            None => {
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *label, egui::FontId::new(theme::TEXT_SHELL_BTN, theme::family_medium()), colour);
            }
        }
        if resp.clicked() && (on_too || !*on) {
            picked = Some(i);
        }
    }
    picked
}

/// The prototype's logo: a rounded tile in the accent colour with a white "P".
pub fn paint_shell_logo(p: &egui::Painter, r: egui::Rect, accent: egui::Color32) {
    // drawn on the prototype's 24-unit grid
    let s = r.width() / 24.0;
    let at = |x: f32, y: f32| r.min + egui::vec2(x * s, y * s);
    let white = egui::Color32::WHITE;
    p.rect_filled(egui::Rect::from_min_max(at(2.0, 2.0), at(22.0, 22.0)), 5.5 * s, accent);
    // the stem, the bowl (round on its right) and the bowl's hole
    p.rect_filled(egui::Rect::from_min_max(at(7.5, 7.5), at(10.2, 16.5)), 0.0, white);
    p.rect_filled(egui::Rect::from_min_max(at(10.0, 7.5), at(16.2, 13.5)), egui::epaint::CornerRadiusF32 { nw: 0.0, sw: 0.0, ne: 3.0 * s, se: 3.0 * s }, white);
    p.rect_filled(egui::Rect::from_min_max(at(10.2, 9.7), at(13.8, 11.3)), egui::epaint::CornerRadiusF32 { nw: 0.0, sw: 0.0, ne: 0.8 * s, se: 0.8 * s }, accent);
}

/// A window with no system frame is resized from a thin band along its edges (not when maximised).
fn window_edges(ctx: &egui::Context) {
    if !WINDOW_BUTTONS || ctx.input(|i| i.viewport().maximized).unwrap_or(false) {
        return;
    }
    let screen = ctx.content_rect();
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

impl MicroParquetApp {
    /// The name the top bar shows next to the app's: the project, else the open file, else a plain line.
    pub(crate) fn shell_project_label(&self) -> String {
        if self.project.active {
            if self.project.name.trim().is_empty() {
                w::UNTITLED_PROJECT.to_string()
            } else {
                self.project.name.clone()
            }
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

    pub(crate) fn render_shell_top_bar(&mut self, ui: &mut egui::Ui) -> BarRects {
        let ctx = &ui.ctx().clone();
        sync_window_frame(ctx, true);
        window_edges(ctx);
        let c = super::shell_colours(self.dark_mode);
        let mut rects: BarRects = Vec::new();
        let margin = egui::epaint::MarginF32 { left: theme::SHELL_PAD_X + MAC_LIGHTS_W, right: if WINDOW_BUTTONS { 0.0 } else { theme::SHELL_PAD_X }, top: 0.0, bottom: 0.0 };
        egui::Panel::top("top_bar")
            .show_separator_line(false)
            .exact_size(theme::snap_px(ctx, theme::SHELL_TOP_BAR_H))
            .frame(egui::Frame::NONE.fill(c.surface).inner_margin(margin))
            .show(ui, |ui| {
                theme::bottom_border(ui, c.border);
                let full = ui.max_rect();
                // the bar is the window's title bar: drag it to move the window, double-click it to maximise or restore
                // (registered first, so every item on it takes its own clicks)
                let bar = ui.interact(ui.max_rect().expand2(egui::vec2(margin.left, 0.0)), egui::Id::unique("shell_bar_drag"), egui::Sense::click_and_drag());
                if bar.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if bar.double_clicked() {
                    toggle_maximised(ctx);
                }
                let gap = theme::SHELL_GAP;
                // (the bar's own height: egui's panel rect can run a point past it)
                let cy = full.top() + theme::SHELL_TOP_BAR_H * theme::HALF;
                let author = !self.shell6.mode.is_read_only();

                // right to left: the window buttons, settings, the theme switch, the Author / Viewer switch, then the search
                let mut right = if WINDOW_BUTTONS { self.window_buttons(ui, ctx, full, &mut rects) - gap } else { full.right() };
                // (28 px in the prototype's 38 px bar; the owner's 30 px bar leaves it 2 px each side)
                let gear = theme::SHELL_GEAR.min(theme::SHELL_TOP_BAR_H - 2.0 * theme::SHELL_SEG_PAD);
                let gear_rect = egui::Rect::from_center_size(egui::pos2(right - gear * theme::HALF, cy), egui::Vec2::splat(gear));
                right = gear_rect.left() - gap;
                let theme_items = [(theme::ph::SUN, !self.dark_mode), (theme::ph::MOON, self.dark_mode)];
                let theme_w = seg_width(ui, &theme_items.map(|(t, _)| t));
                let theme_rect = egui::Rect::from_min_max(egui::pos2(right - theme_w, cy - seg_height() * theme::HALF), egui::pos2(right, cy + seg_height() * theme::HALF));
                right = theme_rect.left() - gap;
                let mode_items = [(w::AUTHOR, self.shell6.mode == AppMode::Author), (w::VIEWER, self.shell6.mode == AppMode::Viewer)];
                let mode_w = seg_width(ui, &mode_items.map(|(t, _)| t));
                let mode_rect = egui::Rect::from_min_max(egui::pos2(right - mode_w, cy - seg_height() * theme::HALF), egui::pos2(right, cy + seg_height() * theme::HALF));
                let search_right = mode_rect.left() - gap;

                // left to right, measured first: the logo button (logo and app name), "/", the name box, the Saved dot, then
                // (Author mode) Projects ▾, Save, Undo and Redo
                let brand = text(ui, micro_parquet::edition::APP_NAME, theme::TEXT_SHELL_BRAND, theme::family_semibold(), c.text);
                let slash = text(ui, "/", theme::TEXT_SHELL_NAME, egui::FontFamily::Proportional, c.muted);
                let save = self.save_state();
                let save_g = save.map(|s| text(ui, s.label(), theme::TEXT_SHELL_SAVE, theme::family_medium(), c.muted));
                let pill_w = save_g.as_ref().map_or(0.0, |g| theme::SHELL_SAVE_DOT + theme::SHELL_SAVE_DOT_GAP + g.size().x);
                let projects_text = format!("{} \u{25be}", MenuKind::Project.label());
                let save_text = format!("{} {}", emoji::SAVE, w::SAVE);
                let projects_w = if author { xs_button_w(ui, &projects_text) } else { 0.0 };
                let save_w = if author { xs_button_w(ui, &save_text) } else { 0.0 };
                let share_w = if author { 0.0 } else { xs_button_w(ui, w::viewer::BUTTON) };
                let undo_w = if author { theme::SHELL_UNDO_LEAD + 2.0 * theme::SHELL_UNDO.x + theme::SHELL_UNDO_GAP } else { 0.0 };
                let items_w = if save.is_some() { gap + pill_w } else { 0.0 } + if author { 3.0 * gap + projects_w + save_w + undo_w } else { gap + share_w };
                let x0 = full.left();
                let logo_w = 2.0 * theme::SHELL_LOGO_PAD.x + theme::SHELL_LOGO;
                let brand_w = theme::SHELL_LOGO_GAP + brand.size().x;
                // a small window gives way in this order: the search narrows to its glass, the name box to its least, the
                // app's name goes, then the name box
                let mut over = (x0 + logo_w + brand_w + 2.0 * gap + slash.size().x + gap + theme::SHELL_NAME_W + items_w + gap + theme::SHELL_SEARCH.x - search_right).max(0.0);
                let mut take = |most: f32| {
                    let t = over.min(most);
                    over -= t;
                    t
                };
                let search_w = theme::SHELL_SEARCH.x - take(theme::SHELL_SEARCH.x - theme::SHELL_SEARCH_MIN_W);
                let mut name_w = theme::SHELL_NAME_W - take(theme::SHELL_NAME_W - theme::SHELL_NAME_MIN_W);
                let show_brand = take(brand_w) < brand_w * theme::HALF;
                name_w -= take(name_w);

                // the logo button: logo and app name, a click goes Home
                let logo_btn = egui::Rect::from_min_size(egui::pos2(x0, cy - (theme::SHELL_LOGO + 2.0 * theme::SHELL_LOGO_PAD.y) * theme::HALF), egui::vec2(logo_w + if show_brand { brand_w } else { 0.0 }, theme::SHELL_LOGO + 2.0 * theme::SHELL_LOGO_PAD.y));
                let resp = ui.interact(logo_btn, egui::Id::unique("shell_home"), egui::Sense::click()).on_hover_text(w::HOME_TIP);
                if resp.hovered() {
                    ui.painter().rect_filled(logo_btn, theme::SHELL_LOGO_RADIUS, c.hover);
                }
                let logo = egui::Rect::from_min_size(egui::pos2(x0 + theme::SHELL_LOGO_PAD.x, cy - theme::SHELL_LOGO * theme::HALF), egui::Vec2::splat(theme::SHELL_LOGO));
                paint_shell_logo(ui.painter(), logo, c.accent);
                rects.push(("Mark".to_string(), logo));
                if show_brand {
                    let r = egui::Rect::from_min_size(egui::pos2(logo.right() + theme::SHELL_LOGO_GAP, cy - brand.size().y * theme::HALF), brand.size());
                    ui.painter().galley(r.min, brand, c.text);
                    rects.push(("Name".to_string(), r));
                }
                if resp.clicked() {
                    self.activate_panel6(micro_parquet::shell6::Panel6::Home);
                }
                let mut x = logo_btn.right() + gap;
                ui.painter().galley(egui::pos2(x, cy - slash.size().y * theme::HALF), slash.clone(), c.muted);
                x += slash.size().x + gap;
                if name_w >= theme::SHELL_NAME_HIDE_W {
                    let r = self.shell_name_box(ui, egui::Rect::from_min_size(egui::pos2(x, cy - name_box_h() * theme::HALF), egui::vec2(name_w, name_box_h())), &c);
                    rects.push(("Project".to_string(), r));
                    x = r.right() + gap;
                }

                if let (Some(s), Some(g)) = (save, save_g) {
                    let r = egui::Rect::from_min_size(egui::pos2(x, cy - g.size().y * theme::HALF), egui::vec2(pill_w, g.size().y));
                    let dot = if s == SaveState::Saved { theme::SHELL_DOT_SAVED } else { theme::SHELL_DOT_UNSAVED };
                    ui.painter().circle_filled(egui::pos2(r.left() + theme::SHELL_SAVE_DOT * theme::HALF, cy), theme::SHELL_SAVE_DOT * theme::HALF, dot);
                    ui.painter().galley(egui::pos2(r.left() + theme::SHELL_SAVE_DOT + theme::SHELL_SAVE_DOT_GAP, r.top()), g, c.muted);
                    ui.interact(r, egui::Id::unique("shell_save_state"), egui::Sense::hover()).on_hover_text(s.tip());
                    rects.push(("Saved".to_string(), r));
                    x = r.right() + gap;
                }
                let mut undo_clicked: Option<bool> = None;
                if author {
                    let r = xs_button_rect(x, cy, projects_w);
                    let resp = ui
                        .scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                            ui.spacing_mut().button_padding = theme::SHELL_BTN_PAD;
                            ui.spacing_mut().interact_size.y = 0.0;
                            egui::containers::menu::MenuButton::from_button(xs_button(ctx, &projects_text, &c).min_size(r.size())).config(crate::ui::kit::overlays::menu_config()).ui(ui, |ui| self.draw_menu_entries(ui, ctx, MenuKind::Project)).0.on_hover_text(w::PROJECTS_TIP)
                        })
                        .inner;
                    rects.push(("Projects".to_string(), resp.rect));
                    x = r.right() + gap;
                    let r = xs_button_rect(x, cy, save_w);
                    let resp = ui
                        .scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                            ui.spacing_mut().button_padding = theme::SHELL_BTN_PAD;
                            ui.spacing_mut().interact_size.y = 0.0;
                            ui.add(xs_button(ctx, &save_text, &c).min_size(r.size())).on_hover_text(w::SAVE_TIP)
                        })
                        .inner;
                    rects.push(("Save".to_string(), resp.rect));
                    if resp.clicked() {
                        self.run_command(ctx, CommandId::ProjectSave);
                    }
                    x = r.right() + gap + theme::SHELL_UNDO_LEAD;
                    for (redo, glyph, tip, off, name) in [(false, theme::ph::ARROW_U_UP_LEFT, w::UNDO_TIP, w::NOTHING_TO_UNDO, "Undo"), (true, theme::ph::ARROW_U_UP_RIGHT, w::REDO_TIP, w::NOTHING_TO_REDO, "Redo")] {
                        let r = egui::Rect::from_min_size(egui::pos2(x, cy - theme::SHELL_UNDO.y * theme::HALF), theme::SHELL_UNDO);
                        let can = self.can_undo_or_redo(redo);
                        let resp = ui.interact(r, egui::Id::unique(("shell_undo", redo)), if can { egui::Sense::click() } else { egui::Sense::hover() });
                        if can && resp.hovered() {
                            ui.painter().rect_filled(r, theme::SHELL_LOGO_RADIUS, c.hover);
                        }
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(theme::TEXT_SHELL_UNDO), if can { c.text2 } else { c.muted.gamma_multiply(theme::HALF) });
                        if resp.on_hover_text(if can { tip } else { off }).clicked() {
                            undo_clicked = Some(redo);
                        }
                        rects.push((name.to_string(), r));
                        x = r.right() + theme::SHELL_UNDO_GAP;
                    }
                }
                if !author {
                    // Viewer mode: Share ▾ takes the place of the author's buttons (the prototype's #viewer-share-btn, primary)
                    let r = xs_button_rect(x, cy, share_w);
                    let resp = ui
                        .scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                            ui.spacing_mut().button_padding = theme::SHELL_BTN_PAD;
                            ui.spacing_mut().interact_size.y = 0.0;
                            let b = egui::Button::new(egui::RichText::new(w::viewer::BUTTON).size(theme::TEXT_SHELL_BTN).family(theme::family_medium()).color(egui::Color32::WHITE))
                                .fill(c.accent)
                                .stroke(theme::line(c.accent))
                                .corner_radius(theme::SHELL_BTN_RADIUS)
                                .min_size(r.size());
                            egui::containers::menu::MenuButton::from_button(b).config(crate::ui::kit::overlays::menu_config()).ui(ui, |ui| self.viewer_share_entries(ui, ctx)).0
                        })
                        .inner;
                    rects.push(("Viewer share".to_string(), resp.rect));
                }
                if let Some(redo) = undo_clicked {
                    self.undo_or_redo(redo);
                }

                let search_rect = egui::Rect::from_min_max(egui::pos2(search_right - search_w, cy - theme::SHELL_SEARCH.y * theme::HALF), egui::pos2(search_right, cy + theme::SHELL_SEARCH.y * theme::HALF));
                let r = self.shell_search_box(ui, search_rect, &c);
                rects.push(("Search".to_string(), r));

                if let Some(i) = seg(ui, "shell_mode", mode_rect, &mode_items, w::MODE_TIP, &c) {
                    self.set_shell_mode(if i == 0 { AppMode::Author } else { AppMode::Viewer });
                }
                rects.push(("Mode".to_string(), mode_rect));
                if let Some(i) = seg(ui, "shell_theme", theme_rect, &theme_items, w::THEME_TIP, &c) {
                    if (i == 1) != self.dark_mode {
                        self.run_command(ctx, CommandId::ToggleTheme);
                    }
                }
                rects.push(("Theme".to_string(), theme_rect));

                // settings: a menu with the dialog, the zoom, help and about
                let r = ui
                    .scope_builder(egui::UiBuilder::new().max_rect(gear_rect), |ui| {
                        let v = ui.visuals_mut();
                        v.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                        v.widgets.inactive.bg_stroke = egui::Stroke::NONE;
                        v.widgets.hovered.weak_bg_fill = c.hover;
                        v.widgets.hovered.bg_stroke = egui::Stroke::NONE;
                        v.widgets.active.bg_stroke = egui::Stroke::NONE;
                        ui.spacing_mut().button_padding = egui::Vec2::ZERO;
                        ui.spacing_mut().interact_size.y = 0.0;
                        let btn = egui::Button::new(egui::RichText::new(theme::ph::GEAR_SIX).size(theme::SHELL_GEAR_ICON).color(c.text2)).min_size(gear_rect.size()).corner_radius(theme::SHELL_GEAR_RADIUS);
                        egui::containers::menu::MenuButton::from_button(btn).config(crate::ui::kit::overlays::menu_config()).ui(ui, |ui| self.shell_settings_menu(ui, ctx)).0.on_hover_text(w::SETTINGS_TIP)
                    })
                    .inner;
                rects.push(("Settings".to_string(), r.rect));
            });
        rects
    }

    /// The project's name box ("/ ALCO_Deposits_FY26_Q4"): 12 px medium, a border on hover, editable in Author mode while a
    /// project is open. Enter or a click elsewhere renames the project; Esc keeps the old name.
    fn shell_name_box(&mut self, ui: &mut egui::Ui, rect: egui::Rect, c: &super::ShellColours) -> egui::Rect {
        let id = egui::Id::unique("shell_name_box");
        let buf_id = id.with("buf");
        let editable = self.project.active && !self.shell6.mode.is_read_only();
        let font = egui::FontId::new(theme::TEXT_SHELL_NAME, theme::family_medium());
        let mut buf: Option<String> = ui.data(|d| d.get_temp::<String>(buf_id)).filter(|_| editable);
        if let Some(text) = buf.as_mut() {
            ui.painter().rect(rect, theme::SHELL_NAME_RADIUS, c.surface, theme::line(c.accent), egui::StrokeKind::Middle);
            let te = egui::TextEdit::singleline(text).id(id).font(font).text_color(c.text)
                // (egui ignores `margin` beside `frame(NONE)`: the padding goes in the frame; the text sits mid-height)
                .frame(egui::Frame::NONE.inner_margin(theme::SHELL_NAME_PAD)).align(egui::Align2::LEFT_CENTER).min_size(rect.size()).desired_width(rect.width() - 2.0 * theme::SHELL_NAME_PAD.x);
            let resp = ui.put(rect, te);
            if !resp.has_focus() && !resp.lost_focus() {
                resp.request_focus();
            }
            if resp.lost_focus() {
                let cancelled = ui.input(|i| i.key_pressed(egui::Key::Escape));
                let typed = text.clone();
                ui.data_mut(|d| d.remove::<String>(buf_id));
                if !cancelled {
                    if let Err(e) = self.rename_project(&typed) {
                        self.status_message = e;
                    }
                }
            } else {
                ui.data_mut(|d| d.insert_temp(buf_id, text.clone()));
            }
            return rect;
        }
        let label = self.shell_project_label();
        let resp = ui.interact(rect, id.with("show"), if editable { egui::Sense::click() } else { egui::Sense::hover() });
        // the prototype's input: a 1 px border, 6 px corners, darker on hover
        ui.painter().rect_stroke(rect, theme::SHELL_NAME_RADIUS, theme::line(if editable && resp.hovered() { c.border_strong } else { c.border }), egui::StrokeKind::Middle);
        let mut job = egui::text::LayoutJob::single_section(label.clone(), egui::TextFormat::simple(font, c.text));
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 2.0 * theme::SHELL_NAME_PAD.x);
        let g = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter().galley(egui::pos2(rect.left() + theme::SHELL_NAME_PAD.x, rect.center().y - g.size().y * theme::HALF), g, c.text);
        let tip = if editable { format!("{label}\n{}", w::NAME_TIP) } else if self.project.active { label } else { format!("{label}\n{}", w::NAME_NO_PROJECT_TIP) };
        if resp.on_hover_text(tip).clicked() {
            ui.data_mut(|d| d.insert_temp(buf_id, self.project.name.clone()));
        }
        rect
    }

    /// The search button (Ctrl+K): round ends, the glass, "Search…" and the Ctrl+K key, as much as its width holds.
    fn shell_search_box(&mut self, ui: &mut egui::Ui, rect: egui::Rect, c: &super::ShellColours) -> egui::Rect {
        let resp = ui.interact(rect, egui::Id::unique("shell_search"), egui::Sense::click()).on_hover_text(w::SEARCH_TIP);
        ui.painter().rect(rect, rect.height() * theme::HALF, c.elevated, theme::line(if resp.hovered() { c.border_strong } else { c.border }), egui::StrokeKind::Middle);
        let p = ui.painter_at(rect);
        let glass_x = rect.left() + theme::SHELL_SEARCH_PAD_X;
        p.text(egui::pos2(glass_x, rect.center().y), egui::Align2::LEFT_CENTER, theme::ph::MAGNIFYING_GLASS, egui::FontId::proportional(theme::SHELL_SEARCH_ICON), c.muted);
        let hint_x = glass_x + theme::SHELL_SEARCH_ICON + theme::SHELL_LOGO_GAP;
        let mut hint_right = rect.right() - theme::SHELL_SEARCH_PAD_X;
        let key = text(ui, w::SEARCH_KEY, theme::TEXT_SHELL_KBD, egui::FontFamily::Monospace, c.muted);
        let hint = text(ui, w::SEARCH, theme::TEXT_SHELL_SEARCH, egui::FontFamily::Proportional, c.text2);
        let key_w = key.size().x + 2.0 * theme::SHELL_KBD_PAD_X;
        if hint_right - hint_x >= hint.size().x + theme::SHELL_GAP + key_w {
            let k = egui::Rect::from_min_max(egui::pos2(hint_right - key_w, rect.center().y - key.size().y * theme::HALF - 1.0), egui::pos2(hint_right, rect.center().y + key.size().y * theme::HALF + 1.0));
            p.rect(k, theme::RADIUS_SMALL, c.surface, theme::line(c.border), egui::StrokeKind::Middle);
            p.galley(k.center() - key.size() * theme::HALF, key, c.muted);
            hint_right = k.left() - theme::SHELL_GAP;
        }
        if hint_right - hint_x >= hint.size().x {
            p.galley(egui::pos2(hint_x, rect.center().y - hint.size().y * theme::HALF), hint, c.text2);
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
            let resp = ui.interact(r, egui::Id::unique(("shell_window", *name)), egui::Sense::click()).on_hover_text(*tip);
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
        if mode == AppMode::Author {
            self.project.viewer_only = false; // an author who switches over has an editable project again
        }
        if !self.shell6.active_panel.visible_in(mode) {
            self.activate_panel6(micro_parquet::shell6::Panel6::DashboardStudio);
        }
    }

    /// The settings menu of the top bar.
    fn shell_settings_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.spacing_mut().interact_size.y = theme::MENU_ROW_H;
        self.command_menu_item(ui, ctx, CommandId::Settings);
        let zoom_title = format!("Zoom  {}", crate::ui::zoom::percent_text(self.ui_zoom));
        crate::ui::kit::overlays::menu_button(ui, zoom_title, |ui| self.zoom_menu_contents(ui, ctx));
        #[cfg(feature = "banking")]
        {
            ui.separator();
            if ui.button("Switch to Classic layout").on_hover_text("The menu bar and side panel of earlier versions").clicked() {
                ui.close();
                self.use_shell6_rail = false;
                self.show_steps_sidebar = true;
                self.status_message = "Switched to Classic layout. Settings \u{25b8} Switch to 6-panel layout brings this one back.".to_string();
            }
        }
        ui.separator();
        if ui.button(format!("{}  Assistant (F1)", theme::ph::CHAT_CIRCLE_TEXT)).clicked() {
            ui.close();
            self.toggle_assistant();
        }
        if ui.button("Python packages\u{2026}").clicked() {
            ui.close();
            self.open_python_packages();
        }
        if ui.button(format!("{}  Design kit", theme::ph::PALETTE)).clicked() {
            ui.close();
            self.kit_gallery.open = true;
        }
        self.command_menu_item(ui, ctx, CommandId::About);
    }
}
