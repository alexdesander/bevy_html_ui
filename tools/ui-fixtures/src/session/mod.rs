//! A browser that the recorder drives over the Chrome DevTools Protocol (see
//! [`cdp`]).
//!
//! It runs with classic scrollbars, which take space in the layout, and
//! without smooth scrolling.
//!
//! # Time
//!
//! Time stands still in its pages. Before the case loads, the `Animation`
//! domain sets the playback rate of the document's timeline to 0. So every
//! animation and transition stays at the time it started at, which is 0 for
//! those of the load. A `wait MS` step adds exactly `MS` to the `currentTime`
//! of each running one, and leaves a paused one alone.
//!
//! Values are then sampled at exact times that do not depend on frames.
//! Virtual time (`Emulation.setVirtualTimePolicy`) would advance in frames, at
//! times of their own, and start transitions at the next frame. A timeline
//! that does not play at rate 1 also keeps animations off the compositor, so
//! screenshots show the same values.

mod input;
mod keys;

#[cfg(test)]
pub use keys::key_event;

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

use crate::{
    cdp,
    chromium::{TIMEOUT, Visit, WINDOW_SIZE, file_url, profile},
};

/// Resolves to the recording script's result once the load event is over.
const WAIT_FOR_RESULT: &str = "new Promise((resolve) => {
    const poll = () => window.htmlUiResult === undefined ? setTimeout(poll, 10) : resolve(window.htmlUiResult);
    poll();
})";

/// Resolves after two frames. Chromium updates hover and sends `scroll`
/// events once per frame.
pub const FRAMES: &str =
    "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))";

/// Resolves to the size of the viewport once the page of a screenshot has
/// become its case and the case's fonts have loaded. The case holds no
/// `<script>`, so the page's own script is gone by then.
pub const WAIT_FOR_PICTURE: &str = "new Promise((resolve) => {
    const poll = () => document.readyState === 'complete' && document.querySelector('script') === null
        ? document.fonts.ready.then(() => resolve([innerWidth, innerHeight]))
        : setTimeout(poll, 10);
    poll();
})";

/// The width of a scrollbar as Chromium draws it.
const SCROLLBAR_PROBE: &str = "(() => {
    const probe = document.createElement('div');
    probe.style.cssText = 'overflow: scroll; width: 100px; height: 100px';
    document.body.append(probe);
    const width = probe.offsetWidth - probe.clientWidth;
    probe.remove();
    return width;
})()";

/// The width of Chromium's classic scrollbars, in px.
const CLASSIC_SCROLLBAR: u64 = 15;

pub struct Session {
    browser: cdp::Browser,
    /// The page's id in the protocol.
    id: String,
    /// The mouse buttons that are held, as the protocol's `buttons`.
    buttons: u64,
}

impl Session {
    /// Starts Chromium on a blank page with a viewport of 800x600 and `args`.
    /// Fails if the scrollbars it draws there are not classic ones.
    pub fn open(visit: Visit, args: &[&str]) -> Result<Session, String> {
        let mut command = Command::new(visit.chromium);
        command
            .args([
                "--headless",
                "--disable-gpu",
                "--remote-debugging-pipe",
                "--disable-features=OverlayScrollbar",
                "--disable-smooth-scrolling",
            ])
            .args([WINDOW_SIZE, "--force-device-scale-factor=1"])
            .args(args)
            .arg(profile(visit.browser))
            .arg("about:blank")
            .env("TMPDIR", visit.browser)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut browser = cdp::Browser::start(command, TIMEOUT)?;
        let id = browser.connection.attach_to_page()?;
        let mut session = Session {
            browser,
            id,
            buttons: 0,
        };
        let width = session.evaluate(SCROLLBAR_PROBE)?;
        if width != CLASSIC_SCROLLBAR {
            return Err(format!(
                "Chromium draws scrollbars {width} px wide, not classic 15 px ones: refusing to record"
            ));
        }
        // The page gets focus events as in a window that has focus, whatever
        // the desktop does.
        session.send(
            "Emulation.setFocusEmulationEnabled",
            json!({ "enabled": true }),
        )?;
        session.send("Page.enable", json!({}))?;
        session.send("Animation.enable", json!({}))?;
        session.send("Animation.setPlaybackRate", json!({ "playbackRate": 0 }))?;
        Ok(session)
    }

    /// Sends a command to the page and returns its result.
    pub fn send(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.browser.connection.send(method, params, Some(&self.id))
    }

    /// Loads `page` and waits for its load event.
    pub fn navigate(&mut self, page: &Path) -> Result<(), String> {
        // The animations of the last page no longer resolve.
        self.browser.connection.animations.clear();
        self.send("Page.navigate", json!({ "url": file_url(page) }))?;
        self.browser.connection.wait_for("Page.loadEventFired")?;
        Ok(())
    }

    /// The value of `expression` in the page. Waits for it if it is a promise.
    pub fn evaluate(&mut self, expression: &str) -> Result<Value, String> {
        let result = self.send(
            "Runtime.evaluate",
            json!({ "expression": expression, "returnByValue": true, "awaitPromise": true }),
        )?;
        if let Some(details) = result.get("exceptionDetails") {
            let error = details["exception"]["description"]
                .as_str()
                .or(details["text"].as_str())
                .unwrap_or("an exception");
            return Err(format!("the page threw: {error}"));
        }
        Ok(result["result"]["value"].clone())
    }

    /// The JSON that the recording script leaves after the load.
    pub fn result(&mut self) -> Result<String, String> {
        let json = self.evaluate(WAIT_FOR_RESULT)?;
        let json = json.as_str().ok_or("the recording script left no result")?;
        Ok(json.to_owned())
    }

    /// What the recording script found since its last call, with the elements
    /// at `point` if there is one.
    pub fn record_step(&mut self, point: Option<[f32; 2]>) -> Result<Value, String> {
        let point = match point {
            Some([x, y]) => format!("[{x}, {y}]"),
            None => "null".to_owned(),
        };
        let json = self.evaluate(&format!("htmlUiStep({point})"))?;
        let json = json.as_str().ok_or("the recording script gave no step")?;
        serde_json::from_str(json).map_err(|error| format!("bad step from the script: {error}"))
    }

    pub fn close(self) -> Result<(), String> {
        self.browser.close()
    }
}
