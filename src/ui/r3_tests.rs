//! R3: "Add to dashboard" from the Visuals panel puts the chart itself on the current page, in the next free place, with an id
//! no other item of the dashboard has.

use crate::ui::prelude::*;
use micro_parquet::dashboard::{item_rects, DashItem, DashItemKind, DashPage, DashRect, Dashboard, PageLayout, TextSpec};
use micro_parquet::project::SavedExtendedChart;

fn chart(kind: &str, n: usize) -> SavedExtendedChart {
    SavedExtendedChart { id: format!("ext_chart_{n}"), title: format!("{kind} {n}"), kind: kind.into(), cat_col: "Branch".into(), val_col: "Balance".into(), val2_col: "Interest Rate".into(), rate_cols: vec!["Interest Rate".into()], weight_col: "Balance".into(), tab: "t1".into(), ..Default::default() }
}

fn no_overlap(rects: &[DashRect]) {
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            assert!(!a.overlaps(b), "{a:?} overlaps {b:?}");
        }
    }
}

#[test]
fn r3_two_charts_added_give_two_chart_tiles_that_do_not_overlap() {
    let mut app = crate::ui::tests::test_app("r3_add_grid");
    let a = app.add_extended_chart_to_dashboard(chart("Pareto", 1)).expect("a Pareto is added");
    let b = app.add_extended_chart_to_dashboard(chart("Combo", 2)).expect("a Combo is added");
    assert_ne!(a, b, "each tile has its own id");
    let page = &app.project.dashboard.as_ref().expect("a dashboard").pages[0];
    assert_eq!(page.items.len(), 2);
    assert!(page.items.iter().all(|i| matches!(i.kind, DashItemKind::Extended(_))), "the chart itself, not a text box");
    no_overlap(&item_rects(page).expect("rects"));
    assert_eq!(app.project.extended_charts.len(), 2, "both are kept in the project");
}

#[test]
fn r3_on_a_free_page_the_chart_goes_in_the_next_free_place_of_the_current_page() {
    let mut app = crate::ui::tests::test_app("r3_add_free");
    let text = |id: &str, rect: DashRect| DashItem { id: id.into(), kind: DashItemKind::Text(TextSpec::default()), rect: Some(rect), ..Default::default() };
    let p0 = DashPage { id: "p0".into(), title: "One".into(), items: vec![text("i1", DashRect { x: 0.0, y: 0.0, w: 300.0, h: 200.0 })], ..Default::default() };
    let p1 = DashPage { id: "p1".into(), title: "Two".into(), layout: PageLayout::Free, items: vec![text("i2", DashRect { x: 20.0, y: 20.0, w: 460.0, h: 280.0 })], ..Default::default() };
    app.project.dashboard = Some(Dashboard { pages: vec![p0, p1], ..Default::default() });
    app.dashboard_ui.page = 1;
    let a = app.add_extended_chart_to_dashboard(chart("Pareto", 1)).expect("added");
    let b = app.add_extended_chart_to_dashboard(chart("Funnel", 2)).expect("added");
    let dash = app.project.dashboard.as_ref().unwrap();
    assert_eq!(dash.pages[0].items.len(), 1, "the other page is left alone");
    let page = &dash.pages[1];
    assert_eq!(page.items.len(), 3);
    for id in [&a, &b] {
        assert!(!["i1", "i2"].contains(&id.as_str()), "{id} is already taken on the dashboard");
    }
    no_overlap(&page.items.iter().map(|i| i.rect.clone().expect("a free item has its place")).collect::<Vec<_>>());
}

#[test]
fn r3_a_gauge_without_a_target_is_refused_and_nothing_is_added() {
    let mut app = crate::ui::tests::test_app("r3_add_refuse");
    let e = app.add_extended_chart_to_dashboard(chart("Gauge", 1)).unwrap_err();
    assert!(e.contains("needs a target"), "{e}");
    let mut c = chart("Pareto", 2);
    c.tab.clear();
    assert!(app.add_extended_chart_to_dashboard(c).unwrap_err().contains("Open the table"));
    assert!(app.project.dashboard.as_ref().map_or(true, |d| d.pages.iter().all(|p| p.items.is_empty())));
    assert!(app.project.extended_charts.is_empty());
}

// ------------------------------------------------------------------------------------------- the tiles at the owner's sizes

use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use polars::prelude::{DataFrame, DataType, IntoSeries, NamedFrom, Series};

const BRANCHES: [&str; 12] = ["Dhaka", "Chattogram", "Sylhet", "Khulna", "Rajshahi", "Barishal", "Rangpur", "Mymensingh", "Cumilla", "Bogura", "Gazipur", "Narayanganj"];

/// 2,000 deposits: Branch (12), Deposit Type (6), Report Date (12 month-ends), Balance, Rate.
fn deposits(date: &str) -> DataFrame {
    let n = 2_000usize;
    let days: Vec<i32> = (0..n).map(|i| 20_454 + 30 * (i % 12) as i32).collect();
    DataFrame::new(vec![
        Series::new("Branch".into(), (0..n).map(|i| BRANCHES[(i / 3 + i / 50) % 12]).collect::<Vec<_>>()).into(),
        Series::new("Deposit Type".into(), (0..n).map(|i| format!("Deposit Type 0{}", 1 + i % 6)).collect::<Vec<_>>()).into(),
        Series::new(date.into(), days).cast(&DataType::Date).expect("dates").into_series().into(),
        Series::new("Balance".into(), (0..n).map(|i| ((i * 7_919) % 100_000) as f64 * 1_000.0).collect::<Vec<f64>>()).into(),
        Series::new("Rate".into(), (0..n).map(|i| 4.0 + ((i * 37) % 900) as f64 / 100.0).collect::<Vec<f64>>()).into(),
    ])
    .expect("frame")
}

/// The deposits on 12 report dates, explored.
fn explored(name: &str, ppp: f32, w: f32, h: f32, zoom: f32) -> Rig {
    explored_on("Report Date", name, ppp, w, h, zoom)
}

/// Explores the table at `ppp` and a window of `w` × `h` points, at app zoom `zoom`, and waits until every item of `page` has its numbers.
fn explored_on(date: &str, name: &str, ppp: f32, w: f32, h: f32, zoom: f32) -> Rig {
    let mut app = crate::ui::tests::test_app(name);
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "deposits", deposits(date));
    crate::ui::tests::open_tab(&mut app, src, vec![]);
    let (ctx, input) = screen(ppp, w, h);
    app.set_zoom(&ctx, zoom);
    let mut rig = Rig { app, ctx, input, what: format!("ppp {ppp} {w}x{h} zoom {zoom}") };
    rig.draw(3);
    rig.app.explore_tab(0);
    // (v6 B1: Auto-Explore shows a preview first; "Add as a dashboard page" puts its pages on the dashboard)
    wait(&mut rig, |r| r.app.dashboard_ui.v6.explore.is_some() && r.app.dashboard_ui.rects.iter().any(|(n, _)| n == "Add as a dashboard page"));
    let at = rig.app.dashboard_ui.rects.iter().find(|(n, _)| n == "Add as a dashboard page").map(|(_, r)| r.center()).expect("the button");
    rig.step(vec![egui::Event::PointerMoved(at)]);
    rig.draw(2);
    rig.click_later(at);
    wait(&mut rig, |r| r.app.dashboard_ui.v6.explore.is_none());
    rig.app.dashboard_ui.page = 0;
    rig
}

fn wait(rig: &mut Rig, done: impl Fn(&Rig) -> bool) {
    let start = std::time::Instant::now();
    while !done(rig) {
        assert!(start.elapsed() < std::time::Duration::from_secs(60), "{}: timed out (preview {}, view {:?}, rects {:?}, status {})", rig.what, rig.app.dashboard_ui.v6.explore.is_some(), rig.app.ws.view, rig.app.dashboard_ui.rects.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>(), rig.app.status_message);
        rig.draw(1);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn page_done(rig: &Rig) -> bool {
    let d = rig.app.project.dashboard.as_ref().expect("dashboard");
    d.pages[rig.app.dashboard_ui.page].items.iter().all(|i| matches!(i.kind, DashItemKind::Text(_)) || rig.app.dashboard_ui.items.get(&i.id).is_some_and(|v| v.data.is_some() || v.error.is_some()))
}

#[test]
fn r3_explore_charts_draw_at_125_percent_scaling_and_100_percent_zoom() {
    // the office laptop (1920 × 1080 at 125%) at 100% zoom and at the app's default zoom, and a 1600 × 900 window at 80%.
    // (On a 1366 × 768 screen at 125% the distribution's range labels don't fit a cell, and the tile says so.)
    for (ppp, w, h, zoom) in [(1.25, 1536.0 / 1.25, 864.0 / 1.25, 1.0), (1.25, 1536.0 / 1.25, 864.0 / 1.25, theme::UI_ZOOM_DEFAULT), (0.8, 1600.0, 900.0, 1.0)] {
        let mut rig = explored("r3_explore_sizes", ppp, w, h, zoom);
        let what = rig.what.clone();
        let d = rig.app.project.dashboard.clone().expect("dashboard");
        assert_eq!(d.pages.len(), 2, "{what}: a summary page and a charts page");
        rig.app.dashboard_ui.page = 1;
        rig.app.dashboard_ui.last_tick_fp = None;
        wait(&mut rig, page_done);
        let p = rig.draw(3);
        for item in &d.pages[1].items {
            let shown = crate::ui::chart_render::last_shown(&rig.ctx, egui::Id::unique(("dash_chart", "", item.id.clone()))).unwrap_or_else(|| panic!("{what}: '{}' is drawn", item.id));
            assert_eq!(shown.layout.message, None, "{what}: '{:?}' at {:?}", item.title_override, shown.rect);
        }
        assert!(!p.boxes.iter().any(|(t, _)| t.contains("too small")), "{what}: a tile says it is too small");
    }
}

#[test]
fn r3_extended_tiles_draw_without_labels_running_into_each_other() {
    // (the dates are the deals' own, so every row counts; on report dates only the last one would, with one deposit type)
    let mut rig = explored_on("Open Date", "r3_explore_ext", 1.25, 1536.0 / 1.25, 864.0 / 1.25, 1.0);
    let what = rig.what.clone();
    rig.app.dashboard_ui.page = 1;
    for (n, kind) in ["Pareto", "Funnel"].into_iter().enumerate() {
        let c = SavedExtendedChart { id: format!("ext_chart_{n}"), title: format!("{kind} (Balance)"), kind: kind.into(), cat_col: "Deposit Type".into(), val_col: "Balance".into(), tab: rig.app.project.keys.values().next().cloned().expect("a key"), ..Default::default() };
        rig.app.add_extended_chart_to_dashboard(c).expect("added");
    }
    rig.app.dashboard_ui.last_tick_fp = None;
    wait(&mut rig, page_done);
    let p = rig.draw(3);
    let labels: Vec<&(String, egui::Rect)> = p.boxes.iter().filter(|(t, _)| t.starts_with("Deposit Type") || t.starts_with("Depos")).collect();
    assert!(labels.len() >= 10, "{what}: the Pareto's and the Funnel's labels are drawn: {labels:?}");
    for (i, (ta, a)) in labels.iter().enumerate() {
        for (tb, b) in &labels[i + 1..] {
            assert!(!a.shrink(0.5).intersects(b.shrink(0.5)), "{what}: '{ta}' {a:?} runs into '{tb}' {b:?}");
        }
    }
}
