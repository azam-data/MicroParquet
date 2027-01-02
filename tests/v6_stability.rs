//! Speed and stability review: a CSV file converted in one pass (`fast_convert`) gives the same table, the same types and the same
//! list of values that did not convert as the usual way, on tidy files and on messy ones.

use micro_parquet::engine::{compile_tab_lazy, compute_parse_failures, export_to_parquet, typed_scan_runs_on_this_thread, ExportMode};
use micro_parquet::fast_convert::csv_to_parquet;
use micro_parquet::jobs::JobCtx;
use micro_parquet::models::*;
use polars::prelude::*;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_stability_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

/// Random numbers, the same on every run.
struct Dice(u64);
impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
    fn pick<'a>(&mut self, v: &[&'a str]) -> &'a str {
        v[self.below(v.len())]
    }
}

const HEAD: [&str; 6] = ["Account", "Name", "Balance", "Count", "Opened", "Note"];

/// Amounts with commas, brackets and words, dates that are none, spaces, line breaks in quotes, short and long lines, empty lines.
fn messy(rows: usize, dr_cr: bool, seed: u64) -> String {
    let mut r = Dice(seed);
    let mut out = HEAD.join(",") + "\n";
    for i in 0..rows {
        let name = match r.below(30) {
            0 => "\"Karim,\r\nand Sons \"".to_string(),
            1 => "\"two\n\n\nbreaks\"".to_string(),
            2 => String::new(),
            3 => "  spaces  ".to_string(),
            4 => "\"said \"\"yes\"\"\"".to_string(),
            5 => "ব্যাংক".to_string(),
            6 => "\t tab ".to_string(),
            _ => format!("Client {}", r.below(500)),
        };
        let amount = match r.below(25) {
            0 => "\"(1,234.50)\"".to_string(),
            1 => "\" 12,34,567.89 \"".to_string(),
            2 => r.pick(&["", " ", "NA", "n/a", "-", "not known", "1.2.3", "'0012"]).to_string(),
            3 if dr_cr => format!("{} {}", r.below(9_999), r.pick(&["Dr", "CR"])),
            _ => format!("{}.{:02}", r.below(9_999_999), r.below(100)),
        };
        let count = match r.below(40) {
            0 => r.pick(&["", "x", "12.5", "NULL", " 7 "]).to_string(),
            _ => r.below(1_000).to_string(),
        };
        let date = match r.below(40) {
            0 => r.pick(&["", "31/02/2026", "soon", " 05/06/2026 ", "2026-07-08"]).to_string(),
            _ => format!("{:02}/{:02}/{}", 1 + r.below(28), 1 + r.below(12), 1990 + r.below(37)),
        };
        let _ = match r.below(200) {
            0 => writeln!(out, "{i:08},{name}"),
            1 => writeln!(out, "{i:08},{name},{amount},{count},{date},note,one more,and more"),
            2 => writeln!(out),
            _ => writeln!(out, "{i:08},{name},{amount},{count},{date},{}", r.pick(&["", "a", " b", "c "])),
        };
    }
    out
}

fn columns() -> Vec<ColumnSchemaConfig> {
    use ColDataType as T;
    HEAD.iter()
        .zip([T::Utf8, T::Utf8, T::Float64, T::Int64, T::DateDMY, T::Utf8])
        .map(|(name, dtype)| ColumnSchemaConfig { name: name.to_string(), dtype, ..Default::default() })
        .collect()
}

fn read(p: &Path) -> DataFrame {
    LazyFrame::scan_parquet(p, Default::default()).and_then(|l| l.collect()).expect("the file reads")
}

/// The rows, types and failures of the one pass, after checking that they are the ones the usual way gives.
fn same_both_ways(d: &Path, text: &[u8], config: &IngestionConfig, steps: &[TransformStep]) -> (DataFrame, Vec<ParseFailure>) {
    // two files, so that nothing one way remembers helps the other
    let (a, b) = (d.join("fast.csv"), d.join("usual.csv"));
    std::fs::write(&a, text).expect("written");
    std::fs::write(&b, text).expect("written");
    let (fast, usual) = (d.join("fast.parquet"), d.join("usual.parquet"));
    let done = csv_to_parquet(&a, config, steps, d, ParquetDialect::PowerBiSnappy, &fast, &JobCtx::inert()).expect("converts").expect("in one pass");

    let source = TabSource::SingleFile { path: b.clone(), is_parquet: false, config: config.clone() };
    export_to_parquet(compile_tab_lazy(&source, steps, d).expect("compiles"), &usual, ParquetDialect::PowerBiSnappy, ExportMode::Auto).expect("writes");
    let failures = compute_parse_failures(&b, false, config, d).expect("checks");

    let (x, y) = (read(&fast), read(&usual));
    assert_eq!(x.schema(), y.schema());
    assert_eq!(x.height(), y.height());
    assert_eq!(done.rows, x.height());
    for (p, q) in x.iter().zip(y.iter()) {
        assert!(p.equals_missing(q), "column {} differs", p.name());
    }
    assert_eq!(done.failures, failures);

    // the values that did not convert are known now: the file is not read again for them
    let runs = typed_scan_runs_on_this_thread();
    assert_eq!(compute_parse_failures(&a, false, config, d).expect("known"), failures);
    assert_eq!(typed_scan_runs_on_this_thread(), runs);
    (x, failures)
}

#[test]
fn one_pass_gives_the_same_table_as_the_usual_way_on_a_messy_file() {
    let d = dir("messy");
    let text = messy(130_000, false, 0x9E37_79B9_7F4A_7C15);
    let config = IngestionConfig { columns: columns(), ..Default::default() };
    let (rows, failures) = same_both_ways(&d, text.as_bytes(), &config, &[]);
    // more than one row group, so the parts are put together in order
    assert!(rows.height() > 122_880);
    assert_eq!(failures.iter().map(|f| f.column.as_str()).collect::<Vec<_>>(), ["Balance", "Count", "Opened"]);
    let names = rows.column("Name").and_then(|c| Ok(c.str()?.clone())).expect("text");
    assert!(names.into_iter().flatten().any(|v| v == "Karim, and Sons"), "the line breaks are cleaned");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn one_pass_follows_every_choice_of_columns_and_types() {
    let d = dir("choices");
    let text = messy(4_000, false, 77);
    let plain = IngestionConfig { columns: columns(), ..Default::default() };
    let with = |change: &dyn Fn(&mut IngestionConfig)| {
        let mut c = plain.clone();
        change(&mut c);
        c
    };
    same_both_ways(&d, text.as_bytes(), &with(&|c| c.sanitize_linebreaks = false), &[]);
    // the way a file opened in the app is: the cleaning is the first step
    let clean = [TransformStep::CleanLineBreaks { columns: vec![], trim_all: true }, TransformStep::RenameColumn { old_name: "Note".into(), new_name: "Remarks".into() }];
    same_both_ways(&d, text.as_bytes(), &with(&|c| c.sanitize_linebreaks = false), &clean);
    same_both_ways(&d, text.as_bytes(), &with(&|c| c.parse_accounting_negatives = false), &[]);
    let (rows, _) = same_both_ways(
        &d,
        text.as_bytes(),
        &with(&|c| {
            c.columns[1].drop = true;
            c.columns[2].rename_to = Some("Outstanding".into());
            c.columns[2].reverse_sign = true;
            c.columns[5].pii_mask = PiiMaskMode::AccountNumber;
        }),
        &[],
    );
    assert_eq!(rows.get_column_names_str(), ["Account", "Outstanding", "Count", "Opened", "Note"]);
    // a byte-order mark, title lines, another separator, no last line end, Windows lines
    same_both_ways(&d, format!("\u{feff}{text}").as_bytes(), &plain, &[]);
    same_both_ways(&d, format!("Branch report\nAs on today\n{}", text.trim_end()).as_bytes(), &with(&|c| c.skip_rows = 2), &[]);
    same_both_ways(&d, b"Account;Name;Balance;Count;Opened;Note\r\n1;a;2,5;3;01/02/2026;x\r\n2;b;;;;\r\n", &with(&|c| c.separator = ';'), &[]);
    let old = [b"Account,Name,Balance,Count,Opened,Note\n1,Caf\xE9,5,6,01/02/2026,x\n".as_slice(), b"2,b,(7),8,02/02/2026,\x93q\x94\n"].concat();
    let (rows, _) = same_both_ways(&d, &old, &with(&|c| c.encoding = CsvTextEncoding::Windows1252), &[]);
    assert_eq!(rows.column("Name").and_then(|c| Ok(c.str()?.get(0).map(str::to_string))).expect("text").as_deref(), Some("Café"));
    let broken = "Account,Name,Balance,Count,Opened,Note\n1,first\nhalf,5,6,01/02/2026,x\n2,b,7,8,02/02/2026,y\n";
    same_both_ways(&d, broken.as_bytes(), &with(&|c| c.heal_broken_csv_lines = true), &[]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn what_needs_a_decision_is_left_to_the_usual_way() {
    let d = dir("left");
    let (csv, out) = (d.join("a.csv"), d.join("a.parquet"));
    let left = |text: &str, config: &IngestionConfig, steps: &[TransformStep]| {
        std::fs::write(&csv, text).expect("written");
        let done = csv_to_parquet(&csv, config, steps, &d, ParquetDialect::PowerBiSnappy, &out, &JobCtx::inert()).expect("no error");
        assert!(done.is_none());
        assert!(!out.exists(), "nothing is left behind");
    };
    let config = IngestionConfig { columns: columns(), ..Default::default() };
    // Dr/Cr with no sign chosen: the usual way asks for it
    let dr_cr = messy(500, true, 5);
    left(&dr_cr, &config, &[]);
    let source = TabSource::SingleFile { path: csv.clone(), is_parquet: false, config: config.clone() };
    assert!(compile_tab_lazy(&source, &[], &d).is_err());
    // with the sign chosen it goes through
    let mut signed = config.clone();
    signed.columns[2].sign_convention = SignConvention::CrPositive;
    same_both_ways(&d, dr_cr.as_bytes(), &signed, &[]);
    left("Account,Name,Balance,Count,Opened,Note\n", &config, &[]);
    left("", &config, &[]);
    // a step that takes rows away
    left("Account,Name,Balance,Count,Opened,Note\n1,a,2,3,01/02/2026,x\n", &config, &[TransformStep::RemoveBlankRows {}]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_saved_file_is_whole_or_untouched() {
    use micro_parquet::whole_file::{read_list, save};
    let d = dir("whole");
    let f = d.join("list.json");
    assert_eq!(read_list::<String>(&f).expect("no file yet"), Vec::<String>::new());
    save(&f, "[\"a\"]").expect("saved");
    save(&f, "[\"a\",\"b\"]").expect("saved again");
    assert_eq!(read_list::<String>(&f).expect("reads"), ["a", "b"]);
    assert_eq!(std::fs::read_dir(&d).expect("folder").count(), 1, "nothing is left beside it");
    // a file that cannot be replaced (here a folder has its name) stays, and no half file is left
    std::fs::create_dir(d.join("taken")).expect("folder");
    std::fs::write(d.join("taken").join("x"), "x").expect("file");
    assert!(save(&d.join("taken"), "new").is_err());
    assert_eq!(std::fs::read_dir(&d).expect("folder").count(), 2);
    // a damaged list is said, not taken for an empty one
    std::fs::write(&f, "[\"a\"").expect("damaged");
    let why = format!("{:#}", read_list::<String>(&f).expect_err("damaged"));
    assert!(why.contains("nothing was saved"), "{why}");
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(feature = "banking")]
#[test]
fn a_new_preset_does_not_wipe_a_damaged_list_of_presets() {
    let d = dir("presets");
    let f = d.join("buckets.json");
    let mine = CustomBucketDef::default_presets().remove(0);
    CustomBucketDef::save_custom_preset(&f, CustomBucketDef { name: "Mine".into(), ..mine.clone() }).expect("saved");
    let whole = std::fs::read_to_string(&f).expect("read");
    let damaged = &whole[..whole.len() - 3];
    std::fs::write(&f, damaged).expect("damaged");
    assert!(CustomBucketDef::save_custom_preset(&f, mine).is_err());
    assert_eq!(std::fs::read_to_string(&f).expect("read"), damaged);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_excel_sheet_is_read_by_the_worker_as_it_was_by_the_window() {
    use micro_parquet::file_open::{read, AgainAsk, OpenAsk, OpenedFile, SheetCopy};
    let d = dir("excel");
    let at = d.join("Branches.xlsx");
    let book = |second: &str| {
        let mut b = rust_xlsxwriter::Workbook::new();
        let s = b.add_worksheet().set_name("Deposits").expect("name");
        for (r, (name, v)) in [("Dhaka & Co", 10.5), (second, 20.0)].into_iter().enumerate() {
            s.write(r as u32 + 1, 0, name).and_then(|s| s.write(r as u32 + 1, 1, v)).expect("cell");
        }
        s.write(0, 0, "Branch").and_then(|s| s.write(0, 1, "Balance")).expect("head");
        b.add_worksheet().set_name("Notes").expect("name");
        b.save(&at).expect("saved");
    };
    book("Sylhet");
    let ctx = JobCtx::inert();
    assert!(matches!(read(OpenAsk::Workbook(at.clone()), &d, &ctx).expect("read"), OpenedFile::Choose(_, s) if s.len() == 2));
    let OpenedFile::Table(t) = read(OpenAsk::Sheet { path: at.clone(), sheet: Some("Deposits".into()), nick: None }, &d, &ctx).expect("read") else { panic!("a table") };
    assert_eq!((t.label.as_str(), t.sheet.as_deref()), ("Branches — Deposits", Some("Deposits")));
    assert!(read_parquet_is(&t.copy, &df!["Branch" => ["Dhaka & Co", "Sylhet"], "Balance" => [10.5, 20.0]].expect("table")));
    // Refresh puts the new rows in the same copy
    book("Khulna");
    let again = AgainAsk { tab: 1, title: "x".into(), sheets: vec![SheetCopy { origin: at.clone(), sheet: t.sheet.clone(), copy: t.copy.clone() }], ..Default::default() };
    read(OpenAsk::Again(again.clone()), &d, &ctx).expect("read again");
    let new = df!["Branch" => ["Dhaka & Co", "Khulna"], "Balance" => [10.5, 20.0]].expect("table");
    assert!(read_parquet_is(&t.copy, &new));
    // a workbook that is cut short is refused, and the copy stays
    let bytes = std::fs::read(&at).expect("bytes");
    std::fs::write(&at, &bytes[..bytes.len() / 2]).expect("cut");
    assert!(read(OpenAsk::Again(again), &d, &ctx).is_err());
    assert!(read_parquet_is(&t.copy, &new));
    micro_parquet::fast_copies::close(&d);
    let _ = std::fs::remove_dir_all(&d);
}

fn read_parquet_is(p: &Path, want: &DataFrame) -> bool {
    read(p).equals_missing(want)
}
