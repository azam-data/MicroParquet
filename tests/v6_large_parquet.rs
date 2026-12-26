//! A Parquet file with more row groups than the computer has cores (from about one million rows on, on a small laptop) must be read whole and in order,
//! however the app reads it: a page of the grid, a streamed export, a total. Polars 0.43.1 reads the first row groups again instead of
//! the later ones; `vendor/polars-io` corrects that, and these tests fail without it (see `vendor/README.md`).

use micro_parquet::engine::{compile_tab_lazy, compute_control_totals, export_to_csv, export_to_parquet, fetch_viewport_slice, ExportMode};
use micro_parquet::models::{IngestionConfig, ParquetDialect, TabSource};
use micro_parquet::tab_jobs::formula_frame;
use polars::prelude::*;
use std::path::PathBuf;

const GROUPS: usize = 300; // more than any computer's cores
const EACH: usize = 20;
const ROWS: usize = GROUPS * EACH;

fn big(name: &str) -> (PathBuf, TabSource, DataFrame) {
    let d = std::env::temp_dir().join(format!("large_parquet_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("folder");
    let path = d.join("big.parquet");
    let n: Vec<i64> = (0..ROWS as i64).collect();
    let mut df = df!["No" => n.clone(), "Balance" => n.iter().map(|v| *v as f64).collect::<Vec<_>>(), "Branch" => n.iter().map(|v| format!("B{}", v / 1000)).collect::<Vec<_>>()].expect("frame");
    ParquetWriter::new(std::fs::File::create(&path).expect("file")).with_row_group_size(Some(EACH)).finish(&mut df).expect("parquet");
    let source = TabSource::SingleFile { path, is_parquet: true, config: IngestionConfig::default() };
    (d, source, df)
}

fn numbers(df: &DataFrame) -> Vec<i64> {
    df.column("No").expect("No").cast(&DataType::Int64).expect("number").i64().expect("i64").into_no_null_iter().collect()
}

#[test]
fn large_parquet_streams_every_row_once_and_in_order() {
    let (d, source, df) = big("stream");
    let lf = compile_tab_lazy(&source, &[], &d).expect("opens");
    let streamed = lf.clone().with_streaming(true).collect().expect("streams");
    assert!(streamed.equals(&df), "a streamed read gives every cell of every row");
    assert!(lf.clone().collect().expect("reads").equals(&df), "a plain read gives every cell of every row");
    // the count and the sum the app shows, and the table a formula measure reads
    assert_eq!(compute_control_totals(lf, Some("Balance")).expect("totals"), (ROWS, Some((ROWS * (ROWS - 1) / 2) as f64)));
    assert!(formula_frame(&source, &[], &d, "the measure").expect("table").equals(&df), "the table of a formula measure");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn large_parquet_exports_every_row_once() {
    let (d, source, df) = big("export");
    let lf = compile_tab_lazy(&source, &[], &d).expect("opens");
    let out = d.join("out.parquet");
    export_to_parquet(lf.clone(), &out, ParquetDialect::ArchiveZstd, ExportMode::Auto).expect("parquet");
    let back = ParquetReader::new(std::fs::File::open(&out).expect("file")).finish().expect("read");
    assert!(back.equals(&df), "the exported Parquet has every cell of every row: {} rows", back.height());
    let csv = d.join("out.csv");
    export_to_csv(lf, &csv, false, ExportMode::Auto).expect("csv");
    let text = std::fs::read_to_string(&csv).expect("text");
    let want: Vec<String> = (0..ROWS).map(|v| format!("{v},{v},B{}", v / 1000)).collect();
    assert!(text.lines().skip(1).eq(want.iter().map(|w| w.as_str())), "the exported CSV has every cell of every row: {} lines", text.lines().count());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn large_parquet_shows_the_right_rows_on_every_page() {
    let (d, source, df) = big("page");
    let lf = compile_tab_lazy(&source, &[], &d).expect("opens");
    for at in [0, 90, 1000, 5555, ROWS - 50] {
        let page = fetch_viewport_slice(lf.clone(), at, 50).expect("page");
        assert!(page.equals(&df.slice(at as i64, 50)), "the page at row {at}: {page}");
        let one = lf.clone().slice(at as i64, 50).select([col("No")]).collect().expect("one column");
        assert_eq!(numbers(&one), (at as i64..at as i64 + 50).collect::<Vec<_>>(), "one column at row {at}");
    }
    let found = lf.filter(col("No").eq(lit(4321))).collect().expect("filter");
    assert_eq!(numbers(&found), [4321]);
    let _ = std::fs::remove_dir_all(&d);
}
