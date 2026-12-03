//! OB3a.3 + Live 6-Panel Shell: Shared 6-panel collapsible labelled rail, Home hub
//! (samples + general connectors), Measures panel (Stock/Flow/Ratio + live DAX formula tester),
//! Visuals shelf bar, and paginated Report studio (A4 Portrait/Landscape + PDF export),
//! shared by both Pivotry and MicroParquet.

use crate::ui::kit::{buttons, chips, nav};
use crate::ui::theme;
use crate::ui::tile;
use eframe::egui;
use micro_parquet::design::{active_palette, radius, spacing, stroke, type_scale};
use micro_parquet::formula_measures::FormulaEngine;
use micro_parquet::measures::{MeasureKind, MeasureMeta, TimePreset};
use micro_parquet::samples::SampleDataset;
use micro_parquet::shell6::{
    AppMode, Panel6, RailGroup, VisualFilter, RAIL_COLLAPSED_W, RAIL_EXPANDED_W,
};
use micro_parquet::workspace::View;

#[derive(Debug)]
pub struct Shell6Ui {
    pub active_panel: Panel6,
    pub mode: AppMode,
    pub rail_collapsed: bool,
    pub visual_filter: VisualFilter,
    pub report_portrait: bool,
    pub report_title: String,
    pub report_narrative: String,
    pub report_status: Option<String>,
    pub draft_measure: MeasureMeta,
    pub draft_folder: String,
    pub draft_rag_enabled: bool,
    pub draft_rag_red: String,
    pub draft_rag_green: String,
    pub draft_rag_higher_better: bool,
    pub formula_name: String,
    pub formula_input: String,
    pub formula_preview: Option<String>,
    pub formula_testing: bool,
    pub formula_engine: FormulaEngine,
    /// Raw formula text per saved measure name (persisted to `Model.formula_measures`).
    pub formula_sources: std::collections::BTreeMap<String, String>,
    /// `MeasureMeta` (folder, kind, time presets, RAG target band) per saved measure name.
    pub formula_metas: std::collections::BTreeMap<String, MeasureMeta>,
    pub report_live_values: std::collections::HashMap<String, String>,
    pub report_live_sig: String,
    pub report_live_loading: bool,
    pub connector_status: Option<String>,
    pub charts_abc: crate::ui::charts_abc::ChartsAbcUi,
}

impl Default for Shell6Ui {
    fn default() -> Self {
        Self {
            active_panel: Panel6::Home,
            mode: AppMode::Author,
            rail_collapsed: false,
            visual_filter: VisualFilter::All,
            report_portrait: true,
            report_title: format!("{} Executive Report", micro_parquet::edition::APP_NAME),
            report_narrative: "This report summarises {{row_count}} rows across {{col_count}} columns from the active dataset.".to_string(),
            report_status: None,
            draft_measure: MeasureMeta::default(),
            draft_folder: String::new(),
            draft_rag_enabled: false,
            draft_rag_red: "50".to_string(),
            draft_rag_green: "80".to_string(),
            draft_rag_higher_better: true,
            formula_name: "TotalValue".to_string(),
            formula_input: "SUM(revenue)".to_string(),
            formula_preview: None,
            formula_testing: false,
            formula_engine: FormulaEngine::new(),
            formula_sources: std::collections::BTreeMap::new(),
            formula_metas: std::collections::BTreeMap::new(),
            report_live_values: std::collections::HashMap::new(),
            report_live_sig: String::new(),
            report_live_loading: false,
            connector_status: None,
            charts_abc: crate::ui::charts_abc::ChartsAbcUi::default(),
        }
    }
}

impl Shell6Ui {
    /// Export all saved formula measures and their `MeasureMeta` for project serialization.
    pub fn export_formula_measures(&self) -> Vec<micro_parquet::model::SavedFormulaMeasure> {
        self.formula_sources
            .iter()
            .map(|(name, formula)| micro_parquet::model::SavedFormulaMeasure {
                name: name.clone(),
                formula: formula.clone(),
                meta: self.formula_metas.get(name).cloned().unwrap_or_default(),
            })
            .collect()
    }

    /// Restore saved formula measures and their `MeasureMeta` when opening a project.
    pub fn import_formula_measures(&mut self, saved: &[micro_parquet::model::SavedFormulaMeasure]) {
        self.formula_engine = FormulaEngine::new();
        self.formula_sources.clear();
        self.formula_metas.clear();
        self.report_live_values.clear();
        self.report_live_sig.clear();
        for m in saved {
            if self.formula_engine.define(m.name.clone(), &m.formula).is_ok() {
                self.formula_sources.insert(m.name.clone(), m.formula.clone());
                self.formula_metas.insert(m.name.clone(), m.meta.clone());
            }
        }
    }

    /// Build a `MeasureMeta` from the current draft controls (folder, kind, time presets, RAG target band).
    pub fn build_draft_meta(&self) -> MeasureMeta {
        let mut meta = self.draft_measure.clone();
        let f = self.draft_folder.trim();
        meta.folder = if f.is_empty() { None } else { Some(f.to_string()) };
        meta.target_band = if self.draft_rag_enabled {
            match (self.draft_rag_red.trim().parse::<f64>(), self.draft_rag_green.trim().parse::<f64>()) {
                (Ok(red), Ok(green)) => Some(micro_parquet::measures::RagBand {
                    red_threshold: red,
                    green_threshold: green,
                    higher_is_better: self.draft_rag_higher_better,
                }),
                _ => None,
            }
        } else {
            None
        };
        meta
    }
}

/// Actions triggered on the Measures panel (evaluated off the UI thread on the full table).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MeasuresAction {
    TestLive(String),
    MeasuresChanged,
}

/// Actions triggered by buttons on the Home panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HomeAction {
    OpenFile,
    OpenExcel,
    OpenJson,
    OpenHtml,
    PasteClipboard,
    AppendFolder,
    LoadSample { dataset: SampleDataset, auto_explore: bool },
    OpenPdf,
    InspectPdfLayout,
    ExploreActive,
    GoPanel(Panel6),
}

/// Actions triggered on the Report Studio panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReportStudioAction {
    ExportPdf,
}

pub fn panel_from_view(v: View) -> Panel6 {
    match v {
        View::Data => Panel6::Data,
        View::Model => Panel6::Model,
        View::Report => Panel6::Visuals,
        View::Dashboard => Panel6::DashboardStudio,
    }
}

pub fn view_for_panel(p: Panel6) -> Option<View> {
    match p {
        Panel6::Data => Some(View::Data),
        Panel6::Model => Some(View::Model),
        Panel6::Visuals => Some(View::Report),
        Panel6::DashboardStudio => Some(View::Dashboard),
        Panel6::Home | Panel6::Measures | Panel6::ReportStudio => None,
    }
}

fn panel_glyph(p: Panel6) -> &'static str {
    match p {
        Panel6::Home => theme::ph::HOUSE,
        Panel6::Data => theme::ph::TABLE,
        Panel6::Model => theme::ph::GRAPH,
        Panel6::Measures => theme::ph::CALCULATOR,
        Panel6::Visuals => theme::ph::CHART_BAR,
        Panel6::DashboardStudio => theme::ph::SQUARES_FOUR,
        Panel6::ReportStudio => theme::ph::FILE_TEXT,
    }
}

/// Renders the shared 6-panel left rail (labelled 168 px by default; collapses to 48 px icons).
pub fn render_rail6(ui: &mut egui::Ui, state: &mut Shell6Ui) {
    let _ = render_rail6_with_views(ui, state);
}

/// Renders the 6-panel rail and returns `(legacy_view_rects, clicked_panel)` so `MicroParquetApp`
/// can sync `Panel6` with `View` and preserve rail-rect tracking for UI tests.
pub fn render_rail6_with_views(
    ui: &mut egui::Ui,
    state: &mut Shell6Ui,
) -> (Vec<(View, egui::Rect)>, Option<Panel6>) {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let target_w = if state.rail_collapsed { RAIL_COLLAPSED_W } else { RAIL_EXPANDED_W };
    ui.set_min_width(target_w);
    ui.set_max_width(target_w);

    let mut view_rects: Vec<(View, egui::Rect)> = Vec::new();
    let mut clicked_panel: Option<Panel6> = None;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = spacing::XS;
        ui.horizontal(|ui| {
            let toggle_glyph = if state.rail_collapsed {
                theme::ph::CARET_RIGHT
            } else {
                theme::ph::CARET_LEFT
            };
            if buttons::icon_button(
                ui,
                toggle_glyph,
                if state.rail_collapsed { "Expand rail" } else { "Collapse rail to 48 px" },
                false,
                None,
            )
            .clicked()
            {
                state.rail_collapsed = !state.rail_collapsed;
            }
            if !state.rail_collapsed {
                ui.label(
                    theme::semibold(micro_parquet::edition::APP_NAME)
                        .size(type_scale::TILE_TITLE)
                        .color(theme::rgb(pal.text.primary)),
                );
            }
        });
        ui.separator();

        let mut last_group = RailGroup::Top;
        for panel in Panel6::ALL {
            if !panel.visible_in(state.mode) {
                continue;
            }
            let grp = panel.group();
            if grp != last_group && grp != RailGroup::Top {
                ui.add_space(spacing::XS);
                if !state.rail_collapsed {
                    ui.label(
                        egui::RichText::new(grp.label())
                            .size(10.5)
                            .color(theme::rgb(pal.text.tertiary)),
                    );
                }
                last_group = grp;
            }

            let selected = state.active_panel == panel;
            let resp = if state.rail_collapsed {
                nav::rail_item(ui, panel_glyph(panel), panel.label(), selected)
            } else {
                let fill = if selected {
                    theme::rgb(pal.brand.soft)
                } else {
                    egui::Color32::TRANSPARENT
                };
                let fg = if selected {
                    theme::rgb(pal.brand.brand)
                } else {
                    theme::rgb(pal.text.primary)
                };
                ui.add_sized(
                    egui::vec2(target_w - 8.0, 30.0),
                    egui::Button::new(
                        egui::RichText::new(format!("{}  {}", panel_glyph(panel), panel.label()))
                            .size(type_scale::SMALL)
                            .color(fg),
                    )
                    .fill(fill)
                    .stroke(egui::Stroke::NONE)
                    .rounding(egui::Rounding::same(radius::CONTROL)),
                )
                .on_hover_text(panel.purpose())
            };
            if let Some(v) = view_for_panel(panel) {
                view_rects.push((v, resp.rect));
            }
            if resp.clicked() {
                state.active_panel = panel;
                clicked_panel = Some(panel);
            }
        }

        ui.add_space(spacing::MD);
        ui.separator();
        if !state.rail_collapsed {
            buttons::segmented_control(
                ui,
                &mut state.mode,
                &[(AppMode::Author, "Author"), (AppMode::Viewer, "Viewer")],
            );
            if state.mode == AppMode::Viewer && !state.active_panel.visible_in(AppMode::Viewer) {
                state.active_panel = Panel6::DashboardStudio;
                clicked_panel = Some(Panel6::DashboardStudio);
            }
        }
    });

    (view_rects, clicked_panel)
}

/// Renders the calm DS1 Home hub: Connect data sources, try built-in offline samples, or jump to studios.
pub fn render_home_panel(
    ui: &mut egui::Ui,
    state: &Shell6Ui,
    has_tabs: bool,
    active_tab_name: Option<&str>,
) -> Option<HomeAction> {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let avail = ui.available_rect_before_wrap();
    tile::page_canvas(ui, avail, dark);

    let mut action: Option<HomeAction> = None;

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::none()
            .inner_margin(egui::Margin::same(spacing::LG))
            .show(ui, |ui| {
                // Hero header card
                tile::card_frame(dark)
                    .inner_margin(egui::Margin::same(spacing::LG))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                theme::semibold(micro_parquet::edition::APP_NAME)
                                    .size(22.0)
                                    .color(theme::rgb(pal.brand.brand)),
                            );
                            ui.add_space(spacing::SM);
                            chips::status_badge(
                                ui,
                                "100% Offline · Fail Loudly",
                                chips::BadgeTone::Info,
                            );
                        });
                        ui.add_space(spacing::XS);
                        ui.label(
                            egui::RichText::new(micro_parquet::edition::APP_ABOUT)
                                .size(type_scale::BODY)
                                .color(theme::rgb(pal.text.secondary)),
                        );
                        ui.add_space(spacing::SM);
                        ui.horizontal_wrapped(|ui| {
                            for step in ["1. Connect", "2. Explore", "3. Prepare", "4. Model", "5. Build", "6. Share"] {
                                let _ = chips::chip(ui, step, false);
                            }
                        });
                        if let Some(status) = &state.connector_status {
                            ui.add_space(spacing::SM);
                            chips::status_badge(ui, status, chips::BadgeTone::Good);
                        }
                    });

                ui.add_space(spacing::MD);

                // Section 1: Connect Data
                ui.label(
                    theme::semibold("Connect data")
                        .size(type_scale::TITLE)
                        .color(theme::rgb(pal.text.primary)),
                );
                ui.add_space(spacing::XS);
                tile::card_frame(dark)
                    .inner_margin(egui::Margin::same(spacing::MD))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if buttons::button(ui, "Open CSV / Parquet", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::OpenFile);
                            }
                            if buttons::button(ui, "Open Excel (.xlsx)", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::OpenExcel);
                            }
                            if buttons::button(ui, "Open JSON / NDJSON", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::OpenJson);
                            }
                            if buttons::button(ui, "Open HTML Table", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::OpenHtml);
                            }
                            if buttons::button(ui, "Open PDF Publication (.pdf)", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::OpenPdf);
                            }
                            if buttons::button(ui, "Inspect PDF Layout", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::InspectPdfLayout);
                            }
                            if buttons::button(ui, "Paste Clipboard", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::PasteClipboard);
                            }
                            if buttons::button(ui, "Append Folder", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::AppendFolder);
                            }
                        });
                    });

                ui.add_space(spacing::MD);

                // Section 2: Built-in Offline Sample Datasets
                ui.label(
                    theme::semibold("Try a built-in offline sample dataset")
                        .size(type_scale::TITLE)
                        .color(theme::rgb(pal.text.primary)),
                );
                ui.add_space(spacing::XS);
                ui.horizontal_wrapped(|ui| {
                    for ds in SampleDataset::ALL {
                        tile::card_frame(dark)
                            .inner_margin(egui::Margin::same(spacing::MD))
                            .show(ui, |ui| {
                                ui.set_min_width(220.0);
                                ui.set_max_width(260.0);
                                ui.label(
                                    theme::semibold(ds.label())
                                        .size(type_scale::TILE_TITLE)
                                        .color(theme::rgb(pal.text.primary)),
                                );
                                ui.add_space(spacing::XS);
                                ui.label(
                                    egui::RichText::new(ds.description())
                                        .size(type_scale::CAPTION)
                                        .color(theme::rgb(pal.text.secondary)),
                                );
                                ui.add_space(spacing::SM);
                                ui.horizontal(|ui| {
                                    if buttons::button(ui, "Load table", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                        action = Some(HomeAction::LoadSample {
                                            dataset: ds,
                                            auto_explore: false,
                                        });
                                    }
                                    if buttons::button(ui, "Auto-Explore", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                                        action = Some(HomeAction::LoadSample {
                                            dataset: ds,
                                            auto_explore: true,
                                        });
                                    }
                                });
                            });
                    }
                });

                ui.add_space(spacing::MD);

                // Section 3: Jump to Workspace
                ui.label(
                    theme::semibold("Jump to studio")
                        .size(type_scale::TITLE)
                        .color(theme::rgb(pal.text.primary)),
                );
                ui.add_space(spacing::XS);
                tile::card_frame(dark)
                    .inner_margin(egui::Margin::same(spacing::MD))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if has_tabs {
                                let lbl = active_tab_name
                                    .map(|n| format!("Explore '{n}'"))
                                    .unwrap_or_else(|| "Explore active table".into());
                                if buttons::button(ui, &lbl, buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                                    action = Some(HomeAction::ExploreActive);
                                }
                            }
                            if buttons::button(ui, "Measures & Formulas", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::GoPanel(Panel6::Measures));
                            }
                            if buttons::button(ui, "Visuals Studio", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::GoPanel(Panel6::Visuals));
                            }
                            if buttons::button(ui, "Dashboard Studio", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::GoPanel(Panel6::DashboardStudio));
                            }
                            if buttons::button(ui, "Report Studio (A4 PDF)", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                action = Some(HomeAction::GoPanel(Panel6::ReportStudio));
                            }
                        });
                    });
            });
    });

    action
}

/// Renders the OB3a Measures panel (folders, Stock/Flow/Ratio kind, time-intelligence presets,
/// plus OB3d live DAX-style formula editor against `active_df`).
pub fn render_measures_panel(ui: &mut egui::Ui, state: &mut Shell6Ui, measure_names: &[String]) {
    let _ = render_measures_panel_with_df(ui, state, measure_names, false);
}

pub fn render_measures_panel_with_df(
    ui: &mut egui::Ui,
    state: &mut Shell6Ui,
    measure_names: &[String],
    has_active_table: bool,
) -> Option<MeasuresAction> {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let avail = ui.available_rect_before_wrap();
    tile::page_canvas(ui, avail, dark);
    let mut action: Option<MeasuresAction> = None;

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::none()
            .inner_margin(egui::Margin::same(spacing::MD))
            .show(ui, |ui| {
                ui.label(
                    theme::semibold("Measures & Formulas")
                        .size(type_scale::TITLE)
                        .color(theme::rgb(pal.text.primary)),
                );
                ui.add_space(spacing::SM);

                // Card 1: Measure metadata (Kind, Time Presets)
                tile::card_frame(dark)
                    .inner_margin(egui::Margin::same(spacing::LG))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(theme::semibold("Kind:").size(type_scale::CAPTION));
                            for k in MeasureKind::ALL {
                                if chips::chip(ui, k.label(), state.draft_measure.kind == k).clicked() {
                                    state.draft_measure.kind = k;
                                }
                            }
                        });
                        if !state.draft_measure.kind.allows_date_sum() {
                            ui.add_space(spacing::XS);
                            chips::status_badge(
                                ui,
                                "Never summed across dates (uses closing/average or recomputes)",
                                chips::BadgeTone::Info,
                            );
                        }
                        ui.add_space(spacing::SM);
                        ui.label(theme::semibold("Time intelligence presets").size(type_scale::CAPTION));
                        ui.horizontal_wrapped(|ui| {
                            for preset in TimePreset::ALL {
                                let mut on = state.draft_measure.time_presets.contains(&preset);
                                if buttons::checkbox(ui, &mut on, preset.label(), None).changed() {
                                    if on {
                                        state.draft_measure.time_presets.push(preset);
                                    } else {
                                        state.draft_measure.time_presets.retain(|p| *p != preset);
                                    }
                                }
                            }
                        });
                        ui.add_space(spacing::SM);
                        ui.label(
                            egui::RichText::new(format!(
                                "{} model measure(s) + {} formula measure(s) available across Pivots, Charts, and Studios.",
                                measure_names.len(),
                                state.formula_engine.measures.len()
                            ))
                            .size(type_scale::CAPTION)
                            .color(theme::rgb(pal.text.secondary)),
                        );
                    });

                ui.add_space(spacing::MD);

                // Card 2: OB3d Live DAX-Style Formula Editor
                tile::card_frame(dark)
                    .inner_margin(egui::Margin::same(spacing::LG))
                    .show(ui, |ui| {
                        ui.label(
                            theme::semibold("Formula Measure Editor (OB3d)")
                                .size(type_scale::TILE_TITLE)
                                .color(theme::rgb(pal.text.primary)),
                        );
                        ui.label(
                            egui::RichText::new(
                                "Supports SUM/AVG/MIN/MAX/COUNT, [MeasureRef], CALCULATE(expr, Col = \"Val\", ALL(Col)), DIVIDE(a, b), RANK(expr, Col), RUNNING_TOTAL(expr, Col).",
                            )
                            .size(type_scale::CAPTION)
                            .color(theme::rgb(pal.text.secondary)),
                        );
                        ui.add_space(spacing::SM);
                        ui.horizontal(|ui| {
                            ui.label(theme::semibold("Name:").size(type_scale::CAPTION));
                            ui.add(egui::TextEdit::singleline(&mut state.formula_name).desired_width(180.0));
                        });
                        ui.add_space(spacing::XS);
                        ui.horizontal(|ui| {
                            ui.label(theme::semibold("Formula:").size(type_scale::CAPTION));
                            ui.add(
                                egui::TextEdit::singleline(&mut state.formula_input)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(420.0),
                            );
                        });
                        ui.add_space(spacing::SM);
                        ui.horizontal(|ui| {
                            ui.label(theme::semibold("Folder:").size(type_scale::CAPTION));
                            ui.add(egui::TextEdit::singleline(&mut state.draft_folder).hint_text("e.g. Revenue / KPIs").desired_width(180.0));
                        });
                        ui.add_space(spacing::XS);
                        ui.horizontal_wrapped(|ui| {
                            buttons::checkbox(ui, &mut state.draft_rag_enabled, "RAG target band", None);
                            if state.draft_rag_enabled {
                                ui.label(theme::semibold("Red:").size(type_scale::CAPTION));
                                ui.add(egui::TextEdit::singleline(&mut state.draft_rag_red).desired_width(64.0));
                                ui.label(theme::semibold("Green:").size(type_scale::CAPTION));
                                ui.add(egui::TextEdit::singleline(&mut state.draft_rag_green).desired_width(64.0));
                                buttons::checkbox(ui, &mut state.draft_rag_higher_better, "Higher is better", None);
                            }
                        });
                        ui.add_space(spacing::SM);
                        ui.horizontal(|ui| {
                            if buttons::button(ui, "Test live", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                                if has_active_table {
                                    state.formula_testing = true;
                                    action = Some(MeasuresAction::TestLive(state.formula_input.clone()));
                                } else {
                                    state.formula_preview = Some(
                                        "Open a table or sample dataset on Home first to test live.".to_string(),
                                    );
                                }
                            }
                            if buttons::button(ui, "Save measure", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                                let name = state.formula_name.trim().to_string();
                                if name.is_empty() {
                                    state.formula_preview = Some("Error: Measure name cannot be empty.".into());
                                } else {
                                    match state.formula_engine.define(name.clone(), &state.formula_input) {
                                        Ok(()) => {
                                            let meta = state.build_draft_meta();
                                            state.formula_sources.insert(name.clone(), state.formula_input.clone());
                                            state.formula_metas.insert(name.clone(), meta);
                                            state.formula_preview = Some(format!("Saved measure [{name}] (persisted with project)."));
                                            state.report_live_sig.clear();
                                            action = Some(MeasuresAction::MeasuresChanged);
                                        }
                                        Err(e) => {
                                            state.formula_preview = Some(format!("Syntax error: {e}"));
                                        }
                                    }
                                }
                            }
                            if state.formula_testing {
                                chips::status_badge(ui, "Evaluating on full table\u{2026}", chips::BadgeTone::Info);
                            }
                        });
                        if let Some(prev) = &state.formula_preview {
                            ui.add_space(spacing::XS);
                            let tone = if prev.starts_with("Error") || prev.starts_with("Syntax") {
                                chips::BadgeTone::Bad
                            } else {
                                chips::BadgeTone::Good
                            };
                            chips::status_badge(ui, prev, tone);
                        }
                        if !state.formula_engine.measures.is_empty() {
                            ui.add_space(spacing::SM);
                            ui.label(theme::semibold("Defined formula measures (click to edit):").size(type_scale::CAPTION));
                            let names: Vec<String> = state.formula_engine.measures.keys().cloned().collect();
                            let mut clicked_name: Option<String> = None;
                            ui.horizontal_wrapped(|ui| {
                                for m in &names {
                                    let lbl = match state.formula_metas.get(m).and_then(|mm| mm.folder.as_deref()) {
                                        Some(f) => format!("{f} / [{m}]"),
                                        None => format!("[{m}]"),
                                    };
                                    if chips::chip(ui, &lbl, state.formula_name == *m).clicked() {
                                        clicked_name = Some(m.clone());
                                    }
                                }
                            });
                            if let Some(m) = clicked_name {
                                state.formula_name = m.clone();
                                if let Some(src) = state.formula_sources.get(&m) {
                                    state.formula_input = src.clone();
                                }
                                if let Some(meta) = state.formula_metas.get(&m).cloned() {
                                    state.draft_folder = meta.folder.clone().unwrap_or_default();
                                    if let Some(rag) = meta.target_band {
                                        state.draft_rag_enabled = true;
                                        state.draft_rag_red = rag.red_threshold.to_string();
                                        state.draft_rag_green = rag.green_threshold.to_string();
                                        state.draft_rag_higher_better = rag.higher_is_better;
                                    } else {
                                        state.draft_rag_enabled = false;
                                    }
                                    state.draft_measure = meta;
                                }
                            }
                        }
                    });
            });
    });
    action
}

/// Renders the OB3a Visuals panel filter bar & Tableau-style shelf strip (unlimited Rows fields).
pub fn render_visuals_shelf_bar(
    ui: &mut egui::Ui,
    state: &mut Shell6Ui,
    rows: &[&str],
    cols: &[&str],
    values: &[&str],
) {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);

    nav::toolbar_row(ui, |ui| {
        for f in VisualFilter::ALL {
            if chips::chip(ui, f.label(), state.visual_filter == f).clicked() {
                state.visual_filter = f;
            }
        }
        ui.add_space(spacing::SM);
        if chips::chip(ui, "Extended Charts & Maps (Wave A/B/C)", state.charts_abc.open).clicked() {
            state.charts_abc.open = !state.charts_abc.open;
        }
    });
    ui.add_space(spacing::XS);
    tile::card_frame(dark)
        .inner_margin(egui::Margin::symmetric(spacing::MD, spacing::SM))
        .show(ui, |ui| {
            let draw_shelf = |ui: &mut egui::Ui, name: &str, items: &[&str]| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        theme::semibold(name)
                            .size(type_scale::CAPTION)
                            .color(theme::rgb(pal.text.secondary)),
                    );
                    if items.is_empty() {
                        ui.label(
                            egui::RichText::new("Drop fields here")
                                .size(type_scale::CAPTION)
                                .color(theme::rgb(pal.text.tertiary)),
                        );
                    } else {
                        for it in items {
                            let _ = chips::chip(ui, it, true);
                        }
                    }
                });
            };
            draw_shelf(ui, "Rows", rows);
            draw_shelf(ui, "Columns", cols);
            draw_shelf(ui, "Values", values);
        });
}

/// Renders the OB3a/OB3c Report studio paginated A4 preview shell (portrait / landscape).
pub fn render_report_studio_panel(ui: &mut egui::Ui, state: &mut Shell6Ui, title: &str) {
    let _ = render_report_studio_panel_live(ui, state, title, None);
}

pub fn render_report_studio_panel_live(
    ui: &mut egui::Ui,
    state: &mut Shell6Ui,
    fallback_title: &str,
    active_info: Option<(&str, usize, usize)>,
) -> Option<ReportStudioAction> {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let avail = ui.available_rect_before_wrap();
    tile::page_canvas(ui, avail, dark);

    let mut action: Option<ReportStudioAction> = None;

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::none()
            .inner_margin(egui::Margin::same(spacing::MD))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        theme::semibold("Report studio")
                            .size(type_scale::TITLE)
                            .color(theme::rgb(pal.text.primary)),
                    );
                    ui.add_space(spacing::MD);
                    buttons::segmented_control(
                        ui,
                        &mut state.report_portrait,
                        &[(true, "A4 Portrait"), (false, "A4 Landscape")],
                    );
                    ui.add_space(spacing::MD);
                    if buttons::button(ui, "Export Vector PDF", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                        action = Some(ReportStudioAction::ExportPdf);
                    }
                    if state.report_live_loading {
                        chips::status_badge(ui, "Computing live measures on full table\u{2026}", chips::BadgeTone::Info);
                    }
                });
                if let Some(status) = &state.report_status {
                    ui.add_space(spacing::XS);
                    chips::status_badge(ui, status, chips::BadgeTone::Info);
                }

                ui.add_space(spacing::SM);
                tile::card_frame(dark)
                    .inner_margin(egui::Margin::same(spacing::MD))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(theme::semibold("Title:").size(type_scale::CAPTION));
                            ui.add(egui::TextEdit::singleline(&mut state.report_title).desired_width(340.0));
                        });
                        ui.add_space(spacing::XS);
                        ui.label(theme::semibold("Executive narrative (supports {{row_count}}, {{col_count}}, and {{MeasureName}} live placeholders):").size(type_scale::CAPTION));
                        ui.add(egui::TextEdit::multiline(&mut state.report_narrative).desired_rows(2).desired_width(520.0));
                    });

                ui.add_space(spacing::SM);
                let display_title = if state.report_title.trim().is_empty() {
                    fallback_title
                } else {
                    state.report_title.trim()
                };
                let (rows_n, cols_n) = active_info.map(|(_, r, c)| (r, c)).unwrap_or((0, 0));
                let mut live_vals = state.report_live_values.clone();
                live_vals.insert("row_count".to_string(), rows_n.to_string());
                live_vals.insert("col_count".to_string(), cols_n.to_string());
                let (resolved_text, _) =
                    micro_parquet::report_studio::resolve_live_text(&state.report_narrative, &live_vals);

                let page_w = if state.report_portrait { 380.0_f32 } else { 520.0_f32 }
                    .min((ui.available_width() - 24.0).max(200.0));
                let page_h = if state.report_portrait {
                    (page_w * 1.414).min(420.0)
                } else {
                    (page_w / 1.414).min(360.0)
                };
                let (rect, _) = ui.allocate_exact_size(egui::vec2(page_w, page_h), egui::Sense::hover());
                let p = ui.painter();
                // Paper report preview is always print-safe white
                let light = active_palette(false);
                p.rect(
                    rect,
                    egui::Rounding::same(radius::CHIP),
                    theme::rgb(light.surfaces.surface),
                    egui::Stroke::new(stroke::HAIRLINE, theme::rgb(pal.lines.border_strong)),
                );
                // Brand header stripe on paper page
                let header_bar = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 6.0));
                p.rect_filled(header_bar, egui::Rounding::ZERO, theme::rgb(light.brand.brand));
                p.text(
                    rect.min + egui::vec2(18.0, 20.0),
                    egui::Align2::LEFT_TOP,
                    display_title,
                    egui::FontId::proportional(type_scale::TITLE),
                    theme::rgb(light.text.primary),
                );
                p.text(
                    rect.min + egui::vec2(18.0, 44.0),
                    egui::Align2::LEFT_TOP,
                    resolved_text,
                    egui::FontId::proportional(type_scale::SMALL),
                    theme::rgb(light.text.secondary),
                );
                let footer_lbl = if let Some((name, r, c)) = active_info {
                    format!("Active source: {name} ({r} rows × {c} cols) · Page 1 of 1")
                } else {
                    "Paginated A4 report · Flowing tables repeat headers · Page 1 of 1".to_string()
                };
                p.text(
                    egui::pos2(rect.left() + 18.0, rect.bottom() - 16.0),
                    egui::Align2::LEFT_BOTTOM,
                    footer_lbl,
                    egui::FontId::proportional(type_scale::CAPTION),
                    theme::rgb(light.text.tertiary),
                );
            });
    });

    action
}
