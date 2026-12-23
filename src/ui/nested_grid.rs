//! A pivot as its tab draws it (Phase 9 P2, v6 T3): Compact (one label column, indented by level), Outline or Tabular (one column
//! for each Rows field), group lines with ▸ / ▾, the Grand total in the accent colour, data bars, a heatmap and sparklines, then
//! the value columns formatted as the flat table's are. A child module of `table` so it draws numbers exactly as the flat grid
//! does. All the numbers come from `pivot_view`.

use super::*;
use micro_parquet::pivot_view::{number_at, NestedKind, NestedView};

/// Where a line of the Nested view was drawn (for the render tests: what is clicked, what is bold, how far it is indented).
/// Read only by the screen tests (R17: kept out of the zero-warnings count without hiding anything else).
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug)]
pub(crate) struct NestedLineReport {
    /// The line's index in the view.
    pub index: usize,
    pub row: egui::Rect,
    /// The label cell, and the text's own rectangle in it (its left edge is the indent).
    pub label_cell: egui::Rect,
    pub label_text: Option<egui::Rect>,
    /// What each label column showed.
    pub labels: Vec<String>,
    /// The ▸ / ▾ of a group line.
    pub fold: Option<egui::Rect>,
    /// The share of the cell each data bar filled, by column heading.
    pub bars: Vec<(String, f32)>,
    /// The sparkline's points.
    pub spark: Vec<egui::Pos2>,
    /// The value cells' texts: the column's heading and the text's rectangle (right-aligned in its cell). A blank line has none.
    pub cells: Vec<(String, egui::Rect)>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct NestedGridReport {
    pub frame: Option<egui::Rect>,
    /// The heading cells, "Row Labels" first.
    pub header: Vec<(String, egui::Rect)>,
    pub lines: Vec<NestedLineReport>,
}

/// The report of the Nested grid drawn for `tab_id` in the last frame.
#[cfg(test)]
pub(crate) fn nested_grid_report(ctx: &egui::Context, tab_id: u64) -> Option<NestedGridReport> {
    ctx.data(|d| d.get_temp::<NestedGridReport>(egui::Id::unique(("nested_grid_report", tab_id))))
}

/// Draws the Nested view. A double-click on a value cell (or "Show rows" in its menu) asks for the rows of that line and column; for the
/// Grand total and parent lines too.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_nested_grid(
    ui: &mut egui::Ui,
    view: &NestedView,
    col_formats: &HashMap<String, ColumnFormatSpec>,
    num_format: NumberDisplayFormat,
    global_decimals: usize,
    tab_id: u64,
    show_rows: Option<&crate::ui::drill::PivotRowsUi>,
    bars: bool,
    heat: bool,
) -> Option<GridAction> {
    use micro_parquet::table_layout::{column_min_width, MAX_COLUMN_WIDTH, SAMPLE_ROWS};
    let tk = *theme::tokens(ui.visuals().dark_mode);
    let ctx = ui.ctx().clone();
    let cols = view.values.get_columns();
    let n = view.rows.len();
    let mut action: Option<GridAction> = None;
    let mut report = NestedGridReport::default();
    let want_y = ui.ctx().data_mut(|d| d.remove_temp::<f32>(egui::Id::unique(("grid_scroll_y", tab_id))));

    // widths: the heading, the first lines' texts, and for a Compact label column the deepest indent
    let text_m = EguiMetrics { ctx: &ctx, mono_cells: false };
    let num_m = EguiMetrics { ctx: &ctx, mono_cells: true };
    let compact = view.layout.is_nested();
    let groups = view.rows.iter().any(|r| r.folded.is_some());
    let deepest = if compact { view.rows.iter().map(|r| r.level).max().unwrap_or(0) } else { 0 };
    let label_names: Vec<String> = if compact { vec![view.fields.join(" / ")] } else { view.label_headers.clone() };
    let label_w: Vec<f32> = label_names
        .iter()
        .enumerate()
        .map(|(c, head)| {
            let texts: Vec<String> = view.rows.iter().take(SAMPLE_ROWS).filter_map(|r| r.labels.get(c).cloned()).collect();
            let button = if groups { theme::PIV_FOLD_W } else { 0.0 };
            column_min_width(head, "", "", &texts, &text_m).max(column_min_width(head, "", "", &[], &text_m) + theme::PIV_HEAD_SPARE) + 2.0 * theme::PIV_CELL_PAD + button + deepest as f32 * theme::NESTED_INDENT_PX
        })
        .collect();
    let value_w: Vec<f32> = cols
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let samples: Vec<String> = (0..n.min(SAMPLE_ROWS)).filter(|r| !view.rows[*r].is_blank()).map(|r| cell_text(c, r, col_formats, num_format, global_decimals)).collect();
            let (over, chip) = view.heads.get(k).map(|h| (h.0.as_str(), h.1.as_str())).unwrap_or_default();
            column_min_width(chip, "", "", &samples, &num_m).max(column_min_width(chip, "", "", &[], &text_m) + theme::PIV_HEAD_SPARE).max(column_min_width(over, "", "", &[], &text_m)) + 2.0 * theme::PIV_CELL_PAD
        })
        .collect();
    let two_rows = view.heads.iter().any(|h| !h.0.is_empty());
    let header_h = if two_rows { theme::PIV_HEAD_TWO_H } else { theme::HEADER_ROW_H };
    let spark_w = if view.spark_field.is_empty() { 0.0 } else { theme::PIV_SPARK.x + 2.0 * theme::PIV_SPARK_PAD };
    let accent = tk.accent;
    let tint = |alpha: f32| theme::piv_tint(accent, alpha);
    // the Columns values are written once across their columns, after the table is drawn
    let mut over_cells: Vec<(String, egui::Rect)> = Vec::new();
    let mut over_clip = egui::Rect::NOTHING;

    let framed = egui::Frame::NONE.fill(tk.surface).stroke(theme::line(tk.border)).corner_radius(egui::epaint::CornerRadiusF32::same(theme::RADIUS_PANEL)).show(ui, |ui| {
        let frame_inner = ui.max_rect();
        egui::ScrollArea::horizontal().id_salt(("nested_x", tab_id)).auto_shrink([false, true]).show(ui, |ui| {
            let limit = ui.clip_rect().intersect(frame_inner);
            over_clip = limit;
            let mut builder = TableBuilder::new(ui)
                .id_salt(("nested_grid", tab_id, label_w.len()))
                .striped(false)
                .resizable(true)
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center));
            for w in &label_w {
                builder = builder.column(Column::initial(w.max(theme::COLUMN_INITIAL_MIN_W).min(MAX_COLUMN_WIDTH + deepest as f32 * theme::NESTED_INDENT_PX)).at_least(*w).clip(true).resizable(true));
            }
            if let Some(y) = want_y {
                builder = builder.vertical_scroll_offset(y);
            }
            for w in &value_w {
                builder = builder.column(Column::initial((*w).max(theme::COLUMN_INITIAL_MIN_W).min(MAX_COLUMN_WIDTH)).at_least(*w).clip(true).resizable(true));
            }
            if spark_w > 0.0 {
                builder = builder.column(Column::initial(spark_w.max(column_min_width(&view.spark_field, "", "", &[], &text_m))).clip(true));
            }
            builder
                .header(header_h, |mut header| {
                    for (c, name) in label_names.iter().enumerate() {
                        header.col(|ui| {
                            let rect = ui.max_rect();
                            theme::paint_header_bg(ui, rect, tk.header_bg, limit);
                            let reported = if compact { view.label_header.clone() } else { view.label_headers.get(c).cloned().unwrap_or_default() };
                            report.header.push((reported, rect));
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Max), |ui| {
                                ui.add_space(theme::PIV_CELL_PAD);
                                ui.add(egui::Label::new(theme::bold(name.clone()).color(tk.ink)).truncate());
                            });
                        });
                    }
                    for (k, c) in cols.iter().enumerate() {
                        header.col(|ui| {
                            let rect = ui.max_rect();
                            theme::paint_header_bg(ui, rect, tk.header_bg, limit);
                            report.header.push((c.name().to_string(), rect));
                            let (over, chip) = view.heads.get(k).cloned().unwrap_or_default();
                            over_cells.push((over, rect));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Max), |ui| {
                                ui.add_space(theme::PIV_CELL_PAD);
                                let text = if chip.is_empty() { c.name().to_string() } else { chip };
                                ui.add(egui::Label::new(theme::bold(text).color(tk.ink)).truncate()).on_hover_text(c.name().as_str());
                            });
                        });
                    }
                    if spark_w > 0.0 {
                        header.col(|ui| {
                            let rect = ui.max_rect();
                            theme::paint_header_bg(ui, rect, tk.header_bg, limit);
                            report.header.push((view.spark_field.clone(), rect));
                            ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                                ui.add(egui::Label::new(theme::bold(view.spark_field.clone()).color(tk.ink)).truncate());
                            });
                        });
                    }
                })
                .body(|body| {
                    body.rows(theme::DATA_ROW_H, n, |mut row| {
                        let i = row.index();
                        let line = &view.rows[i];
                        let bold = line.is_bold();
                        let total = line.is_grand_total();
                        let child = line.level > 0 && line.folded.is_none();
                        let ink = if total { tk.accent } else if child { tk.ink2 } else { tk.ink };
                        let mut entry = NestedLineReport { index: i, row: egui::Rect::NOTHING, label_cell: egui::Rect::NOTHING, label_text: None, labels: line.labels.clone(), fold: None, cells: Vec::new(), bars: Vec::new(), spark: Vec::new() };
                        // the Grand total's ground and its rules, across every cell
                        let ground = |ui: &egui::Ui| {
                            if total {
                                let r = ui.max_rect().expand2(ui.spacing().item_spacing / 2.0);
                                // the ground and its rules reach into the gap between cells
                                let mut painter = ui.painter().clone();
                                painter.set_clip_rect(r.intersect(limit));
                                painter.rect_filled(r, 0.0, tint(theme::PIV_TOTAL_FILL));
                                let rule = egui::Stroke::new(theme::PIV_TOTAL_RULE, tint(theme::PIV_TOTAL_RULE_ALPHA));
                                painter.hline(r.x_range(), r.top() + theme::PIV_TOTAL_RULE * 0.5, rule);
                                painter.hline(r.x_range(), r.bottom() - theme::PIV_TOTAL_RULE * 0.5, rule);
                            }
                        };
                        // the column of this line's own label, where its ▸ / ▾ goes
                        let own = if compact { 0 } else { line.level };
                        for c in 0..label_names.len() {
                            row.col(|ui| {
                                if c == 0 {
                                    entry.label_cell = ui.max_rect();
                                    entry.row = ui.max_rect();
                                }
                                if line.kind == NestedKind::Blank {
                                    return;
                                }
                                ground(ui);
                                // the ▸ / ▾ and the space in its place are the same width, so labels line up
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.add_space(theme::PIV_CELL_PAD);
                                if compact {
                                    ui.add_space(line.level as f32 * theme::NESTED_INDENT_PX);
                                }
                                if groups && c == own {
                                    match line.folded {
                                        Some(folded) => {
                                            let glyph = if folded { "\u{25b8}" } else { "\u{25be}" };
                                            let r = ui.add_sized([theme::PIV_FOLD_W, theme::DATA_ROW_H], egui::Label::new(theme::bold(glyph).color(tk.accent)).sense(egui::Sense::click()));
                                            entry.fold = Some(r.rect);
                                            if r.on_hover_text(if folded { "Show this group's rows" } else { "Fold this group" }).clicked() {
                                                action = Some(GridAction::Fold(line.keys.clone()));
                                            }
                                        }
                                        None => ui.add_space(theme::PIV_FOLD_W),
                                    }
                                }
                                let label = line.labels.get(c).cloned().unwrap_or_default();
                                if label.is_empty() {
                                    return;
                                }
                                let text = if bold && label != micro_parquet::pivot_view::SUBTOTAL_WORD { theme::bold(label) } else { egui::RichText::new(label) };
                                let colour = if c > own && !total { tk.muted } else { ink };
                                let r = ui.add(egui::Label::new(text.color(colour)).truncate().sense(egui::Sense::hover()));
                                if c == own {
                                    entry.label_text = Some(r.rect);
                                }
                            });
                        }
                        for (k, c) in cols.iter().enumerate() {
                            row.col(|ui| {
                                entry.row = entry.row.union(ui.max_rect());
                                if line.kind == NestedKind::Blank {
                                    return;
                                }
                                ground(ui);
                                // data bars and the heatmap: the first value's cells, measured against the largest top line
                                if !total && view.bar_max > 0.0 && view.primary.get(k) == Some(&true) {
                                    let share = number_at(c, i).map_or(0.0, |v| (v / view.bar_max).clamp(0.0, 1.0)) as f32;
                                    let cell = ui.max_rect().expand2(ui.spacing().item_spacing / 2.0);
                                    if heat && share > 0.0 {
                                        ui.painter().rect_filled(cell, 0.0, tint(share * theme::PIV_HEAT_MAX));
                                    }
                                    if bars && share > 0.0 {
                                        let bar = egui::Rect::from_min_size(egui::pos2(cell.left(), cell.top() + theme::PIV_BAR_INSET), egui::vec2(cell.width() * share, cell.height() - 2.0 * theme::PIV_BAR_INSET));
                                        let round = egui::epaint::CornerRadiusF32 { nw: 0.0, sw: 0.0, ne: theme::PIV_BAR_RADIUS, se: theme::PIV_BAR_RADIUS };
                                        ui.painter().rect_filled(bar, round, tint(theme::PIV_BAR_FILL));
                                        entry.bars.push((c.name().to_string(), share));
                                    }
                                }
                                let text = cell_text(c, i, col_formats, num_format, global_decimals);
                                let is_null = matches!(c.get(i), Ok(AnyValue::Null));
                                let rich = if bold { theme::mono_semibold(text.clone()) } else { theme::mono(text.clone()) }.color(if is_null { tk.muted } else { ink });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.add_space(theme::PIV_CELL_PAD);
                                    let r = ui.add(egui::Label::new(rich).truncate().sense(egui::Sense::click()));
                                    // the text's own rectangle: what a click has to hit
                                    entry.cells.push((c.name().to_string(), r.rect));
                                    let show_rows_off = show_rows.and_then(|p| p.reason_for(c.name().as_str()));
                                    if r.double_clicked() && show_rows_off.is_none() {
                                        action = Some(GridAction::ShowRows(i, c.name().to_string()));
                                    }
                                    crate::ui::kit::overlays::context_menu_keep_open(&r, |ui| {
                                        let item = ui.add_enabled(show_rows_off.is_none(), egui::Button::new("Show rows"));
                                        let item = match &show_rows_off {
                                            Some(why) => item.on_disabled_hover_text(why.as_str()),
                                            None => item.on_hover_text("Open the rows this line adds up in a new tab (or double-click the cell)"),
                                        };
                                        if item.clicked() {
                                            action = Some(GridAction::ShowRows(i, c.name().to_string()));
                                            ui.close();
                                        }
                                    });
                                });
                            });
                        }
                        if spark_w > 0.0 {
                            row.col(|ui| {
                                if line.kind == NestedKind::Blank {
                                    return;
                                }
                                ground(ui);
                                let series = view.sparks.get(i).map(Vec::as_slice).unwrap_or_default();
                                if series.is_empty() {
                                    ui.centered_and_justified(|ui| ui.label(egui::RichText::new("\u{2014}").color(tk.muted)));
                                    return;
                                }
                                let area = egui::Rect::from_center_size(ui.max_rect().center(), theme::PIV_SPARK);
                                let heights = micro_parquet::pivot_view::spark_heights(series);
                                let step = area.width() / (heights.len().max(2) - 1) as f32;
                                entry.spark = heights.iter().enumerate().map(|(at, h)| egui::pos2(area.left() + at as f32 * step, area.bottom() - h * area.height())).collect();
                                ui.painter().add(egui::Shape::line(entry.spark.clone(), egui::Stroke::new(theme::PIV_SPARK_STROKE, tk.accent)));
                            });
                        }
                        report.lines.push(entry);
                    });
                });
        });
    });
    // each Columns value once, across the columns it heads
    let mut at = 0;
    while at < over_cells.len() {
        let (text, mut rect) = over_cells[at].clone();
        let mut next = at + 1;
        while next < over_cells.len() && over_cells[next].0 == text {
            rect = rect.union(over_cells[next].1);
            next += 1;
        }
        if !text.is_empty() {
            let painter = ui.painter().with_clip_rect(rect.intersect(over_clip));
            painter.text(egui::pos2(rect.center().x, rect.top() + theme::PIV_HEAD_OVER_PAD), egui::Align2::CENTER_TOP, &text, egui::FontId::new(theme::TEXT_BASE, theme::family_semibold()), tk.accent);
        }
        at = next;
    }
    report.frame = Some(framed.response.rect);
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("nested_grid_report", tab_id)), report));
    action
}
