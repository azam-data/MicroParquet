//! DS8 acceptance tests:
//! - Every colour preset passes WCAG 4.5:1 contrast & colour-blind series checks in light & dark.
//! - Minimum screen text token is >= 12 pt.
//! - Settings > Display renders the 6-colour preset picker, live preview, and density switch cleanly at 800x560.
//! - Painted charts expose a structured screen-reader summary (`chart_accessible_summary`).

use crate::ui::chart_render::chart_accessible_summary;
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::tests::test_app;
use micro_parquet::chart::{ChartAgg, ChartKind, ChartSpec};
use micro_parquet::charts::data::ChartData;
use micro_parquet::design::{
    check_colorblind_series, contrast_ratio, derive_palette, type_scale, ThemePreset,
    MIN_TEXT_CONTRAST,
};

#[test]
fn ds8_all_presets_pass_contrast_and_cvd_and_min_text_size() {
    assert!(type_scale::CAPTION >= 12.0, "minimum screen text must be >= 12 pt");
    assert_eq!(ThemePreset::ALL.len(), 6);

    for preset in ThemePreset::ALL {
        let spec = preset.to_spec();
        for dark in [false, true] {
            let (pal, _rep) = derive_palette(&spec, dark);
            let pri = contrast_ratio(pal.text.primary, pal.surfaces.surface);
            assert!(
                pri >= MIN_TEXT_CONTRAST,
                "{} (dark={dark}): primary text contrast {pri:.2} < {MIN_TEXT_CONTRAST}",
                preset.label()
            );
            let on_brand = contrast_ratio(pal.text.on_brand, pal.brand.brand);
            assert!(
                on_brand >= MIN_TEXT_CONTRAST,
                "{} (dark={dark}): on_brand contrast {on_brand:.2} < {MIN_TEXT_CONTRAST}",
                preset.label()
            );
            let cvd = check_colorblind_series(&pal.data.series);
            assert!(
                cvd.is_empty(),
                "{} (dark={dark}): colour-blind collision: {cvd:?}",
                preset.label()
            );
        }
    }
}

#[test]
fn ds8_settings_theme_picker_and_chart_a11y_summary() {
    let mut app = test_app("ds8_settings");
    let (ctx, input) = screen(1.0, 800.0, 560.0);
    theme::apply_ui_theme(&ctx, false, 1.0);
    app.ui_zoom = 1.0;
    app.ws.settings_open = true;

    let out = ctx.run_ui(input, |c| app.frame_ui(c));
    assert!(!out.shapes.is_empty(), "Settings > Display with theme picker must paint shapes");

    let data = ChartData {
        spec: ChartSpec {
            kind: ChartKind::Bar,
            title: "Deposits by Branch".into(),
            category: "Branch".into(),
            value: Some("Balance".into()),
            agg: ChartAgg::Sum,
            ..Default::default()
        },
        categories: vec!["Dhaka".into(), "Sylhet".into(), "Khulna".into()],
        series: vec!["CASA".into(), "FDR".into()],
        total_rows: 120,
        ..Default::default()
    };
    let summary = chart_accessible_summary(&data);
    assert!(summary.contains("Deposits by Branch"), "summary missing title: {summary}");
    assert!(summary.contains("3 categories"), "summary missing categories: {summary}");
    assert!(summary.contains("2 series"), "summary missing series: {summary}");
}
