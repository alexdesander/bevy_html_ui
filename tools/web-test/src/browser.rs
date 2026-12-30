//! Chromium, with the page that draws the cases and runs the app.

use std::{fs, path::Path, process::Command, time::Duration};

use serde_json::json;

use crate::{Result, browser_app, cdp};

/// How the browser draws.
#[derive(Clone, Copy, PartialEq)]
pub enum Backend {
    WebGl2,
    WebGpu,
}

impl Backend {
    pub const ALL: [Backend; 2] = [Backend::WebGl2, Backend::WebGpu];

    /// The name on the command line, which is also that of the cargo feature.
    pub fn name(self) -> &'static str {
        match self {
            Backend::WebGl2 => "webgl2",
            Backend::WebGpu => "webgpu",
        }
    }
}

/// Starts Chromium with its profile and temporary files in `dir`.
fn start(dir: &Path, backend: Backend) -> Result<cdp::Browser> {
    let mut command = Command::new("chromium");
    command
        .args([
            "--headless",
            "--remote-debugging-pipe",
            "--enable-logging=stderr",
            "--disable-background-networking",
            "--enable-unsafe-swiftshader",
        ])
        .arg(format!("--user-data-dir={}", dir.join("profile").display()))
        .arg("about:blank")
        .stderr(fs::File::create(dir.with_extension("log"))?)
        .env("TMPDIR", dir);
    match backend {
        Backend::WebGpu => command.args([
            "--enable-unsafe-webgpu",
            "--enable-features=Vulkan",
            "--use-vulkan=swiftshader",
            "--use-angle=vulkan",
        ]),
        // Phones have two or more pixels per CSS px. The protocol's emulation
        // of a scale would leave the canvas's own pixels at one.
        Backend::WebGl2 => {
            command.args(["--force-device-scale-factor=2", "--window-size=1600,1200"])
        }
    };
    Ok(cdp::Browser::start(command, Duration::from_secs(600))?)
}

/// Draws the first `count` cases of the server at `url`, then runs the checks
/// of the app that `only` names.
pub fn visit(
    url: &str,
    dir: &Path,
    backend: Backend,
    count: usize,
    only: Option<&str>,
) -> Result<()> {
    let mut browser = start(dir, backend)?;
    let conn = &mut browser.connection;
    let session = conn.attach_to_page()?;
    conn.send("Page.enable", json!({}), Some(&session))?;
    conn.send("Page.navigate", json!({"url":url}), Some(&session))?;
    conn.wait_for("Page.loadEventFired")?;
    let webgpu = backend == Backend::WebGpu;
    let expression = format!(
        r#"import('/web_test.js').then(async m => {{
        await m.default({{module_or_path:"/web_test_bg.wasm"}});
        if ({count}) await Promise.race([m.run({webgpu},{count}), new Promise((_, reject) => {{ window.onerror = message => reject(Error(message)); window.onunhandledrejection = event => reject(event.reason); }})]);
        return true;
    }})"#
    );
    let response = conn.send(
        "Runtime.evaluate",
        json!({"expression":expression,"awaitPromise":true,"returnByValue":true}),
        Some(&session),
    )?;
    if response["result"]["value"] != true {
        return Err(format!("browser failed: {response}").into());
    }
    // Without cases, `only` names a check of the app.
    if only.is_none() || count == 0 {
        browser_app::check(conn, &session, only)?;
    }
    browser.close()?;
    Ok(())
}
