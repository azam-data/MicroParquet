//! Chart Waves B & C — HTML-First Extended Charts + Offline Choropleth Maps (External Map Packs).

use std::collections::BTreeMap;
use std::path::Path;

use micro_parquet::charts::maps::{
    choropleth_echarts_option, discover_map_packs, layout_choropleth, load_geojson_file,
    parse_geojson_str, ChoroplethSpec,
};
use micro_parquet::charts::wave_b::{
    layout_wave_b, wave_b_echarts_option, CandlestickPoint, GanttTask, SlopeSeries, SunburstNode,
    WaveBChart,
};

#[test]
fn wave_b_all_five_html_first_charts_emit_badge_echarts_json_and_native_layout() {
    let charts = vec![
        (
            WaveBChart::Sunburst {
                title: "Deposit Mix Hierarchy".into(),
                roots: vec![
                    SunburstNode {
                        name: "Retail".into(),
                        value: None,
                        children: vec![
                            SunburstNode { name: "Savings".into(), value: Some(420.0), children: vec![] },
                            SunburstNode { name: "Term".into(), value: Some(310.0), children: vec![] },
                        ],
                    },
                    SunburstNode {
                        name: "Corporate".into(),
                        value: Some(500.0),
                        children: vec![],
                    },
                ],
            },
            "sunburst",
        ),
        (
            WaveBChart::CalendarHeatmap {
                title: "Daily Transactions 2026".into(),
                year: 2026,
                entries: vec![
                    ("2026-01-01".into(), 12.0),
                    ("2026-01-02".into(), 48.0),
                    ("2026-01-03".into(), 95.0),
                ],
            },
            "heatmap",
        ),
        (
            WaveBChart::Candlestick {
                title: "Weekly Index OHLC".into(),
                points: vec![
                    CandlestickPoint { label: "W1".into(), open: 100.0, close: 108.0, low: 98.0, high: 110.0 },
                    CandlestickPoint { label: "W2".into(), open: 108.0, close: 103.0, low: 101.0, high: 112.0 },
                ],
            },
            "candlestick",
        ),
        (
            WaveBChart::SlopeChart {
                title: "Regional Share Shift".into(),
                start_label: "2025".into(),
                end_label: "2026".into(),
                series: vec![
                    SlopeSeries { name: "Dhaka".into(), start: 42.0, end: 46.0 },
                    SlopeSeries { name: "Chattogram".into(), start: 28.0, end: 25.0 },
                ],
            },
            "line",
        ),
        (
            WaveBChart::GanttTimeline {
                title: "Release Schedule".into(),
                first_day: "2026-01-04".into(),
                tasks: vec![
                    GanttTask { name: "Data Prep".into(), start_day: 0, end_day: 5 },
                    GanttTask { name: "Report Pack".into(), start_day: 4, end_day: 12 },
                ],
            },
            "bar",
        ),
    ];

    for (chart, expected_type) in charts {
        assert_eq!(chart.badge(), "HTML-first (ECharts)");
        for dark in [false, true] {
            let opt = wave_b_echarts_option(&chart, dark);
            assert_eq!(opt["title"]["subtext"].as_str(), Some("HTML-first (ECharts)"));
            assert_eq!(opt["series"][0]["type"].as_str(), Some(expected_type));
            let layout = layout_wave_b(&chart, 560.0, 320.0, dark);
            assert!(!layout.prims.is_empty(), "native preview prims for {}", chart.title());
            assert!(
                !layout.texts.iter().any(|t| t.text == "HTML-first (ECharts)"),
                "the drawing goes into a PDF and a report, so it carries no note about HTML: {}",
                chart.title()
            );
        }
    }
}

#[test]
fn wave_c_external_map_packs_load_without_binary_bloat_and_flag_unmatched_regions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));

    // Verify zero compiled-in map boundaries in src/charts/maps.rs
    let maps_src = std::fs::read_to_string(root.join("src/charts/maps.rs")).unwrap();
    assert!(
        !maps_src.contains("include_str!") && !maps_src.contains("include_bytes!"),
        "Map boundary files must remain external data packs, never compiled into the binary"
    );

    // Discover optional external map packs from assets/map_packs/
    let packs = discover_map_packs(&root.join("assets/map_packs"));
    let ids: Vec<&str> = packs.iter().map(|p| p.id.as_str()).collect();
    assert!(ids.contains(&"bangladesh_divisions"));
    assert!(ids.contains(&"bangladesh_districts") && ids.contains(&"world_countries"));

    let bd_pack = packs.iter().find(|p| p.id == "bangladesh_divisions").unwrap();
    let geo = load_geojson_file(&bd_pack.path).expect("load Bangladesh divisions GeoJSON");
    assert_eq!(geo.features.len(), 8, "all 8 Bangladesh divisions");

    let mut values = BTreeMap::new();
    values.insert("Dhaka".into(), 640.0);
    values.insert("Chattogram".into(), 430.0);
    values.insert("Barisal".into(), 130.0); // alias -> Barishal
    values.insert("Sylhet".into(), 210.0);
    values.insert("Atlantis".into(), 99.0); // unmatched -> must be reported loudly!

    let mut aliases = BTreeMap::new();
    aliases.insert("Barisal".into(), "Barishal".into());

    let spec = ChoroplethSpec {
        title: "Remittance Inflows by Division".into(),
        unit: "million USD".into(),
        values,
        region_aliases: aliases,
    };

    let (opt, report) = choropleth_echarts_option(&spec, &geo, false);
    assert_eq!(opt["series"][0]["type"].as_str(), Some("map"));
    assert_eq!(opt["series"][0]["map"].as_str(), Some("bangladesh_divisions"));
    assert!(report.matched.contains_key("Barishal"), "Barisal alias resolved to Barishal");
    assert_eq!(report.matched.len(), 4);
    assert_eq!(report.unmatched_data_regions, vec!["Atlantis".to_string()]);
    assert_eq!(report.missing_map_regions.len(), 4);

    let (layout, _) = layout_choropleth(&spec, &geo, 600.0, 420.0, false);
    assert!(layout.prims.len() >= 8, "projected polygons rendered");
    assert!(layout.texts.iter().any(|t| t.text == "Barishal"));

    // Malformed GeoJSON fails loudly
    assert!(parse_geojson_str("bad", r#"{"type":"Point"}"#).is_err());
}
