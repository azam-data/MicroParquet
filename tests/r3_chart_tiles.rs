//! R3: Auto-Explore's trend, top-N, mix and distribution tiles are real charts over the whole table, and an extended chart
//! added from the Visuals panel is the chart itself (not a text box), worked out by the engine and drawn in the PDF.
//!
//! The table is a CSV written here (2,500 rows) with a fixed pattern, so every expected number is worked out again by Polars.
//! No user file is read.

use micro_parquet::charts::extended::{compute_extended, dashboard_form_check, extended_layout};
use micro_parquet::charts::spec::ChartKind;
use micro_parquet::dashboard::{compute_item, DashItemKind, DashRect, ItemData, ItemRequest, ItemSource, PageFilter, TableChartSpec};
use micro_parquet::dashboard_pdf::{export_dashboard_pdf, DashPdfPlan, PdfDashItem, PdfDashPage};
use micro_parquet::engine::compile_tab_lazy;
use micro_parquet::explore::{explore_lazy, ExploreTileKind, TrendGrain};
use micro_parquet::models::*;
use micro_parquet::project::SavedExtendedChart;
use polars::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};


/// The Explore pages' items as one list (R3 splits them into a summary page and a charts page).
fn one_page(plan: &micro_parquet::explore::ExplorePlan, key: &str) -> micro_parquet::dashboard::DashPage {
    let pages = micro_parquet::explore::explore_plan_to_dashboard_pages(plan, key);
    micro_parquet::dashboard::DashPage { items: pages.into_iter().flat_map(|p| p.items).collect(), ..Default::default() }
}

const ROWS: usize = 2_500;
const BRANCHES: [&str; 12] = ["Dhaka", "Chattogram", "Sylhet", "Khulna", "Rajshahi", "Barishal", "Rangpur", "Mymensingh", "Cumilla", "Bogura", "Gazipur", "Narayanganj"];
const PRODUCTS: [&str; 4] = ["Savings", "Current", "FDR", "DPS"];

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_r3_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Branch (12 values, so the top-10 bar has an "Other"), Product, Report Date (12 months), Balance, Interest Rate.
/// `text_dates` writes the dates as D/M/Y text in a column the loader keeps as text.
fn write_csv(d: &Path, text_dates: bool) -> TabSource {
    let mut s = String::from("Branch,Product,Report Date,Balance,Interest Rate\n");
    for i in 0..ROWS {
        let branch = BRANCHES[(i / 3 + i / 50) % BRANCHES.len()];
        let product = PRODUCTS[i % PRODUCTS.len()];
        let month = 1 + (i / 28) % 12;
        // (December is one report date, so the last date has every branch and product)
        let day = if month == 12 { 28 } else { 1 + (i % 28) };
        let date = if text_dates { format!("Day {day} of {month}") } else { format!("2026-{month:02}-{day:02}") };
        let balance = ((i * 7_919) % 100_000) as f64 * 1_000.0 + 0.25;
        let rate = 4.0 + ((i * 37) % 900) as f64 / 100.0;
        s.push_str(&format!("{branch},{product},{date},{balance},{rate}\n"));
    }
    let p = d.join("deposits.csv");
    std::fs::write(&p, s).unwrap();
    let config = micro_parquet::engine::auto_detect_smart_schema(&p).unwrap();
    TabSource::SingleFile { path: p, is_parquet: false, config }
}

fn table(src: &TabSource, d: &Path) -> DataFrame {
    compile_tab_lazy(src, &[], d).unwrap().collect().unwrap()
}

/// The rows on the last report date: a balance is read there, never added across dates.
fn on_last_date(df: &DataFrame) -> DataFrame {
    df.clone().lazy().filter(col("Report Date").eq(col("Report Date").max())).collect().unwrap()
}

fn balance(df: &DataFrame) -> f64 {
    df.column("Balance").unwrap().f64().unwrap().sum().unwrap()
}

fn sums_by(df: &DataFrame, key: Expr, value: &str) -> HashMap<String, f64> {
    let g = df.clone().lazy().group_by([key.cast(DataType::String).alias("k")]).agg([col(value).sum().alias("v")]).collect().unwrap();
    let k = g.column("k").unwrap().str().unwrap().clone();
    let v = g.column("v").unwrap().f64().unwrap().clone();
    k.into_iter().zip(v.into_iter()).map(|(k, v)| (k.unwrap_or("").to_string(), v.unwrap_or(0.0))).collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * b.abs().max(1.0)
}

fn run(source: ItemSource, picks: Vec<(PageFilter, Vec<String>)>, d: &Path) -> ItemData {
    let req = ItemRequest { item_id: "i".into(), source, picks, drill: Vec::new(), temp_dir: d.to_path_buf() };
    compute_item(&req).unwrap_or_else(|e| panic!("{e:#}"))
}

fn chart_of(t: &TableChartSpec, src: &TabSource, d: &Path) -> micro_parquet::chart::ChartData {
    match run(ItemSource::Chart { base: src.clone(), steps: Vec::new(), spec: t.chart.clone() }, Vec::new(), d) {
        ItemData::Chart(c) => *c,
        other => panic!("not a chart: {other:?}"),
    }
}

/// The values of a one-measure chart by category.
fn by_category(c: &micro_parquet::chart::ChartData) -> HashMap<String, f64> {
    c.categories.iter().enumerate().map(|(i, k)| (k.clone(), c.values.iter().filter_map(|row| row.get(i).copied().flatten()).sum())).collect()
}

#[test]
fn r3_explore_gives_chart_tiles_not_text_boxes() {
    let d = dir("tiles");
    let src = write_csv(&d, false);
    let plan = explore_lazy(compile_tab_lazy(&src, &[], &d).unwrap(), "deposits").unwrap();
    let page = one_page(&plan, "deposits");
    assert!((6..=12).contains(&page.items.len()), "{} tiles", page.items.len());
    // no text box except a notice
    for (item, tile) in page.items.iter().zip(&plan.tiles) {
        if let DashItemKind::Text(_) = item.kind {
            assert!(matches!(tile.kind, ExploreTileKind::Notice { .. }), "tile '{}' is a text box", tile.title);
        }
    }
    let charts: Vec<&TableChartSpec> = page.items.iter().filter_map(|i| if let DashItemKind::TableChart(t) = &i.kind { Some(&**t) } else { None }).collect();
    let kinds: Vec<ChartKind> = charts.iter().map(|t| t.chart.kind).collect();
    for k in [ChartKind::Line, ChartKind::Bar, ChartKind::Donut, ChartKind::Histogram] {
        assert!(kinds.contains(&k), "no {k:?} tile in {kinds:?}");
    }
    assert!(charts.iter().all(|t| t.tab == "deposits"), "every chart reads the explored tab");
    // unique ids
    let mut ids: Vec<&String> = page.items.iter().map(|i| &i.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), page.items.len());
}

#[test]
fn r3_explore_charts_equal_polars_over_every_row() {
    let d = dir("numbers");
    let src = write_csv(&d, false);
    let df = table(&src, &d);
    let last = on_last_date(&df);
    let total = balance(&last);
    let plan = explore_lazy(compile_tab_lazy(&src, &[], &d).unwrap(), "deposits").unwrap();
    let page = one_page(&plan, "deposits");
    let chart = |k: ChartKind| -> TableChartSpec {
        page.items.iter().find_map(|i| match &i.kind {
            DashItemKind::TableChart(t) if t.chart.kind == k => Some((**t).clone()),
            _ => None,
        }).unwrap_or_else(|| panic!("no {k:?} tile"))
    };

    // the trend: one point a month, each the balance on the month's last report date
    assert!(plan.tiles.iter().any(|t| matches!(t.kind, ExploreTileKind::Trend { grain: TrendGrain::Month, .. })));
    let trend = chart_of(&chart(ChartKind::Line), &src, &d);
    assert_eq!(trend.categories.len(), 12, "{:?}", trend.categories);
    let got = trend.values[0][11].unwrap();
    assert!(close(got, total), "the trend ends on the closing balance: {got} vs {total}");
    let jan = df.clone().lazy().filter(col("Report Date").dt().month().eq(lit(1))).collect().unwrap();
    let jan_sum = balance(&on_last_date(&jan));
    let first = trend.values[0][0].unwrap();
    assert_eq!(trend.categories.first().map(String::as_str), Some("Jan 2026"), "months in calendar order: {:?}", trend.categories);
    assert_eq!(trend.categories.last().map(String::as_str), Some("Dec 2026"));
    assert!(close(first, jan_sum), "January: {first} vs {jan_sum}");

    // the top-10 bar: ten branches and "Other", together the table total; each branch equals Polars
    let bar = chart_of(&chart(ChartKind::Bar), &src, &d);
    let bar_dim = chart(ChartKind::Bar).chart.category.clone();
    let expected = sums_by(&last, col(bar_dim.as_str()), "Balance");
    let got = by_category(&bar);
    assert_eq!(got.len(), 11, "ten bars and Other: {:?}", bar.categories);
    assert!(got.contains_key("Other"));
    for (k, v) in &got {
        if k != "Other" {
            assert!(close(*v, expected[k]), "{k}: {v} vs {}", expected[k]);
        }
    }
    assert!(close(got.values().sum(), total));

    // the mix: every part equals Polars, and they add up to the total
    let donut = chart_of(&chart(ChartKind::Donut), &src, &d);
    let dim = chart(ChartKind::Donut).chart.category.clone();
    let expected = sums_by(&last, col(dim.as_str()), "Balance");
    for (k, v) in by_category(&donut) {
        assert!(close(v, expected[&k]), "{k}: {v} vs {}", expected[&k]);
    }
    assert!(close(by_category(&donut).values().sum(), total));

    // the distribution: every deposit of the last date is in a bin
    let hist = chart_of(&chart(ChartKind::Histogram), &src, &d);
    let counted: f64 = hist.values[0].iter().flatten().sum();
    let h = hist.hist.as_ref().expect("bins");
    assert_eq!(counted as u64 + h.below + h.above, last.height() as u64);
}

#[test]
fn r3_a_page_filter_changes_a_chart_tile() {
    let d = dir("filter");
    let src = write_csv(&d, false);
    let df = table(&src, &d);
    let plan = explore_lazy(compile_tab_lazy(&src, &[], &d).unwrap(), "deposits").unwrap();
    let page = one_page(&plan, "deposits");
    let line = page.items.iter().find_map(|i| match &i.kind {
        DashItemKind::TableChart(t) if t.chart.kind == ChartKind::Line => Some((**t).clone()),
        _ => None,
    }).unwrap();
    let f = PageFilter { id: "f".into(), tab: "deposits".into(), field: "Product".into(), label: "Product".into(), multi: true, model: None, ..Default::default() };
    let fdr = df.clone().lazy().filter(col("Product").eq(lit("FDR"))).collect().unwrap();
    let fdr_total = balance(&on_last_date(&fdr));
    let ItemData::Chart(c) = run(ItemSource::Chart { base: src.clone(), steps: Vec::new(), spec: micro_parquet::dashboard::chart_spec_with(&line.chart, &[(f.clone(), vec!["FDR".into()])]) }, Vec::new(), &d) else { panic!() };
    assert!(close(c.values[0].last().copied().flatten().unwrap(), fdr_total));
}

#[test]
fn r3_a_trend_over_a_text_date_column_is_left_out_and_says_why() {
    let d = dir("textdate");
    let src = write_csv(&d, true);
    let df = table(&src, &d);
    assert_eq!(df.column("Report Date").unwrap().dtype(), &DataType::String);
    let plan = explore_lazy(df.lazy(), "deposits").unwrap();
    assert!(!plan.tiles.iter().any(|t| matches!(t.kind, ExploreTileKind::Trend { .. })), "no trend over text");
    assert!(plan.banner.contains("'Report Date' is text, not a date"), "{}", plan.banner);
}

fn pareto(tab: &str) -> SavedExtendedChart {
    SavedExtendedChart { id: "ext_chart_1".into(), title: "Pareto (Balance)".into(), kind: "Pareto".into(), cat_col: "Branch".into(), val_col: "Balance".into(), top_n: Some(5), tab: tab.into(), ..Default::default() }
}

#[test]
fn r3_an_extended_chart_on_the_dashboard_is_the_chart_from_every_row() {
    let d = dir("extended");
    let src = write_csv(&d, false);
    let df = table(&src, &d);
    let last = on_last_date(&df);
    let total = balance(&last);
    let chart = pareto("deposits");
    let ItemData::Extended(e) = run(ItemSource::Extended { base: src.clone(), steps: Vec::new(), chart: chart.clone() }, Vec::new(), &d) else { panic!("not an extended chart") };
    assert_eq!(e.rows, ROWS);
    let expected = sums_by(&last, col("Branch"), "Balance");
    assert_eq!(expected.len(), BRANCHES.len(), "{:?}", expected.keys());
    assert_eq!(e.pairs.cats.len(), 6, "top 5 and Other: {:?}", e.pairs.cats);
    let expected = sums_by(&last, col("Branch"), "Balance");
    for (k, v) in e.pairs.cats.iter().zip(&e.pairs.v1) {
        if k != "Other" {
            assert!(close(*v, expected[k]), "{k}");
        }
    }
    assert!(close(e.pairs.v1.iter().sum(), total));
    let layout = extended_layout(&e, "", egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480.0, 300.0)), false).unwrap();
    assert!(!layout.prims.is_empty(), "the chart is drawn");

    // a page filter on the tab reaches it
    let f = PageFilter { id: "f".into(), tab: "deposits".into(), field: "Product".into(), label: "Product".into(), multi: true, model: None, ..Default::default() };
    let ItemData::Extended(e) = run(ItemSource::Extended { base: src.clone(), steps: Vec::new(), chart }, vec![(f, vec!["DPS".into()])], &d) else { panic!() };
    let dps = df.clone().lazy().filter(col("Product").eq(lit("DPS"))).collect().unwrap();
    assert_eq!(e.rows, dps.height());
    assert!(close(e.pairs.v1.iter().sum(), balance(&on_last_date(&dps))));
}

#[test]
fn r3_the_map_a_missing_column_and_an_unpicked_one_are_refused_with_a_reason() {
    let e = dashboard_form_check("Choropleth Map").unwrap_err();
    assert!(e.contains("it needs a map pack"), "{e}");
    // v6 T4: the studio's Bullet drew a made-up target; it now says where the real one is made
    assert!(dashboard_form_check("Bullet").unwrap_err().contains("made on the Visuals page"));
    for k in micro_parquet::charts::extended::DASHBOARD_FORMS {
        assert!(dashboard_form_check(k).is_ok(), "{k}");
    }
    let d = dir("refuse");
    let src = write_csv(&d, false);
    let lf = compile_tab_lazy(&src, &[], &d).unwrap();
    let mut c = pareto("deposits");
    c.val_col = "Gone".into();
    let e = compute_extended(lf.clone(), &c).unwrap_err().to_string();
    assert!(e.contains("'Gone'") && e.contains("not in the table"), "{e}");
    let mut c = pareto("deposits");
    c.kind = "Combo".into();
    let e = compute_extended(lf, &c).unwrap_err().to_string();
    assert!(e.contains("needs a second value column"), "{e}");
}

#[test]
fn r3_a_chart_without_its_tab_is_refused_and_new_ones_round_trip() {
    let old = r#"{"id":"ext_chart_1","title":"Pareto","kind":"Pareto","cat_col":"Region","val_col":"Revenue","val2_col":"","top_n":5}"#;
    assert!(serde_json::from_str::<SavedExtendedChart>(old).is_err(), "one file format (v6 F1): a missing field is never filled in");
    let item = micro_parquet::dashboard::DashItem { id: "i1".into(), kind: DashItemKind::Extended(pareto("t1")), ..Default::default() };
    let back: micro_parquet::dashboard::DashItem = serde_json::from_str(&serde_json::to_string(&item).unwrap()).unwrap();
    assert_eq!(back, item);
    let t = DashItemKind::TableChart(Box::new(TableChartSpec { tab: "t1".into(), chart: micro_parquet::charts::spec::ChartSpec { kind: ChartKind::Donut, category: "Branch".into(), value: Some("Balance".into()), ..Default::default() } }));
    let back: DashItemKind = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    assert_eq!(back, t);
}

#[test]
fn r3_the_dashboard_pdf_draws_the_charts() {
    let d = dir("pdf");
    let src = write_csv(&d, false);
    let plan = explore_lazy(compile_tab_lazy(&src, &[], &d).unwrap(), "deposits").unwrap();
    let mut pages = micro_parquet::explore::explore_plan_to_dashboard_pages(&plan, "deposits");
    assert_eq!(pages.len(), 2, "a summary page and a charts page");
    // the charts page with two extended charts added, as "Add to dashboard" puts them: the two free cells of the 3 × 2 grid
    let mut page = pages.remove(1);
    assert_eq!(page.items.len(), 4);
    for (n, kind) in ["Pareto", "Funnel"].into_iter().enumerate() {
        let mut c = pareto("deposits");
        c.kind = kind.into();
        page.items.push(micro_parquet::dashboard::DashItem { id: format!("x{n}"), kind: DashItemKind::Extended(c), ..Default::default() });
    }
    let rects = micro_parquet::dashboard::item_rects(&page).unwrap();
    let mut items = Vec::new();
    for (item, rect) in page.items.iter().zip(rects) {
        let source = match &item.kind {
            DashItemKind::TableChart(t) => ItemSource::Chart { base: src.clone(), steps: Vec::new(), spec: t.chart.clone() },
            DashItemKind::Extended(c) => ItemSource::Extended { base: src.clone(), steps: Vec::new(), chart: c.clone() },
            other => panic!("not a chart: {other:?}"),
        };
        items.push(PdfDashItem { id: item.id.clone(), title: item.id.clone(), rect, data: run(source, Vec::new(), &d), scale: (1.0, 2, String::new()), kpi: None });
    }
    let n = items.len();
    let plan = DashPdfPlan { title: "R3".into(), pages: vec![PdfDashPage { title: "Charts".into(), page_h: page.height(), items, background: None, footer: String::new() }] };
    let out = d.join("r3.pdf");
    let rep = export_dashboard_pdf(&plan, &out).unwrap();
    assert_eq!(rep.placed.len(), n);
    // a chart too small for its cell would print its message instead, and the report would name it
    assert!(rep.cut.is_empty(), "{:?}", rep.cut);
    assert!(std::fs::read(&out).unwrap().starts_with(b"%PDF-"));
}

#[test]
fn r3_a_chart_too_small_for_its_cell_is_named_in_the_pdf_report() {
    let d = dir("pdfsmall");
    let src = write_csv(&d, false);
    let plan = explore_lazy(compile_tab_lazy(&src, &[], &d).unwrap(), "deposits").unwrap();
    let page = micro_parquet::explore::explore_plan_to_dashboard_pages(&plan, "deposits").remove(1);
    let DashItemKind::TableChart(t) = &page.items[0].kind else { panic!() };
    let data = run(ItemSource::Chart { base: src.clone(), steps: Vec::new(), spec: t.chart.clone() }, Vec::new(), &d);
    let item = PdfDashItem { id: "c".into(), title: "Tiny".into(), rect: DashRect { x: 0.0, y: 0.0, w: 120.0, h: 60.0 }, data, scale: (1.0, 2, String::new()), kpi: None };
    let plan = DashPdfPlan { title: "R3".into(), pages: vec![PdfDashPage { title: "P".into(), page_h: 625.0, items: vec![item], background: None, footer: String::new() }] };
    let rep = export_dashboard_pdf(&plan, &d.join("small.pdf")).unwrap();
    assert!(rep.cut.iter().any(|c| c.starts_with("The chart 'Tiny' is not drawn on page 1")), "{:?}", rep.cut);
}
