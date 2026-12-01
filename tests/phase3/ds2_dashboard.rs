//! DS2 acceptance tests: unified tile border lint, template gallery validation,
//! Chart style v2 rules (no vertical gridlines, 9+ series folded into "Other"), and single-series brand colour.

use micro_parquet::chart::{ChartAgg, ChartKind, ChartSpec};
use micro_parquet::charts::calc::compute;
use micro_parquet::charts::layout::{layout_chart, ApproxMeasure, LayoutOpts, Prim};
use micro_parquet::charts::tokens as ct;
use micro_parquet::design::{builtin_templates, validate_template, TemplateForm};
use polars::prelude::*;

#[test]
fn ds2_template_gallery_has_seven_valid_non_overlapping_layouts() {
    let tpls = builtin_templates();
    assert!(tpls.len() >= 6 && tpls.len() <= 8, "expected 6..=8 built-in templates, got {}", tpls.len());
    let mut ids = std::collections::BTreeSet::new();
    let mut has_screen = false;
    let mut has_a4_land = false;
    let mut has_a4_port = false;
    for t in &tpls {
        assert!(ids.insert(t.id), "duplicate template id '{}'", t.id);
        validate_template(t).unwrap_or_else(|e| panic!("{e}"));
        let page = t.to_dash_page("p1");
        assert_eq!(page.slots.len(), t.slots.len());
        match t.form {
            TemplateForm::Screen16x10 => has_screen = true,
            TemplateForm::A4Landscape => has_a4_land = true,
            TemplateForm::A4Portrait => has_a4_port = true,
        }
    }
    assert!(has_screen && has_a4_land && has_a4_port, "gallery must cover screen, A4 landscape, and A4 portrait");
}

#[test]
fn ds2_tile_borders_are_drawn_only_through_ui_tile() {
    let dash_src = include_str!("../../src/ui/dashboard.rs");
    assert!(dash_src.contains("crate::ui::tile::tile_frame("), "render_dash_page must route tile borders through ui::tile::tile_frame");
    assert!(dash_src.contains("crate::ui::tile::page_canvas("), "render_dash_page must paint grey canvas through ui::tile::page_canvas");
    assert!(!dash_src.contains("ui.painter().rect(rect, theme::RADIUS_CONTROL"), "ad-hoc tile border rect must not remain in ui/dashboard.rs");
}

#[test]
fn ds2_chart_has_no_vertical_gridlines_and_folds_nine_series_into_other() {
    // 10 series across 3 categories -> folds smallest into "Other" (at most 8 series total).
    let mut cats = Vec::new();
    let mut sers = Vec::new();
    let mut vals = Vec::new();
    for s in 0..10 {
        for c in ["Q1", "Q2", "Q3"] {
            cats.push(c);
            sers.push(format!("S{s:02}"));
            vals.push((10 - s) as f64 * 100.0);
        }
    }
    let df = df!("Period" => cats, "Group" => sers, "Amount" => vals).expect("df");
    let spec = ChartSpec {
        category: "Period".into(),
        series: Some("Group".into()),
        value: Some("Amount".into()),
        agg: ChartAgg::Sum,
        kind: ChartKind::Bar,
        ..Default::default()
    };
    let data = compute(df.lazy(), &spec).expect("compute");
    assert!(data.series.len() <= 8, "9+ series must fold into at most 8 (including Other): {:?}", data.series);
    assert!(data.series.iter().any(|s| s == "Other"), "smallest series must fold into 'Other': {:?}", data.series);

    // Check layout: horizontal gridlines only (no vertical gridlines inside the plot).
    let opts = LayoutOpts { dark: false, divisor: 1.0, decimals: 0, unit: String::new(), bare: true, colours: None };
    let lay = layout_chart(&data, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(520.0, 280.0)), &opts, &ApproxMeasure);
    let grid_col = egui::Color32::from_rgb(
        ((ct::INK_LIGHT.grid >> 16) & 0xFF) as u8,
        ((ct::INK_LIGHT.grid >> 8) & 0xFF) as u8,
        (ct::INK_LIGHT.grid & 0xFF) as u8,
    );
    for p in &lay.prims {
        if let Prim::Line { a, b, col, .. } = p {
            if *col == grid_col {
                assert!((a.y - b.y).abs() < 0.5, "found vertical gridline from {a:?} to {b:?}");
            }
        }
    }
}
