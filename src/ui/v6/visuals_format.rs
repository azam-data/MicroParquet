//! v6 Q3: the Format tab of the Visuals inspector (`renderVisualsInspector`, tab 'Format'): Style Preset, Display Units and Data
//! Labels, Highlight Focus Category, and Series / Bar Colors with a row for every bar (and the combo's line) and its colour code.
//! Under them, "More options" keeps every control the old chart builder had (titles, label details, text size, series layout,
//! small multiples, data table, limit lines, notes, the HTML option JSON), drawn in the prototype's form style.
//!
//! Every change is the chart as it is to be, applied through `visual_edit` (the one change path): undo, the step log and replay agree.

use super::model::{caps, galley, line_h, mono, Mc};
use super::visuals::{select, VisAct};
use super::visuals_inspector::{form_label, proto_choice, words, InsAct, UNITS};
use crate::ui::prelude::*;
use micro_parquet::charts::spec::{ChartNote, ChartScale, ChartSpec, DataTable, LabelMode, LabelUnit, RefLine, Stack, Status, StylePreset, TextSize, Transform, WaterfallMode, MAX_NOTES};
use micro_parquet::charts::visual::{self as vis, VisualType};
use micro_parquet::tab_jobs::FieldKind;

/// The words of "More options" (the old chart builder's controls).
pub(super) mod more {
    pub const HEAD: &str = "More options";
    pub const TITLE: &str = "Title";
    pub const SUBTITLE: &str = "Subtitle";
    pub const TAKEAWAY: &str = "Takeaway";
    pub const FOOTNOTE: &str = "Footnote";
    pub const TITLES_HINT: &str = "Used on the dashboard, in the report and in exports; the card here shows the visual's name.";
    pub const TEXT_SIZE: &str = "Text size";
    pub const WHICH_LABELS: &str = "Which labels";
    pub const DECIMALS: &str = "Label decimals";
    pub const AUTO_DECIMALS: &str = "Automatic";
    pub const LABEL_UNIT: &str = "Label unit";
    pub const PERCENT: &str = "Percent labels on share views";
    pub const SHOW_AS: &str = "Show values as";
    pub const SPLIT: &str = "Split by (series)";
    pub const LAYOUT: &str = "Series layout";
    pub const PANELS: &str = "Small multiples";
    pub const NONE: &str = "(none)";
    pub const STEPPED: &str = "Stepped line";
    pub const STEPS: &str = "Waterfall steps";
    pub const SEGMENT: &str = "Segment labels";
    pub const HIDE_BELOW: &str = "Hide segment labels below (% of the bar)";
    pub const DATA_TABLE: &str = "Data table (PDF and HTML)";
    pub const LIMITS: &str = "Limit lines";
    pub const ADD_LIMIT: &str = "+ Add a limit line";
    pub const NOTES: &str = "Notes";
    pub const ADD_NOTE: &str = "+ Add a note";
    pub const JSON: &str = "HTML option JSON";
    pub const JSON_HINT: &str = "Merged over the chart's ECharts option in the HTML export only.";
    pub const SPLIT_HINT: &str = "With a series the chart is drawn in the chart studio's look (the prototype's charts have one value).";
}

/// The rows of a select: the value and its words.
fn items<T: Copy>(all: &[T], word: impl Fn(&T) -> &'static str) -> Vec<(T, String)> {
    all.iter().map(|v| (*v, word(v).to_string())).collect()
}

impl MicroParquetApp {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn visual_format(&mut self, ui: &mut egui::Ui, area: egui::Rect, m: &Mc, id: u64, spec: &ChartSpec, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        let data = self.chart_tabs.get(&id).map(|i| {
            let mut d = i.data.clone();
            d.spec = spec.clone();
            d
        });
        let categories: Vec<String> = data.as_ref().map(|d| d.categories.clone()).unwrap_or_default();
        let src = self.chart_tabs.get(&id).and_then(|i| i.source_tab);
        let fields: Vec<(String, FieldKind)> = src.map(|s| self.visual_fields_of(s)).unwrap_or_default();
        let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(theme::VIS_FORM_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
        sub.set_clip_rect(area.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("vis_format").auto_shrink([false, false]).show(&mut sub, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            ui.style_mut().override_font_id = Some(egui::FontId::proportional(theme::VIS_FORM_TEXT));
            let w = ui.available_width();
            let sel_h = line_h(theme::VIS_FORM_TEXT) + 2.0 * theme::VIS_FORM_SELECT_PAD.y + 2.0;
            // Style Preset
            form_label(ui, words::STYLE, c);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, sel_h), egui::Sense::hover());
            let cur = spec.style.unwrap_or_default();
            if let Some(p) = select(ui, "vis_preset", r, cur.label(), &items(&StylePreset::ALL, |p| p.label()), &cur, theme::VIS_FORM_TEXT, theme::VIS_FORM_SELECT_PAD, None, m) {
                acts.push(VisAct::Inspector(InsAct::Preset(p)));
            }
            rects.push((words::STYLE.to_string(), r));
            ui.add_space(theme::VIS_FORM_GAP);
            // Display units and Data Labels, side by side
            let half = (w - theme::VIS_TYPE_GAP * 1.6) / 2.0;
            form_label(ui, words::UNITS, c);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, sel_h), egui::Sense::hover());
            let ur = egui::Rect::from_min_size(r.min, egui::vec2(half, sel_h));
            let cur = UNITS.iter().find(|(s, _)| *s == spec.scale).map(|(s, l)| (*s, *l)).unwrap_or((ChartScale::Follow, "Auto"));
            let unit_items: Vec<(ChartScale, String)> = UNITS.iter().map(|(s, l)| (*s, l.to_string())).collect();
            if let Some(s) = select(ui, "vis_units", ur, cur.1, &unit_items, &cur.0, theme::VIS_FORM_TEXT, theme::VIS_FORM_SELECT_PAD, None, m) {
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
            let mut hl: Vec<(Option<String>, String)> = vec![(None, words::NO_HIGHLIGHT.to_string())];
            hl.extend(categories.iter().map(|k| (Some(k.clone()), k.clone())));
            let shown_h = spec.highlight.clone().unwrap_or_else(|| words::NO_HIGHLIGHT.to_string());
            if let Some(h) = select(ui, "vis_highlight", r, &shown_h, &hl, &spec.highlight, theme::VIS_FORM_TEXT, theme::VIS_FORM_SELECT_PAD, None, m) {
                acts.push(VisAct::Inspector(InsAct::Highlight(h)));
            }
            rects.push((words::HIGHLIGHT.to_string(), r));
            ui.add_space(theme::VIS_FORM_GAP);
            // the colours: every bar (and the combo's line) with its colour code
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().min.y, theme::line(c.border));
            ui.add_space(theme::VIS_FORM_LABEL_GAP * 2.0 + 1.0);
            // U2 (owner's request): the list folds like More options; it starts folded, as that does
            let open_id = egui::Id::unique(("vis_colours_open", id));
            let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
            let (r, head) = ui.allocate_exact_size(egui::vec2(w, line_h(theme::VIS_FORM_LABEL)), egui::Sense::click());
            let ink = if head.hovered() { c.accent } else { c.muted };
            let lg = caps(ui, &format!("{} {}", if open { "\u{25be}" } else { "\u{25b8}" }, words::COLOURS), theme::VIS_FORM_LABEL, ink);
            ui.painter().galley(r.min, lg, ink);
            rects.push((words::COLOURS.to_string(), r));
            if head.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                ui.data_mut(|d| d.insert_temp(open_id, !open));
            }
            let rg = galley(ui, words::RESET, theme::VIS_FORM_LABEL, theme::family_medium(), c.accent, None);
            let rr = egui::Rect::from_min_size(egui::pos2(r.right() - rg.size().x, r.top()), rg.size());
            ui.painter().galley(rr.min, rg, c.accent);
            if ui.interact(rr, ui.scope_id().with("vis_reset_colours"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                acts.push(VisAct::Inspector(InsAct::ResetColours));
            }
            rects.push((words::RESET.to_string(), rr));
            if open {
                ui.add_space(theme::VIS_COLOUR_GAP);
            }
            let swatches: Vec<(String, String, egui::Color32)> = match data.as_ref() {
                _ if !open => Vec::new(),
                Some(d) if micro_parquet::charts::visual_draw::applies(d) => micro_parquet::charts::visual_draw::colour_rows(d, m.dark, &spec.colour_map),
                Some(d) => {
                    let names = micro_parquet::charts::colours::colour_names_of(d);
                    micro_parquet::charts::colours::resolved(&spec.colour_map, &names).into_iter().map(|(n, col)| (n.clone(), n, theme::hex(col.hex(m.dark)))).collect()
                }
                None => Vec::new(),
            };
            for (key, name, col) in swatches {
                let row_h = theme::VIS_SWATCH.y + 2.0 * theme::VIS_COLOUR_PAD + 2.0;
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, row_h), egui::Sense::hover());
                ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::VIS_CARD_IN_RADIUS), c.elevated, theme::line(c.border), egui::StrokeKind::Middle);
                let line = key == micro_parquet::charts::visual_draw::LINE_KEY;
                let ng = galley(ui, &name, theme::VIS_COLOUR_TEXT, if line { theme::family_semibold() } else { egui::FontFamily::Proportional }, c.text, Some(r.width() * 0.6));
                ui.painter().galley(egui::pos2(r.left() + theme::VIS_COLOUR_PAD + 1.0, r.center().y - ng.size().y * 0.5), ng, c.text);
                let sw = egui::Rect::from_min_size(egui::pos2(r.right() - theme::VIS_COLOUR_PAD - 1.0 - theme::VIS_SWATCH.x, r.center().y - theme::VIS_SWATCH.y * 0.5), theme::VIS_SWATCH);
                ui.painter().rect_filled(sw, egui::epaint::CornerRadiusF32::same(theme::PIV_CHIP_RADIUS), col);
                // the prototype writes the code beside every bar's swatch (not beside the line's)
                if !line {
                    let hex = format!("#{:02X}{:02X}{:02X}", col.r(), col.g(), col.b());
                    let hg = galley(ui, &hex, theme::VIS_COLOUR_HEX, mono(), c.muted, None);
                    ui.painter().galley(egui::pos2(sw.left() - theme::VIS_COLOUR_GAP * 1.2 - hg.size().x, r.center().y - hg.size().y * 0.5), hg, c.muted);
                }
                if ui.interact(sw, ui.scope_id().with(("vis_swatch", &key)), egui::Sense::click()).on_hover_text("Pick this colour").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    acts.push(VisAct::Inspector(InsAct::Colour(key.clone())));
                }
                rects.push((format!("Colour {name}"), sw));
                ui.add_space(theme::VIS_COLOUR_GAP);
            }
            ui.add_space(theme::VIS_FORM_GAP);
            more_options(ui, m, id, spec, &categories, &fields, acts, rects);
        });
    }
}

/// A full-width select under its caps label; returns the value picked.
#[allow(clippy::too_many_arguments)]
fn row_select<T: Clone + PartialEq>(ui: &mut egui::Ui, m: &Mc, label: &str, key: &str, shown: &str, list: &[(T, String)], cur: &T, off: Option<&str>, rects: &mut Vec<(String, egui::Rect)>) -> Option<T> {
    form_label(ui, label, &m.c);
    let w = ui.available_width();
    let sel_h = line_h(theme::VIS_FORM_TEXT) + 2.0 * theme::VIS_FORM_SELECT_PAD.y + 2.0;
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, sel_h), egui::Sense::hover());
    rects.push((label.to_string(), r));
    let out = select(ui, key, r, shown, list, cur, theme::VIS_FORM_TEXT, theme::VIS_FORM_SELECT_PAD, off, m);
    ui.add_space(theme::VIS_CARD_IN_GAP);
    out
}

/// A text box that keeps what is typed until Enter or a click elsewhere, then returns the text when it changed.
fn row_text(ui: &mut egui::Ui, m: &Mc, label: Option<&str>, key: (u64, &str), now: &str, hint: &str, rects: &mut Vec<(String, egui::Rect)>) -> Option<String> {
    if let Some(l) = label {
        form_label(ui, l, &m.c);
    }
    let id = egui::Id::unique(("vis_more_text", key.0, key.1));
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| now.to_string());
    let r = ui.add(egui::TextEdit::singleline(&mut text).hint_text(hint).font(egui::FontId::proportional(theme::VIS_COLOUR_TEXT)).desired_width(f32::INFINITY));
    rects.push((label.unwrap_or(key.1).to_string(), r.rect));
    let mut out = None;
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
        if text != now {
            out = Some(text);
        }
    } else if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
    }
    if label.is_some() {
        ui.add_space(theme::VIS_CARD_IN_GAP);
    }
    out
}

/// A small caps heading of a group inside "More options".
fn group(ui: &mut egui::Ui, m: &Mc, text: &str) {
    ui.add_space(theme::VIS_CARD_IN_GAP);
    let g = caps(ui, text, theme::VIS_FORM_LABEL, m.c.text2);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), g.size().y), egui::Sense::hover());
    ui.painter().galley(r.min, g, m.c.text2);
    ui.add_space(theme::VIS_FORM_LABEL_GAP * 2.0);
}

fn hint(ui: &mut egui::Ui, m: &Mc, text: &str) {
    let g = galley(ui, text, theme::VIS_HINT, egui::FontFamily::Proportional, m.c.muted, Some(ui.available_width()));
    let (r, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
    ui.painter().galley(r.min, g, m.c.muted);
    ui.add_space(theme::VIS_CARD_IN_GAP);
}

/// The old chart builder's controls, each a change of the chart.
#[allow(clippy::too_many_arguments)]
fn more_options(ui: &mut egui::Ui, m: &Mc, id: u64, spec: &ChartSpec, categories: &[String], fields: &[(String, FieldKind)], acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
    let c = &m.c;
    let set = |acts: &mut Vec<VisAct>, label: String, f: &dyn Fn(&mut ChartSpec)| {
        let mut s = spec.clone();
        f(&mut s);
        acts.push(VisAct::Inspector(InsAct::Set(label, Box::new(s))));
    };
    ui.painter().hline(ui.max_rect().x_range(), ui.cursor().min.y, theme::line(c.border));
    ui.add_space(theme::VIS_FORM_LABEL_GAP * 2.0 + 1.0);
    let open_id = egui::Id::unique(("vis_more_open", id));
    let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, line_h(theme::VIS_FORM_LABEL) + 4.0), egui::Sense::click());
    let head = format!("{} {}", if open { "\u{25be}" } else { "\u{25b8}" }, more::HEAD);
    let g = caps(ui, &head, theme::VIS_FORM_LABEL, if resp.hovered() { c.accent } else { c.muted });
    ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y * 0.5), g, c.muted);
    rects.push((more::HEAD.to_string(), r));
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        ui.data_mut(|d| d.insert_temp(open_id, !open));
    }
    if !open {
        return;
    }
    let ty = vis::type_of(spec);
    // ---- titles
    group(ui, m, "Titles");
    for (label, key, now) in [(more::TITLE, "title", spec.title.clone()), (more::SUBTITLE, "subtitle", spec.subtitle.clone()), (more::TAKEAWAY, "takeaway", spec.takeaway.clone()), (more::FOOTNOTE, "footnote", spec.footnote.clone())] {
        if let Some(t) = row_text(ui, m, Some(label), (id, key), &now, if key == "takeaway" { "replaces the title" } else { "automatic" }, rects) {
            set(acts, format!("{label}: {t}"), &|s| match key {
                "title" => s.title = t.clone(),
                "subtitle" => s.subtitle = t.clone(),
                "takeaway" => s.takeaway = t.clone(),
                _ => s.footnote = t.clone(),
            });
        }
    }
    hint(ui, m, more::TITLES_HINT);
    // ---- labels and text
    group(ui, m, "Labels and text");
    if let Some(z) = row_select(ui, m, more::TEXT_SIZE, "vis_text_size", spec.text_size.label(), &items(TextSize::all(), |z| z.label()), &spec.text_size, None, rects) {
        set(acts, format!("Text size: {}", z.label()), &|s| s.text_size = z);
    }
    if let Some(l) = row_select(ui, m, more::WHICH_LABELS, "vis_label_mode", spec.labels.mode.label(), &items(LabelMode::all(), |z| z.label()), &spec.labels.mode, None, rects) {
        set(acts, format!("Data labels: {}", l.label()), &|s| s.labels.mode = l);
    }
    let mut dec_items: Vec<(Option<usize>, String)> = vec![(None, more::AUTO_DECIMALS.to_string())];
    dec_items.extend((0..=4).map(|d| (Some(d), d.to_string())));
    let shown = spec.labels.decimals.map(|d| d.to_string()).unwrap_or_else(|| more::AUTO_DECIMALS.to_string());
    if let Some(d) = row_select(ui, m, more::DECIMALS, "vis_label_dec", &shown, &dec_items, &spec.labels.decimals, None, rects) {
        set(acts, format!("Label decimals: {}", d.map(|x| x.to_string()).unwrap_or_else(|| more::AUTO_DECIMALS.to_string())), &|s| s.labels.decimals = d);
    }
    if let Some(u) = row_select(ui, m, more::LABEL_UNIT, "vis_label_unit", spec.labels.unit.label(), &items(LabelUnit::all(), |z| z.label()), &spec.labels.unit, None, rects) {
        set(acts, format!("Label unit: {}", u.label()), &|s| s.labels.unit = u);
    }
    let mut pct = spec.labels.percent;
    let r = proto_choice(ui, m, &mut pct, more::PERCENT, true, egui::FontId::proportional(theme::VIS_FORM_TEXT), None);
    rects.push((more::PERCENT.to_string(), r.rect));
    if r.changed() {
        set(acts, more::PERCENT.to_string(), &|s| s.labels.percent = pct);
    }
    ui.add_space(theme::VIS_CARD_IN_GAP);
    // ---- the values and the series
    group(ui, m, "Values and series");
    let cur_t = spec.measure_list().first().map(|x| x.transform).unwrap_or(Transform::None);
    let ts = [Transform::None, Transform::ShareOfTotal, Transform::ShareOfCategory, Transform::ShareOfSeries, Transform::RunningSum];
    if let Some(t) = row_select(ui, m, more::SHOW_AS, "vis_show_as", cur_t.label(), &items(&ts, |z| z.label()), &cur_t, None, rects) {
        set(acts, format!("Show values as: {}", t.label()), &|s| {
            if s.measures.is_empty() {
                s.measures = s.measure_list();
            }
            if let Some(m0) = s.measures.first_mut() {
                m0.transform = t;
            }
        });
    }
    let text_fields: Vec<String> = fields.iter().filter(|(n, k)| *k != FieldKind::Number && *n != spec.category).map(|(n, _)| n.clone()).collect();
    let mut split: Vec<(Option<String>, String)> = vec![(None, more::NONE.to_string())];
    split.extend(text_fields.iter().map(|n| (Some(n.clone()), n.clone())));
    let combo_off = (ty == Some(VisualType::Combo)).then_some("A combo has one bar for each category: clear the Right Y to split by a series.");
    if let Some(sv) = row_select(ui, m, more::SPLIT, "vis_split", spec.series.as_deref().unwrap_or(more::NONE), &split, &spec.series, combo_off, rects) {
        set(acts, format!("Split by: {}", sv.clone().unwrap_or_else(|| more::NONE.to_string())), &|s| {
            s.series = sv.clone();
            s.series_part = None;
            s.series_model = None;
        });
    }
    if spec.series.is_some() {
        hint(ui, m, more::SPLIT_HINT);
        let stacks = [(Stack::Grouped, "Side by side"), (Stack::Stacked, "Stacked"), (Stack::Percent, "100% stacked")];
        let list: Vec<(Stack, String)> = stacks.iter().map(|(s, l)| (*s, l.to_string())).collect();
        let shown = stacks.iter().find(|(s, _)| *s == spec.stack).map(|(_, l)| *l).unwrap_or("Side by side");
        if let Some(st) = row_select(ui, m, more::LAYOUT, "vis_stack", shown, &list, &spec.stack, None, rects) {
            set(acts, format!("Series layout: {shown}"), &|s| s.stack = st);
        }
        if matches!(spec.stack, Stack::Stacked | Stack::Percent) {
            let list = vec![(false, "Off".to_string()), (true, "On".to_string())];
            if let Some(on) = row_select(ui, m, more::SEGMENT, "vis_segment", if spec.inside_labels { "On" } else { "Off" }, &list, &spec.inside_labels, None, rects) {
                set(acts, more::SEGMENT.to_string(), &|s| s.inside_labels = on);
            }
            if spec.inside_labels {
                if let Some(t) = row_text(ui, m, Some(more::HIDE_BELOW), (id, "hide_below"), &format!("{}", spec.inside_min_pct), "0", rects) {
                    match t.trim().parse::<f64>() {
                        Ok(v) if (0.0..=50.0).contains(&v) => set(acts, more::HIDE_BELOW.to_string(), &|s| s.inside_min_pct = v),
                        _ => acts.push(VisAct::Inspector(InsAct::Refuse("Hide below must be a number from 0 to 50.".to_string()))),
                    }
                }
            }
        }
    }
    let mut facet: Vec<(Option<String>, String)> = vec![(None, more::NONE.to_string())];
    facet.extend(text_fields.iter().filter(|n| spec.series.as_deref() != Some(n.as_str())).map(|n| (Some(n.clone()), n.clone())));
    if let Some(fv) = row_select(ui, m, more::PANELS, "vis_facet", spec.facet.as_deref().unwrap_or(more::NONE), &facet, &spec.facet, combo_off, rects) {
        set(acts, format!("Small multiples: {}", fv.clone().unwrap_or_else(|| more::NONE.to_string())), &|s| {
            s.facet = fv.clone();
            s.facet_part = None;
            s.facet_model = None;
        });
    }
    if ty == Some(VisualType::Line) {
        let mut st = spec.stepped;
        let r = proto_choice(ui, m, &mut st, more::STEPPED, true, egui::FontId::proportional(theme::VIS_FORM_TEXT), None);
        rects.push((more::STEPPED.to_string(), r.rect));
        if r.changed() {
            set(acts, more::STEPPED.to_string(), &|s| s.stepped = st);
        }
        ui.add_space(theme::VIS_CARD_IN_GAP);
    }
    if ty == Some(VisualType::Waterfall) {
        let modes = [(WaterfallMode::StartSteps, "First = start, end calculated"), (WaterfallMode::StartStepsEnd, "First = start, last = end")];
        let list: Vec<(WaterfallMode, String)> = modes.iter().map(|(s, l)| (*s, l.to_string())).collect();
        let shown = modes.iter().find(|(s, _)| *s == spec.waterfall).map(|(_, l)| *l).unwrap_or("");
        if let Some(wm) = row_select(ui, m, more::STEPS, "vis_wf", shown, &list, &spec.waterfall, None, rects) {
            set(acts, more::STEPS.to_string(), &|s| s.waterfall = wm);
        }
    }
    let why = spec.data_table_reason();
    if let Some(d) = row_select(ui, m, more::DATA_TABLE, "vis_data_table", spec.data_table.label(), &items(&DataTable::all(), |z| z.label()), &spec.data_table, why.as_deref(), rects) {
        set(acts, format!("Data table: {}", d.label()), &|s| s.data_table = d);
    }
    // ---- limit lines
    group(ui, m, more::LIMITS);
    let mut remove_line: Option<usize> = None;
    for (i, rl) in spec.ref_lines.iter().enumerate() {
        let half = (ui.available_width() - theme::VIS_TYPE_GAP) / 2.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::VIS_TYPE_GAP;
            ui.allocate_ui(egui::vec2(half, 30.0), |ui| {
                if let Some(t) = row_text(ui, m, None, (id, &format!("ref_v{i}")), &format!("{}", rl.value), "value", rects) {
                    match t.replace(',', "").trim().parse::<f64>() {
                        Ok(v) => set(acts, "Limit line value".to_string(), &|s| s.ref_lines[i].value = v),
                        Err(_) => acts.push(VisAct::Inspector(InsAct::Refuse("A limit line's value must be a number, such as 350000000.".to_string()))),
                    }
                }
            });
            ui.allocate_ui(egui::vec2(half - 18.0, 30.0), |ui| {
                if let Some(t) = row_text(ui, m, None, (id, &format!("ref_l{i}")), &rl.label, "label", rects) {
                    set(acts, "Limit line label".to_string(), &|s| s.ref_lines[i].label = t.clone());
                }
            });
            if ui.small_button(theme::ph::X).on_hover_text("Remove this line").clicked() {
                remove_line = Some(i);
            }
        });
        let st: Vec<(Status, String)> = Status::all().iter().map(|s| (*s, s.label().to_string())).collect();
        if let Some(s2) = row_select(ui, m, "Status", &format!("vis_ref_status{i}"), rl.status.label(), &st, &rl.status, None, rects) {
            set(acts, "Limit line status".to_string(), &|s| s.ref_lines[i].status = s2);
        }
    }
    if let Some(i) = remove_line {
        set(acts, "Remove a limit line".to_string(), &|s| {
            s.ref_lines.remove(i);
        });
    }
    if ui.button(more::ADD_LIMIT).clicked() {
        set(acts, "Add a limit line".to_string(), &|s| s.ref_lines.push(RefLine { value: 0.0, label: "Limit".to_string(), status: Status::Critical, panel: 0 }));
    }
    ui.add_space(theme::VIS_CARD_IN_GAP);
    // ---- notes (the first is the Analytics tab's callout)
    group(ui, m, more::NOTES);
    let mut remove_note: Option<usize> = None;
    for (i, n) in spec.annotations.iter().enumerate() {
        let list: Vec<(String, String)> = categories.iter().map(|k| (k.clone(), k.clone())).collect();
        if let Some(k) = row_select(ui, m, &format!("Note {}", i + 1), &format!("vis_note_cat{i}"), &n.category, &list, &n.category, None, rects) {
            set(acts, "Note category".to_string(), &|s| s.annotations[i].category = k.clone());
        }
        ui.horizontal(|ui| {
            ui.allocate_ui(egui::vec2(ui.available_width() - 22.0, 30.0), |ui| {
                if let Some(t) = row_text(ui, m, None, (id, &format!("note{i}")), &n.text, "text", rects) {
                    set(acts, "Note text".to_string(), &|s| s.annotations[i].text = t.clone());
                }
            });
            if ui.small_button(theme::ph::X).on_hover_text("Remove this note").clicked() {
                remove_note = Some(i);
            }
        });
        ui.add_space(theme::VIS_CARD_IN_GAP);
    }
    if let Some(i) = remove_note {
        set(acts, "Remove a note".to_string(), &|s| {
            s.annotations.remove(i);
        });
    }
    let can_add = spec.annotations.len() < MAX_NOTES && !categories.is_empty();
    if ui.add_enabled(can_add, egui::Button::new(more::ADD_NOTE)).clicked() {
        let cat = categories.first().cloned().unwrap_or_default();
        set(acts, "Add a note".to_string(), &|s| s.annotations.push(ChartNote { category: cat.clone(), text: "Note".to_string() }));
    }
    ui.add_space(theme::VIS_CARD_IN_GAP);
    // ---- the HTML option JSON
    group(ui, m, more::JSON);
    let jid = egui::Id::unique(("vis_more_json", id));
    let mut text = ui.data(|d| d.get_temp::<String>(jid)).unwrap_or_else(|| spec.advanced_json.clone());
    let r = ui.add(egui::TextEdit::multiline(&mut text).font(egui::FontId::new(theme::VIS_COLOUR_HEX, egui::FontFamily::Monospace)).desired_rows(3).desired_width(f32::INFINITY));
    rects.push((more::JSON.to_string(), r.rect));
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(jid));
        if text != spec.advanced_json {
            if text.trim().is_empty() || serde_json::from_str::<serde_json::Value>(&text).is_ok() {
                set(acts, more::JSON.to_string(), &|s| s.advanced_json = text.clone());
            } else {
                acts.push(VisAct::Inspector(InsAct::Refuse("The HTML option is not valid JSON; it was not kept.".to_string())));
            }
        }
    } else if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(jid, text));
    }
    hint(ui, m, more::JSON_HINT);
}
