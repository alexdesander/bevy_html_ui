//! Text fields, by topic.

mod caret;
mod composition;
mod ime;
mod pointer;
mod selection;
mod textarea;
mod textarea_scroll;
mod typing;
mod underline;

use super::*;
use crate::{Owner, paint::Item};

const SHEET: &str =
    "body { margin: 0; font: 20px Ahem; } input { font: 20px Ahem; display: block; margin: 4px; }";

/// A press and release of `key` as the plugin sends it: its navigation
/// action only where the focused field did not use the key.
fn press(document: &mut Document, pressed_key: Key, ctrl: bool) {
    for pressed in [true, false] {
        let mut input = key_input(pressed_key.clone(), pressed);
        input.modifiers.ctrl = ctrl;
        let nav = nav_for_key(&input);
        let handled = handle(document, Input::Key(input));
        if let Some(nav) = nav.filter(|_| !handled.key_used) {
            handle(document, Input::Navigate(nav));
        }
    }
}

fn type_text(document: &mut Document, text: &str) {
    handle(document, Input::Text(text.into()));
}

fn field_document(body: &str) -> (Document, NodeId) {
    let mut document = new_document(SHEET, body, VIEWPORT);
    document.paint();
    let field = document.dom().element_by_id("t").unwrap();
    assert!(document.focus(field));
    document.paint();
    (document, field)
}

/// The caret's item in the display list, if it has one, with its alpha.
fn caret(document: &Document, field: NodeId) -> Option<(f32, u8)> {
    document
        .display_list()
        .items
        .iter()
        .find_map(|item| match item {
            Item::Fill {
                node, rect, color, ..
            } if *node == Owner::value_of(field) => Some((rect.x, color[3])),
            _ => None,
        })
}

fn preedit(document: &mut Document, text: &str, cursor: Option<(usize, usize)>) {
    handle(
        document,
        Input::Preedit {
            text: text.into(),
            cursor,
        },
    );
}

/// A focused textarea of six lines, two of them in view, scrolled by the
/// wheel away from its caret on the first line, with the pointer over it.
fn wheeled_textarea(attributes: &str) -> (Document, NodeId) {
    let (mut document, field) = field_document(&format!(
        "<textarea id=t cols=6 {attributes} style='display: block; font: 20px Ahem'>a\nb\nc\nd\ne\nf</textarea>"
    ));
    press(&mut document, Key::ArrowRight, false);
    document.paint();
    wheel(&mut document, 60.);
    (document, field)
}

/// Turns the wheel over the textarea at the origin.
fn wheel(document: &mut Document, dy: f32) {
    let (x, y, dx) = (20., 20., 0.);
    handle(document, Input::Wheel { x, y, dx, dy });
    document.paint();
}
