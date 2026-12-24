//! The labels of a chart's value axis say the value of their gridline in Excel and PowerPoint: the number format has the
//! decimals the axis's step needs, so a line at 2.5 never reads "3".

use micro_parquet::charts::calc::compute;
use micro_parquet::charts::data::ChartData;
use micro_parquet::charts::layout::LayoutOpts;
use micro_parquet::charts::spec::{ChartAgg, ChartKind, ChartSpec, MeasureSpec, Stack};
use micro_parquet::dashboard::ItemData;
use micro_parquet::pptx::{build_pptx, footnote, PptxPlan, PptxSlide};
use polars::prelude::*;
use std::io::{Cursor, Read};

/// Small numbers, where a step is a fraction.
fn data(kind: ChartKind, stack: Stack, agg: ChartAgg) -> ChartData {
    let df = df!("Branch" => ["A", "B", "C", "A", "B", "C"], "Side" => ["L", "L", "L", "R", "R", "R"], "X" => [0.2, 0.7, 1.1, 0.4, 0.9, 1.3], "Amount" => [0.9, 1.2, 0.6, 0.8, 1.1, 0.7]).unwrap();
    // a bridge has to add up: 0.9 and 0.3 are 1.2
    let df = if kind == ChartKind::Waterfall { df!("Branch" => ["A", "B", "C"], "Amount" => [0.9, 0.3, 1.2]).unwrap() } else { df };
    let spec = ChartSpec {
        kind,
        stack,
        category: if kind == ChartKind::Scatter { "X" } else { "Branch" }.into(),
        value: Some("Amount".into()),
        series: (stack != Stack::Grouped).then(|| "Side".to_string()),
        measures: vec![MeasureSpec { column: Some("Amount".into()), agg, ..Default::default() }],
        ..Default::default()
    };
    compute(df.lazy(), &spec).unwrap()
}

fn parts(bytes: &[u8]) -> Vec<String> {
    let mut z = ::zip::read::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let names: Vec<String> = z.file_names().filter(|n| n.contains("charts/chart") && n.ends_with(".xml")).map(String::from).collect();
    names.iter().map(|n| { let mut s = String::new(); z.by_name(n).unwrap().read_to_string(&mut s).unwrap(); s }).collect()
}

fn attr<'a>(xml: &'a str, from: &str) -> Option<&'a str> {
    xml.split_once(from)?.1.split('"').next()
}

/// Every value axis fixes its step, and its format writes that step exactly.
fn check(what: &str, xml: &str) {
    let axes: Vec<&str> = xml.split("<c:valAx>").skip(1).map(|a| a.split("</c:valAx>").next().unwrap()).collect();
    assert!(!axes.is_empty(), "{what}: no value axis");
    for a in axes {
        let step: f64 = attr(a, "<c:majorUnit val=\"").unwrap_or_else(|| panic!("{what}: no step")).parse().unwrap();
        let code = attr(a, "formatCode=\"").unwrap();
        let first = code.split(';').next().unwrap().split("&quot;").next().unwrap();
        let decimals = first.trim_end_matches('%').split_once('.').map_or(0, |(_, d)| d.len()) + if first.ends_with('%') { 2 } else { 0 };
        let shown = (step * 10f64.powi(decimals as i32)).round() / 10f64.powi(decimals as i32);
        assert!((shown - step).abs() < 1e-9, "{what}: a step of {step} is written with \"{code}\"");
    }
}

fn forms() -> Vec<(&'static str, ChartData)> {
    vec![
        ("bar", data(ChartKind::Bar, Stack::Grouped, ChartAgg::Average)),
        ("bar of counts", data(ChartKind::Bar, Stack::Grouped, ChartAgg::Count)),
        ("stacked", data(ChartKind::Bar, Stack::Stacked, ChartAgg::Sum)),
        ("100%", data(ChartKind::Bar, Stack::Percent, ChartAgg::Sum)),
        ("line", data(ChartKind::Line, Stack::Grouped, ChartAgg::Average)),
        ("waterfall", data(ChartKind::Waterfall, Stack::Grouped, ChartAgg::Average)),
        ("histogram", data(ChartKind::Histogram, Stack::Grouped, ChartAgg::Count)),
        ("scatter", data(ChartKind::Scatter, Stack::Grouped, ChartAgg::Sum)),
        ("box", data(ChartKind::BoxPlot, Stack::Grouped, ChartAgg::Sum)),
    ]
}

#[test]
fn excel_axis_labels_say_their_value() {
    let dir = std::env::temp_dir().join(format!("mp_axis_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (what, d) in forms() {
        let f = dir.join("c.xlsx");
        micro_parquet::charts::xlsx::write_chart_xlsx(&f, &d, &LayoutOpts::default()).unwrap_or_else(|e| panic!("{what}: {e}"));
        for x in parts(&std::fs::read(&f).unwrap()) {
            check(what, &x);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn powerpoint_axis_labels_say_their_value() {
    for (what, d) in forms() {
        // a slide shows a scatter and a box plot as a table
        let slide = PptxSlide { title: what.into(), data: ItemData::Chart(Box::new(d)), scale: (1.0, 2, String::new()), kpi: None, footnote: footnote("31 Oct 2026", &[], &[]) };
        let charts = parts(&build_pptx(&PptxPlan { title: "Pack".into(), slides: vec![slide], background: None }).unwrap());
        assert!(!charts.is_empty() || matches!(what, "scatter" | "box"), "{what}");
        for x in charts {
            check(what, &x);
        }
    }
}
