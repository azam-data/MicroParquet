//! DS0.3 (5-scenario speed baseline), DS0.4 (Source Sans 3 tabular-figure specimen),
//! and DS0.6 (spaciousness baseline at 1320×740, 1536×864, 1920×1080, 1280×720).
//!
//! When `DS0_WRITE_BASELINE=1` is set, writes `docs/design/ds0-baseline.md` and
//! `docs/design/shots/ds0/specimen-tabular-figures[-dark].png`.

use crate::ui::ds0_harness::{build_12_tile_dashboard, canonical_frame, category_col, python_bin, value_col};
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_r::dump_output;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use micro_parquet::chart::{ChartAgg, ChartKind, ChartSpec};
use micro_parquet::workspace::View;
use polars::prelude::*;
use std::path::PathBuf;
use std::time::Instant;

struct BenchResult {
    name: &'static str,
    median_ms: f64,
    p95_ms: f64,
    shapes: usize,
    meshes: usize,
    stroked_rects: usize,
}

fn count_stroked_rects(shapes: &[egui::epaint::ClippedShape]) -> usize {
    fn walk(s: &egui::Shape) -> usize {
        match s {
            egui::Shape::Rect(r) => usize::from(r.stroke.width > 0.0 && r.stroke.color.a() > 0),
            egui::Shape::Vec(v) => v.iter().map(walk).sum(),
            _ => 0,
        }
    }
    shapes.iter().map(|cs| walk(&cs.shape)).sum()
}

fn measure_frames(
    name: &'static str,
    app: &mut MicroParquetApp,
    ctx: &egui::Context,
    mut make_input: impl FnMut(usize) -> egui::RawInput,
) -> BenchResult {
    // 4 warmup frames
    for i in 0..4 {
        let _ = ctx.run_ui(make_input(i), |c| app.frame_ui(c));
    }
    let mut times_ms = Vec::with_capacity(15);
    let mut last_shapes = 0usize;
    let mut last_meshes = 0usize;
    let mut last_strokes = 0usize;
    for i in 0..15 {
        let inp = make_input(i + 4);
        let t0 = Instant::now();
        let out = ctx.run_ui(inp, |c| app.frame_ui(c));
        let dt = t0.elapsed().as_secs_f64() * 1000.0;
        times_ms.push(dt);
        if i == 14 {
            last_shapes = out.shapes.len();
            last_strokes = count_stroked_rects(&out.shapes);
            last_meshes = ctx.tessellate(out.shapes, out.pixels_per_point).len();
        }
    }
    times_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median_ms = times_ms[times_ms.len() / 2];
    let p95_ms = times_ms[(times_ms.len() * 95 / 100).min(times_ms.len() - 1)];
    BenchResult { name, median_ms, p95_ms, shapes: last_shapes, meshes: last_meshes, stroked_rects: last_strokes }
}

fn make_100k_frame() -> DataFrame {
    let n = 100_000usize;
    let ids: Vec<i64> = (0..n as i64).collect();
    let cats: Vec<&str> = (0..n).map(|i| ["North", "South", "East", "West", "Central"][i % 5]).collect();
    let vals: Vec<f64> = (0..n).map(|i| ((i % 997) as f64) * 1234.56).collect();
    let rates: Vec<f64> = (0..n).map(|i| 5.0 + (i % 70) as f64 * 0.1).collect();
    DataFrame::new(vec![
        Series::new("ID".into(), ids).into(),
        Series::new("Region".into(), cats).into(),
        Series::new("Amount".into(), vals).into(),
        Series::new("Rate".into(), rates).into(),
    ])
    .expect("100k df")
}

fn make_5k_scatter_frame() -> DataFrame {
    let n = 5_000usize;
    let xs: Vec<String> = (0..n).map(|i| format!("P{i:04}")).collect();
    let ys: Vec<f64> = (0..n).map(|i| ((i as f64) * 0.017).sin() * 100.0 + 250.0).collect();
    DataFrame::new(vec![
        Series::new("Point".into(), xs).into(),
        Series::new("Value".into(), ys).into(),
    ])
    .expect("5k df")
}

fn make_large_pivot_frame() -> DataFrame {
    let n = 2_400usize;
    let rows: Vec<String> = (0..n).map(|i| format!("Dept {:03}", i % 200)).collect();
    let cols: Vec<String> = (0..n).map(|i| format!("Q{}", (i % 8) + 1)).collect();
    let vals: Vec<f64> = (0..n).map(|i| 10_000.0 + (i % 500) as f64 * 75.0).collect();
    DataFrame::new(vec![
        Series::new("Department".into(), rows).into(),
        Series::new("Period".into(), cols).into(),
        Series::new("Amount".into(), vals).into(),
    ])
    .expect("large pivot df")
}

#[test]
fn ds0_speed_and_spaciousness_baseline() {
    let write_report = std::env::var("DS0_WRITE_BASELINE").is_ok();
    let mut results = Vec::new();

    // 1. 100k-row table
    {
        let mut app = test_app("ds0_b1_100k");
        let (ctx, input) = screen(1.0, 1320.0, 740.0);
        theme::apply_ui_theme(&ctx, false, 1.0);
        app.ui_zoom = 1.0;
        let src = parquet_source(&app.paths.root_dir.clone(), "rows100k", make_100k_frame());
        open_tab(&mut app, src, vec![]);
        results.push(measure_frames("100k-row table", &mut app, &ctx, |_| input.clone()));
    }

    // 2. 12-tile dashboard idle
    {
        let mut app = test_app("ds0_b2_dash_idle");
        let (ctx, input) = screen(1.0, 1320.0, 740.0);
        theme::apply_ui_theme(&ctx, false, 1.0);
        app.ui_zoom = 1.0;
        let src = parquet_source(&app.paths.root_dir.clone(), "dash", canonical_frame());
        open_tab(&mut app, src.clone(), vec![]);
        build_12_tile_dashboard(&mut app, &src);
        app.ws.view = View::Dashboard;
        results.push(measure_frames("12-tile dashboard (idle)", &mut app, &ctx, |_| input.clone()));
    }

    // 3. 12-tile dashboard hover & resize
    {
        let mut app = test_app("ds0_b3_dash_hover");
        let (ctx, base_input) = screen(1.0, 1320.0, 740.0);
        theme::apply_ui_theme(&ctx, false, 1.0);
        app.ui_zoom = 1.0;
        let src = parquet_source(&app.paths.root_dir.clone(), "dash_h", canonical_frame());
        open_tab(&mut app, src.clone(), vec![]);
        build_12_tile_dashboard(&mut app, &src);
        app.ws.view = View::Dashboard;
        results.push(measure_frames("12-tile dashboard (hover + resize)", &mut app, &ctx, |i| {
            let mut inp = base_input.clone();
            let w = if i % 2 == 0 { 1320.0 } else { 1440.0 };
            inp.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 740.0)));
            inp.events.push(egui::Event::PointerMoved(egui::pos2(360.0 + (i as f32 * 45.0) % 700.0, 260.0 + (i as f32 * 30.0) % 320.0)));
            inp
        }));
    }

    // 4. 5,000-mark chart
    {
        let mut app = test_app("ds0_b4_5k_chart");
        let (ctx, input) = screen(1.0, 1320.0, 740.0);
        theme::apply_ui_theme(&ctx, false, 1.0);
        app.ui_zoom = 1.0;
        let src = parquet_source(&app.paths.root_dir.clone(), "pts5k", make_5k_scatter_frame());
        open_tab(&mut app, src.clone(), vec![]);
        let spec = ChartSpec {
            category: "Point".into(),
            value: Some("Value".into()),
            agg: ChartAgg::Sum,
            kind: ChartKind::Line,
            top_n: 5_000,
            ..Default::default()
        };
        let lf = micro_parquet::engine::compile_tab_lazy(&src, &[], &app.paths.temp_dir).expect("5k lf");
        let data = micro_parquet::charts::calc::compute(lf, &spec).expect("5k chart");
        let (_, chart_src) = micro_parquet::project::chart_tab_source(&src, &[], &spec, &app.paths.temp_dir).expect("5k tab");
        open_tab(&mut app, chart_src, vec![]);
        let chart_id = app.tabs.last().expect("chart").id;
        app.chart_tabs.insert(
            chart_id,
            crate::ui::chart::ChartTabInfo::linked(data, 1.0, 2, "Units".into(), Some(app.tabs[0].id), String::new()),
        );
        app.active_tab = app.tabs.len() - 1;
        results.push(measure_frames("5,000-mark chart", &mut app, &ctx, |_| input.clone()));
    }

    // 5. Large pivot
    {
        let mut app = test_app("ds0_b5_pivot");
        let (ctx, input) = screen(1.0, 1320.0, 740.0);
        theme::apply_ui_theme(&ctx, false, 1.0);
        app.ui_zoom = 1.0;
        let src = parquet_source(&app.paths.root_dir.clone(), "piv", make_large_pivot_frame());
        let step = TransformStep::from_pivot_spec(PivotSpec {
            rows: vec!["Department".into()],
            columns: vec!["Period".into()],
            values: vec![PivotValue { field: "Amount".into(), agg: PivotAgg::Sum, weight_col: None, time: None, ..Default::default() }],
            row_totals: true,
            column_totals: true,
            ..Default::default()
        });
        open_tab(&mut app, src, vec![step]);
        results.push(measure_frames("Large pivot (200×8)", &mut app, &ctx, |_| input.clone()));
    }

    for r in &results {
        assert!(r.shapes > 0 && r.meshes > 0, "{}: rendered no shapes", r.name);
        assert!(r.median_ms.is_finite() && r.median_ms >= 0.0);
    }

    // DS0.6 Spaciousness measurements at the 4 reference window sizes
    let mut space_rows = Vec::new();
    for (label, w, h) in [
        ("Default baseline (1320×740)", 1320.0_f32, 740.0_f32),
        ("Office laptop (1536×864)", 1536.0, 864.0),
        ("Full HD (1920×1080)", 1920.0, 1080.0),
        ("Stress size (1280×720)", 1280.0, 720.0),
    ] {
        let mut app = test_app(&format!("ds0_sp_{w}_{h}"));
        let (ctx, input) = screen(1.0, w, h);
        theme::apply_ui_theme(&ctx, false, 1.0);
        app.ui_zoom = 1.0;
        let src = parquet_source(&app.paths.root_dir.clone(), "sp", canonical_frame());
        open_tab(&mut app, src, vec![]);
        app.show_steps_sidebar = true;
        let mut out_open = None;
        for _ in 0..4 {
            out_open = Some(ctx.run_ui(input.clone(), |c| app.frame_ui(c)));
        }
        let open_strokes = count_stroked_rects(&out_open.unwrap().shapes);
        let fixed_h = theme::TOP_BAR_H + theme::TAB_STRIP_H + theme::STATUS_BAR_H;
        let rail_w = 68.0_f32;
        let right_w = app.right_panel_w;
        let canvas_open_pct = ((w - rail_w - right_w).max(0.0) * (h - fixed_h).max(0.0)) / (w * h) * 100.0;
        let canvas_collapsed_pct = ((w - rail_w).max(0.0) * (h - fixed_h).max(0.0)) / (w * h) * 100.0;
        space_rows.push((label, fixed_h, canvas_open_pct, canvas_collapsed_pct, open_strokes));
    }

    if write_report {
        let mut md = String::new();
        md.push_str("# DS0.3 & DS0.6 Baseline — Speed & Spaciousness\n\n");
        md.push_str("Measured in headless egui (`src/ui/ds0_bench.rs`) on branch `feat/pivotry-shared-core` (debug build, 2-core cloud VM; numbers establish the deterministic before-baseline for DS3 and SP1–SP3).\n\n");
        md.push_str("## DS0.3 Speed Baseline (5 Scenarios)\n\n");
        md.push_str("| Scenario | Median Frame (ms) | p95 Frame (ms) | Egui Shapes | Tessellated Meshes | Stroked Rects |\n");
        md.push_str("| --- | ---: | ---: | ---: | ---: | ---: |\n");
        for r in &results {
            md.push_str(&format!(
                "| {} | {:.2} | {:.2} | {} | {} | {} |\n",
                r.name, r.median_ms, r.p95_ms, r.shapes, r.meshes, r.stroked_rects
            ));
        }
        md.push_str("\n## DS0.6 Spaciousness Baseline (SP1–SP3)\n\n");
        md.push_str(&format!(
            "- Fixed horizontal chrome heights: `TOP_BAR_H` = {:.0} pt, `TAB_STRIP_H` = {:.0} pt, `STATUS_BAR_H` = {:.0} pt → **total = {:.0} pt** (SP2 target: ≤ 84 pt in Compact).\n\n",
            theme::TOP_BAR_H,
            theme::TAB_STRIP_H,
            theme::STATUS_BAR_H,
            theme::TOP_BAR_H + theme::TAB_STRIP_H + theme::STATUS_BAR_H
        ));
        md.push_str("| Window Size | Fixed Chrome (pt) | Canvas % (Right Panel Open) | Canvas % (Right Panel Collapsed) | Idle Stroked Rects |\n");
        md.push_str("| --- | ---: | ---: | ---: | ---: |\n");
        for (label, fixed_h, open_pct, col_pct, strokes) in &space_rows {
            md.push_str(&format!(
                "| {} | {:.0} | {:.1}% | {:.1}% | {} |\n",
                label, fixed_h, open_pct, col_pct, strokes
            ));
        }
        md.push_str("\n- SP1 target: ≥ 60% canvas with right panel open, ≥ 75% with side panels collapsed.\n");
        md.push_str("- SP3 target: stroked-rect outline count down ≥ 40% vs this baseline.\n");
        let out_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/design/ds0-baseline.md");
        std::fs::create_dir_all(out_path.parent().unwrap()).expect("dir");
        std::fs::write(&out_path, md).expect("write ds0-baseline.md");
    }
    let _ = (category_col(), value_col());
}

#[test]
fn ds0_specimen_tabular_figures() {
    let write_report = std::env::var("DS0_WRITE_BASELINE").is_ok();
    let (ctx, input) = screen(1.0, 680.0, 360.0);
    theme::apply_ui_theme(&ctx, false, 1.0);

    // Run one frame to initialize fonts, then verify digit widths 0..=9 are identical (tabular figures).
    let _ = ctx.run_pass(input.clone(), |_| {});
    for sz in [12.0_f32, 14.0, 20.0, 32.0] {
        let widths: Vec<f32> = ctx.fonts_mut(|f| {
            let fid = egui::FontId::proportional(sz);
            ('0'..='9').map(|d| f.glyph_width(&fid, d)).collect()
        });
        let w0 = widths[0];
        for (i, w) in widths.iter().enumerate() {
            assert!(
                (*w - w0).abs() < 0.01,
                "Source Sans 3 at {sz}pt is NOT tabular: digit '{i}' width {w} != digit '0' width {w0} (all={widths:?})"
            );
        }
    }

    if write_report {
        let py = python_bin().expect("python3 with numpy/Pillow needed for DS0.4 specimen PNG");
        let rows = [
            ("Retail Deposits", "1,111.11", "0.00", "1,111.11"),
            ("Corporate Term Loans", "8,888.88", "(123.45)", "8,765.43"),
            ("SME Working Capital", "12,345.67", "456.78", "12,802.45"),
            ("Treasury Bills & Bonds", "99,999.99", "(1,234.56)", "98,765.43"),
            ("Total Balance Sheet (BDT Cr)", "122,345.65", "(901.23)", "121,444.42"),
        ];
        let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/design/shots/ds0");
        std::fs::create_dir_all(&out_dir).expect("shots dir");

        for dark in [false, true] {
            let (sctx, sinput) = screen(1.0, 680.0, 340.0);
            theme::apply_ui_theme(&sctx, dark, 1.0);
            let mut out = None;
            for _ in 0..3 {
                out = Some(sctx.run_ui(sinput.clone(), |c| {
                    egui::CentralPanel::default().show(c, |ui| {
                        ui.add_space(12.0);
                        ui.heading("DS0.4 Specimen — Source Sans 3 Tabular Figures (BDT Crore)");
                        ui.label("Digits 0–9 share identical advance width at 12 / 14 / 20 / 32 pt (verified programmatically).");
                        ui.add_space(12.0);
                        egui::Grid::new("specimen_grid").num_columns(4).spacing([24.0, 8.0]).show(ui, |ui| {
                            ui.strong("Line Item");
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.strong("Opening (Cr)"); });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.strong("Change (Cr)"); });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.strong("Closing (Cr)"); });
                            ui.end_row();
                            for (label, a, b, c_val) in rows {
                                ui.label(label);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.label(a); });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.label(b); });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.label(c_val); });
                                ui.end_row();
                            }
                        });
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("0123456789   1,111,111.11   8,888,888.88").size(24.0));
                    });
                }));
            }
            let suffix = if dark { "-dark" } else { "" };
            let png = out_dir.join(format!("specimen-tabular-figures{suffix}.png"));
            let tmp = std::env::temp_dir().join(format!("mp_ds0_spec_{}_{}.json", std::process::id(), dark));
            dump_output(&sctx, out.unwrap(), &tmp, dark);
            let r = std::process::Command::new(py)
                .args(["-I", "tools/egui_mesh_png.py"])
                .arg(&tmp)
                .arg(&png)
                .output()
                .expect("python rasteriser");
            let _ = std::fs::remove_file(&tmp);
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        }
    }
}
