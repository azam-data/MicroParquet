//! v6 D6: the Data page's body as the v6 prototype lays it out (Pivotry-v6.html, `renderDataStudio`): the Queries & Sources pane
//! on the left (one entry per table, in place of the old tab strip), the optional Filter Bar under the ribbon, and the grid on the
//! canvas. The control column moved to the status bar (click "Control [Balance]") and the paging to a slim row under the grid,
//! shown only when the table has more rows than one page.

use super::ShellColours;
use crate::ui::prelude::*;

/// The page's own state (in `Shell6Ui`).
#[derive(Debug)]
pub struct DataPageUi {
    /// The Queries & Sources pane is open (the prototype opens with it).
    pub sources: bool,
    /// The Filter Bar is open.
    pub filter_bar: bool,
    /// The Filter Bar's column ("" = the selected column, else the first) and its words.
    pub filter_col: String,
    pub filter_text: String,
    /// Where the pane drew each table (for the tests), by tab index.
    pub source_rects: Vec<(usize, egui::Rect)>,
    /// v6 T2: Quality, Distribution, Formula Bar and the grid's zoom.
    pub view: super::data_view::DataView,
}

impl Default for DataPageUi {
    fn default() -> Self {
        Self { sources: true, filter_bar: false, filter_col: String::new(), filter_text: String::new(), source_rects: Vec::new(), view: Default::default() }
    }
}

/// The wording of the page body.
pub mod words {
    pub const SOURCES_HEAD: &str = "QUERIES & SOURCES";
    pub const SOURCES_PLUS_TIP: &str = "Open a file as a new table";
    pub const ROWS: &str = "rows";
    pub const FILTER: &str = "Filter:";
    pub const FILTER_HINT: &str = "Contains text or value\u{2026}";
    pub const FILTER_TIP: &str = "Press Enter to add a filter step: keep the rows whose value contains these words";
    pub const FILTER_CLEAR: &str = "Clear";
    pub const FILTER_ADD: &str = "+ Add condition";
    pub const ROWS_SHOWN: &str = "rows shown";
    pub const CONTROL_TIP: &str = "The control column: its total is checked against the source after every step. Click to change it.";
    pub const CONTROL_NONE: &str = "Control: none";
}

impl MicroParquetApp {
    /// The Data page is the one on screen in the new shell.
    pub(crate) fn data_page6(&self) -> bool {
        self.use_shell6_rail && self.shell6.active_panel == micro_parquet::shell6::Panel6::Data
    }

    /// The Queries & Sources pane (`aside.w-[196px]`): every table of the Data page, its kind and rows; a click opens it,
    /// a right-click has the table's menu (rename, duplicate, send to report, close …), double-click renames.
    pub(crate) fn render_sources_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        if !self.data_page6() || !self.shell6.data.sources {
            return;
        }
        let listed = self.visible_tab_indexes(micro_parquet::workspace::View::Data);
        if listed.is_empty() {
            return;
        }
        let c = super::shell_colours(self.dark_mode);
        let cards = self.model_cards();
        let mut select: Option<usize> = None;
        let mut pick: Option<crate::ui::tabs::TabPick> = None;
        let mut rename: Option<(u64, Option<String>)> = None;
        let mut open_file = false;
        let mut rects: Vec<(usize, egui::Rect)> = Vec::new();
        egui::Panel::left("data_sources6")
            .exact_size(theme::snap_px(ctx, theme::DP_SRC_W))
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(c.surface))
            .show(ui, |ui| {
                let full = ui.max_rect();
                ui.painter().vline(full.right() - 0.5, full.y_range(), egui::Stroke::new(1.0_f32, c.border));
                // the head: QUERIES & SOURCES and ＋
                let head = egui::Rect::from_min_size(full.min, egui::vec2(full.width() - 1.0, theme::DP_SRC_HEAD_H));
                ui.painter().hline(head.x_range(), head.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
                let head_font = egui::FontId::new(theme::DP_SRC_HEAD_TEXT, theme::family_semibold());
                let mut x = head.left() + theme::DP_SRC_HEAD_PAD_X;
                for ch in words::SOURCES_HEAD.chars() {
                    let g = ui.painter().layout_no_wrap(ch.to_string(), head_font.clone(), c.muted);
                    let w = g.size().x;
                    ui.painter().galley(egui::pos2(x, head.center().y - g.size().y * 0.5), g, c.muted);
                    x += w + theme::DP_SRC_HEAD_TRACKING;
                }
                let plus_rect = egui::Rect::from_center_size(egui::pos2(head.right() - theme::DP_SRC_HEAD_PAD_X - theme::DP_SRC_PLUS_W * 0.5, head.center().y), egui::vec2(theme::DP_SRC_PLUS_W, theme::DP_SRC_PLUS_W));
                let plus = ui.interact(plus_rect, egui::Id::unique("data_sources6_plus"), egui::Sense::click());
                if plus.hovered() {
                    ui.painter().rect_filled(plus_rect, theme::RIBBON_MENU_ITEM_RADIUS, c.hover);
                }
                ui.painter().text(plus_rect.center(), egui::Align2::CENTER_CENTER, "+", egui::FontId::proportional(theme::DP_SRC_NAME_TEXT), c.accent);
                if plus.on_hover_text(words::SOURCES_PLUS_TIP).clicked() {
                    open_file = true;
                }
                rects.push((usize::MAX, plus_rect));
                // the tables
                let list = egui::Rect::from_min_max(egui::pos2(full.left(), head.bottom()), egui::pos2(full.right() - 1.0, full.bottom()));
                let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(list.shrink(theme::DP_SRC_LIST_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
                egui::ScrollArea::vertical().id_salt("data_sources6_list").auto_shrink([false, false]).show(&mut lui, |ui| {
                    ui.spacing_mut().item_spacing.y = theme::DP_SRC_ITEM_GAP;
                    for idx in listed.iter().copied() {
                        let Some(t) = self.tabs.get(idx) else { continue };
                        let active = idx == self.active_tab;
                        let key = self.project.keys.get(&t.id).cloned().unwrap_or_else(|| format!("#{}", t.id));
                        let kind = cards.iter().find(|k| k.key == key).map(|k| k.kind.word()).unwrap_or(super::words::model::TABLE);
                        let rows = t.totals.rows.map(|n| format_with_commas(n as f64, 0)).unwrap_or_else(|| "\u{2026}".to_string());
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::DP_SRC_ITEM_H), egui::Sense::click());
                        rects.push((idx, r));
                        let fill = if active { c.accent_soft } else if resp.hovered() { c.hover } else { egui::Color32::TRANSPARENT };
                        ui.painter().rect_filled(r, theme::DP_SRC_ITEM_RADIUS, fill);
                        let inner = r.shrink2(egui::vec2(theme::DP_SRC_ITEM_PAD_X, 0.0));
                        let name_font = egui::FontId::new(theme::DP_SRC_NAME_TEXT, if active { theme::family_semibold() } else { egui::FontFamily::Proportional });
                        let nick = self.project.nicknames.get(&t.id).map(|n| format!(" \u{b7} {n}")).unwrap_or_default();
                        let sub = format!("{kind} \u{b7} {rows} {}{nick}", words::ROWS);
                        let renaming = self.tab_rename.as_ref().is_some_and(|x| x.tab_id == t.id);
                        let name_h = theme::DP_SRC_NAME_TEXT * theme::DP_LINE;
                        let sub_h = theme::DP_SRC_SUB_TEXT * theme::DP_LINE;
                        let top = r.center().y - (name_h + sub_h) * 0.5;
                        let name_rect = egui::Rect::from_min_size(egui::pos2(inner.left(), top), egui::vec2(inner.width(), name_h));
                        if renaming {
                            let mut buf = self.tab_rename.as_ref().map(|x| x.text.clone()).unwrap_or_default();
                            let edit = ui.put(name_rect, egui::TextEdit::singleline(&mut buf).font(name_font.clone()).frame(egui::Frame::NONE));
                            if let Some(x) = self.tab_rename.as_mut() {
                                x.text = buf.clone();
                                if !x.focused {
                                    edit.request_focus();
                                    x.focused = true;
                                }
                            }
                            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                rename = Some((t.id, None));
                            } else if edit.lost_focus() {
                                rename = Some((t.id, Some(buf)));
                            }
                        } else {
                            let g = ui.painter().layout(t.title.clone(), name_font, if active { c.accent } else { c.text }, f32::INFINITY);
                            ui.painter().with_clip_rect(inner).galley(egui::pos2(inner.left(), top + (name_h - g.size().y) * 0.5), g, c.text);
                        }
                        let g = ui.painter().layout_no_wrap(sub, egui::FontId::proportional(theme::DP_SRC_SUB_TEXT), c.muted);
                        ui.painter().with_clip_rect(inner).galley(egui::pos2(inner.left(), top + name_h + (sub_h - g.size().y) * 0.5), g, c.muted);
                        let resp = resp.on_hover_text(format!("{}\nDouble-click to rename \u{b7} right-click for more", t.title));
                        if !renaming {
                            if resp.double_clicked() {
                                pick = Some(crate::ui::tabs::TabPick::Rename(idx));
                            } else if resp.clicked() {
                                select = Some(idx);
                            }
                            if resp.middle_clicked() {
                                pick = Some(crate::ui::tabs::TabPick::Close(idx));
                            }
                        }
                        let id = t.id;
                        crate::ui::kit::overlays::context_menu_keep_open(&resp, |ui| {
                            if let Some(p) = self.tab_menu(ui, idx, id) {
                                pick = Some(p);
                            }
                        });
                    }
                });
            });
        self.shell6.data.source_rects = rects;
        if let Some((id, text)) = rename {
            self.tab_rename = None;
            if let Some(t) = text {
                self.rename_tab(id, &t);
            }
        }
        if let Some(idx) = select {
            if idx != self.active_tab {
                self.active_tab = idx;
                self.selected_column = None;
                self.init_tool_defaults_from_active_tab();
            }
        }
        if open_file {
            self.initiate_file_open(false);
        }
        if let Some(p) = pick {
            self.apply_tab_pick(p);
        }
    }

    /// The body of the Data page in the new shell: the canvas, the Filter Bar when it is on, the grid and, for a long table,
    /// the pager under it.
    pub(crate) fn render_data_body6(&mut self, ui: &mut egui::Ui) {
        let c = super::shell_colours(self.dark_mode);
        // the body fills the central panel to its edges (the canvas has its own padding, `p-2`)
        let m = theme::MARGIN_CENTRAL;
        let full = egui::Rect::from_min_max(ui.max_rect().min - egui::vec2(m.left, m.top), ui.max_rect().max + egui::vec2(m.right, m.bottom));
        let canvas = rgb_canvas(self.dark_mode);
        ui.painter().with_clip_rect(full).rect_filled(full, 0.0, canvas);
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::top_down(egui::Align::Min)));
        page.set_clip_rect(full.intersect(ui.clip_rect().expand2(egui::vec2(m.left, m.top))));
        self.ensure_profile();
        if self.shell6.data.view.formula_bar {
            self.render_formula_bar6(&mut page, &c);
        }
        if self.shell6.data.filter_bar {
            self.render_filter_bar6(&mut page, &c);
        }
        let body = page.available_rect_before_wrap().shrink(theme::DP_CANVAS_PAD);
        let mut ui = page.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        self.render_pivot_bar(&mut ui);
        self.render_mom_commentary(&mut ui);
        // the pager's room is kept under the grid when the table has more than one page
        let paged = self.tabs.get(self.active_tab).map(|t| (t.slice_offset, t.cached_slice.height(), t.total_rows, t.viewport_offset > 0, t.viewport_offset + t.viewport_limit < t.total_rows));
        let multi = paged.is_some_and(|(_, _, _, p, n)| p || n);
        let grid_rect = {
            let r = ui.available_rect_before_wrap();
            if multi {
                egui::Rect::from_min_max(r.min, egui::pos2(r.right(), r.bottom() - theme::DP_PAGER_H))
            } else {
                r
            }
        };
        let mut grid_ui = ui.new_child(egui::UiBuilder::new().max_rect(grid_rect).layout(egui::Layout::top_down(egui::Align::Min)));
        self.render_table_area(&mut grid_ui);
        if let (true, Some((off, h, total, can_prev, can_next))) = (multi, paged) {
            let pr = egui::Rect::from_min_max(egui::pos2(grid_rect.left(), grid_rect.bottom()), egui::pos2(grid_rect.right(), grid_rect.bottom() + theme::DP_PAGER_H));
            let mut pui = ui.new_child(egui::UiBuilder::new().max_rect(pr).layout(egui::Layout::top_down(egui::Align::Min)));
            let act = super::data_grid::pager(&mut pui, off + 1, (off + h).min(total), total, can_prev, can_next, self.dark_mode);
            let mut refresh = false;
            if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                if act.first {
                    tab.viewport_offset = 0;
                    refresh = true;
                }
                if act.prev {
                    tab.viewport_offset = tab.viewport_offset.saturating_sub(tab.viewport_limit);
                    refresh = true;
                }
                if act.next && tab.viewport_offset + tab.viewport_limit < tab.total_rows {
                    tab.viewport_offset += tab.viewport_limit;
                    refresh = true;
                }
            }
            if refresh {
                self.refresh_active_tab(false);
            }
        }
    }

    /// The Filter Bar (`h-[34px]`): "Filter:", a column, "Contains text or value…" (Enter adds a filter step), the filter steps
    /// already on the table as chips (click to edit, ✕ to remove), "+ Add condition", and how many rows are shown.
    fn render_filter_bar6(&mut self, ui: &mut egui::Ui, c: &ShellColours) {
        let (bar, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::DP_FILTER_H), egui::Sense::hover());
        ui.painter().rect_filled(bar, 0.0, c.surface);
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
        let Some(tab) = self.tabs.get(self.active_tab) else { return };
        let columns: Vec<String> = tab.cached_slice.get_column_names().iter().map(|s| s.to_string()).collect();
        let font = egui::FontId::proportional(theme::DP_FILTER_TEXT);
        let mut col = if columns.iter().any(|x| *x == self.shell6.data.filter_col) { self.shell6.data.filter_col.clone() } else { self.selected_column.clone().filter(|s| columns.contains(s)).or_else(|| columns.first().cloned()).unwrap_or_default() };
        let mut text = self.shell6.data.filter_text.clone();
        let mut submit = false;
        let mut clear = false;
        let mut remove: Option<(usize, usize)> = None;
        let mut edit: Option<usize> = None;
        let mut add = false;
        let chips: Vec<(usize, usize, String, String)> = tab
            .steps
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_filter_group().map(|g| (i, g)))
            .flat_map(|(i, (conds, join, keep))| conds.iter().enumerate().map(move |(j, cnd)| (i, j, if j > 0 { join.label().to_string() } else { String::new() }, if keep { cnd.describe() } else { format!("delete: {}", cnd.describe()) })).collect::<Vec<_>>())
            .collect();
        let shown = tab.totals.rows.map(|n| format_with_commas(n as f64, 0)).unwrap_or_else(|| "\u{2026}".to_string());
        let inner = bar.shrink2(egui::vec2(theme::DP_FILTER_PAD_X, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = theme::DP_FILTER_GAP;
            ui.label(egui::RichText::new(words::FILTER).font(egui::FontId::new(theme::DP_FILTER_TEXT, theme::family_medium())).color(c.muted));
            crate::ui::kit::controls::combo::from_id_salt("data_filter6_col").width(theme::DP_FILTER_COL_W).selected_text(egui::RichText::new(col.clone()).font(font.clone())).show_ui(ui, |ui| {
                for name in &columns {
                    ui.selectable_value(&mut col, name.clone(), name.as_str());
                }
            });
            let edit_resp = ui.add(egui::TextEdit::singleline(&mut text).hint_text(words::FILTER_HINT).font(font.clone()).desired_width(theme::DP_FILTER_BOX_W)).on_hover_text(words::FILTER_TIP);
            if edit_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !text.trim().is_empty() {
                submit = true;
            }
            for (i, j, join, label) in &chips {
                if !join.is_empty() {
                    ui.label(egui::RichText::new(join.as_str()).font(font.clone()).color(c.muted));
                }
                let (clicked, removed) = theme::chip(ui, label);
                if clicked {
                    edit = Some(*i);
                }
                if removed {
                    remove = Some((*i, *j));
                }
            }
            if ui.add(egui::Button::new(egui::RichText::new(words::FILTER_ADD).font(font.clone()).color(c.text2)).small()).clicked() {
                add = true;
            }
            ui.label(egui::RichText::new(format!("{shown} {}", words::ROWS_SHOWN)).font(egui::FontId::proportional(theme::DP_PAGER_TEXT)).color(c.muted));
            if !text.is_empty() && ui.add(egui::Button::new(egui::RichText::new(words::FILTER_CLEAR).font(font.clone())).small()).clicked() {
                clear = true;
            }
        });
        self.shell6.data.filter_col = col.clone();
        self.shell6.data.filter_text = if clear { String::new() } else { text.clone() };
        if submit {
            self.filter_bar_submit(&col, &text);
        }
        if let Some((i, j)) = remove {
            self.remove_filter_condition(i, j);
        }
        if let Some(i) = edit {
            self.open_filter_editor(Some(i), false);
        } else if add {
            self.open_filter_editor_to_add();
        }
    }
}

impl MicroParquetApp {
    /// Enter in the Filter Bar: a filter step that keeps the rows whose `col` contains `text` (one undoable step).
    pub(crate) fn filter_bar_submit(&mut self, col: &str, text: &str) {
        let cond = FilterCondition { column: col.to_string(), op: CondOp::Contains, value: text.trim().to_string(), ..Default::default() };
        self.push_step_to_active_tab(TransformStep::FilterGroup { conditions: vec![cond], join: Default::default(), keep_matching: true }, false);
        self.shell6.data.filter_text.clear();
    }
}

/// `--bg-canvas`, from the one palette.
fn rgb_canvas(dark: bool) -> egui::Color32 {
    theme::rgb(micro_parquet::design::active_palette(dark).surfaces.canvas)
}

/// The status bar's control item: a click lists the number columns to choose the control column from (new shell only; the
/// Classic layout keeps its box above the grid). Returns the pick: `Some(None)` = no control column.
pub(crate) fn control_menu(ui: &mut egui::Ui, resp: &egui::Response, tab: &TabState) -> Option<Option<String>> {
    let id = egui::Id::unique("status_control_menu");
    if resp.clicked() {
        egui::Popup::toggle_id(ui, id);
    }
    let current = tab.control_col.clone();
    let names: Vec<String> = tab.cached_slice.get_columns().iter().filter(|s| s.dtype().is_numeric()).map(|s| s.name().to_string()).collect();
    let mut picked: Option<Option<String>> = None;
    crate::ui::kit::overlays::popup_beside(id, resp, true, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(theme::RIBBON_MENU_W);
        egui::ScrollArea::vertical().max_height(theme::PICK_MENU_LIST_H).show(ui, |ui| {
            if ui.selectable_label(current.is_none(), "None").clicked() {
                picked = Some(None);
            }
            for n in &names {
                if ui.selectable_label(current.as_deref() == Some(n.as_str()), n.as_str()).clicked() {
                    picked = Some(Some(n.clone()));
                }
            }
        });
    });
    picked
}
