//! The final check before the first release (24 Dec 2026): what a banker reads off each export and each page, on small tables worked
//! out by hand. The whole path through the app is `src/ui/v6_walk_tests.rs`.

use micro_parquet::charts::calc::compute;
use micro_parquet::charts::data::ChartData;
use micro_parquet::charts::layout::LayoutOpts;
use micro_parquet::charts::spec::{ChartAgg, ChartSpec, MeasureSpec, StylePreset};
use micro_parquet::charts::visual::{set_type, VisualType};
use micro_parquet::dashboard::ItemData;
use micro_parquet::formula_measures::{gives_a_rate, parse_formula};
use micro_parquet::pptx::{build_pptx, footnote, PptxPlan, PptxSlide};
use micro_parquet::treat_as::{read_from_sample, Roles, TreatAs};
use polars::prelude::*;
use std::io::{Cursor, Read};

/// Balance by region as bars and the balance-weighted rate as the line: 8.00% for Dhaka, 6.00% for Khulna.
fn combo() -> ChartData {
    let df = df!("Region" => ["Dhaka", "Dhaka", "Khulna"], "Balance" => [100.0, 300.0, 200.0], "Rate_Pct" => [5.0, 9.0, 6.0]).unwrap();
    let mut spec = ChartSpec { category: "Region".into(), style: Some(StylePreset::default()), ..Default::default() };
    spec.measures = vec![
        MeasureSpec { column: Some("Balance".into()), agg: ChartAgg::Sum, ..Default::default() },
        MeasureSpec { column: Some("Rate_Pct".into()), agg: ChartAgg::WeightedAvg, weight: Some("Balance".into()), pct: true, ..Default::default() },
    ];
    set_type(&mut spec, VisualType::Combo, None).unwrap();
    compute(df.lazy(), &spec).unwrap()
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut z = ::zip::read::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap_or_else(|_| panic!("no {name}")).read_to_string(&mut s).unwrap();
    s
}

#[test]
fn a_combo_is_one_chart_of_bars_and_a_line_on_its_own_axis_in_excel_and_powerpoint() {
    let d = combo();
    let dir = std::env::temp_dir().join(format!("mp_final_check_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("combo.xlsx");
    let info = micro_parquet::charts::xlsx::write_chart_xlsx(&file, &d, &LayoutOpts::default()).unwrap();
    assert_eq!(info.charts, 1, "one chart, not one for each value");
    let xlsx = std::fs::read(&file).unwrap();
    let slide = PptxSlide { title: "Balance and rate".into(), data: ItemData::Chart(Box::new(d)), scale: (1.0, 2, String::new()), kpi: None, footnote: footnote("31 Oct 2026", &[], &[]) };
    let pptx = build_pptx(&PptxPlan { title: "Pack".into(), slides: vec![slide], background: None }).unwrap();
    for (what, xml) in [("Excel", part(&xlsx, "xl/charts/chart1.xml")), ("PowerPoint", part(&pptx, "ppt/charts/chart1.xml"))] {
        assert_eq!((xml.matches("<c:barChart>").count(), xml.matches("<c:lineChart>").count(), xml.matches("<c:valAx>").count()), (1, 1, 2), "{what}");
        let line = xml.split("<c:lineChart>").nth(1).unwrap();
        for v in ["8", "6"] {
            assert!(line.contains(&format!("<c:v>{v}</c:v>")), "{what}: the line holds the weighted rate {v}: {line}");
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_excel_sheet_of_a_combo_card_has_both_numbers() {
    use micro_parquet::dash_excel::{tile_rows, Cell};
    let rows = tile_rows(&ItemData::Chart(Box::new(combo()))).unwrap().expect("a sheet");
    let dhaka = rows.iter().find(|r| r[0] == Cell::Text("Dhaka".into())).expect("Dhaka");
    assert_eq!(dhaka[1..], [Cell::Num(400.0), Cell::Num(8.0)], "{rows:?}");
    assert_eq!(rows[0].len(), 3, "a heading for each column: {:?}", rows[0]);
}

#[test]
fn cost_of_funds_is_read_as_a_rate_only_when_its_numbers_are_percents() {
    let s = |name: &str, v: &[&str]| read_from_sample(&Series::new(name.into(), v));
    assert_eq!(s("Cost_Of_Funds", &["6.5", "7.25%", ""]), Some(TreatAs::Rate));
    assert_eq!(s("Cost_Of_Funds", &["125000", "98000"]), None, "an amount stays an amount");
    assert_eq!(s("Balance", &["6.5"]), None);
    assert_eq!(s("Cost_Of_Funds", &[""]), None, "nothing to read");
}

#[test]
fn a_measure_of_a_rate_is_a_percent_and_a_measure_of_money_is_not() {
    let roles = Roles::default();
    let rate = |f: &str| gives_a_rate(&parse_formula(f).unwrap(), &|c| roles.is_rate(c));
    assert!(rate("WAVG(Rate_Pct, Balance)") && rate("AVG(Rate_Pct)"));
    assert!(!rate("SUM(Balance)") && !rate("COUNT(Rate_Pct)"));
}

#[test]
fn auto_explore_never_adds_up_a_column_marked_as_a_rate() {
    let df = df!("Branch" => ["A", "B", "A", "B"], "Balance" => [100.0, 200.0, 300.0, 400.0], "Cost_Of_Funds" => [6.0, 7.0, 6.5, 7.5]).unwrap();
    let titles = |roles: &Roles| micro_parquet::explore::explore_lazy_as(df.clone().lazy(), "deposits", roles).unwrap().tiles.into_iter().map(|t| t.title).collect::<Vec<_>>();
    let marked = titles(&Roles::from_pairs([("Cost_Of_Funds".to_string(), TreatAs::Rate)]));
    assert!(!marked.iter().any(|t| t == "Total Cost_Of_Funds"), "{marked:?}");
}

/// Two month-ends of one branch: 100 in October, 120 in November.
fn two_month_ends(dir: &std::path::Path) -> (DataFrame, micro_parquet::models::TabSource) {
    let mut df = df!("Branch" => ["BR-01", "BR-01"], "As_Of_Date" => ["2026-10-31", "2026-11-30"], "Balance" => [100.0, 120.0]).unwrap();
    df = df.lazy().with_column(col("As_Of_Date").str().to_date(StrptimeOptions::default())).collect().unwrap();
    let path = dir.join("two_month_ends.parquet");
    ParquetWriter::new(std::fs::File::create(&path).unwrap()).finish(&mut df).unwrap();
    (df, micro_parquet::models::TabSource::SingleFile { path, is_parquet: true, config: Default::default() })
}

#[test]
fn a_balance_is_read_on_the_last_date_in_the_chart_studio_the_chart_book_and_a_pack() {
    use micro_parquet::jobs::JobCtx;
    use micro_parquet::tab_jobs::{chart_book_job, compute_chart_job, ChartBookRequest, ChartRequest};
    let dir = std::env::temp_dir().join(format!("mp_final_closing_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (df, source) = two_month_ends(&dir);
    let spec = ChartSpec { category: "Branch".into(), value: Some("Balance".into()), agg: ChartAgg::Sum, ..Default::default() };
    let studio = compute_chart_job(ChartRequest { tab_id: 1, token: 1, source: source.clone(), steps: vec![], spec: spec.clone(), temp_dir: dir.clone() }, &JobCtx::inert()).unwrap().data.unwrap();
    assert_eq!(studio.values, vec![vec![Some(120.0)]], "never 220");
    assert!(studio.notes.iter().any(|n| n.contains("closing balance on 30 Nov 2026")), "{:?}", studio.notes);

    let path = dir.join("book.html");
    let charts = vec![("By branch".to_string(), spec.clone(), LayoutOpts::default())];
    chart_book_job(ChartBookRequest { source, steps: vec![], temp_dir: dir.clone(), charts, snapshots: vec![], title: "Book".into(), date: "30 Nov 2026".into(), path: path.clone() }, &JobCtx::inert()).unwrap();
    let html = std::fs::read_to_string(&path).unwrap();
    assert!(html.contains("120") && !html.contains("220.0"), "the book has the closing balance");

    let marked = micro_parquet::charts::closing::mark_as(spec, &df.clone().lazy(), &Roles::default()).unwrap();
    assert_eq!(compute(df.lazy(), &marked).unwrap().values, vec![vec![Some(120.0)]], "a pack's saved chart is read the same way");
    let _ = std::fs::remove_dir_all(&dir);
}
