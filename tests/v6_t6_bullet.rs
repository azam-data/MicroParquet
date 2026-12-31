//! v6 T6: a Bullet chart's target is a dark tick on its bar in Excel, PowerPoint, the web pages and the Python script, as in the app,
//! never a second set of bars. `V6T6_WRITE_SHOTS=/dir` keeps the files.

use micro_parquet::charts::bullet;
use micro_parquet::charts::calc::compute;
use micro_parquet::charts::data::ChartData;
use micro_parquet::charts::layout::LayoutOpts;
use micro_parquet::charts::spec::{ChartAgg, ChartSpec, MeasureSpec, StylePreset};
use micro_parquet::charts::visual::{set_type, VisualType};
use micro_parquet::dashboard::{ItemData, ItemSource};
use micro_parquet::tab_source::TabSource;
use micro_parquet::pptx::{build_pptx, footnote, PptxPlan, PptxSlide};
use micro_parquet::report_html::*;
use polars::prelude::*;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

const BARS: [(&str, f64, f64); 4] = [("Dhaka", 420.0, 400.0), ("Khulna", 260.0, 300.0), ("Rangpur", -90.0, -60.0), ("Sylhet", 180.0, 150.0)];

fn data(target: bool) -> ChartData {
    let df = df!("Branch" => BARS.map(|b| b.0), "Balance" => BARS.map(|b| b.1), "Budget" => BARS.map(|b| b.2)).unwrap();
    let mut spec = ChartSpec { category: "Branch".into(), value: Some("Balance".into()), style: Some(StylePreset::default()), ..Default::default() };
    set_type(&mut spec, VisualType::Bullet, None).unwrap();
    if target {
        spec.measures = ["Balance", "Budget"].map(|c| MeasureSpec { column: Some(c.into()), agg: ChartAgg::Sum, ..Default::default() }).to_vec();
    }
    compute(df.lazy(), &spec).unwrap()
}

fn want(d: &ChartData, i: usize) -> f64 {
    BARS.iter().find(|b| b.0 == d.categories[i]).unwrap().2
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * b.abs().max(1.0), "{a} is not {b}");
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_{name}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn keep(name: &str, bytes: &[u8]) {
    if let Ok(d) = std::env::var("V6T6_WRITE_SHOTS") {
        std::fs::write(Path::new(&d).join(name), bytes).unwrap();
    }
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut z = ::zip::read::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap_or_else(|_| panic!("no {name}")).read_to_string(&mut s).unwrap();
    s
}

/// The cached numbers of each series of a chart part.
fn series(xml: &str) -> Vec<Vec<f64>> {
    xml.split("<c:ser>").skip(1).map(|s| s.split("<c:val>").nth(1).unwrap().split("</c:val>").next().unwrap().split("<c:v>").skip(1).filter_map(|v| v.split("</c:v>").next().unwrap().parse().ok()).collect()).collect()
}

#[test]
fn t6_the_targets_are_the_column_or_the_average() {
    let d = data(true);
    let b = bullet::of(&d).expect("a bullet");
    for (i, t) in b.targets.iter().enumerate() {
        close(t.unwrap(), want(&d, i));
    }
    let bars = b.bars(&d);
    assert_eq!((bars.measure_count(), bars.spec.limit_ticks.len()), (1, 4));
    assert_eq!(bars.values, d.values);
    assert_eq!(b.tip(0, Some(want(&d, 0) / 2.0), |v| v.to_string()).lines().last(), Some("50.0% of target"));
    // with no target column every tick is the average, as in the app
    let one = data(false);
    let avg = BARS.iter().map(|b| b.1).sum::<f64>() / 4.0;
    let b = bullet::of(&one).expect("a bullet");
    assert!(b.targets.iter().all(|t| *t == Some(avg)) && b.note(|v| v.to_string()).contains("average"));
    // a plain chart has none
    let mut plain = d.clone();
    plain.spec.bullet = false;
    assert!(bullet::of(&plain).is_none());
}

#[test]
fn t6_excel_and_powerpoint_draw_the_target_as_a_tick_and_not_as_bars() {
    let d = data(true);
    let file = dir("t6_bullet").join("bullet.xlsx");
    let info = micro_parquet::charts::xlsx::write_chart_xlsx(&file, &d, &LayoutOpts::default()).unwrap();
    assert_eq!(info.charts, 1, "one chart, not one for each value");
    let xlsx = std::fs::read(&file).unwrap();
    keep("bullet.xlsx", &xlsx);
    let slide = PptxSlide { title: "Balance against budget".into(), data: ItemData::Chart(Box::new(d.clone())), scale: (1.0, 2, String::new()), kpi: None, footnote: footnote("31 Oct 2026", &[], &[]) };
    let pptx = build_pptx(&PptxPlan { title: "Pack".into(), slides: vec![slide], background: None }).unwrap();
    keep("bullet.pptx", &pptx);
    for (what, xml) in [("Excel", part(&xlsx, "xl/charts/chart1.xml")), ("PowerPoint", part(&pptx, "ppt/charts/chart1.xml"))] {
        let s = series(&xml);
        assert_eq!(s.len(), 2, "{what}: the bars and the targets");
        for i in 0..4 {
            close(s[0][i], d.values[0][i].unwrap());
            close(s[1][i], want(&d, i));
        }
        // the target's bars are not seen; the tick is their error bar, square at its ends, over the bars on the same axis
        let target = xml.split("<c:ser>").nth(2).unwrap();
        assert!(target.contains("noFill") && target.contains("<c:errBars>") && target.contains("cap=\"flat\"") && target.contains("0F172A"), "{what}: {target}");
        assert!(xml.contains("<c:overlap val=\"100\"/>") && xml.matches("<c:valAx>").count() == 1, "{what}");
        assert!(xml.contains("Target tick: Sum of Budget"), "{what}: the axis says what the tick is");
    }
}

#[test]
fn t6_the_web_pages_and_the_python_script_draw_the_target_as_a_tick() {
    let d = data(true);
    let opts = LayoutOpts::default();
    let out = micro_parquet::charts::echarts::chart_pair(&d, &opts).unwrap();
    let ser = out.light["series"].as_array().unwrap();
    assert_eq!(ser.iter().filter(|s| s["type"] == "bar").count(), 1, "no second set of bars");
    let ticks = ser.iter().find(|s| s["name"] == "Target").expect("the ticks");
    for (i, p) in ticks["data"].as_array().unwrap().iter().enumerate() {
        close(p["value"][0].as_f64().unwrap(), want(&d, i));
        assert_eq!(p["value"][1].as_str(), Some(d.categories[i].as_str()));
    }
    assert!(ser[0]["data"][0]["tip"].as_str().unwrap().contains("% of target"));
    assert!(out.table.contains("Budget"), "the table still lists the target");
    assert!(out.light["graphic"].to_string().contains("Target tick"));
    keep("bullet.html", micro_parquet::charts::echarts::chart_html(&d, &opts).unwrap().as_bytes());

    let py = micro_parquet::charts::python::chart_to_python(&d, &opts).unwrap();
    assert_eq!(py.matches("# target of ").count(), 4);
    assert!(py.contains("Target tick") && !py.contains("axes[1]"), "{py}");
    keep("bullet.py", py.as_bytes());

    // the dashboard's page
    let dd = dir("t6_page");
    let item = ReportItem { id: "k".into(), title: "Balance".into(), source: ItemSource::Chart { spec: d.spec.clone(), base: TabSource::SingleFile { path: PathBuf::new(), is_parquet: true, config: Default::default() }, steps: vec![] }, data_tab: Some("t1".into()), scale: (1.0, 2, String::new()) };
    let plan = ReportPlan { title: "P".into(), pages: vec![ReportPage { fixed: vec![], id: "p1".into(), title: "P".into(), filters: vec![], values: vec![], items: vec![item] }], template_bytes: 0, temp_dir: dd };
    let answers = vec![PageAnswers { page_id: "p1".into(), items: vec![ItemAnswers { item_id: "k".into(), filters: vec![], answers: vec![Answer { picks: vec![], path: vec![], data: ItemData::Chart(Box::new(d.clone())) }], numbers: 8, linked: Err("alone".into()), cross: vec![] }] }];
    let json = answers_json(&plan, &answers);
    let all: serde_json::Value = serde_json::from_str(&json).unwrap();
    let a = &all["pages"][0]["items"][0]["answers"][0];
    for i in 0..4 {
        close(a["tk"]["v"][i].as_f64().unwrap(), want(&d, i));
    }
    assert!(a["n"].to_string().contains("Target tick"));
    let looks = vec![PageLook { page_h: 625.0, rects: vec![[0.0, 0.0, 600.0, 400.0]], background: None }];
    keep("page.html", render_page(&plan, &json, &looks).unwrap().as_bytes());
}
