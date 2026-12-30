//! What the browser draws: the cases of the picture groups, and a few scenes
//! that `src/render/testing/` has for this and for the native tests.

use std::{collections::HashMap, fs, path::PathBuf};

use bevy_html_ui::testing::ui_common::*;
use serde_json::json;

use crate::Result;

/// The scenes. `lib.rs` draws them by these names.
const SCENES: [&str; 6] = ["depth", "atlas", "glyphs", "patched", "panel", "hud"];

/// What `--only` can name that is not drawn but checked in
/// [`browser_app`](crate::browser_app).
const APP_CHECKS: [&str; 6] = [
    "app-webgl2",
    "app-webgpu",
    "text",
    "fields",
    "touch",
    "stack",
];

pub struct Case {
    pub name: String,
    /// The JSON that the browser gets, the `CaseData` of `lib.rs`.
    pub source: Vec<u8>,
    /// The file and the view of a case with a picture. `None` for a scene.
    pub picture: Option<(PathBuf, PictureView)>,
}

impl Case {
    /// The size of what the browser draws, in pixels.
    pub fn size(&self) -> (u32, u32) {
        match (&self.picture, self.name.as_str()) {
            (Some((_, view)), _) => view.pixels,
            (None, "atlas") => (96, 96),
            (None, "glyphs") => (512, 512),
            (None, _) => (16, 16),
        }
    }
}

/// The cases that `only` names, or all of them.
pub fn cases_to_draw(only: Option<&str>) -> Result<Vec<Case>> {
    let mut list = Vec::new();
    if only.is_none_or(|s| s == "pictures") {
        list = picture_cases()?;
        if list.is_empty() {
            return Err("no picture cases".into());
        }
    }
    for name in SCENES {
        if only.is_none_or(|s| s == name) {
            list.push(Case {
                name: name.into(),
                source: serde_json::to_vec(&json!([name, [], {}, 0, 0, 1]))?,
                picture: None,
            });
        }
    }
    if list.is_empty() && !only.is_some_and(|only| APP_CHECKS.contains(&only)) {
        return Err("expected --only pictures|depth|atlas|glyphs|patched|panel|hud|app-webgl2|app-webgpu|text|fields|touch|stack".into());
    }
    Ok(list)
}

fn picture_cases() -> Result<Vec<Case>> {
    let mut list = Vec::new();
    for group in groups() {
        let dir = cases_dir().join(&group);
        let Some(view) = PictureView::of(&dir)? else {
            continue;
        };
        let viewport = view.viewport;
        let mut sheets = HashMap::new();
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "css") {
                sheets.insert(
                    path.file_name().unwrap().to_owned().into_string().unwrap(),
                    fs::read_to_string(path)?,
                );
            }
        }
        for case in cases(&group) {
            let source = serde_json::to_vec(&(
                fs::read_to_string(&case)?,
                sidecar(&case, "input")?,
                &sheets,
                viewport.width,
                viewport.height,
                viewport.scale,
            ))?;
            list.push(Case {
                name: case_name(&case),
                source,
                picture: Some((case, view)),
            });
        }
    }
    Ok(list)
}
