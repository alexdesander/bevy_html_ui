//! Recording one case: its fixture, and its picture if its group has
//! pictures.

use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use crate::{
    case_files::read,
    chromium::{VIEWPORT, Visit, WINDOW_SIZE, file_url},
    fixture::{fixture, scripted_node},
    page::{dumped_result, picture_page, recording_page},
    screenshot::{screenshot, screenshot_after},
    session::{FRAMES, Session},
    shared::{InputStep, PictureView, SCROLLBARS, STEPS, TREE_ONLY, input_steps, points, sidecar},
    step_lines::step_lines,
    values::list,
};

/// What was recorded for a case.
pub struct Recorded {
    pub fixture: String,
    /// The PNG file of a case in a picture group.
    pub picture: Option<Vec<u8>>,
}

/// Records `case` with a browser that visits `visit.page`.
///
/// Writes the page, and creates the directory `visit.browser`.
pub fn record(case: &Path, visit: Visit, version: &str) -> Result<Recorded, String> {
    let case = Case::read(case)?;
    let io = |error: std::io::Error| format!("in {}: {error}", visit.page.display());
    fs::write(visit.page, recording_page(&case.source, &case.request())).map_err(io)?;
    fs::create_dir(visit.browser).map_err(io)?;

    let fixture = if case.driven {
        record_in_session(&case, visit, version)?
    } else {
        case.fixture(&dump_result(visit)?, visit.page, version)?
    };

    let picture = match &case.view {
        Some(view) => {
            fs::write(visit.page, picture_page(&case.source)?).map_err(io)?;
            Some(if case.driven {
                screenshot_after(visit, view, &case.steps)?
            } else {
                screenshot(visit, view)?
            })
        }
        None => None,
    };
    Ok(Recorded { fixture, picture })
}

/// A case with the content of the files beside it.
struct Case {
    source: String,
    props: Vec<String>,
    selectors: Vec<String>,
    points: Vec<[f64; 2]>,
    steps: Vec<InputStep>,
    /// The viewport of its picture, in a picture group.
    view: Option<PictureView>,
    /// Whether its group's fixtures have no boxes.
    tree_only: bool,
    /// Whether it is recorded in a [`Session`], with classic scrollbars,
    /// because it has steps or its group is about scrollbars. Any other case
    /// is recorded with `--dump-dom`.
    driven: bool,
}

impl Case {
    fn read(case: &Path) -> Result<Case, String> {
        let view = PictureView::of(case.parent().unwrap_or(Path::new("")))?;
        let source = read(case)?;
        let props = sidecar(case, "props")?;
        let selectors = sidecar(case, "selectors")?;
        let points = points(&sidecar(case, "points")?)?;
        let steps = input_steps(&sidecar(case, "input")?)?;
        let driven = !steps.is_empty() || case.with_file_name(SCROLLBARS).exists();
        Ok(Case {
            source,
            props,
            selectors,
            points,
            steps,
            view,
            tree_only: case.with_file_name(TREE_ONLY).exists(),
            driven,
        })
    }

    /// The `REQUEST` of `script.js`.
    fn request(&self) -> Value {
        let composes = self.steps.iter().any(|step| {
            matches!(
                step,
                InputStep::Compose(..) | InputStep::ComposeCancel | InputStep::Commit(_)
            )
        });
        json!({
            "props": self.props, "selectors": self.selectors, "points": self.points,
            "steps": self.driven, "ime": composes,
        })
    }

    /// The fixture for the JSON that the recording script left after the load
    /// of `page`.
    fn fixture(&self, json: &str, page: &Path, version: &str) -> Result<String, String> {
        // Chromium resolves a URL of a computed value against the page's
        // directory. A fixture has the URL as the case wrote it.
        let dir = file_url(page.parent().unwrap_or(page));
        let json = json.replace(&format!("{dir}/"), "");
        let result: Value = serde_json::from_str(&json)
            .map_err(|error| format!("bad result from the script: {error}"))?;
        if let Some(error) = result["error"].as_str() {
            return Err(error.to_owned());
        }
        if result["viewport"] != json!(VIEWPORT) {
            return Err(format!(
                "the viewport is {}, not 800x600",
                result["viewport"]
            ));
        }
        for node in list(&result["tree"])? {
            scripted_node(node)?;
        }
        fixture(
            version,
            &result,
            &self.selectors,
            &self.points,
            self.tree_only,
        )
    }
}

/// The JSON that the recording script leaves in the document that Chromium
/// prints with `--dump-dom`.
fn dump_result(visit: Visit) -> Result<String, String> {
    let output_path = visit.page.with_extension("dom");
    let output = fs::File::create(&output_path)
        .map_err(|error| format!("in {}: {error}", visit.page.display()))?;
    visit.run(
        &[
            OsString::from(WINDOW_SIZE),
            OsString::from("--force-device-scale-factor=1"),
            OsString::from("--dump-dom"),
        ],
        output.into(),
    )?;
    Ok(dumped_result(&read(&output_path)?)?.to_owned())
}

/// The fixture of a case recorded in a [`Session`]: the state after the load,
/// then a block of lines for the load and for each step of its input.
fn record_in_session(case: &Case, visit: Visit, version: &str) -> Result<String, String> {
    let mut session = Session::open(visit, &[])?;
    session.navigate(visit.page)?;
    let json = session.result()?;
    let mut fixture = case.fixture(&json, visit.page, version)?;
    if !case.steps.is_empty() {
        fixture.push_str(STEPS);
        fixture.push('\n');
        // The events of the load's first frames, such as `animationstart`,
        // belong to the load.
        session.evaluate(FRAMES)?;
        fixture.push_str(&step_lines(
            None,
            &session.record_step(None)?,
            &case.points,
        )?);
        for step in &case.steps {
            session.dispatch(step)?;
            let record = session.record_step(step.position())?;
            fixture.push_str(&step_lines(Some(step), &record, &case.points)?);
        }
    }
    session.close()?;
    Ok(fixture)
}
