//! R13: the Report studio's PDF. A table block on a data tab prints every row (10,000 here), paginated with the header on
//! every page, each value in its column's number format as the grid shows it; a pivot table prints the dashboard engine's
//! numbers; a chart prints with the app's chart layout; the header carries the logo, the title and the as-of date read from
//! the data, the footer its words and "Page n of N".

use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p8::pump_until;
use micro_parquet::dashboard::ItemData;
use micro_parquet::models::{ColumnFormatSpec, MetricFormatType, PivotAgg, PivotSpec, PivotValue, TransformStep};
use micro_parquet::report_studio::{paginate_report, DesignBlockKind, PlacedElement, ReportBlock, ReportDesign};
use micro_parquet::shell6::Panel6;
use polars::prelude::{DataFrame, DataType, NamedFrom, Series};

const ROWS: usize = 10_000;
const BRANCHES: [&str; 4] = ["Dhaka", "Chattogram", "Sylhet", "Khulna"];

/// 10,000 loans: Account, Branch, Balance, Rate, Process Date, Region, Revenue (both editions' chart columns are there). The first half is on 30 Sep 2026 and the second half on
/// 31 Oct 2026, so the last date is only in rows the grid's first page never holds.
fn loans() -> DataFrame {
    let sep = chrono::NaiveDate::from_ymd_opt(2026, 9, 30).expect("date");
    let oct = chrono::NaiveDate::from_ymd_opt(2026, 10, 31).expect("date");
    let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).expect("date");
    let days: Vec<i32> = (0..ROWS).map(|i| ((if i < ROWS / 2 { sep } else { oct }) - epoch).num_days() as i32).collect();
    let date = Series::new("Process Date".into(), days).cast(&DataType::Date).expect("dates");
    DataFrame::new(vec![
        Series::new("Account".into(), (0..ROWS).map(|i| format!("AC{i:06}")).collect::<Vec<_>>()).into(),
        Series::new("Branch".into(), (0..ROWS).map(|i| BRANCHES[i % 4]).collect::<Vec<_>>()).into(),
        Series::new("Balance".into(), (0..ROWS).map(|i| ((i * 7_919) % 100_000) as f64 * 1_000.0 + 0.5).collect::<Vec<f64>>()).into(),
        Series::new("Rate".into(), (0..ROWS).map(|i| 4.0 + ((i * 37) % 900) as f64 / 100.0).collect::<Vec<f64>>()).into(),
        date,
        Series::new("Region".into(), (0..ROWS).map(|i| if i % 4 < 2 { "North" } else { "South" }).collect::<Vec<_>>()).into(),
        Series::new("Revenue".into(), (0..ROWS).map(|i| ((i * 31) % 1_000) as f64).collect::<Vec<f64>>()).into(),
    ])
    .expect("frame")
}

/// A data tab (Balance shown in Crore, 2 decimals), a chart tab and a pivot tab by branch. Returns the three keys.
fn rig(name: &str) -> (Rig, String, String, String) {
    let mut app = crate::ui::tests::test_app(name);
    app.use_shell6_rail = true;
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "loans", loans());
    crate::ui::tests::open_tab(&mut app, src.clone(), vec![]);
    let base_id = app.tabs[0].id;
    app.tabs[0].col_formats.insert("Balance".into(), ColumnFormatSpec { fmt_type: MetricFormatType::BdtCrore, decimals: 2 });
    let chart_id = crate::ui::ds0_harness::add_chart_tab(&mut app, &src, base_id);
    let pv = TransformStep::from_pivot_spec(PivotSpec {
        rows: vec!["Branch".into()],
        values: vec![PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, weight_col: None, time: None, ..Default::default() }],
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

fn ready(r: &Rig) -> bool {
    let items = &r.app.dashboard_ui.items;
    let blocks = &r.app.shell6.report.blocks;
    let engine = blocks.iter().filter(|b| matches!(b.kind, DesignBlockKind::Chart { .. }) || matches!(&b.kind, DesignBlockKind::Table { tab } if r.app.report_data_table_index(tab).is_none())).all(|b| {
        items.get(&crate::app::report_item_id(&b.id)).is_some_and(|v| v.pending.is_none() && (v.data.is_some() || v.error.is_some()))
    });
    let tables = blocks.iter().filter(|b| matches!(&b.kind, DesignBlockKind::Table { tab } if r.app.report_data_table_index(tab).is_some())).all(|b| r.app.report_tables.get(&b.id).is_some_and(|v| v.table.is_some()));
    engine && tables && !r.app.shell6.report_live_loading && r.app.shell6.report_as_of.is_some()
}

#[test]
fn r13_a_10000_row_data_table_prints_every_row_with_the_header_on_each_page_in_the_grids_number_format() {
    let (mut rig, data, _chart, _pivot) = rig("r13_rows");
    let mut d = ReportDesign { title: "Loan listing".into(), data_tab: data.clone(), footer: "Confidential: ALCO only".into(), ..Default::default() };
    d.add(DesignBlockKind::Heading { text: "Every loan".into() }, None);
    d.add(DesignBlockKind::Table { tab: data.clone() }, None);
    rig.app.shell6.report = d;
    rig.app.activate_panel6(Panel6::ReportStudio);
    pump_until(&mut rig, "every row is read", &ready);

    let (doc, live, as_of) = rig.app.report_document().expect("the report's document");
    // the as-of date is the last date over every row, not the grid's first page
    assert_eq!(as_of.as_deref(), Ok("31 Oct 2026"));
    assert_eq!(doc.as_of, "As of 31 Oct 2026");
    assert_eq!(doc.confidentiality.as_deref(), Some("Confidential: ALCO only"));
    assert!(doc.page_numbers);
    let Some(ReportBlock::FlowTable { headers, rows, right, .. }) = doc.blocks.iter().find(|b| matches!(b, ReportBlock::FlowTable { .. })) else { panic!("a table") };
    assert_eq!(rows.len(), ROWS, "every row, not the grid's first page");
    assert_eq!(headers, &vec!["Account", "Branch", "Balance", "Rate", "Process Date", "Region", "Revenue"]);
    assert_eq!(right, &vec![false, false, true, true, false, false, true], "numbers on the right");

    // each value reads as the grid shows it: the grid's own cell function, on the whole table
    let tab = &rig.app.tabs[0];
    let df = loans();
    for i in [0usize, 1, 4_999, 5_000, ROWS - 1] {
        for (c, s) in df.get_columns().iter().enumerate() {
            let want = micro_parquet::models::grid_cell_text(s, i, &tab.col_formats, rig.app.num_format, rig.app.global_decimals).expect("a value");
            assert_eq!(rows[i][c], want, "row {i}, column {}", s.name());
        }
    }
    let bal = df.column("Balance").expect("Balance").f64().expect("f64").get(ROWS - 1).expect("value");
    assert_eq!(rows[ROWS - 1][2], micro_parquet::models::format_metric_value(bal, "Balance", tab.col_formats.get("Balance"), rig.app.num_format, rig.app.global_decimals));
    assert!(rows[ROWS - 1][2].ends_with("Cr"), "the column's Crore format: {}", rows[ROWS - 1][2]);

    // paginated: every row once, in order, the header on every page
    let p = paginate_report(&doc, &live).expect("paginated");
    let slices: Vec<(&Vec<String>, &Vec<Vec<String>>)> = p.pages.iter().flat_map(|pg| &pg.elements).filter_map(|e| match e {
        PlacedElement::TableSlice { headers, rows, .. } => Some((headers, rows)),
        _ => None,
    }).collect();
    assert!(p.pages.len() > 100, "{} pages", p.pages.len());
    assert_eq!(slices.len(), p.pages.len(), "one part of the table on each page");
    assert!(slices.iter().all(|(h, _)| *h == headers), "the header on every page");
    let printed: Vec<&Vec<String>> = slices.iter().flat_map(|(_, r)| r.iter()).collect();
    assert_eq!(printed.len(), ROWS);
    assert!(printed.iter().zip(rows.iter()).all(|(a, b)| *a == b), "in order, each row once");
    assert_eq!(p.repeated_table_headers, p.pages.len() - 1);

    // and the file is written through the app
    let out = rig.app.paths.root_dir.join("listing.pdf");
    let msg = rig.app.export_report_design(&out).expect("exported");
    assert!(msg.starts_with(&format!("Exported {} page(s)", p.pages.len())), "{msg}");
    assert!(std::fs::read(&out).expect("pdf").starts_with(b"%PDF-"));
}

#[test]
fn r13_a_pivot_table_and_a_chart_print_the_engines_numbers_and_the_chart_with_the_apps_layout() {
    let (mut rig, data, chart, pivot) = rig("r13_chart");
    let mut d = ReportDesign { title: "Branch brief".into(), data_tab: data, hide_page_numbers: true, ..Default::default() };
    d.add(DesignBlockKind::Table { tab: pivot }, None);
    d.add(DesignBlockKind::Chart { tab: chart }, None);
    rig.app.shell6.report = d;
    rig.app.activate_panel6(Panel6::ReportStudio);
    pump_until(&mut rig, "the pivot and the chart are worked out", &ready);

    let (doc, live, _) = rig.app.report_document().expect("the report's document");
    assert!(!doc.page_numbers, "Page n of N turned off");
    let blocks = &rig.app.shell6.report.blocks;
    // the table: the same words the screen shows (in the app's unit), numbers right-aligned after the labels
    let view = rig.app.dashboard_ui.items.get(&crate::app::report_item_id(&blocks[0].id)).expect("worked out");
    let Some(ItemData::Table(t)) = &view.data else { panic!("a table: {:?}", view.error) };
    let shown = micro_parquet::report_studio::pivot_table_text(t, micro_parquet::report_studio::item_unit_of(rig.app.num_format));
    let (sh, sr) = (shown.headers, shown.rows);
    let Some(ReportBlock::FlowTable { headers, rows, right, label_cols, .. }) = doc.blocks.first() else { panic!("a table first") };
    assert_eq!((headers, rows), (&sh, &sr), "every number in the PDF is the screen's");
    assert_eq!(*label_cols, t.label_columns);
    assert!(!right[0] && right[1]);
    // the screen's Dhaka total is the Polars sum over every row
    let df = loans();
    let dhaka: f64 = df.column("Branch").expect("b").str().expect("s").into_iter().zip(df.column("Balance").expect("v").f64().expect("f").into_iter()).filter(|(b, _)| *b == Some("Dhaka")).map(|(_, v)| v.unwrap_or(0.0)).sum();
    let at = (0..t.df.height()).find(|&i| t.df.column("Branch").expect("Branch").str().expect("str").get(i) == Some("Dhaka")).expect("Dhaka");
    assert!((t.df.get_columns()[t.label_columns].f64().expect("f64").get(at).expect("v") - dhaka).abs() < 1e-6);

    // the chart: the chart tab's numbers, drawn in the PDF
    let cview = rig.app.dashboard_ui.items.get(&crate::app::report_item_id(&blocks[1].id)).expect("chart");
    let Some(ItemData::Chart(c)) = &cview.data else { panic!("a chart: {:?}", cview.error) };
    let Some(ReportBlock::Chart { chart, .. }) = doc.blocks.get(1) else { panic!("a chart second") };
    assert_eq!(chart, c, "the chart's numbers are the screen's");
    let out = rig.app.paths.root_dir.join("brief.pdf");
    let stats = micro_parquet::report_studio::export_report_pdf(&doc, &live, &out).expect("exported");
    assert_eq!(stats.charts, 1, "the chart is drawn");
    assert!(stats.chart_problems.is_empty(), "{:?}", stats.chart_problems);
    assert!(std::fs::read(&out).expect("pdf").len() > 10_000);
}

#[test]
fn r13_header_settings_save_with_the_report_and_an_old_report_loads_with_them_on() {
    // an R12 report (no header settings in the file) loads with the as-of date and page numbers on, and no logo or footer
    let old: ReportDesign = serde_json::from_str(r#"{"title":"Brief","blocks":[{"id":"b1","kind":{"Heading":{"text":"One"}}}],"next_id":2}"#).expect("an R12 report loads");
    assert!(old.logo.is_none() && old.footer.is_empty() && !old.hide_as_of && !old.hide_page_numbers);
    let doc = old.to_document("Pivotry report", Some("31 Oct 2026"), |_| anyhow::bail!("no data blocks")).expect("doc");
    assert_eq!((doc.as_of.as_str(), doc.page_numbers, doc.confidentiality.clone()), ("As of 31 Oct 2026", true, None));
    // settings round-trip; a logo goes in as a picture and back out as the same picture
    let png = {
        let img = ::image::RgbaImage::from_pixel(40, 20, ::image::Rgba([20, 60, 200, 255]));
        let mut b = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut b), ::image::ImageFormat::Png).expect("png");
        b
    };
    let mut d = old.clone();
    d.logo = Some(micro_parquet::dashboard::ImageSpec::from_bytes("logo.png", &png).expect("logo"));
    d.footer = "Confidential".into();
    d.hide_as_of = true;
    let back: ReportDesign = serde_json::from_str(&serde_json::to_string(&d).expect("json")).expect("loads");
    assert_eq!(back, d);
    let doc = back.to_document("Pivotry report", Some("31 Oct 2026"), |_| anyhow::bail!("no data blocks")).expect("doc");
    assert_eq!(doc.as_of, "", "the as-of date turned off");
    assert_eq!(doc.confidentiality.as_deref(), Some("Confidential"));
    let out = std::env::temp_dir().join("r13_logo_report.pdf");
    let stats = micro_parquet::report_studio::export_report_pdf(&doc, &Default::default(), &out).expect("a PDF with a logo");
    assert_eq!(stats.page_count, 1);
}
