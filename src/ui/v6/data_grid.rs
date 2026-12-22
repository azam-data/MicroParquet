//! v6 D6: the Data page's grid as the v6 prototype draws it (Pivotry-v6.html, `renderDataStudio`): on the canvas, a ruled table
//! with one heading row (type badge, name, ▾ for the column's menu), one quiet summary row (Σ, "Count · 36 ▾") and compact rows
//! with a line under each row and between columns. The selected column is tinted. Sizes are `DP_*` in the theme.
//!
//! The Classic layout (MicroParquet) keeps its own grid (`table.rs`). The cell texts, the summary values and the menus are the
//! same functions both grids call, so the numbers never differ.

use super::ShellColours;
use crate::ui::prelude::*;
use crate::ui::table::{cached_cell_text, cell_kind, copy_menu_items, effective_spec, paint_type_badge_sized, summary_band_text, type_badge_width_sized, CellKind, CellRect, CellVisual, GridAction, GridReport, SummaryView};

/// The ▾ of a heading and of a summary cell: the prototype's character, painted as a triangle because the app's fonts
/// have no glyph for it (egui's fallback drew a dot). Its size follows the browser's ▾ at that font size.
fn caret_size(font: f32) -> egui::Vec2 {
    egui::vec2(font * theme::DP_CARET_W, font * theme::DP_CARET_H)
}

fn paint_caret(p: &egui::Painter, centre: egui::Pos2, font: f32, colour: egui::Color32) {
    let s = caret_size(font);
    let pts = vec![centre + egui::vec2(-s.x * 0.5, -s.y * 0.5), centre + egui::vec2(s.x * 0.5, -s.y * 0.5), centre + egui::vec2(0.0, s.y * 0.5)];
    p.add(egui::Shape::convex_polygon(pts, colour, egui::Stroke::NONE));
}

fn text_w(ctx: &egui::Context, text: &str, font: egui::FontId) -> f32 {
    ctx.fonts(|f| f.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE).size().x)
}

/// Numbers are mono (`td.text-right mono`); dates, codes and words are Source Sans, as the prototype draws them.
fn cell_font(kind: CellKind) -> egui::FontId {
    match kind {
        CellKind::Number => egui::FontId::monospace(theme::DP_TEXT),
        _ => egui::FontId::proportional(theme::DP_TEXT),
    }
}

/// A cell's lines: the one under it and the one at its right (`border-b border-r pv-border`).
fn rule(ui: &egui::Ui, r: egui::Rect, c: &ShellColours) {
    let s = egui::Stroke::new(1.0_f32, c.border);
    ui.painter().hline(r.x_range(), r.bottom() - 0.5, s);
    ui.painter().vline(r.right() - 0.5, r.y_range(), s);
}

/// The column's menu (the ▾ in its heading, or a right-click): sorting and copying.
fn column_menu(ui: &mut egui::Ui, name: &str, sorted: bool, action: &mut Option<GridAction>) {
    for (label, desc, add) in [
        ("Sort lowest first", false, false),
        ("Sort highest first", true, false),
        ("Add as next sort level (lowest first)", false, true),
        ("Add as next sort level (highest first)", true, true),
    ] {
        if ui.button(label).clicked() {
            *action = Some(GridAction::Sort(name.to_string(), desc, add));
            ui.close_menu();
        }
    }
    if sorted && ui.button("Remove sort").clicked() {
        *action = Some(GridAction::ClearSort);
        ui.close_menu();
    }
    ui.separator();
    copy_menu_items(ui, action);
}

/// The summary's choices (a click on the summary cell): every aggregation the app has; the weighted average takes the first
/// balance-like column as its weight.
fn summary_menu(ui: &mut egui::Ui, s: &polars::prelude::Series, spec: &SummarySpec, weight_guess: Option<&str>, action: &mut Option<GridAction>) {
    let name = s.name().to_string();
    let numeric = s.dtype().is_numeric();
    for agg in SummaryAgg::all() {
        let needs_numbers = matches!(agg, SummaryAgg::Sum | SummaryAgg::Average | SummaryAgg::WeightedAvg);
        let enabled = !needs_numbers || numeric;
        let resp = ui.add_enabled(enabled, egui::SelectableLabel::new(spec.agg == *agg, agg.label()));
        let resp = if enabled { resp } else { resp.on_disabled_hover_text(format!("{} needs a number column.", agg.label())) };
        if resp.clicked() {
            let mut next = SummarySpec { agg: *agg, weight_col: spec.weight_col.clone() };
            if *agg == SummaryAgg::WeightedAvg && next.weight_col.is_none() {
                next.weight_col = weight_guess.filter(|w| *w != name).map(str::to_string);
            }
            *action = Some(GridAction::SetSummary(name.clone(), next));
            ui.close_menu();
        }
    }
}

/// What the grid needs besides the page of rows.
pub(crate) struct Grid6<'a> {
    pub df: &'a DataFrame,
    pub col_formats: &'a HashMap<String, ColumnFormatSpec>,
    pub row_offset: usize,
    pub num_format: NumberDisplayFormat,
    pub decimals: usize,
    pub tab_id: u64,
    pub selected: Option<&'a str>,
    pub sort_marks: &'a HashMap<String, (usize, bool)>,
    pub summary: Option<&'a SummaryView<'a>>,
}

/// Draws the grid on the canvas. Returns what the user did, if anything.
pub(crate) fn render_grid6(ui: &mut egui::Ui, g: &Grid6, dark: bool) -> Option<GridAction> {
    use micro_parquet::table_layout::{MAX_COLUMN_WIDTH, SAMPLE_ROWS};
    let c = super::shell_colours(dark);
    let subtle = theme::dp_subtle(c.surface, c.accent, dark);
    let ctx = ui.ctx().clone();
    let df = g.df;
    let cols = df.get_columns();
    let num_rows = df.height();
    let tab_id = g.tab_id;
    let mut action: Option<GridAction> = None;
    let weight_guess = micro_parquet::tab_jobs::guess_balance_column(df);
    let show_rows: Option<crate::ui::drill::PivotRowsUi> = ctx.data(|d| d.get_temp(egui::Id::new(("grid_show_rows", tab_id))));
    let shading: Option<Vec<Vec<micro_parquet::models::Shade>>> = ctx.data(|d| d.get_temp(egui::Id::new(("grid_shading", tab_id))));
    let blank_notes: Vec<micro_parquet::pivot_table::CellNote> = ctx.data(|d| d.get_temp(egui::Id::new(("grid_notes", tab_id)))).unwrap_or_default();
    let mut noted_cells: Vec<(String, egui::Rect)> = Vec::new();
    let mut report = GridReport::default();
    let want_x = ctx.data_mut(|d| d.remove_temp::<f32>(egui::Id::new(("grid_scroll_x", tab_id))));
    let want_y = ctx.data_mut(|d| d.remove_temp::<f32>(egui::Id::new(("grid_scroll_y", tab_id))));
    let pad = theme::DP_CELL_PAD_X;
    let sum_font = egui::FontId::proportional(theme::DP_SUM_TEXT);
    let sum_value_font = egui::FontId::new(theme::DP_SUM_TEXT, theme::family_mono_semibold());

    // Widths: the widest of the heading (badge, name, ▾), the summary ("Count · 36 ▾") and the first rows' texts.
    let kinds: Vec<CellKind> = cols.iter().map(cell_kind).collect();
    let summary_parts: Vec<(String, String)> = cols
        .iter()
        .map(|s| match g.summary {
            Some(sv) => {
                let spec = effective_spec(s, sv);
                let on = spec.agg != SummaryAgg::None;
                let (text, _) = summary_band_text(sv, s.name().as_str(), on, g.col_formats.get(s.name().as_str()), g.num_format, g.decimals);
                (spec.agg.label().to_string(), text)
            }
            None => (String::new(), String::new()),
        })
        .collect();
    let widths: Vec<f32> = cols
        .iter()
        .zip(&kinds)
        .zip(&summary_parts)
        .map(|((s, kind), (word, value))| {
            let head = type_badge_width_sized(&ctx, s.dtype(), theme::DP_BADGE_PAD_X, theme::DP_HEAD_GAP)
                + text_w(&ctx, s.name().as_str(), egui::FontId::new(theme::DP_TEXT, theme::family_semibold()))
                + theme::DP_HEAD_CARET_GAP
                + caret_size(theme::DP_HEAD_CARET).x
                + theme::DP_HEAD_GAP * 0.5;
            let sum = if g.summary.is_some() {
                text_w(&ctx, &format!("{word} \u{b7}"), sum_font.clone()) + theme::DP_SUM_GAP + text_w(&ctx, value, sum_value_font.clone()) + theme::DP_SUM_CARET_GAP + caret_size(theme::DP_SUM_CARET).x
            } else {
                0.0
            };
            let cells = (0..num_rows.min(SAMPLE_ROWS)).map(|r| text_w(&ctx, &cached_cell_text(s, r, g.col_formats, g.num_format, g.decimals).0, cell_font(*kind))).fold(0.0f32, f32::max);
            (head.max(sum).max(cells) + 2.0 * pad + 1.0).clamp(theme::DP_COL_MIN_W, MAX_COLUMN_WIDTH)
        })
        .collect();
    let rowno_w = text_w(&ctx, &format_with_commas((g.row_offset + num_rows.max(1)) as f64, 0), egui::FontId::proportional(theme::DP_ROWNO_TEXT)) + 2.0 * theme::DP_ROWNO_PAD_X + 1.0;
    // the table is as wide as the canvas when its columns are narrower (`table.w-full`): the room left is shared out
    let avail = ui.available_width() - 2.0;
    let total: f32 = widths.iter().sum::<f32>() + rowno_w;
    let grow = if total < avail && total > 0.0 { (avail - rowno_w) / (total - rowno_w) } else { 1.0 };
    let head_h = theme::DP_HEAD_H + if g.summary.is_some() { theme::DP_SUM_H } else { 0.0 };

    let framed = egui::Frame::none().fill(c.surface).stroke(egui::Stroke::new(1.0_f32, c.border)).show(ui, |ui| {
        let frame_inner = ui.max_rect();
        let mut area = egui::ScrollArea::horizontal().id_salt(("grid6_x", tab_id)).auto_shrink([false, true]);
        if let Some(x) = want_x {
            area = area.horizontal_scroll_offset(x);
        }
        area.show(ui, |ui| {
            let limit = ui.clip_rect().intersect(frame_inner);
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let mut builder = TableBuilder::new(ui)
                .id_salt(("data_grid6", tab_id))
                .striped(false)
                .resizable(true)
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::exact(rowno_w));
            if let Some(y) = want_y {
                builder = builder.vertical_scroll_offset(y);
            }
            for w in &widths {
                builder = builder.column(Column::initial(*w * grow).at_least(theme::DP_COL_MIN_W).clip(true).resizable(true));
            }
            builder
                .header(head_h, |mut header| {
                    header.col(|ui| {
                        let r = ui.max_rect();
                        let head = egui::Rect::from_min_size(r.min, egui::vec2(r.width(), theme::DP_HEAD_H)).intersect(limit);
                        ui.painter().rect_filled(head, 0.0, c.elevated);
                        rule(ui, head, &c);
                        ui.painter().text(head.center(), egui::Align2::CENTER_CENTER, "#", egui::FontId::new(theme::DP_ROWNO_TEXT, theme::family_medium()), c.muted);
                        if g.summary.is_some() {
                            let sum = egui::Rect::from_min_size(egui::pos2(r.left(), head.bottom()), egui::vec2(r.width(), theme::DP_SUM_H)).intersect(limit);
                            ui.painter().rect_filled(sum, 0.0, subtle);
                            rule(ui, sum, &c);
                            ui.painter().text(sum.center(), egui::Align2::CENTER_CENTER, "\u{3a3}", egui::FontId::new(theme::DP_SUM_TEXT, theme::family_semibold()), c.muted);
                        }
                    });
                    for ((s, kind), (word, _)) in cols.iter().zip(&kinds).zip(&summary_parts) {
                        header.col(|ui| {
                            let cell = ui.max_rect();
                            let name = s.name().to_string();
                            let is_sel = g.selected == Some(name.as_str());
                            let head = egui::Rect::from_min_size(cell.min, egui::vec2(cell.width(), theme::DP_HEAD_H));
                            let resp = ui.interact(head, ui.id().with(("hdr6", name.as_str())), egui::Sense::click());
                            ui.painter().with_clip_rect(limit).rect_filled(head, 0.0, if is_sel { c.accent_soft } else if resp.hovered() { c.hover } else { c.elevated });
                            rule(ui, head, &c);
                            report.header.push((name.clone(), CellRect { layout: head, clip: ui.clip_rect() }));
                            // ▾ at the right end opens the column's menu
                            let caret_w = caret_size(theme::DP_HEAD_CARET).x;
                            let caret_rect = egui::Rect::from_center_size(egui::pos2(head.right() - pad - caret_w * 0.5, head.center().y), egui::vec2(caret_w + theme::DP_HEAD_GAP, theme::DP_HEAD_H - 2.0 * theme::DP_HEAD_GAP));
                            let caret = ui.interact(caret_rect, ui.id().with(("hdr6_caret", name.as_str())), egui::Sense::click());
                            paint_caret(&ui.painter().with_clip_rect(limit), caret_rect.center(), theme::DP_HEAD_CARET, if caret.hovered() { c.text } else { c.muted });
                            let inner = egui::Rect::from_min_max(egui::pos2(head.left() + pad, head.top()), egui::pos2(caret_rect.left() - theme::DP_HEAD_CARET_GAP, head.bottom()));
                            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                                ui.set_clip_rect(inner.intersect(limit));
                                ui.spacing_mut().item_spacing.x = 0.0;
                                paint_type_badge_sized(ui, s.dtype(), theme::tokens(dark), theme::DP_BADGE_PAD_X, theme::DP_HEAD_GAP);
                                let mut title = name.clone();
                                if let Some((level, desc)) = g.sort_marks.get(&name) {
                                    title = format!("{} {}{}", title, if *desc { "\u{25bc}" } else { "\u{25b2}" }, if g.sort_marks.len() > 1 { level.to_string() } else { String::new() });
                                }
                                ui.add(egui::Label::new(egui::RichText::new(title).font(egui::FontId::new(theme::DP_TEXT, theme::family_semibold())).color(if is_sel { c.accent } else { c.text })).truncate().selectable(false));
                            });
                            let resp = resp.on_hover_text(format!("{}  \u{b7}  {:?}\nClick to inspect \u{b7} \u{25be} or right-click for column actions", name, s.dtype()));
                            if resp.clicked() {
                                action = Some(GridAction::Select(name.clone()));
                            }
                            let sorted = !g.sort_marks.is_empty();
                            resp.context_menu(|ui| column_menu(ui, &name, sorted, &mut action));
                            let menu_id = ui.id().with(("hdr6_menu", name.as_str()));
                            if caret.clicked() {
                                ui.memory_mut(|m| m.toggle_popup(menu_id));
                            }
                            egui::popup_below_widget(ui, menu_id, &caret, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                                ui.set_min_width(theme::RIBBON_MENU_W);
                                column_menu(ui, &name, sorted, &mut action);
                            });
                            if action.is_some() {
                                ui.memory_mut(|m| {
                                    if m.is_popup_open(menu_id) {
                                        m.close_popup()
                                    }
                                });
                            }

                            // the summary row: "Count · 36 ▾", a click opens the choices
                            if let Some(sv) = g.summary {
                                let sum = egui::Rect::from_min_size(egui::pos2(cell.left(), head.bottom()), egui::vec2(cell.width(), theme::DP_SUM_H));
                                let sresp = ui.interact(sum, ui.id().with(("sum6", name.as_str())), egui::Sense::click());
                                ui.painter().with_clip_rect(limit).rect_filled(sum, 0.0, if sresp.hovered() { c.accent_soft } else { subtle });
                                rule(ui, sum, &c);
                                let spec = effective_spec(s, sv);
                                let on = spec.agg != SummaryAgg::None;
                                let (value, note) = summary_band_text(sv, &name, on, g.col_formats.get(&name), g.num_format, g.decimals);
                                let inner = sum.shrink2(egui::vec2(pad, 0.0));
                                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                                    ui.set_clip_rect(inner.intersect(limit));
                                    ui.add(egui::Label::new(egui::RichText::new(format!("{word} \u{b7}")).font(sum_font.clone()).color(c.muted)).selectable(false));
                                    ui.add_space(theme::DP_SUM_GAP);
                                    ui.add(egui::Label::new(egui::RichText::new(value).font(sum_value_font.clone()).color(c.accent)).truncate().selectable(false));
                                    ui.add_space(theme::DP_SUM_CARET_GAP);
                                    let (cr, _) = ui.allocate_exact_size(caret_size(theme::DP_SUM_CARET), egui::Sense::hover());
                                    paint_caret(ui.painter(), cr.center(), theme::DP_SUM_CARET, c.muted);
                                });
                                let tip = match note {
                                    Some(n) => format!("{n}\nClick to choose Sum, Average, Min, Max, Count\u{2026}"),
                                    None => "Click to choose Sum, Average, Min, Max, Count\u{2026}".to_string(),
                                };
                                let sresp = sresp.on_hover_text(tip);
                                let sum_id = ui.id().with(("sum6_menu", name.as_str()));
                                if sresp.clicked() {
                                    ui.memory_mut(|m| m.toggle_popup(sum_id));
                                }
                                let mut picked = None;
                                egui::popup_below_widget(ui, sum_id, &sresp, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                                    ui.set_min_width(theme::RIBBON_MENU_W);
                                    summary_menu(ui, s, &spec, weight_guess.as_deref(), &mut picked);
                                });
                                if picked.is_some() {
                                    ui.memory_mut(|m| m.close_popup());
                                    action = picked;
                                }
                                report.summary.push((name.clone(), CellRect { layout: sum, clip: ui.clip_rect() }));
                            }
                            let _ = kind;
                        });
                    }
                })
                .body(|body| {
                    body.rows(theme::DP_ROW_H, num_rows, |mut row| {
                        let r_idx = row.index();
                        row.col(|ui| {
                            let r = ui.max_rect();
                            rule(ui, r, &c);
                            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format_with_commas((g.row_offset + r_idx + 1) as f64, 0), egui::FontId::proportional(theme::DP_ROWNO_TEXT), c.muted);
                        });
                        for (c_idx, (s, kind)) in cols.iter().zip(&kinds).enumerate() {
                            row.col(|ui| {
                                let r = ui.max_rect();
                                let is_sel = g.selected == Some(s.name().as_str());
                                let shade = shading.as_ref().and_then(|v| v.get(r_idx)).and_then(|v| v.get(c_idx)).and_then(|sh| theme::migration_fill(theme::tokens(dark), *sh));
                                if let Some(fill) = shade {
                                    ui.painter().rect_filled(r, 0.0, fill);
                                } else if is_sel {
                                    ui.painter().rect_filled(r, 0.0, subtle);
                                }
                                rule(ui, r, &c);
                                let (text, state) = cached_cell_text(s, r_idx, g.col_formats, g.num_format, g.decimals);
                                let is_null = state == CellVisual::Null;
                                let rich = egui::RichText::new(text.as_ref()).font(cell_font(*kind));
                                let rich = match state {
                                    CellVisual::Blank => rich.italics().color(c.muted),
                                    CellVisual::Null => rich.color(c.muted),
                                    CellVisual::Value => rich.color(c.text),
                                };
                                let layout = if *kind == CellKind::Number { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
                                let inner = r.shrink2(egui::vec2(pad, 0.0));
                                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner).layout(layout), |ui| {
                                    let lr = ui.add(egui::Label::new(rich).truncate().selectable(false).sense(egui::Sense::click()));
                                    let rows_here = show_rows.as_ref().is_some_and(|p| !p.labels.iter().any(|l| l == s.name().as_str()));
                                    let blank_why = if is_null { blank_notes.iter().find(|n| n.row == g.row_offset + r_idx && n.column == s.name().as_str()).map(|n| n.text.clone()) } else { None };
                                    let rows_off = if rows_here { show_rows.as_ref().and_then(|p| p.reason_for(s.name().as_str())).or(blank_why.clone()) } else { None };
                                    // a double-click's second press is also a click: it must not pick the column instead
                                    if rows_here && lr.double_clicked() && blank_why.is_none() {
                                        action = Some(GridAction::ShowRows(g.row_offset + r_idx, s.name().to_string()));
                                    } else if lr.clicked() {
                                        action = Some(GridAction::Select(s.name().to_string()));
                                    }
                                    if let Some(n) = &blank_why {
                                        lr.clone().on_hover_text(n.as_str());
                                        noted_cells.push((n.clone(), lr.rect));
                                    }
                                    lr.context_menu(|ui| {
                                        if rows_here {
                                            let item = ui.add_enabled(rows_off.is_none(), egui::Button::new("Show rows"));
                                            let item = match &rows_off {
                                                Some(why) => item.on_disabled_hover_text(why.as_str()),
                                                None => item.on_hover_text("Open the rows this cell adds up in a new tab (or double-click the cell)"),
                                            };
                                            if item.clicked() {
                                                action = Some(GridAction::ShowRows(g.row_offset + r_idx, s.name().to_string()));
                                                ui.close_menu();
                                            }
                                            ui.separator();
                                        }
                                        copy_menu_items(ui, &mut action);
                                    });
                                    let cut = text.chars().count() > 6 && lr.rect.width() >= inner.width() - 0.5;
                                    if cut {
                                        lr.on_hover_text(text.as_ref());
                                    }
                                });
                            });
                        }
                    });
                });
        });
    });
    report.frame = Some(framed.response.rect);
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new(("grid_report", tab_id)), report);
        d.insert_temp(egui::Id::new(("grid_notes_drawn", tab_id)), noted_cells);
    });
    action
}

/// The rows of the page the grid shows and the way to the next page: under the grid, only when the table has more rows than
/// one page (the prototype shows every row; the app reads a page at a time so a million rows open at once).
pub(crate) struct PagerAct {
    pub first: bool,
    pub prev: bool,
    pub next: bool,
}

pub(crate) fn pager(ui: &mut egui::Ui, from: usize, to: usize, total: usize, can_prev: bool, can_next: bool, dark: bool) -> PagerAct {
    let c = super::shell_colours(dark);
    let mut act = PagerAct { first: false, prev: false, next: false };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::DP_PAGER_H), egui::Sense::hover());
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = theme::DP_HEAD_GAP;
        let font = egui::FontId::proportional(theme::DP_PAGER_TEXT);
        let btn = |ui: &mut egui::Ui, icon: &str, on: bool, tip: &str| ui.add_enabled(on, egui::Button::new(egui::RichText::new(icon).font(font.clone())).small()).on_hover_text(tip).clicked();
        act.next = btn(ui, theme::ph::CARET_RIGHT, can_next, "Next page");
        act.prev = btn(ui, theme::ph::CARET_LEFT, can_prev, "Previous page");
        act.first = btn(ui, theme::ph::SKIP_BACK, can_prev, "First page");
        ui.label(egui::RichText::new(micro_parquet::table_layout::format_row_range(from, to, total)).font(egui::FontId::monospace(theme::DP_PAGER_TEXT)).color(c.text2));
        ui.label(egui::RichText::new("Rows").font(font.clone()).color(c.muted));
    });
    act
}
