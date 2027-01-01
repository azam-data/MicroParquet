//! Pages that build their tables with scripts are opened in the browser that is on the computer (Edge on Windows, else Chrome), out of
//! sight, and read after the scripts have run. It runs with an empty profile of its own: none of the user's sign-ins, history or
//! extensions. The app itself never runs anything of a page.

use crate::jobs::JobCtx;
use anyhow::{anyhow, bail, Context, Result};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long a page may take.
const LONGEST: Duration = Duration::from_secs(90);
const LARGEST: u64 = 128 * 1024 * 1024;
/// How much of the page's own time its scripts get, in milliseconds; waiting for the network does not count.
const SCRIPTS_MS: u32 = 15_000;

pub trait Browser {
    /// The page's HTML after its scripts have run.
    fn page(&self, url: &str, ctx: &JobCtx) -> Result<String>;
}

/// The browser found on this computer, or the one given.
#[derive(Debug, Default)]
pub struct Installed(pub Option<PathBuf>);

impl Browser for Installed {
    fn page(&self, url: &str, ctx: &JobCtx) -> Result<String> {
        let Some(program) = self.0.clone().or_else(find) else {
            bail!("It needs Microsoft Edge or Google Chrome, and neither was found on this computer.");
        };
        // the address starts with http, so it is never read as a switch of the browser
        let url = super::net::Address::parse(url)?.full();
        let profile = Profile::new()?;
        run(&program, &url, &profile.0, ctx)
    }
}

/// The empty profile; it is deleted at the end.
struct Profile(PathBuf);

impl Profile {
    fn new() -> Result<Profile> {
        let at = std::env::temp_dir().join(format!("web_page_{}_{:x}", std::process::id(), chrono::Utc::now().timestamp_micros()));
        std::fs::create_dir(&at).with_context(|| format!("The folder {} could not be made", at.display()))?;
        Ok(Profile(at))
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        // the browser lets go of its files a moment after it ends
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn run(program: &Path, url: &str, profile: &Path, ctx: &JobCtx) -> Result<String> {
    let mut c = Command::new(program);
    c.args(["--headless=new", "--disable-gpu", "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync", "--mute-audio", "--disable-component-update", "--disable-background-networking"]);
    c.arg(format!("--user-data-dir={}", profile.display()));
    c.arg(format!("--virtual-time-budget={SCRIPTS_MS}"));
    c.args(["--window-size=1600,4000", "--dump-dom", url]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // no console window
    }
    let name = program.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| anyhow!("The browser ({name}) did not start: {e}. IT may have blocked it for other programs."))?;
    let Some(out) = child.stdout.take() else { bail!("The browser gave no answer.") };
    let reader = std::thread::spawn(move || {
        let mut all = Vec::new();
        out.take(LARGEST + 1).read_to_end(&mut all).map(|_| all)
    });
    let start = Instant::now();
    let mut stop = |why: anyhow::Error| {
        let _ = child.kill();
        let _ = child.wait();
        Err(why)
    };
    while !reader.is_finished() {
        if let Err(e) = ctx.check() {
            return stop(e);
        }
        if start.elapsed() > LONGEST {
            return stop(anyhow!("The page was not ready after {} seconds.", LONGEST.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // it ends by itself a moment after the page is handed over; stopped hard, parts of it could stay behind
    let handed = Instant::now();
    while matches!(child.try_wait(), Ok(None)) && handed.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
    let all = reader.join().map_err(|_| anyhow!("The browser gave no answer."))?.context("The browser stopped answering")?;
    if all.len() as u64 > LARGEST {
        bail!("The page is too large.");
    }
    let page = String::from_utf8_lossy(&all).into_owned();
    if page.trim().is_empty() {
        bail!("The browser sent nothing back. IT may have turned this use of it off.");
    }
    // the browser's own page for "no connection"
    if page.contains("id=\"main-frame-error\"") {
        bail!("The browser could not open the page. Check the address and the internet connection.");
    }
    Ok(page)
}

/// Edge, then Chrome, where their installers put them.
fn find() -> Option<PathBuf> {
    places().into_iter().find(|p| p.is_file())
}

#[cfg(windows)]
fn places() -> Vec<PathBuf> {
    let roots: Vec<PathBuf> = ["ProgramFiles(x86)", "ProgramFiles", "LocalAppData"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect();
    ["Microsoft\\Edge\\Application\\msedge.exe", "Google\\Chrome\\Application\\chrome.exe"].iter().flat_map(|p| roots.iter().map(move |r| r.join(p))).collect()
}

#[cfg(target_os = "macos")]
fn places() -> Vec<PathBuf> {
    ["/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"].iter().map(PathBuf::from).collect()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn places() -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    ["microsoft-edge", "google-chrome", "chromium", "chromium-browser"].iter().flat_map(|n| dirs.iter().map(move |d| d.join(n))).collect()
}
