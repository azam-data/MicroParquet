//! The promise that a saved file keeps opening (docs/file-format.md).
//!
//! `tests/fixtures/file_format/<format>/` holds files as the app of that format saved them (made-up data). Every format from the
//! first release to the current one has a folder, and every folder must open for ever with nothing lost. When a saved shape
//! changes, these tests fail and say what to do.
//!
//! Until the first release there is one folder, for the current format, written again with
//! `UPDATE_FORMAT_FILES=1 cargo test --test v6_file_format write_the_sample_files` (MicroParquet edition).

#[path = "file_format/sample.rs"]
mod sample;

use anyhow::Result;
use micro_parquet::file_format::{self as ff, Formats, Upgrade, CURRENT, FIRST_RELEASE};
use micro_parquet::models::{IngestionConfig, PortablePaths, TransformStep};
use micro_parquet::project::{self, keep_older_copy, load_project, Project, Recipe};
use micro_parquet::settings::Settings;
use micro_parquet::steps_lang::log::{load_recipe_file, save_recipe_file};
use micro_parquet::steps_lang::syntax::{read_calls, Call};
use micro_parquet::{blueprint, dq, packs, pdf_publications, sort_lists, tool_runs};
use polars::prelude::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const HELP: &str = "The shape of a saved file changed. docs/file-format.md says what to do: before the first release raise CURRENT and write the samples again; after it, also add an upgrade step.";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/file_format")
}

fn folders() -> Vec<u32> {
    let mut v: Vec<u32> = std::fs::read_dir(root()).expect("the sample files").flatten().map(|e| e.file_name().to_string_lossy().parse().expect("a folder is named by its format")).collect();
    v.sort_unstable();
    v
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_format_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("folder");
    d
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).expect("JSON")
}

fn value<T: serde::Serialize>(t: &T) -> Value {
    serde_json::to_value(t).expect("JSON")
}

/// The first place where two JSON values differ (`extra_ok`: the new one may say more).
fn differs(old: &Value, new: &Value, extra_ok: bool, at: &str) -> Option<String> {
    match (old, new) {
        (Value::Object(a), Value::Object(b)) => {
            if let Some(k) = b.keys().find(|k| !extra_ok && !a.contains_key(*k)) {
                return Some(format!("{at}/{k} is new"));
            }
            a.iter().find_map(|(k, v)| match b.get(k) {
                Some(w) => differs(v, w, extra_ok, &format!("{at}/{k}")),
                None => Some(format!("{at}/{k} is lost")),
            })
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a.iter().zip(b).enumerate().find_map(|(i, (v, w))| differs(v, w, extra_ok, &format!("{at}/{i}"))),
        _ => (old != new).then(|| format!("{at}: {old} became {new}")),
    }
}

fn same(old: &Value, new: &Value, what: &str) {
    if let Some(d) = differs(old, new, false, "") {
        panic!("{what}: {d}. {HELP}");
    }
}

fn kept(old: &Value, new: &Value, what: &str) {
    if let Some(d) = differs(old, new, true, "") {
        panic!("{what}: {d}. This file has no format number: keep reading the old shape. See docs/file-format.md.");
    }
}

/// The names of the files of one edition.
fn editions() -> &'static [&'static str] {
    if cfg!(feature = "banking") {
        &["", "_banking"]
    } else {
        &[""]
    }
}

#[test]
fn write_the_sample_files() {
    if std::env::var_os("UPDATE_FORMAT_FILES").is_none() {
        return;
    }
    assert!(cfg!(feature = "banking"), "write the samples with the MicroParquet edition: it holds the banking steps too");
    let dir = root().join(CURRENT.to_string());
    assert!(FIRST_RELEASE.is_none() || !dir.exists(), "format {CURRENT} has its samples; a released format's samples are never written again");
    if FIRST_RELEASE.is_none() {
        // nothing is released: only the current format is kept
        for f in folders() {
            std::fs::remove_dir_all(root().join(f.to_string())).expect("removed");
        }
    }
    std::fs::create_dir_all(&dir).expect("folder");
    for e in ["", "_banking"] {
        let banking = !e.is_empty();
        project::write_project(&dir.join(format!("project{e}.mpproj")), &sample::project(banking)).expect("written");
        save_recipe_file(&sample::recipe(banking), &dir.join(format!("recipe{e}.pivlog"))).expect("written");
        for (n, r) in sample::runs(banking).iter().enumerate() {
            tool_runs::save_run_with(&dir.join(format!("runs{e}")), &format!("run{n}"), r, Vec::new(), Vec::new()).expect("written");
        }
    }
    project::write_project(&dir.join("small.mpproj"), &sample::small()).expect("written");
    std::fs::write(dir.join("loans.csv"), sample::LOANS_CSV).expect("written");
    std::fs::write(dir.join("blueprint.json"), blueprint::to_json(&sample::dashboard(true), &sample::blueprint_tabs()).expect("text")).expect("written");
    for (n, c) in sample::charts().iter().enumerate() {
        micro_parquet::charts::library::save_chart(&dir.join("charts"), &format!("chart{n}"), c).expect("written");
    }
    packs::save_pack(&dir.join("packs"), &sample::pack()).expect("written");
    // the files with no format number
    sample::settings().save(&dir).expect("written");
    let write = |name: &str, v: &Value| std::fs::write(dir.join(name), serde_json::to_string_pretty(v).expect("text")).expect("written");
    write("loans.schema.json", &value(&sample::recipe(false).optional_ingestion_schema));
    for (n, r) in sample::pdf_recipes().iter().enumerate() {
        write(&format!("pdf_recipe{n}.json"), &value(r));
    }
    sort_lists::save_list(&dir.join("sort_lists"), &sample::sort_list()).expect("written");
    dq::save_ruleset(&dir.join("dq_rules"), &sample::dq_rules()).expect("written");
}

#[test]
fn every_format_since_the_first_release_has_its_samples() {
    let want: Vec<u32> = (Formats::APP.oldest..=CURRENT).collect();
    assert_eq!(folders(), want, "tests/fixtures/file_format has one folder per format that opens. {HELP}");
}

#[test]
fn a_saved_project_and_its_recipe_open_with_nothing_lost() {
    for f in folders() {
        for e in editions() {
            let dir = root().join(f.to_string());
            let path = dir.join(format!("project{e}.mpproj"));
            let before = std::fs::read(&path).expect("the sample");
            let p = load_project(&path).unwrap_or_else(|x| panic!("format {f}: {x:#}. {HELP}"));
            assert_eq!(p.upgraded_from, (f < CURRENT).then_some(f));
            // what the upgrade made of the file is all there after it is read, and nothing was filled in by a default
            let mut upgraded = read(&path);
            Formats::APP.upgrade_project(&mut upgraded).expect("upgrades");
            let back: Value = serde_json::from_str(&p.to_json().expect("text")).expect("JSON");
            same(&upgraded, &back, &format!("project{e}.mpproj of format {f}"));
            // a step whose name is not known any more would be kept, but never run
            for s in &p.tabs[0].steps {
                assert!(!matches!(s.inner(), TransformStep::Unavailable { .. }), "format {f}: the step {s:?} is not known any more. {HELP}");
            }
            assert_eq!(std::fs::read(&path).expect("the sample"), before, "reading a project never writes to it");
            // the recipe file holds the same steps, brought up to date by its own upgrade
            let r = load_recipe_file(&dir.join(format!("recipe{e}.pivlog"))).unwrap_or_else(|x| panic!("format {f}: {x:#}. {HELP}"));
            same(&value(&p.tabs[0].steps), &value(&r.steps), &format!("the steps of recipe{e}.pivlog of format {f}"));
            assert!(r.optional_ingestion_schema.is_some() && r.enforce_balance_control && r.summary.len() == 1);
        }
    }
}

#[test]
fn charts_runs_packs_and_blueprints_open_with_nothing_lost() {
    for f in folders() {
        let dir = root().join(f.to_string());
        let mut charts = 0;
        for e in editions() {
            let p = load_project(&dir.join(format!("project{e}.mpproj"))).expect("opens");
            let mut runs = 0;
            // the project's own charts and runs were saved as files too: both ways of upgrading must agree
            for t in &p.tabs {
                match &t.recipe {
                    Recipe::Chart(c) => {
                        let (_, spec) = micro_parquet::charts::library::load_chart(&dir.join("charts").join(format!("{}.json", t.key))).expect("opens");
                        same(&value(&c.spec), &value(&spec), &format!("{} of format {f}", t.key));
                        charts += 1;
                    }
                    Recipe::Run(r) => {
                        let saved = tool_runs::load_run(&dir.join(format!("runs{e}")), &t.key).expect("opens");
                        same(&value(&r.run), &value(&saved.run), &format!("{}{e} of format {f}", t.key));
                        runs += 1;
                    }
                    Recipe::File(_) => {}
                }
            }
            assert!(runs >= 9, "{runs} runs");
            if e.is_empty() {
                let bp = blueprint::parse(&std::fs::read_to_string(dir.join("blueprint.json")).expect("the sample")).expect("opens");
                let mut d = p.dashboard.clone().expect("a dashboard");
                d.templates.clear();
                for page in &mut d.pages {
                    page.background = None;
                    page.slots.clear();
                    page.items.iter_mut().for_each(|i| i.slot = None);
                }
                same(&value(&d), &value(&bp.dashboard), &format!("blueprint.json of format {f}"));
                let pack = packs::load_pack(&dir.join("packs"), "Monthly").expect("opens");
                same(&value(&p.tabs[0].steps), &value(&pack.inputs[0].steps), &format!("the pack's steps of format {f}"));
                assert!(pack.inputs[0].schema.is_some() && pack.items.len() == 3);
            }
        }
        assert!(charts > 10, "{charts} charts");
    }
}

#[test]
fn files_without_a_format_number_keep_everything_they_say() {
    for f in folders() {
        let dir = root().join(f.to_string());
        let (s, message) = Settings::load(&dir);
        assert!(message.is_none(), "format {f}: {message:?}");
        kept(&read(&dir.join("settings.json")), &value(&s), "settings.json");
        let schema: IngestionConfig = serde_json::from_value(read(&dir.join("loans.schema.json"))).expect("a schema");
        kept(&read(&dir.join("loans.schema.json")), &value(&schema), "loans.schema.json");
        for n in 0..3 {
            let path = dir.join(format!("pdf_recipe{n}.json"));
            let r = pdf_publications::load_recipe(&path).unwrap_or_else(|e| panic!("format {f}: {e:#}"));
            kept(&read(&path), &value(&r), &format!("pdf_recipe{n}.json"));
        }
        let (lists, problems) = sort_lists::load_lists(&dir.join("sort_lists"));
        assert!(problems.is_empty() && lists == vec![sample::sort_list()], "format {f}: {problems:?}");
        let rules = dq::load_ruleset(&copied(&dir.join("dq_rules"), "dq"), "Monthly").expect("opens");
        kept(&read(&dir.join("dq_rules/Monthly.json")), &value(&rules), "dq_rules/Monthly.json");
    }
}

/// A copy of a folder's files, for a loader that also writes its own sample there.
fn copied(from: &Path, name: &str) -> PathBuf {
    let to = temp(name);
    for e in std::fs::read_dir(from).expect("folder").flatten() {
        std::fs::copy(e.path(), to.join(e.file_name())).expect("copied");
    }
    to
}

#[test]
fn an_older_project_gives_the_same_numbers() {
    for f in folders() {
        let dir = root().join(f.to_string());
        let out = temp(&format!("small{f}"));
        let paths = PortablePaths { root_dir: out.clone(), macros_dir: out.join("m"), schemas_dir: out.join("s"), curves_dir: out.join("c"), buckets_file: out.join("b.json"), temp_dir: out.join("temp") };
        std::fs::create_dir_all(&paths.temp_dir).expect("folder");
        let files = project::export_project_headless(&dir.join("small.mpproj"), &out.join("tables"), &paths).unwrap_or_else(|e| panic!("format {f}: {e:#}"));
        assert_eq!(files.len(), 3, "{files:?}");
        let read = |name: &str| {
            let p = files.iter().find(|p| p.to_string_lossy().contains(name)).expect("the table");
            LazyFrame::scan_parquet(p, Default::default()).expect("parquet").collect().expect("reads")
        };
        let sum = |df: &DataFrame, col: &str| df.column(col).expect("column").f64().expect("numbers").sum().expect("a sum");
        assert_eq!((read("loans").height(), sum(&read("loans"), "Balance")), (3, 600.0), "the filter leaves out the negative balance");
        let pivot = read("pivot");
        let col = |df: &DataFrame, n: usize| -> Vec<f64> { df.get_columns()[n].f64().expect("numbers").into_no_null_iter().collect() };
        assert_eq!(col(&pivot, 1), vec![400.0, 200.0], "{pivot}");
        assert_eq!(col(&pivot, 2), vec![7.0, 9.0], "the rate is weighted by the balance: (100 x 10 + 300 x 6) / 400. {pivot}");
        assert_eq!(read("chart").height(), 2);
        std::fs::remove_dir_all(&out).ok();
    }
}

// ------------------------------------------------------------------------------------------- the rules themselves

fn rename_report(v: &mut Value) -> Result<()> {
    if let Some(m) = v.as_object_mut() {
        if let Some(x) = m.remove("sent_tabs") {
            m.insert("report_tabs".into(), x);
        }
    }
    Ok(())
}

fn rename_chart_title(v: &mut Value) -> Result<()> {
    for t in v.get_mut("tabs").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(spec) = t.pointer_mut("/recipe/spec").and_then(Value::as_object_mut) {
            if let Some(x) = spec.remove("heading") {
                spec.insert("title".into(), x);
            }
        }
    }
    Ok(())
}

fn no_line(_: &mut Call) -> Result<()> {
    Ok(())
}

fn rename_command(c: &mut Call) -> Result<()> {
    if c.command == "Table.Where" {
        c.command = "Table.Filter".into();
    }
    Ok(())
}

/// Two changes after a first release: a project field renamed, then a chart field and a command.
const TWO: &[Upgrade] = &[Upgrade { to: CURRENT + 1, project: rename_report, recipe_line: no_line }, Upgrade { to: CURRENT + 2, project: rename_chart_title, recipe_line: rename_command }];

fn later() -> Formats<'static> {
    Formats { oldest: CURRENT, current: CURRENT + 2, upgrades: TWO }
}

#[test]
fn a_format_without_its_upgrade_step_stops_the_build() {
    // `file_format` runs this same check while the app is compiled
    assert_eq!(ff::problem(FIRST_RELEASE, CURRENT, ff::UPGRADES), None);
    assert_eq!(ff::problem(Some(CURRENT), CURRENT, &[]), None, "the release itself needs no upgrade");
    assert_eq!(ff::problem(Some(CURRENT), CURRENT + 2, TWO), None);
    for (first, current, upgrades) in [(Some(CURRENT), CURRENT + 1, &TWO[..0]), (Some(CURRENT), CURRENT + 2, &TWO[..1]), (Some(CURRENT), CURRENT + 1, &TWO[1..]), (Some(CURRENT + 1), CURRENT, &TWO[..0]), (None, CURRENT, TWO)] {
        assert!(ff::problem(first, current, upgrades).is_some(), "{first:?} to {current} with {} upgrades", upgrades.len());
    }
}

#[test]
fn upgrades_run_in_order_and_a_file_that_does_not_open_is_refused_in_plain_words() {
    let old = |f: u32| json!({"project_version": f, "sent_tabs": ["t1"], "tabs": [{"recipe": {"kind": "chart", "spec": {"heading": "Mix"}}}]});
    let mut v = old(CURRENT);
    assert_eq!(later().upgrade_project(&mut v).expect("upgrades"), CURRENT);
    assert_eq!(v, json!({"project_version": CURRENT + 2, "report_tabs": ["t1"], "tabs": [{"recipe": {"kind": "chart", "spec": {"title": "Mix"}}}]}));
    // only the steps after the file's own format run
    let mut v = old(CURRENT + 1);
    later().upgrade_project(&mut v).expect("upgrades");
    assert!(v.get("sent_tabs").is_some() && v.pointer("/tabs/0/recipe/spec/title").is_some());
    // before the first release, from a newer version, or with no number
    let refused = |v: Value| format!("{:#}", later().upgrade_project(&mut v.clone()).expect_err("refused"));
    assert_eq!(refused(old(CURRENT - 1)), ff::older_message());
    assert_eq!(refused(old(CURRENT + 3)), ff::newer_message());
    assert_eq!(refused(json!({"tabs": []})), ff::older_message());
    // a part of a project in a file of its own is upgraded by the same step
    let mut chart = json!({"heading": "Mix"});
    later().upgrade_part(ff::Part::Chart, &mut chart, CURRENT).expect("upgrades");
    assert_eq!(chart, json!({"title": "Mix"}));
    // and a recipe line by its own
    let mut call = read_calls("Table.Where(Prev, [])").expect("reads").remove(0);
    later().upgrade_line(&mut call, CURRENT).expect("upgrades");
    assert_eq!(call.command, "Table.Filter");
}

#[test]
fn saving_over_an_older_project_keeps_a_copy_of_it() {
    let dir = temp("copy");
    let path = dir.join("Loans.mpproj");
    let old = Project::default().to_json().expect("text");
    std::fs::write(&path, &old).expect("written");
    // the app's own save of a file of its own format makes no copy
    project::write_project(&path, &Project::default()).expect("saved");
    assert_eq!(std::fs::read_dir(&dir).expect("folder").count(), 1);
    // a later version saves over it: the old file stays, byte for byte, and a second one does not replace the first
    for name in ["Loans (before update).mpproj", "Loans (before update 2).mpproj"] {
        let copy = keep_older_copy(&path, &later()).expect("copied").expect("a copy");
        assert_eq!(copy, dir.join(name));
        assert_eq!(std::fs::read_to_string(&copy).expect("reads"), old);
    }
    assert_eq!(keep_older_copy(&dir.join("New.mpproj"), &later()).expect("nothing to copy"), None);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_chart_run_pack_or_blueprint_of_a_newer_version_is_refused() {
    let dir = copied(&root().join(CURRENT.to_string()).join("charts"), "newer");
    let newer = |path: &Path| {
        let mut v = read(path);
        v[ff::FORMAT_KEY] = json!(CURRENT + 1);
        std::fs::write(path, v.to_string()).expect("written");
        v.to_string()
    };
    let says = |e: anyhow::Error| assert!(format!("{e:#}").contains(&ff::newer_message()), "{e:#}");
    newer(&dir.join("chart0.json"));
    says(micro_parquet::charts::library::load_chart(&dir.join("chart0.json")).expect_err("refused"));
    tool_runs::save_run_with(&dir, "r", &sample::runs(false)[0], Vec::new(), Vec::new()).expect("saved");
    newer(&dir.join("r.json"));
    says(tool_runs::load_run(&dir, "r").expect_err("refused"));
    packs::save_pack(&dir, &sample::pack()).expect("saved");
    newer(&dir.join("Monthly.json"));
    says(packs::load_pack(&dir, "Monthly").expect_err("refused"));
    let bp = dir.join("bp.json");
    std::fs::write(&bp, blueprint::to_json(&sample::dashboard(true), &sample::blueprint_tabs()).expect("text")).expect("written");
    says(blueprint::parse(&newer(&bp)).expect_err("refused"));
    std::fs::remove_dir_all(&dir).ok();
}
