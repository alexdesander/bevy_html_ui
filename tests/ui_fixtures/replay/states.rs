//! Comparing pseudo-classes, focus and the state of form controls.

use bevy_html_ui::{ControlKind, Dom, ElementState, NodeId, css::SelectorList, dump};

use super::Replay;
use crate::{
    boxes::BOX_TOLERANCE,
    nodes::node_path,
    ui_common::{ControlRecord, NodePath, StepRecord, path_text},
};

impl Replay<'_> {
    /// Compares the elements with the pseudo-classes of pointer and focus.
    pub(super) fn compare_pseudo_classes(&mut self, step: &str, record: &StepRecord) {
        for (name, state, expected) in [
            (":hover", ElementState::HOVER, &record.hover),
            (":active", ElementState::ACTIVE, &record.active),
            (":focus", ElementState::FOCUS, &record.focus),
            (
                ":focus-visible",
                ElementState::FOCUS_VISIBLE,
                &record.focus_visible,
            ),
            (
                ":focus-within",
                ElementState::FOCUS_WITHIN,
                &record.focus_within,
            ),
        ] {
            let dom = self.document.dom();
            let actual: Vec<NodePath> = dom
                .descendants(dom.root())
                .filter(|&node| dom.state(node).contains(state))
                .map(|node| node_path(dom, node))
                .collect();
            self.compare_matches(step, name, expected, &actual);
        }
    }

    fn compare_matches(
        &mut self,
        step: &str,
        pseudo_class: &str,
        expected: &[NodePath],
        actual: &[NodePath],
    ) {
        if actual != expected {
            self.report(
                step,
                &format!("{pseudo_class} differs"),
                &format!("{expected:?}"),
                &format!("{actual:?}"),
            );
        }
    }

    pub(super) fn compare_active_element(&mut self, step: &str, record: &StepRecord) {
        let dom = self.document.dom();
        let actual = self
            .document
            .focused()
            .or_else(|| dom.body())
            .map(|node| node_path(dom, node));
        if actual != record.active_element {
            self.report(
                step,
                "activeElement differs",
                &format!("{:?}", record.active_element),
                &format!("{actual:?}"),
            );
        }
    }

    /// Compares the pseudo-classes of form controls and the state of each
    /// control.
    pub(super) fn compare_controls(
        &mut self,
        step: &str,
        record: &StepRecord,
    ) -> Result<(), String> {
        for (name, expected) in [
            (":checked", &record.checked),
            (":disabled", &record.disabled),
            (":enabled", &record.enabled),
            (":placeholder-shown", &record.placeholder_shown),
            (":indeterminate", &record.indeterminate),
            (":read-write", &record.read_write),
            (":open", &record.open),
        ] {
            let list = SelectorList::parse(name).map_err(|_| format!("{name} parses"))?;
            let dom = self.document.dom();
            let actual: Vec<NodePath> = dom
                .query_selector_all(dom.root(), &list)
                .into_iter()
                .map(|node| node_path(dom, node))
                .collect();
            self.compare_matches(step, name, expected, &actual);
        }
        let expected: Vec<String> = record.controls.iter().map(control_text).collect();
        let actual: Vec<String> = control_records(self.document.dom())
            .iter()
            .map(control_text)
            .collect();
        if actual != expected {
            self.report(
                step,
                "the controls differ",
                &format!("{expected:?}"),
                &format!("{actual:?}"),
            );
        }
        for control in &record.controls {
            self.compare_text_field(step, control);
        }
        Ok(())
    }

    /// Compares the value, the selection and the scroll offset of a control,
    /// if it is a text field.
    fn compare_text_field(&mut self, step: &str, expected: &ControlRecord) {
        let dom = self.document.dom();
        let element = &expected.element;
        let Some(node) = dom
            .descendants(dom.root())
            .find(|&node| node_path(dom, node) == *element)
        else {
            self.differences.push(format!(
                "{}: after `{step}` no node at {element:?}",
                self.name
            ));
            return;
        };
        if !is_text_field(dom, node) {
            return;
        }
        let value = dom.value(node).unwrap_or_default();
        let selection = dom.selection_range(node);
        let scroll_left = self.document.scroll_offset(node).unwrap_or_default().0;
        if value != expected.value {
            self.report(
                step,
                &format!("the value of {element:?} differs"),
                &format!("{:?}", expected.value),
                &format!("{value:?}"),
            );
        }
        if let Some(expected) = &expected.selection {
            let expected = (expected.start as usize, expected.end as usize);
            if selection != Some(expected) {
                self.report(
                    step,
                    &format!("the selection of {element:?} differs"),
                    &format!("{expected:?}"),
                    &format!("{selection:?}"),
                );
            }
        }
        if let Some(expected) = expected.scroll_left
            && (expected - scroll_left).abs() > BOX_TOLERANCE
        {
            self.report(
                step,
                &format!("scrollLeft of {element:?} differs"),
                &expected.to_string(),
                &scroll_left.to_string(),
            );
        }
    }
}

fn is_text_field(dom: &Dom, node: NodeId) -> bool {
    matches!(
        dom.control_kind(node),
        Some(ControlKind::Text | ControlKind::Textarea | ControlKind::Password)
    )
}

/// The form controls of `dom` as the recorder describes them, without
/// selections and scroll offsets, which [`Replay::compare_text_field`]
/// compares.
fn control_records(dom: &Dom) -> Vec<ControlRecord> {
    dom.descendants(dom.root())
        .filter(|&node| {
            matches!(
                dom.tag(node),
                Some("input" | "textarea" | "select" | "progress")
            )
        })
        .map(|node| {
            let kind = dom.control_kind(node);
            let is_checkbox = kind == Some(ControlKind::Checkbox);
            let is_checkable = is_checkbox || kind == Some(ControlKind::Radio);
            let is_select = kind == Some(ControlKind::Select);
            ControlRecord {
                element: node_path(dom, node),
                checked: is_checkable.then(|| dom.checked(node)),
                indeterminate: is_checkbox.then(|| dom.indeterminate(node)),
                selected_index: is_select.then(|| {
                    dom.selected_index(node)
                        .map_or(-1, |index| i64::try_from(index).unwrap_or(i64::MAX))
                }),
                selection: None,
                scroll_left: None,
                value: dom.value(node).unwrap_or_default(),
            }
        })
        .collect()
}

/// A control as its line in a fixture, without the selection and the scroll
/// offset.
fn control_text(control: &ControlRecord) -> String {
    let mut line = format!("control {}", path_text(&control.element));
    if let Some(checked) = control.checked {
        line += &format!(" checked {checked}");
    }
    if let Some(indeterminate) = control.indeterminate {
        line += &format!(" indeterminate {indeterminate}");
    }
    if let Some(selected) = control.selected_index {
        line += &format!(" selectedIndex {selected}");
    }
    line += " value ";
    dump::quote(&mut line, &control.value);
    line
}
