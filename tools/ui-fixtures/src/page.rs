//! The pages that Chromium loads: a case with the recording script, and the
//! page of a screenshot.

use std::path::Path;

use serde_json::Value;

use crate::case_files::{IMAGES, entries};

const SCRIPT: &str = include_str!("script.js");
/// Shows a case once its images have loaded.
const PICTURE_SCRIPT: &str = include_str!("picture.js");
/// What comes before the script's result in a dumped document.
const RESULT_START: &str = "id=\"html-ui-fixture\">";

/// The case `source` with the recording script after its `</html>`. The
/// parser puts the script last in the body, so the case's own text nodes stay
/// as they are.
pub fn recording_page(source: &str, request: &Value) -> String {
    let request = in_script(request);
    format!("{source}<script>const REQUEST = {request};\n{SCRIPT}</script>")
}

/// The JSON that the recording script left in the dumped document `dom`.
pub fn dumped_result(dom: &str) -> Result<&str, String> {
    dom.rfind(RESULT_START)
        .map(|start| &dom[start + RESULT_START.len()..])
        .and_then(|rest| rest.find("</script>").map(|end| &rest[..end]))
        .ok_or_else(|| "the recording script left no result (did the page load?)".to_owned())
}

/// The page of a case's screenshot. It loads the image files that cases find
/// beside them, and then replaces itself by the case.
pub fn picture_page(source: &str) -> Result<String, String> {
    let images: Vec<String> = entries(Path::new(IMAGES))?
        .iter()
        .filter_map(|image| Some(image.file_name()?.to_string_lossy().into_owned()))
        .collect();
    let (images, source) = (in_script(&images.into()), in_script(&source.into()));
    Ok(format!(
        "<!DOCTYPE html>\n<script>const IMAGES = {images}, SOURCE = {source};\n{PICTURE_SCRIPT}</script>\n"
    ))
}

/// `value` as JSON for a script element. It contains no `<`, so it cannot end
/// the element.
pub fn in_script(value: &Value) -> String {
    value.to_string().replace('<', "\\u003c")
}
