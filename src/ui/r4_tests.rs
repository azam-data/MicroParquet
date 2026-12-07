//! R4: the Visuals shelves in the running app. The chart under the shelves is drawn at the owner's sizes (1920 × 1080 at 125%,
//! 100% zoom) from every Rows and Columns field, follows the Filters shelf, and "Build Pivot from Shelves" carries each Values
//! field's aggregation and the Filters' values into the pivot.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use micro_parquet::shell6::Panel6;
use polars::prelude::{DataFrame, DataType, IntoLazy, IntoSeries, NamedFrom, Series};

const BRANCHES: [&str; 6] = ["Dhaka", "Chattogram", "Sylhet", "Khulna", "Rajshahi", "Barishal"];

/// 1,800 accounts: Branch (6), Deposit Type (4), Segment (text, every 9th blank), Report Date (3 month-ends), Balance, Rate.
fn accounts() -> DataFrame {
    let n = 1_800usize;
    let days: Vec<i32> = (0..n).map(|i| 20_696 + 30 * (i % 3) as i32).collect();
    DataFrame::new(vec![
        Series::new("Branch".into(), (0..n).map(|i| BRANCHES[(i / 3) % 6]).collect::<Vec<_>>()).into(),
        Series::new("Deposit Type".into(), (0..n).map(|i| format!("Type {}", 1 + (i / 7) % 4)).collect::<Vec<_>>()).into(),
        Series::new("Segment".into(), (0..n).map(|i| if i % 9 == 0 { None } else { Some(["Retail", "SME", "Corporate"][i % 3]) }).collect::<Vec<_>>()).into(),
        Series::new("Report Date".into(), days).cast(&DataType::Date).expect("dates").into_series().into(),
        Series::new("Balance".into(), (0..n).map(|i| ((i * 7_919) % 100_000) as f64 * 100.0).collect::<Vec<f64>>()).into(),
        Series::new("Rate".into(), (0..n).map(|i| 4.0 + ((i * 37) % 900) as f64 / 100.0).collect::<Vec<f64>>()).into(),
    ])
    .expect("frame")
}

fn wait(rig: &mut Rig, done: impl Fn(&Rig) -> bool) {
    let start = std::time::Instant::now();
    while !done(rig) {
        assert!(start.elapsed() < std::time::Duration::from_secs(60), "{}: timed out", rig.what);
        rig.draw(1);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn chart_ready(rig: &Rig) -> bool {
    !rig.app.shell6.shelf_chart_loading && rig.app.shell6.shelf_chart.is_some()
}

fn rig(name: &str, ppp: f32, w: f32, h: f32, zoom: f32) -> Rig {
    let mut app = crate::ui::tests::test_app(name);
    app.use_shell6_rail = true;
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "accounts", accounts());
    crate::ui::tests::open_tab(&mut app, src, vec![]);
    let (ctx, input) = screen(ppp, w, h);
    app.set_zoom(&ctx, zoom);
    let mut rig = Rig { app, ctx, input, what: format!("ppp {ppp} {w}x{h} zoom {zoom}") };
    rig.draw(3);
    rig.app.activate_panel6(Panel6::Visuals);
    rig
}

#[test]
fn r4_the_shelf_chart_draws_every_rows_and_columns_field_at_125_percent_and_follows_the_filter() {
    for (ppp, w, h, zoom) in [(1.25, 1536.0, 864.0, 1.0), (1.25, 1536.0 / 1.25, 864.0 / 1.25, 1.0), (0.8, 1600.0, 900.0, 1.0)] {
        let mut rig = rig("r4_shelf_chart", ppp, w, h, zoom);
        let what = rig.what.clone();
        let s = &mut rig.app.shell6;
        s.shelf_rows = vec!["Branch".into(), "Segment".into()];
        s.shelf_cols = vec!["Deposit Type".into()];
        s.shelf_vals = vec!["Balance".into()];
        s.shelf_filters = vec!["Branch".into()];
        s.shelf_filter_values.insert("Branch".into(), vec![Some("Dhaka".into()), Some("Sylhet".into())]);
        rig.draw(1);
        wait(&mut rig, chart_ready);
        rig.draw(3);
        let data = match rig.app.shell6.shelf_chart.clone() {
            Some(Ok(d)) => d,
            other => panic!("{what}: {other:?}"),
        };
        // every (Branch, Segment) pair of Dhaka and Sylhet is a category (a blank segment too); 4 deposit types are the series
        assert_eq!(data.categories.len(), 6, "{what}: {:?}", data.categories);
        assert!(data.categories.iter().any(|c| c == "Dhaka \u{203a} (blank)"), "{what}: {:?}", data.categories);
        assert!(data.categories.iter().all(|c| c.starts_with("Dhaka \u{203a} ") || c.starts_with("Sylhet \u{203a} ")), "{what}: {:?}", data.categories);
        assert_eq!(data.series.len(), 4, "{what}: {:?}", data.series);
        // the marks add up to Polars' total of the filtered rows
        let want: f64 = accounts()
            .lazy()
            .filter(polars::prelude::col("Branch").is_in(polars::prelude::lit(Series::new("b".into(), ["Dhaka", "Sylhet"]))))
            .collect()
            .unwrap()
            .column("Balance")
            .unwrap()
            .f64()
            .unwrap()
            .into_iter()
            .flatten()
            .sum();
        let got: f64 = data.values.iter().flatten().map(|v| v.unwrap_or(0.0)).sum();
        assert!((got - want).abs() < 1e-6 * want, "{what}: {got} vs {want}");
        let shown = crate::ui::chart_render::last_shown(&rig.ctx, egui::Id::new("visuals_shelf_chart")).unwrap_or_else(|| panic!("{what}: the chart is drawn"));
        assert_eq!(shown.layout.message, None, "{what}: at {:?}", shown.rect);
    }
}

#[test]
fn r4_build_pivot_from_shelves_carries_each_aggregation_and_the_filter_values() {
    let mut rig = rig("r4_apply", 1.25, 1536.0 / 1.25, 864.0 / 1.25, 1.0);
    let s = &mut rig.app.shell6;
    s.shelf_rows = vec!["Branch".into()];
    s.shelf_vals = vec!["Balance".into(), "Rate".into(), "Segment".into()];
    s.shelf_filters = vec!["Deposit Type".into()];
    s.shelf_filter_values.insert("Deposit Type".into(), vec![Some("Type 2".into())]);
    // Balance picks Max; Rate (a rate) starts as Average; Segment (text) starts as Count
    s.shelf_val_aggs.insert("Balance".into(), PivotValue { field: "Balance".into(), agg: PivotAgg::Max, weight_col: None, time: None });
    rig.app.shelf_apply_to_pivot();
    let spec = rig.app.pivot_builder.spec.clone();
    assert_eq!(spec.rows, vec!["Branch".to_string()]);
    let aggs: Vec<(String, PivotAgg)> = spec.values.iter().map(|v| (v.field.clone(), v.agg)).collect();
    assert_eq!(aggs, vec![("Balance".into(), PivotAgg::Max), ("Rate".into(), PivotAgg::Average), ("Segment".into(), PivotAgg::Count)]);
    assert_eq!(spec.filters, vec![PivotFilter { field: "Deposit Type".into(), values: vec![Some("Type 2".into())] }], "the Filters shelf is a pivot filter");
    assert!(rig.app.pivot_builder.open);
}

#[test]
fn r4_a_new_values_field_gets_its_default_and_undo_takes_a_pick_back() {
    let mut rig = rig("r4_defaults", 1.25, 1536.0 / 1.25, 864.0 / 1.25, 1.0);
    let fields = rig.app.shelf_fields();
    let seg = fields.iter().find(|f| f.name == "Segment").expect("Segment").clone();
    assert!(!seg.number);
    assert_eq!(rig.app.shell6.shelf_value(&seg).agg, PivotAgg::Count, "text starts as Count");
    let bal = fields.iter().find(|f| f.name == "Balance").expect("Balance").clone();
    assert_eq!(rig.app.shell6.shelf_value(&bal).agg, PivotAgg::Sum);
    rig.app.shell6.shelf_vals = vec!["Balance".into()];
    rig.app.shell6.push_undo("Average of Balance");
    rig.app.shell6.shelf_val_aggs.insert("Balance".into(), PivotValue { field: "Balance".into(), agg: PivotAgg::Average, weight_col: None, time: None });
    assert_eq!(rig.app.shell6.shelf_value(&bal).agg, PivotAgg::Average);
    rig.app.shell6.undo_global();
    assert_eq!(rig.app.shell6.shelf_value(&bal).agg, PivotAgg::Sum, "undo takes the pick back");
}

/// The owner's end-to-end check on a real file, when one is given: `R4_REAL_CSV=<path> cargo test --bin MicroParquet r4_real -- --nocapture`.
/// The file is opened as the app opens a CSV (the detected schema), the shelves are filled, and the chart's numbers are printed
/// for a check against the file. Skipped when the variable is not set (the file is never part of the repository).
#[test]
fn r4_real_file_end_to_end() {
    let Ok(path) = std::env::var("R4_REAL_CSV") else { return };
    let rows: Vec<String> = std::env::var("R4_ROWS").unwrap_or_else(|_| "Deposit Type".into()).split('|').map(String::from).collect();
    let cols: Vec<String> = std::env::var("R4_COLS").map(|c| c.split('|').map(String::from).filter(|c| !c.is_empty()).collect()).unwrap_or_default();
    let mut app = crate::ui::tests::test_app("r4_real");
    app.use_shell6_rail = true;
    let path = std::path::PathBuf::from(path);
    let config = micro_parquet::engine::auto_detect_smart_schema(&path).expect("schema");
    crate::ui::tests::open_tab(&mut app, TabSource::SingleFile { path, is_parquet: false, config }, vec![]);
    let (ctx, input) = screen(1.25, 1536.0, 864.0);
    app.set_zoom(&ctx, 1.0);
    let mut rig = Rig { app, ctx, input, what: "real file 1920x1080 at 125%".into() };
    rig.draw(3);
    rig.app.activate_panel6(Panel6::Visuals);
    let s = &mut rig.app.shell6;
    s.shelf_rows = rows;
    s.shelf_cols = cols;
    s.shelf_vals = vec!["Balance".into(), "Crirte".into(), "Acttit".into()];
    if let Ok(f) = std::env::var("R4_FILTER") {
        let (field, value) = f.split_once('=').expect("field=value");
        s.shelf_filters = vec![field.into()];
        s.shelf_filter_values.insert(field.into(), vec![Some(value.into())]);
    }
    rig.draw(1);
    wait(&mut rig, chart_ready);
    rig.draw(3);
    let data = match rig.app.shell6.shelf_chart.clone() {
        Some(Ok(d)) => d,
        other => panic!("{other:?}"),
    };
    eprintln!("measures {:?}\nseries {:?}\nnotes {:?}", data.measure_names, data.series, data.notes);
    for (ci, c) in data.categories.iter().enumerate() {
        let v: Vec<String> = (0..3).map(|m| format!("{:?}", if m == 0 { data.values[0][ci] } else { data.extra[m - 1].values[0][ci] })).collect();
        eprintln!("{c}: {}", v.join(" | "));
    }
    let total: f64 = data.values.iter().flatten().map(|v| v.unwrap_or(0.0)).sum();
    eprintln!("Sum of Balance over the chart: {total:.4}");
    let shown = crate::ui::chart_render::last_shown(&rig.ctx, egui::Id::new("visuals_shelf_chart")).expect("drawn");
    eprintln!("chart rect {:?} message {:?}", shown.rect, shown.layout.message);
    assert_eq!(shown.layout.message, None);
    rig.app.shelf_apply_to_pivot();
    eprintln!("pivot values {:?}\npivot filters {:?}", rig.app.pivot_builder.spec.values.iter().map(|v| v.label()).collect::<Vec<_>>(), rig.app.pivot_builder.spec.filters);
}
