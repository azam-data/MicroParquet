//! R20: a chart with many long category names on a short Visuals panel was refused ("too small for its category labels")
//! while the same chart drew on a taller dashboard tile. Since v6 V2 the names are cut with "…" to their slot (the prototype's
//! rule) at any height: every bar is still drawn, the tooltip keeps each full name, and the plot keeps its room.

use micro_parquet::chart::{ChartAgg, ChartKind};
use micro_parquet::charts::calc::compute;
use micro_parquet::charts::layout::{layout_chart, ApproxMeasure, LayoutOpts, MarkKind, Role};
use micro_parquet::charts::spec::ChartSpec;
use polars::prelude::*;

/// 31 products with long names, like the owner's deposit file.
fn products() -> DataFrame {
    let names: Vec<String> = (0..31).map(|i| format!("CORPORATE TERM DEPOSIT RECEIPT SCHEME {i:02}")).collect();
    let vals: Vec<f64> = (0..31).map(|i| 1_000_000_000.0 + i as f64 * 70_000_000.0).collect();
    DataFrame::new(vec![Series::new("Product Name".into(), names).into(), Series::new("Balance".into(), vals).into()]).unwrap()
}

#[test]
fn r20_long_names_on_a_short_chart_are_shortened_instead_of_refusing_the_chart() {
    let spec = ChartSpec { category: "Product Name".into(), value: Some("Balance".into()), agg: ChartAgg::Sum, kind: ChartKind::Bar, top_n: 60, ..Default::default() };
    let data = compute(products().lazy(), &spec).unwrap();
    let opts = LayoutOpts { dark: false, divisor: 1.0, decimals: 2, unit: String::new(), bare: false, colours: None };
    // the Visuals panel on the office laptop now keeps at least 300 pt for the tab's chart (about 250 for the chart itself)
    for (w, h) in [(1000.0, 230.0), (1000.0, 260.0), (600.0, 300.0)] {
        let l = layout_chart(&data, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h)), &opts, &ApproxMeasure);
        let what = format!("{w}x{h}");
        assert!(l.message.is_none(), "{what}: the chart draws ({:?})", l.message);
        let bars = l.marks.iter().filter(|m| matches!(m.kind, MarkKind::Bar)).count();
        assert_eq!(bars, 31, "{what}: every product has its bar");
        let cats: Vec<&str> = l.texts.iter().filter(|t| t.role == Role::Category).map(|t| t.text.as_str()).collect();
        assert!(cats.iter().any(|c| c.ends_with('\u{2026}')), "{what}: long names are shortened: {cats:?}");
        let plot = l.panels.first().expect("a plot").plot;
        assert!(plot.height() >= micro_parquet::charts::tokens::MIN_PLOT_PX - 1.0, "{what}: the plot keeps its room: {plot:?}");
        for t in &l.texts {
            assert!(l.rect.expand(1.0).contains_rect(t.rect), "{what}: '{}' {:?} stays inside the chart", t.text, t.rect);
        }
    }
    // a tall chart cuts them the same way (the width of a bar decides, not the height), and the tooltips keep them in full
    let tall = layout_chart(&data, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 640.0)), &opts, &ApproxMeasure);
    assert!(tall.texts.iter().filter(|t| t.role == Role::Category).all(|t| t.text.ends_with('\u{2026}')), "cut with '…' at any height");
    assert!(tall.marks.iter().all(|m| m.tip.contains("CORPORATE TERM DEPOSIT RECEIPT SCHEME")), "the full name is in each tooltip");
}
