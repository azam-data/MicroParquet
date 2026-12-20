//! v6 M3: the Pivots page's inspector (`renderPivotInspector`, `renderInlineWell`): the fields of the pivot's source table with the
//! R C F V buttons that show on hover, and below them the Rows, Columns, Values and Filters wells with their chips.
//!
//! A change goes through the pivot builder's own rules (`add_pivot_field`: a field is in Rows or in Columns, a rate gets its weighted
//! average, a date part keeps its calendar) and is written to the tab by `replace_step_in_active_tab`, the one path with undo and the
//! step log. A pivot that would have no Rows or Columns, or no Values, is refused with a plain message.

use super::model::{caps, galley, line_h, mono, Mc};
use super::pivots::PivotAct;
use crate::ui::pivot_builder::Area;
use crate::ui::prelude::*;
use micro_parquet::tab_jobs::FieldKind;

/// What the page keeps between frames.
#[derive(Debug, Default)]
pub struct PivotsPageUi {
    /// The fields of the pivot's source table, with the steps they were read for: (tab id, steps before the pivot).
    pub fields: Option<(u64, u64, Vec<(String, FieldKind)>)>,
    /// The field list is folded.
    pub tree_folded: bool,
}

/// What the inspector asks for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum InspectorAct {
    /// R, C, V from a field's pills.
    Add(Area, String),
    /// F: the filter's values are picked in the pivot dialog.
    AddFilter(String),
    Remove(Area, usize),
    /// A Values or Filters chip: its settings are in the pivot dialog.
    EditChip,
    ToggleTree,
}

impl MicroParquetApp {
    /// The columns the pivot reads (the result of the steps before it), cached for the steps.
    fn pivot_source_fields(&mut self, step: usize) -> Vec<(String, FieldKind)> {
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
        ui.painter().galley(egui::pos2(head.left() + theme::PIV_FIELDS_HEAD_PAD.x, head.center().y - title.size().y * 0.5), title, c.muted);
        let hint = galley(ui, "Click to add", theme::PIV_FIELDS_HINT, theme::family_medium(), c.muted, None);
        ui.painter().galley(egui::pos2(head.right() - theme::PIV_FIELDS_HEAD_PAD.x - hint.size().x, head.center().y - hint.size().y * 0.5), hint, c.muted);
        ui.painter().hline(head.x_range(), head.bottom() - 0.5, theme::line(c.border));
        ui.painter().hline(tree_area.x_range(), tree_area.bottom() - 0.5, theme::line(c.border));

        // the field list
        let list = egui::Rect::from_min_max(egui::pos2(tree_area.left(), head.bottom()), egui::pos2(tree_area.right(), tree_area.bottom() - 1.0));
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
            let rows: Vec<String> = spec.rows.clone();
            let cols: Vec<String> = spec.columns.clone();
            let values: Vec<String> = spec.values.iter().map(|v| format!("{} ({})", v.field, v.agg.label())).collect();
            let filters: Vec<String> = spec.filters.iter().map(|f| crate::ui::pivot_bar::filter_label(f)).collect();
            self.pivot_well(ui, m, "Rows", Area::Rows, &rows, acts);
            ui.add_space(theme::PIV_WELLS_GAP);
            self.pivot_well(ui, m, "Columns", Area::Columns, &cols, acts);
            ui.add_space(theme::PIV_WELLS_GAP);
            self.pivot_well(ui, m, "Values (Multi-Field)", Area::Values, &values, acts);
            ui.add_space(theme::PIV_WELLS_GAP);
            self.pivot_well(ui, m, "Filters", Area::Filters, &filters, acts);
        });
    }

    /// The title of the table the pivot reads: the data tab it was made on, else the tab's own title.
    fn pivot_source_title(&self, tab: &TabState) -> String {
        let key = self.pivot_data_tab(tab.id);
        self.model_tab_id(&key).and_then(|id| self.tabs.iter().find(|t| t.id == id)).map(|t| t.title.clone()).unwrap_or_else(|| tab.title.clone())
    }

    fn pivot_field_tree(&mut self, ui: &mut egui::Ui, m: &Mc, table: &str, fields: &[(String, FieldKind)], acts: &mut Vec<PivotAct>) {
        let c = &m.c;
        let width = ui.available_width();
        // the table's line
        let line_h_tree = line_h(theme::PIV_TREE_TEXT) + 2.0 * theme::PIV_TREE_PAD.y;
        let (r, resp) = ui.allocate_exact_size(egui::vec2(width, line_h_tree), egui::Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, egui::Rounding::same(theme::XS_BTN_RADIUS), c.hover);
        }
        let folded = self.shell6.pivots_page.tree_folded;
        let name = galley(ui, &format!("{} {}", if folded { "\u{25b8}" } else { "\u{25be}" }, table), theme::PIV_TREE_TEXT, theme::family_semibold(), c.text, Some(width * 0.7));
        ui.painter().galley(egui::pos2(r.left() + theme::PIV_TREE_PAD.x, r.center().y - name.size().y * 0.5), name, c.text);
        let kind = caps(ui, "Table", theme::PIV_TREE_KIND, c.muted);
        ui.painter().galley(egui::pos2(r.right() - theme::PIV_TREE_PAD.x - kind.size().x, r.center().y - kind.size().y * 0.5), kind, c.muted);
        if resp.clicked() {
            acts.push(PivotAct::Inspector(InspectorAct::ToggleTree));
        }
        if folded {
            return;
        }
        ui.add_space(theme::PIV_TREE_FIELDS_TOP);
        for (name, kind) in fields {
            ui.add_space(theme::PIV_FIELD_GAP);
            let row_h = line_h(theme::PIV_TREE_TEXT).max(theme::PIV_RCFV) + 2.0 * theme::PIV_FIELD_PAD.y;
            let (r, _) = ui.allocate_exact_size(egui::vec2(width - theme::PIV_TREE_INDENT, row_h), egui::Sense::hover());
            let r = egui::Rect::from_min_max(egui::pos2(r.left() + theme::PIV_TREE_INDENT, r.top()), r.max);
            let hot = ui.rect_contains_pointer(r) && ui.is_rect_visible(r);
            if hot {
                ui.painter().rect_filled(r, egui::Rounding::same(theme::XS_BTN_RADIUS), c.hover);
            }
            let sign = if *kind == FieldKind::Number { "\u{3a3}" } else { "A" };
            let sg = galley(ui, sign, theme::PIV_FIELD_SIGN, mono(), c.accent, None);
            ui.painter().galley(egui::pos2(r.left() + theme::PIV_FIELD_PAD.x, r.center().y - sg.size().y * 0.5), sg, c.accent);
            // the four buttons, at the right, only while the line is hovered
            let pills_w = 4.0 * theme::PIV_RCFV + 3.0 * theme::PIV_RCFV_GAP;
            let text_x = r.left() + theme::PIV_FIELD_PAD.x + theme::PIV_FIELD_SIGN_GAP + theme::PIV_FIELD_SIGN + 2.0;
            let text_w = (r.right() - theme::PIV_FIELD_PAD.x - pills_w - theme::PIV_RCFV_LEFT - text_x).max(20.0);
            let g = galley(ui, name, theme::PIV_TREE_TEXT, theme::family_medium(), c.text, Some(text_w));
            ui.painter().galley(egui::pos2(text_x, r.center().y - g.size().y * 0.5), g, c.text);
            if hot {
                let mut x = r.right() - theme::PIV_FIELD_PAD.x - pills_w;
                for (letter, tip) in [("R", "Add to Rows"), ("C", "Add to Columns"), ("F", "Add to Filters"), ("V", "Add to Values")] {
                    let br = egui::Rect::from_min_size(egui::pos2(x, r.center().y - theme::PIV_RCFV * 0.5), egui::Vec2::splat(theme::PIV_RCFV));
                    x = br.right() + theme::PIV_RCFV_GAP;
                    let resp = ui.interact(br, ui.id().with(("rcfv", name, letter)), egui::Sense::click());
                    let (fill, stroke, ink) = if resp.hovered() { (c.accent, c.accent, m.on_brand) } else { (c.surface, c.border, c.text2) };
                    ui.painter().rect(br, egui::Rounding::same(theme::PIV_RCFV_RADIUS), fill, theme::line(stroke));
                    ui.painter().text(br.center(), egui::Align2::CENTER_CENTER, letter, egui::FontId::new(theme::PIV_RCFV_TEXT, theme::family_semibold()), ink);
                    if resp.on_hover_text(tip).clicked() {
                        let act = match letter {
                            "R" => InspectorAct::Add(Area::Rows, name.clone()),
                            "C" => InspectorAct::Add(Area::Columns, name.clone()),
                            "V" => InspectorAct::Add(Area::Values, name.clone()),
                            _ => InspectorAct::AddFilter(name.clone()),
                        };
                        acts.push(PivotAct::Inspector(act));
                    }
                }
            }
        }
    }

    /// One well: the label, then the chips (`name`, "," between them) that wrap, each with its ×.
    fn pivot_well(&mut self, ui: &mut egui::Ui, m: &Mc, label: &str, area: Area, items: &[String], acts: &mut Vec<PivotAct>) {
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
        ui.painter().rect(r, egui::Rounding::same(theme::PIV_WELL_RADIUS), c.surface, theme::line(c.border));
        let origin = egui::pos2(r.left() + 1.0 + theme::PIV_WELL_PAD, r.top() + 1.0 + theme::PIV_WELL_PAD);
        ui.painter().galley(origin, lab, c.muted);
        let chips_origin = origin + egui::vec2(0.0, head_h);
        if items.is_empty() {
            let hint = galley(ui, &format!("Drop field or click {}\u{2026}", label.chars().next().unwrap_or('R')), theme::PIV_CHIP_TEXT, theme::family_medium(), c.muted, None);
            ui.painter().galley(chips_origin + egui::vec2(0.0, (row_h - hint.size().y) * 0.5), hint, c.muted);
            return;
        }
        let last = chips.len().saturating_sub(1);
        for (chip, g) in chips.iter().zip(galleys) {
            let cr = chip.rect.translate(chips_origin.to_vec2());
            let xr = chip.x.translate(chips_origin.to_vec2());
            let resp = ui.interact(cr, ui.id().with(("piv_chip", label, chip.idx)), egui::Sense::click());
            ui.painter().rect_filled(cr, egui::Rounding::same(theme::PIV_CHIP_RADIUS), c.accent_soft);
            if resp.hovered() {
                ui.painter().rect_stroke(cr, egui::Rounding::same(theme::PIV_CHIP_RADIUS), egui::Stroke::new(1.0_f32, c.accent));
            }
            ui.painter().galley(egui::pos2(cr.left() + theme::PIV_CHIP_PAD.x, cr.center().y - g.size().y * 0.5), g, c.accent);
            let xresp = ui.interact(xr, ui.id().with(("piv_chip_x", label, chip.idx)), egui::Sense::click());
            ui.painter().text(xr.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::PIV_CHIP_X), c.accent.gamma_multiply(if xresp.hovered() { 1.0 } else { 0.65 }));
            if chip.idx < last {
                let comma = galley(ui, ",", theme::PIV_CHIP_TEXT, theme::family_medium(), c.muted, None);
                ui.painter().galley(egui::pos2(cr.right() + 1.0, cr.center().y - comma.size().y * 0.5), comma, c.muted);
            }
            if xresp.clicked() {
                acts.push(PivotAct::Inspector(InspectorAct::Remove(area, chip.idx)));
            } else if resp.clicked() && matches!(area, Area::Values | Area::Filters) {
                acts.push(PivotAct::Inspector(InspectorAct::EditChip));
            }
        }
    }

    pub(crate) fn apply_inspector_act(&mut self, act: InspectorAct) {
        match act {
            InspectorAct::ToggleTree => self.shell6.pivots_page.tree_folded = !self.shell6.pivots_page.tree_folded,
            InspectorAct::EditChip => {
                if let Some((i, _)) = self.active_pivot() {
                    self.open_step_editor(i);
                }
            }
            InspectorAct::AddFilter(field) => {
                // a filter has values to pick: the pivot dialog opens on it, with the field's list
                if let Some((i, _)) = self.active_pivot() {
                    if self.open_step_editor(i) {
                        self.add_pivot_field(&field, Area::Filters);
                    }
                }
            }
            InspectorAct::Add(area, field) => self.edit_active_pivot(Some((area, field)), None),
            InspectorAct::Remove(area, idx) => self.edit_active_pivot(None, Some((area, idx))),
        }
    }

    /// Adds a field to an area or removes a chip, with the builder's rules, and writes the pivot back to its tab.
    fn edit_active_pivot(&mut self, add: Option<(Area, String)>, remove: Option<(Area, usize)>) {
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
        let what = match (&add, &remove) {
            (Some((a, f)), _) => {
                self.add_pivot_field(f, *a);
                format!("Pivot: {} added to {}", f, a.title())
            }
            (_, Some((a, idx))) => {
                self.remove_pivot_chip(*a, *idx);
                format!("Pivot: removed from {}", a.title())
            }
            _ => String::new(),
        };
        let new = self.pivot_builder.spec.clone();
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
        if new == spec {
            return;
        }
        if new.values.is_empty() || (new.rows.is_empty() && new.columns.is_empty()) {
            self.status_message = "A pivot needs at least one field in Rows or Columns and one in Values.".to_string();
            return;
        }
        self.replace_step_in_active_tab(i, TransformStep::from_pivot_spec(new), &what);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_inspector_keeps_no_fields_before_it_reads_them() {
        assert!(PivotsPageUi::default().fields.is_none());
    }
}
