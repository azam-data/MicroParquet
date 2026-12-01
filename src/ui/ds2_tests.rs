//! DS2 UI acceptance tests: KPI card v2 responsive sizing at 3 tile sizes,
//! 12-tile dashboard fit at 800x560, and Presentation mode toggle + Esc exit.

use crate::ui::ds0_harness::{build_12_tile_dashboard, canonical_frame};
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use micro_parquet::edition;
use micro_parquet::kpi::{KpiCompare, KpiSpec, KpiUnit, KpiValue};
use micro_parquet::workspace::View;

#[test]
fn ds2_kpi_card_v2_does_not_clip_at_three_tile_sizes() {
    let tk = theme::tokens(false);
    let spec = KpiSpec {
        unit: KpiUnit::Million,
        compare: KpiCompare::PriorPeriod,
        sparkline: true,
        ..Default::default()
    };
    let val = KpiValue {
        current: Some(1_245_800_000.0),
        earlier: Some(1_110_200_000.0),
        spark: vec![
            Some(980e6), Some(1020e6), Some(1045e6), Some(1090e6),
            Some(1110e6), Some(1150e6), Some(1210e6), Some(1245.8e6),
        ],
        spark_labels: (1..=8).map(|m| format!("M{m}")).collect(),
        period: "Oct 2026".into(),
        ..Default::default()
    };

    for (w, h) in [(180.0_f32, 110.0_f32), (280.0, 160.0), (420.0, 220.0)] {
        let (ctx, input) = screen(1.0, w + 40.0, h + 40.0);
        theme::apply_ui_theme(&ctx, false, 1.0);
        let mut rects = Vec::new();
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let tile_rect = egui::Rect::from_min_size(egui::pos2(8.0, 8.0), egui::vec2(w, h));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(tile_rect));
                MicroParquetApp::draw_kpi(&mut child, tk, &spec, &val, KpiUnit::Million, "k_test", &mut rects);
            });
        });

        let num_rect = rects.iter().find(|(k, _)| k == "KPI value k_test")
            .map(|(_, r)| *r)
            .unwrap_or_else(|| panic!("missing KPI value rect at {w}x{h}"));
        let chg_rect = rects.iter().find(|(k, _)| k == "KPI change k_test")
            .map(|(_, r)| *r)
            .unwrap_or_else(|| panic!("missing KPI change rect at {w}x{h}"));
        let spark_rect = rects.iter().find(|(k, _)| k == "KPI spark k_test")
            .map(|(_, r)| *r)
            .unwrap_or_else(|| panic!("missing KPI spark rect at {w}x{h}"));

        assert!(num_rect.width() > 0.0 && num_rect.height() > 0.0, "empty hero rect at {w}x{h}");
        assert!(chg_rect.width() > 0.0 && chg_rect.height() > 0.0, "empty delta pill rect at {w}x{h}");
        assert!(spark_rect.width() > 0.0 && spark_rect.height() >= 18.0, "empty sparkline rect at {w}x{h}");
        assert!(
            num_rect.width() <= w + 4.0,
            "hero number clipped horizontally at {w}x{h}: rect width {:.1} > tile width {:.1}",
            num_rect.width(),
            w
        );
        assert!(
            chg_rect.width() <= w + 4.0,
            "delta pill clipped horizontally at {w}x{h}: rect width {:.1} > tile width {:.1}",
            chg_rect.width(),
            w
        );
    }
}

#[test]
fn ds2_twelve_tile_dashboard_fits_at_800x560_and_presentation_mode_exits_on_esc() {
    let mut app = test_app("ds2_800x560");
    app.dark_mode = false;
    let (ctx, input) = screen(1.0, 800.0, 560.0);
    theme::apply_ui_theme(&ctx, false, 1.0);
    app.ui_zoom = 1.0;

    let df = canonical_frame();
    let table_name = if edition::HAS_BANKING { "loans" } else { "sales" };
    let src = parquet_source(&app.paths.root_dir.clone(), table_name, df);
    open_tab(&mut app, src.clone(), vec![]);
    build_12_tile_dashboard(&mut app, &src);
    app.ws.view = View::Dashboard;

    let mut last_out = None;
    for _ in 0..3 {
        last_out = Some(ctx.run(input.clone(), |c| app.frame_ui(c)));
    }
    assert!(!last_out.expect("frame").shapes.is_empty(), "12-tile dashboard produced no shapes at 800x560");
    assert_eq!(app.project.dashboard.as_ref().expect("dashboard").pages[0].items.len(), 12);

    // Toggle presentation mode on, render one frame, then press Escape and verify exit.
    app.dashboard_ui.presentation_mode = true;
    let _ = ctx.run(input.clone(), |c| app.frame_ui(c));
    assert!(app.dashboard_ui.presentation_mode, "presentation mode should remain active before Esc");

    let mut esc_input = input;
    esc_input.events.push(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: Some(egui::Key::Escape),
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(esc_input, |c| app.frame_ui(c));
    assert!(!app.dashboard_ui.presentation_mode, "Esc should exit presentation mode");
}
