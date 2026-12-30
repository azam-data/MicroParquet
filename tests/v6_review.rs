//! Faults found in the review before the first release (`docs/v6-review-decisions.md`): each test failed before its correction.
use micro_parquet::engine::{adapt_schema_to_parquet, apply_steps_to, build_lazy_pipeline, compile_tab_lazy};
use micro_parquet::macros::generate_python_polars_code;
use micro_parquet::models::*;
use polars::prelude::*;
use std::path::{Path, PathBuf};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_review_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(df: &DataFrame, step: TransformStep) -> anyhow::Result<DataFrame> {
    Ok(apply_steps_to(df.clone().lazy(), &[step])?.collect()?)
}

fn texts(df: &DataFrame, c: &str) -> Vec<String> {
    let s = df.column(c).unwrap().cast(&DataType::String).unwrap();
    s.str().unwrap().into_iter().map(|v| v.unwrap_or("(blank)").to_string()).collect()
}

fn filter(column: &str, op: CondOp, value: &str, keep: bool) -> TransformStep {
    TransformStep::FilterGroup { conditions: vec![FilterCondition { column: column.into(), op, value: value.into(), ..Default::default() }], join: GroupJoin::And, keep_matching: keep }
}

fn total(lf: LazyFrame) -> f64 {
    lf.select([col("Balance").sum()]).collect().unwrap().column("Balance").unwrap().f64().unwrap().get(0).unwrap()
}

fn two_months(root: &Path, cfg: &IngestionConfig) -> (TabSource, TabSource) {
    let one = |month: &str, body: &str| {
        std::fs::create_dir_all(root.join(month)).unwrap();
        let path = root.join(month).join("deposits.csv");
        std::fs::write(&path, body).unwrap();
        TabSource::SingleFile { path, is_parquet: false, config: cfg.clone() }
    };
    (one("oct", "Account,Balance\nA1,100\nA2,200\n"), one("nov", "Account,Balance\nA1,1000\nA2,5000\n"))
}

fn text_and_number() -> IngestionConfig {
    let c = |name: &str, dtype| ColumnSchemaConfig { name: name.into(), dtype, ..Default::default() };
    IngestionConfig { columns: vec![c("Account", ColDataType::Utf8), c("Balance", ColDataType::Float64)], ..Default::default() }
}

#[test]
fn two_files_of_one_name_never_share_a_working_copy() {
    let d = dir("same_name");
    for (kind, cfg) in [
        ("broken lines", IngestionConfig { heal_broken_csv_lines: true, ..text_and_number() }),
        ("encoding", IngestionConfig { encoding: CsvTextEncoding::Windows1252, ..text_and_number() }),
        ("both", IngestionConfig { heal_broken_csv_lines: true, encoding: CsvTextEncoding::Windows1252, ..text_and_number() }),
    ] {
        let (oct, nov) = two_months(&d, &cfg);
        // both months are opened before either is read, as Reconcile, Stack and Join do
        let (a, b) = (compile_tab_lazy(&oct, &[], &d).unwrap(), compile_tab_lazy(&nov, &[], &d).unwrap());
        assert_eq!((total(a), total(b)), (300.0, 6000.0), "{kind}");
    }
}

#[test]
fn a_long_number_in_a_csv_is_text_under_any_name() {
    let p = dir("long").join("a.csv");
    std::fs::write(&p, "Ref,Amount\n12345678901234567,1\n12345678901234568,2\n").unwrap();
    let cfg = micro_parquet::engine::auto_detect_smart_schema(&p).unwrap();
    assert_eq!(cfg.columns.iter().map(|c| c.dtype).collect::<Vec<_>>(), [ColDataType::Utf8, ColDataType::Float64]);
}

#[test]
fn the_top_groups_are_never_blank_ones() {
    let df = df!("Branch" => ["A", "B", "C"], "Rate" => [None, Some(5.0), Some(7.0)]).unwrap();
    let agg = AggSpec { target_col: "Rate".into(), func: AggFunc::Max, alias: "Top".into(), weight_col: None, format_spec: Default::default() };
    let step = TransformStep::GroupByPivot { pivot_col: None, group_cols: vec!["Branch".into()], aggs: vec![agg], sort_by_col: Some("Top".into()), top_n: Some(2) };
    assert_eq!(texts(&run(&df, step).unwrap(), "Branch"), ["C", "B"]);
}

#[test]
fn a_changed_file_gets_a_new_working_copy() {
    let d = dir("changed");
    let cfg = IngestionConfig { heal_broken_csv_lines: true, ..text_and_number() };
    let path = d.join("deposits.csv");
    std::fs::write(&path, "Account,Balance\nA1,100\n").unwrap();
    let copies = || std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("healed_")).count();
    assert_eq!(total(build_lazy_pipeline(&path, false, &cfg, &d).unwrap()), 100.0);
    assert_eq!(total(build_lazy_pipeline(&path, false, &cfg, &d).unwrap()), 100.0);
    std::fs::write(&path, "Account,Balance\nA1,100\nA2,50\n").unwrap();
    assert_eq!(total(build_lazy_pipeline(&path, false, &cfg, &d).unwrap()), 150.0);
    assert_eq!(copies(), 1, "the copy of the old content is gone");
}

#[test]
fn contains_looks_for_the_text_as_it_is_typed() {
    let df = df!("Product" => ["Term (FDR)", "FDR 3M", "C+ rated", "CC", "Rate 1.5", "Rate 125"]).unwrap();
    let kept = |v: &str| texts(&run(&df, filter("Product", CondOp::Contains, v, true)).unwrap(), "Product");
    assert_eq!(kept("(FDR)"), ["Term (FDR)"]);
    assert_eq!(kept("C+"), ["C+ rated"]);
    assert_eq!(kept("1.5"), ["Rate 1.5"]);
    assert_eq!(kept("("), ["Term (FDR)"]);
}

#[test]
fn a_typed_list_finds_numbers_and_dates() {
    let df = df!("Rate" => [Some(5.0), Some(7.25), None], "Code" => [101i64, 202, 303]).unwrap();
    assert_eq!(texts(&run(&df, filter("Rate", CondOp::InList, "5, 9", true)).unwrap(), "Code"), ["101"]);
    assert_eq!(texts(&run(&df, filter("Rate", CondOp::NotInList, "5", true)).unwrap(), "Code"), ["202", "303"], "a blank is not in the list");
    assert_eq!(texts(&run(&df, filter("Code", CondOp::InList, "101, 303", true)).unwrap(), "Code"), ["101", "303"]);
    let e = run(&df, filter("Code", CondOp::InList, "abc", true)).unwrap_err().to_string();
    assert!(e.contains("abc") && e.contains("Code"), "{e}");
}

#[test]
fn long_account_numbers_are_compared_digit_by_digit() {
    let df = df!("Account" => [12345678901234567i64, 12345678901234568], "Other" => [12345678901234568i64, 12345678901234568], "Row" => ["1", "2"]).unwrap();
    assert_eq!(texts(&run(&df, filter("Account", CondOp::Equals, "12345678901234567", true)).unwrap(), "Row"), ["1"]);
    let same = TransformStep::ConditionalColumn {
        new_col: "Same".into(),
        rules: vec![CondRule { col_name: "Account".into(), op: FilterOp::Eq, compare_val: "Other".into(), compare_is_col: true, output_val: "yes".into(), ..Default::default() }],
        fallback: "no".into(),
        output_as_float: false,
        blank_result: BlankRule::FallThrough,
    };
    assert_eq!(texts(&run(&df, same).unwrap(), "Same"), ["no", "yes"]);
}

#[test]
fn taking_rows_out_leaves_the_blank_ones() {
    let df = df!("Branch" => [Some("B1"), Some("B2"), None], "Row" => ["1", "2", "3"]).unwrap();
    let step = TransformStep::FilterRows { column: "Branch".into(), operator: FilterOp::Eq, value: "B1".into(), keep_matching: false };
    assert_eq!(texts(&run(&df, step).unwrap(), "Row"), ["2", "3"]);
}

fn conditional(result: &str, otherwise: &str) -> TransformStep {
    TransformStep::ConditionalColumn {
        new_col: "Limit".into(),
        rules: vec![CondRule { col_name: "Zone".into(), op: FilterOp::Eq, compare_val: "N".into(), output_val: result.into(), ..Default::default() }],
        fallback: otherwise.into(),
        output_as_float: true,
        blank_result: BlankRule::FallThrough,
    }
}

#[test]
fn a_numeric_result_that_is_not_a_number_is_never_zero() {
    let df = df!("Zone" => ["N", "S"]).unwrap();
    assert_eq!(texts(&run(&df, conditional("1,000", "")).unwrap(), "Limit"), ["1000.0", "(blank)"]);
    let e = run(&df, conditional("5", "Other")).unwrap_err().to_string();
    assert!(e.contains("'Other' is not a number") && e.contains("Limit"), "{e}");
}

#[test]
fn a_saved_schema_on_a_parquet_file_keeps_masks_signs_and_names() {
    let d = dir("saved_schema");
    let p = d.join("loans.parquet");
    let mut df = df!("Account" => [1234567890123i64, 9876543210987], "Balance" => [-100.0, -50.0], "Branch" => [1i64, 2], "Note" => [1i64, 2]).unwrap();
    ParquetWriter::new(std::fs::File::create(&p).unwrap()).finish(&mut df).unwrap();
    let c = |name: &str| ColumnSchemaConfig { name: name.into(), ..Default::default() };
    let saved = IngestionConfig {
        columns: vec![
            ColumnSchemaConfig { pii_mask: PiiMaskMode::AccountNumber, dtype: ColDataType::Utf8, ..c("Account") },
            ColumnSchemaConfig { reverse_sign: true, dtype: ColDataType::Float64, ..c("Balance") },
            ColumnSchemaConfig { rename_to: Some("Branch code".into()), dtype: ColDataType::Utf8, ..c("Branch") },
            ColumnSchemaConfig { drop: true, ..c("Note") },
        ],
        ..Default::default()
    };
    let (fitted, missing) = adapt_schema_to_parquet(&p, &saved).unwrap();
    assert!(missing.is_empty());
    let out = build_lazy_pipeline(&p, true, &fitted, &d).unwrap().collect().unwrap();
    assert_eq!(out.get_column_names_str(), ["Account", "Balance", "Branch code"]);
    assert!(texts(&out, "Account").iter().all(|t| t.starts_with("ACCT_")), "{:?}", texts(&out, "Account"));
    assert_eq!(texts(&out, "Balance"), ["100.0", "50.0"]);
    assert_eq!(out.column("Branch code").unwrap().dtype(), &DataType::Int64);
}

#[test]
fn the_average_of_a_group_with_only_blanks_is_blank() {
    // many rows in few groups: Polars then groups in parts, and gave NaN
    let n = 5_000;
    let branch: Vec<String> = (0..n).map(|i| format!("B{}", i % 3)).collect();
    let rate: Vec<Option<f64>> = (0..n).map(|i| (i % 3 != 0).then_some((i % 7) as f64)).collect();
    let df = df!("Branch" => branch, "Rate" => rate).unwrap();
    let g = df.lazy().group_by([col("Branch")]).agg([col("Rate").mean().alias("Average")]);
    let all = g.clone().sort(["Branch"], Default::default()).collect().unwrap();
    assert_eq!(all.column("Average").unwrap().null_count(), 1, "{all}");
    assert!(all.column("Average").unwrap().f64().unwrap().into_iter().flatten().all(|v| (v - 3.0).abs() < 0.01), "{all}");
    assert_eq!(g.filter(col("Average").gt(lit(0))).collect().unwrap().height(), 2);
}

#[test]
fn the_python_export_follows_the_corrected_filters() {
    let steps = [
        filter("Product", CondOp::Contains, "C+", true),
        TransformStep::FilterRows { column: "Branch".into(), operator: FilterOp::Eq, value: "B1".into(), keep_matching: false },
        conditional("1,000", ""),
    ];
    let py = generate_python_polars_code(Path::new("a.csv"), false, &text_and_number(), &steps, None).unwrap();
    assert!(py.contains("str.contains(\"C+\", literal=True)"), "{py}");
    assert!(py.contains(".fill_null(False))"), "{py}");
    assert!(py.contains(".then(1000.0)") && py.contains(".otherwise(pl.lit(None))"), "{py}");
}

#[test]
fn a_copied_project_folder_reads_its_own_files() {
    use micro_parquet::project::{locate, FileRef};
    let d = dir("copied");
    for month in ["oct", "nov"] {
        std::fs::create_dir_all(d.join(month).join("data")).unwrap();
        std::fs::write(d.join(month).join("data/deposits.csv"), "Account\nA1\n").unwrap();
    }
    let saved = d.join("oct/data/deposits.csv");
    let file = FileRef { name: "deposits.csv".into(), path: saved.display().to_string(), rel_path: "data/deposits.csv".into(), ..Default::default() };
    let none = Default::default();
    assert_eq!(locate(&file, &d.join("oct"), &none).0, saved);
    assert_eq!(locate(&file, &d.join("nov"), &none).0, d.join("nov/data/deposits.csv"));
    std::fs::remove_file(d.join("nov/data/deposits.csv")).unwrap();
    assert_eq!(locate(&file, &d.join("nov"), &none).0, saved, "only the project file was moved");
}

#[test]
fn excel_gets_decimals_as_numbers() {
    let d = dir("excel");
    let df = df!("Amount" => ["1500.25", "-20.50", "123456789012345.67"], "Small" => [1i32, 2, 3]).unwrap().lazy()
        .with_columns([col("Amount").cast(DataType::Decimal(Some(20), Some(2))), col("Small").cast(DataType::Int16)]).collect().unwrap();
    let out = d.join("a.xlsx");
    let report = micro_parquet::exporters::export_tabs_to_xlsx(vec![("Loans".into(), df)], vec![], &out).unwrap();
    assert_eq!(report.text_columns, [("Loans".to_string(), "Amount".to_string())], "17 digits do not fit an Excel number");
    let sheet = std::process::Command::new("unzip").args(["-p"]).arg(&out).arg("xl/worksheets/sheet1.xml").output().unwrap();
    let xml = String::from_utf8_lossy(&sheet.stdout).to_string();
    assert!(xml.contains("<v>1500.25</v>") && xml.contains("<v>-20.5</v>"), "{xml}");
    assert!(xml.contains(r#"<c r="B2"><v>1</v>"#), "{xml}");
}

#[test]
fn account_numbers_from_a_paste_a_web_table_and_a_folder_keep_every_digit() {
    use micro_parquet::connectors::{append_folder_tables, parse_clipboard_table, read_html_tables, read_json_file};
    let t = parse_clipboard_table("Account\tCode\tBalance\n00123\t1E5\t1,234.50\n04567\tNaN\t(5)\n").unwrap().df;
    assert_eq!(texts(&t, "Account"), ["00123", "04567"]);
    assert_eq!(texts(&t, "Code"), ["1E5", "NaN"]);
    let long = parse_clipboard_table("Account,Balance\n12345678901234567,10\n12345678901234568,2.5\n").unwrap().df;
    assert_eq!(texts(&long, "Account"), ["12345678901234567", "12345678901234568"]);
    assert_eq!(texts(&long, "Balance"), ["10.0", "2.5"]);
    let web = read_html_tables("<TABLE><tr><th>Account<th>Balance<tr><td>00123<td>12,34,567.5</table>").unwrap();
    assert_eq!((texts(&web[0].df, "Account"), texts(&web[0].df, "Balance")), (vec!["00123".to_string()], vec!["1234567.5".to_string()]));
    let d = dir("folder");
    std::fs::write(d.join("a.json"), r#"[{"Account": 12345678901234567}]"#).unwrap();
    assert_eq!(texts(&read_json_file(&d.join("a.json")).unwrap().df, "Account"), ["12345678901234567"]);
    std::fs::remove_file(d.join("a.json")).unwrap();
    std::fs::write(d.join("1.csv"), "Account;Balance\n00123;10\n").unwrap();
    std::fs::write(d.join("2.csv"), "Account;Balance\n456;2.5\n").unwrap();
    let all = append_folder_tables(&d).unwrap().df;
    assert_eq!((texts(&all, "Account"), texts(&all, "Balance")), (vec!["00123".to_string(), "456".into()], vec!["10.0".to_string(), "2.5".into()]));
}

#[test]
fn pasted_and_web_cells_stay_under_their_own_heading() {
    use micro_parquet::connectors::{parse_clipboard_table, read_html_tables};
    let t = parse_clipboard_table("Item\tNote\tAmount\n5\" pipe\t\"two\nlines\"\t7\nrod\t\"a \"\"b\"\"\"\t8\n").unwrap().df;
    assert_eq!(texts(&t, "Item"), ["5\" pipe", "rod"]);
    assert_eq!(texts(&t, "Note"), ["two\nlines", "a \"b\""]);
    assert_eq!(texts(&t, "Amount"), ["7.0", "8.0"]);
    let e = parse_clipboard_table("Deposits\nBranch\tBalance\nB1\t5\n").unwrap_err().to_string();
    assert!(e.contains("more cells than the first row"), "{e}");
    let web = read_html_tables("<table><tr><th>Branch</th><th>Zone</th><th>Balance</th></tr><tr><td rowspan=\"2\">B1</td><td>N</td><td>5</td></tr><tr><td>S</td><td>6</td></tr><tr><td colspan=2>Total</td><td>11</td></tr></table>").unwrap();
    assert_eq!(texts(&web[0].df, "Zone"), ["N", "S", "(blank)"]);
    assert_eq!(texts(&web[0].df, "Balance"), ["5.0", "6.0", "11.0"]);
}

fn workbook(path: &Path, shared: &str, rows: &str) {
    use std::io::Write;
    let mut z = ::zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, body) in [
        ("xl/workbook.xml", r#"<workbook><sheets><sheet name="S" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_string()),
        ("xl/_rels/workbook.xml.rels", r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#.to_string()),
        ("xl/sharedStrings.xml", format!("<sst>{shared}</sst>")),
        ("xl/worksheets/sheet1.xml", format!("<worksheet><sheetData>{rows}</sheetData></worksheet>")),
    ] {
        z.start_file(name, ::zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    z.finish().unwrap();
}

#[test]
fn the_texts_of_a_workbook_never_move_to_another_cell() {
    use micro_parquet::connectors::read_xlsx_sheet;
    let d = dir("workbook");
    let p = d.join("a.xlsx");
    let row = |n: usize, a: &str, b: &str| format!(r#"<row r="{n}"><c r="A{n}" t="s"><v>{a}</v></c><c r="B{n}" t="s"><v>{b}</v></c></row>"#);
    let shared = "<si><t>Client</t></si><si><t>Branch</t></si><si/><si><t>Rahim &amp;amp; Co</t></si><si><r><t>Dha</t></r><r><t/></r><r><t>ka</t></r></si>";
    workbook(&p, shared, &format!("{}{}{}", row(1, "0", "1"), row(2, "3", "4"), row(3, "2", "4")));
    let df = read_xlsx_sheet(&p, None).unwrap().df;
    assert_eq!((texts(&df, "Client"), texts(&df, "Branch")), (vec!["Rahim &amp; Co".to_string(), "(blank)".into()], vec!["Dhaka".to_string(), "Dhaka".into()]));
    workbook(&p, shared, &format!("{}{}", row(1, "0", "1"), row(2, "3", "9")));
    let e = read_xlsx_sheet(&p, None).err().unwrap().to_string();
    assert!(e.contains("B2") && e.contains("missing from the workbook"), "{e}");
}

#[test]
fn a_formula_never_gives_the_answer_of_a_table_that_was_closed() {
    use micro_parquet::formula_measures::{EvalValue, FilterContext, FormulaEngine};
    let mut engine = FormulaEngine::new();
    for n in 0..500 {
        // the tables have the same columns and rows, and each is closed before the next is made
        let df = df!("Balance" => [n as f64, 1.0, 2.0]).unwrap();
        let got = engine.eval_str(&df, "SUM(Balance)", &FilterContext::new()).unwrap();
        assert!(matches!(got, EvalValue::Number(v) if v == n as f64 + 3.0), "table {n}: {got:?}");
    }
    // two tables that share their first column and differ in the second
    let a = df!("Branch" => ["Dhaka", "Ctg"], "Balance" => [1.0, 2.0]).unwrap();
    let mut b = a.clone();
    b.with_column(Series::new("Balance".into(), [10.0, 20.0])).unwrap();
    for (t, want) in [(&a, 3.0), (&b, 30.0), (&a, 3.0)] {
        let got = engine.eval_str(t, "SUM(Balance)", &FilterContext::new()).unwrap();
        assert!(matches!(got, EvalValue::Number(v) if v == want), "{got:?}, not {want}");
    }
}
