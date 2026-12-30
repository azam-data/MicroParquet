//! 4A — Live Extended Charts & Offline Maps Studio (Chart Waves A, B & C) mounted inside the Visuals panel.
//!
//! The numbers come from `charts::extended`: this file only offers the columns and draws. Covers all 23 extended chart forms:
//! - Wave A (Native + HTML + PDF): Combo, Funnel, Gauge, Radar, Pareto, Small Multiples
//! - Wave B (HTML-first — ECharts): Sunburst, Calendar Heatmap, Candlestick, Slope Chart, Gantt Timeline
//! - Wave C (Offline Maps — external GeoJSON packs): Filled Choropleth Map
//! - Wave D: Spine, Surplus and Deficit, Lollipop, Bump, Dot Plot, Dot Strip, Beeswarm, Fan Chart, Marimekko, Arc, Flow Map

use std::collections::BTreeMap;
use std::path::Path;

use eframe::egui;
#[cfg(not(test))]
use micro_parquet::charts::echarts::render_standalone_echarts_html;
use micro_parquet::charts::layout::ChartLayout;
use micro_parquet::charts::maps::{
    choropleth_echarts_option, discover_map_packs, layout_choropleth, load_geojson_file, pack_title,
    ChoroplethSpec, GeoFeatureCollection,
};
#[cfg(not(test))]
use micro_parquet::charts::pdf::export_layout_pdf;
use micro_parquet::charts::extended::{drawing, uses_top_n, wells, Drawing, ExtendedData, Wants, Well};
use micro_parquet::charts::wave_a::WaveAChart;
use micro_parquet::design::{active_palette, spacing, type_scale};
use micro_parquet::project::SavedExtendedChart;
use polars::prelude::DataType;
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
    // Wave D
    Spine,
    SurplusDeficit,
    Lollipop,
    Bump,
    DotPlot,
    DotStrip,
    Beeswarm,
    FanChart,
    Marimekko,
    Arc,
    FlowMap,
    /// A chart written as text in Vega or Vega-Lite (`recipes`).
    Recipe,
}

impl ExtendedChartKind {
    pub const WAVE_A: [ExtendedChartKind; 6] = [
        Self::Combo,
        Self::Funnel,
        Self::Gauge,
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
    pub const WAVE_D: [ExtendedChartKind; 11] = [
        Self::Lollipop,
        Self::DotPlot,
        Self::Spine,
        Self::Bump,
        Self::SurplusDeficit,
        Self::FanChart,
        Self::DotStrip,
        Self::Beeswarm,
        Self::Marimekko,
        Self::Arc,
        Self::FlowMap,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Combo => "Combo",
            Self::Funnel => "Funnel",
            Self::Gauge => "Gauge",
            Self::Radar => "Radar",
            Self::Pareto => "Pareto",
            Self::SmallMultiples => "Small Multiples",
            Self::Sunburst => "Sunburst",
            Self::CalendarHeatmap => "Calendar",
            Self::Candlestick => "Candlestick",
            Self::SlopeChart => "Slope",
            Self::GanttTimeline => "Gantt",
            Self::ChoroplethMap => "Choropleth Map",
            Self::Spine => "Spine",
            Self::SurplusDeficit => "Surplus and Deficit",
            Self::Lollipop => "Lollipop",
            Self::Bump => "Bump",
            Self::DotPlot => "Dot Plot",
            Self::DotStrip => "Dot Strip",
            Self::Beeswarm => "Beeswarm",
            Self::FanChart => "Fan Chart",
            Self::Marimekko => "Marimekko",
            Self::Arc => "Arc",
            Self::FlowMap => "Flow Map",
            Self::Recipe => micro_parquet::recipes::KIND,
        }
    }

    /// One line on what the form is for, as the main chart gallery shows it.
    pub fn blurb(self) -> &'static str {
        match self {
            Self::Combo => "Bars for one measure and a line for another over the same categories.",
            Self::Funnel => "Stages from the widest to the narrowest, to see where volume drops.",
            Self::Gauge => "The whole table's value against its target.",
            Self::Radar => "Two measures across several categories on spokes.",
            Self::Pareto => "Bars largest first with the running share, to find the few that make most of the total.",
            Self::SmallMultiples => "The same small line chart over time, one for each category.",
            Self::Sunburst => "Two levels as rings: each part of the total, and what is inside it.",
            Self::CalendarHeatmap => "The value of each day, at its place in the year.",
            Self::Candlestick => "The first, highest, lowest and last day of each week, month or year.",
            Self::SlopeChart => "Each category's start and end values joined by a line.",
            Self::GanttTimeline => "Tasks as bars from their start date to their end date.",
            Self::ChoroplethMap => "Values shaded on an offline map.",
            Self::Spine => "One value split into two sides, back to back, for each category.",
            Self::SurplusDeficit => "A line over time, filled where it is above or below zero, or another column.",
            Self::Lollipop => "A dot at the end of a thin line for each category, largest first.",
            Self::Bump => "How the ranking of categories changes from period to period.",
            Self::DotPlot => "Two dots joined by a line: two values, or the lowest and highest row of each category.",
            Self::DotStrip => "A dot for every row, on a line for each category.",
            Self::Beeswarm => "A dot for each item at its value, side by side so none is hidden; size can show a second value.",
            Self::FanChart => "Past months, then a forecast whose range widens the further it looks ahead.",
            Self::Marimekko => "Columns as wide as their share of the total, cut into parts.",
            Self::Arc => "A half circle of dots shared out between categories, like seats in a parliament.",
            Self::FlowMap => "Arrows between places on an offline map, as wide as the amount that moves.",
            Self::Recipe => "A chart written as text in Vega or Vega-Lite (Deneb): pick one that comes with the app, or open your own.",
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
            .chain(Self::WAVE_D)
            .chain([Self::Recipe])
            .find(|k| k.label().eq_ignore_ascii_case(label))
    }
}

/// Actions triggered by buttons in the Extended Chart Studio (Group C).
#[derive(Clone, Debug, PartialEq)]
pub enum ChartsAbcAction {
    SaveToProject(SavedExtendedChart),
    AddToDashboard(SavedExtendedChart),
    /// v6 V1: the chart as a block of the report (the Visuals library that did this is gone).
    AddToReport(SavedExtendedChart),
    AddToSlides(SavedExtendedChart),
    /// Opens the list of chart recipes.
    PickRecipe,
}

#[derive(Debug, Default)]
pub struct ChartsAbcUi {
    pub open: bool,
    pub selected: ExtendedChartKind,
    /// The columns picked so far, the typed target and the Top N. A blank column is filled in by the worker with the first one
    /// that fits. The form is `selected`.
    pub picks: SavedExtendedChart,
    /// The target as it is being typed.
    pub target_text: String,
    pub loaded_map: Option<GeoFeatureCollection>,
    pub status: Option<String>,
    /// The table's columns, for the pickers.
    pub columns: Vec<(String, DataType)>,
    /// R15: the numbers of the chart (one group-by over every row, worked out by Polars off the UI thread). Only the groups are
    /// kept, never a copy of the table.
    pub data: Option<Result<ExtendedData, String>>,
    /// Signature of the table and the picks that produced `data`.
    pub sig: String,
    /// True while a background `JobKind::ChartsAbc` job is working the numbers out.
    pub loading: bool,
}

/// A chart's name: its form and the column it shows.
pub fn title_of(c: &SavedExtendedChart) -> String {
    if let Some(r) = &c.recipe {
        return r.name.clone();
    }
    let what = if c.val_col.is_empty() { &c.cat_col } else { &c.val_col };
    if what.is_empty() { c.kind.clone() } else { format!("{} ({what})", c.kind) }
}

impl ChartsAbcUi {
    /// The chart as picked. The app fills in the tab and the columns the numbers were read from when it goes somewhere.
    pub fn to_saved_chart(&self, id: String) -> SavedExtendedChart {
        let recipe = self.picks.recipe.clone().filter(|_| self.selected == ExtendedChartKind::Recipe);
        let mut c = SavedExtendedChart { id, kind: self.selected.label().to_string(), tab: String::new(), recipe, ..self.picks.clone() };
        c.title = title_of(&c);
        c
    }

    /// R15: the numbers on screen as an exportable chart (Excel). A form the exports cannot draw is refused with the reason.
    pub fn exportable(&self, data: Option<&Result<ExtendedData, String>>) -> Result<ExtendedData, String> {
        micro_parquet::charts::extended::dashboard_form_check(self.selected.label())?;
        match data {
            Some(Ok(d)) => Ok(ExtendedData { chart: SavedExtendedChart { title: title_of(&d.chart), ..d.chart.clone() }, ..d.clone() }),
            Some(Err(e)) => Err(e.clone()),
            None => Err("The table is still loading. Try again in a moment.".to_string()),
        }
    }

    pub fn load_saved_chart(&mut self, c: &SavedExtendedChart) {
        if let Some(k) = ExtendedChartKind::from_label(&c.kind) {
            self.selected = k;
        }
        self.picks = c.clone();
        self.target_text = c.target.map(|t| t.to_string()).unwrap_or_default();
    }
}

/// Build the live `(ChartLayout, EChartsOption, optional_map_registration, notes)` for `state.selected`,
/// or `Err(empty_state_message)` when no valid data is available (never fake demo numbers).
#[allow(clippy::type_complexity)]
pub fn build_extended_chart(
    state: &ChartsAbcUi,
    data: Option<&Result<ExtendedData, String>>,
    rect: egui::Rect,
    dark: bool,
) -> Result<(ChartLayout, JsonValue, Option<(String, JsonValue)>, Vec<String>), String> {
    let data = match data {
        Some(Ok(d)) => d,
        Some(Err(e)) => return Err(e.clone()),
        None if state.loading => return Err("Working out the chart from every row\u{2026}".to_string()),
        None => return Err("Open a table on Home to build extended charts.".to_string()),
    };
    let mut notes = data.notes.clone();
    let title = title_of(&data.chart);
    if state.selected != ExtendedChartKind::ChoroplethMap {
        return micro_parquet::charts::looks::with_palette(data.chart.palette, || {
            let d = drawing(data, &title)?;
            Ok((d.layout(rect, dark), d.echarts(dark, &notes), None, notes))
        });
    }
    let values: BTreeMap<String, f64> = data.pairs.cats.iter().cloned().zip(data.pairs.v1.iter().copied()).collect();
    let Some(geo) = &state.loaded_map else {
        let d = Drawing::A(WaveAChart::Pareto {
            title: "Choropleth Map — load an external .geojson map pack".into(),
            value_label: data.chart.val_col.clone(),
            categories: data.pairs.cats.clone(),
            values: data.pairs.v1.clone(),
        });
        notes.push("No map pack loaded yet — pick a discovered pack or click 'Import GeoJSON…'.".into());
        return Ok((d.layout(rect, dark), d.echarts(dark, &notes), None, notes));
    };
    let spec = ChoroplethSpec { title, unit: data.chart.val_col.clone(), values, region_aliases: BTreeMap::from([("Barisal".into(), "Barishal".into())]) };
    let ((opt, report), (layout, _)) =
        micro_parquet::charts::looks::with_palette(data.chart.palette, || (choropleth_echarts_option(&spec, geo, dark), layout_choropleth(&spec, geo, rect.width(), rect.height(), dark)));
    notes.push(if report.unmatched_data_regions.is_empty() {
        format!("Matched {} region(s) on map '{}'", report.matched.len(), geo.map_name)
    } else {
        format!("Matched {} region(s); unmatched data regions: {}", report.matched.len(), report.unmatched_data_regions.join(", "))
    });
    Ok((layout, opt, Some((geo.map_name.clone(), geo.raw_geojson.clone())), notes))
}

/// The columns the form reads: a picker for each, showing the column in use. A gauge's target is a column or a typed number.
fn column_pickers(ui: &mut egui::Ui, state: &mut ChartsAbcUi, resolved: Option<&SavedExtendedChart>) {
    let pal = active_palette(ui.visuals().dark_mode);
    let caption = |t: &str| egui::RichText::new(t).size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary));
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::semibold("Columns:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
        for d in wells(state.selected.label()) {
            ui.label(caption(d.label));
            let picked = state.picks.column(d.well).to_string();
            let known = state.columns.iter().any(|(n, _)| *n == picked);
            let shown = if known { picked.clone() } else { resolved.map(|c| c.column(d.well).to_string()).unwrap_or_default() };
            let text = match (shown.is_empty(), d.well) {
                (false, _) => shown.clone(),
                (true, Well::Target) => "Typed number".to_string(),
                _ if d.optional => "None".to_string(),
                (true, _) => "Pick a column".to_string(),
            };
            let fits = |t: &DataType| match d.wants {
                Wants::Any => true,
                Wants::Number => t.is_numeric(),
                Wants::Date => matches!(t, DataType::Date | DataType::Datetime(_, _)),
            };
            crate::ui::kit::controls::combo::from_id_salt(("more_charts_well", d.label)).width(theme::MORE_CHARTS_WELL_W).selected_text(text).show_ui(ui, |ui| {
                let target = state.picks.column_mut(d.well);
                if d.well == Well::Target && ui.selectable_label(picked.is_empty(), "Typed number").clicked() {
                    target.clear();
                }
                if d.optional && ui.selectable_label(picked.is_empty(), "None").clicked() {
                    target.clear();
                }
                for (n, _) in state.columns.iter().filter(|(_, t)| fits(t)) {
                    if ui.selectable_label(*n == shown, n).clicked() {
                        *target = n.clone();
                    }
                }
            });
            if d.well == Well::Target && !known {
                let r = ui.add(egui::TextEdit::singleline(&mut state.target_text).hint_text("Target").desired_width(theme::MORE_CHARTS_TARGET_W));
                if r.changed() {
                    let t = state.target_text.replace([',', ' '], "");
                    state.picks.target = t.parse::<f64>().ok().filter(|v| v.is_finite());
                }
                if !state.target_text.trim().is_empty() && state.picks.target.is_none() {
                    ui.label(egui::RichText::new("Type a number, such as 1,250,000").size(type_scale::CAPTION).color(theme::rgb(pal.status.bad.fg)));
                }
            }
        }
    });
}

/// The row of the recipe in use, with the way to the list.
fn recipe_row(ui: &mut egui::Ui, state: &mut ChartsAbcUi, action: &mut Option<ChartsAbcAction>) {
    let pal = active_palette(ui.visuals().dark_mode);
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::semibold("Recipes:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
        if let Some(name) = state.picks.recipe.as_ref().map(|r| r.name.clone()) {
            if chips::chip(ui, &name, state.selected == ExtendedChartKind::Recipe).clicked() {
                state.selected = ExtendedChartKind::Recipe;
            }
        }
        if theme::xs_button(ui, "Pick a recipe\u{2026}").clicked() {
            *action = Some(ChartsAbcAction::PickRecipe);
        }
    });
}

/// The columns the recipe asks for, and how its rows are made.
fn recipe_pickers(ui: &mut egui::Ui, state: &mut ChartsAbcUi, resolved: Option<&SavedExtendedChart>) {
    use micro_parquet::recipes::{data::fits, RecipePick, Takes};
    let pal = active_palette(ui.visuals().dark_mode);
    let caption = |t: &str| egui::RichText::new(t).size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary));
    let columns = &state.columns;
    let Some(r) = state.picks.recipe.as_mut() else { return };
    let used = resolved.and_then(|c| c.recipe.as_ref());
    let every_row = r.every_row;
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::semibold("Columns:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
        for f in r.fields.clone() {
            // what is in use: the pick, or what the app found for a blank one
            let now = r.pick(&f.key).filter(|p| columns.iter().any(|(n, _)| *n == p.column)).cloned().or_else(|| used.and_then(|u| u.pick(&f.key)).cloned());
            let kind = match f.takes {
                Takes::Any => "",
                Takes::Number => " (number)",
                Takes::Date => " (date)",
            };
            let name = ui.label(caption(&format!("{}{kind}", f.label)));
            if !f.about.is_empty() {
                name.on_hover_text(&f.about);
            }
            let text = now.as_ref().map(|p| p.column.clone()).unwrap_or_else(|| if f.optional { "None" } else { "Pick a column" }.to_string());
            let mut picked: Option<Option<RecipePick>> = None;
            crate::ui::kit::controls::combo::from_id_salt(("recipe_field", &f.key)).width(theme::MORE_CHARTS_WELL_W).selected_text(text).show_ui(ui, |ui| {
                if f.optional && ui.selectable_label(now.is_none(), "None").clicked() {
                    picked = Some(None);
                }
                for (n, t) in columns.iter().filter(|(_, t)| fits(f.takes, t)) {
                    if ui.selectable_label(now.as_ref().is_some_and(|p| p.column == *n), n).clicked() {
                        picked = Some(Some(RecipePick { field: f.key.clone(), column: n.clone(), total: f.total && t.is_numeric() }));
                    }
                }
            });
            // a number is the total of its group, unless each of its values is meant
            if let Some(p) = now.as_ref().filter(|p| !every_row && columns.iter().any(|(n, t)| *n == p.column && t.is_numeric())) {
                let tip = "Total: the sum for each group (a rate is averaged, weighted by its balance).\nEach value: a mark for each different value.";
                if chips::chip(ui, if p.total { "Total" } else { "Each value" }, false).on_hover_text(tip).clicked() {
                    picked = Some(Some(RecipePick { total: !p.total, ..p.clone() }));
                }
            }
            if let Some(p) = picked {
                r.picks.retain(|x| x.field != f.key);
                r.picks.extend(p);
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::semibold("Rows:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
        for (each, name, tip) in [(false, "One row for each group", "The totals are worked out by the app before the recipe draws them."), (true, "Every row of the table", "For a recipe that counts, averages or spreads the rows by itself. At most 10,000 rows.")] {
            if chips::chip(ui, name, r.every_row == each).on_hover_text(tip).clicked() {
                r.every_row = each;
            }
        }
        let by: Vec<&str> = [r.author.as_str(), r.licence.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
        if !by.is_empty() {
            ui.label(caption(&format!("Recipe by {}", by.join(", "))));
        }
    });
}

/// Renders the interactive Wave A / B / C Extended Charts & Offline Maps studio panel.
pub fn render_charts_abc_studio(
    ui: &mut egui::Ui,
    state: &mut ChartsAbcUi,
    data: Option<&Result<ExtendedData, String>>,
    data_dir: &Path,
    saved_charts: &[SavedExtendedChart],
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
                if state.loading {
                    chips::status_badge(ui, "Working out the chart\u{2026}", chips::BadgeTone::Info);
                }
            });
            ui.add_space(spacing::XS);

            if !saved_charts.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::semibold("Saved charts:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                    for sc in saved_charts {
                        let same = |c: &SavedExtendedChart| SavedExtendedChart { id: sc.id.clone(), title: sc.title.clone(), tab: sc.tab.clone(), ..c.clone() } == *sc;
                        let active = matches!(data, Some(Ok(d)) if same(&d.chart));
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
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::semibold("Rank, spread, share and flow:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                for k in ExtendedChartKind::WAVE_D {
                    if chips::chip(ui, k.label(), state.selected == k).clicked() {
                        state.selected = k;
                    }
                }
            });
            recipe_row(ui, state, &mut action);
            // Top N cut-off row (default: All categories; when set, tail is folded into "Other")
            let form = state.selected.label();
            if uses_top_n(form) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::semibold("Categories:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                    // Wave D keeps to what its drawing has room for; ranks, single dots and arrows can't be added up as "Other"
                    let all = if ExtendedChartKind::WAVE_D.contains(&state.selected) { "Automatic" } else { "All" };
                    let other = if matches!(state.selected, ExtendedChartKind::Bump | ExtendedChartKind::Beeswarm | ExtendedChartKind::FlowMap) { "" } else { " + Other" };
                    for opt in [None, Some(5), Some(10), Some(15), Some(20)] {
                        let label = opt.map(|n: usize| format!("Top {n}{other}")).unwrap_or_else(|| all.to_string());
                        if chips::chip(ui, &label, state.picks.top_n == opt).clicked() {
                            state.picks.top_n = opt;
                        }
                    }
                });
            }
            if state.selected == ExtendedChartKind::FanChart {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::semibold("Months ahead:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                    for n in [3, 6, 9, 12] {
                        if chips::chip(ui, &n.to_string(), state.picks.months_ahead.unwrap_or(6) == n).clicked() {
                            state.picks.months_ahead = Some(n);
                        }
                    }
                });
            }

            // a recipe brings its own colours
            if state.selected != ExtendedChartKind::Recipe {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::semibold("Colours:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                    for p in micro_parquet::charts::looks::ChartPalette::ALL {
                        if chips::chip(ui, p.label(), state.picks.palette == p).clicked() {
                            state.picks.palette = p;
                        }
                    }
                });
            }

            let resolved = data.and_then(|d| d.as_ref().ok()).map(|d| d.chart.clone());
            if state.selected == ExtendedChartKind::Recipe {
                recipe_pickers(ui, state, resolved.as_ref());
            } else {
                column_pickers(ui, state, resolved.as_ref());
            }

            if state.selected == ExtendedChartKind::FlowMap {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::semibold("Map:").size(type_scale::CAPTION).color(theme::rgb(pal.text.secondary)));
                    let auto = match resolved.as_ref().filter(|c| state.picks.map.is_empty() && !c.map.is_empty()) {
                        Some(c) => format!("Automatic ({})", pack_title(&c.map)),
                        None => "Automatic".to_string(),
                    };
                    if chips::chip(ui, &auto, state.picks.map.is_empty()).clicked() {
                        state.picks.map.clear();
                    }
                    for pack in &packs {
                        if chips::chip(ui, &pack_title(&pack.id), state.picks.map == pack.id).clicked() {
                            state.picks.map = pack.id.clone();
                        }
                    }
                    if buttons::button(ui, "Import a map\u{2026}", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                        #[cfg(not(test))]
                        if let Some(p) = rfd::FileDialog::new().add_filter("GeoJSON", &["geojson", "json"]).pick_file() {
                            match micro_parquet::charts::maps::keep_pack(&p) {
                                Ok(id) => {
                                    state.status = Some(format!("Imported the map '{}'.", pack_title(&id)));
                                    state.picks.map = id;
                                }
                                Err(e) => state.status = Some(format!("{e:#}")),
                            }
                        }
                    }
                });
            }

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
            let preview_h = if ExtendedChartKind::WAVE_D.contains(&state.selected) || state.selected == ExtendedChartKind::Recipe { theme::MORE_CHARTS_TALL_H } else { theme::MORE_CHARTS_H };
            let local_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(preview_w, preview_h));
            match micro_parquet::recipes::draw::on_screen(ui.ctx(), || build_extended_chart(state, data, local_rect, dark)) {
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
                    crate::ui::chart_render::paint_with_tips(ui, egui::Id::unique("more_charts_canvas"), rect, layout.clone());

                    if !notes.is_empty() {
                        ui.add_space(spacing::XS);
                        ui.horizontal_wrapped(|ui| {
                            for note in &notes {
                                let tone = if note.contains("unmatched")
                                    || note.contains("No map")
                                    || note.contains("left out")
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
                        if buttons::button(ui, "Add to Slides", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default()).clicked() {
                            let id = format!("ext_chart_{}", saved_charts.len() + 1);
                            action = Some(ChartsAbcAction::AddToSlides(state.to_saved_chart(id)));
                        }
                        if buttons::button(ui, if echarts_opt.is_null() { "Export HTML" } else { "Export Interactive HTML (ECharts)" }, buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                            #[cfg(not(test))]
                            if let Some(dest) = rfd::FileDialog::new()
                                .add_filter("HTML Report", &["html"])
                                .set_file_name(format!("{}.html", state.selected.label().to_lowercase().replace(' ', "_")))
                                .save_file()
                            {
                                let reg_ref = map_reg.as_ref().map(|(n, v)| (n.as_str(), v));
                                // Wave D's page is the drawing itself, on a sheet of its own
                                let html = if echarts_opt.is_null() {
                                    let sheet = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 600.0));
                                    match build_extended_chart(state, data, sheet, dark) {
                                        Ok((l, _, _, notes)) => micro_parquet::charts::svg::layout_page(&l, state.selected.label(), &notes),
                                        Err(e) => e,
                                    }
                                } else {
                                    render_standalone_echarts_html(state.selected.label(), &echarts_opt, reg_ref)
                                };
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
                                    data,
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
                            match state.exportable(data) {
                                Err(why) => state.status = Some(why),
                                Ok(chart) => {
                                    #[cfg(not(test))]
                                    if let Some(dest) = rfd::FileDialog::new()
                                        .add_filter("Excel workbook", &["xlsx"])
                                        .set_file_name(format!("{}.xlsx", state.selected.label().to_lowercase().replace(' ', "_")))
                                        .save_file()
                                    {
                                        state.status = Some(match micro_parquet::charts::xlsx::write_extended_xlsx(&dest, &chart) {
                                            Ok(_) => format!("Exported Excel workbook to {}", dest.display()),
                                            Err(e) => format!("Excel export failed: {e:#}"),
                                        });
                                    }
                                    #[cfg(test)]
                                    let _ = chart;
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

