#![allow(dead_code)]
mod jobs { pub struct JobCtx; impl JobCtx { pub fn check(&self) -> anyhow::Result<()> { Ok(()) } } }
mod web {
    #[path = "../../../../src/web_import/net.rs"] pub mod net;
    #[path = "../../../../src/web_import/browser.rs"] pub mod browser;
    pub mod html { pub fn short(s: &str) -> String { s.into() } }
}
use web::{browser::{Browser, Installed}, net::{Internet, Source}};
fn main() {
    let c = jobs::JobCtx;
    let mut bad = false;
    for u in ["https://www.bb.org.bd/en/index.php/econdata/exchangerate", "http://github.com/", "http://127.0.0.1:8123/", "https://www.bb.org.bd.invalid/"] {
        let t = std::time::Instant::now();
        match Internet.get(u, &c) {
            Ok(a) => println!("PLAIN {u} -> {} {} {} bytes, tables {}, {:?}", a.url, a.kind, a.data.len(), String::from_utf8_lossy(&a.data).matches("<table").count(), t.elapsed()),
            Err(e) => { println!("PLAIN {u}: {e:#}"); bad |= !u.contains("invalid"); }
        }
    }
    let t = std::time::Instant::now();
    match Installed(None).page("http://127.0.0.1:8123/", &c) {
        Ok(p) => { println!("BROWSER {} bytes, {:?}, filled {}", p.len(), t.elapsed(), p.contains("<td>133.27</td>")); bad |= !p.contains("<td>133.27</td>"); }
        Err(e) => { println!("BROWSER: {e:#}"); bad = true; }
    }
    let left = std::fs::read_dir(std::env::temp_dir()).map(|d| d.flatten().filter(|f| f.file_name().to_string_lossy().starts_with("web_page_")).count());
    println!("profiles left {left:?}");
    if bad { std::process::exit(1) }
}
