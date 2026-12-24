//! v6 M1: the relationship dialog of the Model page, matched to the prototype's `openRelationshipDialog` (Pivotry-v6.html): from
//! table and column (the lookup, "1"), to table and column (the data table, "*"), cardinality and cross-filter, the key check strip,
//! and Delete / Cancel / Save Connection. Saving goes through the Links set-up's own check (`model::validate_link`) and is one
//! undoable step.

use crate::ui::prelude::*;
use crate::ui::v6::model::{button, button_size, field_box, galley, line_h, select_popup, Look, Mc};
use crate::ui::v6::words::model as w;
use micro_parquet::model::{KeyCheck, LinkStatus};

/// The link being made or changed in the dialog. Tables are open tabs (by id); `extra` keeps the key pairs after the first of a link
/// matched on more than one column (data column, lookup column).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinkDialog {
    pub editing: Option<usize>,
    pub from: Option<u64>,
    pub from_col: String,
    pub to: Option<u64>,
    pub to_col: String,
    pub extra: Vec<(String, String)>,
    pub error: String,
}

const DIALOG_TITLE: &str = "m1_link_dialog";

impl MicroParquetApp {
    /// The tables a link can join: open tabs that are tables (not charts, not ones that failed to open), with their columns.
    fn link_tables(&self) -> Vec<(u64, String, Vec<String>)> {
        self.tabs
            .iter()
            .filter_map(|t| self.model_tab_info(t.id).filter(|i| micro_parquet::model::tab_refusal(i).is_none()).map(|i| (t.id, i.title, i.columns.into_iter().map(|c| c.0).collect())))
            .collect()
    }

    /// Opens the dialog for link `editing`, or for a new link: from the first table no link reads from, to the first data table, on a
    /// column both have when there is one. A model needs a project, as the set-up always said.
    pub(crate) fn open_link_dialog(&mut self, editing: Option<usize>) {
        if !self.project.active {
            self.active_tool = ActiveToolModal::ModelNoProject;
            return;
        }
        let tables = self.link_tables();
        let cols = |id: Option<u64>| tables.iter().find(|t| Some(t.0) == id).map(|t| t.2.clone()).unwrap_or_default();
        let d = match editing.and_then(|i| self.project.model.links.get(i).cloned()) {
            Some(l) => {
                let first = l.keys.first().cloned().unwrap_or_default();
                LinkDialog { editing, from: self.model_tab_id(&l.lookup_tab), from_col: first.lookup, to: self.model_tab_id(&l.data_tab), to_col: first.data, extra: l.keys.iter().skip(1).map(|k| (k.data.clone(), k.lookup.clone())).collect(), error: String::new() }
            }
            None => {
                let key_of = |id: u64| self.project.keys.get(&id).cloned().unwrap_or_default();
                let m = &self.project.model;
                // the data table: one that already reads from a lookup, else the longest table that is not a lookup itself
                let rows = |id: u64| self.tabs.iter().find(|t| t.id == id).map(|t| t.total_rows).unwrap_or(0);
                let longest = tables.iter().filter(|t| !m.is_lookup(&key_of(t.0))).rev().max_by_key(|t| rows(t.0));
                let to = tables.iter().find(|t| m.is_data_tab(&key_of(t.0))).or(longest).or(tables.first()).map(|t| t.0);
                let free = |t: &&(u64, String, Vec<String>)| Some(t.0) != to && !m.is_data_tab(&key_of(t.0));
                let from = tables.iter().filter(free).find(|t| !m.is_lookup(&key_of(t.0))).or_else(|| tables.iter().find(free)).or_else(|| tables.iter().find(|t| Some(t.0) != to)).map(|t| t.0);
                let (fc, tc) = (cols(from), cols(to));
                let common = fc.iter().find(|c| tc.contains(c)).cloned();
                LinkDialog {
                    editing: None,
                    from,
                    from_col: common.clone().or_else(|| fc.first().cloned()).unwrap_or_default(),
                    to,
                    to_col: common.or_else(|| tc.first().cloned()).unwrap_or_default(),
                    extra: Vec::new(),
                    error: if tables.len() < 2 { w::PICK_TABLES.to_string() } else { String::new() },
                }
            }
        };
        self.project.model_ui.page.dialog = Some(d);
    }

    /// The key check the dialog can show: the last check of the link being edited, while the dialog still says the same link.
    fn link_dialog_check(&self, d: &LinkDialog) -> Option<(LinkStatus, Option<KeyCheck>)> {
        let l = self.project.model.links.get(d.editing?)?;
        let first = l.keys.first()?;
        let same = self.model_tab_id(&l.lookup_tab) == d.from && self.model_tab_id(&l.data_tab) == d.to && first.lookup == d.from_col && first.data == d.to_col;
        if !same {
            return None;
        }
        let rt = self.project.model_ui.runtime.get(&(l.data_tab.clone(), l.lookup_tab.clone()))?;
        Some((rt.status.clone(), rt.check.clone()))
    }

    /// Save Connection: the link goes through the set-up's own check; a refusal stays in the dialog in its words.
    fn save_link_dialog(&mut self, d: LinkDialog) {
        if d.from.is_some() && d.from == d.to {
            self.project.model_ui.page.dialog = Some(LinkDialog { error: w::SAME_TABLE.to_string(), ..d });
            return;
        }
        let mut pairs = vec![(d.to_col.clone(), d.from_col.clone())];
        pairs.extend(d.extra.iter().cloned());
        let draft = crate::ui::model::LinkDraft { editing: d.editing, data_tab: d.to, lookup_tab: d.from, pairs, error: String::new(), plan: false, month_column: String::new() };
        let back = self.model_commit_draft(draft);
        self.project.model_ui.page.dialog = if back.error.is_empty() { None } else { Some(LinkDialog { error: back.error, ..d }) };
    }

    /// Draws the dialog when it is open, over a scrim; a click on the scrim, ✕, Esc or Cancel closes it.
    pub(crate) fn render_link_dialog(&mut self, ctx: &egui::Context, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) {
        let Some(mut d) = self.project.model_ui.page.dialog.clone() else { return };
        let c = &m.c;
        let tables = self.link_tables();
        let check = self.link_dialog_check(&d);
        let title_of = |id: Option<u64>| tables.iter().find(|t| Some(t.0) == id).map(|t| t.1.clone()).unwrap_or_default();
        let cols_of = |id: Option<u64>| tables.iter().find(|t| Some(t.0) == id).map(|t| t.2.clone()).unwrap_or_default();
        let screen = ctx.content_rect();
        let width = theme::framed_inner_w(theme::LINK_DLG_W.min(screen.width() - 2.0 * theme::LINK_DLG_SCREEN_PAD), 0.0);
        // the scrim: a plain tint (egui has no blur); a click on it closes the dialog, as `if(event.target===this)` does
        let mut close = false;
        egui::Area::new(egui::Id::unique("m1_link_scrim")).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(r, 0.0, theme::search_scrim(m.dark));
            close |= resp.clicked();
        });
        let (mut save, mut delete) = (false, false);
        let head_h = line_h(theme::LINK_DLG_TITLE) + 2.0 * theme::LINK_DLG_HEAD_PAD.y + 1.0;
        let label_h = line_h(theme::MODEL_FIELD_LABEL);
        let select_h = line_h(theme::MODEL_FIELD_TEXT) + 2.0 * theme::LINK_DLG_SELECT_PAD.y + 2.0;
        let pair_h = label_h + theme::MODEL_FIELD_LABEL_GAP + select_h;
        let rounding = egui::epaint::CornerRadiusF32::same(theme::PROTO_DIALOG_RADIUS);
        let frame = egui::Frame::NONE.fill(c.surface).stroke(egui::Stroke::new(1.0_f32, c.border)).corner_radius(rounding).shadow(m.shadow_lg);
        let win = egui::Window::new(DIALOG_TITLE)
            .id(egui::Id::unique(DIALOG_TITLE))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_CENTER)
            .fixed_pos(screen.center())
            .min_width(width + 2.0 * theme::LINE_W)
            .max_width(width + 2.0 * theme::LINE_W)
            .frame(frame)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                ui.set_width(width);
                // header: title and ✕
                let (hr, _) = ui.allocate_exact_size(egui::vec2(width, head_h), egui::Sense::hover());
                let title = if d.editing.is_some() { w::DLG_EDIT } else { w::DLG_NEW };
                let g = galley(ui, title, theme::LINK_DLG_TITLE, theme::family_semibold(), c.text, None);
                ui.painter().galley(egui::pos2(hr.left() + 1.0 + theme::LINK_DLG_HEAD_PAD.x, hr.center().y - g.size().y * 0.5), g, c.text);
                let x = egui::Rect::from_center_size(egui::pos2(hr.right() - 1.0 - theme::LINK_DLG_HEAD_PAD.x - theme::PROTO_CLOSE.x * 0.5, hr.center().y), theme::PROTO_CLOSE);
                let xr = ui.interact(x, ui.scope_id().with("m1_dlg_x"), egui::Sense::click());
                if xr.hovered() {
                    ui.painter().rect_filled(x, theme::XS_BTN_RADIUS, c.hover);
                }
                ui.painter().text(x.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::XS_BTN_TEXT), if xr.hovered() { c.text } else { c.text2 });
                close |= xr.clicked();
                rects.push(("Dialog close".into(), x));
                ui.painter().hline(hr.x_range(), hr.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
                // body
                let pad = theme::LINK_DLG_BODY_PAD;
                ui.add_space(pad);
                let inner_w = width - 2.0 - 2.0 * pad;
                let col_w = (inner_w - theme::LINK_DLG_COL_GAP) * 0.5;
                let row = |ui: &mut egui::Ui, h: f32| -> egui::Rect {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::hover());
                    egui::Rect::from_min_size(egui::pos2(r.left() + 1.0 + pad, r.top()), egui::vec2(inner_w, h))
                };
                let field = |ui: &mut egui::Ui, r: egui::Rect, label: &str| -> egui::Rect {
                    let g = galley(ui, label, theme::MODEL_FIELD_LABEL, theme::family_semibold(), c.muted, None);
                    ui.painter().galley(r.min, g, c.muted);
                    egui::Rect::from_min_size(egui::pos2(r.left(), r.top() + label_h + theme::MODEL_FIELD_LABEL_GAP), egui::vec2(r.width(), select_h))
                };
                let halves = |r: egui::Rect| (egui::Rect::from_min_size(r.min, egui::vec2(col_w, r.height())), egui::Rect::from_min_size(egui::pos2(r.right() - col_w, r.top()), egui::vec2(col_w, r.height())));
                let table_items: Vec<(Option<u64>, String)> = tables.iter().map(|t| (Some(t.0), t.1.clone())).collect();
                // From table / column, To table / column
                let (a1, b1) = halves(row(ui, pair_h));
                ui.add_space(theme::LINK_DLG_ROW_GAP);
                let (a2, b2) = halves(row(ui, pair_h));
                for (n, (cell, label, is_table, from)) in [(a1, w::FROM_TABLE, true, true), (b1, w::FROM_COLUMN, false, true), (a2, w::TO_TABLE, true, false), (b2, w::TO_COLUMN, false, false)].into_iter().enumerate() {
                    let sel = field(ui, cell, label);
                    let id = ui.scope_id().with(("m1_dlg_sel", n));
                    let open = egui::Popup::is_id_open(ui, id);
                    let (table, col) = if from { (&mut d.from, &mut d.from_col) } else { (&mut d.to, &mut d.to_col) };
                    let text = if is_table { title_of(*table) } else { col.clone() };
                    field_box(ui, sel, &text, egui::FontFamily::Proportional, true, open, true, m);
                    let resp = ui.interact(sel, id.with("box"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    rects.push((label.to_string(), sel));
                    if is_table {
                        if let Some(t) = select_popup(ui, &resp, id, &table_items, &*table) {
                            if t != *table {
                                *table = t;
                                // the tables' shared column on both sides; none: a column the new table lacks becomes its first
                                let (fc, tc) = (cols_of(d.from), cols_of(d.to));
                                if let Some(both) = fc.iter().find(|x| tc.contains(x)) {
                                    d.from_col = both.clone();
                                    d.to_col = both.clone();
                                }
                                for (cs, col) in [(&fc, &mut d.from_col), (&tc, &mut d.to_col)] {
                                    if !cs.contains(col) {
                                        *col = cs.first().cloned().unwrap_or_default();
                                    }
                                }
                                d.extra.clear();
                                d.error.clear();
                            }
                        }
                    } else {
                        let items: Vec<(String, String)> = cols_of(*table).into_iter().map(|x| (x.clone(), x)).collect();
                        if let Some(v) = select_popup(ui, &resp, id, &items, &*col) {
                            *col = v;
                            d.error.clear();
                        }
                    }
                }
                // Cardinality and cross-filter: the one kind of link the app makes
                ui.add_space(theme::LINK_DLG_ROW_GAP);
                let (a, b) = halves(row(ui, pair_h));
                for (cell, label, value, tip) in [(a, w::CARDINALITY_LABEL, w::ONE_TO_MANY, w::CARDINALITY_TIP), (b, w::CROSS_FILTER, w::SINGLE, w::CROSS_FILTER_TIP)] {
                    let sel = field(ui, cell, label);
                    field_box(ui, sel, value, egui::FontFamily::Proportional, true, false, true, m);
                    ui.interact(sel, ui.scope_id().with(("m1_dlg_fixed", label)), egui::Sense::hover()).on_hover_text(tip);
                    rects.push((label.to_string(), sel));
                }
                // the key check strip
                ui.add_space(theme::LINK_DLG_ROW_GAP);
                let key_name = format!("{} ({}.{})", w::KEY_VALIDATION, title_of(d.from), d.from_col);
                let (fill, border, ink, right) = if !d.error.is_empty() {
                    (c.warn_soft, c.warn, c.warn, String::new())
                } else {
                    match &check {
                        Some((_, Some(k))) if k.lookup_unique() => (c.accent_soft, c.accent, c.accent, format!("{} \u{2713} ({}/{})", w::UNIQUE, k.lookup_distinct(), k.lookup_rows)),
                        Some((_, Some(k))) => (c.warn_soft, c.warn, c.warn, format!("{} \u{26a0} ({}/{})", w::DUPLICATE_WARNING, k.lookup_distinct(), k.lookup_rows)),
                        Some((LinkStatus::Failed(why), None)) => (c.warn_soft, c.warn, c.warn, LinkStatus::cant_check(why)),
                        _ => (c.elevated, c.border, c.muted, w::CHECKED_ON_SAVE.to_string()),
                    }
                };
                let text_w = inner_w - 2.0 * theme::LINK_DLG_CHECK_PAD - 2.0;
                let mut lines: Vec<std::sync::Arc<egui::Galley>> = Vec::new();
                if !d.error.is_empty() {
                    lines.push(ui.fonts_mut(|f| f.layout(d.error.clone(), egui::FontId::proportional(theme::MODEL_BOX_TEXT), ink, text_w)));
                }
                if !d.extra.is_empty() {
                    let more = d.extra.iter().map(|(dc, lc)| format!("{lc} = {dc}")).collect::<Vec<_>>().join(", ");
                    lines.push(ui.fonts_mut(|f| f.layout(format!("{} {more}", w::MORE_KEYS), egui::FontId::proportional(theme::MODEL_BOX_TEXT), c.muted, text_w)));
                }
                let extra_h: f32 = lines.iter().map(|g| g.size().y + theme::MODEL_FIELD_LABEL_GAP).sum();
                let strip = row(ui, line_h(theme::MODEL_BOX_TEXT) + 2.0 * theme::LINK_DLG_CHECK_PAD + 2.0 + extra_h);
                ui.painter().rect(strip, egui::epaint::CornerRadiusF32::same(theme::MODEL_RADIUS_LG), fill, egui::Stroke::new(1.0_f32, border.gamma_multiply(0.4)), egui::StrokeKind::Middle);
                let si = strip.shrink(theme::LINK_DLG_CHECK_PAD + 1.0);
                let rg = galley(ui, &right, theme::MODEL_BOX_TEXT, theme::family_bold(), ink, None);
                let rw = rg.size().x;
                ui.painter().galley(egui::pos2(si.right() - rw, si.top()), rg, ink);
                let lg = galley(ui, &key_name, theme::MODEL_BOX_TEXT, egui::FontFamily::Proportional, ink, Some((si.width() - rw - theme::LINK_DLG_COL_GAP).max(1.0)));
                ui.painter().galley(si.min, lg, ink);
                let mut y = si.top() + line_h(theme::MODEL_BOX_TEXT) + theme::MODEL_FIELD_LABEL_GAP;
                for g in lines {
                    let h = g.size().y;
                    let col = if d.error.is_empty() { c.muted } else { ink };
                    ui.painter().galley(egui::pos2(si.left(), y), g, col);
                    y += h + theme::MODEL_FIELD_LABEL_GAP;
                }
                rects.push(("Key validation".into(), strip));
                ui.add_space(pad);
                // footer
                let btn = button_size(ui, w::SAVE, false);
                let (fr, _) = ui.allocate_exact_size(egui::vec2(width, btn.y + 2.0 * theme::LINK_DLG_HEAD_PAD.y + 1.0), egui::Sense::hover());
                ui.painter().hline(fr.x_range(), fr.top() + 0.5, egui::Stroke::new(1.0_f32, c.border));
                let cy = fr.center().y + 0.5;
                let save_r = egui::Rect::from_min_size(egui::pos2(fr.right() - 1.0 - theme::LINK_DLG_HEAD_PAD.x - btn.x, cy - btn.y * 0.5), btn);
                let cs = button_size(ui, w::CANCEL, false);
                let cancel_r = egui::Rect::from_min_size(egui::pos2(save_r.left() - theme::MODEL_BTN_GAP - cs.x, cy - cs.y * 0.5), cs);
                let off = (d.from.is_none() || d.to.is_none()).then_some(w::PICK_TABLES);
                save = button(ui, save_r, w::SAVE, Look::Primary, false, off, m).clicked();
                close |= button(ui, cancel_r, w::CANCEL, Look::Plain, false, None, m).clicked();
                rects.push(("Save Connection".into(), save_r));
                rects.push(("Cancel".into(), cancel_r));
                if d.editing.is_some() {
                    let ds = button_size(ui, w::DELETE, false);
                    let del_r = egui::Rect::from_min_size(egui::pos2(fr.left() + 1.0 + theme::LINK_DLG_HEAD_PAD.x, cy - ds.y * 0.5), ds);
                    delete = button(ui, del_r, w::DELETE, Look::Danger, false, None, m).clicked();
                    rects.push(("Delete Connection".into(), del_r));
                }
            });
        if let Some(r) = win.map(|w| w.response.rect) {
            rects.push(("Dialog".into(), r));
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ctx) {
            close = true;
        }
        if delete {
            if let Some(i) = d.editing {
                self.model_remove_link(i);
            }
            self.project.model_ui.page.dialog = None;
        } else if save {
            self.save_link_dialog(d);
        } else if close {
            self.project.model_ui.page.dialog = None;
        } else {
            self.project.model_ui.page.dialog = Some(d);
        }
    }
}
