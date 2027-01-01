//! Reads pages and PDFs of one site, www.bb.org.bd, over HTTPS, one after the other with a pause between them, and only while a
//! fetch the user started is running. The requests themselves are made by `web_import::net`.

use std::sync::mpsc::RecvTimeoutError;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{bail, Result};

use super::web::{full_address, HOST};
use crate::web_import::net::{start, Address, Msg, Request};

const LARGEST: usize = 32 * 1024 * 1024;
const PAUSE: Duration = Duration::from_secs(1);
/// How often a broken download is taken up again where it stopped.
const RESUMES: usize = 5;

/// What a page or file must be; a refusal by the site comes as an ordinary page, so the status alone says nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    Page,
    Pdf,
}

/// Where pages come from: the site, or saved pages in a test.
pub trait Source {
    /// Reads an address. `form` is one field to send with it, for a page that asks for a month.
    fn get(&self, url: &str, form: Option<(&str, &str)>, want: Want, stop: &dyn Fn() -> bool) -> Result<Vec<u8>>;
}

/// The site gave no answer at all: asking for the next report would end the same way.
#[derive(Debug)]
pub struct Unreachable(pub String);
impl std::fmt::Display for Unreachable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Unreachable {}

#[derive(Default)]
pub struct Site {
    last: Mutex<Option<Instant>>,
}

impl Source for Site {
    fn get(&self, url: &str, form: Option<(&str, &str)>, want: Want, stop: &dyn Fn() -> bool) -> Result<Vec<u8>> {
        let url = full_address(url)?;
        let at = Address::parse(&url)?;
        let form = form.map(|(k, v)| format!("{}={}", encode(k), encode(v)));
        let mut got: Vec<u8> = Vec::new();
        let mut reason = String::new();
        let mut silent = 0;
        for _ in 0..=RESUMES {
            self.wait_turn(stop)?;
            let before = got.len();
            match one(Request { at: at.clone(), form: form.clone(), from: before }, &mut got, stop)? {
                None => {
                    check(&got, want)?;
                    return Ok(got);
                }
                Some(r) => reason = r,
            }
            // Nothing at all came, twice: trying on would only keep the user waiting.
            silent = if got.is_empty() { silent + 1 } else { 0 };
            if silent == 2 {
                break;
            }
        }
        Err(Unreachable(format!("{HOST} could not be reached or stopped answering. Check the internet connection, or ask IT whether this app may open {HOST}. ({reason})")).into())
    }
}

impl Site {
    fn wait_turn(&self, stop: &dyn Fn() -> bool) -> Result<()> {
        loop {
            if stop() {
                bail!("stopped");
            }
            let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
            if last.is_none_or(|t| t.elapsed() >= PAUSE) {
                *last = Some(Instant::now());
                return Ok(());
            }
            drop(last);
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Carries out one request and adds what comes to `got`. `Some`: it broke off, with the reason.
fn one(r: Request, got: &mut Vec<u8>, stop: &dyn Fn() -> bool) -> Result<Option<String>> {
    let from = r.from;
    let rx = start(r)?;
    let mut status = 0;
    loop {
        if stop() {
            bail!("stopped");
        }
        match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(Msg::Head { status: s, .. }) => {
                status = s;
                match s {
                    200 => got.clear(),
                    206 if from > 0 => {}
                    407 => bail!("The office proxy asked for a sign-in that this app cannot give. Ask IT to allow {HOST} for it."),
                    403 => bail!("{HOST} refused the request."),
                    404 => bail!("{HOST} no longer has this file."),
                    _ => bail!("{HOST} answered with an error ({s})."),
                }
            }
            Ok(Msg::Data(d)) => {
                got.extend_from_slice(&d);
                if got.len() > LARGEST {
                    bail!("A file on {HOST} is larger than {} MB and was not taken.", LARGEST / 1024 / 1024);
                }
            }
            Ok(Msg::Done) if status != 0 => return Ok(None),
            Ok(Msg::Done) => return Ok(Some("no answer".into())),
            Ok(Msg::Broken(why)) => return Ok(Some(why)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(Some("the connection closed".into())),
        }
    }
}

/// Whether what came is what was asked for. The site's firewall answers a refusal as an ordinary page.
pub fn check(data: &[u8], want: Want) -> Result<()> {
    let start = String::from_utf8_lossy(&data[..data.len().min(4096)]).to_string();
    if start.contains("Request Rejected") || start.contains("The requested URL was rejected") {
        bail!("{HOST} refused the request.");
    }
    match want {
        Want::Pdf if !data.starts_with(b"%PDF") => bail!("{HOST} sent something else in place of the PDF."),
        Want::Pdf if !String::from_utf8_lossy(&data[data.len().saturating_sub(2048)..]).contains("%%EOF") => bail!("The PDF from {HOST} is cut short."),
        Want::Page if !start.to_lowercase().contains("<html") => bail!("{HOST} sent something else in place of the page."),
        _ => Ok(()),
    }
}

/// A form value as it is sent ("November, 2026").
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_that_looks_like_a_page_is_told_as_a_refusal() {
        let refusal = b"<html><head><title>Request Rejected</title></head><body>The requested URL was rejected.</body></html>";
        for want in [Want::Page, Want::Pdf] {
            let e = check(refusal, want).map_err(|e| e.to_string());
            assert_eq!(e, Err("www.bb.org.bd refused the request.".into()));
        }
        assert!(check(b"%PDF-1.7 ... %%EOF", Want::Pdf).is_ok());
        assert!(check(b"%PDF-1.7 ...", Want::Pdf).is_err(), "a PDF cut short");
        assert!(check(b"<html></html>", Want::Pdf).is_err());
    }

    #[test]
    fn nothing_but_the_one_site_is_read() {
        for bad in ["https://example.com/a.pdf", "https://www.bb.org.bd.example.com/a.pdf", "//example.com/a.pdf", "file:///etc/passwd", "https://www.bb.org.bd/a\r\nX: y"] {
            assert!(Site::default().get(bad, None, Want::Pdf, &|| false).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_month_is_sent_as_a_form_value() {
        assert_eq!(encode("November, 2026"), "November%2C+2026");
    }
}
