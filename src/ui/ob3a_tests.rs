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

#[test]
fn group_a_50k_row_table_measures_charts_and_report_studio_match_full_polars_table() {
    use polars::prelude::*;

    let n: usize = 50_000;
    let cats: Vec<String> = (0..n).map(|i| format!("Cat_{:02}", i % 10)).collect();
    let amounts: Vec<f64> = (0..n).map(|i| ((i % 97) + 1) as f64).collect();
    let rates: Vec<f64> = (0..n).map(|i| ((i % 13) + 1) as f64).collect();
    let mut full_df = DataFrame::new(vec![
        Series::new("Category".into(), cats),
        Series::new("Amount".into(), amounts),
        Series::new("Rate".into(), rates),
    ])
    .expect("build 50k df");

    // Ground-truth Polars aggregations over all 50,000 rows
    let expected_sum = full_df.column("Amount").unwrap().f64().unwrap().sum().unwrap();
    let expected_count = n as f64;
    let expected_avg = full_df.column("Amount").unwrap().f64().unwrap().mean().unwrap();
    let expected_grouped = full_df
        .clone()
        .lazy()
        .group_by([col("Category")])
        .agg([col("Amount").sum().alias("s")])
        .collect()
        .expect("polars group_by");
    let mut expected_by_cat = std::collections::BTreeMap::new();
    for i in 0..expected_grouped.height() {
        let k = expected_grouped.column("Category").unwrap().str().unwrap().get(i).unwrap().to_string();
        let v = expected_grouped.column("s").unwrap().f64().unwrap().get(i).unwrap();
        expected_by_cat.insert(k, v);
    }

    let mut app = crate::ui::tests::test_app("group_a_50k");
    app.use_shell6_rail = true;
    let pq_path = app.paths.temp_dir.join("group_a_50k.parquet");
    std::fs::create_dir_all(&app.paths.temp_dir).unwrap();
    ParquetWriter::new(std::fs::File::create(&pq_path).unwrap())
        .finish(&mut full_df)
        .expect("write 50k parquet");

    let ctx = egui::Context::default();
    crate::ui::theme::load_fonts(&ctx);
    let pump = |app: &mut crate::app::MicroParquetApp, ctx: &egui::Context, done: &dyn Fn(&crate::app::MicroParquetApp) -> bool| {
        for _ in 0..400 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
                ..Default::default()
            };
            let _ = ctx.run(input, |c| app.frame_ui(c));
            if done(app) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("timed out waiting for background job (status: {})", app.status_message);
    };

    // Open the 50,000-row parquet file; cached_slice is only 100 rows while total_rows is 50,000.
    app.open_data_file(pq_path, false);
    pump(&mut app, &ctx, &|a| !a.tabs.is_empty() && a.tabs[0].total_rows == n);
    assert_eq!(app.tabs[0].total_rows, n);
    assert!(
        app.tabs[0].cached_slice.height() <= 1000,
        "cached_slice should only hold the viewport slice, got {}",
        app.tabs[0].cached_slice.height()
    );

    // 1. Measures panel: SUM, COUNT, AVG off the UI thread over all 50,000 rows
    app.shell6.active_panel = micro_parquet::shell6::Panel6::Measures;
    for (formula, expected) in [
        ("SUM(Amount)", expected_sum),
        ("COUNT(Amount)", expected_count),
        ("AVG(Amount)", expected_avg),
    ] {
        app.shell6.formula_preview = None;
        app.submit_formula_live_job(formula.to_string());
        pump(&mut app, &ctx, &|a| !a.shell6.formula_testing && a.shell6.formula_preview.is_some());
        let preview = app.shell6.formula_preview.as_deref().unwrap();
        let expected_str = format!("Live value = {expected:.4}");
        assert_eq!(preview, expected_str, "formula {formula} mismatch");
    }

    // 2. Extended Chart Studio: full-table load off the UI thread matches Polars group_by
    app.shell6.active_panel = micro_parquet::shell6::Panel6::Visuals;
    app.shell6.charts_abc.open = true;
    app.shell6.charts_abc.cat_col = "Category".into();
    app.shell6.charts_abc.val_col = "Amount".into();
    pump(&mut app, &ctx, &|a| a.shell6.charts_abc.full_df.is_some() && !a.shell6.charts_abc.full_df_loading);
    let chart_df = app.shell6.charts_abc.full_df.as_ref().unwrap();
    assert_eq!(chart_df.height(), n);
    let (chart_cats, chart_v1, _) =
        crate::ui::charts_abc::extract_pairs(Some(chart_df), "Category", "Amount", "Rate");
    assert_eq!(chart_cats.len(), expected_by_cat.len());
    for (c, v) in chart_cats.iter().zip(&chart_v1) {
        let exp = expected_by_cat[c];
        assert!((v - exp).abs() < 1e-6, "chart category {c}: got {v}, expected {exp}");
    }

    // 3. Report Studio: row_count == 50000 and live measure matches full 50,000-row sum
    app.shell6.formula_engine.define("TotalAmt", "SUM(Amount)").unwrap();
    app.shell6.report_live_sig.clear();
    app.shell6.report_narrative = "Rows={{row_count}}, Total={{TotalAmt}}".into();
    app.shell6.active_panel = micro_parquet::shell6::Panel6::ReportStudio;
    pump(&mut app, &ctx, &|a| !a.shell6.report_live_loading && a.shell6.report_live_values.contains_key("TotalAmt"));
    assert_eq!(
        app.shell6.report_live_values.get("TotalAmt").map(String::as_str),
        Some(format!("{expected_sum:.2}").as_str())
    );
    let mut live_vals = app.shell6.report_live_values.clone();
    live_vals.insert("row_count".into(), app.tabs[0].total_rows.to_string());
    let (resolved, _) =
        micro_parquet::report_studio::resolve_live_text(&app.shell6.report_narrative, &live_vals);
    assert_eq!(resolved, format!("Rows=50000, Total={expected_sum:.2}"));
}

