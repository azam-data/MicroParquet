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
                            let mut model = micro_parquet::model::Model::default();
                            for (n, f) in [("Total Revenue", "SUM(Revenue)"), ("Net Margin %", "DIVIDE(SUM(Margin), SUM(Revenue))")] {
                                model.formula_measures.push(micro_parquet::model::SavedFormulaMeasure { name: n.into(), formula: f.into(), meta: Default::default() });
                            }
                            render_measures_panel(ui, &mut state, &model.measure_list());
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
        Some(&crate::ui::charts_abc::extract_pairs(Some(&sample_df), "", "", "", None)),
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
        app.shell6.explain_for = "Test".into();
        app.submit_formula_live_job("Test".into(), Some((formula.to_string(), Default::default())));
        pump(&mut app, &ctx, &|a| !a.shell6.formula_testing && a.shell6.formula_preview.is_some());
        let x = match app.shell6.measure_explain.clone() {
            Some(Ok(x)) => x,
            other => panic!("formula {formula}: {other:?}"),
        };
        let got = x.value.as_number().expect("a number");
        assert!((got - expected).abs() < 1e-6 * expected.abs().max(1.0), "formula {formula}: got {got}, expected {expected}");
        assert_eq!(x.rows_read, n, "the whole table, not the on-screen rows");
    }

    // 2. Extended Chart Studio: full-table load off the UI thread matches Polars group_by
    app.shell6.active_panel = micro_parquet::shell6::Panel6::Visuals;
    app.shell6.charts_abc.open = true;
    app.shell6.charts_abc.cat_col = "Category".into();
    app.shell6.charts_abc.val_col = "Amount".into();
    app.shell6.charts_abc.val2_col = "Rate".into();
    pump(&mut app, &ctx, &|a| a.shell6.charts_abc.pairs.is_some() && !a.shell6.charts_abc.pairs_loading);
    // only the groups are kept: no copy of the 50,000 rows
    let pairs = app.shell6.charts_abc.pairs.clone().unwrap().expect("extract pairs");
    assert_eq!(pairs.rows, n, "every row was read");
    assert_eq!(pairs.cats.len(), expected_by_cat.len());
    for (c, v) in pairs.cats.iter().zip(&pairs.v1) {
        let exp = expected_by_cat[c];
        assert!((v - exp).abs() < 1e-6, "chart category {c}: got {v}, expected {exp}");
    }

    // 3. Report Studio: row_count == 50000 and live measure matches full 50,000-row sum
    app.project.model.formula_measures.push(micro_parquet::model::SavedFormulaMeasure { name: "TotalAmt".into(), formula: "SUM(Amount)".into(), meta: Default::default() });
    app.shell6.report_live_sig.clear();
    app.shell6.report.add(micro_parquet::report_studio::DesignBlockKind::Text { template: "Rows={{row_count}}, Total={{TotalAmt}}".into() }, None);
    app.shell6.active_panel = micro_parquet::shell6::Panel6::ReportStudio;
    pump(&mut app, &ctx, &|a| !a.shell6.report_live_loading && a.shell6.report_live_values.contains_key("TotalAmt"));
    assert_eq!(
        app.shell6.report_live_values.get("TotalAmt").map(String::as_str),
        Some(format!("{expected_sum:.2}").as_str())
    );
    let mut live_vals = app.shell6.report_live_values.clone();
    live_vals.insert("row_count".into(), app.tabs[0].total_rows.to_string());
    let (resolved, _) =
        micro_parquet::report_studio::resolve_live_text("Rows={{row_count}}, Total={{TotalAmt}}", &live_vals);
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
    let err = build_extended_chart(&state, Some(&pairs_for(&state, &text_only)), rect, false)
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
    let (_, _, _, notes) = build_extended_chart(&state_top10, Some(&pairs_for(&state_top10, &df30)), rect, false).unwrap();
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
    let (_, _, _, null_notes) = build_extended_chart(&state_nulls, Some(&pairs_for(&state_nulls, &df_nulls)), rect, false).unwrap();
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
    let expected_meta = MeasureMeta {
        folder: Some("Finance".into()),
        kind: MeasureKind::Flow,
        time_presets: vec![TimePreset::Ytd, TimePreset::Mtd],
        target_band: Some(RagBand {
            red_threshold: 500.0,
            green_threshold: 1000.0,
            higher_is_better: true,
        }),
        date_column: None,
    };
    app.project.model.formula_measures.push(micro_parquet::model::SavedFormulaMeasure { name: "NetRevenue".into(), formula: "SUM(Revenue) * 0.9".into(), meta: expected_meta.clone() });

    let before_val = app
        .project
        .model
        .formula_engine()
        .0
        .eval_str(&df, "[NetRevenue]", &FilterContext::new())
        .unwrap()
        .as_number()
        .unwrap();
    assert!((before_val - 1152.0).abs() < 1e-6);

    app.shell6.charts_abc.selected = ExtendedChartKind::Pareto;
    app.shell6.charts_abc.cat_col = "Region".into();
    app.shell6.charts_abc.val_col = "Revenue".into();
    app.shell6.charts_abc.top_n = Some(5);
    let mut saved_chart = app.shell6.charts_abc.to_saved_chart("ext_chart_1".into());
    // R3: the chart keeps the tab it reads
    saved_chart.tab = "t1".into();
    app.add_extended_chart_to_dashboard(saved_chart.clone()).expect("a Pareto goes on the dashboard");

    // 2. Save to a .pvproj file (and verify it also loads cleanly as .mpproj / cross-edition)
    let mut proj = Project::default();
    proj.model.formula_measures = app.project.model.formula_measures.clone();
    proj.extended_charts = app.project.extended_charts.clone();
    proj.dashboard = app.project.dashboard.clone();

    let proj_path = app.paths.temp_dir.join("group_c_test.pvproj");
    std::fs::create_dir_all(&app.paths.temp_dir).unwrap();
    write_project(&proj_path, &proj).expect("write project");

    // 3. Reopen into a fresh app state and verify every field & evaluated number matches
    let loaded = load_project(&proj_path).expect("load saved project");
    let mut reopened = crate::ui::tests::test_app("group_c_reopened");
    reopened.project.model = loaded.model.clone();
    reopened.project.extended_charts = loaded.extended_charts.clone();
    reopened.project.dashboard = loaded.dashboard.clone();
    if let Some(first) = reopened.project.extended_charts.first().cloned() {
        reopened.shell6.charts_abc.load_saved_chart(&first);
    }

    assert_eq!(reopened.project.model.formula_metas().get("NetRevenue"), Some(&expected_meta));
    let after_val = reopened
        .project
        .model
        .formula_engine()
        .0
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

#[test]
fn group_e_sheet_picker_warnings_clipboard_and_two_sales_xlsx() {
    use micro_parquet::models::TabSource;
    use std::io::Write;

    let mut app = crate::ui::tests::test_app("group_e_ui");
    let ctx = egui::Context::default();
    crate::ui::theme::load_fonts(&ctx);
    let base = app.paths.temp_dir.join("group_e_workbooks");
    let dir_a = base.join("folder_a");
    let dir_b = base.join("folder_b");
    std::fs::create_dir_all(&dir_a).unwrap();
    std::fs::create_dir_all(&dir_b).unwrap();

    // Helper to build a minimal .xlsx workbook with 1 or 2 sheets + optional merged cell warning.
    let write_xlsx = |path: &std::path::Path, sheets: &[(&str, &str)], merged: bool| {
        let f = std::fs::File::create(path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();

        let mut sheet_tags = String::new();
        let mut rel_tags = String::new();
        for (i, (name, _)) in sheets.iter().enumerate() {
            let idx = i + 1;
            sheet_tags.push_str(&format!(r#"<sheet name="{name}" sheetId="{idx}" r:id="rId{idx}"/>"#));
            rel_tags.push_str(&format!(r#"<Relationship Id="rId{idx}" Target="worksheets/sheet{idx}.xml"/>"#));
        }
        z.start_file("xl/workbook.xml", opts).unwrap();
        z.write_all(format!("<workbook><sheets>{sheet_tags}</sheets></workbook>").as_bytes()).unwrap();
        z.start_file("xl/_rels/workbook.xml.rels", opts).unwrap();
        z.write_all(format!("<Relationships>{rel_tags}</Relationships>").as_bytes()).unwrap();
        for (i, (_, val)) in sheets.iter().enumerate() {
            let idx = i + 1;
            z.start_file(format!("xl/worksheets/sheet{idx}.xml"), opts).unwrap();
            let mc = if merged {
                r#"<mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>"#
            } else {
                ""
            };
            z.write_all(
                format!(
                    r#"<worksheet><sheetData>
                        <row r="1"><c r="A1" t="inlineStr"><is><t>Branch</t></is></c><c r="B1" t="inlineStr"><is><t>Sales</t></is></c></row>
                        <row r="2"><c r="A2" t="inlineStr"><is><t>{val}</t></is></c><c r="B2"><v>{}</v></c></row>
                    </sheetData>{mc}</worksheet>"#,
                    (idx * 100)
                )
                .as_bytes(),
            )
            .unwrap();
        }
        z.finish().unwrap();
    };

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

    // 1. Two-sheet workbook must open the sheet picker modal (NOT auto-open Sheet1)
    let multi = base.join("multi_sheet.xlsx");
    write_xlsx(&multi, &[("Summary", "Dhaka"), ("Detail", "Chattogram")], true);
    app.open_data_file(multi.clone(), false);
    // Render one frame with the sheet picker modal open to verify zero UI panics
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
            ..Default::default()
        },
        |c| app.frame_ui(c),
    );
    let pick = app
        .pending_xlsx_sheet_pick
        .as_ref()
        .expect("two-sheet workbook must open worksheet picker");
    assert_eq!(pick.sheets.len(), 2);
    assert_eq!(pick.sheets[0].name, "Summary");
    assert_eq!(pick.sheets[1].name, "Detail");
    assert!(app.tabs.is_empty(), "must wait for user to pick sheet");

    // Pick second sheet ("Detail") — also triggers merged-cell warning modal
    app.pending_xlsx_sheet_pick = None;
    app.import_xlsx_sheet(multi.clone(), Some("Detail"));
    pump(&mut app, &ctx, &|a| a.tabs.len() == 1);
    assert_eq!(app.tabs.len(), 1);
    assert_eq!(app.tabs[0].import_source_path.as_deref(), Some(multi.as_path()));
    assert_eq!(app.tabs[0].import_sheet_name.as_deref(), Some("Detail"));
    let warn_modal = app
        .import_warnings_modal
        .as_ref()
        .expect("merged cells must open import warnings modal");
    assert_eq!(warn_modal.warnings.len(), 1);
    app.import_warnings_modal = None;

    // 2. Two Sales.xlsx files from different folders open as two distinct tabs & temp files
    let sales_a = dir_a.join("Sales.xlsx");
    let sales_b = dir_b.join("Sales.xlsx");
    write_xlsx(&sales_a, &[("Sheet1", "North")], false);
    write_xlsx(&sales_b, &[("Sheet1", "South")], false);
    app.open_data_file(sales_a.clone(), false);
    pump(&mut app, &ctx, &|a| a.tabs.len() == 2);
    app.open_data_file(sales_b.clone(), false);
    pump(&mut app, &ctx, &|a| a.tabs.len() == 3);

    assert_eq!(app.tabs.len(), 3, "two Sales.xlsx files must open as two separate tabs");
    let tab_a = &app.tabs[1];
    let tab_b = &app.tabs[2];
    assert_ne!(tab_a.title, tab_b.title, "tabs must have distinct titles");
    let path_a = match &tab_a.source {
        TabSource::SingleFile { path, .. } => path.clone(),
        _ => panic!("expected SingleFile"),
    };
    let path_b = match &tab_b.source {
        TabSource::SingleFile { path, .. } => path.clone(),
        _ => panic!("expected SingleFile"),
    };
    assert_ne!(path_a, path_b, "two Sales.xlsx imports must not overwrite the same temp Parquet");
    assert_eq!(tab_a.import_source_path.as_deref(), Some(sales_a.as_path()));
    assert_eq!(tab_b.import_source_path.as_deref(), Some(sales_b.as_path()));
    // Verify the two temp Parquet files hold their own distinct data
    assert_eq!(tab_a.cached_slice.column("Branch").unwrap().str().unwrap().get(0), Some("North"));
    assert_eq!(tab_b.cached_slice.column("Branch").unwrap().str().unwrap().get(0), Some("South"));

    // 3. Clipboard paste imports tabular text via connectors::parse_clipboard_table
    app.import_clipboard_text("City\tDeposit\nDhaka\t500\nSylhet\t300")
        .expect("clipboard import succeeds");
    pump(&mut app, &ctx, &|a| a.tabs.len() == 4);
    assert_eq!(app.tabs.len(), 4);
    assert_eq!(app.tabs[3].total_rows, 2);
}

#[test]
fn group_f_visuals_shelves_viewer_mode_global_undo_and_all_panels_1536x864() {
    use micro_parquet::commands::CommandId;
    use micro_parquet::shell6::{AppMode, Panel6};

    let mut app = crate::ui::tests::test_app("group_f_shell");
    app.use_shell6_rail = true;
    let ctx = egui::Context::default();
    crate::ui::theme::load_fonts(&ctx);

    // Load a real table via clipboard so all panels have live columns & rows
    app.import_clipboard_text(
        "Region\tBranch\tSegment\tProduct\tQuarter\tAmount\tProfit\n\
         Dhaka\tMotijheel\tRetail\tDeposit\tQ1\t1000\t120\n\
         Chattogram\tAgrabad\tCorp\tLoan\tQ2\t2500\t310",
    )
    .expect("import sample table");
    for _ in 0..200 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1536.0, 864.0))),
            ..Default::default()
        };
        let _ = ctx.run(input, |c| app.frame_ui(c));
        if !app.tabs.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(app.tabs.len(), 1);

    // 1. Interactive Visuals shelves: unlimited Rows levels (4 levels) + sync to chart studio + GlobalUndoStack
    app.activate_panel6(Panel6::Visuals);
    app.shell6.push_undo("Add Region to Rows");
    app.shell6.shelf_rows = vec!["Region".into(), "Branch".into(), "Segment".into(), "Product".into()];
    app.shell6.shelf_cols = vec!["Quarter".into()];
    app.shell6.shelf_vals = vec!["Amount".into(), "Profit".into()];
    app.shell6.shelf_filters = vec!["Region".into()];
    app.shell6.sync_shelves_to_chart_studio();
    assert_eq!(app.shell6.shelf_rows.len(), 4, "Rows shelf must support unlimited fields");
    assert_eq!(app.shell6.charts_abc.cat_col, "Region");
    assert_eq!(app.shell6.charts_abc.val_col, "Amount");
    assert_eq!(app.shell6.charts_abc.val2_col, "Profit");

    // Global Ctrl+Z across panels undoes the shelf change, Ctrl+Y redoes it
    let undo_evt = egui::Event::Key {
        key: egui::Key::Z,
        physical_key: Some(egui::Key::Z),
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1536.0, 864.0))),
            modifiers: egui::Modifiers::COMMAND,
            events: vec![undo_evt],
            ..Default::default()
        },
        |c| app.frame_ui(c),
    );
    assert!(
        app.shell6.shelf_rows.is_empty(),
        "Ctrl+Z must undo Visuals shelf edit via GlobalUndoStack (status: {})",
        app.status_message
    );
    assert!(app.status_message.contains("Undid:"), "status: {}", app.status_message);

    let redo_evt = egui::Event::Key {
        key: egui::Key::Y,
        physical_key: Some(egui::Key::Y),
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1536.0, 864.0))),
            modifiers: egui::Modifiers::COMMAND,
            events: vec![redo_evt],
            ..Default::default()
        },
        |c| app.frame_ui(c),
    );
    assert_eq!(app.shell6.shelf_rows.len(), 4, "Ctrl+Y must redo Visuals shelf edit via GlobalUndoStack");
    assert!(app.status_message.contains("Redid:"), "status: {}", app.status_message);

    // 2. Viewer mode read-only enforcement blocks edits and saving over the project
    app.shell6.mode = AppMode::Viewer;
    for cmd in [CommandId::Filter, CommandId::CalcColumn, CommandId::ProjectSave, CommandId::ProjectSaveAs, CommandId::Undo] {
        let why = app.command_unavailable(cmd).expect("Viewer mode must block mutating command");
        assert!(why.contains("Viewer mode is read-only"), "unexpected reason for {cmd:?}: {why}");
    }
    app.project_save(None);
    assert!(
        app.status_message.contains("Viewer mode is read-only"),
        "project_save must refuse in Viewer mode, got: {}",
        app.status_message
    );
    app.shell6.mode = AppMode::Author;

    // 3. Screen test: all 6 panels (+ Home) in light & dark mode at 1536x864 and 125% scaling (ppp = 1.25)
    let all_panels = [
        Panel6::Home,
        Panel6::Data,
        Panel6::Model,
        Panel6::Measures,
        Panel6::Visuals,
        Panel6::DashboardStudio,
        Panel6::ReportStudio,
    ];
    for &dark in &[false, true] {
        app.dark_mode = dark;
        crate::ui::theme::apply_ui_theme(&ctx, dark, 1.0);
        for &ppp in &[1.0_f32, 1.25_f32] {
            ctx.set_pixels_per_point(ppp);
            for panel in all_panels {
                app.activate_panel6(panel);
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1536.0 / ppp, 864.0 / ppp),
                    )),
                    ..Default::default()
                };
                let out = ctx.run(input, |c| app.frame_ui(c));
                assert!(
                    !out.shapes.is_empty(),
                    "panel {panel:?} (dark={dark}, ppp={ppp}) produced empty paint output"
                );
            }
        }
    }

    // 4. Classic layout switch works cleanly
    app.use_shell6_rail = false;
    ctx.set_pixels_per_point(1.0);
    let out = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1536.0, 864.0))),
            ..Default::default()
        },
        |c| app.frame_ui(c),
    );
    assert!(!out.shapes.is_empty(), "Classic layout must render cleanly");
}

#[test]
fn group_g_about_box_matches_edition() {
    let mut app = crate::ui::tests::test_app("group_g_about");
    app.show_about = true;
    let ctx = egui::Context::default();
    crate::ui::theme::load_fonts(&ctx);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
        ..Default::default()
    };
    let _ = ctx.run(input.clone(), |c| app.frame_ui(c));
    let out = ctx.run(input, |c| app.frame_ui(c));

    let mut texts = Vec::new();
    fn collect_texts(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_texts(s, out);
                }
            }
            _ => {}
        }
    }
    for clipped in &out.shapes {
        collect_texts(&clipped.shape, &mut texts);
    }
    let all = texts.join("\n");

    #[cfg(feature = "banking")]
    {
        assert!(all.contains("MicroParquet v1.14.0"), "MicroParquet About: {all}");
        assert!(all.contains("portable_data"), "MicroParquet About: {all}");
    }
    #[cfg(not(feature = "banking"))]
    {
        let lower = all.to_ascii_lowercase();
        assert!(all.contains("Pivotry v0.1.0"), "Pivotry About: {all}");
        assert!(all.contains("pivotry_data"), "Pivotry About: {all}");
        for forbidden in ["1.14.0", "treasury", "alm", "crore", "lakh", "bdt"] {
            assert!(
                !lower.contains(forbidden),
                "Pivotry About box leaked '{forbidden}': {all}"
            );
        }
    }
}







/// The numbers the studio would hold for `state` over `df` (the job works them out from the table's plan).
fn pairs_for(state: &crate::ui::charts_abc::ChartsAbcUi, df: &polars::prelude::DataFrame) -> Result<crate::ui::charts_abc::ExtractedPairs, String> {
    crate::ui::charts_abc::extract_pairs(Some(df), &state.cat_col, &state.val_col, &state.val2_col, state.top_n)
}

#[test]
fn a_pdf_table_shows_its_numbers_plain_not_in_the_global_crore_scale() {
    use micro_parquet::models::{format_metric_value, NumberDisplayFormat};
    use polars::prelude::*;
    let mut app = crate::ui::tests::test_app("pdf_plain_numbers");
    app.use_shell6_rail = true;
    let (ctx, input) = screen(1.0, 1280.0, 720.0);
    theme::apply_ui_theme(&ctx, false, 1.0);
    let df = df!("Bank" => &["A", "B"], "June, 2026" => &[1234.5, 20.25]).expect("df");
    app.open_in_memory_df_plain("31Jul2026 page 1", df).expect("open");
    for _ in 0..400 {
        let _ = ctx.run(input.clone(), |c| app.frame_ui(c));
        if !app.tabs.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let tab = app.tabs.first().expect("the PDF table opened as a tab");
    let shown = format_metric_value(1234.5, "June, 2026", tab.col_formats.get("June, 2026"), NumberDisplayFormat::BdtCrore, 2);
    assert_eq!(shown, "1,234.50", "USD million figures are not divided into Crore");
    assert!(!tab.col_formats.contains_key("Bank"), "text columns have no number format");
}
