//! R15: extended charts in the exports, and the studio's numbers from Polars (no copy of the table).
//!
//! Every form the dashboard can draw (Combo, Funnel, Radar, Pareto, Slope) goes through the PDF, the PowerPoint file, the HTML page and
//! an Excel workbook, and each shows the numbers the app shows. The forms that would need made-up numbers are refused in every format
//! with the same reason.

use micro_parquet::charts::extended::{compute_extended, dashboard_form_check, ExtendedData, DASHBOARD_FORMS};
use micro_parquet::dash_export::{export_pdf, export_pptx, prepare_html, ExportItemSrc, ExportPageSrc, ExportSrc};
use micro_parquet::dashboard::{DashRect, ItemData, ItemRequest, ItemSource};
use micro_parquet::engine::compile_tab_lazy;
use micro_parquet::kpi::KpiUnit;
use micro_parquet::models::TabSource;
use micro_parquet::project::SavedExtendedChart;
use polars::prelude::*;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

const BRANCHES: [&str; 6] = ["Dhaka", "Chattogram", "Sylhet", "Khulna", "Rajshahi", "Barishal"];

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_r15_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The forms with a native chart in Excel and PowerPoint over one category; the others are in `v6_t6_real_inputs.rs`.
const PAIR_FORMS: [&str; 5] = ["Combo", "Funnel", "Radar", "Pareto", "Slope"];

/// 600 rows over six branches, plus three rows the chart must leave out and count (a blank branch, a blank balance).
fn write_csv(d: &Path) -> TabSource {
    let mut s = String::from("Branch,Balance,Revenue\n");
    for i in 0..600usize {
        s.push_str(&format!("{},{},{}\n", BRANCHES[i % 6], (i * 37 % 1000) as f64 + 0.5, (i * 11 % 300) as f64 + 1.25));
    }
    s.push_str(",10,10\nDhaka,,5\n  ,7,7\n");
    let p = d.join("branches.csv");
    std::fs::write(&p, s).unwrap();
    let config = micro_parquet::engine::auto_detect_smart_schema(&p).unwrap();
    TabSource::SingleFile { path: p, is_parquet: false, config }
}

fn truth(src: &TabSource, d: &Path) -> (HashMap<String, f64>, HashMap<String, f64>) {
    let df = compile_tab_lazy(src, &[], d).unwrap().collect().unwrap();
    let g = df
        .lazy()
        .filter(col("Branch").is_not_null().and(col("Branch").str().strip_chars(lit(" ")).neq(lit(""))).and(col("Balance").is_not_null()))
        .group_by([col("Branch")])
        .agg([col("Balance").sum().alias("b"), col("Revenue").sum().alias("r")])
        .collect()
        .unwrap();
    let (mut b, mut r) = (HashMap::new(), HashMap::new());
    for i in 0..g.height() {
        let k = g.column("Branch").unwrap().str().unwrap().get(i).unwrap().to_string();
        b.insert(k.clone(), g.column("b").unwrap().f64().unwrap().get(i).unwrap());
        r.insert(k, g.column("r").unwrap().f64().unwrap().get(i).unwrap());
    }
    (b, r)
}

fn chart(kind: &str) -> SavedExtendedChart {
    SavedExtendedChart { id: "ext_chart_1".into(), title: format!("{kind} of Balance"), kind: kind.into(), cat_col: "Branch".into(), val_col: "Balance".into(), val2_col: "Revenue".into(), tab: "branches".into(), ..Default::default() }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * b.abs().max(1.0)
}

fn zip_text(path: &Path, name: &str) -> String {
    let z = std::fs::read(path).unwrap();
    let mut a = ::zip::read::ZipArchive::new(std::io::Cursor::new(z)).unwrap();
    let mut s = String::new();
    a.by_name(name).unwrap_or_else(|_| panic!("{name} is in {}", path.display())).read_to_string(&mut s).unwrap();
    s
}

fn zip_has(path: &Path, name: &str) -> bool {
    let z = std::fs::read(path).unwrap();
    let mut a = ::zip::read::ZipArchive::new(std::io::Cursor::new(z)).unwrap();
    let found = a.by_name(name).is_ok();
    found
}

#[test]
fn r15_the_studios_numbers_come_from_polars_over_every_row_and_count_what_was_left_out() {
    let d = dir("pairs");
    let src = write_csv(&d);
    let (balance, revenue) = truth(&src, &d);
    let lf = compile_tab_lazy(&src, &[], &d).unwrap();
    let e = compute_extended(lf, &chart("Combo")).unwrap();
    assert_eq!(e.rows, 603, "every row was read");
    let p = e.pairs;
    assert_eq!(p.blank_count, 3, "a blank branch, a blank balance and a branch of spaces are left out and counted");
    assert_eq!(p.cats.len(), 6);
    for ((k, v1), v2) in p.cats.iter().zip(&p.v1).zip(&p.v2) {
        assert!(close(*v1, balance[k]), "{k} balance {v1} vs {}", balance[k]);
        assert!(close(*v2, revenue[k]), "{k} revenue {v2}");
    }
    // top N folds the tail into "Other" without losing a rupee
    let lf = compile_tab_lazy(&src, &[], &d).unwrap();
    let t = compute_extended(lf, &SavedExtendedChart { top_n: Some(3), ..chart("Combo") }).unwrap().pairs;
    assert_eq!(t.cats.len(), 4);
    assert_eq!(t.other_count, 3);
    assert!(close(t.v1.iter().sum(), balance.values().sum()));
    // a text column as the value is refused, a missing one is not guessed
    let lf = compile_tab_lazy(&src, &[], &d).unwrap();
    let e = compute_extended(lf, &SavedExtendedChart { val_col: "Branch".into(), ..chart("Pareto") }).unwrap_err().to_string();
    assert!(e.contains("not a number"), "{e}");
}

fn data_of(src: &TabSource, d: &Path, c: &SavedExtendedChart) -> ExtendedData {
    let req = ItemRequest { item_id: "i".into(), source: ItemSource::Extended { base: src.clone(), steps: Vec::new(), chart: c.clone() }, picks: Vec::new(), drill: Vec::new(), temp_dir: d.to_path_buf() };
    match micro_parquet::dashboard::compute_item(&req).unwrap_or_else(|e| panic!("{e:#}")) {
        ItemData::Extended(e) => *e,
        _ => panic!("not an extended chart"),
    }
}

#[test]
fn r15_every_extended_form_goes_into_the_pdf_the_powerpoint_file_the_html_page_and_an_excel_workbook() {
    let d = dir("gallery");
    let src = write_csv(&d);
    let (balance, _) = truth(&src, &d);
    let total: f64 = balance.values().sum();
    let mut items = Vec::new();
    for (n, kind) in PAIR_FORMS.iter().enumerate() {
        let c = chart(kind);
        items.push(ExportItemSrc {
            id: format!("x{n}"),
            title: c.title.clone(),
            source: ItemSource::Extended { base: src.clone(), steps: Vec::new(), chart: c },
            data_tab: None,
            scale: (1.0, 2, String::new()),
            kpi: None,
            rect: DashRect { x: 20.0 + (n % 2) as f64 * 480.0, y: 20.0 + (n / 2) as f64 * 320.0, w: 460.0, h: 300.0 },
            picks: Vec::new(),
            drill: Vec::new(),
        });
    }
    let export = ExportSrc { title: "R15".into(), pages: vec![ExportPageSrc { id: "p1".into(), title: "Charts".into(), page_h: 1000.0, items, filters: Vec::new(), values: Vec::new(), filter_text: Vec::new(), fixed: Vec::new(), background: None }], kpi_unit: KpiUnit::Absolute, temp_dir: d.clone() };

    // PDF: every chart is drawn, none is cut
    let pdf = d.join("r15.pdf");
    let (_, rep) = export_pdf(&export, &pdf).unwrap();
    assert_eq!(rep.placed.len(), 5);
    assert!(rep.cut.is_empty(), "{:?}", rep.cut);
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF-"));

    // PowerPoint: one native chart per slide, of the right kind, with the app's numbers
    let pptx = d.join("r15.pptx");
    export_pptx(&export, false, &pptx).unwrap();
    for (n, kind) in PAIR_FORMS.iter().enumerate() {
        let xml = zip_text(&pptx, &format!("ppt/charts/chart{}.xml", n + 1));
        let want: &[&str] = match *kind {
            "Combo" => &["<c:barChart>", "<c:lineChart>", "<c:axId val=\"113\"/>"],
            "Funnel" => &["<c:barDir val=\"bar\"/>"],
            "Radar" => &["<c:radarChart>"],
            "Pareto" => &["<c:barChart>", "<c:lineChart>", "Running share %"],
            _ => &["<c:lineChart>", "<c:ptCount val=\"2\"/>"],
        };
        for w in want {
            assert!(xml.contains(w), "{kind}: {w} in {xml}");
        }
        for b in BRANCHES {
            assert!(xml.contains(b), "{kind}: {b}");
        }
        // the first series holds the app's numbers: its values add up to the table's total (a slope's two columns, so skip it)
        if *kind != "Slope" {
            let first = xml.split("<c:ser>").nth(1).unwrap();
            let vals: f64 = first.split("<c:numCache>").nth(1).unwrap().split("</c:numCache>").next().unwrap().split("<c:v>").skip(1).map(|s| s.split("</c:v>").next().unwrap().parse::<f64>().unwrap()).sum();
            assert!(close(vals, total), "{kind}: {vals} vs {total}");
        }
    }

    // HTML: a picture of each chart, in the light and the dark look, not a note that it is missing
    let html = prepare_html(&export).unwrap().html;
    if std::env::var("R15_WRITE_SHOTS").is_ok() {
        let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/r15-shots");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("dashboard.html"), &html).unwrap();
    }
    assert!(!html.contains("not in this file yet"), "no chart is left out of the page");
    assert_eq!(html.matches("<svg xmlns").count(), 10, "five charts, light and dark");
    for b in BRANCHES {
        assert!(html.contains(b), "{b} is drawn in the pictures");
    }
    assert!(html.contains("role=\\\"img\\\""), "each picture has its description");

    // Excel: a table and a native chart of the right kind
    for kind in PAIR_FORMS {
        let c = chart(kind);
        let e = data_of(&src, &d, &c);
        let path = d.join(format!("{kind}.xlsx"));
        let info = micro_parquet::charts::xlsx::write_extended_xlsx(&path, &e).unwrap();
        assert_eq!(info.charts, 1);
        assert!(zip_has(&path, "xl/charts/chart1.xml"), "{kind}");
        let chart_xml = zip_text(&path, "xl/charts/chart1.xml");
        let want = match kind {
            "Radar" => "<c:radarChart>",
            "Funnel" => "<c:barDir val=\"bar\"/>",
            "Slope" => "<c:lineChart>",
            _ => "<c:barChart>",
        };
        assert!(chart_xml.contains(want), "{kind}: {want}");
        if kind == "Combo" || kind == "Pareto" {
            assert!(chart_xml.contains("<c:lineChart>"), "{kind}: the line");
        }
        let sheet = zip_text(&path, "xl/worksheets/sheet1.xml");
        let sum: f64 = sheet.split("<c r=\"B").filter(|c| !c.split('>').next().unwrap_or("").contains("t=\"s\"")).filter_map(|c| c.split("<v>").nth(1).and_then(|v| v.split("</v>").next()).and_then(|v| v.parse::<f64>().ok())).sum();
        assert!(sum > 0.0 && (kind == "Slope" || kind == "Radar" || kind == "Combo" || kind == "Funnel" || kind == "Pareto"), "{kind}");
        if kind != "Slope" {
            assert!(close(sum, total), "{kind}: sheet adds up to {sum}, table {total}");
        }
    }
}

#[test]
fn r15_a_chart_with_a_column_to_pick_and_the_map_are_refused_in_every_format_with_the_reason() {
    let d = dir("refuse");
    let src = write_csv(&d);
    // the columns of these forms are not picked: nothing is made up for them
    for k in ["Gauge", "Small Multiples", "Sunburst", "Calendar", "Candlestick", "Gantt"] {
        assert!(DASHBOARD_FORMS.contains(&k));
        let e = compute_extended(compile_tab_lazy(&src, &[], &d).unwrap(), &chart(k)).unwrap_err().to_string();
        assert!(e.contains("needs a"), "{k}: {e}");
    }
    let why = dashboard_form_check("Choropleth Map").unwrap_err();
    let mut map = data_of(&src, &d, &chart("Combo"));
    map.chart.kind = "Choropleth Map".into();
    let err = micro_parquet::charts::xlsx::write_extended_xlsx(&d.join("no.xlsx"), &map).unwrap_err().to_string();
    assert!(err.contains(&why), "{err}");
    assert!(!d.join("no.xlsx").exists());
}
