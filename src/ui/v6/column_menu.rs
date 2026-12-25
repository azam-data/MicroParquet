//! Q3b: the menu of a Data heading (its ▾, or a right-click on the heading), as the v6 prototype's `openColContextMenu` draws it:
//! a 198 px card at the pointer with the column's name, Filter Column…, Sort Ascending ▲ / Descending ▼, Change Type ▸, Fill Down,
//! Unpivot Other Columns and, under a line, Remove Column in red. The app's own extras (more sort levels, copy) follow under a
//! second line, as the owner asked to keep them. Fill Down and Unpivot Other Columns add a step.
//!
//! The menu is drawn by the app (not by the grid) because its lines run app actions; the grid only says where it was opened.

use super::ShellColours;
use crate::ui::prelude::*;
use micro_parquet::change_type::{self, TypePick};
use micro_parquet::exporters::CopyKind;

/// Words of the menu (prototype wording first, then the app's extras).
pub mod words {
    pub const FILTER: &str = "Filter Column\u{2026}";
    pub const SORT_ASC: &str = "Sort Ascending \u{25b2}";
    pub const SORT_DESC: &str = "Sort Descending \u{25bc}";
    pub const CHANGE_TYPE: &str = "Change Type \u{25b8}";
    pub const FILL_DOWN: &str = "Fill Down";
    pub const UNPIVOT: &str = "Unpivot Other Columns";
    pub const REMOVE: &str = "Remove Column";
    pub const NEXT_ASC: &str = "Add as next sort level (lowest first)";
    pub const NEXT_DESC: &str = "Add as next sort level (highest first)";
    pub const CLEAR_SORT: &str = "Remove sort";
    pub const COPY: &str = "Copy";
    pub const COPY_SHOWN: &str = "Copy as shown";
    pub const COPY_RAW: &str = "Copy raw (BDT)";
    pub const TYPE_ICON_TIP: &str = "Change the type of this column";
    pub const COLUMNS_TYPES: &str = "Columns and types\u{2026}";
    pub const TYPES_ONE_FILE: &str = "Columns and types works on a table read from one CSV or Parquet file.";
}

/// What a line of the menu does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ColPick {
    Filter,
    SortAsc,
    SortDesc,
    FillDown,
    Unpivot,
    Remove,
    NextAsc,
    NextDesc,
    ClearSort,
    Copy(CopyKind),
    /// Change Type ▸: the column as another type.
    Type(TypePick),
    ColumnsTypes,
}

enum Row {
    Item(&'static str, ColPick),
    /// Change Type ▸: its list opens at the right.
    Sub(&'static str),
    Sep,
}

/// Where the menu is open: the tab, the column, the top-left corner, and whether Change Type's list is out.
#[derive(Clone, Debug)]
pub(crate) struct ColMenuOpen {
    pub tab_id: u64,
    pub column: String,
    pub pos: egui::Pos2,
    pub sub: bool,
    /// Opened from the type icon: only the list of types shows.
    pub types_only: bool,
    /// The frame it opened in: the click that opened it is not a click outside it.
    pub frame: u64,
}

fn state_id() -> egui::Id {
    egui::Id::unique("v6_column_menu")
}

/// Opens the menu of `column` with its corner at `pos` (the grid calls this for the ▾ and for a right-click).
pub(crate) fn open(ctx: &egui::Context, tab_id: u64, column: &str, pos: egui::Pos2) {
    show(ctx, tab_id, column, pos, false);
}

/// Opens only the list of types (a click on the heading's type icon, as in Power Query).
pub(crate) fn open_types(ctx: &egui::Context, tab_id: u64, column: &str, pos: egui::Pos2) {
    show(ctx, tab_id, column, pos, true);
}

fn show(ctx: &egui::Context, tab_id: u64, column: &str, pos: egui::Pos2, types_only: bool) {
    let frame = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(state_id(), ColMenuOpen { tab_id, column: column.to_string(), pos, sub: false, types_only, frame }));
}

/// The open menu, if any.
pub(crate) fn current(ctx: &egui::Context) -> Option<ColMenuOpen> {
    ctx.data(|d| d.get_temp::<ColMenuOpen>(state_id()))
}

pub(crate) fn close(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<ColMenuOpen>(state_id()));
}

fn rows(sorted: bool) -> Vec<Row> {
    let mut v = vec![
        Row::Item(words::FILTER, ColPick::Filter),
        Row::Item(words::SORT_ASC, ColPick::SortAsc),
        Row::Item(words::SORT_DESC, ColPick::SortDesc),
        Row::Sub(words::CHANGE_TYPE),
        Row::Item(words::FILL_DOWN, ColPick::FillDown),
        Row::Item(words::UNPIVOT, ColPick::Unpivot),
        Row::Sep,
        Row::Item(words::REMOVE, ColPick::Remove),
        // the app's extras, kept (owner, 22 Dec)
        Row::Sep,
        Row::Item(words::NEXT_ASC, ColPick::NextAsc),
        Row::Item(words::NEXT_DESC, ColPick::NextDesc),
    ];
    if sorted {
        v.push(Row::Item(words::CLEAR_SORT, ColPick::ClearSort));
    }
    v.push(Row::Sep);
    v.push(Row::Item(words::COPY, ColPick::Copy(CopyKind::Plain)));
    v.push(Row::Item(words::COPY_SHOWN, ColPick::Copy(CopyKind::AsShown)));
    v.push(Row::Item(words::COPY_RAW, ColPick::Copy(CopyKind::Raw)));
    v
}

/// The list of types, then the window that sets all columns at once.
fn type_rows() -> Vec<Row> {
    let mut v: Vec<Row> = change_type::PICKS.iter().map(|p| Row::Item(p.label(), ColPick::Type(*p))).collect();
    v.push(Row::Sep);
    v.push(Row::Item(words::COLUMNS_TYPES, ColPick::ColumnsTypes));
    v
}

fn row_h() -> f32 {
    theme::TEXT_RIBBON_MENU * theme::SHELL_LINE + 2.0 * theme::RIBBON_MENU_ITEM_PAD.y
}

fn text(ui: &egui::Ui, s: &str, size: f32, family: egui::FontFamily, colour: egui::Color32) -> std::sync::Arc<egui::Galley> {
    ui.fonts_mut(|f| f.layout_no_wrap(s.to_owned(), egui::FontId::new(size, family), colour))
}

fn danger_colour(c: &ShellColours) -> egui::Color32 {
    if c.dark {
        theme::COL_MENU_DANGER_DARK
    } else {
        theme::COL_MENU_DANGER
    }
}

/// One line: hover tint, the label (dimmed when it cannot run). Returns its response and rect.
fn line(ui: &mut egui::Ui, label: &str, enabled: bool, danger: bool, c: &ShellColours) -> egui::Response {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, row_h()), egui::Sense::click());
    if resp.hovered() && enabled {
        let fill = if danger { danger_colour(c).gamma_multiply(theme::COL_MENU_DANGER_HOVER) } else { c.hover };
        ui.painter().rect_filled(r, theme::RIBBON_MENU_ITEM_RADIUS, fill);
    }
    let ink = if danger { danger_colour(c) } else { c.text };
    let ink = if enabled { ink } else { ink.gamma_multiply(theme::HALF) };
    let g = text(ui, label, theme::TEXT_RIBBON_MENU, egui::FontFamily::Proportional, ink);
    ui.painter().galley(egui::pos2(r.left() + theme::RIBBON_MENU_ITEM_PAD.x, r.center().y - g.size().y * theme::HALF), g, ink);
    resp
}

fn separator(ui: &mut egui::Ui, c: &ShellColours) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, 1.0 + 2.0 * theme::RIBBON_MENU_SEP_MARGIN), egui::Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, theme::line(c.border));
}

fn card<R>(ctx: &egui::Context, id: &str, pos: egui::Pos2, c: &ShellColours, body: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    egui::Area::new(egui::Id::unique(id)).order(egui::Order::Foreground).fade_in(false).fixed_pos(pos).show(ctx, |ui| {
        egui::Frame::NONE
            .fill(c.surface)
            .stroke(theme::line(c.border))
            .corner_radius(theme::RIBBON_MENU_RADIUS)
            .shadow(theme::palette_shadow())
            .inner_margin(theme::RIBBON_MENU_PAD)
            .show(ui, |ui| {
                ui.set_width(theme::framed_inner_w(theme::COL_MENU_W, theme::RIBBON_MENU_PAD));
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                body(ui)
            })
            .inner
    })
}

impl MicroParquetApp {
    /// Why a line of the menu cannot run on `column` now (`None` when it can).
    pub(crate) fn column_pick_block(&self, column: &str, pick: ColPick) -> Option<String> {
        let tab = self.tabs.get(self.active_tab)?;
        let edits = matches!(pick, ColPick::Filter | ColPick::Remove | ColPick::Type(_) | ColPick::ColumnsTypes | ColPick::SortAsc | ColPick::SortDesc | ColPick::NextAsc | ColPick::NextDesc | ColPick::ClearSort);
        if edits && self.shell6.mode.is_read_only() {
            return Some("Viewer mode is read-only. Switch to Author mode to edit.".to_string());
        }
        match pick {
            ColPick::Type(p) => match tab.cached_slice.column(column).map(|s| s.dtype().clone()) {
                Ok(dt) => change_type::step_for(column, &dt, p).err(),
                Err(_) => Some(format!("'{column}' is not in this table.")),
            },
            ColPick::ColumnsTypes if !matches!(tab.source, TabSource::SingleFile { .. }) => Some(words::TYPES_ONE_FILE.to_string()),
            ColPick::Remove if tab.control_col.as_deref() == Some(column) => Some(super::column_inspector::words::CONTROL_KEPT.to_string()),
            _ => None,
        }
    }

    /// Runs a line of the menu on `column` (checked by `column_pick_block` first; a blocked line only says why).
    pub(crate) fn run_column_pick(&mut self, ctx: &egui::Context, column: &str, pick: ColPick) {
        if let Some(why) = self.column_pick_block(column, pick) {
            self.status_message = why;
            return;
        }
        match pick {
            ColPick::Filter => self.open_filter_editor_for_column(column),
            ColPick::SortAsc => self.sort_from_header(column, false, false),
            ColPick::SortDesc => self.sort_from_header(column, true, false),
            ColPick::NextAsc => self.sort_from_header(column, false, true),
            ColPick::NextDesc => self.sort_from_header(column, true, true),
            ColPick::ClearSort => self.clear_sort(),
            ColPick::Copy(kind) => self.copy_table_as(ctx, kind),
            ColPick::Remove => self.remove_selected_column(column),
            ColPick::Type(p) => {
                let Some(dt) = self.tabs.get(self.active_tab).and_then(|t| t.cached_slice.column(column).ok().map(|s| s.dtype().clone())) else { return };
                match change_type::step_for(column, &dt, p) {
                    Ok(step) => self.push_step_to_active_tab(step, false),
                    Err(why) => self.status_message = why,
                }
            }
            ColPick::ColumnsTypes => self.open_schema_modal_for_active_tab(),
            ColPick::FillDown => self.push_step_to_active_tab(TransformStep::FillDown { column: column.to_string() }, false),
            ColPick::Unpivot => self.push_step_to_active_tab(TransformStep::Unpivot { columns: vec![column.to_string()], others: true }, false),
        }
    }

    /// Draws the open menu (if it belongs to the tab on screen) and runs the line picked. Esc or a click outside closes it.
    pub(crate) fn render_column_menu(&mut self, ctx: &egui::Context, tab_id: u64, sorted: bool) {
        let Some(mut open) = current(ctx) else { return };
        if open.tab_id != tab_id {
            return;
        }
        let c = super::shell_colours(self.dark_mode);
        let screen = ctx.content_rect();
        let pos = egui::pos2(
            open.pos.x.min(screen.right() - theme::COL_MENU_EDGE.x).max(screen.left()),
            open.pos.y.min(screen.bottom() - theme::COL_MENU_EDGE.y).max(screen.top()),
        );
        let col = open.column.clone();
        let mut picked: Option<ColPick> = None;
        let mut blocked_click: Option<String> = None;
        let mut sub_anchor: Option<egui::Rect> = None;
        let mut hovered_other = false;
        let main = card(ctx, "v6_column_menu_card", pos, &c, |ui| {
            // the column's name: 10 px semibold uppercase, muted, a line under it, mb-1
            let w = ui.available_width();
            let g = text(ui, &col.to_uppercase(), theme::TEXT_RIBBON_MENU_TITLE, theme::family_semibold(), c.muted);
            let th = g.size().y.max(theme::TEXT_RIBBON_MENU_TITLE * theme::SHELL_LINE) + 2.0 * theme::RIBBON_MENU_TITLE_PAD.y;
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, th + 1.0), egui::Sense::hover());
            let clip = ui.painter().with_clip_rect(r);
            clip.galley(egui::pos2(r.left() + theme::RIBBON_MENU_TITLE_PAD.x, r.top() + (th - g.size().y) * theme::HALF), g, c.muted);
            ui.painter().hline(r.x_range(), r.bottom() - 0.5, theme::line(c.border));
            ui.add_space(theme::RIBBON_MENU_TITLE_GAP);
            for row in if open.types_only { type_rows() } else { rows(sorted) } {
                match row {
                    Row::Sep => separator(ui, &c),
                    Row::Sub(label) => {
                        let resp = line(ui, label, true, false, &c);
                        if resp.hovered() || resp.clicked() {
                            open.sub = true;
                        }
                        if open.sub {
                            sub_anchor = Some(resp.rect);
                        }
                    }
                    Row::Item(label, pick) => {
                        let block = self.column_pick_block(&col, pick);
                        let resp = line(ui, label, block.is_none(), pick == ColPick::Remove, &c);
                        if resp.hovered() {
                            hovered_other = true;
                        }
                        if resp.clicked() {
                            match &block {
                                Some(why) => blocked_click = Some(why.clone()),
                                None => picked = Some(pick),
                            }
                        }
                        if let Some(why) = block {
                            resp.on_hover_text(why);
                        }
                    }
                }
            }
        });
        if hovered_other {
            open.sub = false;
        }
        let mut cards = vec![main.response.rect];
        if let (true, Some(anchor)) = (open.sub, sub_anchor) {
            let mut x = main.response.rect.right() - theme::RIBBON_MENU_PAD;
            if x + theme::COL_MENU_W > screen.right() {
                x = main.response.rect.left() - theme::COL_MENU_W + theme::RIBBON_MENU_PAD;
            }
            let sub = card(ctx, "v6_column_menu_sub", egui::pos2(x, anchor.top() - theme::RIBBON_MENU_PAD), &c, |ui| {
                for row in type_rows() {
                    let Row::Item(label, pick) = row else {
                        separator(ui, &c);
                        continue;
                    };
                    let block = self.column_pick_block(&col, pick);
                    let resp = line(ui, label, block.is_none(), false, &c);
                    if resp.clicked() {
                        match &block {
                            Some(why) => blocked_click = Some(why.clone()),
                            None => picked = Some(pick),
                        }
                    }
                    if let Some(why) = block {
                        resp.on_hover_text(why);
                    }
                }
            });
            cards.push(sub.response.rect);
        }
        if let Some(why) = blocked_click {
            self.status_message = why;
        }
        let (pressed, at) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
        let outside = pressed && open.frame != ctx.cumulative_pass_nr() && at.is_some_and(|p| !cards.iter().any(|r| r.contains(p)));
        if let Some(pick) = picked {
            close(ctx);
            self.run_column_pick(ctx, &col, pick);
        } else if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close(ctx);
        } else {
            ctx.data_mut(|d| d.insert_temp(state_id(), open));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn q3b_menu_has_the_prototype_lines_in_order() {
        let labels: Vec<&str> = rows(false)
            .iter()
            .filter_map(|r| match r {
                Row::Item(l, _) | Row::Sub(l) => Some(*l),
                Row::Sep => None,
            })
            .collect();
        assert_eq!(&labels[..7], &[words::FILTER, words::SORT_ASC, words::SORT_DESC, words::CHANGE_TYPE, words::FILL_DOWN, words::UNPIVOT, words::REMOVE]);
        // the app's extras are kept after the prototype's lines
        assert!(labels.contains(&words::NEXT_ASC) && labels.contains(&words::COPY));
        assert!(rows(true).iter().any(|r| matches!(r, Row::Item(_, ColPick::ClearSort))));
    }
}
