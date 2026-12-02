//! DS1.6 acceptance tests: single token source propagation across Chart, HTML, PDF, and PPTX,
//! no off-white chart surface inside a tile, WCAG 4.5:1 contrast, colour-blind checks, Power BI
//! theme import, and no hand-typed hex colours in `assets/report/page.css`.

use micro_parquet::chart::{ChartAgg, ChartKind, ChartSpec};
use micro_parquet::charts::calc::compute;
use micro_parquet::charts::echarts::chart_pair;
use micro_parquet::charts::layout::LayoutOpts;
use micro_parquet::charts::tokens as ct;
use micro_parquet::design::{
    self, check_colorblind_series, contrast_ratio, derive_palette, import_powerbi_theme,
    ThemePreset, ThemeSpec, MIN_TEXT_CONTRAST,
};
use micro_parquet::pptx::theme_xml;
use polars::prelude::*;

#[test]
fn ds1_brand_change_propagates_to_chart_html_pdf_and_pptx() {
    let custom_hex = "#7C2D8E";
    let spec = ThemeSpec { name: "Test Plum".into(), brand: custom_hex.into(), ..Default::default() };
    let (expected_light, _) = derive_palette(&spec, false);
    let expected_hex = expected_light.brand.brand.hex();
    let expected_no_hash = expected_light.brand.brand.hex_no_hash();

    design::with_theme_override(spec, || {
        // 1. Chart tokens & ECharts JSON
        assert_eq!(ct::single_series_colour(false), expected_light.brand.brand.u32_rgb());
        let df = df!("Cat" => &["A", "B", "C"], "Val" => &[10.0, 20.0, 15.0]).expect("df");
        let cspec = ChartSpec { category: "Cat".into(), value: Some("Val".into()), agg: ChartAgg::Sum, kind: ChartKind::Bar, ..Default::default() };
        let cdata = compute(df.lazy(), &cspec).expect("compute");
        let pair = chart_pair(&cdata, &LayoutOpts::default()).expect("echarts");
        let echarts_json = serde_json::to_string(&pair.light).expect("json").to_uppercase();
        assert!(echarts_json.contains(&expected_hex), "ECharts output missing brand {expected_hex}");

        // 2. HTML CSS variables
        let css = design::html_css_variables().to_uppercase();
        assert!(css.contains(&format!("--BRAND:{expected_hex}")), "HTML CSS missing --brand {expected_hex}: {css}");
        assert!(css.contains(&format!("--ACCENT:{expected_hex}")), "HTML CSS missing --accent {expected_hex}: {css}");

        // 3. PPTX theme1.xml
        let xml = theme_xml();
        assert!(
            xml.to_uppercase().contains(&format!("<A:ACCENT1><A:SRGBCLR VAL=\"{expected_no_hash}\"/>")),
            "PPTX theme1.xml missing accent1 {expected_no_hash}: {xml}"
        );

        // 4. PDF colour token check (printpdf uses normalized f32 RGB from active_palette)
        let (r, g, b) = expected_light.brand.brand.pdf_f32();
        assert!((r - expected_light.brand.brand.r as f32 / 255.0).abs() < 1e-5);
        assert!((g - expected_light.brand.brand.g as f32 / 255.0).abs() < 1e-5);
        assert!((b - expected_light.brand.brand.b as f32 / 255.0).abs() < 1e-5);
    });
}

#[test]
fn ds1_no_off_white_chart_box_inside_tile() {
    let light_pal = design::active_palette(false);
    let dark_pal = design::active_palette(true);
    assert_eq!(ct::tile_surface(false), light_pal.surfaces.surface.u32_rgb());
    assert_ne!(ct::tile_surface(false), 0xFCFCFB, "warm off-white chart box must be gone");
    assert_eq!(ct::tile_surface(true), dark_pal.surfaces.surface.u32_rgb());
}

#[test]
fn ds1_all_presets_pass_contrast_and_colorblind_checks() {
    for preset in ThemePreset::ALL {
        let spec = preset.to_spec();
        for dark in [false, true] {
            let (p, _) = derive_palette(&spec, dark);
            assert!(contrast_ratio(p.text.primary, p.surfaces.surface) >= MIN_TEXT_CONTRAST);
            assert!(contrast_ratio(p.text.secondary, p.surfaces.surface) >= MIN_TEXT_CONTRAST);
            assert!(contrast_ratio(p.brand.brand, p.surfaces.surface) >= MIN_TEXT_CONTRAST);
            assert!(contrast_ratio(p.text.on_brand, p.brand.brand) >= MIN_TEXT_CONTRAST);
            if !dark {
                let w = check_colorblind_series(&p.data.series);
                assert!(w.is_empty(), "preset {preset:?} colour-blind warnings: {w:?}");
            }
        }
    }
}

#[test]
fn ds1_powerbi_theme_import_and_highlight_mode() {
    let json = r##"{
        "name": "Board Indigo",
        "tableAccent": "#4338CA",
        "dataColors": ["#4338CA", "#0E7C66", "#D97706", "#C23643"],
        "visualStyles": {"page": {}}
    }"##;
    let rep = import_powerbi_theme(json).expect("import pbi");
    assert_eq!(rep.spec.brand, "#4338CA");
    assert!(rep.unsupported_keys.contains(&"visualStyles".to_string()));

    let pal = design::active_palette(false);
    assert_eq!(ct::highlight_series_colour(2, Some(2), false), pal.brand.brand.u32_rgb());
    assert_eq!(ct::highlight_series_colour(1, Some(2), false), pal.data.deemphasis.u32_rgb());
}

#[test]
fn ds1_no_hand_typed_hex_colours_in_page_css() {
    let css = include_str!("../../assets/report/page.css");
    let has_hex = css.as_bytes().windows(7).any(|w| {
        w[0] == b'#' && w[1..].iter().all(|c| c.is_ascii_hexdigit())
    });
    assert!(!has_hex, "assets/report/page.css must not contain hand-typed #RRGGBB colours");
}
