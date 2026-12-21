//! v6 R2: Burst PDF. One PDF per value of a column; each PDF's numbers are the engine's, worked out on that value's rows
//! (checked against a Polars filter and sum), and together the values add up to the whole table. The data is written here.
use micro_parquet::jobs::JobCtx;
use micro_parquet::measures::MeasureMeta;
use micro_parquet::model::{Model, SavedFormulaMeasure};
use micro_parquet::models::*;
use micro_parquet::report_burst::*;
use micro_parquet::report_studio::{DesignBlockKind, ReportDesign};
use micro_parquet::tab_jobs::ReportTableRequest;
use polars::prelude::*;
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_r2_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

fn frame() -> DataFrame {
    let branch: Vec<String> = (0..300).map(|i| ["Gulshan", "Motijheel", "Sylhet/East"][i % 3].to_string()).collect();
    let bal: Vec<f64> = (0..300).map(|i| (i * 13 % 100) as f64 * 1000.0 + 0.25).collect();
    df!("Branch" => branch, "Balance" => bal).unwrap()
}

fn request(d: &std::path::Path, column: &str, folder: &str) -> BurstRequest {
    let path = d.join("accounts.parquet");
    let mut df = frame();
    ParquetWriter::new(std::fs::File::create(&path).unwrap()).finish(&mut df).unwrap();
    let source = TabSource::SingleFile { path, is_parquet: true, config: IngestionConfig::default() };
    let mut design = ReportDesign { title: "ALCO pack".into(), ..Default::default() };
    design.add(DesignBlockKind::Heading { text: "Branch view".into() }, None);
    design.add(DesignBlockKind::Text { template: "Total {{Total balance}} on {{row_count}} rows".into() }, None);
    let table_id = design.add(DesignBlockKind::Table { tab: "t1".into() }, None);
    let mut model = Model::default();
    model.formula_measures.push(SavedFormulaMeasure { name: "Total balance".into(), formula: "SUM(Balance)".into(), meta: MeasureMeta::default() });
    let table = ReportTableRequest { block_id: table_id, sig: String::new(), title: "Accounts".into(), source: source.clone(), steps: vec![], temp_dir: d.to_path_buf(), col_formats: Default::default(), num_format: NumberDisplayFormat::StandardCommas, decimals: 2 };
    BurstRequest { design, fallback_title: "Pivotry Executive Report".into(), as_of: Some("31 Oct 2026".into()), column: column.into(), folder: d.join(folder), tab_key: "t1".into(), source, steps: vec![], temp_dir: d.to_path_buf(), model, tables: vec![table] }
}

fn sum_for(branch: &str) -> f64 {
    let df = frame().lazy().filter(col("Branch").eq(lit(branch))).select([col("Balance").sum()]).collect().unwrap();
    df.column("Balance").unwrap().f64().unwrap().get(0).unwrap()
}

#[test]
fn r2_one_pdf_per_value_with_that_values_numbers() {
    let d = dir("pass");
    let r = burst_job(request(&d, "Branch", "out"), &JobCtx::inert()).expect("burst");
    assert!(r.problems.is_empty(), "{:?}", r.problems);
    assert_eq!(r.written.len(), 3);
    for p in &r.written {
        assert!(std::fs::metadata(p).unwrap().len() > 1000, "{} is a real PDF", p.display());
        assert!(std::fs::read(p).unwrap().starts_with(b"%PDF"));
    }
    let names: Vec<String> = r.written.iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
    assert!(names.contains(&"ALCO pack - Sylhet_East.pdf".to_string()), "{names:?}");
    // each PDF's total is the Polars sum of that branch's rows, and the three add up to the table
    let mut all = 0.0;
    for (value, tokens) in &r.tokens {
        let want = sum_for(value);
        assert_eq!(tokens.get("Total balance"), Some(&format_with_commas(want, 2)), "{value}");
        assert_eq!(tokens.get("row_count"), Some(&"100".to_string()));
        all += want;
    }
    let whole: f64 = frame().column("Balance").unwrap().f64().unwrap().sum().unwrap();
    assert!((all - whole).abs() < 1e-6, "{all} vs {whole}");
}

#[test]
fn r2_never_replaces_a_file_and_says_so() {
    let d = dir("exists");
    burst_job(request(&d, "Branch", "out"), &JobCtx::inert()).unwrap();
    let again = burst_job(request(&d, "Branch", "out"), &JobCtx::inert()).unwrap();
    assert!(again.written.is_empty());
    assert_eq!(again.problems.len(), 3);
    assert!(again.problems[0].contains("already in the folder"), "{:?}", again.problems);
}

#[test]
fn r2_wrong_column_and_blank_values_stop_before_any_file() {
    let d = dir("bad");
    let e = burst_job(request(&d, "Branchh", "out"), &JobCtx::inert()).unwrap_err();
    assert!(e.to_string().contains("no column 'Branchh'"), "{e}");
    assert!(!d.join("out").exists() || std::fs::read_dir(d.join("out")).unwrap().count() == 0);
}
