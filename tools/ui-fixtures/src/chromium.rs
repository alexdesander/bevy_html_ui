//! Starting Chromium. [`session`](crate::session) drives one that keeps
//! running.

use std::{
    ffi::OsString,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// The viewport that cases are recorded in. The recording script checks it.
pub const VIEWPORT: [u64; 2] = [800, 600];

/// The window for a viewport of 800x600. It is 87 px taller, for the toolbar
/// that headless Chromium keeps above the page.
pub const WINDOW_SIZE: &str = "--window-size=800,687";

/// The longest that one browser may take over a case.
pub const TIMEOUT: Duration = Duration::from_secs(30);

/// The version number from `chromium --version`, such as `158.0.8127.36`.
pub fn chromium_version(chromium: &Path) -> Result<String, String> {
    let output = Command::new(chromium)
        .arg("--version")
        .stderr(Stdio::null())
        .output()
        .map_err(|error| format!("cannot run {}: {error}", chromium.display()))?;
    let text = String::from_utf8_lossy(&output.stdout);
    text.split_whitespace()
        .find(|word| word.starts_with(|char: char| char.is_ascii_digit()))
        .map(str::to_owned)
        .ok_or_else(|| format!("no version in `{}`", text.trim()))
}

/// One visit of Chromium to a page.
#[derive(Clone, Copy)]
pub struct Visit<'a> {
    pub chromium: &'a Path,
    /// Holds the browser's profile and temporary files, so that the browser
    /// leaves nothing behind.
    pub browser: &'a Path,
    pub page: &'a Path,
}

impl Visit<'_> {
    /// Runs headless Chromium over the page with `args` until it exits.
    pub fn run(&self, args: &[OsString], stdout: Stdio) -> Result<(), String> {
        let page = self.page.display();
        let mut child = Command::new(self.chromium)
            .args(["--headless", "--disable-gpu", "--hide-scrollbars"])
            .args(args)
            .arg(profile(self.browser))
            .arg(file_url(self.page))
            .env("TMPDIR", self.browser)
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("cannot run {}: {error}", self.chromium.display()))?;
        let start = Instant::now();
        let status = loop {
            let status = child
                .try_wait()
                .map_err(|error| format!("in {page}: {error}"))?;
            if let Some(status) = status {
                break status;
            }
            if start.elapsed() > TIMEOUT {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("Chromium took longer than {TIMEOUT:?}"));
            }
            thread::sleep(Duration::from_millis(20));
        };
        if !status.success() {
            return Err(format!("Chromium failed: {status}"));
        }
        Ok(())
    }
}

/// The argument that puts the profile into the directory `browser`.
pub fn profile(browser: &Path) -> OsString {
    let mut argument = OsString::from("--user-data-dir=");
    argument.push(browser.join("profile"));
    argument
}

pub fn file_url(path: &Path) -> String {
    let mut url = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            url.push(char::from(byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}
