//! The single top bar (44 px): app mark, the menus File / Settings / Help, the toolbar of the current view (buttons and menus,
//! always with their labels), then the command search box at the far right. The three menus never fold; toolbar items that do
//! not fit fold (from the right) into a "»" menu, so nothing overlaps at any window width.

use crate::ui::prelude::*;
use micro_parquet::workspace::{self as ws, BarEntry, BarItem, MenuEntry, MenuKind, View};

/// The menus that are always there, left to right: the rest of the bar is the toolbar of the view. They never fold.
pub const MENUS: [&str; 3] = ["File", "Settings", "Help"];

/// How the bar is laid out: how many of the visible buttons (counted from the right) are in the
/// overflow menu "»", and how wide the search box is. Buttons always keep their labels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarPlan {
    pub folded: usize,
    pub search_w: f32,
}

impl BarPlan {
    /// True when the button at `index` of `n` visible ones is in the overflow menu.
    pub fn is_folded(&self, index: usize, n: usize) -> bool {
        index >= n.saturating_sub(self.folded)
    }
}

/// The states the bar goes through as the window gets narrower for `n` visible buttons: the number
/// folded, from none to all. A button keeps its label at every width; the rightmost ones fold into "»".
pub fn ladder(n: usize) -> Vec<usize> {
    (0..=n).collect()
}

/// Width of everything left of the search box when `folded` buttons are in "»".
fn left_width(fixed: f32, label_w: &[f32], groups: &[usize], overflow_w: f32, gap: f32, item_gap: f32, folded: usize) -> f32 {
    let n = label_w.len();
    let plan = BarPlan { folded, search_w: 0.0 };
    let mut w = fixed;
    let mut last_group = usize::MAX;
    let mut in_group = 0;
    for i in 0..n {
        if plan.is_folded(i, n) {
            continue;
        }
        if groups[i] != last_group {
            w += gap;
            last_group = groups[i];
            in_group = 0;
        }
        if in_group > 0 {
            w += item_gap;
        }
        in_group += 1;
        w += label_w[i];
    }
    if folded > 0 {
        w += gap + overflow_w;
    }
    w
}

/// Decides the state of the bar: the fewest buttons folded such that everything fits with the search
/// box at least `SEARCH_MIN_W` wide. `avail` is the width of the bar's content, `fixed` the mark and
/// the six menus, `label_w` / `groups` describe the visible buttons, `overflow_w` is the "»" button,
/// `gap` what lies between two groups and `item_gap` between two items. When even folding every
/// button does not fit, that is still the state: the menus are never folded.
pub fn plan_bar(avail: f32, fixed: f32, label_w: &[f32], groups: &[usize], overflow_w: f32, gap: f32, item_gap: f32) -> BarPlan {
    let states = ladder(label_w.len());
    let mut chosen = states[states.len() - 1];
    for folded in &states {
        if left_width(fixed, label_w, groups, overflow_w, gap, item_gap, *folded) + gap + theme::SEARCH_MIN_W <= avail {
            chosen = *folded;
            break;
        }
    }
    let left = left_width(fixed, label_w, groups, overflow_w, gap, item_gap, chosen);
    let room = avail - left - gap;
    BarPlan { folded: chosen, search_w: room.clamp(theme::SEARCH_ICON_W, theme::SEARCH_MAX_W) }
}

/// Width of a text in the body font.
pub(crate) fn text_w(ui: &egui::Ui, text: &str) -> f32 {
    ui.fonts(|f| {
        f.layout_no_wrap(text.to_owned(), egui::FontId::new(theme::TEXT_BASE, egui::FontFamily::Proportional), egui::Color32::WHITE)
            .size()
            .x
    })
}

/// Width of a button with this text.
pub(crate) fn button_w(ui: &egui::Ui, text: &str) -> f32 {
    text_w(ui, text) + 2.0 * ui.spacing().button_padding.x + theme::BAR_WIDTH_SLACK
}

/// The text of a toolbar item: its icon and its label; a menu has a small caret.
fn item_text(item: BarItem) -> String {
    match item {
        BarItem::Cmd(id) => {
            let label = crate::ui::commands::toolbar_label(id);
            let icon = crate::ui::commands::command_icon(id);
            if label.is_empty() {
                icon.to_string()
            } else {
                format!("{}  {}", icon, label)
            }
        }
        BarItem::Menu(kind) => format!("{} {}", kind.label(), theme::ph::CARET_DOWN),
    }
}

/// The widths the plan needs, measured with the fonts and spacing the bar is drawn with.
pub struct BarWidths {
    pub fixed: f32,
    pub label: Vec<f32>,
    pub groups: Vec<usize>,
    pub overflow: f32,
    pub gap: f32,
    pub item_gap: f32,
}

fn measure(ui: &egui::Ui, visible: &[BarEntry]) -> BarWidths {
    let sp = ui.spacing().item_spacing.x;
    let fixed = theme::APP_MARK_SIZE + MENUS.iter().map(|t| sp + button_w(ui, t)).sum::<f32>();
    BarWidths {
        fixed,
        label: visible.iter().map(|(item, _)| button_w(ui, &item_text(*item))).collect(),
        groups: visible.iter().map(|(_, g)| *g).collect(),
        overflow: button_w(ui, OVERFLOW_LABEL),
        gap: sp + theme::BAR_SEPARATOR_W + sp,
        item_gap: sp,
    }
}

/// The text of the overflow button.
pub const OVERFLOW_LABEL: &str = "\u{bb}";

/// The plan for a bar `avail` wide with these visible buttons, measured with `ui`'s fonts and spacing.
pub fn plan_for(ui: &egui::Ui, avail: f32, visible: &[BarEntry]) -> BarPlan {
    let w = measure(ui, visible);
    plan_bar(avail, w.fixed, &w.label, &w.groups, w.overflow, w.gap, w.item_gap)
}

/// A drawn item of the bar and where it is (tests check that none overlap).
pub type BarRects = Vec<(String, egui::Rect)>;

impl MicroParquetApp {
    /// The toolbar items of the current view that are switched on in Settings ▸ Toolbar & panels.
    pub(crate) fn visible_bar_items(&self) -> Vec<BarEntry> {
        ws::view_bar(self.ws.view)
            .into_iter()
            .filter(|(item, _)| match item {
                BarItem::Cmd(id) => !self.settings.toolbar_hidden.iter().any(|n| n == crate::ui::commands::toolbar_label(*id)),
                BarItem::Menu(_) => true,
            })
            .collect()
    }

    /// Draws the bar. Returns the rectangle of every item drawn.
    pub(crate) fn render_top_bar(&mut self, ctx: &egui::Context) -> BarRects {
        let tk = theme::active_tokens(self.dark_mode);
        let mut rects: BarRects = Vec::new();
        let visible = self.visible_bar_items();
        // v6 S1: the Classic layout has the system's title bar (on a Mac, the traffic lights sit at the bar's left end)
        crate::ui::v6::top_bar::sync_window_frame(ctx, false);
        let margin = egui::Margin { left: theme::SPACE_M + crate::ui::v6::top_bar::MAC_LIGHTS_W, right: theme::SPACE_M, top: 0.0, bottom: 0.0 };
        egui::TopBottomPanel::top("top_bar")
            .exact_height(theme::TOP_BAR_H)
            .frame(egui::Frame::none().fill(tk.surface).inner_margin(margin))
            .show(ctx, |ui| {
                theme::bottom_border(ui, tk.border);
                ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;
                ui.spacing_mut().item_spacing.x = theme::BAR_ITEM_GAP;
                ui.spacing_mut().button_padding.x = theme::BAR_BUTTON_PAD_X;
                let full = ui.max_rect();
                let plan = plan_for(ui, full.width(), &visible);
                let gap = ui.spacing().item_spacing.x;
                let search_rect = egui::Rect::from_min_max(egui::pos2(full.right() - plan.search_w, full.top()), full.max);
                let left_rect = egui::Rect::from_min_max(full.min, egui::pos2(search_rect.left() - gap, full.bottom()));
                ui.allocate_new_ui(
                    egui::UiBuilder::new().max_rect(left_rect).layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| self.draw_bar_left(ui, ctx, &plan, &visible, &mut rects),
                );
                let r = ui
                    .allocate_new_ui(
                        egui::UiBuilder::new().max_rect(search_rect).layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| self.command_box(ui, plan.search_w),
                    )
                    .inner;
                rects.push(("Search".to_string(), r.rect));
            });
        rects
    }

    /// The entries of a toolbar menu: compact rows (the Analyse menu holds the long banking list in sub-menus).
    pub(crate) fn draw_menu_entries(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, kind: MenuKind) {
        ui.spacing_mut().interact_size.y = theme::MENU_ROW_H;
        ui.spacing_mut().item_spacing.y = 0.0;
        for e in ws::menu_entries(kind) {
            match e {
                MenuEntry::Cmd(id) => self.command_menu_item(ui, ctx, id),
                MenuEntry::Sub(name, ids) => {
                    ui.menu_button(name, |ui| {
                        ui.spacing_mut().interact_size.y = theme::MENU_ROW_H;
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for id in ids {
                            self.command_menu_item(ui, ctx, id);
                        }
                    });
                }
                MenuEntry::Separator => {
                    ui.separator();
                }
            }
        }
    }

    fn draw_bar_left(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, plan: &BarPlan, visible: &[BarEntry], rects: &mut BarRects) {
        // app mark
        let (rect, _) = ui.allocate_exact_size(egui::vec2(theme::APP_MARK_SIZE, theme::APP_MARK_SIZE), egui::Sense::hover());
        theme::paint_app_logo(ui.painter(), rect);
        rects.push(("Mark".to_string(), rect));

        // the menus: File, Settings, Help (they never fold)
        let r = self.file_menu(ui, ctx);
        rects.push(("File".to_string(), r.rect));
        let r = self.settings_menu(ui, ctx);
        rects.push(("Settings".to_string(), r.rect));
        let r = ui
            .menu_button("Help", |ui| {
                if ui.button("Assistant (F1)").clicked() {
                    ui.close_menu();
                    self.toggle_assistant();
                }
                if ui.button("Design kit").clicked() {
                    ui.close_menu();
                    self.kit_gallery.open = true;
                }
                if ui.button(format!("About {}", micro_parquet::edition::APP_NAME)).clicked() {
                    ui.close_menu();
                    self.show_about = true;
                }
            })
            .response;
        rects.push(("Help".to_string(), r.rect));
        self.draw_bar_items(ui, ctx, plan, visible, rects, true);
    }

    /// The view's toolbar items (those that are not folded, then "»" with the folded ones): in the Classic bar after the
    /// menus, and in the new shell as the panel's own toolbar row (R6).
    fn draw_bar_items(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, plan: &BarPlan, visible: &[BarEntry], rects: &mut BarRects, lead_line: bool) {
        let tk = theme::active_tokens(self.dark_mode);
        // the view's items that are not folded, group by group, each group after a thin line
        let n = visible.len();
        let mut first = true;
        let mut last_group = usize::MAX;
        for (i, (item, group)) in visible.iter().enumerate() {
            if plan.is_folded(i, n) {
                continue;
            }
            if *group != last_group {
                // (the panel toolbar starts with its first button, not with a line)
                if lead_line || !first {
                    bar_separator(ui, tk.border);
                }
                last_group = *group;
            }
            first = false;
            match item {
                BarItem::Cmd(id) => {
                    let r = self.toolbar_button(ui, ctx, *id);
                    rects.push((format!("{:?}", id), r.rect));
                }
                BarItem::Menu(kind) => {
                    let r = ui.menu_button(item_text(*item), |ui| self.draw_menu_entries(ui, ctx, *kind)).response;
                    rects.push((kind.label().to_string(), r.rect));
                }
            }
        }

        // "»": the items that were folded, each as a menu item
        if plan.folded > 0 {
            bar_separator(ui, tk.border);
            let folded: Vec<BarItem> = visible.iter().enumerate().filter(|(i, _)| plan.is_folded(*i, n)).map(|(_, (item, _))| *item).collect();
            let r = ui
                .menu_button(OVERFLOW_LABEL, |ui| {
                    // the overflow menu has the labels the buttons had
                    for item in &folded {
                        match item {
                            BarItem::Cmd(id) => self.command_menu_item_titled(ui, ctx, *id, crate::ui::commands::toolbar_label(*id)),
                            BarItem::Menu(kind) => {
                                ui.menu_button(kind.label(), |ui| self.draw_menu_entries(ui, ctx, *kind));
                            }
                        }
                    }
                })
                .response
                .on_hover_text("More toolbar buttons");
            rects.push(("Overflow".to_string(), r.rect));
        }
    }
}

/// A thin vertical line between two groups.
fn bar_separator(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(theme::BAR_SEPARATOR_W, theme::BAR_SEPARATOR_H), egui::Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), theme::line(color));
}

// ------------------------------------------------------------------------------------------------- R6: the new shell

/// R6: the fewest toolbar items folded into "»" so that a panel toolbar `avail` wide holds the rest.
pub fn plan_panel_toolbar(avail: f32, w: &BarWidths) -> BarPlan {
    let states = ladder(w.label.len());
    let mut chosen = states[states.len() - 1];
    for folded in &states {
        // (the first group has no line before it in the panel toolbar)
        if left_width(0.0, &w.label, &w.groups, w.overflow, w.gap, w.item_gap, *folded) - w.gap <= avail {
            chosen = *folded;
            break;
        }
    }
    BarPlan { folded: chosen, search_w: 0.0 }
}

impl MicroParquetApp {
    /// R6: the panel the new shell shows a toolbar row for (Data, Visuals and Model: the commands the old menu bar held
    /// for them); `None` for the others.
    pub(crate) fn panel_toolbar_items(&self) -> Option<Vec<BarEntry>> {
        use micro_parquet::commands::CommandId as I;
        use micro_parquet::shell6::Panel6;
        if !matches!(self.shell6.active_panel, Panel6::Data | Panel6::Visuals | Panel6::Model) {
            return None;
        }
        // the toolbar items switched on in Settings (v6 S1: the Projects menu is in the top bar)
        let mut v: Vec<BarEntry> = ws::shell_panel_bar(self.shell6.active_panel)?;
        v.retain(|(item, _)| match item {
            BarItem::Cmd(id) => !self.settings.toolbar_hidden.iter().any(|n| n == crate::ui::commands::toolbar_label(*id)),
            BarItem::Menu(_) => true,
        });
        match self.ws.view {
            // the side panel (Chart, Analytics) is in Data only: its buttons are there
            View::Report => v.retain(|(item, _)| !matches!(item, BarItem::Cmd(I::ToggleChart | I::ToggleAnalytics))),
            View::Data => {
                let g = v.iter().map(|(_, g)| *g).max().unwrap_or(0);
                v.push((BarItem::Cmd(I::ToggleAnalytics), g));
            }
            _ => {}
        }
        if v.is_empty() {
            None
        } else {
            Some(v)
        }
    }

    /// R6: the toolbar row of the Data, Visuals or Model panel, under the tab strip. Buttons that do not fit fold into "»".
    pub(crate) fn render_panel_toolbar(&mut self, ctx: &egui::Context) -> BarRects {
        let mut rects: BarRects = Vec::new();
        let Some(visible) = self.panel_toolbar_items() else {
            return rects;
        };
        let tk = theme::active_tokens(self.dark_mode);
        egui::TopBottomPanel::top("panel_toolbar")
            .exact_height(theme::PANEL_TOOLBAR_H)
            .frame(egui::Frame::none().fill(tk.surface).inner_margin(egui::Margin::symmetric(theme::SPACE_M, 0.0)))
            .show(ctx, |ui| {
                theme::bottom_border(ui, tk.border);
                ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;
                ui.spacing_mut().item_spacing.x = theme::BAR_ITEM_GAP;
                ui.spacing_mut().button_padding.x = theme::BAR_BUTTON_PAD_X;
                let full = ui.max_rect();
                let w = measure(ui, &visible);
                let plan = plan_panel_toolbar(full.width(), &w);
                ui.allocate_new_ui(
                    egui::UiBuilder::new().max_rect(full).layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| self.draw_bar_items(ui, ctx, &plan, &visible, &mut rects, false),
                );
            });
        rects
    }
}
