//! The chart gallery: the prototype's `openChartGallery` ("All charts"), a large window of small cards, six in a row, under the
//! question each chart answers. A card's use and avoid lines show when the pointer rests on it.
//!
//! Under the prototype's groups stand what the app has besides: "Suggest a chart" and, in MicroParquet, the banking templates.

use super::{shell_colours, ShellColours};
use crate::ui::chart_studio::GalleryRects;
use crate::ui::charts_abc::ExtendedChartKind as Form;
use crate::ui::prelude::*;
use crate::ui::theme;
use micro_parquet::charts::gallery::{card_by_id, Card};
use micro_parquet::charts::suggest::{suggest, ColKind, SuggestCol, SuggestFlags};
#[cfg(feature = "banking")]
use micro_parquet::charts::templates::Template;
use micro_parquet::charts::thumbnail::paint_thumbnail_marks;

pub mod words {
    pub const TITLE: &str = "All charts";
    pub const HTML_ONLY: &str = "HTML only";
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
            Item::Chart("stacked"),
            Item::Chart("percent"),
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
            Item::Chart("area"),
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
        &[Item::Chart("donut"), Item::Chart("treemap"), Item::Chart("waterfall"), Item::Form(Form::Sunburst), Item::Form(Form::Funnel), Item::Chart("sankey"), Item::Form(Form::Marimekko), Item::Form(Form::Arc)],
    ),
    ("How are the values spread?", &[Item::Chart("histogram"), Item::Chart("box"), Item::Chart("heatmap"), Item::Form(Form::DotStrip), Item::Form(Form::Beeswarm)]),
    ("Do two things move together?", &[Item::Chart("scatter"), Item::Chart("bubble")]),
    ("One number", &[Item::Form(Form::Gauge)]),
    ("Maps", &[Item::Form(Form::ChoroplethMap), Item::Form(Form::FlowMap)]),
    ("Charts from a recipe", &[Item::Form(Form::Recipe)]),
];

/// The picture of a form that has no drawn thumbnail.
fn form_icon(f: Form) -> &'static str {
    use theme::ph;
    match f {
        Form::Combo => ph::CHART_LINE_UP,
        Form::Funnel => ph::FUNNEL,
        Form::Gauge => ph::GAUGE,
        Form::Radar => ph::PENTAGON,
        Form::Pareto => ph::CHART_LINE_DOWN,
        Form::SmallMultiples => ph::GRID_FOUR,
        Form::Sunburst => ph::SUN,
        Form::CalendarHeatmap => ph::CALENDAR_DOTS,
        Form::Candlestick => ph::CHART_BAR,
        Form::SlopeChart => ph::TREND_UP,
        Form::GanttTimeline => ph::KANBAN,
        Form::ChoroplethMap => ph::MAP_TRIFOLD,
        Form::Spine => ph::ALIGN_CENTER_HORIZONTAL,
        Form::SurplusDeficit => ph::PLUS_MINUS,
        Form::Lollipop => ph::CHART_BAR_HORIZONTAL,
        Form::Bump => ph::RANKING,
        Form::DotPlot => ph::BARBELL,
        Form::DotStrip => ph::DOTS_SIX,
        Form::Beeswarm => ph::CIRCLES_THREE,
        Form::FanChart => ph::BROADCAST,
        Form::Marimekko => ph::COLUMNS,
        Form::Arc => ph::RAINBOW,
        Form::FlowMap => ph::PATH,
        Form::Recipe => ph::SCROLL,
    }
}

/// A group's caption (`text-[11px] font-semibold uppercase tracking-wider pv-text-m mb-2`).
fn caption(ui: &mut egui::Ui, text: &str, c: &ShellColours) {
    let job = egui::text::LayoutJob::single_section(
        text.to_uppercase(),
        egui::TextFormat {
            font_id: egui::FontId::new(theme::GAL_CAPTION_PT, theme::family_semibold()),
            extra_letter_spacing: theme::CAPTION_TRACKING,
            color: c.muted,
            ..Default::default()
        },
    );
    ui.label(job);
    ui.add_space(theme::GAL_CAPTION_GAP);
}

fn line_h(size: f32) -> f32 {
    size * theme::GAL_LINE
}

/// The outline of a card; the border turns to the accent under the pointer.
fn card_box(ui: &mut egui::Ui, w: f32, h: f32, live: bool, c: &ShellColours) -> (egui::Rect, egui::Response) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let border = if live && resp.hovered() { c.accent } else { c.border };
    ui.painter().rect(rect, theme::GAL_CARD_RADIUS, c.surface, theme::line(border), egui::StrokeKind::Inside);
    (rect, resp)
}

/// A line of a card, cut with "\u{2026}" at the card's inner edge.
fn card_line(ui: &egui::Ui, at: egui::Pos2, w: f32, text: &str, font: egui::FontId, colour: egui::Color32) {
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), egui::TextFormat { font_id: font, color: colour, ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: w, max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
    let g = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(at, g, colour);
}

/// A chart's card (`p-2.5 rounded-lg border`): its picture, its name, and a small note when it has one.
fn chart_card(ui: &mut egui::Ui, w: f32, h: f32, item: Item, dark: bool, c: &ShellColours) -> (egui::Rect, egui::Response) {
    let (rect, resp) = card_box(ui, w, h, true, c);
    let inner = rect.shrink(theme::GAL_CARD_PAD);
    let thumb = egui::Rect::from_min_size(inner.min, egui::vec2(inner.width(), theme::GAL_THUMB_H));
    ui.painter().rect_filled(thumb, theme::GAL_THUMB_RADIUS, c.elevated);
    let (name, note, tip) = match item {
        Item::Chart(id) => match card_by_id(id) {
            Some(card) => {
                // drawn at the picture's own shape in the middle of the box
                let side = egui::Rect::from_center_size(thumb.center(), egui::vec2(thumb.height() * theme::GAL_THUMB_SHAPE, thumb.height()));
                paint_thumbnail_marks(&ui.painter_at(thumb), side.expand(theme::GAL_THUMB_BLEED), card.kind, card.stack, card.horizontal, dark);
                (card.name, card.kind.html_only().then_some(words::HTML_ONLY), format!("Use it when {}\nAvoid it when {}", card.use_when, card.avoid_when))
            }
            None => return (rect, resp),
        },
        Item::Form(f) => {
            ui.painter().text(thumb.center(), egui::Align2::CENTER_CENTER, form_icon(f), egui::FontId::proportional(theme::GAL_ICON_PT), c.accent);
            (f.label(), None, f.blurb().to_string())
        }
    };
    let y = thumb.bottom() + theme::GAL_THUMB_GAP;
    card_line(ui, egui::pos2(inner.left(), y), inner.width(), name, egui::FontId::new(theme::TEXT_CONTROL, theme::family_medium()), c.text);
    if let Some(note) = note {
        card_line(ui, egui::pos2(inner.left(), y + line_h(theme::TEXT_CONTROL)), inner.width(), note, egui::FontId::proportional(theme::GAL_NOTE_PT), c.warn);
    }
    (rect, resp.on_hover_text(tip))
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

impl MicroParquetApp {
    pub(crate) fn render_chart_gallery_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let c = shell_colours(self.dark_mode);
        let dark = self.dark_mode;
        let mut close = false;
        let mut rects = GalleryRects::default();
        let mut take: Option<Item> = None;
        let mut run_suggest = false;
        let mut use_suggestion = false;
        #[cfg(feature = "banking")]
        let mut take_template: Option<Template> = None;
        #[cfg(feature = "banking")]
        // slice-ok: template match is by column names
        let template_fits: Vec<Template> = self.tabs.get(self.active_tab).map(|t| micro_parquet::charts::templates::detect(&t.cached_slice)).unwrap_or_default();
        #[cfg(feature = "banking")]
        let template_message = self.chart_gallery.template_message.clone();
        let columns = self.chart_suggest_columns();
        let mut picked = self.chart_gallery.picked.clone();
        let mut change = self.chart_gallery.change_between_totals;
        let suggestion = self.chart_gallery.suggestion.clone();
        let screen = ctx.content_rect();
        // `w-[78vw] max-w-[1180px] h-[76vh] max-h-[820px]`
        let size = egui::vec2(
            (screen.width() * theme::SET_DIALOG_VW).min(theme::SET_DIALOG_MAX_W),
            (screen.height() * theme::SET_DIALOG_VH).min(theme::SET_DIALOG_MAX_H),
        );
        let mut open = true;
        // a gallery just opened starts at the top, not where the last one was left
        let just_opened = self.chart_gallery.rects.window.is_none();
        theme::dialog_scrim(ctx, words::TITLE, dark);
        theme::modal(words::TITLE).open(&mut open).show_prototype(ctx, size, (c.text, c.border, c.hover), |ui, inner| {
            let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(inner.y);
            if just_opened {
                area = area.vertical_scroll_offset(0.0);
            }
            area.show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::epaint::MarginF32::same(theme::GAL_PAD)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                    let cols = theme::GAL_COLS as f32;
                    let card_w = ((ui.available_width() - (cols - 1.0) * theme::GAL_GAP) / cols).floor();
                    let card_h = 2.0 * theme::GAL_CARD_PAD + theme::GAL_THUMB_H + theme::GAL_THUMB_GAP + line_h(theme::TEXT_CONTROL);
                    for (question, items) in GROUPS {
                        caption(ui, question, &c);
                        for row in items.chunks(theme::GAL_COLS) {
                            // a grid's row is as tall as its tallest card
                            let noted = row.iter().any(|i| matches!(i, Item::Chart(id) if card_by_id(id).is_some_and(|c| c.kind.html_only())));
                            let h = card_h + if noted { line_h(theme::GAL_NOTE_PT) } else { 0.0 };
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = theme::GAL_GAP;
                                for item in row {
                                    let (rect, resp) = chart_card(ui, card_w, h, *item, dark, &c);
                                    match item {
                                        Item::Chart(id) => rects.cards.push((id.to_string(), rect)),
                                        Item::Form(f) => rects.forms.push((f.label().to_string(), rect)),
                                    }
                                    if resp.clicked() {
                                        take = Some(*item);
                                    }
                                }
                            });
                            ui.add_space(theme::GAL_GAP);
                        }
                        ui.add_space(theme::GAL_GROUP_GAP - theme::GAL_GAP);
                    }
                    // ------------------------------------------------ Suggest a chart
                    caption(ui, words::SUGGEST, &c);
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
                        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                        ui.add_space(theme::GAL_GROUP_GAP);
                        caption(ui, words::TEMPLATES, &c);
                        ui.add(egui::Label::new(egui::RichText::new(words::TEMPLATES_NOTE).size(theme::TEXT_CONTROL).color(c.text2)).wrap());
                        ui.add_space(theme::GAL_GAP);
                        let h = 2.0 * theme::GAL_CARD_PAD + line_h(theme::TEXT_CONTROL) + line_h(theme::GAL_NOTE_PT);
                        for row in Template::all().chunks(theme::GAL_COLS) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = theme::GAL_GAP;
                                for tpl in row {
                                    let fits = *tpl == Template::YieldCurves || template_fits.contains(tpl);
                                    let (rect, resp) = card_box(ui, card_w, h, fits, &c);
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
                });
            });
        });
        close |= !open;
        rects.window = theme::dialog_report(ctx, words::TITLE).map(|r| r.window);
        rects.close = ctx.read_response(egui::Id::unique(("proto_close", words::TITLE))).map(|r| r.rect);
        self.chart_gallery.picked = picked;
        self.chart_gallery.change_between_totals = change;
        if run_suggest {
            let cols: Vec<SuggestCol> = self.chart_gallery.picked.iter().filter_map(|n| columns.iter().find(|c| c.name == *n).cloned()).collect();
            self.chart_gallery.suggestion = Some(suggest(&cols, SuggestFlags { change_between_totals: change }));
        }
        if use_suggestion {
            if let Some(Ok(s)) = self.chart_gallery.suggestion.clone() {
                self.chart_use_suggestion(&s);
                close = true;
            }
        }
        let card: Option<&'static Card> = match take {
            Some(Item::Chart(id)) => card_by_id(id),
            _ => None,
        };
        if let Some(card) = card {
            self.chart_use_card(card);
            close = true;
        }
        if let Some(Item::Form(kind)) = take {
            self.shell6.charts_abc.selected = kind;
            self.shell6.charts_abc.open = true;
            self.activate_panel6(micro_parquet::shell6::Panel6::Visuals);
            // these forms are built in Visuals, not in the chart dialog
            self.chart_builder_next = false;
            if kind == Form::Recipe {
                // the list of recipes takes this window's place
                self.active_tool = ActiveToolModal::ChartRecipes;
                self.chart_gallery.rects = rects;
                return ModalOutcome { close: false, step: None };
            }
            close = true;
        }
        #[cfg(feature = "banking")]
        if let Some(tpl) = take_template {
            match self.chart_apply_template(tpl) {
                Ok(_) => close = true,
                Err(e) => self.chart_gallery.template_message = Some(e),
            }
        }
        self.chart_gallery.rects = rects;
        ModalOutcome { close, step: None }
    }
}
