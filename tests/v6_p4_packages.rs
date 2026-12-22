//! v6 P4: the Python packages dialog's engine (list, add wheels offline, remove, plain errors).
use micro_parquet::python::packages::{add, collect_wheels, list, remove};
use std::io::Write;
use std::path::{Path, PathBuf};

struct Tmp(PathBuf);
impl Tmp {
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn tmp() -> Tmp {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let p = std::env::temp_dir().join(format!("p4-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    std::fs::create_dir_all(&p).unwrap();
    Tmp(p)
}

fn pack() -> Tmp {
    let d = tmp();
    let site = d.path().join("Lib").join("site-packages");
    std::fs::create_dir_all(site.join("numpy-1.0.dist-info")).unwrap();
    std::fs::write(site.join("numpy-1.0.dist-info").join("METADATA"), "Name: numpy\n").unwrap();
    std::fs::write(d.path().join("pack.json"), r#"{"format":1,"python":"3.12.8","platform":"win_amd64","libraries":{"numpy":"1.0"}}"#).unwrap();
    d
}

fn wheel(dir: &Path, file: &str, name: &str, ver: &str, requires: &[&str]) -> PathBuf {
    let p = dir.join(file);
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    z.start_file(format!("{name}/__init__.py"), o).unwrap();
    z.write_all(b"x = 1\n").unwrap();
    let mut meta = format!("Name: {name}\nVersion: {ver}\n");
    for r in requires {
        meta.push_str(&format!("Requires-Dist: {r}\n"));
    }
    z.start_file(format!("{name}-{ver}.dist-info/METADATA"), o).unwrap();
    z.write_all(meta.as_bytes()).unwrap();
    z.start_file(format!("{name}-{ver}.dist-info/RECORD"), o).unwrap();
    z.write_all(format!("{name}/__init__.py,,\n{name}-{ver}.dist-info/METADATA,,\n{name}-{ver}.dist-info/RECORD,,\n").as_bytes()).unwrap();
    z.finish().unwrap();
    p
}

#[test]
fn add_list_remove_and_dependencies() {
    let d = pack();
    let w = tmp();
    let a = wheel(w.path(), "alpha-1.2-py3-none-any.whl", "alpha", "1.2", &["beta>=1", "numpy", "win_only; sys_platform == 'linux'", "x; extra == 'test'"]);
    // beta is missing: named, nothing installed
    let e = add(d.path(), &[a.clone()]).unwrap_err().to_string();
    assert!(e.contains("beta"), "{e}");
    assert!(!e.contains("win_only") && !e.contains("numpy"), "{e}");
    assert!(list(d.path()).iter().all(|p| p.name == "numpy"));
    let b = wheel(w.path(), "beta-2.0-cp312-cp312-win_amd64.whl", "beta", "2.0", &[]);
    let done = add(d.path(), &collect_wheels(&[w.path().to_path_buf()]).unwrap()).unwrap();
    assert_eq!(done.installed.len(), 2);
    let l = list(d.path());
    assert!(l.iter().find(|p| p.name == "numpy").unwrap().in_pack);
    assert!(!l.iter().find(|p| p.name == "alpha").unwrap().in_pack);
    // beta is needed by alpha; numpy is the pack's
    assert!(remove(d.path(), "beta").unwrap_err().to_string().contains("alpha"));
    assert!(remove(d.path(), "numpy").unwrap_err().to_string().contains("pack"));
    remove(d.path(), "alpha").unwrap();
    remove(d.path(), "Beta").unwrap();
    assert_eq!(list(d.path()).len(), 1);
    assert!(!d.path().join("Lib/site-packages/alpha").exists());
    let _ = b;
}

#[test]
fn wrong_python_or_system_is_refused() {
    let d = pack();
    let w = tmp();
    for f in ["a-1-cp311-cp311-win_amd64.whl", "a-1-cp312-cp312-manylinux_2_17_x86_64.whl", "a-1-cp312-cp312-win32.whl"] {
        let p = wheel(w.path(), f, "a", "1", &[]);
        let e = add(d.path(), &[p]).unwrap_err().to_string();
        assert!(e.contains("not for Python 3.12"), "{f}: {e}");
    }
    let ok = wheel(w.path(), "a-1-cp310-abi3-win_amd64.whl", "a", "1", &[]);
    add(d.path(), &[ok]).unwrap();
}
