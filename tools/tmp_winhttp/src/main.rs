#![allow(dead_code)]
mod pdf_publications {
    #[derive(Debug, Clone)]
    pub struct PdfTextBox { pub page: usize, pub x: f64, pub y: f64, pub text: String, pub w: f64, pub size: f64 }
}
mod bb_data;
use bb_data::{net::*, web};
fn main() {
    let s = Site::default();
    let t = std::time::Instant::now();
    let page = s.get("/en/index.php/monetaryactivity/treasury", Some(("date_picker", "October, 2026")), Want::Page, &|| false);
    match &page { Ok(d) => println!("PAGE {} bytes, auctions {:?}", d.len(), web::auctions(&String::from_utf8_lossy(d)).map(|(a, l)| (a.len(), a.first().map(|a| a.issue_date), l))), Err(e) => println!("PAGE ERR {e:#}") }
    println!("{:?}", t.elapsed());
    match s.get("/econdata/provisionalwrem/premittances.pdf", None, Want::Pdf, &|| false) { Ok(d) => println!("PDF {} bytes", d.len()), Err(e) => println!("PDF ERR {e:#}") }
    println!("{:?}", t.elapsed());
    println!("MISSING {:?}", s.get("/no/such.pdf", None, Want::Pdf, &|| false).map(|d| d.len()));
    let c = std::time::Instant::now();
    println!("CANCEL {:?} {:?}", s.get("/en/index.php", None, Want::Page, &|| c.elapsed().as_millis() > 1050).map(|d| d.len()), c.elapsed());
}
