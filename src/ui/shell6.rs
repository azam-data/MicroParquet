//! OB3a.3: Shared 6-panel navigation rail, Measures panel, Visuals shelf bar,
//! and Report studio preview shared by both Pivotry and MicroParquet.

use crate::ui::kit::{buttons, chips, nav};
use crate::ui::theme;
use crate::ui::tile;
use eframe::egui;
use micro_parquet::design::{active_palette, radius, spacing, stroke, type_scale};
use micro_parquet::measures::{MeasureKind, MeasureMeta, TimePreset};
use micro_parquet::shell6::{
    AppMode, Panel6, RailGroup, VisualFilter, RAIL_COLLAPSED_W, RAIL_EXPANDED_W,
};

#[derive(Clone, Debug, Default)]
pub struct Shell6Ui {
    pub active_panel: Panel6,
    pub mode: AppMode,
    pub rail_collapsed: bool,
    pub visual_filter: VisualFilter,
    pub report_portrait: bool,
    pub draft_measure: MeasureMeta,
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
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let target_w = if state.rail_collapsed { RAIL_COLLAPSED_W } else { RAIL_EXPANDED_W };
    ui.set_min_width(target_w);
    ui.set_max_width(target_w);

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
            let clicked = if state.rail_collapsed {
                nav::rail_item(ui, panel_glyph(panel), panel.label(), selected).clicked()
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
                let r = ui
                    .add_sized(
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
                    .on_hover_text(panel.purpose());
                r.clicked()
            };
            if clicked {
                state.active_panel = panel;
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
            }
        }
    });
}

/// Renders the OB3a Measures panel (folders, Stock/Flow/Ratio kind, time-intelligence presets, RAG target band).
pub fn render_measures_panel(ui: &mut egui::Ui, state: &mut Shell6Ui, measure_names: &[String]) {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let avail = ui.available_rect_before_wrap();
    tile::page_canvas(ui, avail, dark);

    egui::Frame::none()
        .inner_margin(egui::Margin::same(spacing::MD))
        .show(ui, |ui| {
            ui.label(
                theme::semibold("Measures")
                    .size(type_scale::TITLE)
                    .color(theme::rgb(pal.text.primary)),
            );
            ui.add_space(spacing::SM);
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
                            "{} defined measure(s) available across Pivots, Charts, and Studios.",
                            measure_names.len()
                        ))
                        .size(type_scale::CAPTION)
                        .color(theme::rgb(pal.text.secondary)),
                    );
                });
        });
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

/// Renders the OB3a Report studio paginated A4 preview shell (portrait / landscape).
pub fn render_report_studio_panel(ui: &mut egui::Ui, state: &mut Shell6Ui, title: &str) {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let avail = ui.available_rect_before_wrap();
    tile::page_canvas(ui, avail, dark);

    egui::Frame::none()
        .inner_margin(egui::Margin::same(spacing::MD))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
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
            });
            ui.add_space(spacing::SM);
            let page_w = if state.report_portrait { 360.0_f32 } else { 480.0_f32 }
                .min((ui.available_width() - 24.0).max(200.0));
            let page_h = if state.report_portrait {
                (page_w * 1.414).min(360.0)
            } else {
                (page_w / 1.414).min(320.0)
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
            p.text(
                rect.left_top() + egui::vec2(14.0, 14.0),
                egui::Align2::LEFT_TOP,
                title,
                egui::FontId::new(type_scale::TILE_TITLE, theme::family_semibold()),
                theme::rgb(light.text.primary),
            );
            p.text(
                egui::pos2(rect.right() - 14.0, rect.bottom() - 12.0),
                egui::Align2::RIGHT_BOTTOM,
                "Page 1 of 1",
                egui::FontId::proportional(type_scale::CAPTION),
                theme::rgb(light.text.secondary),
            );
        });
}
