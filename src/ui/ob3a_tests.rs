//! OB3a UI acceptance tests:
//! - Renders the shared 6-panel rail (expanded 168 px & collapsed 48 px), Author & Viewer modes,
//!   Measures panel, Visuals shelf bar (with 5 Rows fields), and Report studio panel in light & dark
//!   at 800x560 and 1320x740.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::shell6::{
    render_measures_panel, render_rail6, render_report_studio_panel, render_visuals_shelf_bar,
    Shell6Ui,
};
use micro_parquet::shell6::{AppMode, Panel6};

#[test]
fn ob3a_six_panel_shell_renders_in_light_and_dark_at_two_sizes() {
    for (w, h) in [(800.0_f32, 560.0_f32), (1320.0, 740.0)] {
        for dark in [false, true] {
            let (ctx, input) = screen(1.0, w, h);
            theme::apply_ui_theme(&ctx, dark, 1.0);
            let mut state = Shell6Ui::default();

            for panel in Panel6::ALL {
                state.active_panel = panel;
                let out = ctx.run(input.clone(), |c| {
                    egui::SidePanel::left("ob3a_rail").show(c, |ui| {
                        render_rail6(ui, &mut state);
                    });
                    egui::CentralPanel::default().show(c, |ui| match state.active_panel {
                        Panel6::Measures => {
                            render_measures_panel(ui, &mut state, &["Total Revenue".into(), "Net Margin %".into()]);
                        }
                        Panel6::Visuals => {
                            render_visuals_shelf_bar(
                                ui,
                                &mut state,
                                &["Region", "Country", "Branch", "Product", "Channel"],
                                &["Quarter"],
                                &["Total Revenue"],
                            );
                        }
                        Panel6::ReportStudio => {
                            render_report_studio_panel(ui, &mut state, "Monthly Executive Pack");
                        }
                        _ => {
                            ui.label(panel.label());
                        }
                    });
                });
                assert!(
                    !out.shapes.is_empty(),
                    "panel {:?} produced no shapes at {w}x{h} dark={dark}",
                    panel
                );
            }

            // Collapsed 48 px rail + Viewer mode
            state.rail_collapsed = true;
            state.mode = AppMode::Viewer;
            let out = ctx.run(input.clone(), |c| {
                egui::SidePanel::left("ob3a_rail_v").show(c, |ui| {
                    render_rail6(ui, &mut state);
                });
                egui::CentralPanel::default().show(c, |ui| {
                    render_report_studio_panel(ui, &mut state, "Viewer Report");
                });
            });
            assert!(!out.shapes.is_empty());
        }
    }
}

#[test]
fn live_app_six_panel_shell_is_wired_into_frame_ui_for_all_panels() {
    let mut app = crate::ui::tests::test_app("live_shell6");
    app.use_shell6_rail = true;
    app.shell6.rail_collapsed = false;
    let (ctx, input) = screen(1.0, 1280.0, 720.0);
    theme::apply_ui_theme(&ctx, false, 1.0);

    for panel in Panel6::ALL {
        app.activate_panel6(panel);
        let out = ctx.run(input.clone(), |c| {
            app.frame_ui(c);
        });
        assert!(
            !out.shapes.is_empty(),
            "live frame_ui produced no shapes on panel {:?}",
            panel
        );
    }

    // Verify loading a built-in sample dataset works end-to-end into a live tab
    let df = micro_parquet::samples::SampleDataset::RetailSales.build();
    app.open_in_memory_df("Retail Sales", df).expect("open sample dataset");
    assert_eq!(app.shell6.active_panel, Panel6::Data);
}

#[test]
fn live_charts_abc_studio_renders_all_13_forms_and_exports_html_and_pdf() {
    use crate::ui::charts_abc::{build_extended_chart, ExtendedChartKind};

    let mut app = crate::ui::tests::test_app("live_charts_abc");
    app.use_shell6_rail = true;
    app.activate_panel6(Panel6::Visuals);
    app.shell6.charts_abc.open = true;

    let (ctx, input) = screen(1.0, 1280.0, 720.0);
    theme::apply_ui_theme(&ctx, false, 1.0);

    let all_kinds: Vec<ExtendedChartKind> = ExtendedChartKind::WAVE_A
        .into_iter()
        .chain(ExtendedChartKind::WAVE_B)
        .chain(ExtendedChartKind::WAVE_C)
        .collect();
    assert_eq!(all_kinds.len(), 13);

    for kind in all_kinds {
        app.shell6.charts_abc.selected = kind;
        let out = ctx.run(input.clone(), |c| {
            app.frame_ui(c);
        });
        assert!(
            !out.shapes.is_empty(),
            "extended chart {:?} produced no shapes in live frame_ui",
            kind
        );
    }

    // Verify standalone offline HTML (with ECharts + registerMap) and vector PDF export
    app.shell6.charts_abc.selected = ExtendedChartKind::ChoroplethMap;
    let (layout, opt, map_reg, _) = build_extended_chart(
        &app.shell6.charts_abc,
        None,
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(720.0, 480.0)),
        false,
    );
    let reg_ref = map_reg.as_ref().map(|(n, v)| (n.as_str(), v));
    let html = micro_parquet::charts::echarts::render_standalone_echarts_html("Map", &opt, reg_ref);
    assert!(html.contains("echarts.init") && !html.contains("https://cdn"));
    if map_reg.is_some() {
        assert!(html.contains("echarts.registerMap"));
    }

    let pdf_path = app.paths.temp_dir.join("wave_abc_test.pdf");
    let _ = std::fs::create_dir_all(&app.paths.temp_dir);
    micro_parquet::charts::pdf::export_layout_pdf("Wave ABC", &layout, &pdf_path)
        .expect("export Wave A/B/C layout to vector PDF");
    let pdf_bytes = std::fs::read(&pdf_path).expect("read exported PDF");
    assert!(pdf_bytes.starts_with(b"%PDF-"), "valid PDF header");
}
