//! v6 M3: the Pivots page's inspector (`renderPivotInspector`, `renderInlineWell`): the fields of the pivot's source table with the
//! R C F V buttons that show on hover, and below them the Rows, Columns, Values and Filters wells with their chips.
//!
//! A change goes through the pivot builder's own rules (`add_pivot_field`: a field is in Rows or in Columns, a rate gets its weighted
//! average, a date part keeps its calendar) and is written to the tab by `replace_step_in_active_tab`, the one path with undo and the
//! step log. Every chip can be taken out, the last one too: a pivot with no fields is blank (U2). A field is dragged onto a well, and
//! a chip within its well or onto another one (`field_list`).
//!
//! What the old pivot dialog had beyond the prototype is here too, in its look: a date column's parts, the columns of
//! the tables the data tab is linked to, the measures, an Options well (row and column totals, subtotals, a blank line after each
//! group), and the boxes a chip opens (`pivots_popovers`).

use super::field_list::{self, hit, Drag, Dragged};
use super::model::{caps, galley, line_h, mono, Mc};
use super::pivots::PivotAct;
use super::pivots_popovers::PivPopover;
use crate::ui::pivot_builder::Area;
use crate::ui::prelude::*;
use micro_parquet::dates::DateFieldRef;
use micro_parquet::tab_jobs::FieldKind;
use std::collections::HashSet;

/// Where a chip of a well was drawn, so its box opens beside it.
#[derive(Clone, Debug)]
pub struct ChipRect {
    pub area: Area,
    pub field: String,
    pub index: usize,
    pub rect: egui::Rect,
}

/// What the page keeps between frames.
#[derive(Debug, Default)]
pub struct PivotsPageUi {
    /// The fields of the pivot's source table, with the steps they were read for: (tab id, steps before the pivot).
    pub fields: Option<(u64, u64, Vec<(String, FieldKind)>)>,
    /// What is typed in the field search.
    pub search: String,
    /// The field list is folded.
    pub tree_folded: bool,
    /// The open box of a chip, and where it was drawn.
    pub popover: Option<PivPopover>,
    pub popover_rect: Option<egui::Rect>,
    /// The chips of the wells, as last drawn.
    pub chips: Vec<ChipRect>,
    /// The open groups of the field list: a date column's parts (by column), a linked table and the measures (by title).
    pub expanded: HashSet<String>,
    /// The pivot tab whose double-clicked cell is having its rows found, and how many tabs there were (the rows open as a new
    /// table, shown on the Data page).
    pub rows_pending: Option<(u64, usize)>,
}

/// A setting of the Options well.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PivotOpt {
    RowTotals,
    ColumnTotals,
    Subtotals,
    BlankLine,
}

/// What the inspector asks for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum InspectorAct {
    /// R, C, V from a field's pills.
    Add(Area, String),
    /// F: the filter is added and its checklist opens.
    AddFilter(String),
    /// R, C, F on a date part ("Open Date · Month").
    AddDate(DateFieldRef, Area),
    Remove(Area, usize),
    /// A chip dragged to another well.
    Move(Area, usize, Area),
    /// A chip dragged onto another of its own well: from, to.
    Reorder(Area, usize, usize),
    /// A plain message for a drop the well can't take (nothing changes).
    Refuse(&'static str),
    /// A chip's box: Value Settings, a filter's checklist, a field's order.
    Open(PivPopover),
    SparkField(String),
    Opt(PivotOpt, bool),
    ToggleTree,
    /// Opens or folds a group of the field list.
    ToggleGroup(String),
}

impl MicroParquetApp {
    /// The columns the pivot reads (the result of the steps before it), cached for the steps.
    pub(crate) fn pivot_source_fields(&mut self, step: usize) -> Vec<(String, FieldKind)> {
        let Some(tab) = self.tabs.get(self.active_tab) else { return Vec::new() };
        let before = &tab.steps[..step.min(tab.steps.len())];
        let key = micro_parquet::steps_edit::pipeline_hash(&tab.source, before);
        if let Some((id, k, list)) = &self.shell6.pivots_page.fields {
            if *id == tab.id && *k == key {
                return list.clone();
            }
        }
        let list: Vec<(String, FieldKind)> = match micro_parquet::engine::compile_tab_lazy(&tab.source, before, &self.paths.temp_dir).and_then(|mut lf| Ok(lf.collect_schema()?)) {
            Ok(schema) => schema.iter().map(|(n, dt)| (n.to_string(), FieldKind::of(dt))).collect(),
            Err(e) => {
                self.status_message = format!("Could not read the columns the pivot uses ({e:#}).");
                Vec::new()
            }
        };
        self.shell6.pivots_page.fields = Some((tab.id, key, list.clone()));
        list
    }

    pub(crate) fn pivot_inspector(&mut self, ui: &mut egui::Ui, side: egui::Rect, m: &Mc, spec: Option<&PivotSpec>, acts: &mut Vec<PivotAct>) {
        let c = &m.c;
        ui.painter().rect_filled(side, 0.0, c.surface);
        ui.painter().vline(side.left() + 0.5, side.y_range(), theme::line(c.border));
        let Some(spec) = spec else { return };
        let step = self.active_pivot().map(|(i, _)| i).unwrap_or(0);
        let fields = self.pivot_source_fields(step);
        let table_name = self.tabs.get(self.active_tab).map(|t| self.pivot_source_title(t)).unwrap_or_default();
        let inner = egui::Rect::from_min_max(egui::pos2(side.left() + 1.0, side.top()), side.max);
        let wells_h = (inner.height() * theme::PIV_WELLS_FRACTION).floor();
        let tree_area = egui::Rect::from_min_max(inner.min, egui::pos2(inner.right(), inner.bottom() - wells_h));
        let wells_area = egui::Rect::from_min_max(egui::pos2(inner.left(), tree_area.bottom()), inner.max);

        // the head of the field list
        let head_h = line_h(theme::PIV_FIELDS_HEAD) + 2.0 * theme::PIV_FIELDS_HEAD_PAD.y + 1.0;
        let head = egui::Rect::from_min_size(tree_area.min, egui::vec2(tree_area.width(), head_h));
        let title = caps(ui, "Fields (Hover \u{2192} R C F V)", theme::PIV_FIELDS_HEAD, c.muted);
        let title_w = title.size().x;
        ui.painter().galley(egui::pos2(head.left() + theme::PIV_FIELDS_HEAD_PAD.x, head.center().y - title.size().y * 0.5), title, c.muted);
        let hint = galley(ui, "Drag or click", theme::PIV_FIELDS_HINT, theme::family_medium(), c.muted, None);
        // a panel dragged narrow has no room for both
        if title_w + hint.size().x + 3.0 * theme::PIV_FIELDS_HEAD_PAD.x <= head.width() {
            ui.painter().galley(egui::pos2(head.right() - theme::PIV_FIELDS_HEAD_PAD.x - hint.size().x, head.center().y - hint.size().y * 0.5), hint, c.muted);
        }
        ui.painter().hline(head.x_range(), head.bottom() - 0.5, theme::line(c.border));
        ui.painter().hline(tree_area.x_range(), tree_area.bottom() - 0.5, theme::line(c.border));

        // the search box, then the field list
        let search = egui::Rect::from_min_size(egui::pos2(tree_area.left(), head.bottom()), egui::vec2(tree_area.width(), field_list::search_h()));
        let sr = field_list::search_box(ui, m, search, "piv", &mut self.shell6.pivots_page.search);
        record(ui, field_list::words::SEARCH.to_string(), sr);
        let list = egui::Rect::from_min_max(egui::pos2(tree_area.left(), search.bottom()), egui::pos2(tree_area.right(), tree_area.bottom() - 1.0));
        let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(list.shrink(theme::PIV_LIST_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
        sub.set_clip_rect(list.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("piv_fields").auto_shrink([false, false]).show(&mut sub, |ui| {
            self.pivot_field_tree(ui, m, &table_name, &fields, acts);
        });

        // the wells
        let mut subw = ui.new_child(egui::UiBuilder::new().max_rect(wells_area.shrink(theme::PIV_WELLS_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
        subw.set_clip_rect(wells_area.intersect(ui.clip_rect()));
        ui.painter().rect_filled(wells_area.shrink2(egui::vec2(0.0, 0.0)), 0.0, m.canvas);
        egui::ScrollArea::vertical().id_salt("piv_wells").auto_shrink([false, false]).show(&mut subw, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let rows: Vec<String> = spec.rows.clone();
            let cols: Vec<String> = spec.columns.clone();
            let values: Vec<String> = spec.values.iter().map(|v| v.chip()).collect();
            let filters: Vec<String> = spec.filters.iter().map(|f| crate::ui::pivot_bar::filter_label(f)).collect();
            let value_names: Vec<String> = spec.values.iter().map(|v| v.field.clone()).collect();
            let filter_names: Vec<String> = spec.filters.iter().map(|f| f.field.clone()).collect();
            self.shell6.pivots_page.chips.clear();
            self.pivot_well(ui, m, "Rows", Area::Rows, &rows, &spec.rows, acts);
            ui.add_space(theme::PIV_WELLS_GAP);
            self.pivot_well(ui, m, "Columns", Area::Columns, &cols, &spec.columns, acts);
            ui.add_space(theme::PIV_WELLS_GAP);
            self.pivot_well(ui, m, "Values (Multi-Field)", Area::Values, &values, &value_names, acts);
            ui.add_space(theme::PIV_WELLS_GAP);
            self.pivot_well(ui, m, "Filters", Area::Filters, &filters, &filter_names, acts);
            ui.add_space(theme::PIV_WELLS_GAP);
            self.pivot_options_well(ui, m, spec, acts);
        });
        field_list::drag_label(ui.ctx(), m);
    }

    /// Whether the pivot's table is a fact table of the model (it reads from a lookup).
    fn active_pivot_reads_fact(&self) -> bool {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return false;
        };
        // the model's key of the table the pivot was made on
        let origin = self.pivot_origin_tab(tab.id).unwrap_or(tab.id);
        self.project.keys.get(&origin).is_some_and(|k| self.project.model.is_data_tab(k))
    }

    /// The title of the table the pivot reads: the data tab it was made on, else the tab's own title.
    fn pivot_source_title(&self, tab: &TabState) -> String {
        let key = self.pivot_data_tab(tab.id);
        let origin = self.model_tab_id(&key).or_else(|| self.pivot_origin_tab(tab.id));
        origin.and_then(|id| self.tabs.iter().find(|t| t.id == id)).map(|t| t.title.clone()).unwrap_or_else(|| tab.title.clone())
    }

    fn pivot_field_tree(&mut self, ui: &mut egui::Ui, m: &Mc, table: &str, fields: &[(String, FieldKind)], acts: &mut Vec<PivotAct>) {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO; // the gaps are the prototype's own
        // a search opens every group and keeps the fields whose name (or whose table's name) has the text
        let q = self.shell6.pivots_page.search.trim().to_string();
        let searching = !q.is_empty();
        let mut found = false;
        let in_table = |name: &str| hit(&q, name) || hit(&q, table);
        let part_hit = |name: &str, part: micro_parquet::dates::DatePart| searching && hit(&q, part.label()) && !hit(&q, name);
        let any_here = fields.iter().any(|(n, k)| in_table(n) || (*k == FieldKind::Date && micro_parquet::dates::DatePart::ALL.iter().any(|p| part_hit(n, *p))));
        let folded = self.shell6.pivots_page.tree_folded && !searching;
        if !searching || any_here {
            found = true;
            let kind = if self.active_pivot_reads_fact() { "Fact" } else { "Table" };
            if tree_group_line(ui, m, table, kind, folded, None).clicked() {
                acts.push(PivotAct::Inspector(InspectorAct::ToggleTree));
            }
        }
        if !folded && (!searching || any_here) {
            ui.add_space(theme::PIV_TREE_FIELDS_TOP);
            let cal = self.calendar();
            let spec = self.active_pivot().map(|(_, s)| s).unwrap_or_default();
            for (name, kind) in fields {
                let sign = if *kind == FieldKind::Number { "\u{3a3}" } else { "A" };
                let parts_found = *kind == FieldKind::Date && micro_parquet::dates::DatePart::ALL.iter().any(|p| part_hit(name, *p));
                if !in_table(name) && !parts_found {
                    continue;
                }
                field_line(ui, m, name, name, sign, "RCFV", None, &Dragged::Field(name.clone()), acts, |l| field_act(l, name));
                if *kind == FieldKind::Date {
                    // the parts of a date column (the pivot dialog's "Date parts"), labels only: R, C or F
                    let open = self.shell6.pivots_page.expanded.contains(name) || parts_found;
                    if parts_line(ui, m, open).clicked() {
                        acts.push(PivotAct::Inspector(InspectorAct::ToggleGroup(name.clone())));
                    }
                    if open {
                        for part in micro_parquet::dates::DatePart::ALL {
                            if parts_found && !part_hit(name, part) {
                                continue;
                            }
                            let f = spec.date_fields.iter().find(|d| d.column == *name && d.part == part).cloned().unwrap_or_else(|| DateFieldRef::new(name, part, cal));
                            let shown = format!("\u{203a} {}", part.label());
                            field_line(ui, m, &shown, &shown, "A", "RCF", None, &Dragged::Date(f.clone()), acts, |l| {
                                let area = match l {
                                    'R' => Area::Rows,
                                    'C' => Area::Columns,
                                    _ => Area::Filters,
                                };
                                InspectorAct::AddDate(f.clone(), area)
                            });
                        }
                    }
                }
            }
        }
        // the tables the data tab is linked to (the prototype's multi-table tree): their columns join on the worker
        let ctx_tab = self.tabs.get(self.active_tab).map(|t| self.pivot_origin_tab(t.id).unwrap_or(t.id)).unwrap_or(0);
        for g in self.model_groups_for(ctx_tab) {
            let kept: Vec<_> = g.columns.iter().filter(|(r, _)| hit(&q, &r.name) || hit(&q, &g.lookup_title)).collect();
            if searching && kept.is_empty() {
                continue;
            }
            found = true;
            ui.add_space(theme::PIV_LIST_GAP);
            let open = searching || !self.shell6.pivots_page.expanded.contains(&g.lookup_title);
            let tip = g.refusal.clone().unwrap_or_else(|| format!("The columns of '{}', joined by the link {}", g.lookup_title, g.link_name));
            if tree_group_line(ui, m, &g.lookup_title, "Lookup", !open, Some(&tip)).clicked() {
                acts.push(PivotAct::Inspector(InspectorAct::ToggleGroup(g.lookup_title.clone())));
            }
            if open {
                ui.add_space(theme::PIV_TREE_FIELDS_TOP);
                for (r, dt) in kept {
                    let sign = if FieldKind::of(dt) == FieldKind::Number { "\u{3a3}" } else { "A" };
                    field_line(ui, m, &r.name, &r.column, sign, "RCFV", g.refusal.as_deref(), &Dragged::Field(r.name.clone()), acts, |l| field_act(l, &r.name));
                }
            }
        }
        // the measures of the data tab and the project's formula measures: values only
        let measures: Vec<String> = self.pivot_measures().into_iter().filter(|n| hit(&q, n) || hit(&q, "Measures")).collect();
        if !measures.is_empty() {
            found = true;
            ui.add_space(theme::PIV_LIST_GAP);
            let key = "Measures".to_string();
            let open = searching || !self.shell6.pivots_page.expanded.contains(&key);
            if tree_group_line(ui, m, &key, "Measures", !open, Some("The measures of this table and the project's formula measures. They go to Values.")).clicked() {
                acts.push(PivotAct::Inspector(InspectorAct::ToggleGroup(key)));
            }
            if open {
                ui.add_space(theme::PIV_TREE_FIELDS_TOP);
                for name in &measures {
                    field_line(ui, m, name, name, "\u{3a3}", "V", None, &Dragged::Field(name.clone()), acts, |_| InspectorAct::Add(Area::Values, name.clone()));
                }
            }
        }
        if !found {
            field_list::no_hits(ui, m);
        }
    }

    /// One well: the label, then the chips (`name`, "," between them) that wrap, each with its ×. `names` are the chips' fields.
    #[allow(clippy::too_many_arguments)]
    fn pivot_well(&mut self, ui: &mut egui::Ui, m: &Mc, label: &str, area: Area, items: &[String], names: &[String], acts: &mut Vec<PivotAct>) {
        let c = &m.c;
        let width = ui.available_width();
        let inner_w = width - 2.0 * theme::PIV_WELL_PAD - 2.0;
        let lab = caps(ui, label, theme::PIV_WELL_LABEL, c.muted);
        // lay the chips out first: the well's height follows them
        struct Chip {
            rect: egui::Rect,
            x: egui::Rect,
            idx: usize,
        }
        let chip_h = line_h(theme::PIV_CHIP_TEXT) + 2.0 * theme::PIV_CHIP_PAD.y;
        let row_h = theme::PIV_CHIP_MIN_H.max(chip_h);
        let comma_w = 5.0;
        let mut chips: Vec<Chip> = Vec::new();
        let (mut x, mut y) = (0.0_f32, 0.0_f32);
        let mut galleys = Vec::new();
        for (idx, it) in items.iter().enumerate() {
            let g = galley(ui, it, theme::PIV_CHIP_TEXT, theme::family_medium(), c.accent, Some((inner_w - 2.0 * theme::PIV_CHIP_PAD.x - theme::PIV_CHIP_GAP - theme::PIV_CHIP_X).max(30.0)));
            let w = g.size().x + 2.0 * theme::PIV_CHIP_PAD.x + theme::PIV_CHIP_GAP + theme::PIV_CHIP_X;
            if x > 0.0 && x + w > inner_w {
                x = 0.0;
                y += row_h + theme::PIV_CHIP_GAP;
            }
            let rect = egui::Rect::from_min_size(egui::pos2(x, y + (row_h - chip_h) * 0.5), egui::vec2(w, chip_h));
            let xr = egui::Rect::from_center_size(egui::pos2(rect.right() - theme::PIV_CHIP_PAD.x - theme::PIV_CHIP_X * 0.5, rect.center().y), egui::Vec2::splat(theme::PIV_CHIP_X + 4.0));
            chips.push(Chip { rect, x: xr, idx });
            galleys.push(g);
            x += w + comma_w + theme::PIV_CHIP_GAP;
        }
        let chips_h = if items.is_empty() { row_h } else { y + row_h };
        let head_h = line_h(theme::PIV_WELL_LABEL) + theme::PIV_WELL_LABEL_GAP;
        let total = 2.0 * theme::PIV_WELL_PAD + 2.0 + head_h + chips_h;
        let (r, _) = ui.allocate_exact_size(egui::vec2(width, total), egui::Sense::hover());
        ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::PIV_WELL_RADIUS), c.surface, theme::line(c.border), egui::StrokeKind::Middle);
        let origin = egui::pos2(r.left() + 1.0 + theme::PIV_WELL_PAD, r.top() + 1.0 + theme::PIV_WELL_PAD);
        ui.painter().galley(origin, lab, c.muted);
        record(ui, format!("Well {label}"), r);
        let chips_origin = origin + egui::vec2(0.0, head_h);
        if let Some(d) = field_list::drop_on(ui, r, theme::PIV_WELL_RADIUS, m) {
            let on_chip = ui.input(|i| i.pointer.interact_pos()).and_then(|p| chips.iter().find(|c| c.rect.translate(chips_origin.to_vec2()).contains(p)).map(|c| c.idx));
            if let Some(a) = drop_act(d.what, area, on_chip, items.len()) {
                acts.push(PivotAct::Inspector(a));
            }
        }
        if items.is_empty() {
            let hint = galley(ui, &format!("Drop field or click {}\u{2026}", label.chars().next().unwrap_or('R')), theme::PIV_CHIP_TEXT, theme::family_medium(), c.muted, None);
            ui.painter().galley(chips_origin + egui::vec2(0.0, (row_h - hint.size().y) * 0.5), hint, c.muted);
            return;
        }
        let last = chips.len().saturating_sub(1);
        for (chip, g) in chips.iter().zip(galleys) {
            let cr = chip.rect.translate(chips_origin.to_vec2());
            let xr = chip.x.translate(chips_origin.to_vec2());
            let field = names.get(chip.idx).cloned().unwrap_or_default();
            self.shell6.pivots_page.chips.push(ChipRect { area, field: field.clone(), index: chip.idx, rect: cr });
            let resp = ui.interact(cr, ui.scope_id().with(("piv_chip", label, chip.idx)), egui::Sense::click_and_drag());
            field_list::drag_source(&resp, || Drag { what: Dragged::Chip(area, chip.idx), label: items.get(chip.idx).cloned().unwrap_or_default() });
            ui.painter().rect_filled(cr, egui::epaint::CornerRadiusF32::same(theme::PIV_CHIP_RADIUS), c.accent_soft);
            if resp.hovered() {
                ui.painter().rect_stroke(cr, egui::epaint::CornerRadiusF32::same(theme::PIV_CHIP_RADIUS), egui::Stroke::new(1.0_f32, c.accent), egui::StrokeKind::Middle);
            }
            ui.painter().galley(egui::pos2(cr.left() + theme::PIV_CHIP_PAD.x, cr.center().y - g.size().y * 0.5), g, c.accent);
            let xresp = ui.interact(xr, ui.scope_id().with(("piv_chip_x", label, chip.idx)), egui::Sense::click());
            ui.painter().text(xr.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::PIV_CHIP_X), c.accent.gamma_multiply(if xresp.hovered() { 1.0 } else { 0.65 }));
            if chip.idx < last {
                let comma = galley(ui, ",", theme::PIV_CHIP_TEXT, theme::family_medium(), c.muted, None);
                ui.painter().galley(egui::pos2(cr.right() + 1.0, cr.center().y - comma.size().y * 0.5), comma, c.muted);
            }
            if xresp.clicked() {
                acts.push(PivotAct::Inspector(InspectorAct::Remove(area, chip.idx)));
            } else if resp.clicked() {
                let p = match area {
                    Area::Values => PivPopover::Value(chip.idx),
                    Area::Filters => PivPopover::Filter(field),
                    _ => PivPopover::Field(area, field),
                };
                acts.push(PivotAct::Inspector(InspectorAct::Open(p)));
            }
        }
    }

    /// The Options well (the pivot dialog's totals and layout settings, in a well's look).
    fn pivot_options_well(&mut self, ui: &mut egui::Ui, m: &Mc, spec: &PivotSpec, acts: &mut Vec<PivotAct>) {
        let c = &m.c;
        let width = ui.available_width();
        let nested = matches!(spec.layout, micro_parquet::models::PivotLayout::Nested { .. });
        let blank = matches!(spec.layout, micro_parquet::models::PivotLayout::Nested { blank_line_after_group: true });
        let mut opts: Vec<(PivotOpt, &str, bool)> = vec![(PivotOpt::RowTotals, "Row totals", spec.row_totals), (PivotOpt::ColumnTotals, "Column totals", spec.column_totals), (PivotOpt::Subtotals, "Subtotals", spec.subtotals)];
        if nested {
            opts.push((PivotOpt::BlankLine, "Blank line after each group", blank));
        }
        let across = spec.display.sparklines.then(|| {
            let step = self.active_pivot().map(|(i, _)| i).unwrap_or(0);
            let choices: Vec<String> = self.pivot_source_fields(step).into_iter().map(|(n, _)| n).filter(|n| !spec.rows.contains(n)).collect();
            let field = if spec.display.spark_field.is_empty() { spec.columns.first().cloned().unwrap_or_default() } else { spec.display.spark_field.clone() };
            (field, choices)
        });
        let frame = egui::Frame::NONE.fill(c.surface).stroke(theme::line(c.border)).corner_radius(theme::PIV_WELL_RADIUS).inner_margin(theme::PIV_WELL_PAD + 1.0);
        let resp = frame.show(ui, |ui| {
            ui.set_width(width - 2.0 * (theme::PIV_WELL_PAD + 1.0));
            ui.spacing_mut().item_spacing = egui::vec2(theme::PIV_OPT_GAP * 2.0, theme::PIV_OPT_GAP);
            let lab = caps(ui, "Options", theme::PIV_WELL_LABEL, c.muted);
            let (lr, _) = ui.allocate_exact_size(egui::vec2(lab.size().x, lab.size().y), egui::Sense::hover());
            ui.painter().galley(lr.min, lab, c.muted);
            ui.horizontal_wrapped(|ui| {
                if let Some((field, choices)) = &across {
                    let mut chosen = field.clone();
                    let r = crate::ui::kit::controls::combo::from_id_salt("piv_spark_field").selected_text(format!("Sparkline across: {field}")).show_ui(ui, |ui| {
                        for f in choices {
                            let r = ui.selectable_value(&mut chosen, f.clone(), f.as_str()).rect;
                            record(ui, format!("Spark {f}"), r);
                        }
                    });
                    record(ui, "Sparkline across".to_string(), r.response.rect);
                    if chosen != *field {
                        acts.push(PivotAct::Inspector(InspectorAct::SparkField(chosen)));
                    }
                }
                for (opt, label, on) in opts {
                    let mut v = on;
                    let r = super::visuals_inspector::proto_choice(ui, m, &mut v, label, true, egui::FontId::proportional(theme::PIV_OPT_TEXT), None);
                    record(ui, format!("Option {label}"), r.rect);
                    if r.clicked() {
                        acts.push(PivotAct::Inspector(InspectorAct::Opt(opt, v)));
                    }
                }
            });
        });
        let _ = resp;
    }

    pub(crate) fn apply_inspector_act(&mut self, act: InspectorAct) {
        match act {
            InspectorAct::ToggleTree => self.shell6.pivots_page.tree_folded = !self.shell6.pivots_page.tree_folded,
            InspectorAct::ToggleGroup(k) => {
                let e = &mut self.shell6.pivots_page.expanded;
                if !e.remove(&k) {
                    e.insert(k);
                }
            }
            InspectorAct::Open(p) => {
                if self.shell6.mode.is_read_only() {
                    self.status_message = crate::ui::v6::pivots::words::READ_ONLY.to_string();
                } else if self.shell6.pivots_page.popover.as_ref() == Some(&p) {
                    self.close_pivot_popover();
                } else {
                    self.close_pivot_popover();
                    self.open_pivot_popover(p);
                }
            }
            InspectorAct::AddFilter(field) => {
                // the filter is added (all values) and its checklist opens beside its chip
                let had = self.active_pivot().is_some_and(|(_, s)| s.filters.iter().any(|f| f.field == field));
                if !had {
                    self.edit_active_pivot(PivotEdit::Add(Area::Filters, field.clone()));
                }
                if self.active_pivot().is_some_and(|(_, s)| s.filters.iter().any(|f| f.field == field)) {
                    self.close_pivot_popover();
                    self.open_pivot_popover(PivPopover::Filter(field));
                }
            }
            InspectorAct::Add(area, field) => self.edit_active_pivot(PivotEdit::Add(area, field)),
            InspectorAct::AddDate(f, area) => self.edit_active_pivot(PivotEdit::AddDate(f, area)),
            InspectorAct::Remove(area, idx) => {
                self.close_pivot_popover();
                self.edit_active_pivot(PivotEdit::Remove(area, idx));
            }
            InspectorAct::Refuse(why) => self.status_message = why.to_string(),
            InspectorAct::Move(from, idx, to) => {
                self.close_pivot_popover();
                self.edit_active_pivot(PivotEdit::Move(from, idx, to));
            }
            InspectorAct::Reorder(area, from, to) => {
                self.close_pivot_popover();
                self.edit_active_pivot(PivotEdit::Reorder(area, from, to));
            }
            InspectorAct::SparkField(field) => {
                let Some((_, mut spec)) = self.active_pivot() else { return };
                spec.display.spark_field = field;
                self.set_active_pivot_spec(spec, "Pivot: sparkline field");
            }
            InspectorAct::Opt(opt, on) => {
                let Some((_, mut spec)) = self.active_pivot() else { return };
                let what = match opt {
                    PivotOpt::RowTotals => {
                        spec.row_totals = on;
                        "row totals"
                    }
                    PivotOpt::ColumnTotals => {
                        spec.column_totals = on;
                        "column totals"
                    }
                    PivotOpt::Subtotals => {
                        spec.subtotals = on;
                        "subtotals"
                    }
                    PivotOpt::BlankLine => {
                        spec.layout = micro_parquet::models::PivotLayout::Nested { blank_line_after_group: on };
                        "blank line after each group"
                    }
                };
                self.set_active_pivot_spec(spec, &format!("Pivot: {what} {}", if on { "on" } else { "off" }));
            }
        }
    }

    /// Adds a field to an area or removes a chip, with the builder's rules, and writes the pivot back to its tab.
    fn edit_active_pivot(&mut self, edit: PivotEdit) {
        if self.shell6.mode.is_read_only() {
            self.status_message = crate::ui::v6::pivots::words::READ_ONLY.to_string();
            return;
        }
        if self.pivot_builder.open || self.editing.is_some() {
            return;
        }
        let Some((i, spec)) = self.active_pivot() else { return };
        let Some(tab_id) = self.tabs.get(self.active_tab).map(|t| t.id) else { return };
        let fields = self.pivot_source_fields(i);
        // the builder's state is borrowed for the edit and left clear
        self.editing = Some(crate::ui::step_edit::EditingStep { tab_id, index: i, columns: fields.iter().map(|(n, _)| n.clone()).collect(), tool: ActiveToolModal::PivotBuilder });
        self.pivot_builder.spec = spec.clone();
        self.pivot_builder.fields = fields;
        self.pivot_builder.preview = None;
        self.pivot_builder.popup = None;
        let what = match edit {
            PivotEdit::Add(a, f) => {
                self.add_pivot_field(&f, a);
                format!("Pivot: {} added to {}", f, a.title())
            }
            PivotEdit::AddDate(d, a) => {
                let name = d.name.clone();
                self.add_pivot_date_field(d, a);
                format!("Pivot: {} added to {}", name, a.title())
            }
            PivotEdit::Move(from, idx, to) => {
                let s = &self.pivot_builder.spec;
                let field = match from {
                    Area::Rows => s.rows.get(idx).cloned(),
                    Area::Columns => s.columns.get(idx).cloned(),
                    Area::Values => s.values.get(idx).map(|v| v.field.clone()),
                    Area::Filters => s.filters.get(idx).map(|f| f.field.clone()),
                };
                if let Some(f) = field {
                    if to == Area::Values && s.date_fields.iter().any(|d| d.name == f) {
                        self.pivot_builder.preview = Some(Err(DATE_NOT_A_VALUE.to_string()));
                    } else {
                        self.add_pivot_field(&f, to);
                    }
                    // Rows and Columns take the field out of each other themselves; a refused one stays where it was
                    let labels = |a: Area| matches!(a, Area::Rows | Area::Columns);
                    if !(labels(from) && labels(to)) && !matches!(self.pivot_builder.preview, Some(Err(_))) {
                        self.remove_pivot_chip(from, idx);
                    }
                    format!("Pivot: {} moved to {}", f, to.title())
                } else {
                    String::new()
                }
            }
            PivotEdit::Reorder(a, from, to) => {
                reorder(&mut self.pivot_builder.spec, a, from, to);
                format!("Pivot: {} in another order", a.title())
            }
            PivotEdit::Remove(a, idx) => {
                self.remove_pivot_chip(a, idx);
                format!("Pivot: removed from {}", a.title())
            }
        };
        let new = std::mem::take(&mut self.pivot_builder.spec);
        let refusal = match self.pivot_builder.preview.take() {
            Some(Err(e)) => Some(e),
            _ => None,
        };
        self.editing = None;
        self.pivot_builder.popup = None;
        if let Some(e) = refusal {
            self.status_message = e;
            return;
        }
        self.set_active_pivot_spec(new, &what);
    }
}

/// An edit of the wells made by the pivot rules.
enum PivotEdit {
    Add(Area, String),
    AddDate(DateFieldRef, Area),
    Remove(Area, usize),
    Move(Area, usize, Area),
    Reorder(Area, usize, usize),
}

const DATE_NOT_A_VALUE: &str = "A date part is a label. Put it in Rows, Columns or Filters.";

/// What letting go of `what` on the well `area` does; `on_chip` is the chip under the pointer, `n` the chips the well has.
fn drop_act(what: Dragged, area: Area, on_chip: Option<usize>, n: usize) -> Option<InspectorAct> {
    match what {
        Dragged::Field(f) if area == Area::Filters => Some(InspectorAct::AddFilter(f)),
        Dragged::Field(f) => Some(InspectorAct::Add(area, f)),
        Dragged::Date(_) if area == Area::Values => Some(InspectorAct::Refuse(DATE_NOT_A_VALUE)),
        Dragged::Date(d) => Some(InspectorAct::AddDate(d, area)),
        Dragged::Chip(from, i) if from == area => {
            let to = on_chip.unwrap_or(n.saturating_sub(1));
            (to != i).then_some(InspectorAct::Reorder(area, i, to))
        }
        Dragged::Chip(from, i) => Some(InspectorAct::Move(from, i, area)),
    }
}

/// Puts chip `from` of a well in the place of chip `to` (`handlePivotChipReorder`). The rows stay sorted by the same value.
fn reorder(spec: &mut PivotSpec, area: Area, from: usize, to: usize) {
    fn shift<T>(v: &mut Vec<T>, from: usize, to: usize) -> bool {
        if from >= v.len() || to >= v.len() || from == to {
            return false;
        }
        let x = v.remove(from);
        v.insert(to, x);
        true
    }
    match area {
        Area::Rows => shift(&mut spec.rows, from, to),
        Area::Columns => shift(&mut spec.columns, from, to),
        Area::Filters => shift(&mut spec.filters, from, to),
        Area::Values => {
            let mut order: Vec<usize> = (0..spec.values.len()).collect();
            if shift(&mut spec.values, from, to) && shift(&mut order, from, to) {
                if let Some(s) = spec.sort_by_value.as_mut() {
                    s.value_index = order.iter().position(|i| *i == s.value_index).unwrap_or(s.value_index);
                }
            }
            true
        }
    };
}

/// Keeps where a part of the field list was drawn, by name, for the screen tests (`PivotsPageUi::drawn`).
pub(crate) fn record(ui: &egui::Ui, name: String, r: egui::Rect) {
    let id = egui::Id::unique("piv_drawn");
    ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Vec<(String, egui::Rect)>>(id).push((name, r)));
}

/// What the field list and the boxes drew this frame (taken once a frame by the page).
pub(crate) fn take_drawn(ctx: &egui::Context) -> Vec<(String, egui::Rect)> {
    ctx.data_mut(|d| d.remove_temp::<Vec<(String, egui::Rect)>>(egui::Id::unique("piv_drawn")).unwrap_or_default())
}

/// The act of a field's R, C, F or V.
fn field_act(letter: char, name: &str) -> InspectorAct {
    match letter {
        'R' => InspectorAct::Add(Area::Rows, name.to_string()),
        'C' => InspectorAct::Add(Area::Columns, name.to_string()),
        'V' => InspectorAct::Add(Area::Values, name.to_string()),
        _ => InspectorAct::AddFilter(name.to_string()),
    }
}

/// A table's line of the field list: `▾ name` and its kind, a click folds it.
fn tree_group_line(ui: &mut egui::Ui, m: &Mc, name: &str, kind: &str, folded: bool, tip: Option<&str>) -> egui::Response {
    let c = &m.c;
    let width = ui.available_width();
    let line_h_tree = line_h(theme::PIV_TREE_TEXT) + 2.0 * theme::PIV_TREE_PAD.y;
    let (r, resp) = ui.allocate_exact_size(egui::vec2(width, line_h_tree), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::XS_BTN_RADIUS), c.hover);
    }
    let g = galley(ui, &format!("{} {}", if folded { "\u{25b8}" } else { "\u{25be}" }, name), theme::PIV_TREE_TEXT, theme::family_semibold(), c.text, Some(width * 0.7));
    ui.painter().galley(egui::pos2(r.left() + theme::PIV_TREE_PAD.x, r.center().y - g.size().y * 0.5), g, c.text);
    let k = caps(ui, kind, theme::PIV_TREE_KIND, c.muted);
    ui.painter().galley(egui::pos2(r.right() - theme::PIV_TREE_PAD.x - k.size().x, r.center().y - k.size().y * 0.5), k, c.muted);
    match tip {
        Some(t) => resp.on_hover_text(t),
        None => resp,
    }
}

/// The "Date parts" line under a date field.
fn parts_line(ui: &mut egui::Ui, m: &Mc, open: bool) -> egui::Response {
    let c = &m.c;
    let width = ui.available_width();
    let h = line_h(theme::PIV_PARTS_TEXT) + 2.0 * theme::PIV_FIELD_GAP;
    let (r, resp) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::click());
    let x = r.left() + theme::PIV_TREE_INDENT + theme::PIV_FIELD_PAD.x + theme::PIV_FIELD_SIGN_GAP + theme::PIV_FIELD_SIGN + 2.0;
    let ink = if resp.hovered() { c.accent } else { c.muted };
    let g = galley(ui, &format!("{} Date parts", if open { "\u{25be}" } else { "\u{25b8}" }), theme::PIV_PARTS_TEXT, theme::family_medium(), ink, None);
    ui.painter().galley(egui::pos2(x, r.center().y - g.size().y * 0.5), g, ink);
    resp.on_hover_text("Year, quarter, month, week and day of this date, as fields")
}

/// One field of the list, dragged as `what`: its sign, its name as `shown` (a linked column without its table, as the prototype) and, while the line is hovered, the buttons `letters` (of "RCFV"). A field of a broken
/// link is greyed, with the reason on hover and no buttons.
#[allow(clippy::too_many_arguments)]
fn field_line(ui: &mut egui::Ui, m: &Mc, name: &str, shown: &str, sign: &str, letters: &str, refusal: Option<&str>, what: &Dragged, acts: &mut Vec<PivotAct>, act: impl Fn(char) -> InspectorAct) {
    let c = &m.c;
    let width = ui.available_width();
    ui.add_space(theme::PIV_FIELD_GAP);
    let row_h = line_h(theme::PIV_TREE_TEXT).max(theme::PIV_RCFV) + 2.0 * theme::PIV_FIELD_PAD.y;
    let (r, resp) = ui.allocate_exact_size(egui::vec2(width - theme::PIV_TREE_INDENT, row_h), if refusal.is_none() { egui::Sense::drag() } else { egui::Sense::hover() });
    if refusal.is_none() {
        field_list::drag_source(&resp, || Drag { what: what.clone(), label: name.trim_start_matches("\u{203a} ").to_string() });
    }
    let r = egui::Rect::from_min_max(egui::pos2(r.left() + theme::PIV_TREE_INDENT, r.top()), r.max);
    let hot = refusal.is_none() && !field_list::dragging(ui.ctx()) && ui.rect_contains_pointer(r) && ui.is_rect_visible(r);
    if hot {
        ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::XS_BTN_RADIUS), c.hover);
    }
    record(ui, format!("Field {name}"), r);
    let ink = if refusal.is_some() { c.muted } else { c.text };
    let sg = galley(ui, sign, theme::PIV_FIELD_SIGN, mono(), c.accent, None);
    ui.painter().galley(egui::pos2(r.left() + theme::PIV_FIELD_PAD.x, r.center().y - sg.size().y * 0.5), sg, c.accent);
    let n = letters.chars().count() as f32;
    let pills_w = n * theme::PIV_RCFV + (n - 1.0).max(0.0) * theme::PIV_RCFV_GAP;
    let text_x = r.left() + theme::PIV_FIELD_PAD.x + theme::PIV_FIELD_SIGN_GAP + theme::PIV_FIELD_SIGN + 2.0;
    let text_w = (r.right() - theme::PIV_FIELD_PAD.x - pills_w - theme::PIV_RCFV_LEFT - text_x).max(20.0);
    let g = galley(ui, shown, theme::PIV_TREE_TEXT, egui::FontFamily::Proportional, ink, Some(text_w));
    ui.painter().galley(egui::pos2(text_x, r.center().y - g.size().y * 0.5), g, ink);
    if let Some(why) = refusal {
        resp.on_hover_text(why);
        return;
    }
    if !hot {
        return;
    }
    let mut x = r.right() - theme::PIV_FIELD_PAD.x - pills_w;
    for letter in letters.chars() {
        let tip = match letter {
            'R' => "Add to Rows",
            'C' => "Add to Columns",
            'F' => "Add to Filters",
            _ => "Add to Values",
        };
        let br = egui::Rect::from_min_size(egui::pos2(x, r.center().y - theme::PIV_RCFV * 0.5), egui::Vec2::splat(theme::PIV_RCFV));
        x = br.right() + theme::PIV_RCFV_GAP;
        record(ui, format!("{letter} {name}"), br);
        let resp = ui.interact(br, ui.scope_id().with(("rcfv", name, letter)), egui::Sense::click());
        let (fill, stroke, ink) = if resp.hovered() { (c.accent, c.accent, m.on_brand) } else { (c.surface, c.border, c.text2) };
        ui.painter().rect(br, egui::epaint::CornerRadiusF32::same(theme::PIV_RCFV_RADIUS), fill, theme::line(stroke), egui::StrokeKind::Middle);
        ui.painter().text(br.center(), egui::Align2::CENTER_CENTER, letter.to_string(), egui::FontId::new(theme::PIV_RCFV_TEXT, theme::family_semibold()), ink);
        if resp.on_hover_text(tip).clicked() {
            acts.push(PivotAct::Inspector(act(letter)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_inspector_keeps_no_fields_before_it_reads_them() {
        assert!(PivotsPageUi::default().fields.is_none());
    }

    #[test]
    fn a_reordered_value_keeps_the_rows_sorted_by_it() {
        let v = |f: &str| PivotValue { field: f.into(), agg: PivotAgg::Sum, weight_col: None, time: None, ..Default::default() };
        let mut s = PivotSpec { values: vec![v("A"), v("B"), v("C")], sort_by_value: Some(PivotSortByValue { value_index: 0, descending: true }), ..Default::default() };
        reorder(&mut s, Area::Values, 0, 2);
        assert_eq!(s.values.iter().map(|v| v.field.as_str()).collect::<Vec<_>>(), ["B", "C", "A"]);
        assert_eq!(s.sort_by_value.map(|x| x.value_index), Some(2));
        reorder(&mut s, Area::Values, 9, 0);
        assert_eq!(s.values.len(), 3, "a place that is not there changes nothing");
    }
}
