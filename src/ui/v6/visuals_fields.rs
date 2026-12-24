//! v6 T4: the field list of the Visuals inspector: the visual's own table, the parts of its date columns, and the tables it is
//! linked to on the Model page (the prototype's multi-table tree), and how a field of any of them goes on a value axis.
//!
//! A linked column is joined by the engine (`charts::calc`, `model::with_lookup_columns`); nothing is added up here.

use super::field_list::{self, hit, Drag, Dragged};
use super::model::{galley, line_h, mono, Mc};
use super::visuals::VisAct;
use super::visuals_inspector::InsAct;
use crate::ui::prelude::*;
use micro_parquet::charts::spec::MeasureSpec;
use micro_parquet::charts::visual as vis;
use micro_parquet::dates::{DateFieldRef, DatePart};
use micro_parquet::model::ModelFieldRef;
use micro_parquet::tab_jobs::FieldKind;
use micro_parquet::treat_as::Roles;

pub(crate) mod words {
    pub const TABLE: &str = "Table";
    pub const FACT: &str = "Fact";
    /// The kind of a linked table, as the Pivots page writes it.
    pub const LINKED: &str = "Lookup";
    pub const PARTS: &str = "Date parts";
    pub const PARTS_TIP: &str = "Year, quarter, month, week and day of this date, as fields";
    pub const X_TIP: &str = "Add to X-Axis Hierarchy";
    pub const Y1_TIP: &str = "Bind Left Y-Axis";
    pub const Y2_TIP: &str = "Bind Right Y-Axis (Combo), or the target of a Bullet";
}

/// One field of the list: its full name (what the chart stores), the name shown, and what it is.
struct Row<'a> {
    name: &'a str,
    shown: &'a str,
    number: bool,
    /// Set for a date part: it goes on the X axis only.
    part: Option<&'a DateFieldRef>,
    /// Why the field can't be used (its link is broken).
    refusal: Option<&'a str>,
}

impl MicroParquetApp {
    /// The columns of tab `src` as the chart reads them (after its steps), cached for the steps.
    pub(crate) fn visual_fields_of(&mut self, src: u64) -> Vec<(String, FieldKind)> {
        let Some(tab) = self.tabs.iter().find(|t| t.id == src) else { return Vec::new() };
        let exec = tab.exec_steps.min(tab.steps.len());
        let before = &tab.steps[..exec];
        let key = micro_parquet::steps_edit::pipeline_hash(&tab.source, before);
        if let Some((id, k, list)) = &self.shell6.visuals_page.fields {
            if *id == src && *k == key {
                return list.clone();
            }
        }
        let list: Vec<(String, FieldKind)> = match micro_parquet::engine::compile_tab_lazy(&tab.source, before, &self.paths.temp_dir).and_then(|mut lf| Ok(lf.collect_schema()?)) {
            Ok(schema) => schema.iter().map(|(n, dt)| (n.to_string(), FieldKind::of(dt))).collect(),
            Err(e) => {
                self.status_message = format!("Could not read the columns the visual uses ({e:#}).");
                Vec::new()
            }
        };
        self.shell6.visuals_page.fields = Some((src, key, list.clone()));
        list
    }

    /// The linked column of tab `src` with this name, when it is not one of the tab's own; a broken link's reason instead.
    pub(crate) fn visual_linked_field(&mut self, src: Option<u64>, name: &str) -> Result<Option<(ModelFieldRef, FieldKind)>, String> {
        let Some(s) = src else { return Ok(None) };
        if self.visual_fields_of(s).iter().any(|(n, _)| n == name) {
            return Ok(None);
        }
        match self.model_field_named(s, name) {
            Some((_, _, Some(why))) => Err(why),
            Some((f, dt, None)) => Ok(Some((f, FieldKind::of(&dt)))),
            None => Ok(None),
        }
    }

    /// The balance column a rate of tab `src` is weighted by (the owner's rule), if the table has one. A linked rate is weighted by
    /// the balance of the visual's own table too: that is the table whose rows are averaged.
    pub(crate) fn visual_weight(&mut self, src: Option<u64>, col: &str) -> Option<String> {
        let src = src?;
        let fields = self.visual_fields_of(src);
        let numeric: Vec<String> = fields.iter().filter(|(_, k)| *k == FieldKind::Number).map(|(n, _)| n.clone()).collect();
        let tab = self.tabs.iter().find(|t| t.id == src)?;
        let roles = Roles::of_source(&tab.source);
        micro_parquet::measures::rate_weight_column(&numeric, tab.control_col.as_deref(), col, &roles)
    }

    /// How `col` (a column of tab `src`, or of a table it is linked to) goes on a value axis: a rate weighted by the balance,
    /// anything else summed; a text column is refused.
    pub(crate) fn visual_measure(&mut self, src: Option<u64>, col: &str) -> Result<(MeasureSpec, Option<ModelFieldRef>), String> {
        let Some(s) = src else { return Err("This visual's source tab is not open.".to_string()) };
        let linked = self.visual_linked_field(src, col)?;
        let number = match &linked {
            Some((_, k)) => *k == FieldKind::Number,
            None => self.visual_fields_of(s).iter().any(|(n, k)| n == col && *k == FieldKind::Number),
        };
        if !number {
            return Err(format!("'{col}' is not a number, so it can't be a Y value. Put it on the X axis instead."));
        }
        let field = linked.map(|(f, _)| f);
        let roles = self.tabs.iter().find(|t| t.id == s).map(|t| Roles::of_source(&t.source)).unwrap_or_default();
        let rate = match &field {
            Some(f) => roles.with_linked(std::slice::from_ref(f)).linked_is_rate(f),
            None => roles.is_rate(col),
        };
        let weight = self.visual_weight(src, col);
        Ok((vis::measure_for(col, rate, weight)?, field))
    }

    /// The first rate column of tab `src`, as a combo's line; `None` when the table has none.
    pub(crate) fn visual_default_right(&mut self, src: Option<u64>) -> Option<MeasureSpec> {
        let s = src?;
        let fields = self.visual_fields_of(s);
        let roles = self.tabs.iter().find(|t| t.id == s).map(|t| Roles::of_source(&t.source))?;
        let rate = fields.iter().find(|(n, k)| *k == FieldKind::Number && roles.is_rate(n)).map(|(n, _)| n.clone())?;
        self.visual_measure(src, &rate).ok().map(|(m, _)| m)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn visual_field_tree(&mut self, ui: &mut egui::Ui, m: &Mc, src: Option<u64>, table: &str, fields: &[(String, FieldKind)], acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        // a search opens every table and keeps the fields whose name (or whose table's name) has the text
        let q = self.shell6.visuals_page.search.trim().to_string();
        let searching = !q.is_empty();
        let mut found = false;
        let part_hit = |name: &str, p: DatePart| searching && hit(&q, p.label()) && !hit(&q, name);
        let kept: Vec<&(String, FieldKind)> = fields.iter().filter(|(n, k)| hit(&q, n) || hit(&q, table) || (*k == FieldKind::Date && DatePart::ALL.iter().any(|p| part_hit(n, *p)))).collect();
        if !kept.is_empty() || !searching {
            found = true;
            let folded = self.shell6.visuals_page.tree_folded && !searching;
            let kind = if src.and_then(|id| self.project.keys.get(&id)).is_some_and(|k| self.project.model.is_data_tab(k)) { words::FACT } else { words::TABLE };
            if group_line(ui, m, table, kind, folded, None, rects).clicked() {
                acts.push(VisAct::Inspector(InsAct::ToggleTree));
            }
            if !folded {
                ui.add_space(theme::VIS_FIELD_GAP);
                let cal = self.calendar();
                for (name, kind) in kept {
                    field_line(ui, m, &Row { name, shown: name, number: *kind == FieldKind::Number, part: None, refusal: None }, acts, rects);
                    if *kind != FieldKind::Date {
                        continue;
                    }
                    let by_part = DatePart::ALL.iter().any(|p| part_hit(name, *p));
                    let open = self.shell6.visuals_page.expanded.contains(name) || by_part;
                    if parts_line(ui, m, name, open, rects).clicked() {
                        acts.push(VisAct::Inspector(InsAct::ToggleGroup(name.clone())));
                    }
                    if open {
                        for p in DatePart::ALL {
                            if by_part && !part_hit(name, p) {
                                continue;
                            }
                            let f = DateFieldRef::new(name, p, cal);
                            field_line(ui, m, &Row { name: &f.name, shown: &format!("\u{203a} {}", p.label()), number: false, part: Some(&f), refusal: None }, acts, rects);
                        }
                    }
                }
            }
        }
        for g in src.map(|s| self.model_groups_for(s)).unwrap_or_default() {
            let kept: Vec<_> = g.columns.iter().filter(|(f, _)| hit(&q, &f.column) || hit(&q, &g.lookup_title)).collect();
            if searching && kept.is_empty() {
                continue;
            }
            found = true;
            ui.add_space(theme::VIS_FIELD_GAP * 2.0);
            let open = searching || !self.shell6.visuals_page.expanded.contains(&g.lookup_title);
            let tip = g.refusal.clone().unwrap_or_else(|| format!("The columns of '{}', joined by the link {}", g.lookup_title, g.link_name));
            if group_line(ui, m, &g.lookup_title, words::LINKED, !open, Some(&tip), rects).clicked() {
                acts.push(VisAct::Inspector(InsAct::ToggleGroup(g.lookup_title.clone())));
            }
            if open {
                ui.add_space(theme::VIS_FIELD_GAP);
                for (f, dt) in kept {
                    field_line(ui, m, &Row { name: &f.name, shown: &f.column, number: FieldKind::of(dt) == FieldKind::Number, part: None, refusal: g.refusal.as_deref() }, acts, rects);
                }
            }
        }
        if !found {
            field_list::no_hits(ui, m);
        }
    }
}

/// A table's line: `▾ name` and its kind; a click folds it.
fn group_line(ui: &mut egui::Ui, m: &Mc, name: &str, kind: &str, folded: bool, tip: Option<&str>, rects: &mut Vec<(String, egui::Rect)>) -> egui::Response {
    let c = &m.c;
    let width = ui.available_width();
    let h = line_h(theme::VIS_TREE_TEXT) + 2.0 * theme::VIS_TREE_LINE_PAD.y;
    let (r, resp) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::PIV_CHIP_RADIUS), c.hover);
    }
    let g = galley(ui, &format!("{} {}", if folded { "\u{25b8}" } else { "\u{25be}" }, name), theme::VIS_TREE_TEXT, theme::family_semibold(), c.text, Some(width * 0.7));
    ui.painter().galley(egui::pos2(r.left() + theme::VIS_TREE_LINE_PAD.x, r.center().y - g.size().y * 0.5), g, c.text);
    let k = galley(ui, kind, theme::VIS_TREE_KIND, egui::FontFamily::Proportional, c.muted, None);
    ui.painter().galley(egui::pos2(r.right() - theme::VIS_TREE_LINE_PAD.x - k.size().x, r.center().y - k.size().y * 0.5), k, c.muted);
    rects.push((format!("Table {name}"), r));
    match tip {
        Some(t) => resp.on_hover_text(t),
        None => resp,
    }
}

/// The "Date parts" line under a date field (the Pivots page's).
fn parts_line(ui: &mut egui::Ui, m: &Mc, name: &str, open: bool, rects: &mut Vec<(String, egui::Rect)>) -> egui::Response {
    let c = &m.c;
    let h = line_h(theme::PIV_PARTS_TEXT) + 2.0 * theme::VIS_FIELD_GAP;
    let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
    let x = r.left() + theme::VIS_TREE_INDENT + theme::VIS_TREE_LINE_PAD.x + theme::VIS_FIELD_SIGN + theme::VIS_FIELD_SIGN_GAP;
    let ink = if resp.hovered() { c.accent } else { c.muted };
    let g = galley(ui, &format!("{} {}", if open { "\u{25be}" } else { "\u{25b8}" }, words::PARTS), theme::PIV_PARTS_TEXT, theme::family_medium(), ink, None);
    ui.painter().galley(egui::pos2(x, r.center().y - g.size().y * 0.5), g, ink);
    rects.push((format!("{} {name}", words::PARTS), r));
    resp.on_hover_text(words::PARTS_TIP)
}

/// One field, dragged to a well; its X, Y1 and Y2 buttons show while the line is hovered. A field of a broken link is greyed, with
/// the reason on hover and no buttons.
fn field_line(ui: &mut egui::Ui, m: &Mc, row: &Row, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
    let c = &m.c;
    ui.add_space(theme::VIS_FIELD_GAP);
    let width = ui.available_width();
    let row_h = line_h(theme::VIS_TREE_TEXT).max(theme::PIV_RCFV) + 2.0 * theme::VIS_TREE_LINE_PAD.y;
    let usable = row.refusal.is_none();
    let (r, resp) = ui.allocate_exact_size(egui::vec2(width - theme::VIS_TREE_INDENT, row_h), if usable { egui::Sense::drag() } else { egui::Sense::hover() });
    if usable {
        let label = row.part.map(|p| p.name.clone()).unwrap_or_else(|| row.shown.to_string());
        field_list::drag_source(&resp, || Drag { what: row.part.map(|p| Dragged::Date(p.clone())).unwrap_or_else(|| Dragged::Field(row.name.to_string())), label });
    }
    let r = egui::Rect::from_min_max(egui::pos2(r.left() + theme::VIS_TREE_INDENT, r.top()), r.max);
    let hot = usable && !field_list::dragging(ui.ctx()) && ui.rect_contains_pointer(r) && ui.is_rect_visible(r);
    if hot {
        ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::PIV_CHIP_RADIUS), c.hover);
    }
    let ink = if usable { c.text } else { c.muted };
    let sg = galley(ui, if row.number { "\u{3a3}" } else { "A" }, theme::VIS_FIELD_SIGN, mono(), c.accent, None);
    ui.painter().galley(egui::pos2(r.left() + theme::VIS_TREE_LINE_PAD.x, r.center().y - sg.size().y * 0.5), sg.clone(), c.accent);
    let buttons: &[(Option<usize>, &str, &str)] = if row.part.is_some() { &[(None, "X", words::X_TIP)] } else { &[(None, "X", words::X_TIP), (Some(0), "Y1", words::Y1_TIP), (Some(1), "Y2", words::Y2_TIP)] };
    let n = buttons.len() as f32;
    let pills_w = n * theme::PIV_RCFV + (n - 1.0) * theme::PIV_RCFV_GAP;
    let text_x = r.left() + theme::VIS_TREE_LINE_PAD.x + sg.size().x + theme::VIS_FIELD_SIGN_GAP;
    let text_w = (r.right() - theme::VIS_TREE_LINE_PAD.x - pills_w - theme::PIV_RCFV_LEFT - text_x).max(20.0);
    let g = galley(ui, row.shown, theme::VIS_TREE_TEXT, egui::FontFamily::Proportional, ink, Some(text_w));
    ui.painter().galley(egui::pos2(text_x, r.center().y - g.size().y * 0.5), g, ink);
    rects.push((format!("Field {}", row.name), r));
    if let Some(why) = row.refusal {
        resp.on_hover_text(why);
        return;
    }
    if !hot {
        return;
    }
    let mut x = r.right() - theme::VIS_TREE_LINE_PAD.x - pills_w;
    for (slot, letter, tip) in buttons {
        let br = egui::Rect::from_min_size(egui::pos2(x, r.center().y - theme::PIV_RCFV * 0.5), egui::Vec2::splat(theme::PIV_RCFV));
        x = br.right() + theme::PIV_RCFV_GAP;
        let resp = ui.interact(br, ui.scope_id().with(("xy", row.name, letter)), egui::Sense::click());
        let (fill, stroke, ink) = if resp.hovered() { (c.accent, c.accent, m.on_brand) } else { (c.surface, c.border, c.text2) };
        ui.painter().rect(br, egui::epaint::CornerRadiusF32::same(theme::PIV_RCFV_RADIUS), fill, theme::line(stroke), egui::StrokeKind::Middle);
        ui.painter().text(br.center(), egui::Align2::CENTER_CENTER, *letter, egui::FontId::new(theme::PIV_RCFV_TEXT, theme::family_bold()), ink);
        rects.push((format!("{letter} {}", row.name), br));
        if resp.on_hover_text(*tip).clicked() {
            acts.push(VisAct::Inspector(match (slot, row.part) {
                (Some(s), _) => InsAct::SetY(*s, row.name.to_string()),
                (None, Some(p)) => InsAct::AddXDate(p.clone()),
                (None, None) => InsAct::AddX(row.name.to_string()),
            }));
        }
    }
}
