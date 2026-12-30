//! The picture of a case, taken by a browser of its own.
//!
//! The page is that of [`picture_page`](crate::page::picture_page). It loads
//! the images first and then becomes the case, so that Chromium paints the
//! case once, whatever the order in which its files arrive. It does not have
//! the recording script.

use std::{ffi::OsString, fs, path::PathBuf, process::Stdio};

use serde_json::json;

use crate::{
    chromium::Visit,
    image,
    session::{Session, WAIT_FOR_PICTURE},
    shared::{InputStep, MAX_PICTURE_SIZE, PictureView},
};

const COLOR_PROFILE: &str = "--force-color-profile=srgb";

/// The PNG of a screenshot that Chromium takes with `--screenshot`.
///
/// The window has exactly the size and scale of `view`, because for a
/// screenshot Chromium makes the viewport as large as the window.
pub fn screenshot(visit: Visit, view: &PictureView) -> Result<Vec<u8>, String> {
    let browser = second_browser(visit)?;
    let path = browser.join("picture.png");
    let mut output = OsString::from("--screenshot=");
    output.push(&path);
    let viewport = &view.viewport;
    let visit = Visit {
        browser: &browser,
        ..visit
    };
    visit.run(
        &[
            format!("--window-size={},{}", viewport.width, viewport.height).into(),
            format!("--force-device-scale-factor={}", viewport.scale).into(),
            COLOR_PROFILE.into(),
            output,
        ],
        Stdio::null(),
    )?;
    let png = fs::read(&path).map_err(|error| format!("Chromium left no screenshot: {error}"))?;
    check_size(&png, view)?;
    Ok(png)
}

/// The PNG of a screenshot that Chromium takes in a [`Session`] after `steps`.
pub fn screenshot_after(
    visit: Visit,
    view: &PictureView,
    steps: &[InputStep],
) -> Result<Vec<u8>, String> {
    let browser = second_browser(visit)?;
    let visit = Visit {
        browser: &browser,
        ..visit
    };
    let viewport = [view.viewport.width, view.viewport.height].map(|side| side as u64);
    let mut session = Session::open(visit, &[COLOR_PROFILE])?;
    // Not by the size of the window, which headless Chromium keeps at least
    // 500 px wide.
    session.send(
        "Emulation.setDeviceMetricsOverride",
        json!({
            "width": viewport[0], "height": viewport[1],
            "deviceScaleFactor": view.viewport.scale, "mobile": false,
        }),
    )?;
    session.navigate(visit.page)?;
    let shown = session.evaluate(WAIT_FOR_PICTURE)?;
    if shown != json!(viewport) {
        return Err(format!(
            "the viewport of the screenshot is {shown}, not {viewport:?}"
        ));
    }
    for step in steps {
        session.dispatch(step)?;
    }
    let shot = session.send("Page.captureScreenshot", json!({ "format": "png" }))?;
    session.close()?;
    let png = base64(shot["data"].as_str().ok_or("Chromium sent no screenshot")?)
        .ok_or("Chromium sent a screenshot that is not base64")?;
    check_size(&png, view)?;
    Ok(png)
}

/// Creates the directory of a case's second browser, beside that of the first.
fn second_browser(visit: Visit) -> Result<PathBuf, String> {
    let browser = visit.browser.with_extension("p");
    fs::create_dir(&browser).map_err(|error| format!("in {}: {error}", visit.page.display()))?;
    Ok(browser)
}

/// Fails if `png` does not have the size of `view` in pixels.
fn check_size(png: &[u8], view: &PictureView) -> Result<(), String> {
    let image = image::decode_png(png, MAX_PICTURE_SIZE)
        .map_err(|error| format!("the screenshot cannot be read: {error}"))?;
    let (width, height) = view.pixels;
    if (image.width, image.height) != (width, height) {
        return Err(format!(
            "the screenshot is {}x{}, not {width}x{height}",
            image.width, image.height
        ));
    }
    Ok(())
}

/// The bytes of standard, padded base64 text.
pub fn base64(text: &str) -> Option<Vec<u8>> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    for (index, chunk) in text.as_bytes().chunks(4).enumerate() {
        let last = index + 1 == text.len() / 4;
        let padding = chunk.iter().rev().take_while(|&&byte| byte == b'=').count();
        if padding > 2 || (padding > 0 && !last) {
            return None;
        }
        let mut value = 0u32;
        for &byte in &chunk[..4 - padding] {
            let digit = ALPHABET.iter().position(|&letter| letter == byte)?;
            value = value << 6 | digit as u32;
        }
        value <<= 6 * padding;
        bytes.extend_from_slice(&value.to_be_bytes()[1..4 - padding]);
    }
    Some(bytes)
}
