//! Comparing the events of a step.

use bevy_html_ui::{Event, NodeId};

use super::Replay;
use crate::{
    nodes::node_path,
    ui_common::{InputStep, NodePath, RecordedEvent, StepRecord, path_text},
};

impl Replay<'_> {
    /// Compares the events since the last step: their types and targets, what
    /// they tell about an animation or transition, and what they tell about a
    /// composition.
    pub(super) fn compare_events(&mut self, step: &str, record: &StepRecord) -> Result<(), String> {
        let expected = self.expected_events(record)?;
        let actual = self.document.take_events();
        for (actual, expected) in actual.iter().zip(&expected) {
            self.compare_input_details(step, actual, expected);
        }
        let expected = sorted_transition_starts(expected.iter().map(recorded_event_text).collect());
        let actual = actual.iter().map(|event| self.event_text(event)).collect();
        let actual = sorted_transition_starts(actual);
        if actual != expected {
            self.report(
                step,
                "the events differ",
                &format!("{expected:?}"),
                &format!("{actual:?}"),
            );
        }
        Ok(())
    }

    /// The recorded events, with one that this crate sends and Chromium does
    /// not: the `compositionend` for a press inside the composing field.
    fn expected_events(&mut self, record: &StepRecord) -> Result<Vec<RecordedEvent>, String> {
        let mut events = record.events.clone();
        let composition = self.composition.take();
        if let (Some(mut end), Some(InputStep::Click { .. })) = (composition, &record.step) {
            end.kind = "compositionend".into();
            let press = events
                .iter()
                .position(|event| event.kind == "pointerdown" && event.target == end.target)
                .ok_or_else(|| {
                    format!("{}: expected a press inside the composing field", self.name)
                })?;
            events.insert(press + 1, end);
        }
        if matches!(record.step, Some(InputStep::Compose(..))) {
            self.composition = record
                .events
                .iter()
                .find(|event| event.kind == "compositionupdate")
                .cloned();
        }
        Ok(events)
    }

    /// Compares `data` and `isComposing`, where they are recorded.
    fn compare_input_details(&mut self, step: &str, actual: &Event, expected: &RecordedEvent) {
        if expected.data.is_none() && expected.composing.is_none() {
            return;
        }
        let same_data = expected.data.as_deref() == actual.info.data.as_deref();
        let same_composing = expected
            .composing
            .is_none_or(|composing| composing == actual.info.composing);
        if !same_data || !same_composing {
            self.report(
                step,
                &format!("{} data and isComposing differ", expected.kind),
                &format!("{:?} {:?}", expected.data, expected.composing),
                &format!("{:?} {}", actual.info.data, actual.info.composing),
            );
        }
    }

    /// An event as `<type> <target>`, with the name, the time and the
    /// pseudo-element of an animation or transition.
    fn event_text(&self, event: &Event) -> String {
        let motion = event.info.motion.as_ref().map(|motion| {
            let pseudo = motion.pseudo.map(|pseudo| pseudo.as_str());
            motion_text(&motion.name, motion.elapsed, pseudo)
        });
        format!(
            "{} {}{}",
            event.kind.name(),
            self.target_text(event.target),
            motion.unwrap_or_default()
        )
    }

    /// The target of an event, which the step may have removed since.
    fn target_text(&self, target: NodeId) -> String {
        let dom = self.document.dom();
        if target == dom.root() {
            "document".to_owned()
        } else if dom.contains(target) {
            path_text(&node_path(dom, target))
        } else {
            self.paths
                .get(&target)
                .map_or("?".to_owned(), |path| path_text(path))
        }
    }
}

/// A recorded event in the format of [`Replay::event_text`].
fn recorded_event_text(event: &RecordedEvent) -> String {
    let motion = event
        .motion
        .as_ref()
        .map(|motion| motion_text(&motion.name, motion.elapsed, motion.pseudo.as_deref()));
    format!(
        "{} {}{}",
        event.kind,
        event.target,
        motion.unwrap_or_default()
    )
}

fn motion_text(name: &str, elapsed: f32, pseudo: Option<&str>) -> String {
    match pseudo {
        Some(pseudo) => format!(" {name} {elapsed} {pseudo}"),
        None => format!(" {name} {elapsed}"),
    }
}

/// Sorts each run of `transitionrun` and `transitionstart` events by target
/// and property.
///
/// When one change starts several transitions, Chromium sends these events in
/// the order of its hash tables. This crate sends them in the sorted order.
fn sorted_transition_starts(mut events: Vec<String>) -> Vec<String> {
    let is_start = |event: &String| {
        event.starts_with("transitionrun ") || event.starts_with("transitionstart ")
    };
    let target_and_property = |event: &String| {
        let mut words = event.split(' ').skip(1);
        let path: NodePath = words
            .next()
            .unwrap_or("")
            .split('/')
            .map(|index| index.parse().unwrap_or(usize::MAX))
            .collect();
        (path, words.next().unwrap_or("").to_owned())
    };
    for run in events.chunk_by_mut(|a, b| is_start(a) && is_start(b)) {
        if is_start(&run[0]) {
            run.sort_by_key(target_and_property);
        }
    }
    events
}
