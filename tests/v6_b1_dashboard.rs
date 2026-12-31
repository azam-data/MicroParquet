//! v6 B1: the Dashboard studio's engine: the 12-column grid (places, corner drag, reorder), immune cards, the page shapes, the
//! starter pages, the switches between layouts, and the file format that carries the new fields.

use micro_parquet::dash_columns::*;
use micro_parquet::dashboard::*;
use micro_parquet::kpi::KpiSpec;
use micro_parquet::project::{load_project, Project, PROJECT_VERSION};

fn kpi(id: &str) -> DashItem {
    DashItem { id: id.into(), kind: DashItemKind::Kpi(KpiSpec { title: id.into(), ..Default::default() }), ..Default::default() }
}

fn chart(id: &str) -> DashItem {
    DashItem { id: id.into(), kind: DashItemKind::Chart(format!("tab_{id}")), ..Default::default() }
}

fn span(cols: u8, height: u16) -> CardSpan {
    CardSpan { cols, height }
}

#[test]
fn b1_cards_flow_row_by_row_like_the_prototype_grid() {
    // 12 columns 1200 wide with 0 gap: a column is 100
    let r = places(&[span(3, 108), span(3, 108), span(3, 108), span(3, 108), span(6, 250), span(6, 200)], 1200.0, 0.0);
    let xs: Vec<f64> = r.iter().map(|r| r.x).collect();
    assert_eq!(xs, vec![0.0, 300.0, 600.0, 900.0, 0.0, 600.0]);
    assert_eq!((r[4].y, r[5].y), (108.0, 108.0), "the second row starts under the tallest card of the first");
    assert_eq!((r[4].w, r[4].h, r[5].h), (600.0, 250.0, 200.0), "each card keeps its own height");
    assert_eq!(grid_height(&r), 358.0);
    // a card that does not fit the rest of a row starts the next one; no back-filling of the hole
    let r = places(&[span(7, 100), span(6, 100), span(5, 100)], 1200.0, 10.0);
    assert_eq!((r[1].x, r[1].y), (0.0, 110.0));
    assert!((r[2].x - (6.0 * column_width(1200.0, 10.0) + 6.0 * 10.0)).abs() < 1e-9, "the 5-wide card follows on the second row");
    // the gap sits between columns: 12 columns and 11 gaps fill the width
    let w = column_width(1200.0, 10.0);
    assert!((12.0 * w + 11.0 * 10.0 - 1200.0).abs() < 1e-9);
    let full = places(&[span(12, 100)], 1200.0, 10.0);
    assert!((full[0].w - 1200.0).abs() < 1e-9);
}

#[test]
fn b1_a_span_stays_inside_the_limits_and_a_new_card_takes_its_kind_default() {
    assert_eq!(span(1, 10).clamped(), span(MIN_COLS, MIN_HEIGHT));
    assert_eq!(span(20, 900).clamped(), span(COLUMNS, MAX_HEIGHT));
    assert_eq!(span_of(&kpi("k")), span(3, 108));
    assert_eq!(span_of(&chart("c")), span(6, 250));
    let note = DashItem { kind: DashItemKind::Text(TextSpec::default()), ..Default::default() };
    assert_eq!(span_of(&note), span(6, 180));
    let mut own = kpi("k");
    own.span = Some(span(15, 40));
    assert_eq!(span_of(&own), span(12, 96), "a stored span out of range is drawn inside the limits");
}

#[test]
fn b1_the_corner_drag_takes_whole_columns_and_8_px_steps() {
    let start = span(6, 250);
    assert_eq!(drag_span(start, 0.0, 0.0, 80.0), start);
    assert_eq!(drag_span(start, 125.0, 0.0, 80.0).cols, 8, "1.56 columns rounds to 2");
    assert_eq!(drag_span(start, -1000.0, 0.0, 80.0).cols, MIN_COLS);
    assert_eq!(drag_span(start, 1000.0, 0.0, 80.0).cols, COLUMNS);
    assert_eq!(drag_span(start, 0.0, 13.0, 80.0).height, 264, "263 snaps to 264");
    assert_eq!(drag_span(start, 0.0, -500.0, 80.0).height, MIN_HEIGHT);
    assert_eq!(drag_span(start, 0.0, 900.0, 80.0).height, MAX_HEIGHT);
}

#[test]
fn b1_a_dropped_card_takes_the_place_of_the_card_it_lands_on() {
    let mut items = vec![kpi("a"), kpi("b"), kpi("c"), kpi("d")];
    assert!(move_item(&mut items, 0, 2));
    assert_eq!(items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), vec!["b", "c", "a", "d"]);
    assert!(move_item(&mut items, 3, 0));
    assert_eq!(items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), vec!["d", "b", "c", "a"]);
    assert!(!move_item(&mut items, 1, 1));
    assert!(!move_item(&mut items, 0, 9), "a place off the list moves nothing");
}

#[test]
fn b1_an_immune_card_is_not_reached_by_the_cross_filter() {
    let mut page = DashPage { items: vec![chart("a"), chart("b"), chart("c")], ..Default::default() };
    page.items[2].immune = true;
    page.state.cross = Some(CrossPick { dimension: "Region".into(), value: "North".into(), item: "a".into(), tab: "tab_x".into(), model: None });
    assert!(page.cross_for("a").is_none(), "the card clicked keeps all its marks");
    assert_eq!(page.cross_for("b").map(|(f, v)| (f.field, v)), Some(("Region".to_string(), vec!["North".to_string()])));
    assert!(page.cross_for("c").is_none(), "the immune card is not filtered");
}

#[test]
fn b1_the_page_shapes_are_16_9_16_10_and_4_3() {
    let mut page = DashPage::default();
    for a in Aspect::ALL {
        page.page_h = Some(a.page_height());
        assert_eq!(Aspect::of(&page), Some(a));
        assert!((PAGE_W / page.height() - match a {
            Aspect::Wide => 16.0 / 9.0,
            Aspect::Standard => 1.6,
            Aspect::Classic => 4.0 / 3.0,
        })
        .abs()
            < 1e-9, "{}", a.label());
    }
    page.page_h = Some(700.0);
    assert_eq!(Aspect::of(&page), None, "a design picture of another shape is none of the three");
}

#[test]
fn b1_starter_pages_are_12_column_pages_with_no_made_up_numbers() {
    let mut n = 0;
    let mut next = || {
        n += 1;
        format!("i{n}")
    };
    let exec = Starter::Executive.page("p1", "Executive summary", &mut next);
    assert_eq!(exec.layout, PageLayout::Columns);
    let kinds: Vec<&str> = exec.items.iter().map(|i| match &i.kind {
        DashItemKind::Kpi(_) => "kpi",
        DashItemKind::Text(_) => "note",
        _ => "other",
    }).collect();
    assert_eq!(kinds, vec!["kpi", "kpi", "kpi", "kpi", "note", "note"], "4 KPIs + 2 chart places");
    for i in &exec.items {
        if let DashItemKind::Kpi(k) = &i.kind {
            assert!(matches!(&k.source, micro_parquet::kpi::KpiSource::Measure(m) if m.is_empty()), "a starter KPI waits for a measure");
        }
    }
    let r = page_places(&exec, PAGE_W);
    assert_eq!((r[0].y, r[3].y), (0.0, 0.0), "the 4 KPIs share the first row");
    assert!(r[4].y > 0.0 && (r[4].y - r[5].y).abs() < 1e-9, "the 2 charts share the second row");
    let ids: std::collections::BTreeSet<String> = exec.items.iter().map(|i| i.id.clone()).collect();
    assert_eq!(ids.len(), exec.items.len(), "every item has its own id");
    assert_eq!(Starter::Scorecard.page("p2", "x", &mut next).items.len(), 5);
    assert_eq!(Starter::Trend.page("p3", "x", &mut next).items.len(), 3);
    assert!(Starter::Blank.page("p4", "x", &mut next).items.is_empty());
}

#[test]
fn b1_layout_switches_keep_every_card_on_the_page() {
    let mut page = DashPage { layout: PageLayout::Grid { per_row: 2 }, items: vec![kpi("a"), chart("b"), chart("c")], ..Default::default() };
    page.to_columns();
    assert_eq!(page.layout, PageLayout::Columns);
    assert!(page.items.iter().all(|i| i.rect.is_none()));
    let rects = item_rects(&page).expect("rects");
    assert_eq!(rects.len(), 3);
    // a grid taller than the page goes to Free shrunk to fit
    page.items = (0..8).map(|i| chart(&format!("c{i}"))).collect();
    for i in &mut page.items {
        i.span = Some(span(12, 400));
    }
    page.columns_to_free();
    assert_eq!(page.layout, PageLayout::Free);
    for i in &page.items {
        let r = i.rect.expect("a place");
        assert!(r.bottom() <= page.height() + 1e-6, "{} is on the page: {r:?}", i.id);
    }
    // and back to a grid
    page.to_grid();
    assert!(matches!(page.layout, PageLayout::Grid { .. }));
}

#[test]
fn b1_the_new_fields_are_saved_and_read_back_and_the_format_is_version_11() {
    assert_eq!(PROJECT_VERSION, 32, "B1 made it 10, v6 P2 11, v6 G2 12, v6 G3a 13, v6 G3f 14, v6 P3 15, v6 Q3 16, v6 T1 17, v6 U3 18, v6 T3 19, v6 T4 20, v6 T6 21, ChangeType 22, saved code 23, slides 24, nicknames 25, the 11 charts 26, split into master tables 27, chart recipes 28, the design gallery 29, descending orders 30, chart palette and shapes 31, slicers 32");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/phase9_replay/proj/phase9_replay.mpproj");
    let mut p: Project = load_project(&path).expect("the project");
    let mut a = kpi("a");
    a.span = Some(span(4, 120));
    a.immune = true;
    let b = chart("b");
    p.dashboard = Some(Dashboard { id: "d1".into(), title: "D".into(), pages: vec![DashPage { id: "p1".into(), title: "P".into(), layout: PageLayout::Columns, items: vec![a, b], ..Default::default() }], ..Default::default() });
    let text = p.to_json().expect("json");
    let v: serde_json::Value = serde_json::from_str(&text).expect("json");
    let items = &v["dashboard"]["pages"][0]["items"];
    assert_eq!(items[0]["span"], serde_json::json!({ "cols": 4, "height": 120 }));
    assert_eq!(items[0]["immune"], true);
    assert!(items[1].get("span").is_none() && items[1].get("immune").is_none(), "defaults are not written");
    assert_eq!(v["dashboard"]["pages"][0]["layout"], "Columns");
    let back = Project::from_json(&text, "x").expect("opens");
    let d = back.dashboard.expect("dashboard");
    assert_eq!(d.pages[0].layout, PageLayout::Columns);
    assert_eq!((d.pages[0].items[0].span, d.pages[0].items[0].immune), (Some(span(4, 120)), true));
    assert_eq!((d.pages[0].items[1].span, d.pages[0].items[1].immune), (None, false));
    // a version 9 file is refused in plain words
    let mut old: serde_json::Value = serde_json::from_str(&text).expect("json");
    old["project_version"] = 9.into();
    let err = Project::from_json(&old.to_string(), "x").expect_err("refused");
    assert!(format!("{err:#}").contains("older version"), "{err:#}");
}
