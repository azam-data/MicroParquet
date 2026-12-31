//! The gallery's "All charts" tab: the plain charts under the question each one answers (the prototype's `openChartGallery`), three in
//! a row as the approved sample of the design gallery has them, and the picked one large with when to use it.
//!
//! Under the prototype's groups stand what the app has besides: "Suggest a chart" and, in MicroParquet, the banking templates.

use super::gallery::{GalleryUi, Room};
use super::gallery_parts::{cards, paint, put, Caption, Pic};
use super::ShellColours;
use crate::ui::chart_studio::GalleryRects;
use crate::ui::charts_abc::ExtendedChartKind as Form;
use crate::ui::prelude::*;
use crate::ui::theme;
use micro_parquet::charts::gallery::card_by_id;
use micro_parquet::charts::suggest::{suggest, ColKind, SuggestCol, SuggestFlags};
#[cfg(feature = "banking")]
use micro_parquet::charts::templates::Template;
use micro_parquet::designs::picture;

pub mod words {
    pub const PLAIN: &str = "A plain chart. It opens empty and you choose its columns.";
    pub const HTML_NOTE: &str = "It can be exported to HTML only.";
    pub const NONE: &str = "No chart has that name.";
    pub const SUGGEST: &str = "Suggest a chart";
    pub const SUGGEST_NOTE: &str = "Pick the columns you want to chart; the app proposes a chart and says why.";
    pub const SUGGEST_BTN: &str = "Suggest";
    pub const CHANGE: &str = "A signed change between two totals (a bridge)";
    pub const USE: &str = "Use this chart";
    #[cfg(feature = "banking")]
    pub const TEMPLATES: &str = "Banking templates";
    #[cfg(feature = "banking")]
    pub const TEMPLATES_NOTE: &str = "The chart a banker would draw from a tool's result, with the finding as its title. Open the tool's result tab, then click its card (greyed cards do not fit this tab).";
}

/// What a card of the gallery opens.
#[derive(Clone, Copy, Debug)]
pub enum Item {
    /// A chart of the chart dialog (by card id).
    Chart(&'static str),
    /// A form that is built on the Visuals page.
    Form(Form),
}

/// The groups, in the prototype's order and wording.
pub const GROUPS: &[(&str, &[Item])] = &[
    (
        "Which is bigger?",
        &[
            Item::Chart("bar"),
            Item::Chart("grouped"),
            Item::Chart("grouped-bar"),
            Item::Chart("rounded"),
            Item::Chart("stacked"),
            Item::Chart("percent"),
            Item::Chart("stacked-bar"),
            Item::Chart("percent-bar"),
            Item::Chart("sorted-bar"),
            Item::Form(Form::Radar),
            Item::Form(Form::Pareto),
            Item::Form(Form::SlopeChart),
            Item::Form(Form::SmallMultiples),
            Item::Form(Form::Lollipop),
            Item::Form(Form::DotPlot),
            Item::Form(Form::Spine),
        ],
    ),
    (
        "How did it move?",
        &[
            Item::Chart("line"),
            Item::Chart("smooth-line"),
            Item::Chart("stepped-line"),
            Item::Chart("plain-line"),
            Item::Chart("area"),
            Item::Chart("smooth-area"),
            Item::Chart("stacked-area"),
            Item::Chart("percent-area"),
            Item::Chart("column"),
            Item::Form(Form::Combo),
            Item::Form(Form::Candlestick),
            Item::Form(Form::CalendarHeatmap),
            Item::Form(Form::GanttTimeline),
            Item::Form(Form::SurplusDeficit),
            Item::Form(Form::Bump),
            Item::Form(Form::FanChart),
        ],
    ),
    (
        "What is it made of?",
        &[Item::Chart("donut"), Item::Chart("pie"), Item::Chart("half-donut"), Item::Chart("treemap"), Item::Chart("waterfall"), Item::Form(Form::Sunburst), Item::Form(Form::Funnel), Item::Chart("sankey"), Item::Form(Form::Marimekko), Item::Form(Form::Arc)],
    ),
    ("How are the values spread?", &[Item::Chart("histogram"), Item::Chart("box"), Item::Chart("heatmap"), Item::Form(Form::DotStrip), Item::Form(Form::Beeswarm)]),
    ("Do two things move together?", &[Item::Chart("scatter"), Item::Chart("bubble")]),
    ("One number", &[Item::Form(Form::Gauge)]),
    ("Maps", &[Item::Form(Form::ChoroplethMap), Item::Form(Form::FlowMap)]),
];

impl Item {
    /// The chart's name, its picture's name (`assets/designs/chart_icons.js`), and when to use it.
    fn about(self) -> (&'static str, &'static str, String) {
        match self {
            Item::Chart(id) => match card_by_id(id) {
                Some(card) => {
                    let more = if card.kind.html_only() { format!("\n{}", words::HTML_NOTE) } else { String::new() };
                    (card.name, icon_of(id), format!("Use it when {}\nAvoid it when {}{more}", card.use_when, card.avoid_when))
                }
                None => (id, id, String::new()),
            },
            Item::Form(f) => (f.label(), icon_of(f.label()), f.blurb().to_string()),
        }
    }
}

/// The picture drawn for a card: most have the card's own name.
pub(crate) fn icon_of(name: &'static str) -> &'static str {
    match name {
        "bar" => "Bar",
        "grouped" => "Grouped bars",
        "stacked" => "Stacked column",
        "percent" => "100% stacked",
        "sorted-bar" => "Sorted bar",
        "line" => "Line",
        "grouped-bar" => "Side-by-side bars",
        "rounded" => "Rounded columns",
        "stacked-bar" => "Stacked bar",
        "percent-bar" => "100% stacked bar",
        "smooth-line" => "Smoothed line",
        "stepped-line" => "Stepped line",
        "plain-line" => "Line without markers",
        "smooth-area" => "Smoothed area",
        "stacked-area" => "Stacked area",
        "percent-area" => "100% stacked area",
        "pie" => "Pie",
        "half-donut" => "Half donut",
        "area" => "Area",
        "column" => "Column",
        "donut" => "Donut",
        "treemap" => "Treemap",
        "waterfall" => "Waterfall",
        "sankey" => "Sankey",
        "histogram" => "Histogram",
        "box" => "Box plot",
        "heatmap" => "Heatmap",
        "scatter" => "Scatter",
        "bubble" => "Bubble",
        n => n,
    }
}

/// A group's heading (`.dg-list h4`: 11.5 px semibold, 6 px over it).
fn heading(ui: &mut egui::Ui, text: &str, c: &ShellColours) {
    ui.add_space(theme::DG_LABEL_GAP);
    put(ui, text, theme::DG_LABEL, theme::family_semibold(), c.text2, theme::DG_LINE);
    ui.add_space(theme::DG_GAP - theme::DG_FORM_LABEL_GAP);
}

#[cfg(feature = "banking")]
fn line_h(size: f32) -> f32 {
    size * theme::GAL_LINE
}

#[cfg(feature = "banking")]
/// A line of a card, cut with "\u{2026}" at the card's inner edge.
fn card_line(ui: &egui::Ui, at: egui::Pos2, w: f32, text: &str, font: egui::FontId, colour: egui::Color32) {
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), egui::TextFormat { font_id: font, color: colour, ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: w, max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
    let g = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(at, g, colour);
}

/// The outline of a template's card; the border turns to the accent under the pointer.
#[cfg(feature = "banking")]
fn card_box(ui: &mut egui::Ui, w: f32, h: f32, live: bool, c: &ShellColours) -> (egui::Rect, egui::Response) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let border = if live && resp.hovered() { c.accent } else { c.border };
    ui.painter().rect(rect, theme::GAL_CARD_RADIUS, c.surface, theme::line(border), egui::StrokeKind::Inside);
    (rect, resp)
}

/// Why a click did nothing, in red. A new message is scrolled into view: the row that was clicked can be at the window's foot.
fn reveal_error(ui: &mut egui::Ui, key: &str, message: Option<&String>) {
    let id = egui::Id::unique(("chart_gallery_message", key));
    let Some(m) = message else {
        ui.data_mut(|d| d.remove::<String>(id));
        return;
    };
    let r = ui.scope(|ui| theme::error_label(ui, m)).response;
    if ui.data(|d| d.get_temp::<String>(id)).as_ref() != Some(m) {
        r.scroll_to_me(None);
        ui.data_mut(|d| d.insert_temp(id, m.clone()));
    }
}

/// Cards beside each other in this tab.
const COLS: usize = 3;

/// The charts that the search finds, each with its question.
fn listed(search: &str) -> Vec<(&'static str, Vec<Item>)> {
    let hit = |q: &str, i: &Item| super::gallery::found(search, &[i.about().0, q]);
    GROUPS.iter().map(|(q, items)| (*q, items.iter().copied().filter(|i| hit(q, i)).collect::<Vec<_>>())).filter(|(_, l)| !l.is_empty()).collect()
}

/// Every chart, in the list's order: `GalleryUi::chart` is a place in it.
fn every() -> impl Iterator<Item = Item> {
    GROUPS.iter().flat_map(|(_, l)| l.iter().copied())
}

fn place_of(i: Item) -> usize {
    let name = i.about().0;
    every().position(|x| x.about().0 == name).unwrap_or(0)
}

/// What a click under the cards asks for.
#[derive(Default)]
struct Ask {
    suggest: bool,
    use_suggestion: bool,
    #[cfg(feature = "banking")]
    template: Option<Template>,
}

impl MicroParquetApp {
    /// The "All charts" tab: the plain charts under the question each answers, and the one that is picked.
    pub(super) fn gallery_charts(&mut self, l: &mut egui::Ui, r: &mut egui::Ui, g: &mut GalleryUi, room: &mut Room) {
        let m = room.m;
        let mut search = std::mem::take(&mut g.search);
        super::gallery::bar(l, &mut search, room, |_, _| {});
        g.search = search;
        let mut rects = GalleryRects::default();
        let mut ask = Ask::default();
        let mut twice = false;
        egui::ScrollArea::vertical().id_salt(("dg_charts", g.opened)).auto_shrink([false, false]).show(l, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let groups = listed(&g.search);
            if groups.is_empty() {
                super::gallery_parts::note(ui, words::NONE, m);
            }
            for (question, items) in groups {
                heading(ui, question, &m.c);
                let caps: Vec<Caption> = items.iter().map(|i| Caption { name: i.about().0.into(), ..Default::default() }).collect();
                let on = items.iter().position(|i| place_of(*i) == g.chart);
                let mut drawn = Vec::new();
                let hit = cards(ui, COLS, &Pic { shape: theme::DG_PIC_ICON, pad: theme::DG_PIC_PAD }, &caps, on, m, &mut drawn, &mut |ui, i, r| {
                    paint(ui, r, || picture::icon(items[i].about().1, r, m.c.accent, m.c.border_strong));
                });
                for (i, (name, r)) in items.iter().zip(&drawn) {
                    match i {
                        Item::Chart(id) => rects.cards.push((id.to_string(), *r)),
                        Item::Form(_) => rects.forms.push((name.clone(), *r)),
                    }
                }
                room.rects.append(&mut drawn);
                if let Some(i) = hit.one {
                    g.chart = place_of(items[i]);
                    g.message = None;
                    twice |= hit.twice;
                }
            }
            self.charts_below(ui, &m.c, &mut rects, &mut ask);
            ui.add_space(theme::DG_SIDE);
        });
        if twice {
            room.acts.push(super::gallery::Do::UseChart);
        }
        self.chart_gallery.rects = rects;
        self.charts_asked(ask);

        // the picked chart, large
        let Some(item) = every().nth(g.chart) else { return };
        let (name, icon, tip) = item.about();
        let area = r.max_rect().shrink2(theme::DG_RIGHT_PAD);
        super::gallery_designs::empty_paper(r, area, "", room);
        let mut inner = r.new_child(egui::UiBuilder::new().max_rect(area - theme::DG_PAPER_PAD).layout(egui::Layout::top_down(egui::Align::Min)));
        inner.spacing_mut().item_spacing = egui::Vec2::ZERO;
        put(&mut inner, name, theme::DG_SAY, theme::family_bold(), m.c.text, theme::DG_SAY_LINE);
        inner.add_space(theme::DG_SUB_TOP);
        put(&mut inner, words::PLAIN, theme::DG_SUB, egui::FontFamily::Proportional, m.c.text2, theme::DG_LINE);
        put(&mut inner, &tip, theme::DG_SUB, egui::FontFamily::Proportional, m.c.muted, theme::DG_LINE);
        inner.add_space(theme::DG_SUB_BOTTOM);
        let rest = inner.available_rect_before_wrap();
        let w = rest.width().min(theme::DG_ICON_MAX);
        let pic = egui::Rect::from_center_size(rest.center(), egui::vec2(w, (w * theme::DG_PIC_ICON.y / theme::DG_PIC_ICON.x).min(rest.height())));
        paint(&inner, pic, || picture::icon(icon, pic, m.c.accent, m.c.border_strong));
    }

    /// Under the cards: "Suggest a chart" and, in MicroParquet, the banking templates.
    fn charts_below(&mut self, ui: &mut egui::Ui, c: &ShellColours, rects: &mut GalleryRects, ask: &mut Ask) {
        let columns = self.chart_suggest_columns();
        let mut picked = self.chart_gallery.picked.clone();
        let mut change = self.chart_gallery.change_between_totals;
        let suggestion = self.chart_gallery.suggestion.clone();
        let mut run_suggest = false;
        let mut use_suggestion = false;
        #[cfg(feature = "banking")]
        let mut take_template: Option<Template> = None;
        #[cfg(feature = "banking")]
        // slice-ok: template match is by column names
        let template_fits: Vec<Template> = self.tabs.get(self.active_tab).map(|t| micro_parquet::charts::templates::detect(&t.cached_slice)).unwrap_or_default();
        #[cfg(feature = "banking")]
        let template_message = self.chart_gallery.template_message.clone();
        // ------------------------------------------------ Suggest a chart
        heading(ui, words::SUGGEST, c);
        ui.spacing_mut().item_spacing = egui::Vec2::splat(theme::GAL_GAP);
        ui.label(egui::RichText::new(words::SUGGEST_NOTE).size(theme::TEXT_CONTROL).color(c.text2));
        ui.horizontal_wrapped(|ui| {
            for col in &columns {
                let on = picked.contains(&col.name);
                let kind = match col.kind {
                    ColKind::Number => "number",
                    ColKind::Date => "date",
                    ColKind::Text if col.ordered => "ordered text",
                    ColKind::Text => "text",
                };
                let r = ui.selectable_label(on, format!("{} \u{b7} {}", col.name, kind));
                rects.columns.push((col.name.clone(), r.rect));
                if r.clicked() {
                    if on {
                        picked.retain(|p| *p != col.name);
                    } else {
                        picked.push(col.name.clone());
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            let r = crate::ui::kit::controls::checkbox(ui, &mut change, words::CHANGE);
            rects.waterfall_box = Some(r.rect);
            let b = ui.button(words::SUGGEST_BTN);
            rects.suggest = Some(b.rect);
            run_suggest = b.clicked();
        });
        match &suggestion {
            Some(Ok(s)) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::semibold(format!("{}.", s.kind.label())).size(theme::TEXT_CONTROL));
                    ui.label(egui::RichText::new(&s.reason).size(theme::TEXT_CONTROL).color(c.text2));
                    let b = ui.button(words::USE);
                    rects.use_suggestion = Some(b.rect);
                    use_suggestion = b.clicked();
                });
            }
            Some(Err(e)) => reveal_error(ui, "suggest", Some(e)),
            None => {}
        }
        #[cfg(feature = "banking")]
        {
            let card_w = ((ui.available_width() - (COLS as f32 - 1.0) * theme::GAL_GAP) / COLS as f32).floor();
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.add_space(theme::GAL_GROUP_GAP);
            heading(ui, words::TEMPLATES, c);
            ui.add(egui::Label::new(egui::RichText::new(words::TEMPLATES_NOTE).size(theme::TEXT_CONTROL).color(c.text2)).wrap());
            ui.add_space(theme::GAL_GAP);
            let h = 2.0 * theme::GAL_CARD_PAD + line_h(theme::TEXT_CONTROL) + line_h(theme::GAL_NOTE_PT);
            for row in Template::all().chunks(COLS) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::GAL_GAP;
                    for tpl in row {
                        let fits = *tpl == Template::YieldCurves || template_fits.contains(tpl);
                        let (rect, resp) = card_box(ui, card_w, h, fits, c);
                        let inner = rect.shrink(theme::GAL_CARD_PAD);
                        card_line(ui, inner.min, inner.width(), tpl.name(), egui::FontId::new(theme::TEXT_CONTROL, theme::family_medium()), if fits { c.text } else { c.muted });
                        let from = format!("From: {}", tpl.source());
                        card_line(ui, inner.min + egui::vec2(0.0, line_h(theme::TEXT_CONTROL)), inner.width(), &from, egui::FontId::proportional(theme::GAL_NOTE_PT), c.muted);
                        rects.templates.push((tpl.id().to_string(), rect));
                        let resp = resp.on_hover_text(format!("{}\n{from}\n{}\nUse it when {}\nAvoid it when {}", tpl.name(), tpl.form(), tpl.use_when(), tpl.avoid_when()));
                        if resp.clicked() {
                            take_template = Some(*tpl);
                        }
                    }
                });
                ui.add_space(theme::GAL_GAP);
            }
            reveal_error(ui, "template", template_message.as_ref());
        }
        self.chart_gallery.picked = picked;
        self.chart_gallery.change_between_totals = change;
        ask.suggest = run_suggest;
        ask.use_suggestion = use_suggestion;
        #[cfg(feature = "banking")]
        {
            ask.template = take_template;
        }
    }

    fn charts_asked(&mut self, ask: Ask) {
        if ask.suggest {
            let columns = self.chart_suggest_columns();
            let cols: Vec<SuggestCol> = self.chart_gallery.picked.iter().filter_map(|n| columns.iter().find(|c| c.name == *n).cloned()).collect();
            self.chart_gallery.suggestion = Some(suggest(&cols, SuggestFlags { change_between_totals: self.chart_gallery.change_between_totals }));
        }
        if ask.use_suggestion {
            if let Some(Ok(s)) = self.chart_gallery.suggestion.clone() {
                // it opens the chart window in this one's place
                self.active_tool = ActiveToolModal::None;
                self.chart_use_suggestion(&s);
            }
        }
        #[cfg(feature = "banking")]
        if let Some(tpl) = ask.template {
            match self.chart_apply_template(tpl) {
                Ok(_) if self.active_tool == ActiveToolModal::ChartGallery => self.active_tool = ActiveToolModal::None,
                Ok(_) => {}
                Err(e) => self.chart_gallery.template_message = Some(e),
            }
        }
    }

    /// "Use this chart": a new visual, the visual that asked, the chart window, or the forms that are built on the Visuals page.
    pub(super) fn gallery_use_chart(&mut self) {
        let Some(item) = every().nth(self.shell6.gallery.chart) else { return };
        self.active_tool = ActiveToolModal::None;
        match item {
            Item::Chart(id) => {
                let Some(card) = card_by_id(id) else { return };
                self.chart_use_card(card);
            }
            Item::Form(kind) => {
                self.shell6.charts_abc.selected = kind;
                self.shell6.charts_abc.open = true;
                self.activate_panel6(micro_parquet::shell6::Panel6::Visuals);
                // these forms are built in Visuals, not in the chart dialog
                self.chart_builder_next = false;
            }
        }
    }
}
