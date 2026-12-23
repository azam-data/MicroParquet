//! v6 D3: the Column tab of the Data page's side panel, drawn as the prototype's `renderDataRightInspector` (Pivotry-v6.html):
//! the selected column's name and type, "Treat this column as", the Distinct and Nulls tiles, the numeric profile and the
//! Quick Actions. The numbers come from the column statistics worker (`micro_parquet::column_stats`); this file lays them out.
//!
//! Kept from the older inspector, in the same card style: the distribution chart, the months of a date column, the most frequent
//! texts, the parse-failure count and the Filter / Split date / Format / Type actions and the summary-row choice.
use super::{shell_colours, ShellColours};
use crate::ui::prelude::*;
use crate::ui::steps::InspectorReport;
use crate::ui::theme as th;
use micro_parquet::column_stats::{ColumnKind, ColumnStats};
use micro_parquet::treat_as::TreatAs;
use polars::prelude::DataType;

/// The inspector's wording (one place).
pub mod words {
    pub const SELECTED: &str = "Selected Column";
    pub const TREAT: &str = "Treat this column as";
    pub const PLAIN: &str = "Plain number (sums)";
    pub const BALANCE: &str = "Balance (stock: closing / average over dates)";
    pub const RATE: &str = "Rate % (weighted by";
    pub const DISTINCT: &str = "Distinct";
    pub const NULLS: &str = "Nulls";
    pub const PROFILE: &str = "Numeric Profile";
    pub const ACTIONS: &str = "Quick Actions";
    pub const SORT_ASC: &str = "Sort Ascending \u{25b2}";
    pub const SORT_DESC: &str = "Sort Descending \u{25bc}";
    pub const REMOVE: &str = "Remove Column";
    pub const FILTER: &str = "Filter this column\u{2026}";
    pub const SPLIT: &str = "Split date\u{2026}";
    pub const FORMAT: &str = "Number format and decimals\u{2026}";
    pub const TYPE: &str = "Column type\u{2026}";
    pub const NO_COLUMN: &str = "Click a column header to see its statistics.";
    pub const UPDATING: &str = "Updating\u{2026}";
    pub const CONTROL_KEPT: &str = "This is the control column the totals are checked against. Choose another control column before removing it.";
    pub const LAST_COLUMN: &str = "A table needs at least one column. This is the last one.";
    pub const TYPE_NOTE: &str = "Types are set on the file; this tab is not a single file.";
    /// "0 (0%)": the count and its share of the rows.
    pub fn nulls(n: u64, rows: u64) -> String {
        let pct = if rows == 0 { 0.0 } else { n as f64 / rows as f64 * 100.0 };
        let shown = if n == 0 { "0".to_string() } else if pct < 1.0 { "<1".to_string() } else { format!("{pct:.0}") };
        format!("{} ({}%)", micro_parquet::models::format_with_commas(n as f64, 0), shown)
    }
}

/// The type badge's text: the type as Polars names it ("Int64", "String", "Date").
fn type_text(stats: Option<&ColumnStats>, dtype: Option<&DataType>) -> String {
    stats.map(|s| s.dtype.clone()).or_else(|| dtype.map(|d| format!("{d}"))).map(|t| dtype_name(&t)).unwrap_or_default()
}

/// Polars prints "i64" and "str"; the prototype's badge says "Int64" and "String".
pub fn dtype_name(raw: &str) -> String {
    let (head, tail) = raw.split_once('[').map(|(h, t)| (h, format!("[{t}"))).unwrap_or((raw, String::new()));
    let long = match head {
        "i8" => "Int8", "i16" => "Int16", "i32" => "Int32", "i64" => "Int64",
        "u8" => "UInt8", "u16" => "UInt16", "u32" => "UInt32", "u64" => "UInt64",
        "f32" => "Float32", "f64" => "Float64", "str" => "String", "bool" => "Boolean",
        "date" => "Date", "datetime" => "Datetime", "time" => "Time", "duration" => "Duration",
        other => return other.to_string() + &tail,
    };
    long.to_string() + &tail
}

/// `uppercase tracking-wider` section label: 10.5 px semibold, muted.
fn caption(ui: &mut egui::Ui, text: &str, c: &ShellColours) {
    let h = th::INSP_LABEL * 1.5;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
    ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, text.to_uppercase(), egui::FontId::new(th::INSP_LABEL, th::family_semibold()), c.muted);
}

/// `p-2.5 rounded-lg pv-elevated border`.
fn card<R>(ui: &mut egui::Ui, c: &ShellColours, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::Response {
    let w = ui.available_width();
    egui::Frame::NONE
        .fill(c.elevated)
        .stroke(th::line(c.border))
        .corner_radius(th::CARD_RADIUS_LG)
        .inner_margin(th::INSP_CARD_PAD)
        .show(ui, |ui| {
            ui.set_width(w - 2.0 * (th::INSP_CARD_PAD + 1.0));
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            add(ui)
        })
        .response
}

/// One "label ........ value" row of a card (11.5 px, value in mono).
fn stat_row(ui: &mut egui::Ui, label: &str, value: &str, bold: bool, c: &ShellColours) -> egui::Rect {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), th::INSP_ROW * 1.5), egui::Sense::hover());
    ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, label, egui::FontId::new(th::INSP_ROW, egui::FontFamily::Proportional), c.text);
    let family = if bold { th::family_mono_semibold() } else { egui::FontFamily::Monospace };
    ui.painter().text(rect.right_center(), egui::Align2::RIGHT_CENTER, value, egui::FontId::new(th::INSP_ROW, family), c.text);
    r.on_hover_text(format!("{label}: {value}"));
    rect
}

/// The round mark of a radio button: 12.5 px, a dot in the accent colour when on (the prototype's native control).
fn radio_dot(ui: &egui::Ui, centre: egui::Pos2, on: bool, c: &ShellColours) {
    let r = 6.25;
    ui.painter().circle(centre, r, c.surface, th::line(if on { c.accent } else { c.border_strong }));
    if on {
        ui.painter().circle_filled(centre, r - 2.5, c.accent);
    }
}

/// A radio button whose text wraps under the mark's right edge (`flex items-center gap-2`), the whole row clickable.
fn radio_row(ui: &mut egui::Ui, on: bool, label: &str, c: &ShellColours) -> egui::Response {
    let gap = 6.25;
    let width = ui.available_width();
    let galley = ui.painter().layout(label.to_string(), egui::FontId::new(th::INSP_ROW, egui::FontFamily::Proportional), c.text, width - 12.5 - gap);
    let h = galley.size().y.max(th::INSP_ROW * 1.5);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::click());
    radio_dot(ui, egui::pos2(rect.left() + 6.25, rect.center().y), on, c);
    ui.painter().galley(egui::pos2(rect.left() + 12.5 + gap, rect.center().y - galley.size().y / 2.0), galley, c.text);
    r
}

/// The same mark and text on one line (the Rate row, which goes on with a weight picker).
fn radio_row_inline(ui: &mut egui::Ui, on: bool, label: &str, c: &ShellColours) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::new(th::INSP_ROW, egui::FontFamily::Proportional), c.text);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(12.5 + 6.25 + galley.size().x, th::INSP_ROW * 1.5), egui::Sense::click());
    radio_dot(ui, egui::pos2(rect.left() + 6.25, rect.center().y), on, c);
    ui.painter().galley(egui::pos2(rect.left() + 12.5 + 6.25, rect.center().y - galley.size().y / 2.0), galley, c.text);
    r
}

/// A full-width `pv-btn pv-btn-xs justify-start` button.
fn action(ui: &mut egui::Ui, label: &str, danger: bool, c: &ShellColours) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), th::INSP_BTN_H), egui::Sense::click());
    let (fill, stroke) = if r.hovered() { (c.hover, c.border) } else { (c.surface, c.border) };
    ui.painter().rect(rect, th::SHELL_BTN_RADIUS, fill, th::line(stroke), egui::StrokeKind::Middle);
    let colour = if danger { if c.dark { egui::Color32::from_rgb(0xF8, 0x71, 0x71) } else { egui::Color32::from_rgb(0xDC, 0x26, 0x26) } } else { c.text };
    ui.painter().text(egui::pos2(rect.left() + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, label, egui::FontId::new(th::TEXT_SHELL_BTN, th::family_medium()), colour);
    r
}

impl MicroParquetApp {
    /// The Column tab (inspector).
    pub(crate) fn render_column_tab(&mut self, ui: &mut egui::Ui) {
        let c = shell_colours(self.dark_mode);
        let mut do_filter: Option<String> = None;
        let mut do_sort: Option<(String, bool)> = None;
        let mut do_remove: Option<String> = None;
        let mut do_summary: Option<(String, SummarySpec)> = None;
        let mut do_treat: Option<(String, TreatAs, Option<String>)> = None;
        let (mut do_format, mut do_type) = (false, false);
        let mut do_split: Option<String> = None;
        let self_log = self.inspector_log;
        let mut new_log = self_log;
        let mut tile_rects: Vec<(String, String, egui::Rect)> = Vec::new();
        let mut bar_rects: Vec<egui::Rect> = Vec::new();
        let mut panel_inner = egui::Rect::NOTHING;
        let (num_format, decimals) = (self.num_format, self.global_decimals);
        ui.scope(|ui| {
            panel_inner = ui.available_rect_before_wrap();
            egui::Frame::NONE.inner_margin(th::INSP_PAD).show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                // v6 RS: the panel's selects are the prototype's small ones (`text-[11px] px-1 py-0.5`)
                for st in [egui::TextStyle::Body, egui::TextStyle::Button] {
                    ui.style_mut().text_styles.insert(st, egui::FontId::proportional(th::SCHEMA_LIST_PT));
                }
                ui.spacing_mut().button_padding = th::SCHEMA_SELECT_PAD;
                ui.spacing_mut().interact_size.y = th::SCHEMA_SELECT_H;
                let Some(tab) = self.tabs.get(self.active_tab) else { return };
                let cols = tab.available_columns();
                let Some(name) = self.selected_column.clone().filter(|c| cols.contains(c)) else {
                    ui.label(egui::RichText::new(words::NO_COLUMN).color(c.muted));
                    return;
                };
                let dtype = tab.cached_slice.column(&name).map(|s| s.dtype().clone()).ok();
                let spec = tab.col_formats.get(&name);
                let key = stats_key(&tab.source, &tab.steps[..tab.exec_steps.min(tab.steps.len())]);
                let stats = tab.column_stats.as_ref().filter(|s| s.column == name);
                let stale = stats.is_none_or(|s| s.key != key);
                let is_number = match stats.map(|s| &s.kind) {
                    Some(k) => *k == ColumnKind::Number,
                    None => dtype.as_ref().is_some_and(|d| d.is_numeric()),
                };

                // name and type
                caption(ui, words::SELECTED, &c);
                ui.add_space(1.5625);
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), th::INSP_NAME * 1.5), egui::Sense::hover());
                let shown = ellipsise(ui, &name, &egui::FontId::new(th::INSP_NAME, th::family_semibold()), r.width());
                ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, shown, egui::FontId::new(th::INSP_NAME, th::family_semibold()), c.text);
                ui.interact(r, ui.scope_id().with("insp_name"), egui::Sense::hover()).on_hover_text(name.clone());
                if let Some(original) = tab.source.file_name_of(&name) {
                    ui.add(egui::Label::new(egui::RichText::new(format!("From file: {original}")).size(th::TEXT_LABEL).color(c.muted)).truncate()).on_hover_text(format!("From file: {original}"));
                }
                ui.add_space(3.125);
                let ty = type_text(stats, dtype.as_ref());
                let badge = ui.painter().layout_no_wrap(ty.clone(), egui::FontId::new(th::INSP_LABEL, th::family_mono_semibold()), c.accent);
                let bsize = egui::vec2(badge.size().x + 12.5, th::INSP_LABEL * 1.5 + 3.125);
                let (brect, _) = ui.allocate_exact_size(bsize, egui::Sense::hover());
                ui.painter().rect_filled(brect, 4.0, c.accent_soft);
                ui.painter().galley(egui::pos2(brect.left() + 6.25, brect.center().y - badge.size().y / 2.0), badge, c.accent);
                ui.add_space(th::INSP_PAD);

                if stale {
                    ui.label(theme::semibold(words::UPDATING).size(theme::TEXT_SMALL).color(c.accent));
                    ui.add_space(th::INSP_CARD_GAP);
                }

                // Treat this column as
                if is_number {
                    let chosen = match &tab.source {
                        TabSource::SingleFile { config, .. } => config.columns.iter().find(|k| k.final_name() == name).and_then(|k| k.treat_as),
                        _ => None,
                    };
                    let current = tab.summary.get(&name).cloned();
                    // what the numbers are read as: the owner's choice, else what the summary says, else the name's guess
                    let reading = chosen.unwrap_or_else(|| match &current {
                        Some(sp) if sp.agg == SummaryAgg::WeightedAvg => TreatAs::Rate,
                        Some(sp) if sp.agg == SummaryAgg::Count => TreatAs::Id,
                        _ => TreatAs::guess(&name),
                    });
                    // Q3b: with no control column, the balance-like column is offered (the prototype opens on Balance), shown in the picker
                    // slice-ok: picks a column by name and type only
                    let weight = current.as_ref().and_then(|sp| sp.weight_col.clone()).or_else(|| tab.control_col.clone().filter(|w| *w != name)).or_else(|| micro_parquet::tab_jobs::guess_balance_column(&tab.cached_slice).filter(|w| *w != name));
                    card(ui, &c, |ui| {
                        caption(ui, words::TREAT, &c);
                        ui.add_space(th::INSP_CARD_GAP);
                        for (i, (t, label)) in [(TreatAs::Plain, words::PLAIN), (TreatAs::Balance, words::BALANCE), (TreatAs::Rate, words::RATE)].into_iter().enumerate() {
                            if i > 0 {
                                ui.add_space(th::INSP_CARD_GAP);
                            }
                            let on = reading == t || (t == TreatAs::Plain && reading == TreatAs::Id);
                            if t != TreatAs::Rate {
                                if radio_row(ui, on, label, &c).clicked() {
                                    do_treat = Some((name.clone(), t, weight.clone()));
                                }
                                continue;
                            }
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.25, 0.0);
                                if radio_row_inline(ui, on, label, &c).clicked() {
                                    do_treat = Some((name.clone(), t, weight.clone()));
                                }
                                crate::ui::kit::controls::combo::from_id_salt("insp_weight")
                                    .width(70.0)
                                    .selected_text(egui::RichText::new(weight.clone().unwrap_or_else(|| "pick a column".to_string())).size(11.0))
                                    .show_ui(ui, |ui| {
                                        for k in cols.iter().filter(|k| **k != name) {
                                            if ui.selectable_label(weight.as_deref() == Some(k.as_str()), k).clicked() {
                                                do_treat = Some((name.clone(), TreatAs::Rate, Some(k.clone())));
                                            }
                                        }
                                    });
                                ui.label(egui::RichText::new(")").size(th::INSP_ROW).color(c.text));
                            });
                        }
                    });
                    ui.add_space(th::INSP_PAD);
                }

                // Distinct and Nulls
                if let Some(st) = stats {
                    ui.scope(|ui| {
                        if stale {
                            ui.set_opacity(theme::DISABLED_OPACITY);
                        }
                        let count = |n: u64| format_with_commas(n as f64, 0);
                        let num = |v: f64| format_metric_value(v, &name, spec, num_format, decimals);
                        let distinct = match (&st.number, &st.text) {
                            (Some(n), _) => Some(n.distinct),
                            (_, Some(t)) => Some(t.distinct),
                            _ => st.distinct,
                        };
                        let tw = (ui.available_width() - th::QA_TILE_GAP) / 2.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = th::QA_TILE_GAP;
                            let d = distinct.map(count).unwrap_or_else(|| micro_parquet::numfmt::NO_NUMBER.to_string());
                            let r = tile(ui, tw, words::DISTINCT, &d, c.text, &c);
                            tile_rects.push((words::DISTINCT.to_string(), d, r));
                            let n = words::nulls(st.blanks, st.rows);
                            let r = tile(ui, tw, words::NULLS, &n, c.accent, &c);
                            tile_rects.push((words::NULLS.to_string(), n, r));
                        });
                        ui.add_space(th::INSP_PAD);
                        let fails = tab.parse_failures.iter().find(|f| f.column == name).map(|f| f.count as u64).unwrap_or(0);
                        if fails > 0 {
                            ui.add(egui::Label::new(egui::RichText::new(format!("{} value{} could not be read as {}.", count(fails), if fails == 1 { "" } else { "s" }, st.dtype)).size(th::INSP_ROW).color(c.warn)).wrap());
                            ui.add_space(th::INSP_PAD);
                        }
                        // Numeric Profile
                        if let Some(n) = &st.number {
                            card(ui, &c, |ui| {
                                caption(ui, words::PROFILE, &c);
                                ui.add_space(th::INSP_CARD_GAP);
                                for (i, (k, v, bold)) in [("Sum", n.sum, true), ("Mean", n.mean, false), ("Min", n.min, false), ("Max", n.max, false)].into_iter().enumerate() {
                                    if i > 0 {
                                        ui.add_space(th::INSP_CARD_GAP);
                                    }
                                    let shown = num(v);
                                    let rect = stat_row(ui, k, &shown, bold, &c);
                                    tile_rects.push((k.to_string(), shown, rect));
                                }
                            });
                            ui.add_space(th::INSP_PAD);
                        }
                        if let Some(d) = &st.date {
                            card(ui, &c, |ui| {
                                caption(ui, "Date range", &c);
                                ui.add_space(th::INSP_CARD_GAP);
                                for (i, (k, v)) in [("Min", d.min), ("Max", d.max)].into_iter().enumerate() {
                                    if i > 0 {
                                        ui.add_space(th::INSP_CARD_GAP);
                                    }
                                    let shown = micro_parquet::summary::date_text(v);
                                    let rect = stat_row(ui, k, &shown, false, &c);
                                    tile_rects.push((k.to_string(), shown, rect));
                                }
                            });
                            ui.add_space(th::INSP_PAD);
                        }
                    });
                }

                // Quick Actions
                let (line, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 0.0), egui::Sense::hover());
                ui.painter().hline(line.x_range(), line.top(), th::line(c.border));
                ui.add_space(6.25);
                caption(ui, words::ACTIONS, &c);
                ui.add_space(th::INSP_CARD_GAP);
                if action(ui, words::SORT_ASC, false, &c).clicked() {
                    do_sort = Some((name.clone(), false));
                }
                ui.add_space(th::INSP_CARD_GAP);
                if action(ui, words::SORT_DESC, false, &c).clicked() {
                    do_sort = Some((name.clone(), true));
                }
                ui.add_space(th::INSP_CARD_GAP);
                if action(ui, words::REMOVE, true, &c).clicked() {
                    do_remove = Some(name.clone());
                }
                // kept from the older inspector
                ui.add_space(th::INSP_CARD_GAP);
                if action(ui, words::FILTER, false, &c).clicked() {
                    do_filter = Some(name.clone());
                }
                if dtype.as_ref().is_some_and(micro_parquet::dates::is_date_type) {
                    ui.add_space(th::INSP_CARD_GAP);
                    if action(ui, words::SPLIT, false, &c).clicked() {
                        do_split = Some(name.clone());
                    }
                }
                ui.add_space(th::INSP_CARD_GAP);
                if action(ui, words::FORMAT, false, &c).clicked() {
                    do_format = true;
                }
                if matches!(tab.source, TabSource::SingleFile { .. }) {
                    ui.add_space(th::INSP_CARD_GAP);
                    if action(ui, words::TYPE, false, &c).on_hover_text(words::TYPE_NOTE).clicked() {
                        do_type = true;
                    }
                }
                // the summary row's own choice (Count, Distinct, Max ... for any column)
                ui.add_space(th::INSP_PAD);
                let current = tab.summary.get(&name).cloned().unwrap_or_else(|| match dtype.as_ref() {
                    Some(d) => micro_parquet::summary::default_spec_for(d, &name, tab.control_col.as_deref()),
                    None => SummarySpec::default(),
                });
                ui.horizontal(|ui| {
                    ui.label(theme::semibold("Summary row").size(th::INSP_ROW).color(c.muted));
                    crate::ui::kit::controls::combo::from_id_salt("insp_summary").selected_text(current.agg.label()).show_ui(ui, |ui| {
                        for agg in SummaryAgg::all() {
                            let needs_numbers = matches!(agg, SummaryAgg::Sum | SummaryAgg::Average | SummaryAgg::WeightedAvg);
                            if ui.add_enabled(!needs_numbers || is_number, egui::Button::selectable(current.agg == *agg, agg.label())).clicked() {
                                do_summary = Some((name.clone(), SummarySpec { agg: *agg, weight_col: current.weight_col.clone() }));
                            }
                        }
                    });
                });
                if current.agg == SummaryAgg::WeightedAvg {
                    ui.add_space(th::INSP_CARD_GAP);
                    ui.horizontal(|ui| {
                        ui.label(theme::semibold("Weight").size(th::INSP_ROW).color(c.muted));
                        crate::ui::colpick::SearchCombo::from_id_salt("insp_weight_summary")
                            .selected_text(current.weight_col.clone().unwrap_or_else(|| "pick a column".to_string()))
                            .show_ui(ui, cols.len(), |ui, pick_q| {
                                for k in cols.iter().filter(|k| crate::ui::colpick::hit(pick_q, k)) {
                                    if k != &name && ui.selectable_label(current.weight_col.as_deref() == Some(k.as_str()), k).clicked() {
                                        do_summary = Some((name.clone(), SummarySpec { agg: SummaryAgg::WeightedAvg, weight_col: Some(k.clone()) }));
                                    }
                                }
                            });
                    });
                }

                // the charts and lists the older inspector had, after the prototype's blocks
                if let Some(st) = stats {
                    ui.add_space(th::INSP_PAD);
                    ui.scope(|ui| {
                        if stale {
                            ui.set_opacity(theme::DISABLED_OPACITY);
                        }
                        let count = |n: u64| format_with_commas(n as f64, 0);
                        let num = |v: f64| format_metric_value(v, &name, spec, num_format, decimals);
                        // the distribution, or the months of a date column
                        let mut log = self_log;
                        if let Some(n) = &st.number {
                            let nb = n.histogram.len();
                            let step = (n.range_hi - n.range_lo) / nb as f64;
                            let bars: Vec<(u64, String)> = n
                                .histogram
                                .iter()
                                .enumerate()
                                .map(|(i, k)| {
                                    let (a, b) = if step > 0.0 { (n.range_lo + step * i as f64, n.range_lo + step * (i + 1) as f64) } else { (n.range_lo, n.range_hi) };
                                    (*k, format!("{} to {}: {} value{}", num(a), num(b), count(*k), if *k == 1 { "" } else { "s" }))
                                })
                                .collect();
                            let caption_text = if n.range_hi > n.range_lo {
                                format!("{} bars from {} to {} (the 1st to the 99th percentile)", nb, num(n.range_lo), num(n.range_hi))
                            } else {
                                format!("{} bar: every value in range is {}", 1, num(n.range_lo))
                            };
                            let plural = |k: u64| if k == 1 { "value" } else { "values" };
                            let extra = (n.below + n.above > 0).then(|| format!("{} {} below range, {} {} above range", count(n.below), plural(n.below), count(n.above), plural(n.above)));
                            chart(ui, &c, "Distribution", &bars, caption_text, extra, &mut log, &mut bar_rects);
                            ui.add_space(th::INSP_PAD);
                        }
                        if let Some(dt) = &st.date {
                            let shown: &[(i32, u32, u64)] = if dt.months.len() > theme::INSPECTOR_MAX_MONTHS { &dt.months[dt.months.len() - theme::INSPECTOR_MAX_MONTHS..] } else { &dt.months };
                            if !shown.is_empty() {
                                let bars: Vec<(u64, String)> = shown.iter().map(|(y, m, k)| (*k, format!("{:04}-{:02}: {} value{}", y, m, count(*k), if *k == 1 { "" } else { "s" }))).collect();
                                let first = shown[0];
                                let last = shown[shown.len() - 1];
                                let mut cap = format!("{} month{} from {:04}-{:02} to {:04}-{:02}", dt.months.len(), if dt.months.len() == 1 { "" } else { "s" }, dt.months[0].0, dt.months[0].1, dt.months[dt.months.len() - 1].0, dt.months[dt.months.len() - 1].1);
                                if shown.len() < dt.months.len() {
                                    cap.push_str(&format!("; the bars show the last {} ({:04}-{:02} to {:04}-{:02})", shown.len(), first.0, first.1, last.0, last.1));
                                }
                                chart(ui, &c, "Values per month", &bars, cap, None, &mut log, &mut bar_rects);
                                ui.add_space(th::INSP_PAD);
                            }
                        }
                        new_log = log;
                        if let Some(t) = &st.text {
                            card(ui, &c, |ui| {
                                caption(ui, &format!("Most frequent (top {})", t.top.len().min(micro_parquet::column_stats::TOP_VALUES)), &c);
                                for (v, k) in &t.top {
                                    ui.add_space(th::INSP_CARD_GAP);
                                    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), th::INSP_ROW * 1.5), egui::Sense::hover());
                                    let right = ui.painter().text(rect.right_center(), egui::Align2::RIGHT_CENTER, count(*k), egui::FontId::new(th::TEXT_COUNT, egui::FontFamily::Monospace), c.muted);
                                    let font = egui::FontId::new(th::INSP_ROW, egui::FontFamily::Proportional);
                                    let cut = ellipsise(ui, v, &font, (right.left() - rect.left() - 6.25).max(10.0));
                                    ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, cut, font, c.text);
                                    r.on_hover_text(v.clone());
                                }
                            });
                            ui.add_space(th::INSP_PAD);
                        }
                    });
                }
            });
        });

        self.inspector_log = new_log;
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("inspector_report"), InspectorReport { inner: panel_inner, tiles: tile_rects, bars: bar_rects }));
        if let Some(col) = do_filter {
            self.open_filter_editor_for_column(&col);
        }
        if let Some((col, desc)) = do_sort {
            self.sort_from_header(&col, desc, false);
        }
        if let Some(col) = do_remove {
            self.remove_selected_column(&col);
        }
        if let Some((col, spec)) = do_summary {
            self.set_summary(&col, spec);
        }
        if let Some((col, how, weight)) = do_treat {
            self.set_treat_as(&col, how, weight);
        }
        if do_format {
            self.init_tool_defaults_from_active_tab();
            self.active_tool = ActiveToolModal::ManageColumns;
        }
        if do_type {
            self.open_schema_modal_for_active_tab();
        }
        if let Some(col) = do_split {
            self.open_split_date(Some(col));
        }
    }

    /// "Remove Column": a selection step that keeps every other column. The control column is never removed (the totals
    /// are checked against it), and the last column stays.
    pub(crate) fn remove_selected_column(&mut self, column: &str) {
        let Some(tab) = self.tabs.get(self.active_tab) else { return };
        if tab.control_col.as_deref() == Some(column) {
            self.status_message = words::CONTROL_KEPT.to_string();
            return;
        }
        let keep: Vec<String> = tab.available_columns().into_iter().filter(|k| k != column).collect();
        if keep.is_empty() {
            self.status_message = words::LAST_COLUMN.to_string();
            return;
        }
        self.selected_column = None;
        self.push_step_to_active_tab(TransformStep::SelectAndReorderColumns { cols: keep }, false);
    }

    /// The owner picks how the column's numbers are read (undoable): the summary row follows, and a file's schema remembers it.
    pub(crate) fn set_treat_as(&mut self, column: &str, how: TreatAs, weight: Option<String>) {
        let Some(control) = self.tabs.get(self.active_tab).map(|t| t.control_col.clone()) else { return };
        let mut spec = how.summary(control.as_deref(), column);
        if how == TreatAs::Rate {
            // a weight the owner picked wins over the control column
            if let Some(w) = weight.filter(|w| w != column) {
                spec = SummarySpec { agg: SummaryAgg::WeightedAvg, weight_col: Some(w) };
            }
        }
        self.edit_tab(self.active_tab, format!("Treat {column} as {}", how.label()), |tab| {
            if let TabSource::SingleFile { config, .. } = &mut tab.source {
                if let Some(k) = config.columns.iter_mut().find(|k| k.final_name() == column) {
                    let was_rate = k.treat_as == Some(TreatAs::Rate);
                    k.treat_as = TreatAs::to_store(how, column);
                    // RS: a column marked Rate % shows as a percent; unmarked, the percent it was given goes back to Auto
                    if was_rate && how != TreatAs::Rate {
                        if let Some(f) = tab.col_formats.get_mut(column).filter(|f| f.fmt_type == micro_parquet::models::MetricFormatType::PercentAsIs) {
                            f.fmt_type = micro_parquet::models::MetricFormatType::Auto;
                        }
                    }
                }
            }
            micro_parquet::treat_as::Roles::of_source(&tab.source).apply_formats(&mut tab.col_formats);
            tab.summary.insert(column.to_string(), spec);
            tab.summary_cells.retain(|k| k.column != column);
            true
        });
        self.submit_summary(self.active_tab);
    }
}

/// `p-2.5 rounded-lg pv-elevated border`: a 10 px label over a 14 px semibold value.
fn tile(ui: &mut egui::Ui, w: f32, label: &str, value: &str, colour: egui::Color32, c: &ShellColours) -> egui::Rect {
    let h = 2.0 + 2.0 * th::QA_TILE_PAD + th::QA_TILE_LABEL * 1.5 + th::QA_TILE_VALUE * 1.5;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let p = ui.painter();
    p.rect(rect, th::CARD_RADIUS_LG, c.elevated, th::line(c.border), egui::StrokeKind::Middle);
    let x = rect.left() + 1.0 + th::QA_TILE_PAD;
    let y = rect.top() + 1.0 + th::QA_TILE_PAD;
    p.text(egui::pos2(x, y), egui::Align2::LEFT_TOP, label, egui::FontId::new(th::QA_TILE_LABEL, egui::FontFamily::Proportional), c.muted);
    p.text(egui::pos2(x, y + th::QA_TILE_LABEL * 1.5), egui::Align2::LEFT_TOP, value, egui::FontId::new(th::QA_TILE_VALUE, th::family_semibold()), colour);
    r.on_hover_text(format!("{label}: {value}"));
    rect
}

/// A bar chart of the inspector: bars scale with the count or its logarithm; each bar says what it holds on hover.
#[allow(clippy::too_many_arguments)]
fn chart(ui: &mut egui::Ui, c: &ShellColours, title: &str, bars: &[(u64, String)], caption_text: String, extra: Option<String>, log: &mut bool, bar_rects: &mut Vec<egui::Rect>) {
    card(ui, c, |ui| {
        ui.horizontal(|ui| {
            ui.label(theme::semibold(title.to_uppercase()).size(th::INSP_LABEL).color(c.muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::ui::kit::controls::checkbox(ui, log, "Log scale").on_hover_text("Bar heights follow the logarithm of the count, so a few large bars do not hide the small ones");
            });
        });
        ui.add_space(th::INSP_CARD_GAP);
        let scale = |n: u64| if *log { (1.0 + n as f32).ln() } else { n as f32 };
        let max = bars.iter().map(|b| scale(b.0)).fold(f32::MIN_POSITIVE, f32::max);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::HISTOGRAM_H), egui::Sense::hover());
        let w = rect.width() / bars.len().max(1) as f32;
        for (i, (n, tip)) in bars.iter().enumerate() {
            let h = (scale(*n) / max) * rect.height();
            let slot = egui::Rect::from_min_max(egui::pos2(rect.left() + i as f32 * w, rect.top()), egui::pos2(rect.left() + (i as f32 + 1.0) * w, rect.bottom()));
            let bar = egui::Rect::from_min_max(egui::pos2(slot.left() + theme::HISTOGRAM_BAR_GAP, rect.bottom() - h), egui::pos2(slot.right() - theme::HISTOGRAM_BAR_GAP, rect.bottom()));
            ui.painter().rect_filled(bar, theme::ROUNDING_BAR_TOP, c.accent.gamma_multiply(theme::HISTOGRAM_BAR_ALPHA));
            let id = ui.scope_id().with(("bar", title, i));
            ui.interact(slot, id, egui::Sense::hover()).on_hover_text(tip.clone());
            bar_rects.push(slot);
        }
        ui.add_space(th::INSP_CARD_GAP);
        ui.add(egui::Label::new(egui::RichText::new(caption_text).size(theme::TEXT_LABEL).color(c.muted)).wrap());
        if let Some(e) = extra {
            ui.add(egui::Label::new(egui::RichText::new(e).size(theme::TEXT_LABEL).color(c.text)).wrap());
        }
    });
}

/// `text` cut with "…" so it fits `max_w`.
fn ellipsise(ui: &egui::Ui, text: &str, font: &egui::FontId, max_w: f32) -> String {
    let width = |t: &str| ui.fonts_mut(|f| f.layout_no_wrap(t.to_string(), font.clone(), egui::Color32::WHITE).size().x);
    if width(text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    for n in (1..chars.len()).rev() {
        let cut = chars[..n].iter().collect::<String>().trim_end().to_string() + "\u{2026}";
        if width(&cut) <= max_w {
            return cut;
        }
    }
    "\u{2026}".to_string()
}
