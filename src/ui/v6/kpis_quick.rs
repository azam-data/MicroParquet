//! v6 V3: the "KPI from a column" dialog (`openQuickKpi`): a column of an open table, how to work it out (closing balance, average,
//! sum, weighted average, count, distinct count), a title, and "Add card". The card makes its own measure over the whole table, so it
//! works on a plain file. The choices and the rules are the engine's (`kpi::quick_choices`, `quick_default`, `quick_measure`): a rate is
//! weighted by its balance, and a balance closes on the table's last date, as everywhere else.

use super::model::{button, button_size, field_box, galley, line_h, select_popup, Look, Mc};
use super::kpis::words as kw;
use super::measures::text_box;
use crate::ui::prelude::*;
use micro_parquet::kpi::*;

pub mod words {
    pub const TITLE: &str = "KPI from a column";
    pub const INFO: &str = "Works on a plain file. The card makes a measure for you, which you can find later under Measures.";
    pub const TABLE: &str = "Table";
    pub const COLUMN: &str = "Column";
    pub const HOW: &str = "Work it out as";
    pub const NAME: &str = "Title";
    pub const CANCEL: &str = "Cancel";
    pub const ADD: &str = "Add card";
    pub const PICK_COLUMN: &str = "Pick a column.";
    pub const CLOSING: &str = "Closing balance (stock)";
}

/// The dialog's choices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuickKpiDialog {
    pub tab: Option<u64>,
    pub column: String,
    pub how: Option<PivotValue>,
    pub title: String,
    /// The title was typed: picking another column or aggregation no longer renames the card.
    pub title_typed: bool,
    pub error: String,
}

/// What the picker calls a way of working the column out: the engine's name, except a balance summed on the snapshot date, which is the
/// prototype's "Closing balance (stock)" (a balance is never added across dates).
pub fn how_label(v: &PivotValue, roles: &micro_parquet::treat_as::Roles, has_dates: bool) -> String {
    if v.agg == PivotAgg::Sum && has_dates && roles.is_balance(&v.field) {
        return words::CLOSING.to_string();
    }
    quick_label(v)
}

/// The tables a card can be made from: open tables (not charts, not ones that failed to open).
fn quick_tables(app: &MicroParquetApp) -> Vec<(u64, String)> {
    app.tabs.iter().filter(|t| !app.chart_tabs.contains_key(&t.id) && !matches!(t.source, TabSource::Unavailable { .. } | TabSource::Calendar { .. })).map(|t| (t.id, t.title.clone())).collect()
}

/// (name, is a number) of the columns of tab `id`.
fn quick_columns(app: &MicroParquetApp, id: Option<u64>) -> Vec<(String, bool)> {
    app.tabs.iter().find(|t| Some(t.id) == id).map(|t| t.cached_slice.get_columns().iter().map(|c| (c.name().to_string(), c.dtype().is_numeric())).collect()).unwrap_or_default()
}

impl MicroParquetApp {
    pub(crate) fn open_quick_kpi(&mut self) {
        if self.shell6.mode.is_read_only() {
            self.status_message = kw::READ_ONLY.to_string();
            return;
        }
        let tables = quick_tables(self);
        if tables.is_empty() {
            self.status_message = kw::NEED_TABLE.to_string();
            return;
        }
        let active = self.table_to_start_from().and_then(|i| self.tabs.get(i)).map(|t| t.id).filter(|id| tables.iter().any(|(t, _)| t == id));
        let tab = active.or_else(|| tables.first().map(|(id, _)| *id));
        let mut d = QuickKpiDialog { tab, ..Default::default() };
        self.quick_pick_column(&mut d, None);
        self.shell6.kpis_page.quick = Some(d);
    }

    /// Picks `column` (the first number column, else the first column, when `None`) and its default way of working it out.
    pub(crate) fn quick_pick_column(&self, d: &mut QuickKpiDialog, column: Option<String>) {
        let cols = quick_columns(self, d.tab);
        let numeric: Vec<String> = cols.iter().filter(|(_, n)| *n).map(|(c, _)| c.clone()).collect();
        let Some(tab) = self.tabs.iter().find(|t| Some(t.id) == d.tab) else { return };
        let roles = micro_parquet::treat_as::Roles::of_source(&tab.source);
        let pick = column.or_else(|| numeric.first().cloned()).or_else(|| cols.first().map(|(c, _)| c.clone())).unwrap_or_default();
        let Some(is_number) = cols.iter().find(|(c, _)| *c == pick).map(|(_, n)| *n) else {
            d.column.clear();
            d.how = None;
            return;
        };
        d.how = Some(quick_default(&pick, is_number, &numeric, &roles));
        d.column = pick;
        d.error.clear();
        self.quick_retitle(d);
    }

    fn quick_retitle(&self, d: &mut QuickKpiDialog) {
        if d.title_typed {
            return;
        }
        let Some(tab) = self.tabs.iter().find(|t| Some(t.id) == d.tab) else { return };
        let roles = micro_parquet::treat_as::Roles::of_source(&tab.source);
        if let Some(how) = d.how.clone() {
            if let Ok(q) = quick_measure(how, &crate::ui::visuals_shelf::date_columns(tab), &roles) {
                d.title = q.title;
            }
        }
    }

    /// Adds the card the dialog describes, or says why it can't.
    pub(crate) fn quick_add(&mut self, d: &QuickKpiDialog) -> Result<(), String> {
        let Some(how) = d.how.clone() else { return Err(words::PICK_COLUMN.to_string()) };
        let Some(tab) = self.tabs.iter().find(|t| Some(t.id) == d.tab) else { return Err(kw::NEED_TABLE.to_string()) };
        let (tab_id, dates, roles) = (tab.id, crate::ui::visuals_shelf::date_columns(tab), micro_parquet::treat_as::Roles::of_source(&tab.source));
        let m = quick_measure(how, &dates, &roles)?;
        let key = self.model_ensure_key(tab_id);
        let counted = matches!(m.value.agg, PivotAgg::Count | PivotAgg::CountDistinct);
        let unit = match (counted, roles.is_rate(&m.value.field)) {
            (true, _) => KpiUnit::AsIs,
            // a rate is stored in percent: "7.90%", as the Data page shows it
            (false, true) => KpiUnit::Percent,
            (false, false) if m.value.agg == PivotAgg::WeightedAvg => KpiUnit::AsIs,
            (false, false) => KpiUnit::Auto,
        };
        let title = if d.title.trim().is_empty() { m.title } else { d.title.trim().to_string() };
        // a count is a whole number: "36", not "36.00"
        let decimals = if matches!(m.value.agg, PivotAgg::Count | PivotAgg::CountDistinct) { 0 } else { KpiSpec::default().decimals };
        let spec = KpiSpec { title, source: KpiSource::Value { tab: key, value: m.value }, table_stat: Some(TableStat::Value), closing_on: m.closing_on, unit, decimals, ..Default::default() };
        self.kpi_add_card(spec).map(|_| ())
    }

    /// Draws the dialog when it is open, over a scrim; a click on the scrim, ✕, Esc or Cancel closes it.
    pub(crate) fn render_quick_kpi_dialog(&mut self, ctx: &egui::Context, m: &Mc) {
        let Some(mut d) = self.shell6.kpis_page.quick.take() else { return };
        let c = &m.c;
        let tables = quick_tables(self);
        let cols = quick_columns(self, d.tab);
        let numeric: Vec<String> = cols.iter().filter(|(_, n)| *n).map(|(c, _)| c.clone()).collect();
        let roles = self.tabs.iter().find(|t| Some(t.id) == d.tab).map(|t| micro_parquet::treat_as::Roles::of_source(&t.source)).unwrap_or_default();
        let has_dates = self.tabs.iter().find(|t| Some(t.id) == d.tab).is_some_and(|t| !crate::ui::visuals_shelf::date_columns(t).is_empty());
        let screen = ctx.content_rect();
        let width = theme::framed_inner_w(theme::KPIS_DLG_W.min(screen.width() - 2.0 * theme::LINK_DLG_SCREEN_PAD), 0.0);
        let mut close = false;
        egui::Area::new(egui::Id::unique("v3_quick_scrim")).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(r, 0.0, theme::search_scrim(m.dark));
            close |= resp.clicked();
        });
        let mut add = false;
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let head_h = line_h(theme::KPIS_DLG_TITLE) + 2.0 * theme::KPIS_DLG_HEAD_PAD_Y + 1.0;
        let label_h = line_h(theme::KPIS_INSP_TEXT);
        let field_h = line_h(theme::MODEL_FIELD_TEXT) + 2.0 * theme::KPIS_DLG_FIELD_PAD_Y + 2.0;
        let frame = egui::Frame::NONE.fill(c.surface).stroke(egui::Stroke::new(1.0_f32, c.border)).corner_radius(egui::epaint::CornerRadiusF32::same(theme::PROTO_DIALOG_RADIUS)).shadow(m.shadow_lg);
        let win = egui::Window::new("v3_quick_kpi")
            .id(egui::Id::unique("v3_quick_kpi"))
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
                let (hr, _) = ui.allocate_exact_size(egui::vec2(width, head_h), egui::Sense::hover());
                let g = galley(ui, words::TITLE, theme::KPIS_DLG_TITLE, theme::family_semibold(), c.text, None);
                ui.painter().galley(egui::pos2(hr.left() + 1.0 + theme::KPIS_DLG_PAD, hr.center().y - g.size().y * 0.5), g, c.text);
                let x = egui::Rect::from_center_size(egui::pos2(hr.right() - 1.0 - theme::KPIS_DLG_PAD - theme::PROTO_CLOSE.x * 0.5, hr.center().y), theme::PROTO_CLOSE);
                let xr = ui.interact(x, ui.scope_id().with("v3_quick_x"), egui::Sense::click());
                if xr.hovered() {
                    ui.painter().rect_filled(x, theme::XS_BTN_RADIUS, c.hover);
                }
                ui.painter().text(x.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::XS_BTN_TEXT), if xr.hovered() { c.text } else { c.text2 });
                close |= xr.clicked();
                rects.push(("Dialog close".into(), x));
                ui.painter().hline(hr.x_range(), hr.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
                // body
                let pad = theme::KPIS_DLG_PAD;
                let inner_w = width - 2.0 - 2.0 * pad;
                ui.add_space(pad);
                let row = |ui: &mut egui::Ui, h: f32| -> egui::Rect {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::hover());
                    egui::Rect::from_min_size(egui::pos2(r.left() + 1.0 + pad, r.top()), egui::vec2(inner_w, h))
                };
                let info = super::kpis_inspector::galley_wrapped(ui, words::INFO, theme::KPIS_DLG_INFO, c.text2, inner_w);
                let ir = row(ui, info.size().y);
                ui.painter().galley(ir.min, info, c.text2);
                let field = |ui: &mut egui::Ui, r: egui::Rect, label: &str| -> egui::Rect {
                    let g = galley(ui, label, theme::KPIS_INSP_TEXT, egui::FontFamily::Proportional, c.text, None);
                    ui.painter().galley(r.min, g, c.text);
                    egui::Rect::from_min_size(egui::pos2(r.left(), r.top() + label_h), egui::vec2(r.width(), field_h))
                };
                // Table (only when there is more than one), Column, Work it out as
                let mut changed_table: Option<u64> = None;
                let mut picked_col: Option<String> = None;
                let mut picked_how: Option<PivotValue> = None;
                if tables.len() > 1 {
                    ui.add_space(theme::KPIS_DLG_GAP);
                    let rw = row(ui, label_h + field_h);
                let sel = field(ui, rw, words::TABLE);
                    let id = ui.scope_id().with("v3_quick_table");
                    let open = egui::Popup::is_id_open(ui, id);
                    let shown = tables.iter().find(|(t, _)| Some(*t) == d.tab).map(|(_, n)| n.clone()).unwrap_or_default();
                    field_box(ui, sel, &shown, egui::FontFamily::Proportional, true, open, true, m);
                    let resp = ui.interact(sel, id.with("box"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    let items: Vec<(u64, String)> = tables.clone();
                    if let Some(t) = d.tab.and_then(|cur| select_popup(ui, &resp, id, &items, &cur)) {
                        if Some(t) != d.tab {
                            changed_table = Some(t);
                        }
                    }
                    rects.push((words::TABLE.into(), sel));
                }
                ui.add_space(theme::KPIS_DLG_GAP);
                let rw = row(ui, label_h + field_h);
                let sel = field(ui, rw, words::COLUMN);
                let id = ui.scope_id().with("v3_quick_column");
                let open = egui::Popup::is_id_open(ui, id);
                field_box(ui, sel, &d.column, egui::FontFamily::Proportional, true, open, true, m);
                let resp = ui.interact(sel, id.with("box"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let col_items: Vec<(String, String)> = cols.iter().map(|(c, _)| (c.clone(), c.clone())).collect();
                if let Some(p) = select_popup(ui, &resp, id, &col_items, &d.column) {
                    if p != d.column {
                        picked_col = Some(p);
                    }
                }
                rects.push((words::COLUMN.into(), sel));
                ui.add_space(theme::KPIS_DLG_GAP);
                let rw = row(ui, label_h + field_h);
                let sel = field(ui, rw, words::HOW);
                let id = ui.scope_id().with("v3_quick_how");
                let open = egui::Popup::is_id_open(ui, id);
                let is_number = cols.iter().find(|(c, _)| *c == d.column).map(|(_, n)| *n).unwrap_or(false);
                let choices = if d.column.is_empty() { Vec::new() } else { quick_choices(&d.column, is_number, &numeric, &roles) };
                field_box(ui, sel, &d.how.as_ref().map(|h| how_label(h, &roles, has_dates)).unwrap_or_default(), egui::FontFamily::Proportional, true, open, !choices.is_empty(), m);
                let resp = ui.interact(sel, id.with("box"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let how_items: Vec<(String, String)> = choices.iter().map(|v| (how_label(v, &roles, has_dates), how_label(v, &roles, has_dates))).collect();
                let cur = d.how.as_ref().map(|h| how_label(h, &roles, has_dates)).unwrap_or_default();
                if let Some(p) = select_popup(ui, &resp, id, &how_items, &cur) {
                    if p != cur {
                        picked_how = choices.iter().find(|v| how_label(v, &roles, has_dates) == p).cloned();
                    }
                }
                rects.push((words::HOW.into(), sel));
                ui.add_space(theme::KPIS_DLG_GAP);
                let rw = row(ui, label_h + field_h);
                let tr = field(ui, rw, words::NAME);
                let before = d.title.clone();
                text_box(ui, tr, egui::Id::unique("v3_quick_title"), &mut d.title, theme::MODEL_FIELD_TEXT, egui::vec2(theme::MODEL_FIELD_PAD.x, theme::KPIS_DLG_FIELD_PAD_Y), egui::FontFamily::Proportional, "", true, m);
                if d.title != before {
                    d.title_typed = true;
                }
                rects.push((words::NAME.into(), tr));
                if !d.error.is_empty() {
                    ui.add_space(theme::KPIS_DLG_GAP);
                    let g = super::kpis_inspector::galley_wrapped(ui, &d.error, theme::KPIS_DLG_INFO, m.bad, inner_w);
                    let er = row(ui, g.size().y);
                    ui.painter().galley(er.min, g, m.bad);
                }
                ui.add_space(pad);
                // footer
                let btn = button_size(ui, words::ADD, false);
                let (fr, _) = ui.allocate_exact_size(egui::vec2(width, btn.y + 2.0 * theme::KPIS_DLG_FOOT_PAD_Y + 1.0), egui::Sense::hover());
                ui.painter().hline(fr.x_range(), fr.top() + 0.5, egui::Stroke::new(1.0_f32, c.border));
                let cy = fr.center().y + 0.5;
                let add_r = egui::Rect::from_min_size(egui::pos2(fr.right() - 1.0 - pad - btn.x, cy - btn.y * 0.5), btn);
                let cs = button_size(ui, words::CANCEL, false);
                let cancel_r = egui::Rect::from_min_size(egui::pos2(add_r.left() - theme::MODEL_BTN_GAP - cs.x, cy - cs.y * 0.5), cs);
                let off = d.how.is_none().then_some(words::PICK_COLUMN);
                add = button(ui, add_r, words::ADD, Look::Primary, false, off, m).clicked();
                close |= button(ui, cancel_r, words::CANCEL, Look::Plain, false, None, m).clicked();
                rects.push((words::ADD.into(), add_r));
                rects.push((words::CANCEL.into(), cancel_r));
                (changed_table, picked_col, picked_how)
            });
        if let Some(w) = win.as_ref() {
            rects.push(("Dialog".into(), w.response.rect));
        }
        self.shell6.kpis_page.rects.extend(rects);
        if let Some((table, col, how)) = win.and_then(|w| w.inner) {
            if let Some(t) = table {
                d.tab = Some(t);
                self.quick_pick_column(&mut d, None);
            }
            if let Some(cn) = col {
                self.quick_pick_column(&mut d, Some(cn));
            }
            if how.is_some() {
                d.how = how;
                d.error.clear();
                self.quick_retitle(&mut d);
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ctx) {
            close = true;
        }
        if add {
            match self.quick_add(&d) {
                Ok(()) => return,
                Err(e) => d.error = e,
            }
        }
        if !close {
            self.shell6.kpis_page.quick = Some(d);
        }
    }
}
