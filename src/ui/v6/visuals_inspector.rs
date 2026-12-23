//! v6 V1: the Visuals page's inspector (`renderVisualsInspector`): Build (the source table's fields with the X, Y1 and Y2 buttons
//! that show on hover, the chart types, the X hierarchy and the left and right values), Format (display units, data labels, the
//! highlighted category, the colours) and Analytics (the reference line, the trend, the forecast and the callout).
//!
//! Every change is a rule of `charts::visual` (or a field of the chart) applied through `visual_edit`, the one change path.

use super::model::{caps, galley, line_h, mono, Mc};
use super::visuals::{select, VisAct};
use crate::ui::emoji;
use crate::ui::prelude::*;
use micro_parquet::charts::spec::{ChartAgg, ChartScale, ChartSpec, ChartTarget, DrillLevel, LabelMode};
use micro_parquet::charts::visual::{self as vis, VisualType};
use micro_parquet::tab_jobs::FieldKind;

/// The three tabs of the inspector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorTab {
    #[default]
    Build,
    Format,
    Analytics,
}

/// What the page keeps between frames.
#[derive(Debug, Default)]
pub struct VisualsPageUi {
    pub tab: InspectorTab,
    pub tree_folded: bool,
    /// The fields of a visual's source table: (source tab id, pipeline hash, fields).
    pub fields: Option<(u64, u64, Vec<(String, FieldKind)>)>,
    /// "↓": a click on a bar drills down (off: only the right-click menu does, as the prototype starts).
    pub click_drill: bool,
    /// The visual in its own window.
    pub popped: Option<u64>,
    /// The visual the gallery's card goes to ("More charts…").
    pub gallery_for: Option<u64>,
    /// The boxes being typed in: (visual id, text).
    pub target_text: Option<(u64, String)>,
    pub callout_text: Option<(u64, String)>,
    pub periods_text: Option<(u64, String)>,
}

/// What the inspector asks for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum InsAct {
    Tab(InspectorTab),
    ToggleTree,
    AddX(String),
    SetY(usize, String),
    RemoveX(usize),
    ClearRight,
    Agg(usize, ChartAgg),
    Type(VisualType),
    Table,
    MoreCharts,
    Scale(ChartScale),
    Labels(bool),
    Highlight(Option<String>),
    Colour(String),
    ResetColours,
    RefLine(bool),
    RefTarget(bool),
    Target(f64),
    Trend(bool),
    Forecast(bool),
    Periods(usize),
    Callout(bool),
    CalloutText(String),
}

/// The words of the inspector (the prototype's).
mod words {
    pub const TREE_HEAD: &str = "Data Sources (Hover \u{2192} X Y1 Y2)";
    pub const TREE_HINT: &str = "Click / Drag";
    pub const CHART_TYPE: &str = "Chart Type (Charts Only)";
    pub const TABLE: &str = "Table";
    pub const TABLE_TIP: &str = "Table visual: a pivot shown as a formatted table (opens the Pivots page)";
    pub const MORE: &str = "More charts\u{2026}";
    pub const X_WELL: &str = "X-Axis / Drill Hierarchy";
    pub const LEFT_WELL: &str = "Left Y-Axis (Primary Values)";
    pub const RIGHT_WELL: &str = "Right Y-Axis (Combo Line)";
    pub const CLEAR: &str = "Clear";
    pub const STYLE: &str = "Style Preset";
    pub const UNITS: &str = "Display Units";
    pub const LABELS: &str = "Data Labels";
    pub const HIGHLIGHT: &str = "Highlight Focus Category";
    pub const NO_HIGHLIGHT: &str = "None (All Equal)";
    pub const COLOURS: &str = "Series / Bar Colors";
    pub const RESET: &str = "Reset All";
    pub const REF_LINE: &str = "Reference Line";
    pub const AVERAGE: &str = "Average";
    pub const TARGET: &str = "Target";
    pub const TREND: &str = "Trend / Moving Average Overlay";
    pub const FORECAST: &str = "Forecast (ARIMA)";
    pub const PERIODS: &str = "Periods ahead";
    pub const BANDS: &str = "Bands";
    pub const BANDS_BOTH: &str = "80% and 95%";
    pub const FORECAST_HINT: &str = "Needs a date axis. Back-test error is shown under the chart.";
    pub const CALLOUT: &str = "Point Callout Annotation";
    pub const ONLY_COMBO: &str = "Set a Right Y field with Y2 on a number field (the chart becomes a combo).";
}

/// The prototype's emoji of the types that have one (Column, Combo, Donut, Waterfall); the others use the Phosphor icon below.
fn type_emoji(t: VisualType) -> Option<char> {
    match t {
        VisualType::Column => Some(emoji::BAR_CHART),
        VisualType::Combo => Some(emoji::LINE_CHART),
        VisualType::Donut => Some(emoji::DONUT),
        VisualType::Waterfall => Some(emoji::LADDER),
        _ => None,
    }
}

/// The Phosphor icon of the types the prototype draws with a plain symbol.
fn type_icon(t: VisualType) -> &'static str {
    match t {
        VisualType::Column => theme::ph::CHART_BAR,
        VisualType::Bar => theme::ph::CHART_BAR_HORIZONTAL,
        VisualType::Combo => theme::ph::CHART_LINE_UP,
        VisualType::Line => theme::ph::CHART_LINE,
        VisualType::Donut => theme::ph::CHART_DONUT,
        VisualType::Treemap => theme::ph::SQUARES_FOUR,
        VisualType::Waterfall => theme::ph::STAIRS,
        VisualType::Bullet => theme::ph::RECTANGLE,
    }
}

/// The display units: the prototype's word and the chart's scale ("Auto" follows the view).
const UNITS: [(ChartScale, &str); 6] = [(ChartScale::Follow, "Auto"), (ChartScale::Thousand, "K"), (ChartScale::Lakh, "L"), (ChartScale::Million, "M"), (ChartScale::Crore, "Cr"), (ChartScale::Billion, "B")];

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

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn visual_inspector(&mut self, ui: &mut egui::Ui, side: egui::Rect, m: &Mc, id: u64, spec: &ChartSpec, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        if spec.python.is_some() {
            return self.visual_python_inspector(ui, side, m, id, spec, acts, rects);
        }
        let c = &m.c;
        ui.painter().rect_filled(side, 0.0, c.surface);
        ui.painter().vline(side.left() + 0.5, side.y_range(), theme::line(c.border));
        let inner = egui::Rect::from_min_max(egui::pos2(side.left() + 1.0, side.top()), side.max);
        // the Build / Format / Analytics switch
        let sh = super::top_bar::seg_height();
        let seg_area = egui::Rect::from_min_size(inner.min, egui::vec2(inner.width(), sh + 2.0 * theme::VIS_SEG_PAD + 1.0));
        ui.painter().hline(seg_area.x_range(), seg_area.bottom() - 0.5, theme::line(c.border));
        let seg_rect = egui::Rect::from_min_size(seg_area.min + egui::vec2(theme::VIS_SEG_PAD, theme::VIS_SEG_PAD), egui::vec2(inner.width() - 2.0 * theme::VIS_SEG_PAD, sh));
        let tab = self.shell6.visuals_page.tab;
        let tabs = [(InspectorTab::Build, "Build"), (InspectorTab::Format, "Format"), (InspectorTab::Analytics, "Analytics")];
        if let Some(i) = seg_even(ui, "vis_inspector_tab", seg_rect, &tabs.map(|(t, l)| (l, t == tab)), c) {
            acts.push(VisAct::Inspector(InsAct::Tab(tabs[i].0)));
        }
        rects.push(("Inspector tabs".to_string(), seg_rect));
        let rest = egui::Rect::from_min_max(egui::pos2(inner.left(), seg_area.bottom()), inner.max);
        match tab {
            InspectorTab::Build => self.visual_build(ui, rest, m, id, spec, acts, rects),
            InspectorTab::Format => self.visual_format(ui, rest, m, id, spec, acts, rects),
            InspectorTab::Analytics => self.visual_analytics(ui, rest, m, id, spec, acts, rects),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn visual_build(&mut self, ui: &mut egui::Ui, area: egui::Rect, m: &Mc, id: u64, spec: &ChartSpec, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        let src = self.chart_tabs.get(&id).and_then(|i| i.source_tab);
        let fields = src.map(|s| self.visual_fields_of(s)).unwrap_or_default();
        let table = src.and_then(|s| self.tabs.iter().find(|t| t.id == s)).map(|t| t.title.clone()).unwrap_or_default();
        let tree_h = (area.height() * theme::VIS_TREE_FRACTION).floor();
        let tree = egui::Rect::from_min_size(area.min, egui::vec2(area.width(), tree_h));
        let lower = egui::Rect::from_min_max(egui::pos2(area.left(), tree.bottom()), area.max);
        // the head of the field list
        let head_h = line_h(theme::VIS_TREE_HEAD) + 2.0 * theme::VIS_TREE_HEAD_PAD.y + 1.0;
        let head = egui::Rect::from_min_size(tree.min, egui::vec2(tree.width(), head_h));
        let t = caps(ui, words::TREE_HEAD, theme::VIS_TREE_HEAD, c.muted);
        ui.painter().galley(egui::pos2(head.left() + theme::VIS_TREE_HEAD_PAD.x, head.center().y - t.size().y * 0.5), t, c.muted);
        let h = caps(ui, words::TREE_HINT, theme::VIS_TREE_HEAD, c.muted);
        ui.painter().galley(egui::pos2(head.right() - theme::VIS_TREE_HEAD_PAD.x - h.size().x, head.center().y - h.size().y * 0.5), h, c.muted);
        ui.painter().hline(head.x_range(), head.bottom() - 0.5, theme::line(c.border));
        ui.painter().hline(tree.x_range(), tree.bottom() - 0.5, theme::line(c.border));
        let list = egui::Rect::from_min_max(egui::pos2(tree.left(), head.bottom()), egui::pos2(tree.right(), tree.bottom() - 1.0));
        rects.push(("Data sources".to_string(), list));
        let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(list.shrink(theme::VIS_TREE_LIST_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
        sub.set_clip_rect(list.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("vis_fields").auto_shrink([false, false]).show(&mut sub, |ui| self.visual_field_tree(ui, m, &table, &fields, acts, rects));

        // the lower half, on the canvas colour
        ui.painter().rect_filled(lower, 0.0, m.canvas);
        let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(lower.shrink(theme::VIS_BUILD_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
        sub.set_clip_rect(lower.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("vis_build").auto_shrink([false, false]).show(&mut sub, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            let w = ui.available_width();
            let label = caps(ui, words::CHART_TYPE, theme::VIS_LABEL, c.muted);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, label.size().y), egui::Sense::hover());
            ui.painter().galley(r.min, label, c.muted);
            ui.add_space(theme::VIS_LABEL_GAP);
            let now = vis::type_of(spec);
            let cw = (w - 3.0 * theme::VIS_TYPE_GAP) / 4.0;
            let ch = 2.0 * theme::VIS_TYPE_PAD_Y + line_h(theme::VIS_TYPE_ICON) + theme::VIS_TYPE_ICON_GAP + line_h(theme::VIS_TYPE_TEXT) + 2.0;
            for row in VisualType::ALL.chunks(4) {
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, ch), egui::Sense::hover());
                for (i, t) in row.iter().enumerate() {
                    let b = egui::Rect::from_min_size(egui::pos2(r.left() + i as f32 * (cw + theme::VIS_TYPE_GAP), r.top()), egui::vec2(cw, ch));
                    let on = now == Some(*t);
                    let why = t.unavailable();
                    let resp = ui.interact(b, ui.id().with(("vis_type", t.label())), egui::Sense::click());
                    let (fill, stroke) = if on { (c.accent_soft, c.accent) } else if resp.hovered() && why.is_none() { (c.surface, c.border_strong) } else { (c.surface, c.border) };
                    ui.painter().rect(b, egui::Rounding::same(theme::VIS_TYPE_RADIUS), fill, theme::line(stroke));
                    let ink = if why.is_some() { c.muted } else { c.text };
                    let iy = b.top() + 1.0 + theme::VIS_TYPE_PAD_Y;
                    let icon_centre = egui::pos2(b.center().x, iy + line_h(theme::VIS_TYPE_ICON) * 0.5);
                    match type_emoji(*t) {
                        Some(ch) => emoji::paint(ui, ch, egui::Rect::from_center_size(icon_centre, egui::Vec2::splat(emoji::width(theme::VIS_TYPE_ICON)))),
                        None => {
                            ui.painter().text(icon_centre, egui::Align2::CENTER_CENTER, type_icon(*t), egui::FontId::proportional(theme::VIS_TYPE_ICON), if on { c.accent } else { ink });
                        }
                    }
                    let g = galley(ui, t.label(), theme::VIS_TYPE_TEXT, if on { theme::family_semibold() } else { theme::family_medium() }, ink, None);
                    ui.painter().galley(egui::pos2(b.center().x - g.size().x * 0.5, iy + line_h(theme::VIS_TYPE_ICON) + theme::VIS_TYPE_ICON_GAP), g, ink);
                    rects.push((format!("Type {}", t.label()), b));
                    let resp = match why {
                        Some(w) => resp.on_hover_text(w),
                        None => resp.on_hover_cursor(egui::CursorIcon::PointingHand),
                    };
                    if resp.clicked() && why.is_none() && !on {
                        acts.push(VisAct::Inspector(InsAct::Type(*t)));
                    }
                }
                ui.add_space(theme::VIS_TYPE_GAP);
            }
            // Table and More charts…
            let bh = 2.0 * theme::VIS_TYPE_PAD_Y + line_h(theme::VIS_TYPE_TEXT) + 2.0;
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, bh), egui::Sense::hover());
            let hw = (w - theme::VIS_TYPE_GAP) / 2.0;
            for (i, (text, act, tip)) in [(format!("{} {}", theme::ph::TABLE, words::TABLE), InsAct::Table, words::TABLE_TIP), (words::MORE.to_string(), InsAct::MoreCharts, "All charts, grouped by the question they answer")].into_iter().enumerate() {
                let b = egui::Rect::from_min_size(egui::pos2(r.left() + i as f32 * (hw + theme::VIS_TYPE_GAP), r.top()), egui::vec2(hw, bh));
                let resp = ui.interact(b, ui.id().with(("vis_more", i)), egui::Sense::click());
                let accent = i == 1;
                let stroke = if accent { c.accent } else if resp.hovered() { c.border_strong } else { c.border };
                ui.painter().rect(b, egui::Rounding::same(theme::VIS_TYPE_RADIUS), c.surface, theme::line(stroke));
                let ink = if accent { c.accent } else { c.text };
                let g = galley(ui, &text, theme::VIS_TYPE_TEXT, if accent { theme::family_semibold() } else { theme::family_medium() }, ink, None);
                ui.painter().galley(b.center() - g.size() * 0.5, g, ink);
                rects.push((text.clone(), b));
                if resp.on_hover_text(tip).clicked() {
                    acts.push(VisAct::Inspector(act));
                }
            }
            ui.add_space(theme::VIS_BUILD_GAP);
            // the X hierarchy
            let chips: Vec<String> = vis::x_levels(spec).into_iter().map(|l| l.name).collect();
            let many = chips.len() > 1;
            self.visual_well(ui, m, words::X_WELL, true, |ui, m| {
                let removed = chip_row(ui, m, &chips, true, many);
                if let Some(i) = removed {
                    acts.push(VisAct::Inspector(InsAct::RemoveX(i)));
                }
            }, None, rects);
            ui.add_space(theme::VIS_BUILD_GAP);
            // the left value
            let left = vis::value_of(spec, 0);
            self.visual_well(ui, m, words::LEFT_WELL, true, |ui, m| {
                if let Some(a) = value_line(ui, m, "vis_left", left.as_ref(), 0) {
                    acts.push(VisAct::Inspector(InsAct::Agg(0, a)));
                }
            }, None, rects);
            ui.add_space(theme::VIS_BUILD_GAP);
            // the right value: live on a combo
            let combo = vis::is_combo(spec);
            let right = vis::value_of(spec, 1);
            let clear = right.is_some();
            let mut cleared = false;
            self.visual_well(ui, m, words::RIGHT_WELL, combo, |ui, m| match right.as_ref() {
                Some(r) => {
                    if let Some(a) = value_line(ui, m, "vis_right", Some(r), 1) {
                        acts.push(VisAct::Inspector(InsAct::Agg(1, a)));
                    }
                }
                None => {
                    let g = galley(ui, words::ONLY_COMBO, theme::VIS_HINT, theme::family_medium(), m.c.muted, Some(ui.available_width()));
                    let (r, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
                    ui.painter().galley(r.min, g, m.c.muted);
                }
            }, if clear { Some(&mut cleared) } else { None }, rects);
            if cleared {
                acts.push(VisAct::Inspector(InsAct::ClearRight));
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn visual_field_tree(&mut self, ui: &mut egui::Ui, m: &Mc, table: &str, fields: &[(String, FieldKind)], acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        let width = ui.available_width();
        let lh = line_h(theme::VIS_TREE_TEXT) + 2.0 * theme::VIS_TREE_LINE_PAD.y;
        let (r, resp) = ui.allocate_exact_size(egui::vec2(width, lh), egui::Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, egui::Rounding::same(theme::PIV_CHIP_RADIUS), c.hover);
        }
        let folded = self.shell6.visuals_page.tree_folded;
        let name = galley(ui, &format!("{} {}", if folded { "\u{25b8}" } else { "\u{25be}" }, table), theme::VIS_TREE_TEXT, theme::family_semibold(), c.text, Some(width * 0.7));
        ui.painter().galley(egui::pos2(r.left() + theme::VIS_TREE_LINE_PAD.x, r.center().y - name.size().y * 0.5), name, c.text);
        let kind = galley(ui, "Table", theme::VIS_TREE_KIND, egui::FontFamily::Proportional, c.muted, None);
        ui.painter().galley(egui::pos2(r.right() - theme::VIS_TREE_LINE_PAD.x - kind.size().x, r.center().y - kind.size().y * 0.5), kind, c.muted);
        if resp.clicked() {
            acts.push(VisAct::Inspector(InsAct::ToggleTree));
        }
        if folded {
            return;
        }
        ui.add_space(theme::VIS_FIELD_GAP);
        for (name, kind) in fields {
            ui.add_space(theme::VIS_FIELD_GAP);
            let row_h = line_h(theme::VIS_TREE_TEXT).max(theme::PIV_RCFV) + 2.0 * theme::VIS_TREE_LINE_PAD.y;
            let (r, _) = ui.allocate_exact_size(egui::vec2(width - theme::VIS_TREE_INDENT, row_h), egui::Sense::hover());
            let r = egui::Rect::from_min_max(egui::pos2(r.left() + theme::VIS_TREE_INDENT, r.top()), r.max);
            let hot = ui.rect_contains_pointer(r) && ui.is_rect_visible(r);
            if hot {
                ui.painter().rect_filled(r, egui::Rounding::same(theme::PIV_CHIP_RADIUS), c.hover);
            }
            let number = *kind == FieldKind::Number;
            let sg = galley(ui, if number { "\u{3a3}" } else { "A" }, theme::VIS_FIELD_SIGN, mono(), c.accent, None);
            ui.painter().galley(egui::pos2(r.left() + theme::VIS_TREE_LINE_PAD.x, r.center().y - sg.size().y * 0.5), sg.clone(), c.accent);
            let pills_w = 3.0 * theme::PIV_RCFV + 2.0 * theme::PIV_RCFV_GAP;
            let text_x = r.left() + theme::VIS_TREE_LINE_PAD.x + sg.size().x + theme::VIS_FIELD_SIGN_GAP;
            let text_w = (r.right() - theme::VIS_TREE_LINE_PAD.x - pills_w - theme::PIV_RCFV_LEFT - text_x).max(20.0);
            let g = galley(ui, name, theme::VIS_TREE_TEXT, egui::FontFamily::Proportional, c.text, Some(text_w));
            ui.painter().galley(egui::pos2(text_x, r.center().y - g.size().y * 0.5), g, c.text);
            rects.push((format!("Field {name}"), r));
            if hot {
                let mut x = r.right() - theme::VIS_TREE_LINE_PAD.x - pills_w;
                for (slot, letter, tip) in [(None, "X", "Add to X-Axis Hierarchy"), (Some(0), "Y1", "Bind Left Y-Axis"), (Some(1), "Y2", "Bind Right Y-Axis (Combo)")] {
                    let br = egui::Rect::from_min_size(egui::pos2(x, r.center().y - theme::PIV_RCFV * 0.5), egui::Vec2::splat(theme::PIV_RCFV));
                    x = br.right() + theme::PIV_RCFV_GAP;
                    let resp = ui.interact(br, ui.id().with(("xy", name, letter)), egui::Sense::click());
                    let (fill, stroke, ink) = if resp.hovered() { (c.accent, c.accent, m.on_brand) } else { (c.surface, c.border, c.text2) };
                    ui.painter().rect(br, egui::Rounding::same(theme::PIV_RCFV_RADIUS), fill, theme::line(stroke));
                    ui.painter().text(br.center(), egui::Align2::CENTER_CENTER, letter, egui::FontId::new(theme::PIV_RCFV_TEXT, theme::family_bold()), ink);
                    rects.push((format!("{letter} {name}"), br));
                    if resp.on_hover_text(tip).clicked() {
                        acts.push(VisAct::Inspector(match slot {
                            None => InsAct::AddX(name.clone()),
                            Some(s) => InsAct::SetY(s, name.clone()),
                        }));
                    }
                }
            }
        }
    }

    /// One well: `p-2 rounded-lg border` with its caps label (and "Clear" at the right when `clear` is given); `live` false draws it at
    /// 70% (the Right Y well of a chart that is not a combo).
    #[allow(clippy::too_many_arguments)]
    fn visual_well(&mut self, ui: &mut egui::Ui, m: &Mc, label: &str, live: bool, body: impl FnOnce(&mut egui::Ui, &Mc), clear: Option<&mut bool>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        let w = ui.available_width();
        let top = ui.cursor().min;
        let inner_w = w - 2.0 * theme::VIS_WELL_PAD - 2.0;
        let bg_idx = ui.painter().add(egui::Shape::Noop);
        ui.add_space(1.0 + theme::VIS_WELL_PAD);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(egui::pos2(top.x + 1.0 + theme::VIS_WELL_PAD, ui.cursor().min.y), egui::vec2(inner_w, 400.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        if !live {
            child.set_opacity(theme::VIS_WELL_DIM);
        }
        child.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        let lab_col = if label == words::RIGHT_WELL && live { c.accent } else { c.muted };
        let lg = caps(&child, label, theme::VIS_LABEL, lab_col);
        let (lr, _) = child.allocate_exact_size(egui::vec2(inner_w, lg.size().y), egui::Sense::hover());
        child.painter().galley(lr.min, lg, lab_col);
        if let Some(flag) = clear {
            let g = galley(&child, words::CLEAR, theme::VIS_CHIP_X, theme::family_medium(), c.muted, None);
            let cr = egui::Rect::from_min_size(egui::pos2(lr.right() - g.size().x, lr.top()), g.size());
            let resp = child.interact(cr, child.id().with(("vis_clear", label)), egui::Sense::click());
            let ink = if resp.hovered() { m.bad } else { c.muted };
            child.painter().galley(cr.min, galley(&child, words::CLEAR, theme::VIS_CHIP_X, theme::family_medium(), ink, None), ink);
            rects.push((format!("{label} Clear"), cr));
            if resp.clicked() {
                *flag = true;
            }
        }
        child.add_space(theme::VIS_WELL_LABEL_GAP);
        body(&mut child, m);
        let bottom = child.min_rect().bottom() + theme::VIS_WELL_PAD + 1.0;
        let well = egui::Rect::from_min_max(top, egui::pos2(top.x + w, bottom));
        let stroke = if label == words::RIGHT_WELL && live { c.accent } else { c.border };
        let fill = if live { c.surface } else { c.surface.gamma_multiply(theme::VIS_WELL_DIM) };
        ui.painter().set(bg_idx, egui::Shape::rect_filled(well, egui::Rounding::same(theme::VIS_WELL_RADIUS), fill));
        ui.painter().rect_stroke(well, egui::Rounding::same(theme::VIS_WELL_RADIUS), theme::line(stroke));
        ui.allocate_rect(egui::Rect::from_min_max(egui::pos2(top.x, ui.cursor().min.y), egui::pos2(top.x + w, bottom)), egui::Sense::hover());
        rects.push((label.to_string(), well));
    }

    #[allow(clippy::too_many_arguments)]
    fn visual_format(&mut self, ui: &mut egui::Ui, area: egui::Rect, m: &Mc, id: u64, spec: &ChartSpec, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        let categories: Vec<String> = self.chart_tabs.get(&id).map(|i| i.data.categories.clone()).unwrap_or_default();
        let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(theme::VIS_FORM_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
        sub.set_clip_rect(area.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("vis_format").auto_shrink([false, false]).show(&mut sub, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            ui.style_mut().override_font_id = Some(egui::FontId::proportional(theme::VIS_FORM_TEXT));
            let w = ui.available_width();
            let sel_h = line_h(theme::VIS_FORM_TEXT) + 2.0 * theme::VIS_FORM_SELECT_PAD.y + 2.0;
            // Display units and Data Labels, side by side
            let half = (w - theme::VIS_TYPE_GAP * 1.6) / 2.0;
            form_label(ui, words::UNITS, c);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, sel_h), egui::Sense::hover());
            let ur = egui::Rect::from_min_size(r.min, egui::vec2(half, sel_h));
            let cur = UNITS.iter().find(|(s, _)| *s == spec.scale).map(|(s, l)| (*s, *l)).unwrap_or((ChartScale::Follow, "Auto"));
            let items: Vec<(ChartScale, String)> = UNITS.iter().map(|(s, l)| (*s, l.to_string())).collect();
            if let Some(s) = select(ui, "vis_units", ur, cur.1, &items, &cur.0, theme::VIS_FORM_TEXT, theme::VIS_FORM_SELECT_PAD, None, m) {
                acts.push(VisAct::Inspector(InsAct::Scale(s)));
            }
            rects.push((words::UNITS.to_string(), ur));
            let lr = egui::Rect::from_min_max(egui::pos2(ur.right() + theme::VIS_TYPE_GAP * 1.6, r.top()), r.max);
            let mut on = spec.labels.mode != LabelMode::None;
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(lr).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let resp = proto_choice(&mut child, m, &mut on, words::LABELS, true, egui::FontId::proportional(theme::VIS_LABELS_TEXT), None);
            rects.push((words::LABELS.to_string(), resp.rect));
            if resp.changed() {
                acts.push(VisAct::Inspector(InsAct::Labels(on)));
            }
            ui.add_space(theme::VIS_FORM_GAP);
            // the highlighted category
            form_label(ui, words::HIGHLIGHT, c);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, sel_h), egui::Sense::hover());
            let mut items: Vec<(Option<String>, String)> = vec![(None, words::NO_HIGHLIGHT.to_string())];
            items.extend(categories.iter().map(|k| (Some(k.clone()), k.clone())));
            let shown_h = spec.highlight.clone().unwrap_or_else(|| words::NO_HIGHLIGHT.to_string());
            if let Some(h) = select(ui, "vis_highlight", r, &shown_h, &items, &spec.highlight, theme::VIS_FORM_TEXT, theme::VIS_FORM_SELECT_PAD, None, m) {
                acts.push(VisAct::Inspector(InsAct::Highlight(h)));
            }
            rects.push((words::HIGHLIGHT.to_string(), r));
            ui.add_space(theme::VIS_FORM_GAP);
            // the colours
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().min.y, theme::line(c.border));
            ui.add_space(theme::VIS_FORM_LABEL_GAP * 2.0 + 1.0);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, line_h(theme::VIS_FORM_LABEL)), egui::Sense::hover());
            let lg = caps(ui, words::COLOURS, theme::VIS_FORM_LABEL, c.muted);
            ui.painter().galley(r.min, lg, c.muted);
            let rg = galley(ui, words::RESET, theme::VIS_FORM_LABEL, theme::family_medium(), c.accent, None);
            let rr = egui::Rect::from_min_size(egui::pos2(r.right() - rg.size().x, r.top()), rg.size());
            ui.painter().galley(rr.min, rg, c.accent);
            if ui.interact(rr, ui.id().with("vis_reset_colours"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                acts.push(VisAct::Inspector(InsAct::ResetColours));
            }
            rects.push((words::RESET.to_string(), rr));
            ui.add_space(theme::VIS_COLOUR_GAP);
            // the names the chart colours (its series; a one-series chart's measure; a donut's slices) with the colour each has now
            let swatches: Vec<(String, egui::Color32)> = self
                .chart_tabs
                .get(&id)
                .map(|i| {
                    let names = micro_parquet::charts::colours::colour_names_of(&i.data);
                    micro_parquet::charts::colours::resolved(&spec.colour_map, &names).into_iter().map(|(n, col)| { let h = col.hex(m.dark); (n, egui::Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)) }).collect()
                })
                .unwrap_or_default();
            for (name, col) in swatches {
                let row_h = theme::VIS_SWATCH.y + 2.0 * theme::VIS_COLOUR_PAD + 2.0;
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, row_h), egui::Sense::hover());
                ui.painter().rect(r, egui::Rounding::same(theme::VIS_CARD_IN_RADIUS), c.elevated, theme::line(c.border));
                let ng = galley(ui, &name, theme::VIS_COLOUR_TEXT, egui::FontFamily::Proportional, c.text, Some(r.width() * 0.55));
                ui.painter().galley(egui::pos2(r.left() + theme::VIS_COLOUR_PAD + 1.0, r.center().y - ng.size().y * 0.5), ng, c.text);
                let sw = egui::Rect::from_min_size(egui::pos2(r.right() - theme::VIS_COLOUR_PAD - 1.0 - theme::VIS_SWATCH.x, r.center().y - theme::VIS_SWATCH.y * 0.5), theme::VIS_SWATCH);
                ui.painter().rect_filled(sw, egui::Rounding::same(theme::PIV_CHIP_RADIUS), col);
                let hex = format!("#{:02X}{:02X}{:02X}", col.r(), col.g(), col.b());
                let hg = galley(ui, &hex, theme::VIS_COLOUR_HEX, mono(), c.muted, None);
                ui.painter().galley(egui::pos2(sw.left() - theme::VIS_COLOUR_GAP * 1.2 - hg.size().x, r.center().y - hg.size().y * 0.5), hg, c.muted);
                if ui.interact(sw, ui.id().with(("vis_swatch", &name)), egui::Sense::click()).on_hover_text("Pick this colour").clicked() {
                    acts.push(VisAct::Inspector(InsAct::Colour(name.clone())));
                }
                rects.push((format!("Colour {name}"), sw));
                ui.add_space(theme::VIS_COLOUR_GAP);
            }
            let _ = words::STYLE;
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn visual_analytics(&mut self, ui: &mut egui::Ui, area: egui::Rect, m: &Mc, id: u64, spec: &ChartSpec, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        let why_lines = vis::analytics_reason(spec);
        let page = &mut self.shell6.visuals_page;
        let mut target_text = page.target_text.clone().filter(|(i, _)| *i == id).map(|(_, t)| t).unwrap_or_else(|| spec.target.as_ref().map(|t| format!("{}", t.value)).unwrap_or_else(|| "0".to_string()));
        let mut callout = page.callout_text.clone().filter(|(i, _)| *i == id).map(|(_, t)| t).unwrap_or_else(|| spec.annotations.first().map(|n| n.text.clone()).unwrap_or_default());
        let mut periods = page.periods_text.clone().filter(|(i, _)| *i == id).map(|(_, t)| t).unwrap_or_else(|| spec.forecast.as_ref().map(|f| f.horizon).unwrap_or(6).to_string());
        let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(theme::VIS_FORM_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
        sub.set_clip_rect(area.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("vis_analytics").auto_shrink([false, false]).show(&mut sub, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            ui.style_mut().override_font_id = Some(egui::FontId::proportional(theme::VIS_FORM_TEXT));
            let ref_on = spec.average_line || spec.target.is_some();
            let target = spec.target.is_some();
            analytics_card(ui, m, words::REF_LINE, rects, |ui| {
                let mut on = ref_on;
                if bold_check(ui, m, &mut on, words::REF_LINE, why_lines.filter(|_| !target)).changed() {
                    acts.push(VisAct::Inspector(InsAct::RefLine(on)));
                }
                if ref_on {
                    ui.add_space(theme::VIS_CARD_IN_GAP);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::VIS_RADIO_ROW_GAP;
                        if proto_choice(ui, m, &mut !target, words::AVERAGE, false, egui::FontId::proportional(theme::VIS_FORM_TEXT), why_lines).clicked() && target {
                            acts.push(VisAct::Inspector(InsAct::RefTarget(false)));
                        }
                        if proto_choice(ui, m, &mut target.clone(), words::TARGET, false, egui::FontId::proportional(theme::VIS_FORM_TEXT), None).clicked() && !target {
                            acts.push(VisAct::Inspector(InsAct::RefTarget(true)));
                        }
                    });
                    if target {
                        ui.add_space(theme::VIS_CARD_IN_GAP);
                        let r = ui.add(egui::TextEdit::singleline(&mut target_text).font(egui::FontId::new(theme::VIS_FORM_TEXT, egui::FontFamily::Monospace)).desired_width(f32::INFINITY));
                        if r.lost_focus() {
                            match target_text.replace(',', "").trim().parse::<f64>().ok() {
                                Some(v) => acts.push(VisAct::Inspector(InsAct::Target(v))),
                                None => acts.push(VisAct::Inspector(InsAct::Target(f64::NAN))),
                            }
                        }
                    }
                }
            });
            ui.add_space(theme::VIS_FORM_GAP);
            analytics_card(ui, m, words::TREND, rects, |ui| {
                let mut on = spec.trend;
                let why = why_lines.filter(|_| !spec.trend);
                if bold_check(ui, m, &mut on, words::TREND, why).changed() {
                    acts.push(VisAct::Inspector(InsAct::Trend(on)));
                }
            });
            ui.add_space(theme::VIS_FORM_GAP);
            analytics_card(ui, m, words::FORECAST, rects, |ui| {
                let mut on = spec.forecast.is_some();
                if bold_check(ui, m, &mut on, words::FORECAST, None).changed() {
                    acts.push(VisAct::Inspector(InsAct::Forecast(on)));
                }
                ui.add_space(theme::VIS_CARD_IN_GAP);
                ui.columns(2, |cols| {
                    cols[0].label(egui::RichText::new(words::PERIODS).size(theme::VIS_COLOUR_TEXT));
                    let r = cols[0].add(egui::TextEdit::singleline(&mut periods).font(egui::FontId::new(theme::VIS_COLOUR_TEXT, egui::FontFamily::Monospace)).desired_width(f32::INFINITY));
                    if r.lost_focus() {
                        acts.push(VisAct::Inspector(InsAct::Periods(periods.trim().parse::<usize>().unwrap_or(0))));
                    }
                    cols[1].label(egui::RichText::new(words::BANDS).size(theme::VIS_COLOUR_TEXT));
                    cols[1].add_enabled(false, egui::Button::new(egui::RichText::new(words::BANDS_BOTH).size(theme::VIS_COLOUR_TEXT))).on_disabled_hover_text("The forecast always draws its 80% and 95% bands.");
                });
                ui.add_space(theme::VIS_CARD_IN_GAP);
                let g = galley(ui, words::FORECAST_HINT, theme::VIS_HINT, egui::FontFamily::Proportional, c.muted, Some(ui.available_width()));
                let (r, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
                ui.painter().galley(r.min, g, c.muted);
            });
            ui.add_space(theme::VIS_FORM_GAP);
            analytics_card(ui, m, words::CALLOUT, rects, |ui| {
                let mut on = !spec.annotations.is_empty() || !callout.is_empty();
                if bold_check(ui, m, &mut on, words::CALLOUT, None).changed() {
                    acts.push(VisAct::Inspector(InsAct::Callout(on)));
                }
                if on {
                    ui.add_space(theme::VIS_CARD_IN_GAP);
                    let r = ui.add(egui::TextEdit::singleline(&mut callout).font(egui::FontId::proportional(theme::VIS_COLOUR_TEXT)).desired_width(f32::INFINITY));
                    if r.lost_focus() {
                        acts.push(VisAct::Inspector(InsAct::CalloutText(callout.clone())));
                    }
                }
            });
        });
        let page = &mut self.shell6.visuals_page;
        page.target_text = Some((id, target_text));
        page.callout_text = Some((id, callout));
        page.periods_text = Some((id, periods));
    }

    pub(crate) fn apply_visual_inspector_act(&mut self, ctx: &egui::Context, id: u64, act: InsAct) {
        let src = self.chart_tabs.get(&id).and_then(|i| i.source_tab);
        match act {
            InsAct::Tab(t) => self.shell6.visuals_page.tab = t,
            InsAct::ToggleTree => self.shell6.visuals_page.tree_folded = !self.shell6.visuals_page.tree_folded,
            InsAct::Table => self.activate_panel6(micro_parquet::shell6::Panel6::Pivots),
            InsAct::MoreCharts => {
                self.open_chart_gallery();
                self.shell6.visuals_page.gallery_for = Some(id);
            }
            InsAct::Colour(name) => self.open_colour_picker(crate::ui::colour_picker::PickTarget::ChartTab(id), &name),
            InsAct::AddX(name) => self.visual_edit(id, format!("Add {name} to the X axis"), |s| Ok(vis::add_x(s, DrillLevel::column(&name)))),
            InsAct::RemoveX(i) => self.visual_edit(id, "Take a field off the X axis", |s| vis::remove_x(s, i).map(|_| true)),
            InsAct::SetY(slot, name) => {
                let m = match self.visual_measure(src, &name) {
                    Ok(m) => m,
                    Err(e) => {
                        self.status_message = e;
                        return;
                    }
                };
                let what = if slot == 0 { "Left" } else { "Right" };
                self.visual_edit(id, format!("{what} Y: {name}"), |s| vis::set_value(s, slot, m).map(|_| true));
            }
            InsAct::ClearRight => self.visual_edit(id, "Clear the Right Y axis", |s| {
                vis::clear_right(s);
                Ok(true)
            }),
            InsAct::Agg(slot, agg) => {
                let col = self.visual_spec(id).and_then(|s| vis::value_of(&s, slot)).and_then(|m| m.column);
                let weight = col.as_deref().and_then(|c| self.visual_weight(src, c));
                self.visual_edit(id, format!("{} of the {} value", vis::agg_word(agg), if slot == 0 { "left" } else { "right" }), |s| vis::set_agg(s, slot, agg, weight).map(|_| true));
            }
            InsAct::Type(t) => {
                // a combo with no right value takes the first rate column, weighted by the balance (the prototype binds Rate_Pct)
                let y2 = self.visual_default_right(src);
                self.visual_edit(id, format!("Chart type {}", t.label()), |s| vis::set_type(s, t, y2).map(|_| true));
            }
            InsAct::Scale(sc) => self.visual_edit(id, format!("Display units {}", sc.label()), |s| {
                s.scale = sc;
                Ok(true)
            }),
            InsAct::Labels(on) => self.visual_edit(id, if on { "Show data labels" } else { "Hide data labels" }, |s| {
                s.labels.mode = if on { LabelMode::All } else { LabelMode::None }; // v6 V2: every value, as the prototype
                Ok(true)
            }),
            InsAct::Highlight(h) => self.visual_edit(id, "Highlight a category", |s| {
                s.highlight = h;
                Ok(true)
            }),
            InsAct::ResetColours => self.visual_edit(id, "Reset the colours", |s| {
                s.colour_map.custom.clear();
                Ok(true)
            }),
            InsAct::RefLine(on) => self.visual_edit(id, if on { "Add the average line" } else { "Remove the reference line" }, |s| {
                s.average_line = on;
                if !on {
                    s.target = None;
                }
                Ok(true)
            }),
            InsAct::RefTarget(t) => self.visual_edit(id, if t { "Reference line: target" } else { "Reference line: average" }, |s| {
                s.average_line = !t;
                s.target = if t { Some(ChartTarget { show_bands: false, ..Default::default() }) } else { None };
                Ok(true)
            }),
            InsAct::Target(v) => {
                self.shell6.visuals_page.target_text = None;
                self.visual_edit(id, "Set the target", |s| {
                    if !v.is_finite() {
                        return Err("The target must be a number, such as 350000000.".to_string());
                    }
                    let t = s.target.get_or_insert_with(|| ChartTarget { show_bands: false, ..Default::default() });
                    t.value = v;
                    Ok(true)
                });
            }
            InsAct::Trend(on) => self.visual_edit(id, if on { "Add the trend line" } else { "Remove the trend line" }, |s| {
                s.trend = on;
                Ok(true)
            }),
            InsAct::Forecast(on) => self.visual_edit(id, if on { "Add a forecast" } else { "Remove the forecast" }, |s| {
                s.forecast = on.then(|| micro_parquet::forecast_chart::ForecastSpec { model: micro_parquet::forecast_chart::ModelPick::Arima, ..Default::default() });
                Ok(true)
            }),
            InsAct::Periods(n) => {
                self.shell6.visuals_page.periods_text = None;
                self.visual_edit(id, format!("Forecast {n} periods ahead"), |s| {
                    if !(3..=12).contains(&n) {
                        return Err("Periods ahead must be a whole number from 3 to 12.".to_string());
                    }
                    let f = s.forecast.get_or_insert_with(|| micro_parquet::forecast_chart::ForecastSpec { model: micro_parquet::forecast_chart::ModelPick::Arima, ..Default::default() });
                    f.horizon = n;
                    Ok(true)
                });
            }
            InsAct::Callout(on) => {
                if !on {
                    self.shell6.visuals_page.callout_text = Some((id, String::new()));
                    self.visual_edit(id, "Remove the callout", |s| {
                        s.annotations.clear();
                        Ok(true)
                    });
                } else {
                    self.shell6.visuals_page.callout_text = Some((id, " ".to_string()));
                }
            }
            InsAct::CalloutText(text) => {
                let cat = self.chart_tabs.get(&id).and_then(|i| vis::callout_category(&i.data));
                self.shell6.visuals_page.callout_text = None;
                self.visual_edit(id, "Edit the callout", |s| {
                    vis::set_callout(s, cat, &text);
                    Ok(true)
                });
            }
        }
        let _ = ctx;
    }

    /// The balance column a rate of tab `src` is weighted by (the owner's rule), if the table has one.
    fn visual_weight(&mut self, src: Option<u64>, col: &str) -> Option<String> {
        let src = src?;
        let fields = self.visual_fields_of(src);
        let numeric: Vec<String> = fields.iter().filter(|(_, k)| *k == FieldKind::Number).map(|(n, _)| n.clone()).collect();
        let tab = self.tabs.iter().find(|t| t.id == src)?;
        let roles = micro_parquet::treat_as::Roles::of_source(&tab.source);
        micro_parquet::measures::rate_weight_column(&numeric, tab.control_col.as_deref(), col, &roles)
    }

    /// How `col` of tab `src` goes on a value axis: a rate weighted by the balance, anything else summed; a text column is refused.
    fn visual_measure(&mut self, src: Option<u64>, col: &str) -> Result<micro_parquet::charts::spec::MeasureSpec, String> {
        let Some(s) = src else { return Err("This visual's source tab is not open.".to_string()) };
        let fields = self.visual_fields_of(s);
        if !fields.iter().any(|(n, k)| n == col && *k == FieldKind::Number) {
            return Err(format!("'{col}' is not a number, so it can't be a Y value. Put it on the X axis instead."));
        }
        let rate = self.tabs.iter().find(|t| t.id == s).is_some_and(|t| micro_parquet::treat_as::Roles::of_source(&t.source).is_rate(col));
        let weight = self.visual_weight(src, col);
        vis::measure_for(col, rate, weight)
    }

    /// The first rate column of tab `src`, as a combo's line; `None` when the table has none.
    fn visual_default_right(&mut self, src: Option<u64>) -> Option<micro_parquet::charts::spec::MeasureSpec> {
        let s = src?;
        let fields = self.visual_fields_of(s);
        let roles = self.tabs.iter().find(|t| t.id == s).map(|t| micro_parquet::treat_as::Roles::of_source(&t.source))?;
        let rate = fields.iter().find(|(n, k)| *k == FieldKind::Number && roles.is_rate(n)).map(|(n, _)| n.clone())?;
        self.visual_measure(src, &rate).ok()
    }
}

/// An even pv-seg switch across `rect` (the inspector's `grid grid-cols-3`). Returns the button clicked.
fn seg_even(ui: &mut egui::Ui, id: &str, rect: egui::Rect, items: &[(&str, bool)], c: &super::ShellColours) -> Option<usize> {
    ui.painter().rect(rect, theme::SHELL_SEG_RADIUS, c.elevated, theme::line(c.border));
    let inner = rect.shrink(1.0 + theme::SHELL_SEG_PAD);
    let n = items.len().max(1) as f32;
    let bw = (inner.width() - theme::SHELL_SEG_GAP * (n - 1.0)) / n;
    let mut picked = None;
    for (i, (label, on)) in items.iter().enumerate() {
        let r = egui::Rect::from_min_size(egui::pos2(inner.left() + i as f32 * (bw + theme::SHELL_SEG_GAP), inner.top()), egui::vec2(bw, inner.height()));
        let resp = ui.interact(r, egui::Id::new((id, i)), egui::Sense::click());
        if *on {
            ui.painter().add(egui::epaint::Shadow { offset: egui::vec2(0.0, 1.0), blur: 2.0, spread: 0.0, color: c.shadow }.as_shape(r, theme::SHELL_SEG_BTN_RADIUS));
            ui.painter().rect_filled(r, theme::SHELL_SEG_BTN_RADIUS, c.surface);
        }
        let colour = if *on || resp.hovered() { c.text } else { c.text2 };
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *label, egui::FontId::new(theme::TEXT_SHELL_BTN, theme::family_medium()), colour);
        if resp.clicked() && !*on {
            picked = Some(i);
        }
    }
    picked
}

/// The chips of the X well ("1. Region ×"), wrapping; returns the one whose × was clicked.
fn chip_row(ui: &mut egui::Ui, m: &Mc, items: &[String], numbered: bool, removable: bool) -> Option<usize> {
    let c = &m.c;
    let w = ui.available_width();
    let h = line_h(theme::VIS_CHIP_TEXT) + 2.0 * theme::VIS_CHIP_PAD.y;
    let mut x = 0.0;
    let mut y = 0.0;
    let origin = ui.cursor().min;
    let mut removed = None;
    let mut placed: Vec<(usize, egui::Rect)> = Vec::new();
    let mut sizes = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let num = galley(ui, &format!("{}.", i + 1), theme::VIS_CHIP_NUM, theme::family_medium(), c.text.gamma_multiply(0.6), None);
        let name = galley(ui, it, theme::VIS_CHIP_TEXT, theme::family_medium(), c.text, Some(w * 0.8));
        let xg = galley(ui, "\u{d7}", theme::VIS_CHIP_X, theme::family_medium(), c.text, None);
        let cw = 2.0 * theme::VIS_CHIP_PAD.x + if numbered { num.size().x + theme::VIS_CHIP_GAP } else { 0.0 } + name.size().x + if removable { theme::VIS_CHIP_GAP + xg.size().x } else { 0.0 };
        if x > 0.0 && x + cw > w {
            x = 0.0;
            y += h + theme::VIS_CHIP_GAP;
        }
        let r = egui::Rect::from_min_size(origin + egui::vec2(x, y), egui::vec2(cw, h));
        x += cw + theme::VIS_CHIP_GAP;
        placed.push((i, r));
        sizes.push((num, name, xg));
    }
    let total_h = if items.is_empty() { h } else { y + h };
    ui.allocate_exact_size(egui::vec2(w, total_h), egui::Sense::hover());
    for ((i, r), (num, name, xg)) in placed.into_iter().zip(sizes) {
        ui.painter().rect_filled(r, egui::Rounding::same(theme::VIS_CHIP_RADIUS), c.accent_soft);
        let mut tx = r.left() + theme::VIS_CHIP_PAD.x;
        if numbered {
            let col = c.text.gamma_multiply(0.6);
            ui.painter().galley(egui::pos2(tx, r.center().y - num.size().y * 0.5), num.clone(), col);
            tx += num.size().x + theme::VIS_CHIP_GAP;
        }
        ui.painter().galley(egui::pos2(tx, r.center().y - name.size().y * 0.5), name.clone(), c.text);
        tx += name.size().x + theme::VIS_CHIP_GAP;
        if removable {
            let xr = egui::Rect::from_min_size(egui::pos2(tx, r.center().y - xg.size().y * 0.5), xg.size());
            let resp = ui.interact(xr.expand(2.0), ui.id().with(("vis_chip_x", i)), egui::Sense::click());
            let ink = if resp.hovered() { m.bad } else { c.text };
            ui.painter().text(xr.center(), egui::Align2::CENTER_CENTER, "\u{d7}", egui::FontId::new(theme::VIS_CHIP_X, theme::family_medium()), ink);
            if resp.on_hover_text("Take this field off the X axis").clicked() {
                removed = Some(i);
            }
        }
    }
    removed
}

/// A value well's line: the field chip on the left and its aggregation select on the right. Returns the aggregation picked.
fn value_line(ui: &mut egui::Ui, m: &Mc, id: &str, value: Option<&micro_parquet::charts::spec::MeasureSpec>, slot: usize) -> Option<ChartAgg> {
    let c = &m.c;
    let w = ui.available_width();
    let sel_h = line_h(theme::VIS_SELECT_TEXT) + 2.0 * theme::VIS_WELL_SELECT_PAD.y + 2.0;
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, sel_h), egui::Sense::hover());
    let name = value.and_then(|v| v.column.clone()).unwrap_or_else(|| "Rows".to_string());
    let g = galley(ui, &name, theme::VIS_CHIP_TEXT, theme::family_medium(), c.text, Some(w * 0.55));
    let chip = egui::Rect::from_min_size(egui::pos2(r.left(), r.center().y - (g.size().y + 2.0 * theme::VIS_CHIP_PAD.y) * 0.5), egui::vec2(g.size().x + 2.0 * theme::VIS_CHIP_PAD.x * 1.33, g.size().y + 2.0 * theme::VIS_CHIP_PAD.y));
    ui.painter().rect_filled(chip, egui::Rounding::same(theme::VIS_CHIP_RADIUS), c.accent_soft);
    ui.painter().galley(egui::pos2(chip.left() + theme::VIS_CHIP_PAD.x * 1.33, chip.center().y - g.size().y * 0.5), g, c.text);
    let choices = vis::agg_choices(slot);
    let agg = value.map(|v| v.agg).unwrap_or(ChartAgg::Count);
    let shown = vis::agg_word(agg);
    let widest = choices.iter().map(|(_, l)| galley(ui, l, theme::VIS_SELECT_TEXT, egui::FontFamily::Proportional, c.text, None).size().x).fold(0.0, f32::max);
    let sw = widest + 2.0 * theme::VIS_WELL_SELECT_PAD.x + theme::VIS_SELECT_ARROW_W + 2.0;
    let sr = egui::Rect::from_min_size(egui::pos2(r.right() - sw, r.top()), egui::vec2(sw, sel_h));
    let items: Vec<(ChartAgg, String)> = choices.iter().map(|(a, l)| (*a, l.to_string())).collect();
    let off = if value.is_none() { Some("Bind a field first") } else { None };
    select(ui, id, sr, shown, &items, &agg, theme::VIS_SELECT_TEXT, theme::VIS_WELL_SELECT_PAD, off, m)
}

/// `block text-[10.5px] font-semibold uppercase mb-1`.
fn form_label(ui: &mut egui::Ui, text: &str, c: &super::ShellColours) {
    let g = caps(ui, text, theme::VIS_FORM_LABEL, c.muted);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), g.size().y), egui::Sense::hover());
    ui.painter().galley(r.min, g, c.muted);
    ui.add_space(theme::VIS_FORM_LABEL_GAP);
}

/// An Analytics card: `p-3 rounded-lg pv-elevated border`.
fn analytics_card(ui: &mut egui::Ui, m: &Mc, name: &str, rects: &mut Vec<(String, egui::Rect)>, body: impl FnOnce(&mut egui::Ui)) {
    let c = &m.c;
    let r = egui::Frame::none()
        .fill(c.elevated)
        .stroke(theme::line(c.border))
        .rounding(egui::Rounding::same(theme::VIS_CARD_IN_RADIUS))
        .inner_margin(egui::Margin::same(theme::VIS_CARD_IN_PAD))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        })
        .response;
    rects.push((name.to_string(), r.rect));
}

/// A checkbox with a semibold label (`font-semibold` on the Analytics cards).
fn bold_check(ui: &mut egui::Ui, m: &Mc, on: &mut bool, label: &str, why: Option<&str>) -> egui::Response {
    proto_choice(ui, m, on, label, true, egui::FontId::new(theme::VIS_FORM_TEXT, theme::family_semibold()), why)
}

/// The prototype's checkbox (`input[type="checkbox"]`: 14 px, 3 px corners, 1.5 px border-strong, accent fill and a white tick
/// when on) or radio (`input[type="radio"]`: 14 px ring, accent ring and 7 px dot when on), with its label beside it
/// in `font`. Returns a changed response when clicked.
pub(crate) fn proto_choice(ui: &mut egui::Ui, m: &Mc, on: &mut bool, label: &str, check: bool, font: egui::FontId, why: Option<&str>) -> egui::Response {
    let c = &m.c;
    let (size, family) = (font.size, font.family);
    let g = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::new(size, family), c.text);
    let gap = if check { theme::VIS_CHECK_GAP } else { theme::VIS_RADIO_GAP };
    let h = g.size().y.max(theme::VIS_CHECK);
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(theme::VIS_CHECK + gap + g.size().x, h), if why.is_none() { egui::Sense::click() } else { egui::Sense::hover() });
    let bx = egui::Rect::from_center_size(egui::pos2(rect.left() + theme::VIS_CHECK / 2.0, rect.center().y), egui::vec2(theme::VIS_CHECK, theme::VIS_CHECK));
    let p = ui.painter();
    let dim = |col: egui::Color32| if why.is_some() { col.gamma_multiply(theme::VIS_WELL_DIM) } else { col };
    if check {
        if *on {
            p.rect_filled(bx, theme::VIS_CHECK_RADIUS, dim(c.accent));
            // the tick: 8 x 5 px, 1.8 px, white (dark: the accent's ink)
            let ink = dim(m.on_brand);
            let (a, b, d) = (egui::pos2(bx.center().x - 3.5, bx.center().y), egui::pos2(bx.center().x - 1.0, bx.center().y + 2.5), egui::pos2(bx.center().x + 3.5, bx.center().y - 2.5));
            p.line_segment([a, b], egui::Stroke::new(theme::VIS_CHECK_TICK, ink));
            p.line_segment([b, d], egui::Stroke::new(theme::VIS_CHECK_TICK, ink));
        } else {
            p.rect(bx.shrink(theme::VIS_CHECK_BORDER / 2.0), theme::VIS_CHECK_RADIUS, c.surface, egui::Stroke::new(theme::VIS_CHECK_BORDER, dim(c.border_strong)));
        }
    } else {
        p.circle(bx.center(), theme::VIS_CHECK / 2.0 - theme::VIS_CHECK_BORDER / 2.0, c.surface, egui::Stroke::new(theme::VIS_CHECK_BORDER, dim(if *on { c.accent } else { c.border_strong })));
        if *on {
            p.circle_filled(bx.center(), theme::VIS_RADIO_DOT / 2.0, dim(c.accent));
        }
    }
    p.galley(egui::pos2(bx.right() + gap, rect.center().y - g.size().y / 2.0), g, dim(c.text));
    if resp.clicked() {
        *on = if check { !*on } else { true };
        resp.mark_changed();
    }
    match why {
        Some(w) => resp.on_hover_text(w),
        None => resp.on_hover_cursor(egui::CursorIcon::PointingHand),
    }
}
