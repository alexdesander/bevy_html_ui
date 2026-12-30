//! Checkboxes, radios, labels and the pressed state of controls, by topic.

mod clicks;
mod detached;
mod kinds;

use super::*;
use crate::ControlKind;

fn click(document: &mut Document, x: f32, y: f32) {
    down(document, x, y, 1);
    up(document, x, y);
}

fn activate(document: &mut Document) {
    nav(document, Nav::ActivatePress);
    nav(document, Nav::ActivateRelease);
}

/// Dispatches what Rust left pending, and drops the events.
fn settle(document: &mut Document) {
    document.update_bindings(&Named::default(), &Formatters::new());
    document.paint();
    log(document);
}

/// The checked elements by name, in tree order.
fn checked(document: &Document) -> Vec<String> {
    with(document, ElementState::CHECKED)
}

/// The focused element's id, or "none".
fn focused_id(document: &Document) -> String {
    document
        .focused()
        .and_then(|node| document.dom().id(node))
        .unwrap_or("none")
        .to_owned()
}

const CSS: &str = "body { margin: 0 } input, button { position: absolute; margin: 0; padding: 0; \
    width: 20px; height: 20px } label { position: absolute; display: block; width: 60px; height: 20px }";

/// Radios at 10, 50, 90, ... px from the left on one row, checkboxes on a
/// second, a label on a third.
fn controls() -> Document {
    let mut document = new_document(
        CSS,
        "<input type=\"radio\" name=\"g\" id=\"r1\" style=\"left: 10px; top: 10px\">\
         <input type=\"radio\" name=\"g\" id=\"r2\" disabled style=\"left: 50px; top: 10px\">\
         <input type=\"radio\" name=\"g\" id=\"r3\" style=\"left: 90px; top: 10px\">\
         <input type=\"radio\" name=\"g\" id=\"r4\" style=\"left: 130px; top: 10px\">\
         <input type=\"radio\" id=\"lone\" style=\"left: 170px; top: 10px\">\
         <input type=\"checkbox\" id=\"c1\" style=\"left: 10px; top: 50px\">\
         <input type=\"checkbox\" id=\"c2\" style=\"left: 90px; top: 50px\">\
         <label id=\"l\" tabindex=\"0\" for=\"c2\" style=\"left: 10px; top: 90px\">c2</label>",
        VIEWPORT,
    );
    document.paint();
    document
}

const KIND_CSS: &str = "body { margin: 0; font: 10px Ahem } input { position: absolute; margin: 0; \
    left: 10px; top: 10px; width: 120px; height: 20px; font: 10px Ahem } \
    :active { background-color: rgb(0, 90, 0) } :checked { outline: 2px solid red } \
    :focus-visible { border-color: blue } :focus { color: rgb(0, 0, 200) } \
    :indeterminate { opacity: 0.5 } ::selection { background-color: yellow } \
    :placeholder-shown { padding-left: 3px }";

const KINDS: [&str; 5] = ["text", "password", "checkbox", "radio", "range"];

/// A key pressed or released with `ctrl`.
fn kind_key(key: Key, pressed: bool, ctrl: bool) -> Input {
    Input::Key(KeyInput {
        key,
        code: "".into(),
        pressed,
        repeat: false,
        modifiers: Modifiers {
            ctrl,
            ..Modifiers::default()
        },
    })
}

/// The document `body` after `document`, built fresh and given its values,
/// checkedness, focus and editing state through the Rust API, equals it.
fn assert_kind_fresh(document: &Document, body: &str, at: &str) {
    let mut fresh = new_document(KIND_CSS, body, VIEWPORT);
    fresh.paint();
    let dom = document.dom();
    let pairs: Vec<(NodeId, NodeId)> = dom
        .descendants(dom.root())
        .zip(fresh.dom().descendants(fresh.dom().root()))
        .collect();
    for &(node, theirs) in &pairs {
        match dom.control_kind(node) {
            Some(ControlKind::Text | ControlKind::Password | ControlKind::Range) => {
                fresh.dom_mut().set_value(theirs, &dom.value(node).unwrap());
            }
            Some(ControlKind::Checkbox | ControlKind::Radio) => {
                fresh.dom_mut().set_checked(theirs, dom.checked(node));
            }
            _ => {}
        }
    }
    fresh.paint();
    if let Some(node) = document.focused() {
        let theirs = pairs.iter().find(|pair| pair.0 == node).unwrap().1;
        assert!(fresh.focus(theirs), "{at}");
        let visible = dom.state(node).contains(ElementState::FOCUS_VISIBLE);
        fresh
            .dom_mut()
            .set_owned_state(theirs, ElementState::FOCUS_VISIBLE, visible)
            .unwrap();
    }
    for &(node, theirs) in &pairs {
        if let Some(editor) = dom.editor(node) {
            *fresh.dom_mut().editor_mut(theirs).unwrap() = editor.clone();
        }
    }
    fresh.paint();
    let fresh_dom = fresh.dom();
    assert_eq!(dump::controls(dom), dump::controls(fresh_dom), "{at}");
    for &(node, theirs) in &pairs {
        assert_eq!(dom.state(node), fresh_dom.state(theirs), "{at}: {node:?}");
        assert_eq!(dom.value(node), fresh_dom.value(theirs), "{at}");
        assert_eq!(
            dom.selection_range(node),
            fresh_dom.selection_range(theirs),
            "{at}"
        );
        assert!(
            document.style(node) == fresh.style(theirs),
            "{at}: {node:?}"
        );
    }
    assert_eq!(
        dump::display_list(document),
        dump::display_list(&fresh),
        "{at}"
    );
}
