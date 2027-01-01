//! The only code in the app that uses the internet. It reads pages and PDFs of one site, www.bb.org.bd, over HTTPS, one
//! after the other with a pause between them, and only while a fetch the user started is running. Nothing about the user,
//! the computer or the project is sent.
//!
//! On Windows it goes through Windows' own web service (WinHTTP), so the office proxy and certificates are followed as set
//! by IT. Elsewhere it runs the system's `curl`.

use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Result};

use super::web::{full_address, HOST};

/// A general name: it says what kind of program asks and nothing about who runs it.
const AGENT: &str = "Mozilla/5.0 (compatible; data-reader/1.0)";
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

/// One request, as the system parts below carry it out.
struct Request {
    /// The address without `https://www.bb.org.bd`.
    path: String,
    body: Option<String>,
    /// Ask for the file from this byte on.
    from: usize,
}

enum Msg {
    Status(u32),
    Data(Vec<u8>),
    Done,
    /// The connection broke or never came up; the words are the system's own.
    Broken(String),
}

impl Source for Site {
    fn get(&self, url: &str, form: Option<(&str, &str)>, want: Want, stop: &dyn Fn() -> bool) -> Result<Vec<u8>> {
        let url = full_address(url)?;
        let path = url.strip_prefix(&format!("https://{HOST}")).unwrap_or("/").to_string();
        let body = form.map(|(k, v)| format!("{}={}", encode(k), encode(v)));
        let mut got: Vec<u8> = Vec::new();
        let mut reason = String::new();
        let mut silent = 0;
        for _ in 0..=RESUMES {
            self.wait_turn(stop)?;
            let before = got.len();
            match one(Request { path: path.clone(), body: body.clone(), from: before }, &mut got, stop)? {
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
    let (tx, rx) = channel();
    // On its own thread, so Cancel answers at once even while the site is silent; the thread ends at its own time limit.
    std::thread::Builder::new().name("bb-fetch".into()).spawn(move || system::run(&r, &tx)).map_err(|e| anyhow!("The download could not start: {e}"))?;
    let mut status = 0;
    loop {
        if stop() {
            bail!("stopped");
        }
        match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(Msg::Status(s)) => {
                status = s;
                match s {
                    200 => got.truncate(0),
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

#[cfg(not(windows))]
mod system {
    use super::*;
    use std::io::Read;
    use std::process::{Command, Stdio};

    pub fn run(r: &Request, tx: &Sender<Msg>) {
        let _ = match talk(r, tx) {
            Ok(()) => tx.send(Msg::Done),
            Err(e) => tx.send(Msg::Broken(e)),
        };
    }

    fn talk(r: &Request, tx: &Sender<Msg>) -> Result<(), String> {
        let mut c = Command::new("curl");
        // `-q`: no settings file of the user's. The answer's headers come first (`-i`), then the file.
        c.args(["-q", "-sS", "-i", "--http1.1", "--proto", "=https", "--connect-timeout", "20", "--speed-limit", "100", "--speed-time", "60", "--max-time", "900"]);
        c.args(["--suppress-connect-headers", "-A", AGENT]);
        if r.from > 0 {
            c.args(["-r", &format!("{}-", r.from)]);
        }
        if let Some(b) = &r.body {
            c.args(["--data-raw", b]);
        }
        c.args(["--url", &format!("https://{HOST}{}", r.path)]);
        let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("curl did not start: {e}"))?;
        let Some(mut out) = child.stdout.take() else { return Err("curl gave no output".into()) };
        let mut head: Option<Vec<u8>> = Some(Vec::new());
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = out.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            let mut data = buf[..n].to_vec();
            if let Some(h) = &mut head {
                h.extend_from_slice(&data);
                // "100 Continue" and the like stand before the real answer.
                let Some((status, rest)) = split_head(h) else { continue };
                data = rest;
                head = None;
                let _ = tx.send(Msg::Status(status));
            }
            if tx.send(Msg::Data(data)).is_err() {
                // Cancelled, or the answer was not wanted.
                let _ = child.kill();
                let _ = child.wait();
                return Ok(());
            }
        }
        let mut words = String::new();
        if let Some(mut e) = child.stderr.take() {
            let _ = e.read_to_string(&mut words);
        }
        let end = child.wait().map_err(|e| e.to_string())?;
        if end.success() { Ok(()) } else { Err(words.trim().to_string()) }
    }

    fn split_head(h: &[u8]) -> Option<(u32, Vec<u8>)> {
        let end = h.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
        let status = String::from_utf8_lossy(&h[..end]).split_whitespace().nth(1)?.parse().ok()?;
        if (100..200).contains(&status) { split_head(&h[end..]) } else { Some((status, h[end..].to_vec())) }
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Networking::WinHttp::*;

    /// A WinHTTP handle that closes itself.
    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle came from WinHTTP, is not null and is closed once.
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    fn handle(h: *mut c_void, what: &str) -> Result<Handle, String> {
        if h.is_null() { Err(last(what)) } else { Ok(Handle(h)) }
    }

    fn done(ok: i32, what: &str) -> Result<(), String> {
        if ok == 0 { Err(last(what)) } else { Ok(()) }
    }

    fn last(what: &str) -> String {
        // SAFETY: reads this thread's error number.
        let code = unsafe { GetLastError() };
        let words = match code {
            ERROR_WINHTTP_NAME_NOT_RESOLVED => "its address was not found",
            ERROR_WINHTTP_CANNOT_CONNECT => "no connection",
            ERROR_WINHTTP_TIMEOUT => "no answer in time",
            ERROR_WINHTTP_SECURE_FAILURE => "its certificate was not accepted",
            ERROR_WINHTTP_CONNECTION_ERROR => "the connection closed",
            _ => what,
        };
        format!("{words}, Windows error {code}")
    }

    pub fn run(r: &Request, tx: &Sender<Msg>) {
        let _ = match talk(r, tx) {
            Ok(()) => tx.send(Msg::Done),
            Err(e) => tx.send(Msg::Broken(e)),
        };
    }

    fn talk(r: &Request, tx: &Sender<Msg>) -> Result<(), String> {
        let (agent, host, path) = (wide(AGENT), wide(HOST), wide(&r.path));
        let verb = wide(if r.body.is_some() { "POST" } else { "GET" });
        let mut headers = String::new();
        if r.body.is_some() {
            headers.push_str("Content-Type: application/x-www-form-urlencoded\r\n");
        }
        if r.from > 0 {
            headers.push_str(&format!("Range: bytes={}-\r\n", r.from));
        }
        let headers = wide(&headers);
        let body = r.body.clone().unwrap_or_default();
        // SAFETY: every pointer passed is to a buffer that outlives the call, every length is that buffer's, text ends in a
        // zero, and each handle is checked before use and closed by `Handle`, the request before its connection and session.
        unsafe {
            let session = handle(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0), "Windows' web service did not open")?;
            done(WinHttpSetTimeouts(session.0, 20_000, 20_000, 30_000, 60_000), "the time limits were not set")?;
            let connection = handle(WinHttpConnect(session.0, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0), "no connection")?;
            let request = handle(WinHttpOpenRequest(connection.0, verb.as_ptr(), path.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE), "the request was not made")?;
            // The site's files are where its pages say. A redirect is an error, never followed.
            let never: u32 = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            done(WinHttpSetOption(request.0, WINHTTP_OPTION_REDIRECT_POLICY, &never as *const u32 as *const c_void, 4), "redirects were not turned off")?;
            let mut status = 0u32;
            for _ in 0..3 {
                let (h, n) = if headers.len() > 1 { (headers.as_ptr(), u32::MAX) } else { (null(), 0) };
                done(WinHttpSendRequest(request.0, h, n, body.as_ptr() as *const c_void, body.len() as u32, body.len() as u32, 0), "the request was not sent")?;
                done(WinHttpReceiveResponse(request.0, null_mut()), "no answer")?;
                status = number(request.0, WINHTTP_QUERY_STATUS_CODE).ok_or_else(|| last("the answer has no status"))?;
                if status != 407 || !sign_in_to_proxy(request.0) {
                    break;
                }
            }
            let _ = tx.send(Msg::Status(status));
            let length = number(request.0, WINHTTP_QUERY_CONTENT_LENGTH);
            let mut total = 0u32;
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let mut n = 0u32;
                done(WinHttpReadData(request.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut n), "the connection broke")?;
                if n == 0 {
                    break;
                }
                total += n;
                if tx.send(Msg::Data(buf[..n as usize].to_vec())).is_err() {
                    return Ok(());
                }
            }
            match length {
                Some(l) if total < l => Err("the connection closed early".into()),
                _ => Ok(()),
            }
        }
    }

    /// The Windows sign-in, for an office proxy that asks for one. It is given to the proxy only, never to the site.
    unsafe fn sign_in_to_proxy(request: *mut c_void) -> bool {
        let (mut supported, mut first, mut target) = (0u32, 0u32, 0u32);
        if WinHttpQueryAuthSchemes(request, &mut supported, &mut first, &mut target) == 0 || target != WINHTTP_AUTH_TARGET_PROXY {
            return false;
        }
        let Some(scheme) = [WINHTTP_AUTH_SCHEME_NEGOTIATE, WINHTTP_AUTH_SCHEME_NTLM].into_iter().find(|s| supported & s != 0) else { return false };
        WinHttpSetCredentials(request, WINHTTP_AUTH_TARGET_PROXY, scheme, null(), null(), null_mut()) != 0
    }

    unsafe fn number(request: *mut c_void, what: u32) -> Option<u32> {
        let (mut v, mut size) = (0u32, 4u32);
        let ok = WinHttpQueryHeaders(request, what | WINHTTP_QUERY_FLAG_NUMBER, null(), &mut v as *mut u32 as *mut c_void, &mut size, null_mut());
        (ok != 0).then_some(v)
    }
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
