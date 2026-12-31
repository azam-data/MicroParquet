//! v6 P1: the Python pack is found, checked and explained; nothing else touches Python.

use micro_parquet::python::pack::REQUIRED_LIBRARIES;
use micro_parquet::python::{check_in, message, PackStatus, PACK_FORMAT};
use std::path::Path;

fn exe_name() -> &'static str {
    if cfg!(windows) { "python.exe" } else { "bin/python3" }
}

fn manifest(python: &str, drop: Option<&str>, format: u32) -> String {
    let libs: Vec<String> = REQUIRED_LIBRARIES
        .iter()
        .filter(|l| Some(**l) != drop)
        .map(|l| format!("\"{}\": \"1.0\"", l))
        .collect();
    format!(
        "{{\"format\": {}, \"python\": \"{}\", \"platform\": \"win_amd64\", \"libraries\": {{{}}}}}",
        format, python, libs.join(", ")
    )
}

fn make_pack(dir: &Path, json: &str, with_exe: bool) {
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(dir.join("pack.json"), json).unwrap();
    if with_exe {
        std::fs::write(dir.join(exe_name()), b"x").unwrap();
    }
}

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("v6p1_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn p1_a_good_pack_is_ready_and_has_no_message() {
    let d = tmp("good");
    make_pack(&d, &manifest("3.12.8", None, PACK_FORMAT), true);
    let s = check_in(&d);
    assert!(matches!(s, PackStatus::Ready { .. }), "{:?}", s);
    assert!(message(&s).is_none());
}

#[test]
fn p1_a_missing_folder_says_where_to_unpack_and_that_the_rest_works() {
    let d = tmp("none");
    let s = check_in(&d);
    if cfg!(windows) {
        let m = message(&s).expect("a message");
        assert!(m.contains("not installed") && m.contains(&d.display().to_string()), "{m}");
        assert!(m.contains("ask IT") || m.contains("Ask IT"), "{m}");
        assert!(m.contains("works without it"), "{m}");
    } else {
        assert_eq!(s, PackStatus::Unsupported);
    }
}

#[test]
fn p1_other_python_version_other_format_and_missing_pieces_are_refused_in_words() {
    let d = tmp("v311");
    make_pack(&d, &manifest("3.11.9", None, PACK_FORMAT), true);
    let s = check_in(&d);
    assert_eq!(s, PackStatus::WrongVersion { found: "3.11.9".into() });
    let m = message(&s).unwrap();
    assert!(m.contains("3.11.9") && m.contains("3.12"), "{m}");

    let d = tmp("fmt");
    make_pack(&d, &manifest("3.12.8", None, PACK_FORMAT + 1), true);
    assert!(message(&check_in(&d)).unwrap().contains("another version of the app"));

    let d = tmp("noexe");
    make_pack(&d, &manifest("3.12.8", None, PACK_FORMAT), false);
    assert!(message(&check_in(&d)).unwrap().contains("python.exe is missing"));

    let d = tmp("nopandas");
    make_pack(&d, &manifest("3.12.8", Some("pandas"), PACK_FORMAT), true);
    assert!(message(&check_in(&d)).unwrap().contains("pandas"));

    let d = tmp("nojson");
    std::fs::create_dir_all(&d).unwrap();
    assert!(message(&check_in(&d)).unwrap().contains("pack.json is missing"));

    let d = tmp("badjson");
    make_pack(&d, "not json", true);
    assert!(message(&check_in(&d)).unwrap().contains("cannot be read"));
}

#[test]
fn p1_a_python_that_cannot_start_gives_a_message_for_it() {
    let err = micro_parquet::python::probe_version(Path::new("/no/such/python.exe")).unwrap_err().to_string();
    assert!(err.contains("could not start") && err.contains("Ask IT"), "{err}");
}

#[test]
fn p1_python_is_started_from_src_python_only() {
    fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(Path::new("src"), &mut files);
    let mut bad = Vec::new();
    for f in files {
        let s = f.to_string_lossy().replace('\\', "/");
        if s.starts_with("src/python/") || s.contains("tests") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        if text.contains("python.exe") || text.contains("python::probe_version") {
            bad.push(s);
        }
    }
    assert!(bad.is_empty(), "Python must only be reached through src/python: {:?}", bad);
}

#[test]
fn p1_python_is_not_looked_for_at_start_up() {
    // the app's own start code never calls the pack check
    for f in ["src/main.rs", "src/app.rs", "src/headless.rs", "src/bin/pivotry.rs"] {
        let t = std::fs::read_to_string(f).unwrap();
        assert!(!t.contains("python::check"), "{f} must not check Python at start-up");
    }
}

#[test]
fn p1_a_pack_without_the_statistics_libraries_is_ready_and_their_import_error_says_how_to_get_them() {
    use micro_parquet::python::pack::with_addon_hint;
    for gone in ["scipy", "statsmodels", "scikit-learn"] {
        assert!(!REQUIRED_LIBRARIES.contains(&gone), "{gone}");
    }
    for module in ["sklearn", "scipy.stats", "statsmodels"] {
        let m = with_addon_hint(format!("Python stopped at line 1 of the script: ModuleNotFoundError: No module named '{module}'"));
        assert!(m.contains("statistics add-on") && m.contains("Add from folder"), "{m}");
    }
    let other = "ModuleNotFoundError: No module named 'plotly'".to_string();
    assert_eq!(with_addon_hint(other.clone()), other);
}
