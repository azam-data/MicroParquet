//! A project saved with its data (`project_data`): it opens where none of the files are, to the same rows, and nothing in it can be read,
//! changed or lost without a message.

use micro_parquet::jobs::run_inline;
use micro_parquet::models::*;
use micro_parquet::project::*;
use micro_parquet::project_data::{self, Opened, Saved};
use micro_parquet::viewer_file::crypt;
use polars::prelude::*;
use std::path::{Path, PathBuf};

const SECRET: &str = "long enough 1";

struct Place {
    root: PathBuf,
    paths: PortablePaths,
}

fn place(name: &str) -> Place {
    let root = std::env::temp_dir().join(format!("mp_project_data_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for d in ["a", "b", "temp"] {
        std::fs::create_dir_all(root.join(d)).expect("folder");
    }
    let mut paths = PortablePaths::init();
    paths.temp_dir = root.join("temp");
    Place { root, paths }
}

fn csv(at: &Path, rows: usize, from: usize) -> PathBuf {
    let mut t = String::from("Branch,Balance\n");
    for i in 0..rows {
        t.push_str(&format!("Branch {},{}.25\n", i % 7, from + i));
    }
    std::fs::write(at, t).expect("csv");
    at.to_path_buf()
}

fn file(path: &Path, is_parquet: bool) -> TabSource {
    TabSource::SingleFile { path: path.to_path_buf(), is_parquet, config: IngestionConfig::default() }
}

fn tab(id: u64, title: &str, source: TabSource) -> TabSnapshot {
    TabSnapshot { id, key: None, title: title.into(), nickname: None, source, steps: vec![], exec_steps: 0, col_formats: Default::default(), summary: Default::default(), control_col: None, chart: None, chart_tab: None, kept: None, made: None }
}

fn build(p: &Place, tabs: &[TabSnapshot], with_data: bool) -> SavedProject {
    build_project_for(tabs, None, &p.root, &p.paths, &mut HashCache::default(), &|_, _, _| false, with_data).expect("builds")
}

fn save(path: &Path, project: &Project) -> Saved {
    run_inline(|ctx| project_data::save(path, project, SECRET, ctx)).expect("saves")
}

fn open(p: &Place, path: &Path, password: &str) -> anyhow::Result<Opened> {
    run_inline(|ctx| project_data::open(path, password, &p.paths.temp_dir, ctx))
}

fn rows(p: &Place, source: &TabSource, steps: &[TransformStep]) -> DataFrame {
    micro_parquet::engine::compile_tab_lazy(source, steps, &p.paths.temp_dir).expect("compiles").collect().expect("reads")
}

/// Every table of an opened project, in its order.
fn tables(p: &Place, o: &Opened, at: &Path) -> Vec<DataFrame> {
    let mut opener = Opener::new(o.project.clone(), at, Default::default(), p.paths.clone());
    (0..o.project.tabs.len())
        .map(|i| match opener.prepare(i) {
            Ok(Prepared::Table { source, steps }) => rows(p, &source, &steps),
            Ok(_) => panic!("a chart"),
            Err(e) => panic!("{}: {e}", o.project.tabs[i].title),
        })
        .collect()
}

#[test]
fn it_opens_without_the_files_to_the_same_rows() {
    let p = place("same");
    // two files of one name, a stack that reads one of them again, a Parquet file, and a table the app keeps in its temporary folder
    let one = csv(&p.root.join("a/Loans.csv"), 300_000, 0);
    let two = csv(&p.root.join("b/Loans.csv"), 50, 1_000);
    assert!(std::fs::metadata(&one).expect("size").len() > 4 << 20, "more than one piece");
    let parquet = |at: PathBuf| {
        let mut df = df!("Id" => [1i64, 2, 3], "Amount" => [Some(1.5), None, Some(-2.0)]).expect("df");
        ParquetWriter::new(std::fs::File::create(&at).expect("file")).finish(&mut df).expect("parquet");
        at
    };
    let limits = parquet(p.root.join("a/Limits.parquet"));
    let kept = parquet(p.paths.temp_dir.join("query_1_1.parquet"));
    let c = IngestionConfig::default;
    let stack = TabSource::VerticalStack { files: vec![(one.clone(), false, c()), (two.clone(), false, c())], include_source_col: true };
    let tabs = [tab(1, "One", file(&one, false)), tab(2, "Two", file(&two, false)), tab(3, "Both", stack), tab(4, "Limits", file(&limits, true)), tab(5, "Query", file(&kept, true))];
    let before: Vec<DataFrame> = tabs.iter().map(|t| rows(&p, &t.source, &[])).collect();
    assert_eq!(build(&p, &tabs, false).excluded.len(), 1, "an ordinary project leaves the app's own table out");
    let built = build(&p, &tabs, true);
    assert!(built.excluded.is_empty(), "{:?}", built.excluded);

    let at = p.root.join(format!("Month end.{}", project_data::ending()));
    let saved = save(&at, &built.project);
    assert_eq!((saved.missing.len(), saved.bytes), (0, std::fs::metadata(&at).expect("file").len()));
    let locked = std::fs::read(&at).expect("reads");
    assert!(crypt::is_locked(&locked) && !locked.windows(8).any(|w| w == b"Branch 1" || w == b"Loans.cs"), "nothing can be read without the password");
    // the author's folders are not told, inside either
    let mut zip = ::zip::ZipArchive::new(std::io::Cursor::new(crypt::unlock(&locked, SECRET).expect("opens"))).expect("an ordinary zip");
    let text = std::io::read_to_string(zip.by_name("project.json").expect("the project")).expect("text");
    assert!(!text.contains("mp_project_data_same"), "a folder of the author is in the file");
    assert!(zip.len() < 12, "each file is there once: {}", zip.len());

    for f in [&one, &two, &limits, &kept] {
        std::fs::remove_file(f).expect("deleted");
    }
    let o = open(&p, &at, SECRET).expect("opens");
    for (i, (was, is)) in before.iter().zip(tables(&p, &o, &at)).enumerate() {
        assert!(was.equals_missing(&is), "table {i} differs");
    }
    // the files keep their dates, so the project calls them unchanged
    assert!(source_rows(&o.project, &p.root, &Default::default()).iter().all(|r| r.status == SourceStatus::Found));
    // saved again from what was unpacked, it is whole again
    let again = p.root.join(format!("again.{}", project_data::ending()));
    save(&again, &o.project);
    let folder = o.folder.path().to_path_buf();
    drop(o);
    assert!(!folder.exists(), "the unpacked data goes with the project");
    let o = open(&p, &again, SECRET).expect("opens");
    for (i, (was, is)) in before.iter().zip(tables(&p, &o, &again)).enumerate() {
        assert!(was.equals_missing(&is), "table {i} differs after a second save");
    }
    drop(o);
    let _ = std::fs::remove_dir_all(&p.root);
}

#[test]
fn a_wrong_password_a_changed_file_and_a_short_password_are_refused_and_leave_nothing() {
    let p = place("refused");
    let one = csv(&p.root.join("a/Loans.csv"), 2_000, 0);
    let built = build(&p, &[tab(1, "One", file(&one, false))], true);
    let at = p.root.join("x.mpfull");
    save(&at, &built.project);
    let left = || walkdir::WalkDir::new(&p.paths.temp_dir).into_iter().flatten().filter(|e| e.path().ends_with("Loans.csv")).count();
    let why = |e: anyhow::Error| e.downcast_ref::<crypt::LockError>().copied();
    assert_eq!(why(open(&p, &at, "another one").expect_err("refused")), Some(crypt::LockError::WrongPassword));
    let whole = std::fs::read(&at).expect("reads");
    for (what, bytes) in [("cut short", whole[..whole.len() - 50].to_vec()), ("changed", { let mut b = whole.clone(); let n = 400; b[n] ^= 1; b })] {
        std::fs::write(&at, bytes).expect("writes");
        assert_eq!(why(open(&p, &at, SECRET).expect_err(what)), Some(crypt::LockError::Damaged), "{what}");
    }
    assert_eq!(left(), 0, "nothing stays unpacked");
    assert!(load_project(&at).expect_err("not headless").to_string().contains("password"));
    // a save that is refused keeps the file that was there
    assert!(run_inline(|ctx| project_data::save(&at, &built.project, "short", ctx)).is_err());
    assert!(at.is_file());
    let _ = std::fs::remove_dir_all(&p.root);
}

#[test]
fn a_file_that_is_not_there_is_named_and_the_rest_is_saved() {
    let p = place("missing");
    let one = csv(&p.root.join("a/Loans.csv"), 20, 0);
    let two = csv(&p.root.join("b/Limits.csv"), 20, 0);
    let built = build(&p, &[tab(1, "One", file(&one, false)), tab(2, "Two", file(&two, false))], true);
    std::fs::remove_file(&two).expect("deleted");
    let at = p.root.join("x.pvfull");
    assert_eq!(save(&at, &built.project).missing, ["Limits.csv"]);
    let o = open(&p, &at, SECRET).expect("opens");
    let mut opener = Opener::new(o.project.clone(), &at, Default::default(), p.paths.clone());
    assert!(opener.prepare(0).is_ok());
    assert!(opener.prepare(1).err().expect("fails").contains("Limits.csv is missing"));
    let _ = std::fs::remove_dir_all(&p.root);
}

/// A file of the first format, made once and never written again. `UPDATE_DATA_FILE=1` made it.
#[test]
fn a_file_of_the_first_format_opens() {
    let p = place("format1");
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/project_data/format1.mpfull");
    if std::env::var_os("UPDATE_DATA_FILE").is_some() {
        assert!(!at.exists(), "a released sample is never replaced");
        std::fs::create_dir_all(at.parent().expect("folder")).expect("folder");
        let one = csv(&p.root.join("a/Loans.csv"), 10, 0);
        save(&at, &build(&p, &[tab(1, "Loans", file(&one, false))], true).project);
    }
    let o = open(&p, &at, SECRET).expect("opens");
    let t = tables(&p, &o, &at);
    assert_eq!((t.len(), t[0].height()), (1, 10));
    assert_eq!(t[0].column("Balance").expect("column").cast(&DataType::Float64).expect("numbers").sum::<f64>().expect("sum"), 47.5);
    let _ = std::fs::remove_dir_all(&p.root);
}

#[test]
fn a_table_from_the_web_keeps_its_update_recipe_and_a_project_without_one_still_opens_in_the_earlier_release() {
    use micro_parquet::web_import::saved::recipe_path;
    let p = place("web");
    let table = |at: PathBuf, v: f64| {
        ParquetWriter::new(std::fs::File::create(&at).expect("file")).finish(&mut df!("Rate" => [v]).expect("df")).expect("parquet");
        at
    };
    // two tables of one name from two pages, and one that is not from the web
    let (one, two, own) = (table(p.root.join("a/Rates.parquet"), 1.0), table(p.root.join("b/Rates.parquet"), 2.0), table(p.root.join("a/Own.parquet"), 3.0));
    std::fs::write(recipe_path(&one), "page one").expect("recipe");
    std::fs::write(recipe_path(&two), "page two").expect("recipe");
    let format_in = |at: &Path| {
        let mut zip = ::zip::ZipArchive::new(std::io::Cursor::new(crypt::unlock(&std::fs::read(at).expect("reads"), SECRET).expect("opens"))).expect("zip");
        let v: serde_json::Value = serde_json::from_reader(zip.by_name("manifest.json").expect("facts")).expect("json");
        v["format"].as_u64()
    };
    let plain = p.root.join("plain.mpfull");
    save(&plain, &build(&p, &[tab(1, "Own", file(&own, true))], true).project);
    assert_eq!(format_in(&plain), Some(1));
    open(&p, &plain, SECRET).expect("the earlier form opens");

    let at = p.root.join("web.mpfull");
    save(&at, &build(&p, &[tab(1, "One", file(&one, true)), tab(2, "Two", file(&two, true)), tab(3, "Own", file(&own, true))], true).project);
    assert_eq!(format_in(&at), Some(2));
    let o = open(&p, &at, SECRET).expect("opens");
    let files: Vec<PathBuf> = o.project.tabs.iter().map(|t| match &t.recipe { Recipe::File(f) => PathBuf::from(&f.source.file.path), _ => panic!("a file") }).collect();
    let recipes: Vec<Option<String>> = files.iter().map(|f| std::fs::read_to_string(recipe_path(f)).ok()).collect();
    assert_eq!(recipes, [Some("page one".to_string()), Some("page two".to_string()), None]);
    assert_eq!(files[0].parent(), files[2].parent(), "tables of different names are together");
    drop(o);
    let _ = std::fs::remove_dir_all(&p.root);
}
