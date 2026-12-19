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
    // Balance picks Max; Rate (a rate) starts as its average weighted by Balance, as in MicroParquet; Segment (text) starts as Count
    s.shelf_val_aggs.insert("Balance".into(), PivotValue { field: "Balance".into(), agg: PivotAgg::Max, weight_col: None, time: None });
    rig.app.shelf_apply_to_pivot();
    let spec = rig.app.pivot_builder.spec.clone();
    assert_eq!(spec.rows, vec!["Branch".to_string()]);
    let aggs: Vec<(String, PivotAgg)> = spec.values.iter().map(|v| (v.field.clone(), v.agg)).collect();
    assert_eq!(aggs, vec![("Balance".into(), PivotAgg::Max), ("Rate".into(), PivotAgg::WeightedAvg), ("Segment".into(), PivotAgg::Count)]);
    assert_eq!(spec.values[1].weight_col.as_deref(), Some("Balance"));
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
    rig.app.shell6.propose_edit(Panel6::Visuals, "Average of Balance");
    rig.app.shell6.shelf_val_aggs.insert("Balance".into(), PivotValue { field: "Balance".into(), agg: PivotAgg::Average, weight_col: None, time: None });
    assert_eq!(rig.app.shell6.shelf_value(&bal).agg, PivotAgg::Average);
    rig.app.undo_across_panels();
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
    rig.app.plain_time_scope = true;
    // R4_AFTER_EXPLORE: as after Auto-Explore, which turns an unsaved project on
    rig.app.project.active = std::env::var("R4_AFTER_EXPLORE").is_ok();
    rig.draw(3);
    let dtypes: Vec<String> = rig.app.tabs[0].cached_slice.get_columns().iter().filter(|c| c.name().contains("dat") || c.name().contains("Date")).map(|c| format!("{}: {:?}", c.name(), c.dtype())).collect();
    eprintln!("date-like columns {dtypes:?}");
    let tab_id = rig.app.tabs[0].id;
    let start = std::time::Instant::now();
    while rig.app.plain_data_tab(tab_id).is_none() && start.elapsed() < std::time::Duration::from_secs(20) {
        rig.draw(1);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    eprintln!("snapshot column {:?}, plain key {:?}", rig.app.plain_date_column(tab_id), rig.app.plain_data_tab(tab_id));
    rig.app.activate_panel6(Panel6::Visuals);
    let s = &mut rig.app.shell6;
    s.shelf_rows = rows;
    s.shelf_cols = cols;
    s.shelf_vals = vec!["Balance".into(), "Crirte".into(), "Acttit".into()];
    // as after renaming Crirte to "interest rate": the rate weighted by the balance column the shelf picks
    if std::env::var("R4_WAVG").is_ok() {
        let fields = rig.app.shelf_fields();
        let w = fields.iter().find(|f| f.name == "Crirte").and_then(|f| f.weight.clone());
        eprintln!("weight column for Crirte: {w:?}");
        rig.app.shell6.shelf_val_aggs.insert("Crirte".into(), PivotValue { field: "Crirte".into(), agg: PivotAgg::WeightedAvg, weight_col: w, time: None });
    }
    let s = &mut rig.app.shell6;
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

#[test]
fn r4_the_snapshot_date_column_is_the_one_picked_named_or_only() {
    use crate::ui::visuals_shelf::snapshot_column;
    let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(snapshot_column(&v(&["Opndat", "Process Date", "Matdat"]), None).as_deref(), Some("Process Date"));
    assert_eq!(snapshot_column(&v(&["Report Date"]), None).as_deref(), Some("Report Date"));
    assert_eq!(snapshot_column(&v(&["Open Date"]), None).as_deref(), Some("Open Date"), "the only date column");
    assert_eq!(snapshot_column(&v(&["As of", "Maturity"]), None).as_deref(), Some("As of"));
    assert_eq!(snapshot_column(&v(&["Opndat", "Matdat"]), None), None, "two dates, neither named: the user picks");
    assert_eq!(snapshot_column(&v(&["Opndat", "Matdat"]), Some(&"Matdat".to_string())).as_deref(), Some("Matdat"));
    assert_eq!(snapshot_column(&v(&[]), None), None);
}

#[test]
fn r4_a_plain_file_gives_the_closing_balance_without_a_project() {
    let mut rig = rig("r4_plain_closing", 1.25, 1536.0, 864.0, 1.0);
    rig.app.plain_time_scope = true;
    assert!(!rig.app.project.active);
    let tab_id = rig.app.tabs[0].id;
    wait(&mut rig, |r| r.app.plain_data_tab(tab_id).is_some());
    let bal = rig.app.shelf_fields().into_iter().find(|f| f.name == "Balance").expect("Balance");
    assert!(bal.time_ok, "the plain table's Report Date is its snapshot date");
    let def = rig.app.shell6.shelf_value(&bal);
    assert_eq!(def.time.map(|t| t.agg), Some(micro_parquet::models::TimeAgg::ClosingBalance), "Balance starts as Closing balance on a plain file");
    rig.app.shell6.shelf_rows = vec!["Branch".into()];
    rig.app.shell6.shelf_vals = vec!["Balance".into()];
    rig.draw(1);
    wait(&mut rig, chart_ready);
    let data = match rig.app.shell6.shelf_chart.clone() {
        Some(Ok(d)) => d,
        other => panic!("{other:?}"),
    };
    assert_eq!(data.measure_names, vec!["Closing balance of Balance".to_string()]);
    // Polars: the balances of the last Report Date, by branch
    use polars::prelude::{col, lit};
    let df = accounts();
    let last = df.column("Report Date").unwrap().cast(&DataType::Int32).unwrap().i32().unwrap().into_iter().flatten().max().unwrap();
    let want = df.lazy().filter(col("Report Date").cast(DataType::Int32).eq(lit(last))).group_by([col("Branch")]).agg([col("Balance").sum()]).collect().unwrap();
    for i in 0..want.height() {
        let b = want.column("Branch").unwrap().str().unwrap().get(i).unwrap();
        let w = want.column("Balance").unwrap().f64().unwrap().get(i).unwrap();
        let ci = data.categories.iter().position(|c| c == b).expect("branch");
        let got = data.values[0][ci].expect("a value");
        assert!((got - w).abs() < 1e-6 * w.max(1.0), "{b}: closing {got} vs Polars {w}");
    }
    // a Sum of it warns and offers the fix; the fix gives Closing balance again
    rig.app.shell6.shelf_val_aggs.insert("Balance".into(), PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, weight_col: None, time: None });
    rig.draw(1);
    wait(&mut rig, chart_ready);
    let notes = match rig.app.shell6.shelf_chart.clone() {
        Some(Ok(d)) => d.notes,
        other => panic!("{other:?}"),
    };
    assert!(notes.iter().any(|n| n.contains("Sum of Balance adds 3 dates of balances")), "{notes:?}");
    // Auto-Explore turns the project on (unsaved, no calendar): the table still links itself to its snapshot date
    rig.app.project.active = true;
    rig.app.model_scope_refresh();
    assert!(rig.app.plain_data_tab(tab_id).is_some(), "an active project with no calendar keeps the plain-file rule");
    let bal = rig.app.shelf_fields().into_iter().find(|f| f.name == "Balance").expect("Balance");
    assert!(bal.time_ok, "Balance can still be a Closing balance after Auto-Explore");
    // Build Pivot from Shelves: the pivot on the plain file works out Closing balance too
    rig.app.shell6.shelf_val_aggs.insert("Balance".into(), def);
    rig.app.shelf_apply_to_pivot();
    assert!(rig.app.pivot_builder.spec.values[0].time.is_some());
    wait(&mut rig, |r| r.app.pivot_builder.preview.is_some());
    match &rig.app.pivot_builder.preview {
        Some(Ok(df)) => assert!(df.height() >= 6, "{df:?}"),
        other => panic!("the pivot preview: {other:?}"),
    }
}
