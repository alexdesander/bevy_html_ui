//! Replays the `.input` steps of a case, and compares events, states and
//! values with Chromium's after the load and after each step.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `input` | playing a step |
//! | `events` | the events that the step sent |
//! | `states` | pseudo-classes, focus and form controls |
//! | `props` | computed values |

mod events;
mod input;
mod props;
mod states;
mod tests;

use std::{collections::HashMap, ffi::OsStr, path::Path, time::Duration};

use bevy_html_ui::{Document, Formatters, MemoryClipboard, NodeId, Sources};

use crate::{
    nodes::{node_path, paths_at},
    points::{compare_offsets, compare_points},
    styles::ListedProperties,
    ui_common::{
        AhemFonts, Fixture, InputStep, NodePath, RecordedEvent, StepRecord, case_name,
        styled_document,
    },
};

/// The group of the cases of form controls. Their replay also compares the
/// points of the `.points` file, which are over what the steps open.
pub const CONTROL_GROUP: &str = "controls-interact";

/// Sources that hold nothing.
pub struct NoSources;

impl Sources for NoSources {
    fn revision(&self, _: &str) -> Option<u64> {
        None
    }

    fn value(&self, _: &str) -> Option<&dyn bevy_reflect::PartialReflect> {
        None
    }
}

/// Replays a case. Returns a message for each difference from Chromium, or an
/// error if the case cannot be replayed.
fn replay(case: &Path, fonts: &mut AhemFonts) -> Result<Vec<String>, String> {
    let name = case_name(case);
    let fixture = Fixture::of(case)?;
    if fixture.steps.is_empty() {
        return Err(format!("{name}: the fixture has no steps"));
    }
    let listed = ListedProperties::of(case, &name)?;
    let mut document = styled_document(case)?;
    document.update(&mut fonts.env());
    let mut replay = Replay {
        compares_points: case.parent().and_then(Path::file_name) == Some(OsStr::new(CONTROL_GROUP)),
        name,
        document,
        fonts,
        formatters: Formatters::new(),
        clipboard: MemoryClipboard::default(),
        clock: Duration::ZERO,
        paths: HashMap::new(),
        composition: None,
        listed,
        differences: Vec::new(),
    };
    for record in &fixture.steps {
        replay.note_paths();
        if let Some(step) = &record.step {
            replay.play(step)?;
        }
        replay.end_frame();
        replay.compare(record)?;
    }
    Ok(replay.differences)
}

struct Replay<'a> {
    /// The case, as `group/name.html`.
    name: String,
    document: Document,
    fonts: &'a mut AhemFonts,
    formatters: Formatters,
    clipboard: MemoryClipboard,
    /// The time since the load, which only `wait` steps move.
    clock: Duration,
    /// The path of every node seen so far. A step may remove the target of
    /// its own events.
    paths: HashMap<NodeId, NodePath>,
    /// The event that the last step sent, if it set a composition.
    composition: Option<RecordedEvent>,
    /// The properties of the `.props` file.
    listed: ListedProperties,
    compares_points: bool,
    /// The messages of the differences found so far.
    differences: Vec<String>,
}

impl Replay<'_> {
    fn note_paths(&mut self) {
        let dom = self.document.dom();
        self.paths.extend(
            dom.descendants(dom.root())
                .map(|node| (node, node_path(dom, node))),
        );
    }

    fn update(&mut self) {
        self.document.update(&mut self.fonts.env());
    }

    /// Does what the plugin does in a frame: sends the events of changes from
    /// Rust, and updates.
    fn end_frame(&mut self) {
        self.document.update_bindings(&NoSources, &self.formatters);
        self.update();
    }

    /// Compares the document with what Chromium did in the same step.
    fn compare(&mut self, record: &StepRecord) -> Result<(), String> {
        let step = match &record.step {
            None => "load".to_owned(),
            Some(step) => step.to_string(),
        };
        self.compare_events(&step, record)?;
        self.compare_pseudo_classes(&step, record);
        self.compare_active_element(&step, record);
        if !record.controls.is_empty() {
            self.compare_controls(&step, record)?;
        }
        self.compare_scrolling(&step, record)?;
        self.compare_elements_at_step(&step, record);
        self.compare_props(&step, record)
    }

    /// Adds a message that `what` differs after `step`.
    fn report(&mut self, step: &str, what: &str, chromium: &str, ours: &str) {
        self.differences.push(format!(
            "{}: after `{step}` {what}:\n  chromium: {chromium}\n  ours:     {ours}",
            self.name
        ));
    }

    fn compare_scrolling(&mut self, step: &str, record: &StepRecord) -> Result<(), String> {
        let mut found = Vec::new();
        let document = &self.document;
        compare_offsets(&self.name, step, document, &record.offsets, &mut found);
        if self.compares_points {
            let after = format!(" after `{step}`");
            compare_points(&self.name, &after, document, &record.points, &mut found)?;
        }
        self.differences
            .extend(found.into_iter().map(|difference| difference.message));
        Ok(())
    }

    /// Compares the elements at the position of the step, if it has one.
    fn compare_elements_at_step(&mut self, step: &str, record: &StepRecord) {
        let position = record.step.as_ref().and_then(InputStep::position);
        let (Some(expected), Some([x, y])) = (&record.at, position) else {
            return;
        };
        let actual = paths_at(&self.document, x, y);
        if actual != *expected {
            self.report(
                step,
                &format!("the elements at {x} {y} differ"),
                &format!("{expected:?}"),
                &format!("{actual:?}"),
            );
        }
    }
}
