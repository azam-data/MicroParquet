//! v6 V1: the Visuals page's inspector (`renderVisualsInspector`): Build (the source table's fields with the X, Y1 and Y2 buttons
//! that show on hover, the chart types, the X hierarchy and the left and right values), Format (display units, data labels, the
//! highlighted category, the colours) and Analytics (the reference line, the trend, the forecast and the callout).
//!
//! Every change is a rule of `charts::visual` (or a field of the chart) applied through `visual_edit`, the one change path.

use super::field_list::{self, Dragged};
use super::visuals_filters::{funnel, words as fw};
use crate::ui::chart_filters::FieldKey;
use super::model::{caps, galley, line_h, Mc};
use super::visuals::{select, VisAct};
use crate::ui::emoji;
use crate::ui::prelude::*;
use micro_parquet::charts::spec::{ChartAgg, ChartScale, ChartSpec, ChartTarget, DrillLevel, LabelMode};
use micro_parquet::charts::visual::{self as vis, VisualType};
use micro_parquet::dates::DateFieldRef;
use micro_parquet::forecast_chart::ForecastBands;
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
    /// The design on show (by its id among the project's charts), in place of a visual.
    pub design: Option<String>,
    /// The design being renamed in its tab, and what is typed.
    pub design_name: Option<(String, String)>,
    pub tab: InspectorTab,
    pub tree_folded: bool,
    /// The date columns whose parts are open and the linked tables that are folded, by name (as on the Pivots page).
    pub expanded: std::collections::HashSet<String>,
    /// What is typed in the field search.
    pub search: String,
    /// The fields of a visual's source table: (source tab id, pipeline hash, fields).
    pub fields: Option<(u64, u64, Vec<(String, FieldKind)>)>,
    /// "↓": a click on a bar drills down (off: only the right-click menu does, as the prototype starts).
    pub click_drill: bool,
    /// The visuals in windows of their own.
    pub popped: Vec<u64>,
    /// The notes last written under a visual.
    pub notes: String,
    /// The visual the gallery's card goes to ("More charts…").
    pub gallery_for: Option<u64>,
    /// The boxes being typed in: (visual id, text).
    pub target_text: Option<(u64, String)>,
    pub callout_text: Option<(u64, String)>,
    pub periods_text: Option<(u64, String)>,
    /// The filter box that is open.
    pub filter: Option<super::visuals_filters::FilterPop>,
    /// Where the control that opened it stood.
    pub filter_y: Option<f32>,
    /// How many filters the visual on show had in the last frame: (its tab id, how many).
    pub filters_seen: Option<(u64, usize)>,
}

/// What the inspector asks for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum InsAct {
    Tab(InspectorTab),
    ToggleTree,
    /// Opens a date's parts, or folds a linked table.
    ToggleGroup(String),
    AddX(String),
    /// A part of a date column ("Open Date \u{b7} Month-Year").
    AddXDate(DateFieldRef),
    SetY(usize, String),
    RemoveX(usize),
    ClearLeft,
    ClearRight,
    Agg(usize, ChartAgg),
    Type(VisualType),
    Table,
    MoreCharts,
    Scale(ChartScale),
    Labels(bool),
    /// The Filters box: "+ Add" (the list of fields), a field's filter (its funnel, or a field dropped on the box), a chip, its ×.
    FilterAdd,
    FilterOn(FieldKey, String),
    FilterOpen(usize),
    FilterRemove(usize),
    /// The order box of an X field: its name, and the chip it stands beside.
    OrderOn(String, String),
    Highlight(Option<String>),
    Colour(String),
    ResetColours,
    /// v6 Q3: the Style Preset.
    Preset(micro_parquet::charts::spec::StylePreset),
    /// v6 Q3: a setting of the Format tab's "More options" (the old chart builder's): the label of the change and the chart as it
    /// is to be.
    Set(String, Box<ChartSpec>),
    /// A plain message for a value the box could not take (nothing changes).
    Refuse(String),
    RefLine(bool),
    RefTarget(bool),
    Target(f64),
    Trend(bool),
    Forecast(bool),
    Periods(usize),
    Bands(ForecastBands),
    Callout(bool),
    CalloutText(String),
}

/// The words of the inspector (the prototype's).
pub(crate) mod words {
    pub const TREE_HEAD: &str = "Data Sources (Hover \u{2192} X Y1 Y2)";
    pub const TREE_HINT: &str = "Click / Drag";
    pub const CHART_TYPE: &str = "Chart Type (Charts Only)";
    pub const TABLE: &str = "Table";
    pub const TABLE_TIP: &str = "Table visual: a pivot shown as a formatted table (opens the Pivots page)";
    pub const MORE: &str = "More charts\u{2026}";
    pub const MORE_TIP: &str = "Ready-made designs, whole pages, every other chart and the recipes";
    pub const X_WELL: &str = "X-Axis / Drill Hierarchy";
    pub const LEFT_WELL: &str = "Left Y-Axis (Primary Values)";
    pub const RIGHT_WELL: &str = "Right Y-Axis (Combo Line)";
    /// The right well of a Bullet: its target.
    pub const TARGET_WELL: &str = "Target (Bullet Tick)";
    pub const DROP_TARGET: &str = "Drop number or click Y2\u{2026}";
    pub const DROP_X: &str = "Drop field or click X\u{2026}";
    pub const DROP_LEFT: &str = "Drop number or click Y1\u{2026}";
    pub const DROP_RIGHT: &str = "Drop number or click Y2\u{2026}";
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
    pub const BANDS_OFF: &str = "Tick Forecast first.";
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
pub(super) const UNITS: [(ChartScale, &str); 6] = [(ChartScale::Follow, "Auto"), (ChartScale::Thousand, "K"), (ChartScale::Lakh, "L"), (ChartScale::Million, "M"), (ChartScale::Crore, "Cr"), (ChartScale::Billion, "B")];

impl MicroParquetApp {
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
        let title_w = t.size().x;
        ui.painter().galley(egui::pos2(head.left() + theme::VIS_TREE_HEAD_PAD.x, head.center().y - t.size().y * 0.5), t, c.muted);
        let h = caps(ui, words::TREE_HINT, theme::VIS_TREE_HEAD, c.muted);
        // a panel dragged narrow has no room for both
        if title_w + h.size().x + 3.0 * theme::VIS_TREE_HEAD_PAD.x <= head.width() {
            ui.painter().galley(egui::pos2(head.right() - theme::VIS_TREE_HEAD_PAD.x - h.size().x, head.center().y - h.size().y * 0.5), h, c.muted);
        }
        ui.painter().hline(head.x_range(), head.bottom() - 0.5, theme::line(c.border));
        ui.painter().hline(tree.x_range(), tree.bottom() - 0.5, theme::line(c.border));
        let search = egui::Rect::from_min_size(egui::pos2(tree.left(), head.bottom()), egui::vec2(tree.width(), field_list::search_h()));
        let sr = field_list::search_box(ui, m, search, "vis", &mut self.shell6.visuals_page.search);
        rects.push((field_list::words::SEARCH.to_string(), sr));
        let list = egui::Rect::from_min_max(egui::pos2(tree.left(), search.bottom()), egui::pos2(tree.right(), tree.bottom() - 1.0));
        rects.push(("Data sources".to_string(), list));
        let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(list.shrink(theme::VIS_TREE_LIST_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
        sub.set_clip_rect(list.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("vis_fields").auto_shrink([false, false]).show(&mut sub, |ui| self.visual_field_tree(ui, m, src, &table, &fields, acts, rects));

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
                    let resp = ui.interact(b, ui.scope_id().with(("vis_type", t.label())), egui::Sense::click());
                    let (fill, stroke) = if on { (c.accent_soft, c.accent) } else if resp.hovered() && why.is_none() { (c.surface, c.border_strong) } else { (c.surface, c.border) };
                    ui.painter().rect(b, egui::epaint::CornerRadiusF32::same(theme::VIS_TYPE_RADIUS), fill, theme::line(stroke), egui::StrokeKind::Middle);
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
            for (i, (text, act, tip)) in [(format!("{} {}", theme::ph::TABLE, words::TABLE), InsAct::Table, words::TABLE_TIP), (words::MORE.to_string(), InsAct::MoreCharts, words::MORE_TIP)].into_iter().enumerate() {
                let b = egui::Rect::from_min_size(egui::pos2(r.left() + i as f32 * (hw + theme::VIS_TYPE_GAP), r.top()), egui::vec2(hw, bh));
                let resp = ui.interact(b, ui.scope_id().with(("vis_more", i)), egui::Sense::click());
                let accent = i == 1;
                let stroke = if accent { c.accent } else if resp.hovered() { c.border_strong } else { c.border };
                ui.painter().rect(b, egui::epaint::CornerRadiusF32::same(theme::VIS_TYPE_RADIUS), c.surface, theme::line(stroke), egui::StrokeKind::Middle);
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
            let levels = vis::x_levels(spec);
            let chips: Vec<(String, bool)> = levels.iter().map(|l| (l.short().to_string(), is_filtered(spec, &FieldKey::of_field(&l.name, &l.part, &l.model)))).collect();
            let dropped = self.visual_well(ui, m, words::X_WELL, true, |ui, m, rects| {
                if chips.is_empty() {
                    return empty_well(ui, m, words::DROP_X);
                }
                match chip_row(ui, m, &chips, order_descends(spec), rects) {
                    Some(ChipAct::Remove(i)) => acts.push(VisAct::Inspector(InsAct::RemoveX(i))),
                    Some(ChipAct::Filter(i)) => {
                        if let Some(l) = levels.get(i) {
                            acts.push(VisAct::Inspector(InsAct::FilterOn(FieldKey::of_field(&l.name, &l.part, &l.model), format!("{} {}", fw::FUNNEL, l.short()))));
                        }
                    }
                    Some(ChipAct::Order(i)) => {
                        if let Some(l) = levels.get(i) {
                            acts.push(VisAct::Inspector(InsAct::OrderOn(l.name.clone(), format!("Order of {}", l.short()))));
                        }
                    }
                    None => {}
                }
            }, None, rects);
            match dropped {
                Some(Dragged::Field(f)) => acts.push(VisAct::Inspector(InsAct::AddX(f))),
                Some(Dragged::Date(f)) => acts.push(VisAct::Inspector(InsAct::AddXDate(f))),
                _ => {}
            }
            ui.add_space(theme::VIS_BUILD_GAP);
            // the left value
            let left = vis::value_of(spec, 0);
            let dropped = self.visual_well(ui, m, words::LEFT_WELL, true, |ui, m, rects| {
                if left.is_none() {
                    return empty_well(ui, m, words::DROP_LEFT);
                }
                let mut cleared = false;
                let mut filter = false;
                if let Some(a) = value_line(ui, m, "vis_left", spec, 0, Some(&mut cleared), &mut filter, rects) {
                    acts.push(VisAct::Inspector(InsAct::Agg(0, a)));
                }
                acts.extend(value_filter(spec, 0).filter(|_| filter));
                if cleared {
                    acts.push(VisAct::Inspector(InsAct::ClearLeft));
                }
            }, None, rects);
            acts.extend(dropped_value(0, dropped));
            ui.add_space(theme::VIS_BUILD_GAP);
            // the right value: live on a combo (its line) and on a bullet (its target)
            let bullet = vis::is_bullet(spec);
            let combo = vis::is_combo(spec) || bullet;
            let right = vis::value_of(spec, 1);
            let clear = right.is_some();
            let mut cleared = false;
            let dropped = self.visual_well(ui, m, if bullet { words::TARGET_WELL } else { words::RIGHT_WELL }, combo, |ui, m, rects| match right.as_ref() {
                Some(_) => {
                    let mut filter = false;
                    if let Some(a) = value_line(ui, m, "vis_right", spec, 1, None, &mut filter, rects) {
                        acts.push(VisAct::Inspector(InsAct::Agg(1, a)));
                    }
                    acts.extend(value_filter(spec, 1).filter(|_| filter));
                }
                None if bullet => empty_well(ui, m, words::DROP_TARGET),
                None if combo => empty_well(ui, m, words::DROP_RIGHT),
                None => {
                    let g = galley(ui, words::ONLY_COMBO, theme::VIS_HINT, theme::family_medium(), m.c.muted, Some(ui.available_width()));
                    let (r, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
                    ui.painter().galley(r.min, g, m.c.muted);
                }
            }, if clear { Some((words::CLEAR, &mut cleared)) } else { None }, rects);
            if cleared {
                acts.push(VisAct::Inspector(InsAct::ClearRight));
            }
            acts.extend(dropped_value(1, dropped));
            ui.add_space(theme::VIS_BUILD_GAP);
            self.visual_filters_well(ui, m, spec, acts, rects);
        });
        field_list::drag_label(ui.ctx(), m);
    }

    /// One well: `p-2 rounded-lg border` with its caps label (and a word to press at the right, "Clear" or "+ Add", when `action` is given); `live` false draws it at
    /// 70% (the Right Y well of a chart that is not a combo). Returns the field dropped on it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn visual_well(&mut self, ui: &mut egui::Ui, m: &Mc, label: &str, live: bool, body: impl FnOnce(&mut egui::Ui, &Mc, &mut Vec<(String, egui::Rect)>), action: Option<(&str, &mut bool)>, rects: &mut Vec<(String, egui::Rect)>) -> Option<Dragged> {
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
        let accent = live && (label == words::RIGHT_WELL || label == words::TARGET_WELL);
        let lab_col = if accent { c.accent } else { c.muted };
        let lg = caps(&child, label, theme::VIS_LABEL, lab_col);
        let (lr, _) = child.allocate_exact_size(egui::vec2(inner_w, lg.size().y), egui::Sense::hover());
        child.painter().galley(lr.min, lg, lab_col);
        if let Some((word, flag)) = action {
            let adds = word != words::CLEAR;
            let g = galley(&child, word, theme::VIS_CHIP_X, theme::family_medium(), c.muted, None);
            let cr = egui::Rect::from_min_size(egui::pos2(lr.right() - g.size().x, lr.top()), g.size());
            let resp = child.interact(cr, child.scope_id().with(("vis_clear", label)), egui::Sense::click());
            let ink = if adds { c.accent } else if resp.hovered() { m.bad } else { c.muted };
            child.painter().galley(cr.min, galley(&child, word, theme::VIS_CHIP_X, theme::family_medium(), ink, None), ink);
            rects.push((format!("{label} {word}"), cr));
            if resp.clicked() {
                *flag = true;
            }
        }
        child.add_space(theme::VIS_WELL_LABEL_GAP);
        body(&mut child, m, rects);
        let bottom = child.min_rect().bottom() + theme::VIS_WELL_PAD + 1.0;
        let well = egui::Rect::from_min_max(top, egui::pos2(top.x + w, bottom));
        let stroke = if accent { c.accent } else { c.border };
        let fill = if live { c.surface } else { c.surface.gamma_multiply(theme::VIS_WELL_DIM) };
        ui.painter().set(bg_idx, egui::Shape::rect_filled(well, egui::epaint::CornerRadiusF32::same(theme::VIS_WELL_RADIUS), fill));
        ui.painter().rect_stroke(well, egui::epaint::CornerRadiusF32::same(theme::VIS_WELL_RADIUS), theme::line(stroke), egui::StrokeKind::Middle);
        ui.allocate_rect(egui::Rect::from_min_max(egui::pos2(top.x, ui.cursor().min.y), egui::pos2(top.x + w, bottom)), egui::Sense::hover());
        rects.push((label.to_string(), well));
        field_list::drop_on(ui, well, theme::VIS_WELL_RADIUS, m).map(|d| d.what)
    }

    #[allow(clippy::too_many_arguments)]
    fn visual_analytics(&mut self, ui: &mut egui::Ui, area: egui::Rect, m: &Mc, id: u64, spec: &ChartSpec, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        let why_lines = vis::reference_reason(spec);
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
                if bold_check(ui, m, &mut on, words::REF_LINE, why_lines.filter(|_| !ref_on)).changed() {
                    acts.push(VisAct::Inspector(InsAct::RefLine(on)));
                }
                if ref_on {
                    ui.add_space(theme::VIS_CARD_IN_GAP);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::VIS_RADIO_ROW_GAP;
                        if proto_choice(ui, m, &mut !target, words::AVERAGE, false, egui::FontId::proportional(theme::VIS_FORM_TEXT), why_lines).clicked() && target {
                            acts.push(VisAct::Inspector(InsAct::RefTarget(false)));
                        }
                        if proto_choice(ui, m, &mut target.clone(), words::TARGET, false, egui::FontId::proportional(theme::VIS_FORM_TEXT), why_lines).clicked() && !target {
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
                let why = vis::trend_reason(spec).filter(|_| !spec.trend);
                if bold_check(ui, m, &mut on, words::TREND, why).changed() {
                    acts.push(VisAct::Inspector(InsAct::Trend(on)));
                }
            });
            ui.add_space(theme::VIS_FORM_GAP);
            let mut bands_rect = egui::Rect::NOTHING;
            analytics_card(ui, m, words::FORECAST, rects, |ui| {
                let mut on = spec.forecast.is_some();
                if bold_check(ui, m, &mut on, words::FORECAST, vis::forecast_reason(spec).filter(|_| spec.forecast.is_none())).changed() {
                    acts.push(VisAct::Inspector(InsAct::Forecast(on)));
                }
                ui.add_space(theme::VIS_CARD_IN_GAP);
                ui.spacing_mut().item_spacing.x = theme::VIS_CARD_IN_GAP;
                ui.columns(2, |cols| {
                    cols[0].label(egui::RichText::new(words::PERIODS).size(theme::VIS_COLOUR_TEXT));
                    let r = cols[0].add(egui::TextEdit::singleline(&mut periods).font(egui::FontId::new(theme::VIS_COLOUR_TEXT, egui::FontFamily::Monospace)).desired_width(f32::INFINITY));
                    if r.lost_focus() {
                        acts.push(VisAct::Inspector(InsAct::Periods(periods.trim().parse::<usize>().unwrap_or(0))));
                    }
                    cols[1].label(egui::RichText::new(words::BANDS).size(theme::VIS_COLOUR_TEXT));
                    // the list of the bands, as tall as the box beside it
                    let now = spec.forecast.as_ref().map(|f| f.bands).unwrap_or_default();
                    let items: Vec<(ForecastBands, String)> = ForecastBands::ALL.iter().map(|b| (*b, b.label().to_string())).collect();
                    let (sr, _) = cols[1].allocate_exact_size(egui::vec2(cols[1].available_width(), r.rect.height()), egui::Sense::hover());
                    let off = spec.forecast.is_none().then_some(words::BANDS_OFF);
                    if let Some(b) = select(&mut cols[1], "vis_bands", sr, now.label(), &items, &now, theme::VIS_COLOUR_TEXT, theme::VIS_WELL_SELECT_PAD, off, m) {
                        acts.push(VisAct::Inspector(InsAct::Bands(b)));
                    }
                    bands_rect = sr;
                });
                ui.add_space(theme::VIS_CARD_IN_GAP);
                let g = galley(ui, words::FORECAST_HINT, theme::VIS_HINT, egui::FontFamily::Proportional, c.muted, Some(ui.available_width()));
                let (r, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
                ui.painter().galley(r.min, g, c.muted);
            });
            rects.push((words::BANDS.to_string(), bands_rect));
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
            InsAct::ToggleGroup(g) => {
                let open = &mut self.shell6.visuals_page.expanded;
                if !open.remove(&g) {
                    open.insert(g);
                }
            }
            InsAct::Table => self.activate_panel6(micro_parquet::shell6::Panel6::Pivots),
            InsAct::MoreCharts => {
                self.open_gallery(super::gallery::GalleryTab::Designs);
                self.shell6.visuals_page.gallery_for = Some(id);
            }
            InsAct::Colour(name) => self.open_colour_picker(crate::ui::colour_picker::PickTarget::ChartTab(id), &name),
            InsAct::AddX(name) => {
                let linked = match self.visual_linked_field(src, &name) {
                    Ok(l) => l,
                    Err(why) => {
                        self.status_message = why;
                        return;
                    }
                };
                let is_text = match &linked {
                    Some((_, k)) => *k == FieldKind::Text,
                    None => src.map(|s| self.visual_fields_of(s)).unwrap_or_default().iter().any(|(n, k)| *n == name && *k == FieldKind::Text),
                };
                // a linked column sorts as its own table declares (a Calendar's months in time)
                // and one of its own as its steps do (bins from the lowest edge, months in time)
                let order = match &linked {
                    Some((f, _)) => self.model_declared_order(f),
                    None => src.and_then(|s| self.tabs.iter().find(|t| t.id == s)).and_then(|t| micro_parquet::engine::column_orders(&t.steps).remove(&name)),
                };
                let level = linked.map(|(f, _)| DrillLevel::of_model(&f)).unwrap_or_else(|| DrillLevel::column(&name));
                self.visual_edit(id, format!("Add {name} to the X axis"), |s| {
                    if s.category.trim().is_empty() {
                        // the first field: labels go largest first, dates and numbers in their own order
                        vis::order_by_name(s, order.clone().unwrap_or_default(), false);
                        s.by_value = is_text && order.is_none();
                    }
                    if s.value_model_fields().iter().any(|f| f.name == name) {
                        return Err(format!("'{name}' is a value of this chart already. Take it off the Y axis first."));
                    }
                    Ok(vis::add_x(s, level))
                })
            }
            InsAct::AddXDate(f) => self.visual_edit(id, format!("Add {} to the X axis", f.name), |s| {
                if s.category.trim().is_empty() {
                    // the parts of a date go in time
                    vis::order_by_name(s, f.sort_order().unwrap_or_default(), false);
                    // and none of them is folded into "Other"
                    s.top_n = s.top_n.max(vis::FORECAST_MONTHS);
                }
                Ok(vis::add_x(s, DrillLevel::of_part(&f)))
            }),
            InsAct::ClearLeft => self.visual_edit(id, "Clear the Left Y axis", |s| {
                vis::clear_left(s);
                Ok(true)
            }),
            InsAct::RemoveX(i) => self.visual_edit(id, "Take a field off the X axis", |s| vis::remove_x(s, i).map(|_| true)),
            InsAct::SetY(slot, name) => {
                let (m, field) = match self.visual_measure(src, &name) {
                    Ok(m) => m,
                    Err(e) => {
                        self.status_message = e;
                        return;
                    }
                };
                let bullet = self.visual_spec(id).is_some_and(|s| vis::is_bullet(&s));
                let what = if slot == 0 { "Left Y" } else if bullet { "Target" } else { "Right Y" };
                self.visual_edit(id, format!("{what}: {name}"), |s| vis::set_value_from(s, slot, m, field).map(|_| true));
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
                // a chart with no value yet gets no field it was not given: its right axis waits too
                let blank = self.visual_spec(id).is_some_and(|s| vis::value_of(&s, 0).is_none());
                let y2 = if blank { Some(Default::default()) } else { self.visual_default_right(src) };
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
            InsAct::OrderOn(field, anchor) => self.open_visual_order(id, field, anchor),
            InsAct::FilterAdd => self.open_filter_list(id),
            InsAct::FilterOn(key, anchor) => self.open_filter_on(id, key, anchor),
            InsAct::FilterOpen(i) => self.open_filter_chip(id, i),
            InsAct::FilterRemove(i) => {
                self.shell6.visuals_page.filter = None;
                self.visual_edit(id, "Remove a filter from the chart", |s| Ok(micro_parquet::charts::visual_filters::remove(s, i)));
            }
            InsAct::Highlight(h) => self.visual_edit(id, "Highlight a category", |s| {
                s.highlight = h;
                Ok(true)
            }),
            InsAct::Preset(p) => self.visual_edit(id, format!("Style preset: {}", p.label()), |s| {
                let changed = s.style != Some(p);
                s.style = Some(p);
                Ok(changed)
            }),
            InsAct::Set(label, new) => self.visual_edit(id, label, |s| {
                let changed = serde_json::to_value(&*s).ok() != serde_json::to_value(&*new).ok();
                *s = *new;
                Ok(changed)
            }),
            InsAct::Refuse(msg) => self.visual_edit(id, "Format", |_| Err(msg)),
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
                if let Some(why) = vis::forecast_reason(s).filter(|_| on) {
                    return Err(why.to_string());
                }
                if on {
                    // every month is needed: none may be folded into "Other"
                    s.top_n = s.top_n.max(vis::FORECAST_MONTHS);
                }
                s.forecast = on.then(|| micro_parquet::forecast_chart::ForecastSpec { model: micro_parquet::forecast_chart::ModelPick::Arima, ..Default::default() });
                Ok(true)
            }),
            InsAct::Periods(n) => {
                self.shell6.visuals_page.periods_text = None;
                // the box was only left, or there is no forecast to change yet
                if self.visual_spec(id).is_none_or(|s| s.forecast.as_ref().is_none_or(|f| f.horizon == n)) {
                    return;
                }
                self.visual_edit(id, format!("Forecast {n} periods ahead"), |s| {
                    if !(3..=12).contains(&n) {
                        return Err("Periods ahead must be a whole number from 3 to 12.".to_string());
                    }
                    if let Some(f) = s.forecast.as_mut() {
                        f.horizon = n;
                    }
                    Ok(true)
                });
            }
            InsAct::Bands(b) => self.visual_edit(id, format!("Forecast bands: {}", b.label()), |s| {
                if let Some(f) = s.forecast.as_mut() {
                    f.bands = b;
                }
                Ok(true)
            }),
            InsAct::Callout(on) => {
                if !on {
                    self.shell6.visuals_page.callout_text = Some((id, String::new()));
                    self.visual_edit(id, "Remove the callout", |s| {
                        // the callout is the first note; the Format tab's other notes stay
                        vis::set_callout(s, None, "");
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
}

/// An even pv-seg switch across `rect` (the inspector's `grid grid-cols-3`). Returns the button clicked.
pub(crate) fn seg_even(ui: &mut egui::Ui, id: &str, rect: egui::Rect, items: &[(&str, bool)], c: &super::ShellColours) -> Option<usize> {
    ui.painter().rect(rect, theme::SHELL_SEG_RADIUS, c.elevated, theme::line(c.border), egui::StrokeKind::Middle);
    let inner = rect.shrink(1.0 + theme::SHELL_SEG_PAD);
    let n = items.len().max(1) as f32;
    let bw = (inner.width() - theme::SHELL_SEG_GAP * (n - 1.0)) / n;
    let mut picked = None;
    for (i, (label, on)) in items.iter().enumerate() {
        let r = egui::Rect::from_min_size(egui::pos2(inner.left() + i as f32 * (bw + theme::SHELL_SEG_GAP), inner.top()), egui::vec2(bw, inner.height()));
        let resp = ui.interact(r, egui::Id::unique((id, i)), egui::Sense::click());
        if *on {
            ui.painter().add(egui::epaint::Shadow { offset: [0, 1], blur: 2, spread: 0, color: c.shadow }.as_shape(r, theme::SHELL_SEG_BTN_RADIUS));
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

/// What was pressed on a chip of the X well.
enum ChipAct {
    Remove(usize),
    Filter(usize),
    Order(usize),
}

/// True when the X axis goes from the largest, the last or Z.
fn order_descends(spec: &ChartSpec) -> bool {
    if spec.by_value { !spec.sort_ascending } else { spec.order_descending }
}

/// True when the chart has a filter on this field.
fn is_filtered(spec: &ChartSpec, key: &FieldKey) -> bool {
    spec.filters.iter().any(|c| FieldKey::of_condition(c) == *key)
}

/// The column of value `slot` as a field that can be filtered; `None` for a count of rows.
fn value_key(spec: &ChartSpec, slot: usize) -> Option<FieldKey> {
    let col = vis::value_of(spec, slot)?.column?;
    Some(match spec.value_models.iter().find(|f| f.name == col) {
        Some(f) => FieldKey::of_lookup(f),
        None => FieldKey::column(&col),
    })
}

/// The funnel of value `slot`: opens the filter of its column.
fn value_filter(spec: &ChartSpec, slot: usize) -> Option<VisAct> {
    value_key(spec, slot).map(|k| VisAct::Inspector(InsAct::FilterOn(k, format!("{} value {slot}", fw::FUNNEL))))
}

/// The chips of the X well ("1. Region ⇅ ⧩ ×", the funnel in the accent when the field is filtered), wrapping. A chip opens its order;
/// the arrow shows which way it goes.
fn chip_row(ui: &mut egui::Ui, m: &Mc, items: &[(String, bool)], descends: bool, rects: &mut Vec<(String, egui::Rect)>) -> Option<ChipAct> {
    let c = &m.c;
    let w = ui.available_width();
    let h = line_h(theme::VIS_CHIP_TEXT) + 2.0 * theme::VIS_CHIP_PAD.y;
    let mut x = 0.0;
    let mut y = 0.0;
    let origin = ui.cursor().min;
    let mut pressed = None;
    let mut placed: Vec<(usize, egui::Rect)> = Vec::new();
    let mut sizes = Vec::new();
    for (i, (it, _)) in items.iter().enumerate() {
        let num = galley(ui, &format!("{}.", i + 1), theme::VIS_CHIP_NUM, theme::family_medium(), c.text.gamma_multiply(0.6), None);
        let name = galley(ui, it, theme::VIS_CHIP_TEXT, theme::family_medium(), c.text, Some(w * 0.7));
        let xg = galley(ui, "\u{d7}", theme::VIS_CHIP_X, theme::family_medium(), c.text, None);
        let cw = 2.0 * theme::VIS_CHIP_PAD.x + num.size().x + name.size().x + 2.0 * theme::VIS_FILTER_ICON + xg.size().x + 4.0 * theme::VIS_CHIP_GAP;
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
        ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::VIS_CHIP_RADIUS), c.accent_soft);
        let chip = ui.interact(r, ui.scope_id().with(("vis_chip", i)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Choose the order: ascending, descending, by value or a sort list");
        if chip.hovered() {
            ui.painter().rect_stroke(r, egui::epaint::CornerRadiusF32::same(theme::VIS_CHIP_RADIUS), theme::line(c.accent), egui::StrokeKind::Middle);
        }
        if chip.clicked() {
            pressed = Some(ChipAct::Order(i));
        }
        let mut tx = r.left() + theme::VIS_CHIP_PAD.x;
        let col = c.text.gamma_multiply(0.6);
        ui.painter().galley(egui::pos2(tx, r.center().y - num.size().y * 0.5), num.clone(), col);
        tx += num.size().x + theme::VIS_CHIP_GAP;
        ui.painter().galley(egui::pos2(tx, r.center().y - name.size().y * 0.5), name.clone(), c.text);
        tx += name.size().x + theme::VIS_CHIP_GAP;
        let Some((it, filtered)) = items.get(i) else { continue };
        rects.push((format!("Order of {it}"), egui::Rect::from_min_max(r.min, egui::pos2(tx + theme::VIS_FILTER_ICON, r.bottom()))));
        let icon = if descends { theme::ph::SORT_DESCENDING } else { theme::ph::SORT_ASCENDING };
        ui.painter().text(egui::pos2(tx + theme::VIS_FILTER_ICON * 0.5, r.center().y), egui::Align2::CENTER_CENTER, icon, egui::FontId::proportional(theme::VIS_FILTER_ICON), if chip.hovered() { c.accent } else { c.text2 });
        tx += theme::VIS_FILTER_ICON + theme::VIS_CHIP_GAP;
        let fr = egui::Rect::from_center_size(egui::pos2(tx + theme::VIS_FILTER_ICON * 0.5, r.center().y), egui::Vec2::splat(theme::VIS_FILTER_ICON));
        rects.push((format!("{} {it}", fw::FUNNEL), fr));
        if funnel(ui, m, ("vis_chip_f", i), fr, *filtered).clicked() {
            pressed = Some(ChipAct::Filter(i));
        }
        tx += theme::VIS_FILTER_ICON + theme::VIS_CHIP_GAP;
        let xr = egui::Rect::from_min_size(egui::pos2(tx, r.center().y - xg.size().y * 0.5), xg.size());
        rects.push((format!("Remove {it}"), xr));
        let resp = ui.interact(xr.expand(1.5), ui.scope_id().with(("vis_chip_x", i)), egui::Sense::click());
        let ink = if resp.hovered() { m.bad } else { c.text };
        ui.painter().text(xr.center(), egui::Align2::CENTER_CENTER, "\u{d7}", egui::FontId::new(theme::VIS_CHIP_X, theme::family_medium()), ink);
        if resp.on_hover_text("Take this field off the X axis").clicked() {
            pressed = Some(ChipAct::Remove(i));
        }
    }
    pressed
}

/// What a field dropped on value `slot` asks for: a date part is a label, so it is refused in words.
fn dropped_value(slot: usize, dropped: Option<Dragged>) -> Option<VisAct> {
    match dropped? {
        Dragged::Field(f) => Some(VisAct::Inspector(InsAct::SetY(slot, f))),
        Dragged::Date(f) => Some(VisAct::Inspector(InsAct::Refuse(format!("'{}' is a date part, not a number. Put it on the X axis.", f.name)))),
        Dragged::Chip(..) => None,
    }
}

/// An empty well's line (`Drop field or click X…`).
pub(super) fn empty_well(ui: &mut egui::Ui, m: &Mc, text: &str) {
    let h = line_h(theme::VIS_CHIP_TEXT) + 2.0 * theme::VIS_CHIP_PAD.y;
    let g = galley(ui, text, theme::VIS_CHIP_TEXT, theme::family_medium(), m.c.muted, Some(ui.available_width()));
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
    ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y * 0.5), g, m.c.muted);
}

/// A value well's line: the field chip on the left (with its funnel, and a × when `clear` is given) and its aggregation select on the right.
/// Returns the aggregation picked.
#[allow(clippy::too_many_arguments)]
fn value_line(ui: &mut egui::Ui, m: &Mc, id: &str, spec: &ChartSpec, slot: usize, clear: Option<&mut bool>, filter: &mut bool, rects: &mut Vec<(String, egui::Rect)>) -> Option<ChartAgg> {
    let c = &m.c;
    let w = ui.available_width();
    let sel_h = line_h(theme::VIS_SELECT_TEXT) + 2.0 * theme::VIS_WELL_SELECT_PAD.y + 2.0;
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, sel_h), egui::Sense::hover());
    let value = vis::value_of(spec, slot);
    let value = value.as_ref();
    let name = value.map(|v| vis::value_word(spec, v)).unwrap_or_else(|| "Rows".to_string());
    let key = value_key(spec, slot);
    let f_w = if key.is_some() { theme::VIS_CHIP_GAP + theme::VIS_FILTER_ICON } else { 0.0 };
    let g = galley(ui, &name, theme::VIS_CHIP_TEXT, theme::family_medium(), c.text, Some(w * 0.55 - f_w));
    let x_w = f_w + if clear.is_some() { theme::VIS_CHIP_GAP + theme::VIS_CHIP_X } else { 0.0 };
    let chip = egui::Rect::from_min_size(egui::pos2(r.left(), r.center().y - (g.size().y + 2.0 * theme::VIS_CHIP_PAD.y) * 0.5), egui::vec2(g.size().x + 2.0 * theme::VIS_CHIP_PAD.x * 1.33 + x_w, g.size().y + 2.0 * theme::VIS_CHIP_PAD.y));
    ui.painter().rect_filled(chip, egui::epaint::CornerRadiusF32::same(theme::VIS_CHIP_RADIUS), c.accent_soft);
    ui.painter().galley(egui::pos2(chip.left() + theme::VIS_CHIP_PAD.x * 1.33, chip.center().y - g.size().y * 0.5), g.clone(), c.text);
    if let Some(k) = &key {
        let left = chip.left() + theme::VIS_CHIP_PAD.x * 1.33 + g.size().x + theme::VIS_CHIP_GAP;
        let fr = egui::Rect::from_center_size(egui::pos2(left + theme::VIS_FILTER_ICON * 0.5, chip.center().y), egui::Vec2::splat(theme::VIS_FILTER_ICON));
        rects.push((format!("{} value {slot}", fw::FUNNEL), fr));
        *filter = funnel(ui, m, ("vis_value_f", slot), fr, is_filtered(spec, k)).clicked();
    }
    if let Some(flag) = clear {
        let xr = egui::Rect::from_center_size(egui::pos2(chip.right() - theme::VIS_CHIP_PAD.x - theme::VIS_CHIP_X * 0.5, chip.center().y), egui::Vec2::splat(theme::VIS_CHIP_X + 4.0));
        let resp = ui.interact(xr, ui.scope_id().with(("vis_value_x", id)), egui::Sense::click()).on_hover_text("Take this field off the axis");
        ui.painter().text(xr.center(), egui::Align2::CENTER_CENTER, "\u{d7}", egui::FontId::new(theme::VIS_CHIP_X, theme::family_medium()), if resp.hovered() { m.bad } else { c.text });
        rects.push((format!("Remove {name}"), xr));
        *flag = resp.clicked();
    }
    // a balance is read on the last date (its chart says so under it), so "Sum" is not what it is
    let closing = value.and_then(|v| v.column.as_ref()).is_some_and(|c| spec.closing.iter().any(|b| b.column == *c));
    let choices: Vec<(ChartAgg, &str)> = vis::agg_choices(slot).iter().map(|(a, l)| (*a, if closing && *a == ChartAgg::Sum { vis::CLOSING } else { l })).collect();
    let agg = value.map(|v| v.agg).unwrap_or(ChartAgg::Count);
    let shown = if closing && agg == ChartAgg::Sum { vis::CLOSING } else { vis::agg_word(agg) };
    let widest = choices.iter().map(|(_, l)| galley(ui, l, theme::VIS_SELECT_TEXT, egui::FontFamily::Proportional, c.text, None).size().x).fold(0.0, f32::max);
    let sw = widest + 2.0 * theme::VIS_WELL_SELECT_PAD.x + theme::VIS_SELECT_ARROW_W + 2.0;
    let sr = egui::Rect::from_min_size(egui::pos2(r.right() - sw, r.top()), egui::vec2(sw, sel_h));
    let items: Vec<(ChartAgg, String)> = choices.iter().map(|(a, l)| (*a, l.to_string())).collect();
    let off = if value.is_none() { Some("Bind a field first") } else { None };
    select(ui, id, sr, shown, &items, &agg, theme::VIS_SELECT_TEXT, theme::VIS_WELL_SELECT_PAD, off, m)
}

/// `block text-[10.5px] font-semibold uppercase mb-1`.
pub(super) fn form_label(ui: &mut egui::Ui, text: &str, c: &super::ShellColours) {
    let g = caps(ui, text, theme::VIS_FORM_LABEL, c.muted);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), g.size().y), egui::Sense::hover());
    ui.painter().galley(r.min, g, c.muted);
    ui.add_space(theme::VIS_FORM_LABEL_GAP);
}

/// An Analytics card: `p-3 rounded-lg pv-elevated border`.
fn analytics_card(ui: &mut egui::Ui, m: &Mc, name: &str, rects: &mut Vec<(String, egui::Rect)>, body: impl FnOnce(&mut egui::Ui)) {
    let c = &m.c;
    let r = egui::Frame::NONE
        .fill(c.elevated)
        .stroke(theme::line(c.border))
        .corner_radius(egui::epaint::CornerRadiusF32::same(theme::VIS_CARD_IN_RADIUS))
        .inner_margin(egui::epaint::MarginF32::same(theme::VIS_CARD_IN_PAD))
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
            p.rect(bx.shrink(theme::VIS_CHECK_BORDER / 2.0), theme::VIS_CHECK_RADIUS, c.surface, egui::Stroke::new(theme::VIS_CHECK_BORDER, dim(c.border_strong)), egui::StrokeKind::Middle);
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
