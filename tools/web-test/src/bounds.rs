//! How far a picture may be from Chromium's in a browser.
//!
//! `tests/ui/exceptions-web.txt` replaces some of the bounds that
//! `tests/ui/exceptions.txt` has for the native renderer.

use std::collections::HashSet;

use bevy_html_ui::testing::ui_common::*;

use crate::Result;

/// Fails if a picture is beyond its bound, or if a line of the web's bounds is
/// not valid: it may allow at most twice of what the native one allows, and a
/// picture has at most one.
pub fn check(pictures: &[PictureDifference]) -> Result<()> {
    let native = exceptions();
    let mut lines: Vec<_> = native.lines().collect();
    let mut overridden = HashSet::new();
    for line in include_str!("../../../tests/ui/exceptions-web.txt").lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let name = line
            .strip_prefix("picture ")
            .and_then(|s| s.split_once(' '))
            .ok_or("invalid web exception")?
            .0;
        if !overridden.insert(name) {
            return Err(format!("duplicate web exception for {name}").into());
        }
        let prefix = format!("picture {name} ");
        let entry = lines.iter_mut().find(|old| old.starts_with(&prefix));
        let web = bound(line)?;
        let native = match &entry {
            Some(old) => bound(old)?,
            None => PictureBound::DEFAULT,
        };
        if web.percent > native.percent * 2. || web.difference > native.difference.saturating_mul(2)
        {
            return Err(format!("web bound exceeds twice the native bound for {name}").into());
        }
        match entry {
            Some(old) => *old = line,
            None => lines.push(line),
        }
    }
    Ok(check_pictures(pictures, &lines.join("\n"))?)
}

/// The bound in the line of an exception: `picture <name> <percent>/<difference>`.
fn bound(line: &str) -> Result<PictureBound> {
    let (percent, difference) = line
        .split_whitespace()
        .nth(2)
        .and_then(|b| b.split_once('/'))
        .ok_or("invalid picture bound")?;
    Ok(PictureBound {
        percent: percent.parse()?,
        difference: difference.parse()?,
    })
}
