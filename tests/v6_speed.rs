//! The optimization release: what makes the apps faster or lighter must not change a number.
//!
//! - The working copy of an opened CSV (`source_copy`) gives the rows, types and order the file gives, whatever the steps.
//! - Plain amounts read the quick way are what the full rules make of them, and one look at a column finds what several did.

use micro_parquet::engine::{compile_tab_lazy, detect_file_schema, is_parse_failure, parse_banking_amount, set_pii_key_path_override, typed_scan, AmountCell};
use micro_parquet::fast_rows::{is_on_screen, on_screen};
use micro_parquet::jobs::{JobKey, JobKind, JobQueue, Outcome};
use micro_parquet::models::*;
use micro_parquet::source_copy;
use polars::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_speed_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

struct Dice(u64);
impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

/// A messy export: amounts in every form, bad values, blanks, dates of two kinds, names with commas and line breaks. More rows
/// than one part of a copy holds (122,880).
fn write_csv(path: &Path, rows: usize, seed: u64) {
    let mut r = Dice(seed);
    let mut t = String::from("Branch,Customer,Account,Balance,Rate,Opened,Count\n");
    for i in 0..rows {
        let n = r.below(9_000_000);
        let amount = match r.below(12) {
            0 => format!("\"{},{:03}.{:02}\"", n / 1000, n % 1000, n % 100),
            1 => format!("({n}.5)"),
            2 => format!("BDT {n}"),
            3 => String::new(),
            4 => "N/A".into(),
            5 => format!("{n}-"),
            6 if r.below(50) == 0 => "about ten".into(),
            _ => format!("{}.{:02}", n as i64 - 1_000_000, n % 100),
        };
        let date = match r.below(30) {
            0 => String::new(),
            1 => "31-Feb-2026".into(),
            2 => format!("{}-Oct-2025", 1 + n % 28),
            _ => format!("{}/{}/2026", 1 + n % 28, 1 + n % 12),
        };
        let name = if r.below(20) == 0 { "\"Rahman, \n Sons\"".to_string() } else { format!("Customer {}", n % 700) };
        t += &format!("Branch {},{name},00{},{amount},{}.{},{date},{}\n", n % 40, 1000 + i, n % 14, n % 10, n % 5);
    }
    std::fs::write(path, t).expect("csv");
}

fn csv(d: &Path, name: &str, rows: usize, seed: u64) -> (PathBuf, IngestionConfig) {
    let path = d.join(name);
    write_csv(&path, rows, seed);
    let mut config = detect_file_schema(&path).expect("schema");
    for c in &mut config.columns {
        c.dtype = match c.name.as_str() {
            "Balance" | "Rate" => ColDataType::Float64,
            "Opened" => ColDataType::DateDMY,
            "Count" => ColDataType::Int64,
            _ => ColDataType::Utf8,
        };
    }
    config.parse_accounting_negatives = true;
    (path, config)
}

fn copies(d: &Path) -> usize {
    let runs = std::fs::read_dir(d).expect("dir").flatten().filter(|e| e.file_name().to_string_lossy().starts_with("pivotrows_"));
    runs.flat_map(|e| std::fs::read_dir(e.path()).expect("the folder of this run").flatten()).filter(|e| e.path().extension().is_some_and(|x| x == "parquet")).count()
}

fn rows(src: &TabSource, steps: &[TransformStep], d: &Path) -> DataFrame {
    compile_tab_lazy(src, steps, d).expect("compiles").collect().expect("collects")
}

fn sql(query: &str) -> TransformStep {
    TransformStep::SqlQuery { query: query.into(), tables: Vec::new() }
}

fn sort(column: &str) -> TransformStep {
    TransformStep::SortRows { levels: vec![SortLevel { column: column.into(), ..Default::default() }] }
}

fn filter(column: &str, operator: FilterOp, value: &str) -> TransformStep {
    TransformStep::FilterRows { column: column.into(), operator, value: value.into(), keep_matching: true }
}

/// One test for all that touches the limits, which the whole program shares.
#[test]
fn the_working_copy_gives_the_rows_of_the_file() {
    let d = dir("copy");
    set_pii_key_path_override(Some(d.join("key.bin")));
    micro_parquet::engine::load_or_create_pii_key(&d.join("key.bin")).expect("a key");
    let (a, config) = csv(&d, "a.csv", 130_000, 7);
    let (b, config_b) = csv(&d, "b.csv", 3_000, 8);
    let one = TabSource::SingleFile { path: a.clone(), is_parquet: false, config: config.clone() };
    let mut masked = config.clone();
    masked.columns[1].pii_mask = PiiMaskMode::ClientNameHash;
    masked.columns[0].drop = true;
    let masked = TabSource::SingleFile { path: a.clone(), is_parquet: false, config: masked };
    let stack = TabSource::VerticalStack { files: vec![(b.clone(), false, config_b.clone()), (a.clone(), false, config.clone())], include_source_col: true };
    let small = TabSource::SingleFile { path: b.clone(), is_parquet: false, config: config_b.clone() };

    // the small file is read as it is, the big one from its copy
    {
        let _screen = on_screen();
        rows(&small, &[], &d);
        assert_eq!(copies(&d), 0);
        // while a file is being opened no copy is written
        let _opening = source_copy::no_new_copies();
        source_copy::SMALL_NOW.store(1000, Ordering::Relaxed);
        rows(&one, &[], &d);
        assert_eq!(copies(&d), 0);
    }
    // an export never makes one
    let plain = rows(&one, &[], &d);
    assert_eq!((copies(&d), plain.height()), (0, 130_000));

    let steps: Vec<Vec<TransformStep>> = vec![
        vec![],
        vec![filter("Balance", FilterOp::Gt, "500000")],
        vec![filter("Balance", FilterOp::IsNull, "")],
        vec![filter("Customer", FilterOp::Eq, "Customer 77")],
        vec![sort("Balance")],
        vec![TransformStep::MathFormula { new_col: "Double".into(), left_col: "Balance".into(), op: MathOp::Mul, right_is_col: false, right_val_or_col: "2".into() }, sort("Opened")],
        vec![sql("SELECT Opened, COUNT(*) AS n, MIN(Balance) AS lowest, MAX(Rate) AS top FROM self GROUP BY Opened ORDER BY Opened")],
    ];
    for (n, src) in [&one, &masked, &stack].into_iter().enumerate() {
        for s in &steps {
            let from_file = rows(src, s, &d);
            let _screen = on_screen();
            let from_copy = rows(src, s, &d);
            assert_eq!(from_file.schema(), from_copy.schema());
            assert!(from_file.equals_missing(&from_copy), "source {n}, steps {s:?}");
        }
        // one copy for each, however many steps are tried
        assert_eq!(copies(&d), n + 1);
    }

    // a join of two files, each with its own copy
    let join = TabSource::JoinedTabs {
        left_source: Box::new(one.clone()),
        left_steps: vec![],
        right_source: Box::new(small.clone()),
        right_steps: vec![filter("Count", FilterOp::Eq, "1")],
        join_kind: SqlJoinKind::Left,
        join_keys: vec!["Account".into()],
        right_cols_to_keep: vec!["Balance".into()],
        keep_first_duplicate_right: false,
    };
    let from_file = rows(&join, &[], &d);
    {
        let _screen = on_screen();
        assert!(from_file.equals_missing(&rows(&join, &[], &d)));
    }

    // the file is replaced: its new rows are read
    write_csv(&a, 2_000, 9);
    {
        let _screen = on_screen();
        assert_eq!(rows(&one, &[], &d).height(), 2_000);
    }
    // a file that is gone, or a Dr/Cr column with no sign chosen, says the same as before
    let bad = d.join("c.csv");
    std::fs::write(&bad, "Branch,Balance\nA,100 Dr\nB,50 Cr\n").expect("csv");
    let mut c = detect_file_schema(&bad).expect("schema");
    c.columns[1].dtype = ColDataType::Float64;
    c.columns[1].sign_convention = SignConvention::Unset;
    source_copy::SMALL_NOW.store(0, Ordering::Relaxed);
    let bad = TabSource::SingleFile { path: bad, is_parquet: false, config: c };
    let gone = TabSource::SingleFile { path: d.join("gone.csv"), is_parquet: false, config };
    let said = |s: &TabSource| format!("{:#}", compile_tab_lazy(s, &[], &d).and_then(|lf| Ok(lf.collect()?)).err().expect("an error"));
    let plain = [said(&bad), said(&gone)];
    assert!(plain[0].contains("Dr/Cr"), "{}", plain[0]);
    {
        let _screen = on_screen();
        assert_eq!(plain, [said(&bad), said(&gone)]);
        // no room for a copy: the file is read
        let nowhere = d.join("not a folder");
        assert_eq!(rows(&small, &[], &nowhere).height(), 3_000);
    }
    micro_parquet::fast_rows::close(&d);
    assert_eq!(std::fs::read_dir(&d).expect("dir").flatten().filter(|e| e.file_name().to_string_lossy().starts_with("pivotrows_")).count(), 0);
    source_copy::SMALL_NOW.store(source_copy::SMALL, Ordering::Relaxed);
    set_pii_key_path_override(None);
}

#[test]
fn only_jobs_of_the_screen_use_the_copy() {
    let q: JobQueue<bool> = JobQueue::new(|| {});
    for (kind, uses) in [(JobKind::Chart, true), (JobKind::DashItem, true), (JobKind::Export, false), (JobKind::ReportBurst, false), (JobKind::Quick, true), (JobKind::Batch, false)] {
        q.submit(JobKey::unique(kind), "job", false, |_| Ok(is_on_screen()));
        assert!(q.wait_idle(std::time::Duration::from_secs(20)));
        let done = q.poll();
        assert!(matches!(&done[0].outcome, Outcome::Done(v) if *v == uses), "{kind:?}");
    }
}

/// A currency mark in front sends a value through the full rules, which take it off: the two ways must agree.
#[test]
fn plain_amounts_are_what_the_full_rules_make_of_them() {
    let mut r = Dice(99);
    let mut plain = 0;
    for _ in 0..200_000 {
        let n = 1 + r.below(9);
        let t: String = (0..n).map(|_| *b"0123456789012345,.-+() ".get(r.below(23)).expect("a letter") as char).collect();
        for sign in [SignConvention::Unset, SignConvention::DrPositive] {
            for brackets in [true, false] {
                let quick = parse_banking_amount(&t, sign, brackets);
                if t.trim().is_empty() {
                    continue;
                }
                let full = parse_banking_amount(&format!("BDT {t}"), sign, brackets);
                let same = match (quick, full) {
                    (AmountCell::Value(a), AmountCell::Value(b)) => a.to_bits() == b.to_bits(),
                    (a, b) => a == b,
                };
                assert!(same, "{t:?}: {quick:?} and {full:?}");
                plain += usize::from(matches!(quick, AmountCell::Value(_)));
                let whole = |t: &str| is_parse_failure(t, ColDataType::Int64, sign, brackets);
                assert_eq!(whole(&t), whole(&format!("BDT {t}")), "{t:?}");
            }
        }
    }
    assert!(plain > 100_000, "{plain}");
    let huge = "9".repeat(400);
    assert_eq!(parse_banking_amount(&huge, SignConvention::Unset, true), AmountCell::Invalid);
}

/// The one look at each column finds the values, the first examples and the Dr/Cr columns a look value by value finds.
#[test]
fn the_opening_check_finds_every_bad_value() {
    let d = dir("scan");
    let (path, config) = csv(&d, "a.csv", 20_000, 21);
    let mut text = config.clone();
    text.columns.iter_mut().for_each(|c| c.dtype = ColDataType::Utf8);
    let df = rows(&TabSource::SingleFile { path: path.clone(), is_parquet: false, config: text }, &[], &d);
    let scan = typed_scan(&path, false, &config, &d).expect("scan");
    let mut seen = 0;
    for c in config.kept().filter(|c| c.dtype != ColDataType::Utf8) {
        let bad: Vec<&str> = df.column(&c.name).expect("column").str().expect("text").into_iter().flatten().filter(|v| is_parse_failure(v, c.dtype, c.sign_convention, true)).collect();
        let found = scan.failures.iter().find(|f| f.column == c.name);
        assert_eq!(found.map_or(0, |f| f.count), bad.len(), "{}", c.name);
        assert_eq!(found.map_or(&[][..], |f| &f.examples), &bad[..bad.len().min(5)]);
        seen += bad.len();
    }
    assert!(seen > 500 && scan.dr_cr_columns.is_empty(), "{seen}");
}

/// Data sheets go to a temp file row by row, where a row that has been passed takes no more cells: every cell, the labels of the
/// totals and the totals themselves must still be in the file.
#[test]
fn an_excel_sheet_written_row_by_row_has_every_cell() {
    use micro_parquet::exporters::{write_xlsx_tabs, XlsxTab};
    use micro_parquet::models::SummaryAgg;
    use micro_parquet::summary::{SummaryCell, SummaryValue};
    use std::io::Read;
    let d = dir("excel");
    let n = 2_500usize;
    let df = DataFrame::new(vec![
        Series::new("Name".into(), (0..n).map(|i| format!("Customer {}", i % 90)).collect::<Vec<_>>()),
        Series::new("Balance".into(), (0..n).map(|i| i as f64 + 0.25).collect::<Vec<_>>()),
        Series::new("Count".into(), (0..n as i64).collect::<Vec<_>>()),
    ])
    .expect("table");
    let cell = |column: &str, v: f64| SummaryCell { column: column.into(), agg: SummaryAgg::Sum, weight_col: None, value: Some(SummaryValue::Number(v)), note: None };
    let summary = vec![cell("Balance", 111.0), cell("Count", 222.0)];
    let tab = |title: &str| XlsxTab { title: title.into(), df: df.clone(), col_formats: Default::default(), summary: summary.clone() };
    let out = d.join("o.xlsx");
    write_xlsx_tabs(vec![tab("One"), tab("Two")], vec![("Three".into(), "no such column".into())], &out, 1_000, None).expect("written");
    let mut z = ::zip::ZipArchive::new(std::fs::File::open(&out).expect("file")).expect("zip");
    let mut read = |name: &str| {
        let mut s = String::new();
        z.by_name(name).expect(name).read_to_string(&mut s).expect("text");
        s
    };
    // each table takes three sheets; the last has 500 rows, a blank row, the labels and the totals
    for (sheet, rows, totals) in [(1, 1_000, false), (3, 500, true), (4, 1_000, false), (6, 500, true)] {
        let xml = read(&format!("xl/worksheets/sheet{sheet}.xml"));
        assert_eq!(xml.matches("<c r=").count(), (rows + 1) * 3 + if totals { 6 } else { 0 }, "sheet {sheet}");
        if totals {
            for c in ["A503", "B503", "C503", "A504"] {
                assert!(xml.contains(&format!("<c r=\"{c}\"")), "{c}");
            }
            assert!(xml.contains("<v>111</v>") && xml.contains("<v>222</v>"));
        }
    }
    assert_eq!(read("xl/worksheets/sheet7.xml").matches("<c r=").count(), 4, "the list of errors");
}
