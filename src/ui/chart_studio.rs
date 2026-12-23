//! The chart studio (Phase 7 C2): the Charts menu's dialogs and the studio controls beside the chart.
//! "New chart…" opens the gallery (cards grouped by the question they answer, and "Suggest a chart");
//! "Save chart…" and "Open saved chart…" keep named charts in `portable_data/charts/<name>.json`; the
//! extra studio controls (shape, titles, highlight, reference lines, measures, facet) are the sections
//! under the Phase 6 controls of the Chart tab.

use crate::ui::chart::ChartRects;
use crate::ui::prelude::*;
use micro_parquet::charts::gallery::{apply_card, cards_for, fit_columns, Card, Question};
use micro_parquet::charts::data::ChartData;
use micro_parquet::charts::library;
use micro_parquet::charts::spec::{ChartAgg, ChartKind, ChartSpec, MeasureSpec, RefLine, Stack, Status, Transform};
#[cfg(feature = "banking")]
use micro_parquet::charts::templates::Template;
use micro_parquet::charts::suggest::{looks_ordered, suggest, ColKind, SuggestCol, SuggestFlags, Suggestion};
use micro_parquet::charts::thumbnail::paint_thumbnail;

/// What the gallery drew (the render tests read it).
#[derive(Clone, Debug, Default)]
pub struct GalleryRects {
    pub window: Option<egui::Rect>,
    pub cards: Vec<(String, egui::Rect)>,
    pub columns: Vec<(String, egui::Rect)>,
    pub suggest: Option<egui::Rect>,
    pub use_suggestion: Option<egui::Rect>,
    pub waterfall_box: Option<egui::Rect>,
    pub close: Option<egui::Rect>,
    /// The banking template cards (by template id).
    pub templates: Vec<(String, egui::Rect)>,
    /// R14: the cards of the extended forms (by form label).
    pub forms: Vec<(String, egui::Rect)>,
}

/// State of the gallery dialog.
#[derive(Default)]
pub struct ChartGalleryState {
    /// The columns picked for "Suggest a chart".
    pub picked: Vec<String>,
    pub change_between_totals: bool,
    pub suggestion: Option<Result<Suggestion, String>>,
    pub rects: GalleryRects,
    /// Why a template could not be applied (plain words), shown under the cards.
    pub template_message: Option<String>,
}

/// State of the "Save chart…" dialog.
#[derive(Default)]
pub struct ChartSaveState {
    pub name: String,
    pub confirm_replace: bool,
    pub message: Option<(bool, String)>,
    pub rects: Vec<(String, egui::Rect)>,
}

/// State of the "Open saved chart…" dialog.
#[derive(Default)]
pub struct ChartOpenState {
    pub items: Vec<(String, std::path::PathBuf)>,
    pub message: Option<(bool, String)>,
    pub confirm_delete: Option<String>,
    pub rects: Vec<(String, egui::Rect)>,
}

/// One saved chart in the chart book dialog.
#[derive(Clone, Debug)]
pub struct BookEntry {
    pub name: String,
    pub spec: Option<ChartSpec>,
    /// Why it cannot go in the book (columns the tab lacks, a damaged file).
    pub problem: Option<String>,
    pub checked: bool,
}

/// A chart that is already calculated (a chart tab or the studio chart): the book writes it as it is.
#[derive(Clone)]
pub struct BookSnap {
    pub name: String,
    pub data: ChartData,
    /// How its numbers are written (its own scale and decimals; the book is always light).
    pub opts: micro_parquet::charts::layout::LayoutOpts,
    pub checked: bool,
}

/// State of the "Chart book (HTML)…" dialog.
#[derive(Default)]
pub struct ChartBookState {
    /// Every open chart tab and the studio chart, already calculated, in the order of the book.
    pub snaps: Vec<BookSnap>,
    /// Saved charts that fit the active tab (calculated again on it; unticked at first).
    pub entries: Vec<BookEntry>,
    pub title: String,
    pub message: Option<(bool, String)>,
    pub rects: Vec<(String, egui::Rect)>,
    /// Tests: write here instead of asking for a file.
    pub path_override: Option<std::path::PathBuf>,
}

fn is_number_dtype(dt: &polars::prelude::DataType) -> bool {
    dt.is_numeric() || matches!(dt, polars::prelude::DataType::Decimal(..))
}

impl MicroParquetApp {
    /// The columns of the active tab as the suggestion rules see them.
    pub(crate) fn chart_suggest_columns(&self) -> Vec<SuggestCol> {
        let Some(tab) = self.tabs.get(self.active_tab) else { return Vec::new() };
        tab.cached_slice
            .get_columns()
            .iter()
            .map(|c| {
                let name = c.name().to_string();
                let dt = c.dtype();
                let kind = if is_number_dtype(dt) {
                    ColKind::Number
                } else if matches!(dt, polars::prelude::DataType::Date | polars::prelude::DataType::Datetime(_, _)) {
                    ColKind::Date
                } else {
                    ColKind::Text
                };
                let ordered = kind == ColKind::Text && {
                    let sample: Vec<String> = c.iter().take(50).map(|v| v.get_str().map(str::to_string).unwrap_or_default()).collect();
                    looks_ordered(&name, &sample)
                };
                SuggestCol { name, kind, ordered }
            })
            .collect()
    }

    // ----------------------------------------------------------------------------- the gallery

    pub(crate) fn open_chart_gallery(&mut self) {
        self.chart_gallery = ChartGalleryState::default();
        self.active_tool = ActiveToolModal::ChartGallery;
        // v6 V1: only the Visuals page's "More charts…" sends the card to a visual (it sets this after opening)
        self.shell6.visuals_page.gallery_for = None;
    }

    /// Takes a card: the form, laid out as the card says, on the columns the tab has; the studio shows it.
    pub(crate) fn chart_use_card(&mut self, card: &Card) {
        if let Some(id) = self.shell6.visuals_page.gallery_for.take() {
            // v6 V1: the card's form goes on the visual, which keeps its own fields
            self.visual_edit(id, format!("Chart type {}", card.name), |s| {
                if micro_parquet::charts::visual::is_combo(s) {
                    micro_parquet::charts::visual::set_type(s, micro_parquet::charts::visual::VisualType::Column, None)?;
                }
                apply_card(s, card);
                Ok(true)
            });
            return;
        }
        self.chart_attach_tab_pub();
        let cols = self.chart_suggest_columns();
        let mut spec = self.chart.spec.clone();
        apply_card(&mut spec, card);
        fit_columns(&mut spec, &cols);
        self.chart_set_spec(spec);
        self.open_chart_builder();
        self.status_message = format!("Chart: {}.", card.name);
    }

    /// Takes a suggestion: its form and the columns that play each part.
    pub(crate) fn chart_use_suggestion(&mut self, s: &Suggestion) {
        self.chart_attach_tab_pub();
        let mut spec = self.chart.spec.clone();
        spec.kind = s.kind;
        spec.stack = s.stack;
        spec.horizontal = s.horizontal;
        spec.by_value = s.by_value;
        spec.stepped = false;
        spec.category = s.category.clone();
        spec.series = s.series.clone();
        spec.value = s.value.clone();
        spec.agg = if s.value.is_some() { ChartAgg::Sum } else { ChartAgg::Count };
        spec.weight = None;
        spec.measures.clear();
        spec.size = None;
        if s.kind == ChartKind::Heatmap {
            spec.measures = vec![MeasureSpec { column: spec.value.clone(), agg: spec.agg, weight: None, label: String::new(), transform: Transform::ShareOfSeries, pct: false, time: None }];
        }
        if s.keep_order && !s.by_value && spec.order.is_natural() {
            // dates, months and the like sort naturally; an ordered text column keeps its natural order too
            spec.order = micro_parquet::sort_lists::SortOrder::Natural;
        }
        self.chart_set_spec(spec);
        self.open_chart_builder();
        self.status_message = format!("Chart: {} ({})", s.kind.label(), s.reason);
    }

    pub(crate) fn render_chart_gallery_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let tk = *theme::tokens(self.dark_mode);
        let dark = self.dark_mode;
        let mut close = false;
        let mut rects = GalleryRects::default();
        let mut take_card: Option<&'static Card> = None;
        let mut take_extended: Option<crate::ui::charts_abc::ExtendedChartKind> = None;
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
        let title = format!("{}  New chart", theme::ph::CHART_BAR);
        let out = theme::modal(&title).default_width(theme::CHART_GALLERY_W).show(ctx, |d| {
            d.body(|ui| {
                ui.label(egui::RichText::new("Pick the question your chart answers. Each card says when to use that chart and when not to.").color(tk.ink2));
                ui.add_space(theme::SPACE_S);
                // ------------------------------------------------ Suggest a chart
                ui.label(theme::semibold("Suggest a chart"));
                ui.label(egui::RichText::new("Pick the columns you want to chart; the studio proposes a form and says why.").size(theme::TEXT_LABEL).color(tk.muted));
                ui.horizontal_wrapped(|ui| {
                    for c in &columns {
                        let on = picked.contains(&c.name);
                        let kind = match c.kind {
                            ColKind::Number => "number",
                            ColKind::Date => "date",
                            ColKind::Text => {
                                if c.ordered {
                                    "ordered text"
                                } else {
                                    "text"
                                }
                            }
                        };
                        let r = ui.selectable_label(on, format!("{} \u{b7} {}", c.name, kind));
                        rects.columns.push((c.name.clone(), r.rect));
                        if r.clicked() {
                            if on {
                                picked.retain(|p| *p != c.name);
                            } else {
                                picked.push(c.name.clone());
                            }
                        }
                    }
                });
                ui.horizontal(|ui| {
                    let r = crate::ui::kit::controls::checkbox(ui, &mut change, "A signed change between two totals (a bridge)");
                    rects.waterfall_box = Some(r.rect);
                    let b = ui.button("Suggest");
                    rects.suggest = Some(b.rect);
                    if b.clicked() {
                        run_suggest = true;
                    }
                });
                match &suggestion {
                    Some(Ok(s)) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(theme::semibold(format!("{}.", s.kind.label())));
                            ui.label(egui::RichText::new(&s.reason).color(tk.ink2));
                            let b = ui.button("Use this chart");
                            rects.use_suggestion = Some(b.rect);
                            if b.clicked() {
                                use_suggestion = true;
                            }
                        });
                    }
                    Some(Err(e)) => {
                        ui.label(egui::RichText::new(e).color(tk.danger));
                    }
                    None => {}
                }
                ui.add_space(theme::SPACE_M);
                // ------------------------------------------------ the cards, by question
                for q in Question::all() {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(theme::semibold(q.title()));
                        ui.label(egui::RichText::new(q.asks()).color(tk.muted));
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_M, theme::SPACE_M);
                        for card in cards_for(*q) {
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(theme::CHART_CARD_W, theme::CHART_CARD_H), egui::Sense::click());
                            let hover = resp.hovered();
                            ui.painter().rect(rect, theme::RADIUS_PANEL, tk.surface, egui::Stroke::new(theme::CHART_GRID_PX, if hover { tk.accent } else { tk.border }), egui::StrokeKind::Middle);
                            let thumb = egui::Rect::from_min_size(rect.min + egui::vec2(theme::SPACE_S, theme::SPACE_S), egui::vec2(rect.width() - 2.0 * theme::SPACE_S, theme::CHART_THUMB_H));
                            paint_thumbnail(&ui.painter_at(rect), thumb, card.kind, card.stack, card.horizontal, dark);
                            let mut y = thumb.bottom() + theme::SPACE_S;
                            let text_w = rect.width() - 2.0 * theme::SPACE_S;
                            let name = ui.painter().layout(card.name.to_string(), egui::FontId::new(theme::TEXT_BASE, theme::family_semibold()), tk.ink, text_w);
                            let nh = name.size().y;
                            ui.painter().galley(egui::pos2(rect.left() + theme::SPACE_S, y), name, tk.ink);
                            y += nh + theme::SPACE_XS;
                            for (lead, text) in [("Use it when ", card.use_when), ("Avoid it when ", card.avoid_when)] {
                                let g = ui.painter().layout(format!("{}{}", lead, text), egui::FontId::new(theme::TEXT_LABEL, egui::FontFamily::Proportional), tk.ink2, text_w);
                                let gh = g.size().y;
                                ui.painter().galley(egui::pos2(rect.left() + theme::SPACE_S, y), g, tk.ink2);
                                y += gh + theme::SPACE_XS;
                            }
                            rects.cards.push((card.id.to_string(), rect));
                            if card.kind.html_only() {
                                ui.painter().text(egui::pos2(rect.right() - theme::SPACE_S, rect.top() + theme::SPACE_S), egui::Align2::RIGHT_TOP, "HTML", egui::FontId::new(theme::TEXT_LABEL, egui::FontFamily::Proportional), tk.muted);
                            }
                            if resp.clicked() {
                                take_card = Some(card);
                            }
                        }
                    });
                }
                #[cfg(feature = "banking")]
                {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(theme::semibold("Banking templates"));
                        ui.label(egui::RichText::new("The chart a banker would draw from a tool's result, with the finding as its title. Open the tool's result tab, then click its card (greyed cards do not fit this tab).").color(tk.muted));
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_M, theme::SPACE_M);
                        for tpl in Template::all() {
                            let fits_tab = *tpl == Template::YieldCurves || template_fits.contains(tpl);
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(theme::CHART_CARD_W, theme::CHART_TEMPLATE_CARD_H), egui::Sense::click());
                            let hover = resp.hovered() && fits_tab;
                            ui.painter().rect(rect, theme::RADIUS_PANEL, tk.surface, egui::Stroke::new(theme::CHART_GRID_PX, if hover { tk.accent } else { tk.border }), egui::StrokeKind::Middle);
                            let text_w = rect.width() - 2.0 * theme::SPACE_S;
                            let ink = if fits_tab { tk.ink } else { tk.muted };
                            let mut y = rect.top() + theme::SPACE_S;
                            for (text, font, colour) in [
                                (tpl.name().to_string(), egui::FontId::new(theme::TEXT_BASE, theme::family_semibold()), ink),
                                (format!("From: {}", tpl.source()), egui::FontId::new(theme::TEXT_LABEL, egui::FontFamily::Proportional), tk.ink2),
                                (tpl.form().to_string(), egui::FontId::new(theme::TEXT_LABEL, egui::FontFamily::Proportional), tk.ink2),
                                (format!("Use it when {}", tpl.use_when()), egui::FontId::new(theme::TEXT_LABEL, egui::FontFamily::Proportional), tk.ink2),
                                (format!("Avoid it when {}", tpl.avoid_when()), egui::FontId::new(theme::TEXT_LABEL, egui::FontFamily::Proportional), tk.ink2),
                            ] {
                                let g = ui.painter().layout(text, font, if fits_tab { colour } else { tk.muted }, text_w);
                                let gh = g.size().y;
                                ui.painter().galley(egui::pos2(rect.left() + theme::SPACE_S, y), g, colour);
                                y += gh + theme::SPACE_XS;
                            }
                            rects.templates.push((tpl.id().to_string(), rect));
                            if resp.clicked() {
                                take_template = Some(*tpl);
                            }
                        }
                    });
                    if let Some(m) = &template_message {
                        ui.add(egui::Label::new(egui::RichText::new(m).color(tk.danger)).wrap());
                    }
                }
                // R14: the extended forms sit in the same gallery; a click opens that form in the Visuals panel
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(theme::semibold("More chart forms"));
                    ui.label(egui::RichText::new("Combo, Funnel, Pareto and more. Click one to build it in Visuals, then send it to a dashboard or the report.").color(tk.muted));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_M, theme::SPACE_M);
                    for kind in crate::ui::charts_abc::ExtendedChartKind::all() {
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(theme::CHART_CARD_W, theme::CHART_FORM_CARD_H), egui::Sense::click());
                        ui.painter().rect(rect, theme::RADIUS_PANEL, tk.surface, egui::Stroke::new(theme::CHART_GRID_PX, if resp.hovered() { tk.accent } else { tk.border }), egui::StrokeKind::Middle);
                        let text_w = rect.width() - 2.0 * theme::SPACE_S;
                        let name = ui.painter().layout(kind.label().to_string(), egui::FontId::new(theme::TEXT_BASE, theme::family_semibold()), tk.ink, text_w);
                        let nh = name.size().y;
                        ui.painter().galley(rect.min + egui::vec2(theme::SPACE_S, theme::SPACE_S), name, tk.ink);
                        let g = ui.painter().layout(kind.blurb().to_string(), egui::FontId::new(theme::TEXT_LABEL, egui::FontFamily::Proportional), tk.ink2, text_w);
                        ui.painter().galley(rect.min + egui::vec2(theme::SPACE_S, theme::SPACE_S + nh + theme::SPACE_XS), g, tk.ink2);
                        rects.forms.push((kind.label().to_string(), rect));
                        if resp.clicked() {
                            take_extended = Some(kind);
                        }
                    }
                });
            });
            d.footer(|ui| {
                let b = ui.button("Close");
                rects.close = Some(b.rect);
                if b.clicked() {
                    close = true;
                }
            });
        });
        rects.window = out.map(|o| o.response.rect);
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
        if let Some(card) = take_card {
            self.chart_use_card(card);
            close = true;
        }
        if let Some(kind) = take_extended {
            self.shell6.charts_abc.selected = kind;
            self.shell6.charts_abc.open = true;
            self.activate_panel6(micro_parquet::shell6::Panel6::Visuals);
            // these forms are built in Visuals, not in the chart dialog
            self.chart_builder_next = false;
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

    // ---------------------------------------------------------------------- save and open

    pub(crate) fn charts_dir(&self) -> std::path::PathBuf {
        self.paths.root_dir.join("charts")
    }

    pub(crate) fn open_chart_save(&mut self) {
        self.chart_attach_tab_pub();
        let name = match self.chart.data.as_ref() {
            Some(d) if self.chart.spec.title.trim().is_empty() && self.chart.spec.takeaway.trim().is_empty() => micro_parquet::charts::layout::auto_title(d),
            _ => {
                if !self.chart.spec.takeaway.trim().is_empty() {
                    self.chart.spec.takeaway.clone()
                } else {
                    self.chart.spec.title.clone()
                }
            }
        };
        self.chart_save = ChartSaveState { name, ..Default::default() };
        self.active_tool = ActiveToolModal::ChartSave;
    }

    pub(crate) fn render_chart_save_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let tk = *theme::tokens(self.dark_mode);
        let mut close = false;
        let mut save = false;
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let mut name = self.chart_save.name.clone();
        let confirm = self.chart_save.confirm_replace;
        let message = self.chart_save.message.clone();
        let dir = self.charts_dir();
        let title = format!("{}  Save chart", theme::ph::FLOPPY_DISK);
        theme::modal(&title).default_width(theme::DIALOG_W_SORT).show(ctx, |d| {
            d.body(|ui| {
                ui.label(format!("Saved in {}", dir.display()));
                ui.horizontal(|ui| {
                    ui.label("Name");
                    let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(theme::PDF_TITLE_FIELD_W));
                    rects.push(("Name".to_string(), r.rect));
                });
                if confirm {
                    ui.label(egui::RichText::new("A chart with this name is saved already. Save again to replace it.").color(tk.warning));
                }
                if let Some((bad, m)) = &message {
                    ui.label(egui::RichText::new(m).color(if *bad { tk.danger } else { tk.success }));
                }
            });
            d.footer(|ui| {
                ui.horizontal(|ui| {
                    let b = theme::primary_button(ui, if confirm { "Replace" } else { "Save" });
                    rects.push(("Save".to_string(), b.rect));
                    if b.clicked() {
                        save = true;
                    }
                    let b = ui.button("Cancel");
                    rects.push(("Cancel".to_string(), b.rect));
                    if b.clicked() {
                        close = true;
                    }
                });
            });
        });
        if name != self.chart_save.name {
            self.chart_save.name = name.clone();
            self.chart_save.confirm_replace = false;
        }
        if save {
            if library::exists(&dir, &name) && !self.chart_save.confirm_replace {
                self.chart_save.confirm_replace = true;
            } else {
                match library::save_chart(&dir, &name, &self.chart.spec) {
                    Ok(p) => {
                        self.status_message = format!("Chart saved: {}", p.display());
                        close = true;
                    }
                    Err(e) => self.chart_save.message = Some((true, format!("{:#}", e))),
                }
            }
        }
        self.chart_save.rects = rects;
        ModalOutcome { close, step: None }
    }

    pub(crate) fn open_chart_open(&mut self) {
        self.chart_open = ChartOpenState { items: library::list_charts(&self.charts_dir()), ..Default::default() };
        self.active_tool = ActiveToolModal::ChartOpen;
    }

    /// Opens a saved chart on the active tab; a chart that uses columns the tab does not have is refused, naming them.
    pub(crate) fn chart_open_named(&mut self, path: &std::path::Path) -> Result<String, String> {
        let (name, spec) = library::load_chart(path).map_err(|e| format!("{:#}", e))?;
        let avail = self.tabs.get(self.active_tab).map(|t| t.available_columns()).unwrap_or_default();
        let missing = library::missing_columns(&spec, &avail);
        if !missing.is_empty() {
            return Err(format!("The chart '{}' uses column(s) this tab does not have: {}. Open it on the tab it was made for.", name, missing.join(", ")));
        }
        self.chart_attach_tab_pub();
        self.chart_set_spec(spec);
        self.open_chart_builder();
        Ok(name)
    }

    pub(crate) fn render_chart_open_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let tk = *theme::tokens(self.dark_mode);
        let mut close = false;
        let mut open: Option<std::path::PathBuf> = None;
        let mut delete: Option<(String, std::path::PathBuf)> = None;
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let items = self.chart_open.items.clone();
        let message = self.chart_open.message.clone();
        let dir = self.charts_dir();
        let title = format!("{}  Open saved chart", theme::ph::FOLDER_OPEN);
        theme::modal(&title).default_width(theme::DIALOG_W_SORT).show(ctx, |d| {
            d.body(|ui| {
                ui.label(egui::RichText::new(format!("Charts in {}", dir.display())).color(tk.muted));
                if items.is_empty() {
                    ui.label("No saved chart yet. Make one in the Chart tab and choose \"Save chart\u{2026}\".");
                }
                for (name, path) in &items {
                    ui.horizontal(|ui| {
                        let b = ui.button("Open");
                        rects.push((format!("Open {name}"), b.rect));
                        if b.clicked() {
                            open = Some(path.clone());
                        }
                        let b = ui.button("Delete");
                        rects.push((format!("Delete {name}"), b.rect));
                        if b.clicked() {
                            delete = Some((name.clone(), path.clone()));
                        }
                        ui.label(name);
                    });
                }
                if let Some(n) = &self.chart_open.confirm_delete {
                    ui.label(egui::RichText::new(format!("Delete '{}'? Click Delete again to confirm.", n)).color(tk.warning));
                }
                if let Some((bad, m)) = &message {
                    ui.add(egui::Label::new(egui::RichText::new(m).color(if *bad { tk.danger } else { tk.success })).wrap());
                }
            });
            d.footer(|ui| {
                let b = ui.button("Close");
                rects.push(("Close".to_string(), b.rect));
                if b.clicked() {
                    close = true;
                }
            });
        });
        if let Some((name, path)) = delete {
            if self.chart_open.confirm_delete.as_deref() == Some(name.as_str()) {
                match std::fs::remove_file(&path) {
                    Ok(()) => {
                        self.chart_open.items = library::list_charts(&dir);
                        self.chart_open.message = Some((false, format!("Deleted '{}'.", name)));
                    }
                    Err(e) => self.chart_open.message = Some((true, format!("Could not delete {}: {}", path.display(), e))),
                }
                self.chart_open.confirm_delete = None;
            } else {
                self.chart_open.confirm_delete = Some(name);
            }
        }
        if let Some(path) = open {
            match self.chart_open_named(&path) {
                Ok(name) => {
                    self.status_message = format!("Chart '{}' opened in the Chart tab.", name);
                    close = true;
                }
                Err(e) => self.chart_open.message = Some((true, e)),
            }
        }
        self.chart_open.rects = rects;
        ModalOutcome { close, step: None }
    }

    // ------------------------------------------------------------------------------- chart book

    /// Charts ▸ "Chart book (HTML)…": every open chart tab and the studio chart, ticked, as they are on screen;
    /// then the saved charts that fit the active tab, unticked.
    pub(crate) fn open_chart_book(&mut self) {
        let mut snaps: Vec<BookSnap> = Vec::new();
        for t in &self.tabs {
            // a visual that still waits for a field has nothing to print
            if let Some(info) = self.chart_tabs.get(&t.id).filter(|i| micro_parquet::charts::visual::missing(&i.data.spec).is_none()) {
                let data = info.data.clone();
                let opts = micro_parquet::charts::layout::LayoutOpts { dark: false, divisor: info.divisor, decimals: info.decimals, unit: info.unit.clone(), bare: false, colours: Some(info.data.spec.colour_map.clone()) };
                snaps.push(BookSnap { name: t.title.clone(), data, opts, checked: true });
            }
        }
        if !self.chart.busy {
            if let Ok((data, opts)) = self.chart_export_parts() {
                let name = format!("Studio chart: {}", micro_parquet::charts::layout::chart_title(&data));
                snaps.push(BookSnap { name, data, opts, checked: true });
            }
        }
        let avail = self.tabs.get(self.active_tab).map(|t| t.available_columns()).unwrap_or_default();
        let entries = library::list_charts(&self.charts_dir())
            .into_iter()
            .map(|(name, path)| match library::load_chart(&path) {
                Ok((_, spec)) => {
                    let missing = library::missing_columns(&spec, &avail);
                    let problem = (!missing.is_empty()).then(|| format!("this tab has no column {}", missing.join(", ")));
                    BookEntry { name, checked: false, spec: Some(spec), problem }
                }
                Err(e) => BookEntry { name, spec: None, problem: Some(format!("{:#}", e)), checked: false },
            })
            .collect();
        self.chart_book = ChartBookState { snaps, entries, title: "Charts".to_string(), ..Default::default() };
        self.active_tool = ActiveToolModal::ChartBook;
    }

    /// The saved charts ticked in the book dialog, each with how its numbers are written on the active tab.
    pub(crate) fn chart_book_selection(&self) -> Vec<(String, ChartSpec, micro_parquet::charts::layout::LayoutOpts)> {
        self.chart_book
            .entries
            .iter()
            .filter(|e| e.checked && e.problem.is_none())
            .filter_map(|e| {
                let spec = e.spec.clone()?;
                let scale = self.chart_scale(&spec);
                let opts = micro_parquet::charts::layout::LayoutOpts {
                    dark: false,
                    divisor: scale.map(|s| s.divisor).unwrap_or(1.0),
                    decimals: self.global_decimals,
                    unit: scale.as_ref().map(crate::ui::chart::scale_word).unwrap_or("").to_string(),
                    bare: false,
                    colours: Some(spec.colour_map.clone()),
                };
                Some((e.name.clone(), spec, opts))
            })
            .collect()
    }

    /// The ticked snapshots, in the book's order: written as they are.
    pub(crate) fn chart_book_snapshots(&self) -> Vec<(String, ChartData, micro_parquet::charts::layout::LayoutOpts)> {
        self.chart_book.snaps.iter().filter(|s| s.checked).map(|s| (s.name.clone(), s.data.clone(), s.opts.clone())).collect()
    }

    /// Sends the book to the worker: the snapshots as they are, and each ticked saved chart calculated over the whole tab.
    pub(crate) fn chart_book_write_to(&mut self, path: std::path::PathBuf) -> Result<(), String> {
        let charts = self.chart_book_selection();
        let snapshots = self.chart_book_snapshots();
        if charts.is_empty() && snapshots.is_empty() {
            return Err("Tick at least one chart for the book.".to_string());
        }
        let (source, steps) = match self.tabs.get(self.active_tab) {
            Some(tab) => {
                let exec = tab.exec_steps.min(tab.steps.len());
                (tab.source.clone(), tab.steps[..exec].to_vec())
            }
            None => return Err("Open a tab first: the book is written from the charts of the open tabs.".to_string()),
        };
        let req = micro_parquet::tab_jobs::ChartBookRequest {
            source,
            steps,
            temp_dir: self.paths.temp_dir.clone(),
            charts,
            snapshots,
            title: if self.chart_book.title.trim().is_empty() { "Charts".to_string() } else { self.chart_book.title.trim().to_string() },
            date: chrono::Local::now().format("%-d %B %Y").to_string(),
            path,
        };
        self.jobs.submit(JobKey::unique(JobKind::Export), "Writing the chart book", true, move |ctx| micro_parquet::tab_jobs::chart_book_job(req, ctx));
        Ok(())
    }

    pub(crate) fn render_chart_book_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let tk = *theme::tokens(self.dark_mode);
        let mut close = false;
        let mut write = false;
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let mut entries = self.chart_book.entries.clone();
        let mut snaps = self.chart_book.snaps.clone();
        let mut title = self.chart_book.title.clone();
        let mut swap: Option<(usize, usize)> = None;
        let message = self.chart_book.message.clone();
        let dir = self.charts_dir();
        let any = snaps.iter().any(|e| e.checked) || entries.iter().any(|e| e.checked && e.problem.is_none());
        let heading = format!("{}  Chart book (HTML)", theme::ph::FILES);
        theme::modal(&heading).default_width(theme::DIALOG_W_SORT).show(ctx, |d| {
            d.body(|ui| {
                ui.label(egui::RichText::new("One web page with the charts you have open, written exactly as they are on screen (their own scale, decimals and colours, in the light theme).").color(tk.muted));
                ui.horizontal(|ui| {
                    ui.label("Title");
                    let r = ui.add(egui::TextEdit::singleline(&mut title).desired_width(theme::CHART_REF_LABEL_W * 2.0));
                    rects.push(("Title".to_string(), r.rect));
                });
                ui.add_space(theme::SPACE_XS);
                ui.label(theme::semibold("Open charts"));
                if snaps.is_empty() {
                    ui.label(egui::RichText::new("No chart is open. Make one in the Chart tab, or choose \"Open as tab\", then come back.").color(tk.muted));
                }
                let last = snaps.len().saturating_sub(1);
                for (i, e) in snaps.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        let r = crate::ui::kit::controls::checkbox(ui, &mut e.checked, &e.name);
                        rects.push((format!("Snapshot {i}"), r.rect));
                        let b = ui.add_enabled(i > 0, egui::Button::new("\u{2191}")).on_hover_text("Move up");
                        rects.push((format!("Up {i}"), b.rect));
                        if b.clicked() {
                            swap = Some((i, i - 1));
                        }
                        let b = ui.add_enabled(i < last, egui::Button::new("\u{2193}")).on_hover_text("Move down");
                        rects.push((format!("Down {i}"), b.rect));
                        if b.clicked() {
                            swap = Some((i, i + 1));
                        }
                    });
                }
                ui.add_space(theme::SPACE_XS);
                ui.label(theme::semibold("Saved charts on the active tab"));
                ui.label(egui::RichText::new(format!("Calculated again on the active tab, so tick them only for the tab they were made for. Saved charts are in {}", dir.display())).size(theme::TEXT_LABEL).color(tk.muted));
                if entries.is_empty() {
                    ui.label(egui::RichText::new("No saved chart yet.").color(tk.muted));
                }
                for (i, e) in entries.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        let r = ui.add_enabled_ui(e.problem.is_none(), |ui| crate::ui::kit::controls::checkbox(ui, &mut e.checked, &e.name)).inner;
                        rects.push((format!("Chart {i}"), r.rect));
                        if let Some(p) = &e.problem {
                            ui.label(egui::RichText::new(format!("not used: {p}")).size(theme::TEXT_LABEL).color(tk.warning));
                        }
                    });
                }
                if let Some((bad, m)) = &message {
                    ui.add(egui::Label::new(egui::RichText::new(m).color(if *bad { tk.danger } else { tk.success })).wrap());
                }
            });
            d.footer(|ui| {
                let b = ui.add_enabled(any, egui::Button::new("Write chart book\u{2026}"));
                rects.push(("Write chart book".to_string(), b.rect));
                if b.clicked() {
                    write = true;
                }
                let b = ui.button("Close");
                rects.push(("Close".to_string(), b.rect));
                if b.clicked() {
                    close = true;
                }
            });
        });
        if let Some((a, b)) = swap {
            snaps.swap(a, b);
        }
        self.chart_book.snaps = snaps;
        self.chart_book.entries = entries;
        self.chart_book.title = title;
        if write {
            let name = format!("{}.html", micro_parquet::charts::echarts::file_stem(&self.chart_book.title));
            let picked = match self.chart_book.path_override.clone() {
                Some(p) => Some(p),
                None => rfd::FileDialog::new().add_filter("HTML page", &["html"]).set_file_name(&name).set_title("Save the chart book").save_file(),
            };
            if let Some(path) = picked {
                match self.chart_book_write_to(path) {
                    Ok(()) => {
                        self.status_message = "Writing the chart book\u{2026}".to_string();
                        close = true;
                    }
                    Err(e) => self.chart_book.message = Some((true, e)),
                }
            }
        }
        self.chart_book.rects = rects;
        ModalOutcome { close, step: None }
    }

    // ---------------------------------------------------------------------- studio controls

    /// The studio controls under the Phase 6 ones: shape, then Titles and look, Reference lines and
    /// Measures and panels (each a collapsing section). Changes go into `spec`; the caller saves them.
    pub(crate) fn studio_sections(&mut self, ui: &mut egui::Ui, spec: &mut ChartSpec, avail: &[String], numeric: &[String], rects: &mut ChartRects) {
        let tk = *theme::tokens(self.dark_mode);
        let names: Vec<String> = match self.chart.data.as_ref() {
            Some(d) if spec.series.is_some() => d.series.iter().filter(|s| !s.is_empty()).cloned().collect(),
            Some(d) => d.categories.clone(),
            None => Vec::new(),
        };
        let combo_w = theme::CHART_COMBO_W;
        // ---- the shape of the chosen form
        let shaped = matches!(spec.kind, ChartKind::Bar | ChartKind::Area | ChartKind::Line | ChartKind::Histogram | ChartKind::Bubble | ChartKind::Waterfall);
        if shaped {
            egui::Grid::new("chart_shape").num_columns(2).spacing(egui::vec2(theme::SPACE_M, theme::SPACE_XS)).show(ui, |ui| {
                if spec.kind == ChartKind::Bar {
                    ui.label("Layout");
                    let r = crate::ui::kit::controls::combo::from_id_salt("chart_layout").width(combo_w).selected_text(if spec.horizontal { "Bars (horizontal)" } else { "Columns" }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut spec.horizontal, false, "Columns");
                        ui.selectable_value(&mut spec.horizontal, true, "Bars (horizontal)");
                    });
                    rects.fields.push(("Layout".to_string(), r.response.rect));
                    ui.end_row();
                }
                if matches!(spec.kind, ChartKind::Bar | ChartKind::Area) {
                    ui.label("Series");
                    let text = match spec.stack {
                        Stack::Grouped => "Side by side",
                        Stack::Stacked => "Stacked",
                        Stack::Percent => "100% stacked",
                    };
                    let r = crate::ui::kit::controls::combo::from_id_salt("chart_stack").width(combo_w).selected_text(text).show_ui(ui, |ui| {
                        ui.selectable_value(&mut spec.stack, Stack::Grouped, "Side by side");
                        ui.selectable_value(&mut spec.stack, Stack::Stacked, "Stacked");
                        ui.selectable_value(&mut spec.stack, Stack::Percent, "100% stacked");
                    });
                    rects.fields.push(("Stack".to_string(), r.response.rect));
                    ui.end_row();
                }
                if spec.kind == ChartKind::Line {
                    ui.label("Line");
                    let r = crate::ui::kit::controls::checkbox(ui, &mut spec.stepped, "Stepped");
                    rects.fields.push(("Stepped".to_string(), r.rect));
                    ui.end_row();
                }
                if spec.kind == ChartKind::Histogram {
                    ui.label("Bins");
                    let mut bins = spec.bins.unwrap_or(micro_parquet::column_stats::HISTOGRAM_BINS);
                    let r = ui.add(egui::DragValue::new(&mut bins).range(2..=100).speed(0.2)); // not a size: a drag speed
                    rects.fields.push(("Bins".to_string(), r.rect));
                    spec.bins = Some(bins);
                    ui.end_row();
                }
                if spec.kind == ChartKind::Bubble {
                    ui.label("Size");
                    let shown = spec.size.as_ref().and_then(|m| m.column.clone()).unwrap_or_else(|| "(choose)".to_string());
                    let r = crate::ui::colpick::SearchCombo::from_id_salt("chart_size").width(combo_w).selected_text(shown).show_ui(ui, numeric.len(), |ui, pick_q| {
                        for c in numeric.iter().filter(|pick_c| crate::ui::colpick::hit(pick_q, pick_c)) {
                            if ui.selectable_label(spec.size.as_ref().and_then(|m| m.column.as_ref()) == Some(c), c).clicked() {
                                spec.size = Some(MeasureSpec { column: Some(c.clone()), ..Default::default() });
                            }
                        }
                    });
                    rects.fields.push(("Size".to_string(), r.response.rect));
                    ui.end_row();
                }
                if spec.kind == ChartKind::Waterfall {
                    ui.label("Steps");
                    let text = match spec.waterfall {
                        micro_parquet::charts::spec::WaterfallMode::StartStepsEnd => "First = start, last = end",
                        micro_parquet::charts::spec::WaterfallMode::StartSteps => "First = start, end calculated",
                    };
                    let r = crate::ui::kit::controls::combo::from_id_salt("chart_wf").width(combo_w).selected_text(text).show_ui(ui, |ui| {
                        ui.selectable_value(&mut spec.waterfall, micro_parquet::charts::spec::WaterfallMode::StartStepsEnd, "First = start, last = end");
                        ui.selectable_value(&mut spec.waterfall, micro_parquet::charts::spec::WaterfallMode::StartSteps, "First = start, end calculated");
                    });
                    rects.fields.push(("Waterfall steps".to_string(), r.response.rect));
                    ui.end_row();
                }
            });
        }
        // ---- titles and look
        let h = egui::CollapsingHeader::new("Titles and look").id_salt("chart_look").show(ui, |ui| {
            egui::Grid::new("chart_look_grid").num_columns(2).spacing(egui::vec2(theme::SPACE_M, theme::SPACE_XS)).show(ui, |ui| {
                for (label, key, field) in [("Title", "Title", &mut spec.title), ("Subtitle", "Subtitle", &mut spec.subtitle), ("Takeaway", "Takeaway", &mut spec.takeaway), ("Footnote", "Footnote", &mut spec.footnote)] {
                    ui.label(label);
                    let hint = if key == "Takeaway" { "replaces the title" } else { "automatic" };
                    let r = ui.add(egui::TextEdit::singleline(field).hint_text(hint).desired_width(theme::CHART_TEXT_FIELD_W));
                    rects.fields.push((key.to_string(), r.rect));
                    ui.end_row();
                }
                ui.label("Highlight");
                let shown = spec.highlight.clone().unwrap_or_else(|| "(none)".to_string());
                let r = crate::ui::kit::controls::combo::from_id_salt("chart_highlight").width(combo_w).selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut spec.highlight, None, "(none)");
                    for n in names.iter().take(60) {
                        ui.selectable_value(&mut spec.highlight, Some(n.clone()), n);
                    }
                });
                rects.fields.push(("Highlight".to_string(), r.response.rect));
                ui.end_row();
                // ---- text size: labels, ticks, axis names and legend (titles keep their size)
                ui.label("Text size");
                let r = crate::ui::kit::controls::combo::from_id_salt("chart_text_size").width(combo_w).selected_text(spec.text_size.label()).show_ui(ui, |ui| {
                    for z in micro_parquet::charts::spec::TextSize::all() {
                        ui.selectable_value(&mut spec.text_size, *z, z.label());
                    }
                });
                rects.fields.push(("Text size".to_string(), r.response.rect));
                ui.end_row();
                // ---- colours: clear the stored colour map and give the names the slots in their current order
                ui.label("Colours");
                let r = ui.button("Reset colours").on_hover_text("Clears the stored colours and the colours you picked, and gives the names the colours 1, 2, 3\u{2026} in their current order. House colours stay.");
                rects.fields.push(("Reset colours".to_string(), r.rect));
                if r.clicked() {
                    // done on the numbers the chart has now (after the calculation in progress, if there is one), not on `spec`
                    self.chart_reset_colours();
                    spec.colour_map = self.chart.spec.colour_map.clone();
                    ui.ctx().request_repaint();
                }
                ui.end_row();
                // ---- data labels: which, how many decimals, which unit, and the % of share views
                ui.label("Data labels");
                let r = crate::ui::kit::controls::combo::from_id_salt("chart_labels_mode").width(combo_w).selected_text(spec.labels.mode.label()).show_ui(ui, |ui| {
                    for m in micro_parquet::charts::spec::LabelMode::all() {
                        ui.selectable_value(&mut spec.labels.mode, *m, m.label());
                    }
                });
                rects.fields.push(("Data labels".to_string(), r.response.rect));
                ui.end_row();
                ui.label("Label decimals");
                let mut custom = spec.labels.decimals.is_some();
                let mut d = spec.labels.decimals.unwrap_or(self.global_decimals).min(4);
                ui.horizontal(|ui| {
                    let c = crate::ui::kit::controls::checkbox(ui, &mut custom, "");
                    rects.fields.push(("Label decimals set".to_string(), c.rect));
                    let r = ui.add_enabled(custom, egui::DragValue::new(&mut d).range(0..=4).speed(0.2)); // not a size: a drag speed
                    rects.fields.push(("Label decimals".to_string(), r.rect));
                    if !custom {
                        ui.label(egui::RichText::new("the view's").size(theme::TEXT_LABEL).color(tk.muted));
                    }
                });
                spec.labels.decimals = custom.then_some(d);
                ui.end_row();
                ui.label("Label unit");
                let r = crate::ui::kit::controls::combo::from_id_salt("chart_labels_unit").width(combo_w).selected_text(spec.labels.unit.label()).show_ui(ui, |ui| {
                    for u in micro_parquet::charts::spec::LabelUnit::all() {
                        ui.selectable_value(&mut spec.labels.unit, *u, u.label());
                    }
                });
                rects.fields.push(("Label unit".to_string(), r.response.rect));
                ui.end_row();
                ui.label("Percent labels");
                let r = crate::ui::kit::controls::checkbox(ui, &mut spec.labels.percent, "On share views");
                rects.fields.push(("Percent labels".to_string(), r.rect));
                ui.end_row();
                // ---- the value of each segment inside it, for stacked and 100% stacked columns and bars (Phase 8 W11)
                let stacked_bar = spec.kind == ChartKind::Bar && matches!(spec.stack, Stack::Stacked | Stack::Percent);
                ui.label("Segment labels");
                let r = ui.add_enabled_ui(stacked_bar, |ui| {
                    crate::ui::kit::controls::combo::from_id_salt("chart_segment_labels").width(combo_w).selected_text(if spec.inside_labels { "On" } else { "Off" }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut spec.inside_labels, false, "Off");
                        ui.selectable_value(&mut spec.inside_labels, true, "On");
                    })
                });
                rects.fields.push(("Segment labels".to_string(), r.response.rect));
                if !stacked_bar {
                    r.response.on_disabled_hover_text("Segment labels are for stacked and 100% stacked columns and bars. Choose Stacked or 100% stacked under Series.");
                }
                ui.end_row();
                if spec.inside_labels && stacked_bar {
                    ui.label("Hide below");
                    ui.horizontal(|ui| {
                        let r = ui.add(egui::DragValue::new(&mut spec.inside_min_pct).range(0.0..=50.0).speed(0.2).suffix(" % of the bar")); // not a size: a drag speed
                        rects.fields.push(("Hide below".to_string(), r.rect));
                    });
                    ui.end_row();
                }
                // ---- the chart's data printed with it, on a PDF page and in the HTML page (Phase 8 W11)
                let table_reason = spec.data_table_reason();
                ui.label("Data table");
                let r = ui.add_enabled_ui(table_reason.is_none(), |ui| {
                    crate::ui::kit::controls::combo::from_id_salt("chart_data_table").width(combo_w).selected_text(spec.data_table.label()).show_ui(ui, |ui| {
                        for d in micro_parquet::charts::spec::DataTable::all() {
                            ui.selectable_value(&mut spec.data_table, d, d.label());
                        }
                    })
                });
                rects.fields.push(("Data table".to_string(), r.response.rect));
                if let Some(why) = &table_reason {
                    r.response.on_disabled_hover_text(why.clone());
                }
                ui.end_row();
            });
            ui.label(egui::RichText::new("The takeaway is your sentence for the title. The rest of the chart is de-emphasised around the highlight.").size(theme::TEXT_LABEL).color(tk.muted));
        });
        rects.fields.push(("Titles and look".to_string(), h.header_response.rect));
        // ---- the colour of each item (Phase 8 W7): a swatch opens the picker
        {
            use micro_parquet::charts::colours::{colour_names_of, house, Colour};
            let item_names: Vec<String> = self.chart.data.as_ref().map(colour_names_of).unwrap_or_default();
            let cm = self.chart.data.as_ref().map(|d| d.spec.colour_map.clone()).unwrap_or_else(|| spec.colour_map.clone());
            let dark = self.dark_mode;
            let mut open_for: Option<String> = None;
            let h = egui::CollapsingHeader::new(format!("Colours ({})", item_names.len())).id_salt("chart_colours").show(ui, |ui| {
                if item_names.is_empty() {
                    ui.add(egui::Label::new(egui::RichText::new("This chart draws one colour for everything. Choose a Series to colour its items one by one.").size(theme::TEXT_LABEL).color(tk.muted)).wrap());
                }
                for (i, n) in item_names.iter().enumerate().take(24) {
                    ui.horizontal(|ui| {
                        let colour = cm.get(n).unwrap_or(Colour::Slot(i.min(micro_parquet::charts::tokens::SLOTS - 1)));
                        let (rect, r) = ui.allocate_exact_size(egui::vec2(theme::SWATCH, theme::SWATCH_LIST_H), egui::Sense::click());
                        ui.painter().rect_filled(rect, egui::epaint::CornerRadiusF32::same(theme::RADIUS_CONTROL), theme::hex(colour.hex(dark)));
                        ui.painter().rect_stroke(rect, egui::epaint::CornerRadiusF32::same(theme::RADIUS_CONTROL), theme::line(tk.border), egui::StrokeKind::Middle);
                        let r = r.on_hover_text("Pick the colour of this item");
                        rects.fields.push((format!("Colour of {}", n), r.rect));
                        if r.clicked() {
                            open_for = Some(n.clone());
                        }
                        ui.label(n);
                        let tag = if cm.pick_of(n).is_some() { "your pick" } else if house::lookup(n).is_some() { "house colour" } else { "" };
                        if !tag.is_empty() {
                            ui.label(egui::RichText::new(tag).size(theme::TEXT_LABEL).color(tk.muted));
                        }
                    });
                }
                if item_names.len() > 24 {
                    ui.label(egui::RichText::new(format!("\u{2026} and {} more: right-click a mark, then Colour\u{2026}", item_names.len() - 24)).size(theme::TEXT_LABEL).color(tk.muted));
                }
                if !item_names.is_empty() {
                    ui.label(egui::RichText::new("Right-click a mark and choose Colour\u{2026} to pick a colour too. Reset colours is under Titles and look.").size(theme::TEXT_LABEL).color(tk.muted));
                }
            });
            rects.fields.push(("Colours".to_string(), h.header_response.rect));
            if let Some(n) = open_for {
                self.open_colour_picker(crate::ui::colour_picker::PickTarget::Studio, &n);
            }
        }
        // ---- the values the chart keeps: tick lists of its fields, and filters on any column (Phase 8 W10)
        self.studio_filters_section(ui, spec, avail, rects);
        // ---- reference lines
        let h = egui::CollapsingHeader::new(format!("Reference lines ({})", spec.ref_lines.len())).id_salt("chart_refs").show(ui, |ui| {
            let mut remove: Option<usize> = None;
            for (i, rl) in spec.ref_lines.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    let r = ui.add(egui::DragValue::new(&mut rl.value).speed(0.1)); // not a size: a drag speed
                    rects.fields.push((format!("Line {i} value"), r.rect));
                    let r = ui.add(egui::TextEdit::singleline(&mut rl.label).hint_text("label").desired_width(theme::CHART_REF_LABEL_W));
                    rects.fields.push((format!("Line {i} label"), r.rect));
                    let r = crate::ui::kit::controls::combo::from_id_salt(("chart_ref_status", i)).width(theme::CHART_COMBO_NARROW_W).selected_text(rl.status.label()).show_ui(ui, |ui| {
                        for s in Status::all() {
                            ui.selectable_value(&mut rl.status, *s, s.label());
                        }
                    });
                    rects.fields.push((format!("Line {i} status"), r.response.rect));
                    let r = ui.button("Remove");
                    rects.fields.push((format!("Line {i} remove"), r.rect));
                    if r.clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                spec.ref_lines.remove(i);
            }
            let b = ui.button("Add reference line");
            rects.fields.push(("Add reference line".to_string(), b.rect));
            if b.clicked() {
                spec.ref_lines.push(RefLine { value: 0.0, label: String::new(), status: Status::Critical, panel: 0 });
            }
            ui.label(egui::RichText::new("A limit, minimum or outlier line: solid, in its status colour, with the status written beside it.").size(theme::TEXT_LABEL).color(tk.muted));
        });
        rects.fields.push(("Reference lines".to_string(), h.header_response.rect));
        // ---- notes on the chart (Phase 13)
        let cats: Vec<String> = self.chart.data.as_ref().map(|d| d.categories.clone()).unwrap_or_default();
        let h = egui::CollapsingHeader::new(format!("Notes ({})", spec.annotations.len())).id_salt("chart_notes").show(ui, |ui| {
            let mut remove: Option<usize> = None;
            for (i, n) in spec.annotations.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{}", i + 1));
                    let shown = if n.category.is_empty() { "Choose\u{2026}".to_string() } else { n.category.clone() };
                    let r = crate::ui::kit::controls::combo::from_id_salt(("chart_note_cat", i)).width(theme::CHART_COMBO_NARROW_W).selected_text(shown).show_ui(ui, |ui| {
                        // a note whose category is not on the chart now stays listed, so it can be seen and removed
                        if !n.category.is_empty() && !cats.contains(&n.category) {
                            let (keep, text) = (n.category.clone(), format!("{} (not on the chart now)", n.category));
                            ui.selectable_value(&mut n.category, keep, text);
                        }
                        for c in &cats {
                            ui.selectable_value(&mut n.category, c.clone(), c);
                        }
                    });
                    rects.fields.push((format!("Note {i} category"), r.response.rect));
                    let r = ui.add(egui::TextEdit::singleline(&mut n.text).hint_text("e.g. Policy rate cut").desired_width(theme::CHART_REF_LABEL_W));
                    rects.fields.push((format!("Note {i} text"), r.rect));
                    let r = ui.button("Remove");
                    rects.fields.push((format!("Note {i} remove"), r.rect));
                    if r.clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                spec.annotations.remove(i);
            }
            let full = spec.annotations.len() >= micro_parquet::charts::spec::MAX_NOTES;
            let b = ui.add_enabled(!full, egui::Button::new("Add note"));
            rects.fields.push(("Add note".to_string(), b.rect));
            if b.clicked() {
                spec.annotations.push(micro_parquet::charts::spec::ChartNote { category: cats.first().cloned().unwrap_or_default(), text: String::new() });
            }
            if full {
                ui.label(egui::RichText::new(format!("A chart carries at most {} notes.", micro_parquet::charts::spec::MAX_NOTES)).size(theme::TEXT_LABEL).color(tk.muted));
            }
            ui.label(egui::RichText::new("A numbered marker over the category, and the text under the chart. Notes go with the chart into PowerPoint, PDF, HTML and Excel (PowerPoint and Excel show the numbers in the footnote only).").size(theme::TEXT_LABEL).color(tk.muted));
        });
        rects.fields.push(("Notes".to_string(), h.header_response.rect));
        // ---- measures, panels and the facet
        let h = egui::CollapsingHeader::new(format!("Measures and panels ({})", spec.measure_list().len())).id_salt("chart_measures").show(ui, |ui| {
            egui::Grid::new("chart_measures_grid").num_columns(2).spacing(egui::vec2(theme::SPACE_M, theme::SPACE_XS)).show(ui, |ui| {
                ui.label("Show as");
                let cur = spec.measures.first().map(|m| m.transform).unwrap_or(Transform::None);
                let mut now = cur;
                let r = crate::ui::kit::controls::combo::from_id_salt("chart_transform").width(combo_w).selected_text(cur.label()).show_ui(ui, |ui| {
                    for t in [Transform::None, Transform::ShareOfTotal, Transform::ShareOfCategory, Transform::ShareOfSeries, Transform::RunningSum] {
                        ui.selectable_value(&mut now, t, t.label());
                    }
                });
                rects.fields.push(("Show as".to_string(), r.response.rect));
                if now != cur {
                    if spec.measures.is_empty() {
                        spec.measures = spec.measure_list();
                    }
                    spec.measures[0].transform = now;
                }
                ui.end_row();
                ui.label("Small multiples");
                let shown = spec.facet.clone().unwrap_or_else(|| "(none)".to_string());
                let parts = self.chart_date_parts();
                let groups = self.chart_model_groups();
                let warning = theme::tokens(self.dark_mode).warning;
                let r = crate::ui::colpick::SearchCombo::from_id_salt("chart_facet").width(combo_w).height(theme::CHART_PICKER_POPUP_H).selected_text(shown).show_ui(ui, avail.len(), |ui, q| {
                    if q.is_empty() {
                        ui.selectable_value(&mut spec.facet, None, "(none)");
                    }
                    for c in avail.iter().filter(|c| crate::ui::colpick::hit(q, c) && **c != spec.category && spec.series.as_deref() != Some(c.as_str()) && !spec.drill.iter().any(|l| l.name == **c)) {
                        ui.selectable_value(&mut spec.facet, Some(c.clone()), c);
                    }
                    // W2: a date part as the panels ("Open Date › Year")
                    if let Some(f) = crate::ui::chart::date_part_items(ui, &parts, spec.facet.as_deref()) {
                        spec.facet = Some(f.name.clone());
                        spec.facet_part = Some(f);
                    }
                    if let Some(f) = crate::ui::chart::model_items(ui, &groups, spec.facet.as_deref(), warning) {
                        spec.facet = Some(f.name.clone());
                        spec.facet_model = Some(f);
                    }
                });
                rects.fields.push(("Facet".to_string(), r.response.rect));
                ui.end_row();
            });
            // extra measures: each its own panel on the shared x-axis (never a second axis)
            let mut remove: Option<usize> = None;
            let n_extra = spec.measures.len().saturating_sub(1);
            for k in 0..n_extra {
                let m = &mut spec.measures[k + 1];
                ui.horizontal_wrapped(|ui| {
                    let shown = m.column.clone().unwrap_or_else(|| "(choose)".to_string());
                    let r = crate::ui::colpick::SearchCombo::from_id_salt(("chart_m_col", k)).width(combo_w).selected_text(shown).show_ui(ui, avail.len(), |ui, q| {
                        for c in avail.iter().filter(|c| crate::ui::colpick::hit(q, c)) {
                            ui.selectable_value(&mut m.column, Some(c.clone()), c);
                        }
                    });
                    rects.fields.push((format!("Measure {} column", k + 2), r.response.rect));
                    let r = crate::ui::kit::controls::combo::from_id_salt(("chart_m_agg", k)).width(theme::CHART_COMBO_NARROW_W).selected_text(m.agg.label()).show_ui(ui, |ui| {
                        for a in ChartAgg::all() {
                            ui.selectable_value(&mut m.agg, *a, a.label());
                        }
                    });
                    rects.fields.push((format!("Measure {} aggregation", k + 2), r.response.rect));
                    let r = ui.button("Remove");
                    rects.fields.push((format!("Measure {} remove", k + 2), r.rect));
                    if r.clicked() {
                        remove = Some(k + 1);
                    }
                });
            }
            if let Some(i) = remove {
                spec.measures.remove(i);
                if spec.measures.len() == 1 && spec.measures[0].transform == Transform::None {
                    spec.measures.clear();
                }
            }
            let b = ui.add_enabled(spec.measure_list().len() < micro_parquet::charts::tokens::MAX_PANELS, egui::Button::new("Add measure"));
            rects.fields.push(("Add measure".to_string(), b.rect));
            if b.clicked() {
                if spec.measures.is_empty() {
                    spec.measures = spec.measure_list();
                }
                let col = numeric.iter().find(|c| spec.value.as_ref() != Some(*c)).cloned().or_else(|| numeric.first().cloned());
                spec.measures.push(MeasureSpec { column: col, agg: ChartAgg::Sum, ..Default::default() });
            }
            ui.label(egui::RichText::new("Two measures of different scale become linked panels on one shared x-axis: there is no dual axis.").size(theme::TEXT_LABEL).color(tk.muted));
        });
        rects.fields.push(("Measures and panels".to_string(), h.header_response.rect));
        // ---- drill levels (W6)
        self.studio_drill_section(ui, spec, avail, rects);
        // the primary measure's column, aggregation and weight stay what the controls above say
        if !spec.measures.is_empty() {
            spec.measures[0].column = spec.value.clone();
            spec.measures[0].agg = spec.agg;
            spec.measures[0].time = spec.time;
            spec.measures[0].weight = spec.weight.clone();
        }
        // ---- advanced options: JSON merged over the ECharts option of the HTML page
        let label = if spec.advanced_json.trim().is_empty() { "Advanced options (HTML only)".to_string() } else { "Advanced options (HTML only, set)".to_string() };
        let h = egui::CollapsingHeader::new(label).id_salt("chart_advanced").show(ui, |ui| {
            ui.label(egui::RichText::new("JSON merged over the chart's ECharts option, for what the controls cannot do. It changes the HTML page only: the chart in the app and the Excel chart ignore it.").size(theme::TEXT_LABEL).color(tk.muted));
            let r = ui.add(egui::TextEdit::multiline(&mut spec.advanced_json).font(egui::TextStyle::Monospace).desired_rows(6).desired_width(f32::INFINITY).lock_focus(true).hint_text("{ \"legend\": { \"show\": false } }"));
            rects.fields.push(("Advanced options".to_string(), r.rect));
            match micro_parquet::charts::echarts::validate_advanced(&spec.advanced_json) {
                Ok(_) => {}
                Err(e) => {
                    ui.add(egui::Label::new(egui::RichText::new(format!("{:#}", e)).size(theme::TEXT_LABEL).color(tk.danger)).wrap());
                }
            }
            ui.horizontal(|ui| {
                let b = ui.add_enabled(!spec.advanced_json.is_empty(), egui::Button::new("Reset"));
                rects.fields.push(("Advanced reset".to_string(), b.rect));
                if b.clicked() {
                    spec.advanced_json.clear();
                }
            });
            ui.label(egui::RichText::new(format!("Every option is listed in the ECharts option reference: {}", micro_parquet::charts::echarts::ECHARTS_OPTION_REFERENCE)).size(theme::TEXT_LABEL).color(tk.muted));
        });
        rects.fields.push(("Advanced options header".to_string(), h.header_response.rect));
    }

}

impl MicroParquetApp {
    /// "Drill levels": the levels below the Category, in order (add, remove, move), and the one-click "Year › Quarter › Month
    /// › Day" when the Category is a date. A chart that cannot drill shows why instead of the section.
    fn studio_drill_section(&mut self, ui: &mut egui::Ui, spec: &mut ChartSpec, avail: &[String], rects: &mut ChartRects) {
        use micro_parquet::charts::spec::DrillLevel;
        use micro_parquet::dates::{DateFieldRef, DatePart};
        let tk = *theme::tokens(self.dark_mode);
        if let Some(why) = spec.kind.drill_reason() {
            let l = ui.add(egui::Label::new(egui::RichText::new(format!("Drill levels: {}", why)).size(theme::TEXT_LABEL).color(tk.muted)).wrap());
            rects.fields.push(("Drill levels hidden".to_string(), l.rect));
            return;
        }
        let parts = self.chart_date_parts();
        let groups = self.chart_model_groups();
        let warning = tk.warning;
        let shown = |l: &DrillLevel| match (&l.part, &l.model) {
            (Some(p), _) => micro_parquet::dates::picker_label(&p.column, p.part),
            (None, Some(m)) => m.picker(),
            _ => l.name.clone(),
        };
        let top = spec.drill.first().cloned().unwrap_or_else(|| DrillLevel { name: spec.category.clone(), part: spec.category_part.clone(), model: spec.category_model.clone() });
        let mut levels: Vec<DrillLevel> = if spec.drill.is_empty() { vec![top.clone()] } else { spec.drill.clone() };
        let before = levels.clone();
        let h = egui::CollapsingHeader::new(format!("Drill levels ({})", levels.len().saturating_sub(1))).id_salt("chart_drill").show(ui, |ui| {
            ui.label(egui::RichText::new(format!("1. {} (the Category)", shown(&top))).color(tk.muted));
            let (mut remove, mut up, mut down): (Option<usize>, Option<usize>, Option<usize>) = (None, None, None);
            let n = levels.len();
            for i in 1..n {
                ui.horizontal(|ui| {
                    ui.label(format!("{}. {}", i + 1, shown(&levels[i])));
                    let b = ui.add_enabled(i > 1, egui::Button::new("\u{2191}"));
                    rects.fields.push((format!("Level {} up", i + 1), b.rect));
                    if b.clicked() {
                        up = Some(i);
                    }
                    let b = ui.add_enabled(i + 1 < n, egui::Button::new("\u{2193}"));
                    rects.fields.push((format!("Level {} down", i + 1), b.rect));
                    if b.clicked() {
                        down = Some(i);
                    }
                    let b = ui.button("Remove");
                    rects.fields.push((format!("Level {} remove", i + 1), b.rect));
                    if b.clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = up {
                levels.swap(i, i - 1);
            }
            if let Some(i) = down {
                levels.swap(i, i + 1);
            }
            if let Some(i) = remove {
                levels.remove(i);
            }
            let used: Vec<String> = levels.iter().map(|l| l.name.clone()).collect();
            let r = crate::ui::colpick::SearchCombo::from_id_salt("chart_drill_add").width(theme::CHART_COMBO_W).height(theme::CHART_PICKER_POPUP_H).selected_text("Add a level\u{2026}").show_ui(ui, avail.len(), |ui, q| {
                for c in avail.iter().filter(|c| crate::ui::colpick::hit(q, c) && !used.contains(c) && spec.series.as_deref() != Some(c.as_str()) && spec.facet.as_deref() != Some(c.as_str())) {
                    if ui.selectable_label(false, c).clicked() {
                        levels.push(DrillLevel::column(c));
                    }
                }
                if let Some(f) = crate::ui::chart::date_part_items(ui, &parts, None) {
                    if !used.contains(&f.name) {
                        levels.push(DrillLevel::of_part(&f));
                    }
                }
                // M1: a lookup column as a level ("Region" then "Branch name")
                if let Some(f) = crate::ui::chart::model_items(ui, &groups, None, warning) {
                    if !used.contains(&f.name) {
                        levels.push(DrillLevel::of_model(&f));
                    }
                }
            });
            rects.fields.push(("Add a level".to_string(), r.response.rect));
            // a date Category: the whole hierarchy in one click
            let date_col = top.part.as_ref().map(|p| p.column.clone()).or_else(|| parts.iter().find(|f| f.column == top.name).map(|f| f.column.clone()));
            if let Some(col) = date_col {
                let b = ui.button("Year \u{203a} Quarter \u{203a} Month \u{203a} Day");
                rects.fields.push(("Date drill".to_string(), b.rect));
                if b.clicked() {
                    let cal = top.part.as_ref().map(|p| p.calendar).unwrap_or_else(|| self.calendar());
                    levels = [DatePart::Year, DatePart::Quarter, DatePart::Month, DatePart::DayOfMonth].into_iter().map(|p| DrillLevel::of_part(&DateFieldRef::new(&col, p, cal))).collect();
                }
            }
            ui.label(egui::RichText::new("Click a mark to go one level down; right-click it for Show rows. The breadcrumb above the chart goes back.").size(theme::TEXT_LABEL).color(tk.muted));
        });
        rects.fields.push(("Drill levels".to_string(), h.header_response.rect));
        if levels != before {
            let top_changed = levels.first() != before.first();
            // a single level is no drill; the Category stays what it is
            spec.set_drill(if levels.len() <= 1 { Vec::new() } else { levels });
            if top_changed {
                // the Category is now the date's first part: its labels have their own order
                if let Some(o) = spec.category_part.as_ref().and_then(|f| f.sort_order()) {
                    spec.order = o;
                    spec.by_value = false;
                }
            }
        }
    }
}
