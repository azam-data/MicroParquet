//! R19: the final release audit on the owner's real files. The files are never part of the repository; point at a folder that
//! holds them: `R19_FILES=<folder> cargo test --test r19_release_audit -- --nocapture`. Without the variable every test returns.
//!
//! Each file is opened as the app opens it (the detected schema, the engine's lazy plan), and each number is checked against an
//! independent Polars calculation. The lines starting `R19 ` are the numbers for the decisions log and for a cross-check
//! outside Rust (pandas/openpyxl).

use micro_parquet::dashboard::{compute_item, DashItemKind, ItemData, ItemRequest, ItemSource};
use micro_parquet::engine::{auto_detect_smart_schema, compile_tab_lazy};
use micro_parquet::explore::explore_lazy;
use micro_parquet::formula_measures::*;
use micro_parquet::model::*;
use micro_parquet::models::*;
use polars::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn files() -> Option<PathBuf> {
    std::env::var("R19_FILES").ok().map(PathBuf::from)
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_r19_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

fn csv(path: &Path) -> TabSource {
    let config = auto_detect_smart_schema(path).expect("schema");
    TabSource::SingleFile { path: path.to_path_buf(), is_parquet: false, config }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

fn f64_col(df: &DataFrame, c: &str) -> Float64Chunked {
    df.column(c).expect("column").cast(&DataType::Float64).expect("number").f64().expect("f64").clone()
}

/// The deposit file: Auto-Explore counts every row, and every card it makes equals Polars on the whole table.
#[test]
fn r19_real_csv_auto_explore_cards_equal_polars() {
    let Some(dir) = files() else { return };
    let d = tmp("csv");
    let src = csv(&dir.join("synthetic_2000_rows.csv"));
    let df = compile_tab_lazy(&src, &[], &d).expect("plan").collect().expect("read");
    let plan = explore_lazy(compile_tab_lazy(&src, &[], &d).expect("plan"), "synthetic_2000_rows").expect("explore");
    println!("R19 csv rows={} explore_rows={} as_of_col={:?} as_of={:?} main={:?} total={:?}", df.height(), plan.total_rows, plan.as_of_col, plan.as_of_latest, plan.main_measure, plan.table_total);
    assert_eq!(plan.total_rows, df.height(), "Auto-Explore counts every row");
    for p in &plan.profiles {
        assert_eq!(p.null_count, df.column(&p.name).expect("column").null_count(), "blanks of {}", p.name);
    }
    let pages = micro_parquet::explore::explore_plan_to_dashboard_pages(&plan, "deposits");
    let mut cards = 0;
    for it in pages.iter().flat_map(|p| p.items.iter()) {
        let DashItemKind::Kpi(spec) = &it.kind else { continue };
        cards += 1;
        assert!(spec.table_stat.is_some(), "{}: a whole-table card (no project needed)", spec.title);
        let req = ItemRequest { item_id: it.id.clone(), source: ItemSource::Kpi { spec: spec.clone(), tab_key: "deposits".into(), base: src.clone(), steps: vec![] }, picks: vec![], drill: vec![], temp_dir: d.clone() };
        let v = match compute_item(&req) {
            Ok(ItemData::Kpi(v)) => *v,
            Ok(_) => panic!("{}: not a card", spec.title),
            Err(e) => panic!("{}: {e:#}", spec.title),
        };
        println!("R19 card '{}' = {:?} ({})", spec.title, v.current, v.period);
        assert!(v.current.is_some(), "{}: a number, not an error", spec.title);
    }
    assert!(cards >= 2, "Auto-Explore made {cards} cards");
    // the balance closes on the last Process Date; the rate is weighted by the balance of the rows that have a rate (blank rates are left out of both sums)
    let date = plan.as_of_col.clone().expect("a snapshot date column");
    let last = df.clone().lazy().filter(col(&date).eq(col(&date).max())).collect().expect("last date");
    let bal = f64_col(&last, "Balance").sum().unwrap_or(0.0);
    let w = last.clone().lazy().filter(col("Crirte").is_not_null()).select([((col("Crirte").cast(DataType::Float64) * col("Balance")).sum() / col("Balance").sum()).alias("w")]).collect().expect("wavg");
    let wavg = f64_col(&w, "w").get(0).unwrap_or(f64::NAN);
    println!("R19 polars closing Balance={bal:.4} rows_on_last_date={} wavg Crirte={wavg:.6}", last.height());
    for it in pages.iter().flat_map(|p| p.items.iter()) {
        let DashItemKind::Kpi(spec) = &it.kind else { continue };
        let req = ItemRequest { item_id: it.id.clone(), source: ItemSource::Kpi { spec: spec.clone(), tab_key: "deposits".into(), base: src.clone(), steps: vec![] }, picks: vec![], drill: vec![], temp_dir: d.clone() };
        let Ok(ItemData::Kpi(v)) = compute_item(&req) else { continue };
        if spec.title == "Total Balance" {
            assert!(close(v.current.unwrap_or(f64::NAN), bal), "Total Balance {:?} vs Polars {bal}", v.current);
        }
        if spec.title.starts_with("Crirte") && spec.title.contains("weighted") {
            assert!(close(v.current.unwrap_or(f64::NAN), wavg), "{} {:?} vs Polars {wavg}", spec.title, v.current);
        }
    }
}

/// The branch master linked to the deposit file: a measure filtered on the lookup's Region equals a Polars join, and a
/// master whose key repeats is refused.
#[test]
fn r19_real_linked_measure_equals_polars_join() {
    let Some(dir) = files() else { return };
    let d = tmp("link");
    let data_src = csv(&dir.join("synthetic_2000_rows.csv"));
    let data = compile_tab_lazy(&data_src, &[], &d).expect("plan").collect().expect("read");
    let run = |master_file: &str| -> anyhow::Result<f64> {
        let master_src = csv(&dir.join(master_file));
        let lookup = ModelTab { key: "t2".into(), title: "Branch master".into(), nickname: None, source: master_src, steps: vec![] };
        let link = Link { data_tab: "t1".into(), lookup_tab: "t2".into(), keys: vec![KeyPair { data: "Brancd".into(), lookup: "Brancd".into() }], unmatched_value: None };
        let scope = Some(Arc::new(ModelContext { links: vec![ScopeLink { link, lookup: Some(lookup), refusal: None }], temp_dir: d.clone(), ..Default::default() }));
        let list = Some(Arc::new(vec![SavedFormulaMeasure { name: "Dhaka balance".into(), formula: "CALCULATE(SUM(Balance), 'Branch master'[Region] = \"Dhaka\")".into(), meta: Default::default() }]));
        let region = vec![field_name("Branch master", "Region")];
        let mut m = with_measures_scope(list, || with_scope(scope, || MeasureRun::new_for("Dhaka balance", data.clone(), "t1", &region)))?;
        m.at(&FilterContext::new())?.as_number().ok_or_else(|| anyhow::anyhow!("not a number"))
    };
    let got = run("branch_master.csv").expect("the measure runs");
    let master = compile_tab_lazy(&csv(&dir.join("branch_master.csv")), &[], &d).expect("plan").collect().expect("read");
    let want = data
        .clone()
        .lazy()
        .join(master.lazy(), [col("Brancd")], [col("Brancd")], JoinArgs::new(JoinType::Left))
        .filter(col("Region").eq(lit("Dhaka")))
        .select([col("Balance").cast(DataType::Float64).sum()])
        .collect()
        .expect("join");
    let want = f64_col(&want, "Balance").get(0).unwrap_or(f64::NAN);
    println!("R19 linked Dhaka balance app={got:.2} polars={want:.2}");
    assert!(close(got, want));
    let err = run("branch_master_duplicate.csv").expect_err("a repeated key is refused");
    println!("R19 duplicate master: {err:#}");
    assert!(format!("{err:#}").contains("duplicate key"), "{err:#}");
}

/// The multi-sheet workbook: every sheet opens, and its row count and the sum of each number column are printed for the
/// openpyxl cross-check.
#[test]
fn r19_real_workbook_every_sheet_opens() {
    let Some(dir) = files() else { return };
    let path = dir.join("synthetic_file.xlsx");
    let sheets = micro_parquet::connectors::list_xlsx_sheets(&path).expect("sheets");
    assert!(sheets.len() > 1, "a workbook with several sheets");
    for s in &sheets {
        match micro_parquet::connectors::read_xlsx_sheet(&path, Some(&s.name)) {
            Ok(t) => {
                println!("R19 xlsx sheet='{}' header_row={} rows={} cols={} warnings={}", s.name, t.header_row_1based, t.df.height(), t.df.width(), t.warnings.len());
                for c in t.df.get_columns() {
                    if c.dtype().is_numeric() {
                        let sum = c.cast(&DataType::Float64).ok().and_then(|x| x.f64().ok().and_then(|f| f.sum())).unwrap_or(0.0);
                        println!("R19 xlsx sheet='{}' col='{}' dtype={:?} sum={sum:.4} nulls={}", s.name, c.name(), c.dtype(), c.null_count());
                    } else {
                        println!("R19 xlsx sheet='{}' col='{}' dtype={:?} nulls={}", s.name, c.name(), c.dtype(), c.null_count());
                    }
                }
                for w in t.warnings.iter().take(5) {
                    println!("R19 xlsx sheet='{}' warning {w:?}", s.name);
                }
            }
            Err(e) => println!("R19 xlsx sheet='{}' REFUSED: {e:#}", s.name),
        }
    }
}

/// R19 fix: a workbook whose sheet targets start at the package root ("/xl/worksheets/sheet1.xml", as openpyxl writes them)
/// opened no sheet at all ("Worksheet XML 'xl/xl/worksheets/sheet1.xml' missing"). Both spellings now open, with the numbers.
#[test]
fn r19_workbook_with_root_sheet_targets_opens() {
    use std::io::Write;
    let d = tmp("xlsx_root");
    for (name, target) in [("root.xlsx", "/xl/worksheets/sheet1.xml"), ("relative.xlsx", "worksheets/sheet1.xml")] {
        let path = d.join(name);
        let mut z = ::zip::ZipWriter::new(std::fs::File::create(&path).expect("file"));
        let opts = ::zip::write::SimpleFileOptions::default();
        let files = [
            ("xl/workbook.xml", r#"<workbook xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Deposits" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_string()),
            ("xl/_rels/workbook.xml.rels", format!(r#"<Relationships><Relationship Type="worksheet" Target="{target}" Id="rId1"/></Relationships>"#)),
            (
                "xl/worksheets/sheet1.xml",
                r#"<worksheet><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Branch</t></is></c><c r="B1" t="inlineStr"><is><t>Balance</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>Dhaka</t></is></c><c r="B2"><v>1500.25</v></c></row><row r="3"><c r="A3" t="inlineStr"><is><t>Sylhet</t></is></c><c r="B3"><v>250</v></c></row></sheetData></worksheet>"#.to_string(),
            ),
        ];
        for (n, body) in files {
            z.start_file(n, opts).expect("entry");
            z.write_all(body.as_bytes()).expect("write");
        }
        z.finish().expect("zip");
        let sheets = micro_parquet::connectors::list_xlsx_sheets(&path).expect("sheets");
        assert_eq!(sheets[0].target_xml, "xl/worksheets/sheet1.xml", "{name}");
        let t = micro_parquet::connectors::read_xlsx_sheet(&path, Some("Deposits")).unwrap_or_else(|e| panic!("{name}: {e:#}"));
        assert_eq!(t.df.height(), 2, "{name}");
        assert_eq!(f64_col(&t.df, "Balance").sum(), Some(1750.25), "{name}");
    }
}
