//! The custom sort-list manager (Phase 6 U3), in Settings ▸ Sort lists. Lists live in
//! `portable_data/sort_lists/<name>.json`; the page creates, renames, edits and deletes them,
//! and "Fill from column" loads the active tab's distinct values in natural order.

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::sort_lists::{delete_list, load_lists, rename_list, save_list, sort_lists_dir, validate_list, SortList};

/// What the dialog drew, for the render tests.
#[derive(Clone, Debug)]
pub struct SortListRects {
    pub list: egui::Rect,
    pub list_rows: Vec<(String, egui::Rect)>,
    pub editor: egui::Rect,
    pub value_rows: Vec<egui::Rect>,
    /// The part of each value row that is dragged (the grip and the number).
    pub grips: Vec<egui::Rect>,
    /// The visible part of the values.
    pub values_view: egui::Rect,
    /// (name, rect) of the fields and the row buttons of the first value row.
    pub fields: Vec<(String, egui::Rect)>,
    pub buttons: Vec<(String, egui::Rect)>,
    pub message: egui::Rect,
}

impl Default for SortListRects {
    fn default() -> Self {
        let n = egui::Rect::NOTHING;
        Self { list: n, list_rows: Vec::new(), editor: n, value_rows: Vec::new(), grips: Vec::new(), values_view: n, fields: Vec::new(), buttons: Vec::new(), message: n }
    }
}

/// The list being edited, as typed.
#[derive(Clone, Debug, Default)]
pub struct ListEditor {
    pub name: String,
    pub values: Vec<String>,
    pub case_insensitive: bool,
    /// Column names, separated by commas or semicolons.
    pub columns: String,
    /// The name of the saved list this was opened from (`None` for a new list).
    pub opened_from: Option<String>,
}

/// The value being dragged to another place: its index in the list.
struct DraggedValue(usize);

/// The gap a value let go at `y` goes into: 0 is before the first row, `rows.len()` after the last.
fn gap_at(rows: &[egui::Rect], y: f32) -> usize {
    rows.iter().filter(|r| r.center().y < y).count()
}

/// How far to scroll in `dt` seconds for a pointer at `y`: up near the top of `view`, down near its bottom, faster
/// the closer to the edge and at full speed outside it. Positive shows earlier rows, as egui counts it.
fn edge_scroll(view: egui::Rect, y: f32, dt: f32) -> f32 {
    let zone = theme::DRAG_SCROLL_ZONE.min(view.height() * theme::HALF);
    if zone <= 0.0 {
        return 0.0;
    }
    let up = ((view.top() + zone - y) / zone).clamp(0.0, 1.0);
    let down = ((y - (view.bottom() - zone)) / zone).clamp(0.0, 1.0);
    (up - down) * theme::DRAG_SCROLL_SPEED * dt
}

/// The grip and number of value row `i`. `number_w`: the width of the longest number, so the boxes line up.
fn grip(ui: &mut egui::Ui, i: usize, number_w: f32) -> egui::Response {
    let tk = theme::tokens(ui.visuals().dark_mode);
    let size = egui::vec2(theme::REP_GRIP_W + number_w, ui.spacing().interact_size.y);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::drag());
    let resp = resp.on_hover_text("Drag to another place");
    let ink = if resp.hovered() || resp.dragged() { tk.accent } else { tk.muted };
    ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, theme::ph::DOTS_SIX_VERTICAL, egui::FontId::new(theme::REP_GRIP_TEXT, theme::family_bold()), ink);
    ui.painter().text(rect.right_center(), egui::Align2::RIGHT_CENTER, i + 1, egui::FontId::new(theme::TEXT_MONO, theme::family_mono_semibold()), tk.ink);
    let started = resp.dragged() && ui.input(|x| x.pointer.is_decidedly_dragging());
    if started && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
        egui::DragAndDrop::set_payload(ui.ctx(), DraggedValue(i));
    } else if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    resp
}

/// While a value is dragged over the rows: scrolls at the edges, shows where it would go and its name at the pointer.
/// Returns (value, gap) once it is let go.
fn drag_values(ui: &mut egui::Ui, rows: &[egui::Rect], values: &[String]) -> Option<(usize, usize)> {
    let from = egui::DragAndDrop::payload::<DraggedValue>(ui.ctx())?.0;
    let pointer = ui.input(|x| x.pointer.interact_pos())?;
    let (Some(value), Some(first), Some(last)) = (values.get(from), rows.first(), rows.last()) else {
        return None;
    };
    let view = ui.clip_rect();
    let gap = gap_at(rows, pointer.y.clamp(view.top(), view.bottom()));
    if ui.input(|x| x.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
        return Some((from, gap));
    }
    let m = crate::ui::v6::model::colours(ui.visuals().dark_mode);
    let half_gap = ui.spacing().item_spacing.y * theme::HALF;
    let y = rows.get(gap).map_or(last.bottom() + half_gap, |r| r.top() - half_gap);
    let y = y.clamp(view.top() + theme::SLD_DROP_H * theme::HALF, view.bottom() - theme::SLD_DROP_H * theme::HALF);
    let line = egui::Rect::from_center_size(egui::pos2(first.center().x, y), egui::vec2(first.width(), theme::SLD_DROP_H));
    ui.painter().rect_filled(line, theme::SLD_DROP_OUT, m.c.accent);
    let name = if value.trim().is_empty() { format!("Value {}", from + 1) } else { value.clone() };
    crate::ui::v6::field_list::label_at_pointer(ui.ctx(), &name, &m);
    let scroll = edge_scroll(view, pointer.y, ui.input(|x| x.stable_dt).min(theme::DRAG_SCROLL_MAX_DT));
    if scroll != 0.0 {
        ui.scroll_with_delta_animation(egui::vec2(0.0, scroll), egui::style::ScrollAnimation::none());
        ui.ctx().request_repaint();
    }
    None
}

#[derive(Default)]
pub struct SortListsState {
    /// The lists of the folder, read when the dialog opens or after a change.
    pub lists: Vec<SortList>,
    pub problems: Vec<(String, String)>,
    pub editor: ListEditor,
    /// Lines typed in the "Add several" box.
    pub add_text: String,
    /// The column "Fill from column" reads.
    pub fill_column: String,
    /// A fill waiting for the worker: (tab id, column).
    pub fill_wait: Option<(u64, String)>,
    /// A count of the values that are not tenors, waiting for the worker: (tab id, column).
    pub tenor_wait: Option<(u64, String)>,
    pub message: Option<(bool, String)>,
    pub confirm_delete: bool,
    pub confirm_overwrite: bool,
    /// Settings ▸ Sort lists shows the editor under the lists.
    pub editing: bool,
    pub rects: SortListRects,
}

/// The column names typed in the editor.
pub fn split_columns(text: &str) -> Vec<String> {
    text.split([',', ';']).map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect()
}

impl SortListsState {
    pub fn reload(&mut self) {
        let (lists, problems) = load_lists(&sort_lists_dir());
        self.lists = lists;
        self.problems = problems;
    }

    pub fn new_list(&mut self) {
        self.editor = ListEditor { case_insensitive: true, ..Default::default() };
        self.add_text.clear();
        self.message = None;
        self.confirm_delete = false;
        self.confirm_overwrite = false;
    }

    pub fn open(&mut self, name: &str) {
        if let Some(l) = self.lists.iter().find(|l| l.name == name) {
            self.editor = ListEditor { name: l.name.clone(), values: l.values.clone(), case_insensitive: l.case_insensitive, columns: l.apply_to_columns.join(", "), opened_from: Some(l.name.clone()) };
            self.message = None;
            self.confirm_delete = false;
            self.confirm_overwrite = false;
        }
    }

    /// The list as typed.
    pub fn typed(&self) -> SortList {
        SortList {
            name: self.editor.name.trim().to_string(),
            values: self.editor.values.clone(),
            case_insensitive: self.editor.case_insensitive,
            apply_to_columns: split_columns(&self.editor.columns),
        }
    }

    /// Why the list cannot be saved yet; `None` when it can.
    pub fn problem(&self) -> Option<String> {
        let typed = self.typed();
        if let Some(p) = validate_list(&typed) {
            return Some(p);
        }
        let taken = self.lists.iter().any(|l| l.name.to_lowercase() == typed.name.to_lowercase() && Some(&l.name) != self.editor.opened_from.as_ref());
        if taken {
            return Some(format!("A list called '{}' already exists. Select it in the list to change it, or choose another name.", typed.name));
        }
        None
    }

    /// Adds lines (one value per line) to the end of the values.
    pub fn add_lines(&mut self, text: &str) -> usize {
        let mut n = 0;
        for line in text.lines() {
            let t = line.trim();
            if !t.is_empty() {
                self.editor.values.push(t.to_string());
                n += 1;
            }
        }
        n
    }

    /// Moves value `from` into `gap` (0 is before the first value, the count after the last); the others keep their order.
    pub fn move_value(&mut self, from: usize, gap: usize) {
        let values = &mut self.editor.values;
        if from >= values.len() || gap > values.len() {
            return;
        }
        let v = values.remove(from);
        values.insert(if gap > from { gap - 1 } else { gap }, v);
    }

    /// Saves the list as typed. A change to a stored list of the same name is asked for first.
    pub fn save(&mut self, confirmed: bool) -> Result<(), String> {
        if let Some(p) = self.problem() {
            return Err(p);
        }
        let typed = self.typed();
        let changes_stored = self.editor.opened_from.as_deref() == Some(typed.name.as_str());
        if changes_stored && !confirmed {
            if self.lists.iter().any(|l| *l == micro_parquet::sort_lists::cleaned(&typed)) {
                self.message = Some((false, "Nothing changed, so nothing was saved.".to_string()));
                return Ok(());
            }
            self.confirm_overwrite = true;
            return Ok(());
        }
        // a new name for an opened list saves a copy; "Rename" moves it
        save_list(&sort_lists_dir(), &typed).map_err(|e| format!("{:#}", e))?;
        self.confirm_overwrite = false;
        self.reload();
        self.editor.opened_from = Some(typed.name.clone());
        self.message = Some((false, format!("Saved the list '{}' ({} values).", typed.name, typed.values.iter().filter(|v| !v.trim().is_empty()).count())));
        Ok(())
    }

    /// Renames the opened list to the typed name (its values are kept as saved).
    pub fn rename(&mut self) -> Result<(), String> {
        let Some(old) = self.editor.opened_from.clone() else {
            return Err("Select a saved list to rename.".to_string());
        };
        let new = self.editor.name.trim().to_string();
        if let Some(p) = validate_list(&SortList { name: new.clone(), values: vec!["x".into()], case_insensitive: true, apply_to_columns: vec![] }) {
            return Err(p);
        }
        rename_list(&sort_lists_dir(), &old, &new).map_err(|e| format!("{:#}", e))?;
        self.reload();
        self.editor.opened_from = Some(new.clone());
        self.message = Some((false, format!("Renamed '{}' to '{}'.", old, new)));
        Ok(())
    }

    pub fn delete_opened(&mut self) -> Result<(), String> {
        let Some(name) = self.editor.opened_from.clone() else {
            return Err("Select a saved list to delete.".to_string());
        };
        delete_list(&sort_lists_dir(), &name).map_err(|e| format!("{:#}", e))?;
        self.reload();
        self.new_list();
        self.message = Some((false, format!("Deleted the list '{}'.", name)));
        Ok(())
    }

    /// The values of a column from the worker, in natural order, become the list's values.
    pub fn fill_with(&mut self, values: Vec<Option<String>>, more: bool) {
        let texts: Vec<String> = values.into_iter().flatten().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect();
        let mut seen = std::collections::HashSet::new();
        let texts: Vec<String> = texts.into_iter().filter(|v| seen.insert(v.to_lowercase())).collect();
        let n = texts.len();
        self.editor.values = texts;
        self.message = Some((
            false,
            if more {
                format!("Loaded the first {} values of '{}' in natural order (the column has more). Reorder them, then save.", n, self.fill_column)
            } else {
                format!("Loaded {} values of '{}' in natural order. Reorder them, then save.", n, self.fill_column)
            },
        ));
    }
}

impl MicroParquetApp {
    pub(crate) fn open_sort_lists(&mut self) {
        self.sort_lists.reload();
        self.sort_lists.new_list();
        if let Some(c) = self.tabs.get(self.active_tab).and_then(|t| t.available_columns().into_iter().next()) {
            if self.sort_lists.fill_column.is_empty() {
                self.sort_lists.fill_column = c;
            }
        }
        match self.sort_lists.lists.first().map(|l| l.name.clone()) {
            Some(n) => self.sort_lists.open(&n),
            None => {}
        }
        self.sort_lists.editing = true;
        self.open_settings(Some(micro_parquet::workspace::SettingsSection::SortLists));
    }

    /// A finished job that lists the values of a field: true when "Fill from column" asked for it.
    pub(crate) fn apply_sort_list_fill(&mut self, r: &micro_parquet::tab_jobs::PivotValuesResult) -> bool {
        if let Some((tab_id, column)) = self.sort_lists.tenor_wait.clone() {
            if tab_id == r.tab_id && column == r.field {
                self.sort_lists.tenor_wait = None;
                if let Ok((values, more)) = &r.values {
                    let n = micro_parquet::sort_lists::count_unparsed_tenors(values.iter().flatten().map(|v| v.as_str()));
                    let suffix = if *more { " (counted in the first values of the column)" } else { "" };
                    self.status_message = if n == 0 {
                        format!("Sorted '{}' by tenor: every value is a tenor.", column)
                    } else {
                        format!("Sorted '{}' by tenor: {} value(s) are not tenors and follow the others in natural order{}.", column, n, suffix)
                    };
                }
                return true;
            }
        }
        let Some((tab_id, column)) = self.sort_lists.fill_wait.clone() else {
            return false;
        };
        if tab_id != r.tab_id || column != r.field {
            return false;
        }
        self.sort_lists.fill_wait = None;
        match &r.values {
            Ok((values, more)) => self.sort_lists.fill_with(values.clone(), *more),
            Err(e) => self.sort_lists.message = Some((true, format!("Could not read the values of '{}': {}", column, e))),
        }
        true
    }

    /// Asks the worker for the distinct values of a column of the active tab.
    fn fill_sort_list_from_column(&mut self) {
        let column = self.sort_lists.fill_column.clone();
        let Some(tab) = self.tabs.get(self.active_tab) else {
            self.sort_lists.message = Some((true, "Open a file first: \"Fill from column\" reads the active tab.".to_string()));
            return;
        };
        if !tab.available_columns().contains(&column) {
            self.sort_lists.message = Some((true, "Choose a column of the active tab.".to_string()));
            return;
        }
        let req = PivotValuesRequest {
            tab_id: tab.id,
            source: tab.source.clone(),
            steps: tab.steps[..tab.exec_steps.min(tab.steps.len())].to_vec(),
            field: column.clone(),
            temp_dir: self.paths.temp_dir.clone(),
            lookup: None,
        };
        self.sort_lists.fill_wait = Some((tab.id, column));
        self.sort_lists.message = Some((false, "Reading the values on the worker\u{2026}".to_string()));
        let key = JobKey::tab(JobKind::PivotValues, req.tab_id);
        self.jobs.submit(key, "Values of a column", false, move |ctx| compute_pivot_values(req, ctx).map(|r| JobOutput::PivotValues(Box::new(r))));
    }

    /// The editor of Settings ▸ Sort lists, drawn under the lists: the opened list's name, columns and values.
    pub(crate) fn sort_list_editor(&mut self, ui: &mut egui::Ui, mut rects: SortListRects) {
        let problem = self.sort_lists.problem();
        let columns = self.tabs.get(self.active_tab).map(|t| t.available_columns()).unwrap_or_default();
        let mut action: Option<&'static str> = None;
        let from = ui.cursor().min;
        for (file, reason) in &self.sort_lists.problems {
            kit::strip(ui, kit::Tone::Stopped, &format!("{file} cannot be used: {reason}"));
        }
        kit::side_by_side(ui, 2, |cols| {
            rects.fields.push(("Name".to_string(), kit::text_box(&mut cols[0], "Name", &mut self.sort_lists.editor.name).rect));
            let r = kit::text_box(&mut cols[1], "Suggested for columns", &mut self.sort_lists.editor.columns).on_hover_text("For example Term Period; Risk Grade");
            rects.fields.push(("Suggested for columns".to_string(), r.rect));
        });
        let r = crate::ui::kit::controls::checkbox(ui, &mut self.sort_lists.editor.case_insensitive, "Ignore upper and lower case");
        rects.fields.push(("Ignore case".to_string(), r.rect));
        kit::gap(ui);
        kit::label(ui, "Values, first to last");
        let mut remove: Option<usize> = None;
        let mut swap: Option<(usize, usize)> = None;
        let n = self.sort_lists.editor.values.len();
        let mut moved: Option<(usize, usize)> = None;
        let dragged = egui::DragAndDrop::payload::<DraggedValue>(ui.ctx()).map(|d| d.0);
        let number_w = ui.painter().layout_no_wrap(n.to_string(), egui::FontId::new(theme::TEXT_MONO, theme::family_mono_semibold()), egui::Color32::PLACEHOLDER).size().x;
        let area = egui::ScrollArea::vertical().id_salt("sort_list_values").max_height(theme::LIST_MAX_H_L).auto_shrink([false, true]).show(ui, |ui| {
            for (i, v) in self.sort_lists.editor.values.iter_mut().enumerate() {
                let row = ui.horizontal(|ui| {
                    if dragged == Some(i) {
                        ui.set_opacity(theme::DRAGGED_ROW_OPACITY);
                    }
                    rects.grips.push(grip(ui, i, number_w).rect);
                    let r = ui.add(egui::TextEdit::singleline(v).desired_width(theme::GAP_COMBO_W));
                    if i == 0 {
                        rects.fields.push(("Value 1".to_string(), r.rect));
                    }
                    let up = kit::small_button(ui, theme::ph::ARROW_UP, i > 0, "Already first").on_hover_text("Move up");
                    let down = kit::small_button(ui, theme::ph::ARROW_DOWN, i + 1 < n, "Already last").on_hover_text("Move down");
                    let x = theme::icon_button(ui, theme::ph::X, "Remove this value");
                    if i == 1 || (i == 0 && n == 1) {
                        rects.fields.push(("Move up".to_string(), up.rect));
                    }
                    if i == 0 {
                        rects.fields.push(("Move down".to_string(), down.rect));
                        rects.fields.push(("Remove value".to_string(), x.rect));
                    }
                    if up.clicked() {
                        swap = Some((i, i - 1));
                    }
                    if down.clicked() {
                        swap = Some((i, i + 1));
                    }
                    if x.clicked() {
                        remove = Some(i);
                    }
                });
                rects.value_rows.push(row.response.rect);
            }
            moved = drag_values(ui, &rects.value_rows, &self.sort_lists.editor.values);
        });
        rects.values_view = area.inner_rect;
        if let Some((from, gap)) = moved {
            self.sort_lists.move_value(from, gap);
        }
        if let Some((a, b)) = swap {
            self.sort_lists.editor.values.swap(a, b);
        }
        if let Some(i) = remove {
            self.sort_lists.editor.values.remove(i);
        }
        if ui.button(format!("{}  Add value", theme::ph::PLUS)).clicked() {
            self.sort_lists.editor.values.push(String::new());
        }
        kit::gap(ui);
        kit::side_by_side(ui, 2, |cols| {
            let ui = &mut cols[0];
            rects.fields.push(("Fill column".to_string(), kit::column_box(ui, "sort_list_fill_col", "Take the values of a column", &mut self.sort_lists.fill_column, &columns, None).rect));
            let b = ui.horizontal(|ui| ui.add_enabled(!columns.is_empty(), egui::Button::new("Fill from column"))).inner.on_disabled_hover_text("Open a table first.");
            rects.buttons.push(("Fill from column".to_string(), b.rect));
            if b.clicked() {
                action = Some("fill");
            }
            let ui = &mut cols[1];
            kit::label(ui, "Add several values, one per line");
            let w = ui.available_width();
            let r = ui.add(egui::TextEdit::multiline(&mut self.sort_lists.add_text).desired_rows(3).desired_width(w));
            rects.fields.push(("Add lines".to_string(), r.rect));
            let b = ui.horizontal(|ui| ui.add_enabled(!self.sort_lists.add_text.trim().is_empty(), egui::Button::new("Add these lines"))).inner.on_disabled_hover_text("Type the values in the box first.");
            rects.buttons.push(("Add these lines".to_string(), b.rect));
            if b.clicked() {
                action = Some("add_lines");
            }
        });
        kit::gap(ui);
        let msg = ui.scope(|ui| match (&problem, &self.sort_lists.message) {
            (_, Some((true, m))) => kit::strip(ui, kit::Tone::Stopped, m),
            _ if self.sort_lists.confirm_overwrite => kit::strip(ui, kit::Tone::Look, "Replace the saved list with these values? Sorts and pivots that already use it keep their own copy."),
            (Some(p), _) => kit::strip(ui, kit::Tone::Look, p),
            (None, Some((false, m))) => kit::strip(ui, kit::Tone::Good, m),
            (None, None) => kit::note(ui, "Ready to save."),
        });
        rects.message = msg.response.rect;
        ui.horizontal_wrapped(|ui| {
            let mut add = |ui: &mut egui::Ui, name: &str, enabled: bool, look: u8, id: &'static str| {
                let r = ui
                    .add_enabled_ui(enabled, |ui| match look {
                        1 => theme::primary_button(ui, name),
                        2 => theme::danger_button(ui, name),
                        _ => ui.button(name),
                    })
                    .inner;
                rects.buttons.push((name.to_string(), r.rect));
                if r.clicked() {
                    action = Some(id);
                }
            };
            if self.sort_lists.confirm_overwrite {
                add(ui, "Yes, replace it", true, 1, "overwrite_yes");
                add(ui, "No", true, 0, "overwrite_no");
            } else {
                add(ui, "Save list", problem.is_none(), 1, "save");
            }
            let can_rename = self.sort_lists.editor.opened_from.as_deref().is_some_and(|o| o != self.sort_lists.editor.name.trim()) && !self.sort_lists.editor.name.trim().is_empty();
            add(ui, "Rename", can_rename, 0, "rename");
            if self.sort_lists.confirm_delete {
                add(ui, "Yes, delete it", true, 2, "delete_yes");
                add(ui, "No", true, 0, "delete_no");
            } else {
                add(ui, "Delete", self.sort_lists.editor.opened_from.is_some(), 0, "delete");
            }
            add(ui, "Close list", true, 0, "close");
        });
        rects.editor = egui::Rect::from_min_max(from, ui.min_rect().max);
        self.sort_lists.rects = rects;
        match action {
            Some("save") => {
                if let Err(e) = self.sort_lists.save(false) {
                    self.sort_lists.message = Some((true, e));
                } else if !self.sort_lists.confirm_overwrite {
                    self.status_message = self.sort_lists.message.as_ref().map(|m| m.1.clone()).unwrap_or_default();
                }
            }
            Some("overwrite_yes") => {
                if let Err(e) = self.sort_lists.save(true) {
                    self.sort_lists.message = Some((true, e));
                    self.sort_lists.confirm_overwrite = false;
                }
            }
            Some("overwrite_no") => self.sort_lists.confirm_overwrite = false,
            Some("rename") => {
                if let Err(e) = self.sort_lists.rename() {
                    self.sort_lists.message = Some((true, e));
                }
            }
            Some("delete") => self.sort_lists.confirm_delete = true,
            Some("delete_no") => self.sort_lists.confirm_delete = false,
            Some("delete_yes") => {
                self.sort_lists.confirm_delete = false;
                if let Err(e) = self.sort_lists.delete_opened() {
                    self.sort_lists.message = Some((true, e));
                }
            }
            Some("fill") => self.fill_sort_list_from_column(),
            Some("add_lines") => {
                let text = std::mem::take(&mut self.sort_lists.add_text);
                let n = self.sort_lists.add_lines(&text);
                self.sort_lists.message = Some((false, format!("Added {} values at the end.", n)));
            }
            Some("close") => self.sort_lists.editing = false,
            _ => {}
        }
    }
}
