//! DS3 acceptance tests:
//! - Idle 12-tile dashboard makes 0 chart layout calls per frame, skips `dashboard_tick`, and requests 0 idle repaints.
//! - Chart layout cache misses when any input key changes (data, opts, dark mode, size, theme).
//! - 5,000-point dense line chart down-samples and batches polylines (< 200 shapes) while preserving 5,000 full-res crosshairs.
//! - Reduce-motion snaps progress immediately to 1.0 without repainting, and skeleton tiles draw cleanly.

use crate::ui::chart_render::{
    chart_layout_call_count, clear_chart_layout_cache, reset_chart_layout_call_count, show_chart,
};
use crate::ui::ds0_harness::{build_12_tile_dashboard, canonical_frame};
use crate::ui::motion;
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use micro_parquet::chart::{ChartAgg, ChartKind, ChartSpec};
use micro_parquet::charts::data::ChartData;
use micro_parquet::charts::layout::LayoutOpts;
use micro_parquet::design::{with_theme_override, ThemePreset};
use micro_parquet::edition;
use micro_parquet::workspace::View;

#[test]
fn ds3_idle_12_tile_dashboard_has_zero_layout_calls_and_zero_idle_repaints() {
    clear_chart_layout_cache();
    let mut app = test_app("ds3_idle_12");
    app.dark_mode = false;
    let (ctx, input) = screen(1.0, 1320.0, 740.0);
    theme::apply_ui_theme(&ctx, false, 1.0);
    app.ui_zoom = 1.0;

    let df = canonical_frame();
    let table_name = if edition::HAS_BANKING { "loans" } else { "sales" };
    let src = parquet_source(&app.paths.root_dir.clone(), table_name, df);
    open_tab(&mut app, src.clone(), vec![]);
    build_12_tile_dashboard(&mut app, &src);
    app.ws.view = View::Dashboard;

    // Warm up 4 frames so layout and caches settle.
    // (the clock runs, as it does in the app: egui 0.38 fades scroll bars in over time)
    let mut t = 0.0;
    let mut tick = |input: &egui::RawInput| {
        t += 0.5;
        egui::RawInput { time: Some(t), ..input.clone() }
    };
    for _ in 0..4 {
        let _ = ctx.run_ui(tick(&input), |c| app.frame_ui(c));
    }

    reset_chart_layout_call_count();
    let skips_before = app.dashboard_ui.tick_skips;
    let runs_before = app.dashboard_ui.tick_runs;

    for _ in 0..5 {
        let out = ctx.run_ui(tick(&input), |c| app.frame_ui(c));
        assert!(!out.shapes.is_empty());
    }

    assert_eq!(
        chart_layout_call_count(),
        0,
        "idle 12-tile dashboard must make 0 chart layout calls per frame"
    );
    assert!(
        app.dashboard_ui.tick_skips >= skips_before + 5,
        "dashboard_tick should skip cloning/rebuilding on every idle frame"
    );
    assert_eq!(
        app.dashboard_ui.tick_runs, runs_before,
        "dashboard_tick should not re-run when nothing changed"
    );
    assert!(
        !ctx.has_requested_repaint(),
        "idle open project dashboard should not request background repaints"
    );
}

#[test]
fn ds3_chart_layout_cache_misses_on_each_input_change() {
    clear_chart_layout_cache();
    reset_chart_layout_call_count();

    let mut data = ChartData {
        spec: ChartSpec {
            kind: ChartKind::Bar,
            category: "Region".into(),
            value: Some("Amount".into()),
            agg: ChartAgg::Sum,
            ..Default::default()
        },
        categories: vec!["North".into(), "South".into(), "East".into()],
        series: vec!["".into()],
        values: vec![vec![Some(100.0), Some(200.0), Some(150.0)]],
        rows: vec![vec![10, 20, 15]],
        total_rows: 45,
        measure_names: vec!["Sum of Amount".into()],
        ..Default::default()
    };
    let mut opts = LayoutOpts::default();
    let (ctx, input) = screen(1.0, 640.0, 420.0);
    theme::apply_ui_theme(&ctx, false, 1.0);

    let run_once = |ctx: &egui::Context, d: &ChartData, o: &LayoutOpts, w: f32, h: f32| {
        let mut inp = input.clone();
        inp.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w + 40.0, h + 40.0)));
        let _ = ctx.run_ui(inp, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                ui.allocate_ui(egui::vec2(w, h), |ui| {
                    let _ = show_chart(ui, egui::Id::unique("ds3_cache_test"), d, o, Some(h));
                });
            });
        });
    };

    // 1. Cold render -> miss (1)
    run_once(&ctx, &data, &opts, 500.0, 300.0);
    assert_eq!(chart_layout_call_count(), 1, "first render must miss cache");

    // 2. Identical render -> hit (still 1)
    run_once(&ctx, &data, &opts, 500.0, 300.0);
    assert_eq!(chart_layout_call_count(), 1, "identical render must hit cache");

    // 3. Change data -> miss (2)
    data.values[0][1] = Some(250.0);
    run_once(&ctx, &data, &opts, 500.0, 300.0);
    assert_eq!(chart_layout_call_count(), 2, "data change must miss cache");

    // 4. Change opts.unit -> miss (3)
    opts.unit = "USD M".into();
    run_once(&ctx, &data, &opts, 500.0, 300.0);
    assert_eq!(chart_layout_call_count(), 3, "opts change must miss cache");

    // 5. Change size -> miss (4)
    run_once(&ctx, &data, &opts, 560.0, 300.0);
    assert_eq!(chart_layout_call_count(), 4, "size change must miss cache");

    // 6. Change dark mode -> miss (5)
    opts.dark = true;
    run_once(&ctx, &data, &opts, 560.0, 300.0);
    assert_eq!(chart_layout_call_count(), 5, "dark mode change must miss cache");

    // 7. Change active theme -> miss (6)
    let alt_theme = ThemePreset::Crimson.to_spec();
    with_theme_override(alt_theme, || {
        run_once(&ctx, &data, &opts, 560.0, 300.0);
    });
    assert_eq!(chart_layout_call_count(), 6, "theme change must miss cache");
}

#[test]
fn ds3_dense_5000_point_line_chart_downsamples_and_batches_shapes() {
    clear_chart_layout_cache();
    let n = 5_000usize;
    let categories: Vec<String> = (0..n).map(|i| format!("P{i:04}")).collect();
    let vals: Vec<Option<f64>> = (0..n).map(|i| Some(((i as f64) * 0.03).sin() * 100.0 + 200.0)).collect();
    let rows = vec![vec![1u64; n]];
    let data = ChartData {
        spec: ChartSpec {
            kind: ChartKind::Line,
            category: "Point".into(),
            value: Some("Value".into()),
            agg: ChartAgg::Sum,
            top_n: n,
            ..Default::default()
        },
        categories,
        series: vec!["".into()],
        values: vec![vals],
        rows,
        total_rows: n as u64,
        measure_names: vec!["Sum of Value".into()],
        ..Default::default()
    };
    let opts = LayoutOpts::default();
    let (ctx, input) = screen(1.0, 1200.0, 600.0);
    theme::apply_ui_theme(&ctx, false, 1.0);

    let mut crosshair_count = 0usize;
    let out = ctx.run_ui(input, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            let shown = show_chart(ui, egui::Id::unique("ds3_5k_line"), &data, &opts, Some(500.0));
            crosshair_count = shown.layout.crosshairs.len();
        });
    });

    assert!(
        out.shapes.len() < 200,
        "5,000-point line chart should batch into < 200 egui shapes (was 15,109 in DS0), got {}",
        out.shapes.len()
    );
    assert_eq!(
        crosshair_count, n,
        "full-resolution crosshairs must remain available for tooltips"
    );
}

#[test]
fn ds3_reduce_motion_and_skeleton_tile_behaviour() {
    let (ctx, input) = screen(1.0, 400.0, 300.0);
    theme::apply_ui_theme(&ctx, false, 1.0);

    let mut prog_reduced = 0.0;
    let out = ctx.run_ui(input, |c| {
        prog_reduced = motion::progress(c, egui::Id::unique("ds3_anim"), true, 240, true);
        egui::CentralPanel::default().show(c, |ui| {
            motion::draw_skeleton_tile(ui, true);
        });
    });
    assert_eq!(prog_reduced, 1.0, "reduce_motion must snap progress immediately to 1.0");
    assert!(!out.shapes.is_empty(), "skeleton tile must paint shapes");
    assert!(!ctx.has_requested_repaint(), "reduce_motion skeleton must not schedule repaint");
}
