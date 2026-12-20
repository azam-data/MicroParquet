//! v6 V2: chart labels never overlap (the prototype's rule), long category names are cut with "…", values and axes say their
//! unit ("583.0M"), and the same rule holds in the PowerPoint export (the PDF draws the app's own layout).

use micro_parquet::chart::{ChartAgg, ChartKind};
use micro_parquet::charts::calc::compute;
use micro_parquet::charts::data::ChartData;
use micro_parquet::charts::layout::{layout_chart, ApproxMeasure, ChartLayout, LayoutOpts, Role};
use micro_parquet::charts::spec::{ChartSpec, LabelMode};
use micro_parquet::dashboard::ItemData;
use micro_parquet::pptx::{build_pptx, PptxPlan, PptxSlide};
use polars::prelude::*;
use std::io::Read;

fn chart(names: &[String], vals: &[f64], kind: ChartKind) -> ChartData {
    let df = DataFrame::new(vec![Series::new("Product".into(), names.to_vec()).into(), Series::new("Balance".into(), vals.to_vec()).into()]).unwrap();
    let spec = ChartSpec { category: "Product".into(), value: Some("Balance".into()), agg: ChartAgg::Sum, kind, top_n: 60, ..Default::default() };
    compute(df.lazy(), &spec).unwrap()
}

fn millions() -> LayoutOpts {
    LayoutOpts { dark: false, divisor: 1_000_000.0, decimals: 2, unit: "BDT Million".into(), bare: false, colours: None }
}

fn lay(d: &ChartData, w: f32, h: f32, o: &LayoutOpts) -> ChartLayout {
    layout_chart(d, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h)), o, &ApproxMeasure)
}

/// No two texts of the plot (names, values, ticks, notes) touch.
fn no_overlap(l: &ChartLayout, what: &str) {
    let t: Vec<_> = l.texts.iter().filter(|x| !x.text.is_empty()).collect();
    for (i, a) in t.iter().enumerate() {
        for b in t.iter().skip(i + 1) {
            assert!(!a.rect.shrink(0.5).intersects(b.rect.shrink(0.5)), "{what}: '{}' {:?} overlaps '{}' {:?}", a.text, a.rect, b.text, b.rect);
        }
    }
}

#[test]
fn v2_chart_suffix_follows_the_prototype() {
    use micro_parquet::numfmt::chart_suffix;
    assert_eq!([chart_suffix(1.0), chart_suffix(1e3), chart_suffix(1e5), chart_suffix(1e6), chart_suffix(1e7), chart_suffix(1e9)], ["", "K", " L", "M", " Cr", "B"]);
    assert_eq!(chart_suffix(12_345.0), "", "a scale that is not one of the six units has no suffix");
}

#[test]
fn v2_values_and_ticks_say_their_unit_with_two_significant_figures() {
    let names: Vec<String> = ["Savings", "Current", "Term"].map(String::from).to_vec();
    let d = chart(&names, &[583_000_000.0, 120_300_000.0, 2_450_000_000.0], ChartKind::Bar);
    let l = lay(&d, 900.0, 480.0, &millions());
    let labels: Vec<&str> = l.texts.iter().filter(|t| t.role == Role::Label).map(|t| t.text.as_str()).collect();
    assert!(labels.contains(&"583.0M") && labels.contains(&"120.3M") && labels.contains(&"2,450.0M"), "the prototype's '583.0M': {labels:?}");
    let ticks: Vec<&str> = l.texts.iter().filter(|t| t.role == Role::Tick).map(|t| t.text.as_str()).collect();
    assert!(ticks.iter().filter(|t| **t != "0").all(|t| t.ends_with('M')), "every tick but 0 says M: {ticks:?}");
    let mut seen = std::collections::HashSet::new();
    assert!(ticks.iter().all(|t| seen.insert(*t)), "no two ticks read the same: {ticks:?}");
    // in billions the smallest bar keeps two significant figures: 0.12B, not 0.1B
    let b = LayoutOpts { divisor: 1e9, unit: "BDT Billion".into(), ..millions() };
    let l = lay(&d, 900.0, 480.0, &b);
    assert!(l.texts.iter().any(|t| t.role == Role::Label && t.text == "0.12B"), "{:?}", l.texts.iter().map(|t| &t.text).collect::<Vec<_>>());
    // crore and lakh have a space, as in the prototype
    let cr = LayoutOpts { divisor: 1e7, unit: "BDT Crore".into(), ..millions() };
    assert!(lay(&d, 900.0, 480.0, &cr).texts.iter().any(|t| t.role == Role::Label && t.text == "58.3 Cr"));
}

#[test]
fn v2_long_names_are_cut_with_an_ellipsis_and_keep_the_full_name_in_the_tooltip() {
    let names: Vec<String> = (0..12).map(|i| format!("CORPORATE TERM DEPOSIT RECEIPT {i:02}")).collect();
    let vals: Vec<f64> = (0..12).map(|i| 100_000_000.0 + i as f64 * 9_000_000.0).collect();
    let d = chart(&names, &vals, ChartKind::Bar);
    for (w, h) in [(1229.0, 520.0), (900.0, 420.0), (610.0, 430.0)] {
        let l = lay(&d, w, h, &millions());
        let what = format!("{w}x{h}");
        let cats: Vec<&micro_parquet::charts::layout::LText> = l.texts.iter().filter(|t| t.role == Role::Category).collect();
        assert_eq!(cats.len(), 12, "{what}: every bar has its name");
        assert!(cats.iter().all(|c| c.text.ends_with('\u{2026}') && c.angle == 0.0), "{what}: cut with '…', level");
        no_overlap(&l, &what);
        assert!(l.marks.iter().all(|m| names.iter().any(|n| m.tip.contains(n.as_str()))), "{what}: each tooltip has the full name");
        assert!(!l.labels_dont_fit, "{what}");
    }
}

#[test]
fn v2_every_label_on_a_crowded_chart_is_placed_or_counted_never_overlapped() {
    let names: Vec<String> = (0..24).map(|i| format!("Branch {i:02}")).collect();
    let vals: Vec<f64> = (0..24).map(|i| 1_000_000.0 * (1.0 + (i % 5) as f64 * 123.457)).collect();
    for kind in [ChartKind::Bar, ChartKind::Line] {
        let mut d = chart(&names, &vals, kind);
        d.spec.labels.mode = LabelMode::All;
        for (w, h) in [(420.0, 300.0), (900.0, 420.0)] {
            let l = lay(&d, w, h, &millions());
            let what = format!("{kind:?} {w}x{h}");
            no_overlap(&l, &what);
            let shown = l.texts.iter().filter(|t| matches!(t.role, Role::Label | Role::Cell)).count();
            assert_eq!(shown + l.dropped.len(), 24, "{what}: each value is shown or counted ({shown} + {})", l.dropped.len());
            if !l.dropped.is_empty() {
                let note = format!("{} label{} hidden to avoid overlap \u{b7} point to a bar for its value", l.dropped.len(), if l.dropped.len() == 1 { "" } else { "s" });
                assert!(l.texts.iter().any(|t| t.text.contains(&note)), "{what}: the chart says how many: {note}");
            }
        }
    }
}

#[test]
fn v2_powerpoint_cuts_names_and_writes_the_unit_on_the_axis() {
    let names: Vec<String> = (0..40).map(|i| format!("CORPORATE TERM DEPOSIT RECEIPT {i:02}")).collect();
    let vals: Vec<f64> = (0..40).map(|i| 100_000_000.0 + i as f64 * 9_000_000.0).collect();
    let d = chart(&names, &vals, ChartKind::Bar);
    let plan = PptxPlan {
        title: "V2".into(),
        slides: vec![PptxSlide { title: "Deposits".into(), data: ItemData::Chart(Box::new(d)), scale: (1e6, 2, "M".into()), kpi: None, footnote: "As of 31 Oct 2026".into() }],
        background: None,
    };
    let bytes = build_pptx(&plan).unwrap();
    let mut zip = ::zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    let name = zip.file_names().find(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml")).unwrap().to_string();
    zip.by_name(&name).unwrap().read_to_string(&mut xml).unwrap();
    assert!(xml.contains("\u{2026}</c:v>"), "names are cut with '…' in the chart");
    assert!(!xml.contains("CORPORATE TERM DEPOSIT RECEIPT 00</c:v>"), "no full long name is written on the axis");
    assert!(xml.contains("&quot;M&quot;"), "the value axis says M: {}", &xml[xml.find("<c:valAx").unwrap_or(0)..].chars().take(600).collect::<String>());
    assert!(xml.contains("<c:majorUnit val="), "round steps, as in the app");
    assert!(xml.contains("<c:tickLblSkip val="), "40 names on a slide: every n-th, so none touch");
}
