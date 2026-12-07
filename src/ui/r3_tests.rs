//! R3: "Add to dashboard" from the Visuals panel puts the chart itself on the current page, in the next free place, with an id
//! no other item of the dashboard has.

use crate::ui::prelude::*;
use micro_parquet::dashboard::{item_rects, DashItem, DashItemKind, DashPage, DashRect, Dashboard, PageLayout, TextSpec};
use micro_parquet::project::SavedExtendedChart;

fn chart(kind: &str, n: usize) -> SavedExtendedChart {
    SavedExtendedChart { id: format!("ext_chart_{n}"), title: format!("{kind} {n}"), kind: kind.into(), cat_col: "Branch".into(), val_col: "Balance".into(), val2_col: "Interest Rate".into(), top_n: None, tab: "t1".into() }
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
fn r3_a_form_that_needs_made_up_numbers_is_refused_and_nothing_is_added() {
    let mut app = crate::ui::tests::test_app("r3_add_refuse");
    let e = app.add_extended_chart_to_dashboard(chart("Gauge", 1)).unwrap_err();
    assert!(e.contains("needs a target column"), "{e}");
    let mut c = chart("Pareto", 2);
    c.tab.clear();
    assert!(app.add_extended_chart_to_dashboard(c).unwrap_err().contains("Open the table"));
    assert!(app.project.dashboard.as_ref().map_or(true, |d| d.pages.iter().all(|p| p.items.is_empty())));
    assert!(app.project.extended_charts.is_empty());
}
