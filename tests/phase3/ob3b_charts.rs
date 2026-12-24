//! OB3b integration tests: all 6 Chart Wave A kinds (Combo, Funnel, Gauge, Radar,
//! Pareto, Small Multiples) produce valid native `ChartLayout` geometry in light & dark modes
//! and valid ECharts JSON options using DS1 palette colours.

use egui::{pos2, vec2, Rect};
use micro_parquet::charts::wave_a::{
    layout_wave_a, wave_a_echarts_option, WaveAChart,
};

fn all_wave_a_samples() -> Vec<WaveAChart> {
    vec![
        WaveAChart::Combo {
            title: "Revenue & MarginF32".into(),
            categories: vec!["Q1".into(), "Q2".into(), "Q3".into(), "Q4".into()],
            bar_label: "Revenue".into(),
            bar_values: vec![120.0, 145.0, 160.0, 190.0],
            line_label: "MarginF32 %".into(),
            line_values: vec![22.0, 24.5, 25.0, 27.2],
        },
        WaveAChart::Funnel {
            title: "Sales Pipeline".into(),
            stages: vec![
                ("Leads".into(), 1000.0),
                ("Qualified".into(), 620.0),
                ("Proposal".into(), 280.0),
                ("Won".into(), 115.0),
            ],
        },
        WaveAChart::Gauge {
            title: "CRAR %".into(),
            value_label: "CRAR".into(),
            value: 14.8,
            target_label: "Minimum".into(),
            target: 12.5,
            unit: "%".into(),
            min: 0.0,
            max: 20.0,
        },
        WaveAChart::Radar {
            title: "Portfolio Health".into(),
            axes: vec!["Growth".into(), "Yield".into(), "Quality".into(), "Liquidity".into(), "Efficiency".into()],
            series: vec![
                ("Actual".into(), vec![82.0, 74.0, 90.0, 85.0, 78.0]),
                ("Target".into(), vec![80.0, 80.0, 85.0, 80.0, 80.0]),
            ],
        },
        WaveAChart::Pareto {
            title: "Defect Causes".into(),
            value_label: "Cases".into(),
            categories: vec!["Timeout".into(), "Parse".into(), "Auth".into(), "Schema".into()],
            values: vec![45.0, 120.0, 15.0, 70.0],
        },
        WaveAChart::SmallMultiples {
            title: "Regional Trends".into(),
            periods: vec!["Jan".into(), "Feb".into(), "Mar".into()],
            at: vec![0.0, 0.5, 1.0],
            panels: vec![
                ("North".into(), vec![Some(10.0), Some(14.0), Some(18.0)]),
                ("South".into(), vec![Some(8.0), None, Some(9.0)]),
                ("East".into(), vec![Some(12.0), Some(15.0), Some(20.0)]),
            ],
            cols: 2,
        },
    ]
}

#[test]
fn ob3b_all_wave_a_charts_layout_and_generate_echarts_in_light_and_dark() {
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(540.0, 340.0));
    let samples = all_wave_a_samples();
    assert_eq!(samples.len(), 6);

    for chart in &samples {
        for dark in [false, true] {
            let layout = layout_wave_a(chart, rect, dark);
            assert!(!layout.prims.is_empty(), "{chart:?} (dark={dark}) emitted 0 primitives");
            assert!(!layout.texts.is_empty(), "{chart:?} (dark={dark}) emitted 0 text labels");

            let opt = wave_a_echarts_option(chart, dark);
            assert!(opt.get("series").is_some(), "{chart:?} ECharts option missing series");
            assert!(opt.get("color").is_some(), "{chart:?} ECharts option missing DS1 color palette");
        }
    }
}
