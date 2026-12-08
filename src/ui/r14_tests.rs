//! R14: the Visuals library and Send to. The library lists the project's pivots, charts, extended charts and tables; each can be
//! sent to the dashboard or the report, and both show the numbers the engine works out once (same tab, same engine path).

use crate::ui::library::VisualRef;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p8::pump_until;
use micro_parquet::dashboard::{DashItemKind, ItemData};
use micro_parquet::models::{PivotAgg, PivotSpec, PivotValue, TransformStep};
use micro_parquet::project::SavedExtendedChart;
use micro_parquet::report_studio::{DesignBlockKind, ReportBlock, ReportDesign};
use micro_parquet::shell6::{AppMode, Panel6, VisualFilter};
use polars::prelude::{DataFrame, NamedFrom, Series};

const BRANCHES: [&str; 4] = ["Dhaka", "Chattogram", "Sylhet", "Khulna"];

/// 900 accounts: Branch, Region, Balance, Revenue, Rate (both editions' chart columns are there).
fn accounts() -> DataFrame {
    let n = 900usize;
    DataFrame::new(vec![
        Series::new("Branch".into(), (0..n).map(|i| BRANCHES[i % 4]).collect::<Vec<_>>()).into(),
        Series::new("Region".into(), (0..n).map(|i| if i % 4 < 2 { "North" } else { "South" }).collect::<Vec<_>>()).into(),
        Series::new("Balance".into(), (0..n).map(|i| ((i * 7_919) % 100_000) as f64 * 100.0 + 0.25).collect::<Vec<f64>>()).into(),
        Series::new("Revenue".into(), (0..n).map(|i| ((i * 31) % 1_000) as f64).collect::<Vec<f64>>()).into(),
        Series::new("Rate".into(), (0..n).map(|i| 4.0 + ((i * 37) % 900) as f64 / 100.0).collect::<Vec<f64>>()).into(),
    ])
    .expect("frame")
}

/// A project with a data tab, a chart tab and a pivot tab (by branch). Returns the keys.
fn rig(name: &str) -> (Rig, String, String, String) {
    let mut app = crate::ui::tests::test_app(name);
    app.use_shell6_rail = true;
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "accounts", accounts());
    crate::ui::tests::open_tab(&mut app, src.clone(), vec![]);
    let base_id = app.tabs[0].id;
    let chart_id = crate::ui::ds0_harness::add_chart_tab(&mut app, &src, base_id);
    let pv = TransformStep::from_pivot_spec(PivotSpec {
        rows: vec!["Branch".into()],
        values: vec![PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, weight_col: None, time: None }],
        row_totals: true,
        column_totals: true,
        ..Default::default()
    });
    crate::ui::tests::open_tab(&mut app, src, vec![pv]);
    let pivot_id = app.tabs.last().expect("pivot").id;
    app.project.active = true;
    let keys: Vec<String> = [base_id, chart_id, pivot_id].iter().map(|id| app.model_ensure_key(*id)).collect();
    app.active_tab = 0;
    let (ctx, input) = screen(1.25, 1536.0, 864.0);
    let mut rig = Rig { app, ctx, input, what: name.to_string() };
    rig.draw(2);
    (rig, keys[0].clone(), keys[1].clone(), keys[2].clone())
}

fn combo(tab: &str) -> SavedExtendedChart {
    SavedExtendedChart { id: "ext_chart_1".into(), title: "Combo (Balance)".into(), kind: "Combo".into(), cat_col: "Branch".into(), val_col: "Balance".into(), val2_col: "Revenue".into(), top_n: None, tab: tab.into() }
}

/// Every dashboard item and every report block is worked out.
fn worked_out(r: &Rig) -> bool {
    let items = &r.app.dashboard_ui.items;
    let dash_ok = r.app.project.dashboard.as_ref().is_none_or(|d| d.pages.iter().flat_map(|p| &p.items).all(|i| items.get(&i.id).is_some_and(|v| v.pending.is_none() && (v.data.is_some() || v.error.is_some()))));
    let rep_ok = r.app.shell6.report.blocks.iter().all(|b| match b.kind {
        DesignBlockKind::PageBreak | DesignBlockKind::Heading { .. } | DesignBlockKind::Text { .. } | DesignBlockKind::KpiStrip { .. } => true,
        _ => items.get(&crate::app::report_item_id(&b.id)).is_some_and(|v| v.pending.is_none() && (v.data.is_some() || v.error.is_some())),
    });
    dash_ok && rep_ok && !r.app.shell6.report_live_loading
}

#[test]
fn r14_the_library_lists_each_kind_and_the_chips_filter_it() {
    let (mut rig, data, chart, pivot) = rig("r14_list");
    rig.app.upsert_extended_chart(combo(&data));
    let all = rig.app.library_items(VisualFilter::All);
    assert_eq!(all.len(), 4, "pivot, chart, extended chart and the data table: {all:?}");
    assert!(matches!(&all[0], VisualRef::Pivot { key, .. } if *key == pivot));
    assert!(matches!(&all[1], VisualRef::Chart { key, .. } if *key == chart));
    assert!(matches!(&all[2], VisualRef::Extended(c) if c.kind == "Combo"));
    assert!(matches!(&all[3], VisualRef::Table { key, .. } if *key == data));
    assert_eq!(rig.app.library_items(VisualFilter::Pivots).len(), 1);
    assert_eq!(rig.app.library_items(VisualFilter::Charts).len(), 2, "a chart tab and an extended chart");
    assert_eq!(rig.app.library_items(VisualFilter::Tables).len(), 1);
    assert!(rig.app.library_items(VisualFilter::Kpis).is_empty());
    // the Visuals panel draws the library without a panic, in a project and with a filter on
    rig.app.activate_panel6(Panel6::Visuals);
    rig.app.shell6.visual_filter = VisualFilter::Charts;
    rig.draw(3);
}

#[test]
fn r14_a_chart_a_pivot_and_an_extended_chart_sent_to_the_dashboard_and_the_report_show_the_same_numbers() {
    let (mut rig, data, chart, pivot) = rig("r14_same");
    let ext = combo(&data);
    rig.app.upsert_extended_chart(ext.clone());
    let sent = [
        VisualRef::Pivot { key: pivot.clone(), title: "Pivot".into() },
        VisualRef::Chart { key: chart.clone(), title: "Chart".into() },
        VisualRef::Extended(ext.clone()),
    ];
    for v in &sent {
        rig.app.send_visual_to_dashboard(v).unwrap_or_else(|e| panic!("{v:?} to the dashboard: {e}"));
        rig.app.send_visual_to_report(v).unwrap_or_else(|e| panic!("{v:?} to the report: {e}"));
    }
    rig.app.shell6.report.data_tab = data;
    assert_eq!(rig.app.shell6.report.blocks.len(), 3);
    assert!(matches!(rig.app.shell6.report.blocks[2].kind, DesignBlockKind::Extended { .. }));
    let dash = rig.app.project.dashboard.clone().expect("a dashboard");
    assert_eq!(dash.pages[0].items.len(), 3);
    assert!(matches!(dash.pages[0].items[2].kind, DashItemKind::Extended(_)));
    rig.app.activate_panel6(Panel6::DashboardStudio);
    rig.app.dashboard_ui.last_tick_fp = None;
    pump_until(&mut rig, "the dashboard's items are worked out", &|r: &Rig| {
        let items = &r.app.dashboard_ui.items;
        dash.pages[0].items.iter().all(|i| items.get(&i.id).is_some_and(|v| v.pending.is_none() && v.data.is_some()))
    });
    rig.app.activate_panel6(Panel6::ReportStudio);
    pump_until(&mut rig, "the report's blocks are worked out", &worked_out);

    let items = &rig.app.dashboard_ui.items;
    let blocks = &rig.app.shell6.report.blocks;
    for (i, b) in blocks.iter().enumerate() {
        let d = items.get(&dash.pages[0].items[i].id).and_then(|v| v.data.as_ref()).expect("the tile's data");
        let r = items.get(&crate::app::report_item_id(&b.id)).and_then(|v| v.data.as_ref()).expect("the block's data");
        match (d, r) {
            (ItemData::Table(a), ItemData::Table(b)) => assert_eq!(a.df, b.df, "the pivot's numbers"),
            (ItemData::Chart(a), ItemData::Chart(b)) => assert_eq!(a, b, "the chart's numbers"),
            (ItemData::Extended(a), ItemData::Extended(b)) => {
                assert_eq!(a.pairs, b.pairs, "the extended chart's numbers");
                // Dhaka's Balance is the Polars sum over every row
                let df = accounts();
                let dhaka: f64 = df.column("Branch").expect("b").str().expect("s").into_iter().zip(df.column("Balance").expect("v").f64().expect("f").into_iter()).filter(|(b, _)| *b == Some("Dhaka")).map(|(_, v)| v.unwrap_or(0.0)).sum();
                let at = a.pairs.cats.iter().position(|c| c == "Dhaka").expect("Dhaka");
                assert!((a.pairs.v1[at] - dhaka).abs() < 1e-6, "{} vs {dhaka}", a.pairs.v1[at]);
            }
            other => panic!("block {i}: the dashboard and the report hold different kinds: {other:?}"),
        }
    }
    // the PDF draws the extended chart as well
    let (doc, live, _) = rig.app.report_document().expect("the report's document");
    assert!(matches!(doc.blocks.get(2), Some(ReportBlock::Extended { .. })));
    let out = rig.app.paths.root_dir.join("r14.pdf");
    let stats = micro_parquet::report_studio::export_report_pdf(&doc, &live, &out).expect("exported");
    assert_eq!(stats.charts, 2, "the chart and the extended chart are drawn");
    assert!(stats.chart_problems.is_empty(), "{:?}", stats.chart_problems);
}

#[test]
fn r14_send_to_says_what_it_cannot_do_and_viewer_mode_refuses_it() {
    let (mut rig, data, _chart, pivot) = rig("r14_refuse");
    // a data table can go in the report, not on a dashboard
    let table = VisualRef::Table { key: data.clone(), title: "Accounts".into() };
    assert!(rig.app.send_visual_to_dashboard(&table).unwrap_err().contains("data table"));
    rig.app.send_visual_to_report(&table).expect("a table in the report");
    // a saved extended chart that does not name its table is refused, with what to do
    let mut loose = combo("");
    loose.tab.clear();
    let e = rig.app.send_visual_to_report(&VisualRef::Extended(loose)).unwrap_err();
    assert!(e.contains("save the chart again"), "{e}");
    // a form the PDF can't draw is refused
    let mut gauge = combo(&data);
    gauge.kind = "Gauge".into();
    assert!(rig.app.send_visual_to_report(&VisualRef::Extended(gauge)).is_err());
    // Viewer mode changes nothing
    rig.app.shell6.mode = AppMode::Viewer;
    let before = (rig.app.shell6.report.clone(), rig.app.project.dashboard.clone());
    let p = VisualRef::Pivot { key: pivot, title: "Pivot".into() };
    assert!(rig.app.send_visual_to_dashboard(&p).is_err());
    assert!(rig.app.send_visual_to_report(&p).is_err());
    assert_eq!((rig.app.shell6.report.clone(), rig.app.project.dashboard.clone()), before);
    rig.app.activate_panel6(Panel6::Visuals);
    rig.draw(2);
}

#[test]
fn r14_an_extended_block_saves_with_the_report_and_an_old_report_loads() {
    let mut d = ReportDesign::default();
    d.add(DesignBlockKind::Extended { chart: combo("t1") }, None);
    let json = serde_json::to_string(&d).expect("saved");
    let back: ReportDesign = serde_json::from_str(&json).expect("loaded");
    assert_eq!(back, d);
    let old = r#"{"title":"Old","blocks":[{"id":"b1","kind":{"Heading":{"text":"Hi"}}}],"next_id":2}"#;
    let loaded: ReportDesign = serde_json::from_str(old).expect("an R12 report still loads");
    assert_eq!(loaded.blocks.len(), 1);
}

#[test]
fn r14_the_chart_gallery_lists_the_extended_forms_and_a_click_opens_that_form() {
    let (mut rig, _data, _chart, _pivot) = rig("r14_gallery");
    rig.app.open_chart_gallery();
    rig.draw(3);
    let forms: Vec<String> = rig.app.chart_gallery.rects.forms.iter().map(|(n, _)| n.clone()).collect();
    assert_eq!(forms.len(), 13, "every extended form is in the gallery: {forms:?}");
    assert!(forms.iter().any(|f| f == "Combo") && forms.iter().any(|f| f == "Pareto"));
    assert_eq!(rig.app.chart_gallery.rects.cards.len(), 17, "the 17 cards of the gallery are unchanged");
}
