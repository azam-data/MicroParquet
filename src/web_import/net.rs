//! The only code in the app that uses the internet. It downloads the page or file at an address the user typed, and in MicroParquet
//! Bangladesh Bank's reports (`bb_data::net` sets the rules for that one site), and only when the user asks. Nothing about the user, the computer or the project is sent,
//! and no sign-in is given to a website.
//!
//! On Windows it goes through Windows' own web service (WinHTTP), so the office proxy and certificates are followed as set by IT.
//! Elsewhere it runs the system's `curl`.

use crate::jobs::JobCtx;
use anyhow::{anyhow, bail, Result};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

/// A general name: it says what kind of program asks and nothing about who runs it.
const AGENT: &str = "Mozilla/5.0 (compatible; data-reader/1.0)";
const LARGEST: usize = 64 * 1024 * 1024;
const MOST_REDIRECTS: usize = 6;

/// What came from an address.
#[derive(Clone, Debug, Default)]
pub struct Answer {
    /// Where it came from in the end.
    pub url: String,
    /// What the website calls it ("text/html; charset=utf-8").
    pub kind: String,
    pub data: Vec<u8>,
}

/// Where pages come from: the internet, or saved pages in a test.
pub trait Source {
    fn get(&self, url: &str, ctx: &JobCtx) -> Result<Answer>;
}

/// An address in its parts. Only http and https.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub secure: bool,
    /// Without the port.
    pub host: String,
    pub port: Option<u16>,
    /// With the question part, never empty.
    pub path: String,
}

impl Address {
    /// Reads what was typed or pasted. Without "https://" in front it is added.
    pub fn parse(text: &str) -> Result<Address> {
        let t = text.trim();
        if t.is_empty() {
            bail!("Type or paste the address of a web page.");
        }
        let (secure, rest) = match t.split_once("://") {
            Some((s, r)) if s.eq_ignore_ascii_case("https") => (true, r),
            Some((s, r)) if s.eq_ignore_ascii_case("http") => (false, r),
            Some((s, _)) if s.bytes().all(|b| b.is_ascii_alphanumeric()) => bail!("Only addresses that start with https:// or http:// can be read."),
            _ => (true, t),
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (place, path) = rest.split_at(end);
        let bad = || anyhow!("\"{}\" is not a web address. Copy it from your browser's address bar.", super::html::short(t));
        if place.contains('@') {
            bail!("This address has a name or password in it. Take that part out: pages behind a sign-in can't be read.");
        }
        let (host, port) = match place.rsplit_once(':') {
            Some((h, p)) => (h, Some(p.parse::<u16>().ok().filter(|p| *p > 0).ok_or_else(bad)?)),
            None => (place, None),
        };
        // one word is a computer of the office's own network, "localhost" too
        let fine = |h: &str| !h.is_empty() && h.split('.').all(|p| !p.is_empty() && !p.starts_with('-') && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        if !fine(host) || (!t.contains("://") && !host.contains('.') && port.is_none()) {
            return Err(bad());
        }
        let path = path.split('#').next().unwrap_or("");
        let mut out = String::with_capacity(path.len() + 1);
        if !path.starts_with('/') {
            out.push('/');
        }
        for b in path.bytes() {
            match b {
                b' ' | b'"' | b'<' | b'>' | b'\\' | b'^' | b'`' | b'{' | b'|' | b'}' | 0x80.. => out.push_str(&format!("%{b:02X}")),
                0x21..=0x7E => out.push(b as char),
                _ => return Err(bad()),
            }
        }
        Ok(Address { secure, host: host.to_ascii_lowercase(), port, path: out })
    }

    pub fn full(&self) -> String {
        let port = self.port.map(|p| format!(":{p}")).unwrap_or_default();
        format!("{}://{}{port}{}", if self.secure { "https" } else { "http" }, self.host, self.path)
    }

    /// Where a redirect leads.
    fn join(&self, to: &str) -> Result<Address> {
        let to = to.trim();
        let root = || { let f = self.full(); f.strip_suffix(self.path.as_str()).unwrap_or(&f).to_string() };
        let next = if to.contains("://") && !to.starts_with(['/', '?']) {
            Address::parse(to)?
        } else if let Some(r) = to.strip_prefix("//") {
            Address::parse(&format!("{}://{r}", if self.secure { "https" } else { "http" }))?
        } else if to.starts_with('/') {
            Address::parse(&format!("{}{to}", root()))?
        } else {
            let path = self.path.split('?').next().unwrap_or("/");
            let folder = if to.starts_with('?') { path } else { path.rfind('/').map_or("/", |p| &path[..=p]) };
            Address::parse(&format!("{}{folder}{to}", root()))?
        };
        if self.secure && !next.secure {
            bail!("{} sends this page on to an address that is not secure, so it was not followed.", self.host);
        }
        Ok(next)
    }
}

#[derive(Default)]
pub struct Internet;

/// One request, as the system parts below carry it out.
pub(crate) struct Request {
    pub at: Address,
    /// A form to send with it, already encoded.
    pub form: Option<String>,
    /// Ask for the file from this byte on.
    pub from: usize,
}

pub(crate) enum Msg {
    Head { status: u32, kind: String, to: String },
    Data(Vec<u8>),
    Done,
    /// The connection broke or never came up; the words are the system's own.
    Broken(String),
}

enum Came {
    Answer(Answer),
    Sent(String),
    Broken(String),
}

impl Source for Internet {
    fn get(&self, url: &str, ctx: &JobCtx) -> Result<Answer> {
        let mut at = Address::parse(url)?;
        let mut again = true;
        for _ in 0..=MOST_REDIRECTS {
            loop {
                match one(&at, ctx)? {
                    Came::Answer(a) => return Ok(a),
                    Came::Sent(to) => {
                        at = at.join(&to)?;
                        break;
                    }
                    // a connection that fell away is tried once more
                    Came::Broken(_) if again => again = false,
                    Came::Broken(why) => bail!("{} could not be reached or stopped answering. Check the address and the internet connection, or ask IT whether this app may open it. ({why})", at.host),
                }
            }
        }
        bail!("{} keeps sending this page on to another address.", at.host)
    }
}

/// Carries a request out. Redirects are not followed.
pub(crate) fn start(r: Request) -> Result<Receiver<Msg>> {
    let (tx, rx) = channel();
    // On its own thread, so Cancel answers at once even while the site is silent; the thread ends at its own time limit.
    std::thread::Builder::new().name("web-page".into()).spawn(move || {
        let _ = match system::run(&r, &tx) {
            Ok(()) => tx.send(Msg::Done),
            Err(e) => tx.send(Msg::Broken(e)),
        };
    }).map_err(|e| anyhow!("The download could not start: {e}"))?;
    Ok(rx)
}

fn one(at: &Address, ctx: &JobCtx) -> Result<Came> {
    let rx = start(Request { at: at.clone(), form: None, from: 0 })?;
    let host = &at.host;
    let mut answer: Option<Answer> = None;
    loop {
        ctx.check()?;
        match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(Msg::Head { status, kind, to }) => match status {
                200..=299 => answer = Some(Answer { url: at.full(), kind, data: Vec::new() }),
                301 | 302 | 303 | 307 | 308 if !to.is_empty() => return Ok(Came::Sent(to)),
                401 => bail!("This page asks for a sign-in. Pages behind a sign-in can't be read."),
                403 | 429 => bail!("{host} refused to send this page to the app ({status})."),
                404 | 410 => bail!("{host} has no page at this address."),
                407 => bail!("The office proxy asked for a sign-in that this app cannot give. Ask IT to allow {host} for it."),
                _ => bail!("{host} answered with an error ({status})."),
            },
            Ok(Msg::Data(d)) => {
                if let Some(a) = &mut answer {
                    a.data.extend_from_slice(&d);
                    if a.data.len() > LARGEST {
                        bail!("What stands at this address is larger than {} MB and was not taken.", LARGEST / 1024 / 1024);
                    }
                }
            }
            Ok(Msg::Done) => return Ok(answer.map_or_else(|| Came::Broken("no answer".into()), Came::Answer)),
            Ok(Msg::Broken(why)) => return Ok(Came::Broken(why)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(Came::Broken("the connection closed".into())),
        }
    }
}

#[cfg(not(windows))]
mod system {
    use super::*;
    use std::io::Read;
    use std::process::{Command, Stdio};

    pub fn run(r: &Request, tx: &Sender<Msg>) -> Result<(), String> {
        let mut c = Command::new("curl");
        // `-q`: no settings file of the user's. The answer's headers come first (`-i`), then the page. Redirects are followed above.
        c.args(["-q", "-sS", "-i", "-g", "--http1.1", "--proto", "=http,https", "--connect-timeout", "20", "--speed-limit", "100", "--speed-time", "60", "--max-time", "900"]);
        c.args(["--suppress-connect-headers", "-A", AGENT]);
        if r.from > 0 {
            c.args(["-r", &format!("{}-", r.from)]);
        } else {
            c.arg("--compressed");
        }
        if let Some(f) = &r.form {
            c.args(["--data-raw", f]);
        }
        c.args(["--url", &r.at.full()]);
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
                let Some((msg, rest)) = split_head(h) else { continue };
                data = rest;
                head = None;
                let _ = tx.send(msg);
            }
            if tx.send(Msg::Data(data)).is_err() {
                // cancelled, or the answer was not wanted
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

    /// The answer's headers and what follows them. "100 Continue" and the like stand before the real answer.
    fn split_head(h: &[u8]) -> Option<(Msg, Vec<u8>)> {
        let end = h.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
        let text = String::from_utf8_lossy(&h[..end]);
        let status: u32 = text.split_whitespace().nth(1)?.parse().ok()?;
        if (100..200).contains(&status) {
            return split_head(&h[end..]);
        }
        let named = |name: &str| text.lines().filter_map(|l| l.split_once(':')).find(|(n, _)| n.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_string()).unwrap_or_default();
        Some((Msg::Head { status, kind: named("content-type"), to: named("location") }, h[end..].to_vec()))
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

    pub fn run(r: &Request, tx: &Sender<Msg>) -> Result<(), String> {
        let at = &r.at;
        let (agent, host, path) = (wide(AGENT), wide(&at.host), wide(&at.path));
        let verb = wide(if r.form.is_some() { "POST" } else { "GET" });
        let mut headers = String::new();
        if r.form.is_some() {
            headers.push_str("Content-Type: application/x-www-form-urlencoded\r\n");
        }
        if r.from > 0 {
            headers.push_str(&format!("Range: bytes={}-\r\n", r.from));
        }
        let headers = wide(&headers);
        let form = r.form.as_deref().unwrap_or("");
        let port = at.port.unwrap_or(if at.secure { INTERNET_DEFAULT_HTTPS_PORT } else { INTERNET_DEFAULT_HTTP_PORT });
        // SAFETY: every pointer passed is to a buffer that outlives the call, every length is that buffer's, text ends in a
        // zero, and each handle is checked before use and closed by `Handle`, the request before its connection and session.
        unsafe {
            let session = handle(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0), "Windows' web service did not open")?;
            done(WinHttpSetTimeouts(session.0, 20_000, 20_000, 30_000, 60_000), "the time limits were not set")?;
            let connection = handle(WinHttpConnect(session.0, host.as_ptr(), port, 0), "no connection")?;
            let flags = if at.secure { WINHTTP_FLAG_SECURE } else { 0 };
            let request = handle(WinHttpOpenRequest(connection.0, verb.as_ptr(), path.as_ptr(), null(), null(), null(), flags), "the request was not made")?;
            set(&request, WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER, "redirects were not turned off")?;
            // the Windows sign-in of the person is never given to a website by itself
            set(&request, WINHTTP_OPTION_AUTOLOGON_POLICY, WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH, "the sign-in was not turned off")?;
            let mut status = 0u32;
            for _ in 0..3 {
                let (h, n) = if headers.len() > 1 { (headers.as_ptr(), u32::MAX) } else { (null(), 0) };
                let body = if form.is_empty() { null() } else { form.as_ptr() as *const c_void };
                done(WinHttpSendRequest(request.0, h, n, body, form.len() as u32, form.len() as u32, 0), "the request was not sent")?;
                done(WinHttpReceiveResponse(request.0, null_mut()), "no answer")?;
                status = number(request.0, WINHTTP_QUERY_STATUS_CODE).ok_or_else(|| last("the answer has no status"))?;
                if status != 407 || !sign_in_to_proxy(request.0) {
                    break;
                }
            }
            let _ = tx.send(Msg::Head { status, kind: words(request.0, WINHTTP_QUERY_CONTENT_TYPE), to: words(request.0, WINHTTP_QUERY_LOCATION) });
            let length = number(request.0, WINHTTP_QUERY_CONTENT_LENGTH);
            let mut total = 0u32;
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let mut n = 0u32;
                done(WinHttpReadData(request.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut n), "the connection broke")?;
                if n == 0 {
                    break;
                }
                total = total.saturating_add(n);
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

    unsafe fn set(request: &Handle, option: u32, value: u32, what: &str) -> Result<(), String> {
        done(WinHttpSetOption(request.0, option, &value as *const u32 as *const c_void, 4), what)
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

    /// A header's words; empty when the answer does not have it.
    unsafe fn words(request: *mut c_void, what: u32) -> String {
        let mut buf = vec![0u16; 8192];
        let mut size = (buf.len() * 2) as u32;
        let ok = WinHttpQueryHeaders(request, what, null(), buf.as_mut_ptr() as *mut c_void, &mut size, null_mut());
        if ok == 0 { String::new() } else { String::from_utf16_lossy(buf.get(..size as usize / 2).unwrap_or(&[])) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_read_as_typed_or_refused() {
        let full = |t: &str| Address::parse(t).map(|a| a.full()).map_err(|e| e.to_string());
        assert_eq!(full(" www.bb.org.bd/en/index.php#top ").as_deref(), Ok("https://www.bb.org.bd/en/index.php"));
        assert_eq!(full("HTTP://Intranet:8080?a=b c").as_deref(), Ok("http://intranet:8080/?a=b%20c"));
        assert_eq!(full("https://a.com/caf\u{e9}").as_deref(), Ok("https://a.com/caf%C3%A9"));
        for bad in ["", "hello", "file:///etc/passwd", "ftp://a.com", "https://", "https://user:pw@a.com", "https://a.com:99999/", "https://a b.com", "https://-a.com", "https://a.com/x\r\nHost: y", "javascript:alert(1)"] {
            assert!(full(bad).is_err(), "{bad}: {:?}", full(bad));
        }
    }

    #[test]
    fn a_redirect_leads_to_the_right_place_and_never_to_an_unsafe_one() {
        let at = Address::parse("https://a.com/x/y?z=1").expect("address");
        for (to, full) in [("/p", "https://a.com/p"), ("p?q=//r", "https://a.com/x/p?q=//r"), ("?z=2", "https://a.com/x/y?z=2"), ("//b.com/p", "https://b.com/p"), ("https://b.com", "https://b.com/"), ("/l?to=http://c.com", "https://a.com/l?to=http://c.com")] {
            assert_eq!(at.join(to).map(|a| a.full()).map_err(|e| e.to_string()).as_deref(), Ok(full), "{to}");
        }
        assert!(at.join("http://a.com/p").is_err());
        assert!(at.join("file:///etc/passwd").is_err());
    }
}
