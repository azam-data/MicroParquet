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

    // Verify standalone offline HTML (with ECharts + registerMap) and vector PDF export using real data
    use polars::prelude::NamedFrom;
    let sample_df = polars::prelude::DataFrame::new(vec![
        polars::prelude::Series::new("Region".into(), vec!["Dhaka", "Chattogram", "Sylhet"]),
        polars::prelude::Series::new("Revenue".into(), vec![640.0_f64, 430.0, 210.0]),
        polars::prelude::Series::new("Margin".into(), vec![14.2_f64, 11.8, 9.5]),
    ])
    .expect("sample df");
    app.shell6.charts_abc.selected = ExtendedChartKind::ChoroplethMap;
    let (layout, opt, map_reg, _) = build_extended_chart(
        &app.shell6.charts_abc,
        Some(&sample_df),
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(720.0, 480.0)),
        false,
    )
    .expect("build choropleth on real data");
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
    let pairs =
        crate::ui::charts_abc::extract_pairs(Some(chart_df), "Category", "Amount", "Rate", None)
            .expect("extract pairs");
    assert_eq!(pairs.cats.len(), expected_by_cat.len());
    for (c, v) in pairs.cats.iter().zip(&pairs.v1) {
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

#[test]
fn group_b_no_fake_data_top_n_other_and_null_exclusion() {
    use crate::ui::charts_abc::{build_extended_chart, extract_pairs, ChartsAbcUi, ExtendedChartKind};
    use polars::prelude::*;

    // 1. Table with NO numeric column returns explicit empty-state error, never fake demo numbers
    let text_only = DataFrame::new(vec![
        Series::new("Branch".into(), vec!["Dhaka", "Sylhet"]),
        Series::new("Manager".into(), vec!["Amina", "Karim"]),
    ])
    .unwrap();
    let state = ChartsAbcUi {
        selected: ExtendedChartKind::Combo,
        ..Default::default()
    };
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 320.0));
    let err = build_extended_chart(&state, Some(&text_only), rect, false)
        .expect_err("text-only table must not substitute demo data");
    assert_eq!(err, "Pick a numeric column for Value");
    assert!(
        build_extended_chart(&state, None, rect, false).is_err(),
        "None table must show empty state, not fake numbers"
    );

    // 2. Table with 30 categories shows all 30 by default, or Top N + Other when N is set
    let cats30: Vec<String> = (1..=30).map(|i| format!("Cat_{i:02}")).collect();
    let vals30: Vec<f64> = (1..=30).map(|i| (i * 10) as f64).collect();
    let df30 = DataFrame::new(vec![
        Series::new("Category".into(), cats30),
        Series::new("Amount".into(), vals30),
    ])
    .unwrap();

    let all = extract_pairs(Some(&df30), "Category", "Amount", "", None).unwrap();
    assert_eq!(all.cats.len(), 30, "default top_n=None must keep all 30 categories");
    assert_eq!(all.other_count, 0);

    let top10 = extract_pairs(Some(&df30), "Category", "Amount", "", Some(10)).unwrap();
    assert_eq!(top10.cats.len(), 11, "Top 10 + Other = 11 buckets");
    assert_eq!(top10.other_count, 20);
    assert_eq!(top10.cats.last().map(String::as_str), Some("Other"));
    // Bottom 20 categories are 10 + 20 + ... + 200 = 2100
    assert!((top10.v1[10] - 2100.0).abs() < 1e-9, "Other bucket sum = {}", top10.v1[10]);

    let state_top10 = ChartsAbcUi {
        selected: ExtendedChartKind::Pareto,
        cat_col: "Category".into(),
        val_col: "Amount".into(),
        top_n: Some(10),
        ..Default::default()
    };
    let (_, _, _, notes) = build_extended_chart(&state_top10, Some(&df30), rect, false).unwrap();
    assert!(
        notes.iter().any(|n| n.contains("Top 10 + Other")),
        "expected Top 10 + Other note, got {notes:?}"
    );

    // 3. Null values are excluded (never treated as 0) and counted in the note
    let df_nulls = DataFrame::new(vec![
        Series::new("Category".into(), vec![Some("A"), Some("A"), Some("B"), Some("C"), None, Some("")]),
        Series::new("Amount".into(), vec![Some(100.0_f64), None, Some(50.0), None, Some(999.0), Some(888.0)]),
    ])
    .unwrap();
    let state_nulls = ChartsAbcUi {
        selected: ExtendedChartKind::Combo,
        cat_col: "Category".into(),
        val_col: "Amount".into(),
        ..Default::default()
    };
    let p_nulls = extract_pairs(Some(&df_nulls), "Category", "Amount", "", None).unwrap();
    // 4 blank rows: (A, None), (C, None), (None, 999), ("", 888). Only (A, 100) and (B, 50) remain!
    assert_eq!(p_nulls.blank_count, 4);
    assert_eq!(p_nulls.cats, vec!["A", "B"]);
    assert_eq!(p_nulls.v1, vec![100.0, 50.0]);
    let (_, _, _, null_notes) = build_extended_chart(&state_nulls, Some(&df_nulls), rect, false).unwrap();
    assert!(
        null_notes.iter().any(|n| n == "4 blank values left out"),
        "expected '4 blank values left out', got {null_notes:?}"
    );
}

#[test]
fn group_c_project_roundtrip_saves_formula_measures_meta_and_wave_a_chart() {
    use crate::ui::charts_abc::ExtendedChartKind;
    use micro_parquet::formula_measures::FilterContext;
    use micro_parquet::measures::{MeasureKind, MeasureMeta, RagBand, TimePreset};
    use micro_parquet::project::{load_project, write_project, Project};
    use polars::prelude::*;

    let df = DataFrame::new(vec![
        Series::new("Region".into(), vec!["Dhaka", "Chattogram", "Sylhet"]),
        Series::new("Revenue".into(), vec![640.0_f64, 430.0, 210.0]),
    ])
    .unwrap();

    // 1. Build a formula measure with folder, kind, time preset, and RAG target band + Wave A chart
    let mut app = crate::ui::tests::test_app("group_c_roundtrip");
    app.shell6.formula_engine.define("NetRevenue", "SUM(Revenue) * 0.9").unwrap();
    app.shell6.formula_sources.insert("NetRevenue".into(), "SUM(Revenue) * 0.9".into());
    let expected_meta = MeasureMeta {
        folder: Some("Finance".into()),
        kind: MeasureKind::Flow,
        time_presets: vec![TimePreset::Ytd, TimePreset::Mtd],
        target_band: Some(RagBand {
            red_threshold: 500.0,
            green_threshold: 1000.0,
            higher_is_better: true,
        }),
    };
    app.shell6.formula_metas.insert("NetRevenue".into(), expected_meta.clone());

    let before_val = app
        .shell6
        .formula_engine
        .eval_str(&df, "[NetRevenue]", &FilterContext::new())
        .unwrap()
        .as_number()
        .unwrap();
    assert!((before_val - 1152.0).abs() < 1e-6);

    app.shell6.charts_abc.selected = ExtendedChartKind::Pareto;
    app.shell6.charts_abc.cat_col = "Region".into();
    app.shell6.charts_abc.val_col = "Revenue".into();
    app.shell6.charts_abc.top_n = Some(5);
    let saved_chart = app.shell6.charts_abc.to_saved_chart("ext_chart_1".into());
    app.add_extended_chart_to_dashboard(saved_chart.clone());

    // 2. Save to a .pvproj file (and verify it also loads cleanly as .mpproj / cross-edition)
    let mut proj = Project::default();
    proj.model.formula_measures = app.shell6.export_formula_measures();
    proj.extended_charts = app.project.extended_charts.clone();
    proj.dashboard = app.project.dashboard.clone();

    let proj_path = app.paths.temp_dir.join("group_c_test.pvproj");
    std::fs::create_dir_all(&app.paths.temp_dir).unwrap();
    write_project(&proj_path, &proj).expect("write project");

    // 3. Reopen into a fresh app state and verify every field & evaluated number matches
    let loaded = load_project(&proj_path).expect("load saved project");
    let mut reopened = crate::ui::tests::test_app("group_c_reopened");
    reopened.shell6.import_formula_measures(&loaded.model.formula_measures);
    reopened.project.extended_charts = loaded.extended_charts.clone();
    reopened.project.dashboard = loaded.dashboard.clone();
    if let Some(first) = reopened.project.extended_charts.first().cloned() {
        reopened.shell6.charts_abc.load_saved_chart(&first);
    }

    assert_eq!(reopened.shell6.formula_metas.get("NetRevenue"), Some(&expected_meta));
    let after_val = reopened
        .shell6
        .formula_engine
        .eval_str(&df, "[NetRevenue]", &FilterContext::new())
        .unwrap()
        .as_number()
        .unwrap();
    assert!((after_val - before_val).abs() < 1e-9);
    assert_eq!(reopened.project.extended_charts, vec![saved_chart]);
    assert_eq!(reopened.shell6.charts_abc.selected, ExtendedChartKind::Pareto);
    assert_eq!(reopened.shell6.charts_abc.top_n, Some(5));
    assert_eq!(
        reopened.project.dashboard.as_ref().unwrap().pages[0].items.len(),
        1
    );

    // 4. Legacy project JSON without `formula_measures` or `extended_charts` still loads cleanly
    let legacy_json = r#"{"project_version": 1, "app_version": "1.10.0", "tabs": []}"#;
    let legacy: Project = serde_json::from_str(legacy_json).expect("legacy project loads");
    assert!(legacy.model.formula_measures.is_empty());
    assert!(legacy.extended_charts.is_empty());
}



