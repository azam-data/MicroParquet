//! 4A — Live Extended Charts & Offline Maps Studio (Chart Waves A, B & C) mounted inside the Visuals panel.
//!
//! Covers all 13 extended chart forms:
//! - Wave A (Native + HTML + PDF): Combo, Funnel, Gauge, Bullet, Radar, Pareto, Small Multiples
//! - Wave B (HTML-first — ECharts): Sunburst, Calendar Heatmap, Candlestick, Slope Chart, Gantt Timeline
//! - Wave C (Offline Maps — external GeoJSON packs): Filled Choropleth Map

use std::collections::BTreeMap;
use std::path::Path;

use eframe::egui;
use micro_parquet::charts::echarts::render_standalone_echarts_html;
use micro_parquet::charts::layout::ChartLayout;
use micro_parquet::charts::maps::{
    choropleth_echarts_option, discover_map_packs, layout_choropleth, load_geojson_file,
    ChoroplethSpec, GeoFeatureCollection,
};
use micro_parquet::charts::pdf::export_layout_pdf;
use micro_parquet::charts::wave_a::{layout_wave_a, wave_a_echarts_option, BulletItem, WaveAChart};
use micro_parquet::charts::wave_b::{
    layout_wave_b, wave_b_echarts_option, CandlestickPoint, GanttTask, SlopeSeries, SunburstNode,
    WaveBChart,
};
use micro_parquet::design::{active_palette, spacing, type_scale};
use polars::prelude::DataFrame;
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

    pub fn is_html_first(self) -> bool {
        Self::WAVE_B.contains(&self)
    }
}

#[derive(Debug, Default)]
pub struct ChartsAbcUi {
    pub open: bool,
    pub selected: ExtendedChartKind,
    pub cat_col: String,
    pub val_col: String,
    pub val2_col: String,
    pub loaded_map: Option<GeoFeatureCollection>,
    pub status: Option<String>,
    /// Full-table DataFrame collected off the UI thread from the active tab's LazyFrame (Group A).
    pub full_df: Option<DataFrame>,
    /// Signature of the tab/steps/rows that produced `full_df`.
    pub full_df_sig: String,
    /// True while a background `JobKind::ChartsAbc` job is collecting the full table.
    pub full_df_loading: bool,
}

/// Extract `(category, val1, val2)` pairs aggregated over the **entire** `df` via Polars `group_by`
/// (no row cap), or return built-in demo series when `df` is `None`.
pub(crate) fn extract_pairs(
    df: Option<&DataFrame>,
    cat_col: &str,
    val_col: &str,
    val2_col: &str,
) -> (Vec<String>, Vec<f64>, Vec<f64>) {
    use polars::prelude::{col, DataType, IntoLazy};
    if let Some(df) = df {
        if df.height() > 0 && df.width() >= 2 {
            let names: Vec<String> = df.get_column_names().into_iter().map(|s| s.to_string()).collect();
            let c_name = if !cat_col.is_empty() && names.iter().any(|n| n == cat_col) {
                cat_col.to_string()
            } else {
                names[0].clone()
            };
            let v1_name = if !val_col.is_empty() && names.iter().any(|n| n == val_col) {
                val_col.to_string()
            } else {
                names
                    .iter()
                    .skip(1)
                    .find(|n| df.column(n).ok().is_some_and(|s| s.dtype().is_numeric()))
                    .cloned()
                    .unwrap_or_else(|| names[1].clone())
            };
            let v2_name = if !val2_col.is_empty() && names.iter().any(|n| n == val2_col) {
                val2_col.to_string()
            } else {
                names
                    .iter()
                    .filter(|n| *n != &v1_name)
                    .find(|n| df.column(n).ok().is_some_and(|s| s.dtype().is_numeric()))
                    .cloned()
                    .unwrap_or_else(|| v1_name.clone())
            };

            let grouped = df
                .clone()
                .lazy()
                .select([
                    col(&c_name).cast(DataType::String).alias("__cat"),
                    col(&v1_name).cast(DataType::Float64).alias("__v1"),
                    col(&v2_name).cast(DataType::Float64).alias("__v2"),
                ])
                .group_by([col("__cat")])
                .agg([col("__v1").sum().alias("__s1"), col("__v2").sum().alias("__s2")])
                .with_streaming(true)
                .collect();

            if let Ok(gdf) = grouped {
                let mut agg: BTreeMap<String, (f64, f64)> = BTreeMap::new();
                if let (Ok(cc), Ok(s1), Ok(s2)) = (
                    gdf.column("__cat").and_then(|c| c.str()),
                    gdf.column("__s1").and_then(|c| c.f64()),
                    gdf.column("__s2").and_then(|c| c.f64()),
                ) {
                    for i in 0..gdf.height() {
                        let k = cc.get(i).unwrap_or("").trim().to_string();
                        if k.is_empty() {
                            continue;
                        }
                        let a = s1.get(i).unwrap_or(0.0);
                        let b = s2.get(i).unwrap_or(0.0);
                        agg.insert(k, (a, b));
                    }
                }
                if !agg.is_empty() {
                    let mut cats = Vec::new();
                    let mut v1 = Vec::new();
                    let mut v2 = Vec::new();
                    for (k, (a, b)) in agg.into_iter().take(12) {
                        cats.push(k);
                        v1.push(a);
                        v2.push(b);
                    }
                    return (cats, v1, v2);
                }
            }
        }
    }
    (
        vec!["Dhaka".into(), "Chattogram".into(), "Sylhet".into(), "Khulna".into(), "Rajshahi".into(), "Barishal".into()],
        vec![640.0, 430.0, 210.0, 185.0, 160.0, 130.0],
        vec![14.2, 11.8, 9.5, 8.1, 7.4, 6.9],
    )
}

/// Build the live `(ChartLayout, EChartsOption, optional_map_registration, optional_warning)` for `state.selected`.
pub fn build_extended_chart(
    state: &ChartsAbcUi,
    df: Option<&DataFrame>,
    rect: egui::Rect,
    dark: bool,
) -> (ChartLayout, JsonValue, Option<(String, JsonValue)>, Option<String>) {
    let (cats, v1, v2) = extract_pairs(df, &state.cat_col, &state.val_col, &state.val2_col);
    let title = format!("{} — {}", state.selected.label(), if df.is_some() { "Active Table" } else { "Sample Preview" });

    match state.selected {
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
    }
}

/// Renders the interactive Wave A / B / C Extended Charts & Offline Maps studio panel.
pub fn render_charts_abc_studio(
    ui: &mut egui::Ui,
    state: &mut ChartsAbcUi,
    df: Option<&DataFrame>,
    data_dir: &Path,
) {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);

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
        .inner_margin(egui::Margin::same(spacing::MD))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    theme::semibold("Extended Charts & Offline Maps (Waves A · B · C)")
                        .size(type_scale::TILE_TITLE)
                        .color(theme::rgb(pal.text.primary)),
                );
                if state.selected.is_html_first() {
                    chips::status_badge(ui, "HTML-first (ECharts)", chips::BadgeTone::Info);
                }
                if state.full_df_loading {
                    chips::status_badge(ui, "Loading full table\u{2026}", chips::BadgeTone::Info);
                }
            });
            ui.add_space(spacing::XS);

            // Wave A row
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::semibold("Wave A:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                for k in ExtendedChartKind::WAVE_A {
                    if chips::chip(ui, k.label(), state.selected == k).clicked() {
                        state.selected = k;
                    }
                }
            });
            // Wave B + Wave C row
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::semibold("Wave B (HTML-first):").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                for k in ExtendedChartKind::WAVE_B {
                    if chips::chip(ui, k.label(), state.selected == k).clicked() {
                        state.selected = k;
                    }
                }
                ui.add_space(spacing::SM);
                ui.label(theme::semibold("Wave C (Maps):").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                for k in ExtendedChartKind::WAVE_C {
                    if chips::chip(ui, k.label(), state.selected == k).clicked() {
                        state.selected = k;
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

            // Live native chart canvas
            let preview_w = (ui.available_width() - 8.0).clamp(320.0, 860.0);
            let preview_h = 300.0_f32;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(preview_w, preview_h), egui::Sense::hover());
            let local_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, rect.size());
            let (layout, echarts_opt, map_reg, join_warn) = build_extended_chart(state, df, local_rect, dark);
            let painter = ui.painter_at(rect).with_clip_rect(rect);
            // Translate layout into screen rect
            let mut screen_layout = layout.clone();
            screen_layout.rect = rect;
            let delta = rect.min.to_vec2();
            for p in &mut screen_layout.prims {
                match p {
                    micro_parquet::charts::layout::Prim::Rect { rect: r, .. } => *r = r.translate(delta),
                    micro_parquet::charts::layout::Prim::Line { a, b, .. } => {
                        *a += delta;
                        *b += delta;
                    }
                    micro_parquet::charts::layout::Prim::Tris { tris, .. } => {
                        for t in tris {
                            for v in t {
                                *v += delta;
                            }
                        }
                    }
                    micro_parquet::charts::layout::Prim::Circle { c, .. }
                    | micro_parquet::charts::layout::Prim::Outline { c, .. } => *c += delta,
                }
            }
            for t in &mut screen_layout.texts {
                t.rect = t.rect.translate(delta);
            }
            crate::ui::chart_render::paint_layout(&painter, &screen_layout);

            if let Some(w) = join_warn {
                ui.add_space(spacing::XS);
                let tone = if w.contains("unmatched") || w.contains("No map") {
                    chips::BadgeTone::Warn
                } else {
                    chips::BadgeTone::Good
                };
                chips::status_badge(ui, &w, tone);
            }

            ui.add_space(spacing::SM);
            ui.horizontal_wrapped(|ui| {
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
                        // Render light print-safe layout for PDF
                        let (pdf_layout, _, _, _) = build_extended_chart(
                            state,
                            df,
                            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(750.0, 500.0)),
                            false,
                        );
                        match export_layout_pdf(state.selected.label(), &pdf_layout, &dest) {
                            Ok(()) => state.status = Some(format!("Exported vector PDF to {}", dest.display())),
                            Err(e) => state.status = Some(format!("PDF export failed: {e}")),
                        }
                    }
                }
                if let Some(st) = &state.status {
                    chips::status_badge(ui, st, chips::BadgeTone::Info);
                }
            });
        });
}
