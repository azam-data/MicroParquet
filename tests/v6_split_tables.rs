//! "Split into master tables": what each table of a split holds, what the split check lists, and a project that builds the whole
//! split again from next month's file. The numbers are pinned here.

use micro_parquet::engine::{auto_detect_smart_schema, compile_tab_lazy, source_parse_failures};
use micro_parquet::model::{check_link, KeyPair, Link, ModelTab};
use micro_parquet::models::{PortablePaths, TabSource, TransformStep};
use micro_parquet::split_tables::{self as sp, found, heads, MasterSpec, SplitPart, SplitSpec};
use polars::prelude::*;
use std::path::{Path, PathBuf};

/// B01 has two names (2 rows against 1); 007 and 7 are two IDs; one row has no branch; one row has no branch name.
const NOV: &str = "Branch ID,Branch Name,Branch Address,Wing,Product Code,Product Name,Balance
B01,Motijheel,Dhaka,CONV,10,Term loan,100.50
B01,Motijheel,Dhaka,ISL,10,Bai Muajjal,200.00
B01,Motijhil,Dhaka,CONV,20,Demand loan,300.00
007,Agrabad,Chattogram,CONV,10,Term loan,400.00
7,Khulna,Khulna,ISL,20,Murabaha,500.00
007,,Chattogram,CONV,20,Demand loan,600.00
,Head office,,CONV,10,Term loan,700.25
";
const DEC: &str = "Branch ID,Branch Name,Branch Address,Wing,Product Code,Product Name,Balance
B01,Motijheel,Dhaka,CONV,10,Term loan,111.00
B02,Gulshan,Dhaka,CONV,10,Term loan,222.00
";

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("split_tables_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("tmp")).expect("folder");
    d
}

fn master(name: &str, keys: &[&str], columns: &[&str]) -> MasterSpec {
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
    MasterSpec { name: name.into(), keys: own(keys), columns: own(columns) }
}

fn spec() -> SplitSpec {
    SplitSpec { masters: vec![master("Branch master", &["Branch ID"], &["Branch Name", "Branch Address"]), master("Product master", &["Wing", "Product Code"], &["Product Name"])] }
}

fn csv(d: &Path, name: &str, text: &str) -> TabSource {
    let path = d.join(name);
    std::fs::write(&path, text).expect("csv");
    let mut config = auto_detect_smart_schema(&path).expect("schema");
    for c in config.columns.iter_mut().filter(|c| c.name == "Product Code") {
        c.dtype = micro_parquet::models::ColDataType::Utf8;
    }
    TabSource::SingleFile { path, is_parquet: false, config }
}

fn part(base: &TabSource, steps: &[TransformStep], spec: &SplitSpec, part: SplitPart) -> TabSource {
    TabSource::SplitTable { base: Box::new(base.clone()), steps: steps.to_vec(), spec: spec.clone(), part }
}

fn rows(source: &TabSource, d: &Path) -> DataFrame {
    compile_tab_lazy(source, &[], &d.join("tmp")).and_then(|l| Ok(l.collect()?)).unwrap_or_else(|e| panic!("{e:#}"))
}

fn text(df: &DataFrame, c: &str) -> Vec<String> {
    df.column(c).expect("column").cast(&DataType::String).expect("text").str().expect("str").into_iter().map(|v| v.unwrap_or("(blank)").to_string()).collect()
}

fn names(df: &DataFrame) -> Vec<String> {
    df.get_column_names().iter().map(|n| n.to_string()).collect()
}

#[test]
fn split_the_main_table_keeps_every_row_the_ids_and_the_amounts() {
    let d = dir("main");
    let base = csv(&d, "nov.csv", NOV);
    let main = rows(&part(&base, &[], &spec(), SplitPart::Main), &d);
    assert_eq!(names(&main), ["Branch ID", "Wing", "Product Code", "Balance"]);
    assert_eq!(text(&main, "Branch ID"), ["B01", "B01", "B01", "007", "7", "007", "(blank)"], "leading zeros and the file's order stay");
    assert_eq!(main.column("Balance").unwrap().f64().unwrap().sum(), Some(2800.75));
}

#[test]
fn split_a_master_has_one_row_per_id_with_the_value_on_most_rows() {
    let d = dir("master");
    let base = csv(&d, "nov.csv", NOV);
    let m = rows(&part(&base, &[], &spec(), SplitPart::Master(0)), &d);
    assert_eq!(text(&m, "Branch ID"), ["007", "7", "B01"]);
    assert_eq!(text(&m, "Branch Name"), ["Agrabad", "Khulna", "Motijheel"]);
    assert_eq!(text(&m, "Branch Address"), ["Chattogram", "Khulna", "Dhaka"]);
    // the same product code is another product in the other wing
    let p = rows(&part(&base, &[], &spec(), SplitPart::Master(1)), &d);
    let lines: Vec<String> = (0..p.height()).map(|i| format!("{} {} {}", text(&p, "Wing")[i], text(&p, "Product Code")[i], text(&p, "Product Name")[i])).collect();
    assert_eq!(lines, ["CONV 10 Term loan", "CONV 20 Demand loan", "ISL 10 Bai Muajjal", "ISL 20 Murabaha"]);
}

#[test]
fn split_the_check_lists_two_names_blank_ids_look_alikes_and_filled_blanks() {
    let d = dir("check");
    let base = csv(&d, "nov.csv", NOV);
    let c = rows(&part(&base, &[], &spec(), SplitPart::Check), &d);
    let line = |i: usize| [heads::MASTER, heads::FOUND, heads::ID, heads::COLUMN, heads::USED, heads::OTHER, heads::ROWS].map(|h| text(&c, h)[i].clone());
    let got: Vec<[String; 7]> = (0..c.height()).map(line).collect();
    let want: Vec<[String; 7]> = [
        ["Branch master", found::TWO_VALUES, "B01", "Branch Name", "Motijheel", "Motijhil", "1"],
        ["Branch master", found::BLANK_ID, "(blank)", "Branch Name", "(blank)", "Head office", "1"],
        ["Branch master", found::LOOK_ALIKE, "007", "Branch ID", "007", "7", "1"],
        ["Branch master", found::FILLED, "(blank)", "Branch Name", "(blank)", "(blank)", "1"],
    ]
    .map(|r| r.map(str::to_string))
    .to_vec();
    assert_eq!(got, want);
    let f = sp::findings(&base, &[], &spec(), 0, &d.join("tmp"), 6).expect("findings");
    assert_eq!((f.ids, f.rows, f.ids_with_two_values, f.blank_id_rows, f.look_alike_ids), (3, 7, 1, 1, 1));
}

#[test]
fn split_two_names_on_as_many_rows_take_the_first_in_the_file() {
    let d = dir("tie");
    let base = csv(&d, "t.csv", "GL ID,GL Name,Balance\n11,Zeta,1\n11,Alpha,2\n");
    let s = SplitSpec { masters: vec![master("GL master", &["GL ID"], &["GL Name"])] };
    assert_eq!(text(&rows(&part(&base, &[], &s, SplitPart::Master(0)), &d), "GL Name"), ["Zeta"]);
}

#[test]
fn split_every_master_links_with_no_duplicate_and_no_row_without_a_match() {
    let d = dir("link");
    let base = csv(&d, "nov.csv", NOV);
    let tab = |key: &str, p| ModelTab { key: key.into(), title: key.into(), nickname: None, source: part(&base, &[], &spec(), p), steps: vec![] };
    for (i, m) in spec().masters.iter().enumerate() {
        let link = Link { data_tab: "main".into(), lookup_tab: "m".into(), keys: m.keys.iter().map(|k| KeyPair { data: k.clone(), lookup: k.clone() }).collect(), unmatched_value: None };
        let k = check_link(&link, &tab("main", SplitPart::Main), &tab("m", SplitPart::Master(i)), &d.join("tmp"), &|| Ok(())).expect("check");
        assert!(k.lookup_unique() && k.unmatched.is_empty() && k.lookup_blank_keys == 0, "{}: {k:?}", m.name);
        assert_eq!(k.data_blank_keys, if i == 0 { 1 } else { 0 });
    }
}

#[test]
fn split_steps_of_the_full_table_run_first_and_a_changed_file_is_read_again() {
    let d = dir("steps");
    let base = csv(&d, "nov.csv", NOV);
    let steps = [TransformStep::RenameColumn { old_name: "Balance".into(), new_name: "Outstanding".into() }, TransformStep::RemoveBlankRows {}];
    assert_eq!(names(&rows(&part(&base, &steps, &spec(), SplitPart::Main), &d)), ["Branch ID", "Wing", "Product Code", "Outstanding"]);
    std::fs::write(d.join("nov.csv"), DEC).expect("the file is replaced in place");
    assert_eq!(text(&rows(&part(&base, &steps, &spec(), SplitPart::Master(0)), &d), "Branch ID"), ["B01", "B02"]);
}

#[test]
fn split_unreadable_amounts_are_reported_once_on_the_main_table() {
    let d = dir("fail");
    let mut base = csv(&d, "nov.csv", &NOV.replace("300.00", "abc"));
    if let TabSource::SingleFile { config, .. } = &mut base {
        config.columns.iter_mut().filter(|c| c.name == "Balance").for_each(|c| c.dtype = micro_parquet::models::ColDataType::Float64);
    }
    let count = |p| source_parse_failures(&part(&base, &[], &spec(), p), &d.join("tmp")).expect("failures").len();
    assert_eq!((count(SplitPart::Main), count(SplitPart::Master(0)), count(SplitPart::Check)), (1, 0, 0));
}

#[test]
fn split_wrong_choices_are_refused_in_words() {
    let bad = |masters: Vec<MasterSpec>| format!("{:#}", SplitSpec { masters }.check().unwrap_err());
    assert!(bad(vec![]).contains("Add at least one"));
    assert!(bad(vec![master("A", &[], &["x"])]).contains("choose its ID"));
    assert!(bad(vec![master("A", &["i"], &[])]).contains("tick at least one"));
    assert!(bad(vec![master("A", &["i"], &["x"]), master("B", &["j"], &["x"])]).contains("ticked in both 'A' and 'B'"));
    assert!(bad(vec![master("A", &["i"], &["j"]), master("B", &["j"], &["x"])]).contains("is the ID of 'B'"));
    assert!(bad(vec![master("A", &["i"], &["x"]), master("a", &["j"], &["y"])]).contains("Two master tables"));
    let d = dir("refuse");
    let base = csv(&d, "nov.csv", NOV);
    let s = SplitSpec { masters: vec![master("Bad", &["Balance"], &["Branch Name"])] };
    let e = compile_tab_lazy(&part(&base, &[], &s, SplitPart::Main), &[], &d.join("tmp")).err().map(|e| format!("{e:#}")).unwrap_or_default();
    assert!(e.contains("number with decimals"), "{e}");
    assert!(sp::refusal(&base, &[], &d.join("tmp")).is_none());
    assert!(sp::refusal(&base, &[], &d).is_some_and(|m| m.contains("next month")), "a temporary file has no next month");
    assert!(sp::refusal(&part(&base, &[], &spec(), SplitPart::Main), &[], &d.join("tmp")).is_some());
    let sql = TransformStep::SqlQuery { query: "SELECT * FROM self".into(), tables: vec![] };
    assert!(sp::refusal(&base, &[sql.clone()], &d.join("tmp")).is_some());
    assert!(sp::refusal(&base, &[TransformStep::Skipped { step: Box::new(sql) }], &d.join("tmp")).is_none());
}

#[test]
fn split_masters_are_guessed_from_the_names() {
    let t = |n: &str| (n.to_string(), DataType::String);
    let cols = vec![t("BRANCH_ID"), t("BRANCH_NAME"), t("gl id"), t("gl name"), t("CustomerID"), t("CustomerName"), t("Customer Address"), t("ACTITLE"), t("Currency"), ("Branch Target".to_string(), DataType::Float64)];
    let got = sp::suggest(&cols);
    assert_eq!(got, vec![master("Branch master", &["BRANCH_ID"], &["BRANCH_NAME"]), master("GL master", &["gl id"], &["gl name"]), master("Customer master", &["CustomerID"], &["CustomerName", "Customer Address"])]);
    assert!(SplitSpec { masters: got }.check().is_ok());
    assert!(sp::suggest(&[t("Branch"), t("Balance")]).is_empty());
}

#[test]
fn split_a_project_builds_it_again_from_next_months_file_without_the_full_table() {
    use micro_parquet::next_month as nm;
    use micro_parquet::project::{build_project, HashCache, Opener, Prepared, Project, TabSnapshot};
    let d = dir("project");
    let base = csv(&d, "loans_Nov.csv", NOV);
    std::fs::write(d.join("loans_Dec.csv"), DEC).unwrap();
    let parts = [("Loans main", SplitPart::Main), ("Branch master", SplitPart::Master(0)), ("Product master", SplitPart::Master(1)), ("Split check", SplitPart::Check)];
    let snap = |(i, (title, p)): (usize, &(&str, SplitPart))| TabSnapshot { id: i as u64, key: None, title: title.to_string(), nickname: None, source: part(&base, &[], &spec(), *p), steps: vec![], exec_steps: 0, col_formats: Default::default(), summary: Default::default(), control_col: None, chart: None, chart_tab: None, kept: None, made: None };
    let tabs: Vec<TabSnapshot> = parts.iter().enumerate().map(snap).collect();
    let mut paths = PortablePaths::init();
    paths.temp_dir = d.join("tmp");
    let saved = build_project(&tabs, None, &d, &paths, &mut HashCache::default()).expect("project");
    assert!(saved.excluded.is_empty(), "{:?}", saved.excluded);
    let project = Project::from_json(&saved.project.to_json().expect("text"), "p").expect("reads back");
    // one file for all four tables
    let mut files = nm::rows(&project, &d);
    assert_eq!((files.len(), files[0].used_by.len()), (1, 4));
    assert_eq!(nm::replace_in_all(&mut files, "Nov", "Dec"), Ok(1));
    let plan = nm::plan(&project, &d, &files).expect("next month fits");
    let mut op = Opener::new(plan.project, &d.join("p.mpproj"), plan.relinks, paths);
    let mut got = Vec::new();
    for i in op.order() {
        match op.prepare(i) {
            Ok(Prepared::Table { source, .. }) => got.push(rows(&source, &d)),
            Ok(_) => panic!("a chart"),
            Err(e) => panic!("{e}"),
        }
    }
    assert_eq!(got[0].column("Balance").unwrap().f64().unwrap().sum(), Some(333.0));
    assert_eq!(text(&got[1], "Branch Name"), ["Motijheel", "Gulshan"], "the new branch is in the master");
    assert_eq!((got[2].height(), got[3].height()), (1, 0));
}

#[test]
fn split_copies_not_read_for_a_week_are_deleted() {
    let d = dir("clean");
    let (old, new) = (d.join("split_old"), d.join("split_new"));
    for f in [&old, &new] {
        std::fs::create_dir_all(f).unwrap();
        std::fs::write(f.join("read"), b"").unwrap();
    }
    let ago = std::time::SystemTime::now() - std::time::Duration::from_secs(8 * 24 * 3600);
    std::fs::File::options().write(true).open(old.join("read")).unwrap().set_modified(ago).unwrap();
    sp::clean_old_copies(&d, None);
    assert!(!old.exists() && new.exists());
}
