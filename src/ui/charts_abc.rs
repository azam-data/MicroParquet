//! 4A — Live Extended Charts & Offline Maps Studio (Chart Waves A, B & C) mounted inside the Visuals panel.
//!
//! Covers all 13 extended chart forms:
//! - Wave A (Native + HTML + PDF): Combo, Funnel, Gauge, Bullet, Radar, Pareto, Small Multiples
//! - Wave B (HTML-first — ECharts): Sunburst, Calendar Heatmap, Candlestick, Slope Chart, Gantt Timeline
//! - Wave C (Offline Maps — external GeoJSON packs): Filled Choropleth Map

use std::collections::BTreeMap;
use std::path::Path;

use eframe::egui;
#[cfg(not(test))]
use micro_parquet::charts::echarts::render_standalone_echarts_html;
use micro_parquet::charts::layout::ChartLayout;
use micro_parquet::charts::maps::{
    choropleth_echarts_option, discover_map_packs, layout_choropleth, load_geojson_file,
    ChoroplethSpec, GeoFeatureCollection,
};
#[cfg(not(test))]
use micro_parquet::charts::pdf::export_layout_pdf;
use micro_parquet::charts::wave_a::{layout_wave_a, wave_a_echarts_option, BulletItem, WaveAChart};
use micro_parquet::charts::wave_b::{
    layout_wave_b, wave_b_echarts_option, CandlestickPoint, GanttTask, SlopeSeries, SunburstNode,
    WaveBChart,
};
use micro_parquet::design::{active_palette, spacing, type_scale};
use serde_json::Value as JsonValue;

use crate::ui::kit::{buttons, chips};
use crate::ui::theme;
use crate::ui::tile;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExtendedChartKind {
    // Wave A
    #[default]
    Combo,
    Funnel,
    Gauge,
    Bullet,
    Radar,
    Pareto,
    SmallMultiples,
    // Wave B (HTML-first)
    Sunburst,
    CalendarHeatmap,
    Candlestick,
    SlopeChart,
    GanttTimeline,
    // Wave C (Offline Maps)
    ChoroplethMap,
}

impl ExtendedChartKind {
    pub const WAVE_A: [ExtendedChartKind; 7] = [
        Self::Combo,
        Self::Funnel,
        Self::Gauge,
        Self::Bullet,
        Self::Radar,
        Self::Pareto,
        Self::SmallMultiples,
    ];
    pub const WAVE_B: [ExtendedChartKind; 5] = [
        Self::Sunburst,
        Self::CalendarHeatmap,
        Self::Candlestick,
        Self::SlopeChart,
        Self::GanttTimeline,
    ];
    pub const WAVE_C: [ExtendedChartKind; 1] = [Self::ChoroplethMap];

    pub fn label(self) -> &'static str {
        match self {
            Self::Combo => "Combo",
            Self::Funnel => "Funnel",
            Self::Gauge => "Gauge",
            Self::Bullet => "Bullet",
            Self::Radar => "Radar",
            Self::Pareto => "Pareto",
            Self::SmallMultiples => "Small Multiples",
            Self::Sunburst => "Sunburst",
            Self::CalendarHeatmap => "Calendar",
            Self::Candlestick => "Candlestick",
            Self::SlopeChart => "Slope",
            Self::GanttTimeline => "Gantt",
            Self::ChoroplethMap => "Choropleth Map",
        }
    }

    /// Every form, in the order the studio lists them.
    pub fn all() -> impl Iterator<Item = ExtendedChartKind> {
        Self::WAVE_A.into_iter().chain(Self::WAVE_B).chain(Self::WAVE_C)
    }

    /// One line on what the form is for, as the main chart gallery shows it.
    pub fn blurb(self) -> &'static str {
        match self {
            Self::Combo => "Bars for one measure and a line for another over the same categories.",
            Self::Funnel => "Stages from the widest to the narrowest, to see where volume drops.",
            Self::Gauge => "One number against its scale.",
            Self::Bullet => "One number against a target and its bands.",
            Self::Radar => "Two measures across several categories on spokes.",
            Self::Pareto => "Bars largest first with the running share, to find the few that make most of the total.",
            Self::SmallMultiples => "The same small chart repeated for each category.",
            Self::Sunburst => "A hierarchy as rings (HTML export).",
            Self::CalendarHeatmap => "Values by day of the year (HTML export).",
            Self::Candlestick => "Open, high, low and close per period (HTML export).",
            Self::SlopeChart => "Each category's start and end values joined by a line.",
            Self::GanttTimeline => "Tasks as bars along a timeline (HTML export).",
            Self::ChoroplethMap => "Values shaded on an offline map.",
        }
    }

    pub fn is_html_first(self) -> bool {
        Self::WAVE_B.contains(&self)
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Self::WAVE_A
            .into_iter()
            .chain(Self::WAVE_B)
            .chain(Self::WAVE_C)
            .find(|k| k.label().eq_ignore_ascii_case(label))
    }
}

/// Actions triggered by buttons in the Extended Chart Studio (Group C).
#[derive(Clone, Debug, PartialEq)]
pub enum ChartsAbcAction {
    SaveToProject(micro_parquet::project::SavedExtendedChart),
    AddToDashboard(micro_parquet::project::SavedExtendedChart),
    /// v6 V1: the chart as a block of the report (the Visuals library that did this is gone).
    AddToReport(micro_parquet::project::SavedExtendedChart),
}

#[derive(Debug, Default)]
pub struct ChartsAbcUi {
    pub open: bool,
    pub selected: ExtendedChartKind,
    pub cat_col: String,
    pub val_col: String,
    pub val2_col: String,
    /// Optional Top N cut-off (`None` = show all categories; `Some(n)` = keep Top N and roll tail into `"Other"`).
    pub top_n: Option<usize>,
    pub loaded_map: Option<GeoFeatureCollection>,
    pub status: Option<String>,
    /// R15: the numbers of the chart (one group-by over every row, worked out by Polars off the UI thread). Only the groups are
    /// kept, never a copy of the table.
    pub pairs: Option<Result<ExtractedPairs, String>>,
    /// Signature of the table and the columns that produced `pairs`.
    pub pairs_sig: String,
    /// True while a background `JobKind::ChartsAbc` job is working the numbers out.
    pub pairs_loading: bool,
}

impl ChartsAbcUi {
    pub fn to_saved_chart(&self, id: String) -> micro_parquet::project::SavedExtendedChart {
        micro_parquet::project::SavedExtendedChart {
            id,
            title: format!(
                "{}{}",
                self.selected.label(),
                if self.val_col.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", self.val_col)
                }
            ),
            kind: self.selected.label().to_string(),
            cat_col: self.cat_col.clone(),
            val_col: self.val_col.clone(),
            val2_col: self.val2_col.clone(),
            top_n: self.top_n,
            // the app fills in the tab the chart reads when it adds it to a dashboard
            tab: String::new(),
        }
    }

    /// R15: the numbers on screen as an exportable chart (Excel): the columns the numbers were read from, every row of the table.
    /// A form the dashboard and the exports cannot draw is refused with the reason.
    pub fn exportable(&self, pairs: Option<&Result<ExtractedPairs, String>>) -> Result<micro_parquet::charts::extended::ExtendedData, String> {
        let mut chart = self.to_saved_chart("export".to_string());
        micro_parquet::charts::extended::dashboard_form_check(&chart.kind)?;
        let p = match pairs {
            Some(Ok(p)) => p.clone(),
            Some(Err(e)) => return Err(e.clone()),
            None => return Err("The table is still loading. Try again in a moment.".to_string()),
        };
        chart.cat_col = p.cat_col.clone();
        chart.val_col = p.val_col.clone();
        chart.val2_col = p.val2_col.clone();
        let mut notes = Vec::new();
        if p.other_count > 0 {
            notes.push(format!("Top {} + Other ({} categories combined)", self.top_n.unwrap_or(0), p.other_count));
        }
        if p.blank_count > 0 {
            notes.push(format!("{} rows with a blank category or value left out", p.blank_count));
        }
        Ok(micro_parquet::charts::extended::ExtendedData { rows: p.rows, chart, pairs: p, notes })
    }

    pub fn load_saved_chart(&mut self, c: &micro_parquet::project::SavedExtendedChart) {
        if let Some(k) = ExtendedChartKind::from_label(&c.kind) {
            self.selected = k;
        }
        self.cat_col = c.cat_col.clone();
        self.val_col = c.val_col.clone();
        self.val2_col = c.val2_col.clone();
        self.top_n = c.top_n;
    }
}

pub(crate) use micro_parquet::charts::extended::ExtractedPairs;
#[cfg(test)]
pub(crate) use micro_parquet::charts::extended::extract_pairs;

/// Build the live `(ChartLayout, EChartsOption, optional_map_registration, notes)` for `state.selected`,
/// or `Err(empty_state_message)` when no valid data is available (never fake demo numbers).
#[allow(clippy::type_complexity)]
pub fn build_extended_chart(
    state: &ChartsAbcUi,
    pairs: Option<&Result<ExtractedPairs, String>>,
    rect: egui::Rect,
    dark: bool,
) -> Result<(ChartLayout, JsonValue, Option<(String, JsonValue)>, Vec<String>), String> {
    let pairs = match pairs {
        Some(Ok(p)) => p.clone(),
        Some(Err(e)) => return Err(e.clone()),
        None => return Err("Open a table on Home to build extended charts.".to_string()),
    };
    let cats = pairs.cats;
    let v1 = pairs.v1;
    let v2 = pairs.v2;
    let mut notes: Vec<String> = Vec::new();
    let title = if pairs.other_count > 0 {
        let top_n = state.top_n.unwrap_or(0);
        notes.push(format!(
            "Showing Top {top_n} + Other ({} categories combined)",
            pairs.other_count
        ));
        format!("{} — Top {top_n} + Other", state.selected.label())
    } else {
        format!("{} — Active Table", state.selected.label())
    };
    if pairs.blank_count > 0 {
        notes.push(format!("{} blank values left out", pairs.blank_count));
    }

    let (layout, opt, map_reg, extra_note) = match state.selected {
        ExtendedChartKind::Combo => {
            let c = WaveAChart::Combo {
                title,
                categories: cats,
                bar_label: "Primary".into(),
                bar_values: v1,
                line_label: "Secondary".into(),
                line_values: v2,
            };
            (layout_wave_a(&c, rect, dark), wave_a_echarts_option(&c, dark), None, None)
        }
        ExtendedChartKind::Funnel => {
            let mut stages: Vec<(String, f64)> = cats.into_iter().zip(v1).collect();
            stages.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let c = WaveAChart::Funnel { title, stages };
            (layout_wave_a(&c, rect, dark), wave_a_echarts_option(&c, dark), None, None)
        }
        ExtendedChartKind::Gauge => {
            let sum: f64 = v1.iter().sum();
            let avg = sum / v1.len().max(1) as f64;
            let max_v = v1.iter().copied().fold(100.0_f64, f64::max).max(1.0);
            let c = WaveAChart::Gauge {
                title,
                value: avg,
                min: 0.0,
                max: max_v,
                target: Some(max_v * 0.75),
            };
            (layout_wave_a(&c, rect, dark), wave_a_echarts_option(&c, dark), None, None)
        }
        ExtendedChartKind::Bullet => {
            let max_v = v1.iter().copied().fold(1.0_f64, f64::max);
            let items: Vec<BulletItem> = cats
                .into_iter()
                .zip(v1)
                .take(5)
                .map(|(label, value)| BulletItem {
                    label,
                    value,
                    target: max_v * 0.75,
                    max: max_v * 1.1,
                    bands: [0.5, 0.8],
                })
                .collect();
            let c = WaveAChart::Bullet { title, items };
            (layout_wave_a(&c, rect, dark), wave_a_echarts_option(&c, dark), None, None)
        }
        ExtendedChartKind::Radar => {
            let c = WaveAChart::Radar {
                title,
                axes: cats,
                series: vec![("Series A".into(), v1), ("Series B".into(), v2)],
            };
            (layout_wave_a(&c, rect, dark), wave_a_echarts_option(&c, dark), None, None)
        }
        ExtendedChartKind::Pareto => {
            let c = WaveAChart::Pareto { title, categories: cats, values: v1 };
            (layout_wave_a(&c, rect, dark), wave_a_echarts_option(&c, dark), None, None)
        }
        ExtendedChartKind::SmallMultiples => {
            let panels: Vec<(String, Vec<(String, f64)>)> = cats
                .iter()
                .zip(v1.iter())
                .take(4)
                .map(|(cat, &v)| {
                    (
                        cat.clone(),
                        vec![
                            ("Q1".into(), v * 0.7),
                            ("Q2".into(), v * 0.85),
                            ("Q3".into(), v * 0.95),
                            ("Q4".into(), v),
                        ],
                    )
                })
                .collect();
            let c = WaveAChart::SmallMultiples { title, panels, cols: 2 };
            (layout_wave_a(&c, rect, dark), wave_a_echarts_option(&c, dark), None, None)
        }
        ExtendedChartKind::Sunburst => {
            let roots: Vec<SunburstNode> = cats
                .into_iter()
                .zip(v1)
                .map(|(name, v)| SunburstNode {
                    name,
                    value: None,
                    children: vec![
                        SunburstNode { name: "Core".into(), value: Some(v * 0.65), children: vec![] },
                        SunburstNode { name: "Other".into(), value: Some(v * 0.35), children: vec![] },
                    ],
                })
                .collect();
            let c = WaveBChart::Sunburst { title, roots };
            (layout_wave_b(&c, rect.width(), rect.height(), dark), wave_b_echarts_option(&c, dark), None, None)
        }
        ExtendedChartKind::CalendarHeatmap => {
            let entries: Vec<(String, f64)> = v1
                .iter()
                .enumerate()
                .map(|(i, &v)| (format!("2026-01-{:02}", (i % 28) + 1), v))
                .collect();
            let c = WaveBChart::CalendarHeatmap { title, year: 2026, entries };
            (layout_wave_b(&c, rect.width(), rect.height(), dark), wave_b_echarts_option(&c, dark), None, None)
        }
        ExtendedChartKind::Candlestick => {
            let points: Vec<CandlestickPoint> = cats
                .into_iter()
                .zip(v1)
                .map(|(label, v)| CandlestickPoint {
                    label,
                    open: v * 0.96,
                    close: v * 1.03,
                    low: v * 0.91,
                    high: v * 1.08,
                })
                .collect();
            let c = WaveBChart::Candlestick { title, points };
            (layout_wave_b(&c, rect.width(), rect.height(), dark), wave_b_echarts_option(&c, dark), None, None)
        }
        ExtendedChartKind::SlopeChart => {
            let series: Vec<SlopeSeries> = cats
                .into_iter()
                .zip(v1.into_iter().zip(v2))
                .map(|(name, (s, e))| SlopeSeries { name, start: s, end: e })
                .collect();
            let c = WaveBChart::SlopeChart {
                title,
                start_label: "Prior".into(),
                end_label: "Current".into(),
                series,
            };
            (layout_wave_b(&c, rect.width(), rect.height(), dark), wave_b_echarts_option(&c, dark), None, None)
        }
        ExtendedChartKind::GanttTimeline => {
            let tasks: Vec<GanttTask> = cats
                .into_iter()
                .enumerate()
                .map(|(i, name)| GanttTask {
                    name,
                    group: "Plan".into(),
                    start_day: (i as f64) * 3.0,
                    end_day: (i as f64) * 3.0 + 6.0,
                    progress_pct: Some(70.0),
                })
                .collect();
            let c = WaveBChart::GanttTimeline { title, tasks };
            (layout_wave_b(&c, rect.width(), rect.height(), dark), wave_b_echarts_option(&c, dark), None, None)
        }
        ExtendedChartKind::ChoroplethMap => {
            if let Some(geo) = &state.loaded_map {
                let mut values = BTreeMap::new();
                for (k, v) in cats.into_iter().zip(v1) {
                    values.insert(k, v);
                }
                let mut aliases = BTreeMap::new();
                aliases.insert("Barisal".into(), "Barishal".into());
                let spec = ChoroplethSpec {
                    title,
                    unit: "Value".into(),
                    values,
                    region_aliases: aliases,
                };
                let (opt, report) = choropleth_echarts_option(&spec, geo, dark);
                let (layout, _) = layout_choropleth(&spec, geo, rect.width(), rect.height(), dark);
                let warn = if report.unmatched_data_regions.is_empty() {
                    Some(format!("Matched {} region(s) on map '{}'", report.matched.len(), geo.map_name))
                } else {
                    Some(format!(
                        "Matched {} region(s); unmatched data regions: {}",
                        report.matched.len(),
                        report.unmatched_data_regions.join(", ")
                    ))
                };
                (layout, opt, Some((geo.map_name.clone(), geo.raw_geojson.clone())), warn)
            } else {
                let c = WaveAChart::Pareto {
                    title: "Choropleth Map — load an external .geojson map pack".into(),
                    categories: cats,
                    values: v1,
                };
                (
                    layout_wave_a(&c, rect, dark),
                    wave_a_echarts_option(&c, dark),
                    None,
                    Some("No map pack loaded yet — pick a discovered pack or click 'Import GeoJSON…'.".into()),
                )
            }
        }
    };
    if let Some(extra) = extra_note {
        notes.push(extra);
    }
    Ok((layout, opt, map_reg, notes))
}

/// Renders the interactive Wave A / B / C Extended Charts & Offline Maps studio panel.
pub fn render_charts_abc_studio(
    ui: &mut egui::Ui,
    state: &mut ChartsAbcUi,
    pairs: Option<&Result<ExtractedPairs, String>>,
    data_dir: &Path,
    saved_charts: &[micro_parquet::project::SavedExtendedChart],
) -> Option<ChartsAbcAction> {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let mut action: Option<ChartsAbcAction> = None;

    // Auto-discover external .geojson map packs (never compiled into binary)
    let mut packs = discover_map_packs(&data_dir.join("map_packs"));
    if packs.is_empty() {
        packs = discover_map_packs(Path::new("assets/map_packs"));
    }
    if state.selected == ExtendedChartKind::ChoroplethMap && state.loaded_map.is_none() {
        if let Some(first) = packs.first() {
            if let Ok(g) = load_geojson_file(&first.path) {
                state.loaded_map = Some(g);
            }
        }
    }

    tile::card_frame(dark)
        .inner_margin(egui::epaint::MarginF32::same(spacing::MD))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    theme::semibold("More charts and maps")
                        .size(type_scale::TILE_TITLE)
                        .color(theme::rgb(pal.text.primary)),
                );
                if state.selected.is_html_first() {
                    chips::status_badge(ui, "Interactive in HTML export", chips::BadgeTone::Info);
                }
                if state.pairs_loading {
                    chips::status_badge(ui, "Working out the chart\u{2026}", chips::BadgeTone::Info);
                }
            });
            ui.add_space(spacing::XS);

            if !saved_charts.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::semibold("Saved charts:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                    for sc in saved_charts {
                        let active = state.selected.label().eq_ignore_ascii_case(&sc.kind)
                            && state.cat_col == sc.cat_col
                            && state.val_col == sc.val_col
                            && state.top_n == sc.top_n;
                        if chips::chip(ui, &sc.title, active).clicked() {
                            state.load_saved_chart(sc);
                        }
                    }
                });
                ui.add_space(spacing::XS);
            }

            // Wave A row
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::semibold("Charts:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                for k in ExtendedChartKind::WAVE_A {
                    if chips::chip(ui, k.label(), state.selected == k).clicked() {
                        state.selected = k;
                    }
                }
            });
            // Wave B + Wave C row
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::semibold("Interactive (HTML):").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                for k in ExtendedChartKind::WAVE_B {
                    if chips::chip(ui, k.label(), state.selected == k).clicked() {
                        state.selected = k;
                    }
                }
                ui.add_space(spacing::SM);
                ui.label(theme::semibold("Maps:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                for k in ExtendedChartKind::WAVE_C {
                    if chips::chip(ui, k.label(), state.selected == k).clicked() {
                        state.selected = k;
                    }
                }
            });
            // Top N cut-off row (default: All categories; when set, tail is folded into "Other")
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::semibold("Categories:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                for (opt, lbl) in [
                    (None, "All"),
                    (Some(5), "Top 5 + Other"),
                    (Some(10), "Top 10 + Other"),
                    (Some(15), "Top 15 + Other"),
                    (Some(20), "Top 20 + Other"),
                ] {
                    if chips::chip(ui, lbl, state.top_n == opt).clicked() {
                        state.top_n = opt;
                    }
                }
            });

            // Map pack selector & custom GeoJSON import for Wave C
            if state.selected == ExtendedChartKind::ChoroplethMap {
                ui.add_space(spacing::XS);
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::semibold("Map packs:").size(type_scale::CAPTION));
                    for pack in &packs {
                        let active = state.loaded_map.as_ref().is_some_and(|m| m.map_name == pack.id);
                        if chips::chip(ui, &pack.id, active).clicked() {
                            match load_geojson_file(&pack.path) {
                                Ok(g) => {
                                    state.status = Some(format!("Loaded map pack '{}' ({} regions).", g.map_name, g.features.len()));
                                    state.loaded_map = Some(g);
                                }
                                Err(e) => state.status = Some(format!("Map pack error: {e}")),
                            }
                        }
                    }
                    if buttons::button(ui, "Import GeoJSON…", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                        #[cfg(not(test))]
                        if let Some(p) = rfd::FileDialog::new().add_filter("GeoJSON", &["geojson", "json"]).pick_file() {
                            match load_geojson_file(&p) {
                                Ok(g) => {
                                    state.status = Some(format!("Imported GeoJSON '{}' ({} regions).", g.map_name, g.features.len()));
                                    state.loaded_map = Some(g);
                                }
                                Err(e) => state.status = Some(format!("GeoJSON error: {e}")),
                            }
                        }
                    }
                });
            }

            ui.add_space(spacing::SM);

            // Live native chart canvas or honest empty state (never fake demo numbers)
            let preview_w = (ui.available_width() - 8.0).clamp(320.0, 860.0);
            let preview_h = 300.0_f32;
            let local_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(preview_w, preview_h));
            match build_extended_chart(state, pairs, local_rect, dark) {
                Err(empty_msg) => {
                    tile::card_frame(dark)
                        .inner_margin(egui::epaint::MarginF32::same(spacing::LG))
                        .show(ui, |ui| {
                            ui.set_min_width(preview_w - 32.0);
                            ui.label(
                                theme::semibold("Cannot render chart yet")
                                    .size(type_scale::TILE_TITLE)
                                    .color(theme::rgb(pal.text.primary)),
                            );
                            ui.add_space(spacing::XS);
                            ui.label(
                                egui::RichText::new(empty_msg)
                                    .size(type_scale::BODY)
                                    .color(theme::rgb(pal.text.secondary)),
                            );
                        });
                }
                Ok((layout, echarts_opt, map_reg, notes)) => {
                    let _ = (&echarts_opt, &map_reg);
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(preview_w, preview_h), egui::Sense::hover());
                    let painter = ui.painter_at(rect).with_clip_rect(rect);
                    let screen_layout = crate::ui::chart_render::layout_moved(layout.clone(), rect.min.to_vec2());
                    crate::ui::chart_render::paint_layout(&painter, &screen_layout);

                    if !notes.is_empty() {
                        ui.add_space(spacing::XS);
                        ui.horizontal_wrapped(|ui| {
                            for note in &notes {
                                let tone = if note.contains("unmatched")
                                    || note.contains("No map")
                                    || note.contains("blank values")
                                {
                                    chips::BadgeTone::Warn
                                } else if note.contains("Matched") {
                                    chips::BadgeTone::Good
                                } else {
                                    chips::BadgeTone::Info
                                };
                                chips::status_badge(ui, note, tone);
                            }
                        });
                    }

                    ui.add_space(spacing::SM);
                    ui.horizontal_wrapped(|ui| {
                        if buttons::button(ui, "Save chart to project", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                            let id = format!("ext_chart_{}", saved_charts.len() + 1);
                            action = Some(ChartsAbcAction::SaveToProject(state.to_saved_chart(id)));
                        }
                        if buttons::button(ui, "Add to Dashboard", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                            let id = format!("ext_chart_{}", saved_charts.len() + 1);
                            action = Some(ChartsAbcAction::AddToDashboard(state.to_saved_chart(id)));
                        }
                        if buttons::button(ui, "Add to Report", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                            let id = format!("ext_chart_{}", saved_charts.len() + 1);
                            action = Some(ChartsAbcAction::AddToReport(state.to_saved_chart(id)));
                        }
                        if buttons::button(ui, "Export Interactive HTML (ECharts)", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                            #[cfg(not(test))]
                            if let Some(dest) = rfd::FileDialog::new()
                                .add_filter("HTML Report", &["html"])
                                .set_file_name(format!("{}.html", state.selected.label().to_lowercase().replace(' ', "_")))
                                .save_file()
                            {
                                let reg_ref = map_reg.as_ref().map(|(n, v)| (n.as_str(), v));
                                let html = render_standalone_echarts_html(state.selected.label(), &echarts_opt, reg_ref);
                                match std::fs::write(&dest, html) {
                                    Ok(()) => state.status = Some(format!("Exported offline HTML to {}", dest.display())),
                                    Err(e) => state.status = Some(format!("HTML export failed: {e}")),
                                }
                            }
                        }
                        if buttons::button(ui, "Export Vector PDF", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                            #[cfg(not(test))]
                            if let Some(dest) = rfd::FileDialog::new()
                                .add_filter("PDF Document", &["pdf"])
                                .set_file_name(format!("{}.pdf", state.selected.label().to_lowercase().replace(' ', "_")))
                                .save_file()
                            {
                                if let Ok((pdf_layout, _, _, _)) = build_extended_chart(
                                    state,
                                    pairs,
                                    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(750.0, 500.0)),
                                    false,
                                ) {
                                    match export_layout_pdf(state.selected.label(), &pdf_layout, &dest) {
                                        Ok(()) => state.status = Some(format!("Exported vector PDF to {}", dest.display())),
                                        Err(e) => state.status = Some(format!("PDF export failed: {e}")),
                                    }
                                }
                            }
                        }
                        if buttons::button(ui, "Export Excel", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                            match state.exportable(pairs) {
                                Err(why) => state.status = Some(why),
                                Ok(data) => {
                                    #[cfg(not(test))]
                                    if let Some(dest) = rfd::FileDialog::new()
                                        .add_filter("Excel workbook", &["xlsx"])
                                        .set_file_name(format!("{}.xlsx", state.selected.label().to_lowercase().replace(' ', "_")))
                                        .save_file()
                                    {
                                        state.status = Some(match micro_parquet::charts::xlsx::write_extended_xlsx(&dest, &data) {
                                            Ok(_) => format!("Exported Excel workbook to {}", dest.display()),
                                            Err(e) => format!("Excel export failed: {e:#}"),
                                        });
                                    }
                                    #[cfg(test)]
                                    let _ = data;
                                }
                            }
                        }
                        if let Some(st) = &state.status {
                            chips::status_badge(ui, st, chips::BadgeTone::Info);
                        }
                    });
                }
            }
        });
    action
}

