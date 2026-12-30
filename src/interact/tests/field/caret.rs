//! Where the caret stands, and its blink.

use std::time::Duration;

use super::*;
use crate::{Owner, paint::Item};

#[test]
fn a_document_of_a_cloned_tree_keeps_its_focused_field_and_caret() {
    // The `ui_mutate` seed's field, and one whose line scrolls to the caret.
    for body in [
        "<input id=t placeholder=p>",
        "<input id=t value=abcdefghij style=\"width: 60px\">",
    ] {
        let (mut document, field) = field_document(body);
        assert!(document.set_selection_range(field, 10, 10));
        document.paint();
        assert_eq!(document.scroll_offset(field), Some((0., 0.)));
        press(&mut document, Key::Home, false);
        press(&mut document, Key::End, false);
        document.paint();
        let mut fresh = Document::new(document.dom().clone());
        fresh.set_sheets(vec![sheet(SHEET)]);
        fresh.set_viewport(VIEWPORT);
        fresh.paint();

        assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(255));
        assert_eq!(fresh.focused(), Some(field), "{body}");
        assert_eq!(fresh.scroll_offset(field), document.scroll_offset(field));
        assert_eq!(dump::display_list(&fresh), dump::display_list(&document));
        // Focus is kept, not moved: no focus events.
        fresh.update_bindings(&Named::default(), &Formatters::new());
        let events = fresh.take_events();
        assert!(events.iter().all(|event| event.kind == EventKind::Scroll));
        fresh.blur();
        fresh.paint();
        assert!(!fresh.dom().state(field).contains(ElementState::FOCUS));
        assert_eq!(caret(&fresh, field), None);
    }
}

#[test]
fn the_caret_blinks_every_500_ms_from_its_last_move_repainting_it_alone() {
    let (mut document, field) = field_document("<input id=t value=abc>");
    document.set_time(Duration::from_millis(1000));
    press(&mut document, Key::End, false);
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(255));
    let before = *document.work();
    let revision = document.display_list().revision;
    document.set_time(Duration::from_millis(1499));
    document.paint();
    assert_eq!(document.display_list().revision, revision);
    document.set_time(Duration::from_millis(1500));
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(0));
    let work = *document.work() - before;
    assert_eq!((work.styled, work.laid_out, work.painted), (0, 0, 0));
    assert_eq!(work.blinked, 1);
    assert_eq!(document.display_list().revision, revision + 1);
    assert!(
        document
            .display_list()
            .same_content(&document.whole_display_list())
    );
    document.set_time(Duration::from_millis(2000));
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(255));
    // A move restarts the blink: shown again at once.
    document.set_time(Duration::from_millis(2600));
    press(&mut document, Key::ArrowLeft, false);
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(255));
    // So does a selection from Rust.
    document.set_time(Duration::from_millis(3100));
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(0));
    assert!(document.set_selection_range(field, 1, 1));
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(255));
}

#[test]
fn the_caret_hides_while_the_window_has_no_focus_and_shows_again_when_it_comes_back() {
    let (mut document, field) = field_document("<input id=t value=abc>");
    assert!(caret(&document, field).is_some_and(|(_, alpha)| alpha == 255));
    handle(&mut document, Input::Blur);
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(0));
    // The pointer moves over a window without focus too.
    handle(&mut document, Input::PointerMove { x: 1.0, y: 1.0 });
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(0));
    press(&mut document, Key::End, false);
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(255));
    // Focus coming back shows it, its blink restarted: 600 ms after the
    // last move it would be off.
    handle(&mut document, Input::Blur);
    document.set_time(Duration::from_millis(600));
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(0));
    handle(&mut document, Input::Focus);
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(255));
    document.set_time(Duration::from_millis(1050));
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(255));
    document.set_time(Duration::from_millis(1150));
    document.paint();
    assert_eq!(caret(&document, field).map(|(_, alpha)| alpha), Some(0));
    document.blur();
    document.paint();
    assert_eq!(caret(&document, field), None);
}

#[test]
fn the_caret_stands_at_the_character_boundary_it_moved_to() {
    let (mut document, field) = field_document("<input id=t value=abc>");
    let start = caret(&document, field).unwrap().0;
    press(&mut document, Key::ArrowRight, false);
    press(&mut document, Key::ArrowRight, false);
    document.paint();
    assert_eq!(caret(&document, field).unwrap().0, start + 40.0);
}

#[test]
fn an_empty_field_shows_its_caret_and_then_the_text_typed_into_it() {
    let (mut document, field) = field_document("<input id=t>");
    let start = caret(&document, field).expect("no caret").0;
    type_text(&mut document, "ab");
    document.paint();
    assert_eq!(caret(&document, field).unwrap().0, start + 40.0);
    assert!(dump::display_list(&document).contains(r#"text input#t"#));
}

#[test]
fn a_field_with_display_inline_shows_its_caret_and_typed_text() {
    let (mut document, field) = field_document("<p>a <input id=t style=\"display: inline\"> b</p>");
    let start = caret(&document, field).expect("no caret").0;
    type_text(&mut document, "ab");
    document.paint();
    assert_eq!(caret(&document, field).unwrap().0, start + 40.0);
    assert!(dump::display_list(&document).contains(r#"text input#t"#));
}

#[test]
fn input_that_shows_the_window_has_focus_brings_the_caret_back_without_a_scroll() {
    let inputs = [
        Input::PointerDown {
            x: 133.,
            y: 35.,
            button: Button::Middle,
            clicks: 1,
        },
        Input::Key(key_input(Key::Other("Shift".into()), true)),
        Input::Focus,
    ];
    for input in inputs {
        for attributes in ["", "readonly"] {
            let (mut document, field) = wheeled_textarea(attributes);
            let what = format!("{input:?} {attributes}");
            let scrolled = document.scroll_offset(field);
            handle(&mut document, Input::Blur);
            document.paint();
            assert_eq!(caret(&document, field).unwrap().1, 0, "{what}");
            handle(&mut document, input.clone());
            document.paint();
            assert_eq!(caret(&document, field).unwrap().1, 255, "{what}");
            assert_eq!(document.scroll_offset(field), scrolled, "{what}");
        }
    }
}

#[test]
fn window_focus_changes_repaint_the_caret_alone() {
    let (mut document, field) = wheeled_textarea("");
    move_to(&mut document, 500., 500.);
    document.paint();
    for (input, alpha) in [(Input::Blur, 0), (Input::Focus, 255)] {
        let before = *document.work();
        handle(&mut document, input);
        document.paint();
        assert_eq!(caret(&document, field).unwrap().1, alpha);
        let work = *document.work() - before;
        assert_eq!((work.styled, work.laid_out, work.painted), (0, 0, 0));
        assert_eq!(work.blinked, 1);
        assert!(
            document
                .display_list()
                .same_content(&document.whole_display_list())
        );
    }
}

#[test]
fn window_focus_coming_back_ignores_a_focused_field_just_removed() {
    let (mut document, field) = wheeled_textarea("");
    handle(&mut document, Input::Blur);
    document.dom_mut().remove(field);
    handle(&mut document, Input::Focus);
    document.paint();
    assert_eq!(document.focused(), None);
    assert_eq!(caret(&document, field), None);
}

/// An empty field's line is a line high, as Chromium's inner editor: its
/// caret stands where the caret of a field with text does, not half a line
/// lower.
#[test]
fn an_empty_fields_caret_stands_where_a_filled_fields_does() {
    let rect = |body: &str| {
        let (document, field) = field_document(body);
        document
            .display_list()
            .items
            .iter()
            .find_map(|item| match item {
                Item::Fill { node, rect, .. } if *node == Owner::value_of(field) => Some(*rect),
                _ => None,
            })
    };
    for kind in ["text", "password"] {
        let empty = rect(&format!("<input id=t type={kind}>"));
        let filled = rect(&format!("<input id=t type={kind} value=ab>"));
        assert!(empty.is_some(), "{kind}");
        assert_eq!(empty, filled, "{kind}");
    }
}
