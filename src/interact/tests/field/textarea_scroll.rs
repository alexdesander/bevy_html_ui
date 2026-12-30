//! How a `textarea` scrolls to its caret and by the user.

use std::time::Duration;

use super::*;

#[test]
fn the_wheel_and_page_keys_pass_a_hidden_overflow_textarea_to_the_scroller_around_it() {
    let (mut document, field) = field_document(
        "<div id=s style='overflow: auto; height: 60px'><textarea id=t style='display: block; font: 20px Ahem; overflow: hidden'>a\nb\nc\nd</textarea><div style='height: 400px'></div></div>",
    );
    let scroller = document.dom().element_by_id("s").unwrap();
    press(&mut document, Key::End, true);
    document.paint();
    let revealed = document.scroll_offset(field);
    assert_eq!(revealed, Some((0., 38.)));
    wheel(&mut document, 10.);
    assert_eq!(document.scroll_offset(scroller), Some((0., 10.)));
    press(&mut document, Key::PageDown, false);
    document.paint();
    assert!(document.scroll_offset(scroller).unwrap().1 > 10.);
    assert_eq!(document.scroll_offset(field), revealed);
}

#[test]
fn textarea_navigation_leaves_without_scrolling_first() {
    for (nav, target) in [(Nav::Up, "above"), (Nav::Down, "below")] {
        let (mut document, field) = field_document(
            "<input id=above><textarea id=t style='display:block; font:20px Ahem'>a\nb\nc\nd\ne</textarea><input id=below>",
        );
        document.scroll_to(field, 0., 20.);
        handle(&mut document, Input::Navigate(nav));
        document.paint();
        assert_eq!(document.focused(), document.dom().element_by_id(target));
        assert_eq!(document.scroll_offset(field), Some((0., 20.)));
    }
}

#[test]
fn a_hidden_overflow_textarea_shows_the_last_line_while_typing() {
    let (mut document, field) = field_document(
        "<textarea id=t style='display:block; font:20px Ahem; overflow:hidden'>a\nb</textarea>",
    );
    press(&mut document, Key::End, true);
    press(&mut document, Key::Enter, false);
    type_text(&mut document, "c");
    document.paint();
    assert_eq!(document.scroll_offset(field), Some((0., 18.)));
    let caret = document.ime_field().unwrap().caret;
    assert_eq!((caret.y, caret.height), (25., 20.));
}

#[test]
fn textarea_reveals_the_caret_after_set_value_and_reflows_when_resized() {
    let (mut document, field) = field_document(
        "<textarea id=t rows=1 cols=4 placeholder=hint style='display:block; font:20px Ahem'></textarea>",
    );
    document.dom_mut().set_value(field, "ab\ncd\nef");
    document.paint();
    assert_eq!(document.scroll_offset(field), Some((0., 38.)));
    assert_eq!(document.ime_field().unwrap().caret.y, 5.);
    document
        .dom_mut()
        .set_attribute(field, "rows", "3")
        .unwrap();
    document
        .dom_mut()
        .set_attribute(field, "cols", "6")
        .unwrap();
    document.paint();
    assert_eq!(document.scroll_range(field), Some((0., 0.)));
    let rect = document.border_box(field).unwrap();
    assert_eq!((rect.width, rect.height), (141., 66.));
    assert_eq!(document.ime_field().unwrap().caret.y, 43.);
}

#[test]
fn textarea_spaces_past_the_end_of_a_line_keep_the_caret_in_view_without_a_scrollbar() {
    let (mut document, field) = field_document(
        "<textarea id=t style='display:block; font:20px Ahem; width:80px'></textarea>",
    );
    type_text(&mut document, "abc     ");
    document.paint();
    assert_eq!(document.scroll_range(field), Some((0., 0.)));
    let caret = document.ime_field().unwrap().caret;
    assert_eq!((caret.x, caret.y, caret.height), (82., 3., 20.));
}

#[test]
fn a_textarea_whose_text_shrinks_scrolls_back_to_its_last_line() {
    let (mut document, field) = field_document(
        "<textarea id=t style='display: block; font: 20px Ahem'>a\nb\nc\nd\ne</textarea><p id=u tabindex=0>x</p>",
    );
    document.scroll_to(field, 0., 100.);
    document.paint();
    assert_eq!(document.scroll_offset(field), Some((0., 60.)));
    let other = document.dom().element_by_id("u").unwrap();
    assert!(document.focus(other));
    document.dom_mut().set_value(field, "a\nb\nc");
    document.paint();
    assert_eq!(document.scroll_offset(field), Some((0., 20.)));
    document.dom_mut().set_value(field, "");
    document.paint();
    assert_eq!(document.scroll_offset(field), Some((0., 0.)));
}

#[test]
fn a_textarea_scrolled_by_the_user_stays_until_its_caret_or_text_changes() {
    let (mut document, field) = wheeled_textarea("");
    let scrolled = |document: &mut Document, what: &str| {
        document.paint();
        assert_eq!(document.scroll_offset(field), Some((0., 60.)), "{what}");
    };
    scrolled(&mut document, "the wheel");
    document.set_time(Duration::from_millis(700));
    scrolled(&mut document, "a blink");
    move_to(&mut document, 500., 500.);
    scrolled(&mut document, "hover");
    for (name, value) in [
        ("class", "a"),
        ("style", "display: block; font: 20px Ahem; color: red"),
        ("placeholder", "p"),
        ("maxlength", "30"),
    ] {
        document
            .dom_mut()
            .set_attribute(field, name, value)
            .unwrap();
        scrolled(&mut document, name);
    }
    document.dom_mut().set_value(field, "a\r\nb\nc\nd\ne\nf");
    scrolled(&mut document, "the same value");
    handle(&mut document, Input::Key(key_input(Key::Escape, true)));
    handle(
        &mut document,
        Input::Key(key_input(Key::Other("Shift".into()), true)),
    );
    scrolled(&mut document, "keys that move nothing");

    // Each of these brings the first line back.
    type Change = fn(&mut Document, NodeId);
    let changes: [(&str, Change); 5] = [
        ("typing", |document, _| type_text(document, "x")),
        ("a preedit", |document, _| preedit(document, "k", None)),
        ("a caret move", |document, _| {
            press(document, Key::ArrowLeft, false)
        }),
        ("a new value", |document, field| {
            // The caret stands at its end, on the last line.
            document
                .dom_mut()
                .set_value(field, "a\nb\nc\nd\ne\nf\ng\nh");
        }),
        ("a navigation action", |document, _| {
            handle(document, Input::Navigate(Nav::Right));
        }),
    ];
    for (what, change) in changes {
        let (mut document, field) = wheeled_textarea("");
        change(&mut document, field);
        document.paint();
        let caret = document.ime_field().unwrap().caret;
        assert_ne!(document.scroll_offset(field), Some((0., 60.)), "{what}");
        assert_eq!(caret.height, 20., "{what}: the caret's whole line shows");
    }
}

#[test]
fn window_focus_changes_keep_a_textareas_wheel_scroll() {
    for composing in [false, true] {
        let (mut document, field) = wheeled_textarea("");
        if composing {
            preedit(&mut document, "k", Some((1, 1)));
            document.paint();
            wheel(&mut document, 60.);
        }
        let scrolled = document.scroll_offset(field);
        handle(&mut document, Input::Blur);
        document.paint();
        assert_eq!(document.scroll_offset(field), scrolled);
        assert_eq!(caret(&document, field).unwrap().1, 0);
        document.set_time(Duration::from_millis(600));
        handle(&mut document, Input::Focus);
        document.paint();
        assert_eq!(document.scroll_offset(field), scrolled);
        assert_eq!(caret(&document, field).unwrap().1, 255);
    }
}

#[test]
fn a_textarea_showing_its_placeholder_stays_scrolled_when_it_gets_wider() {
    let (mut document, field) = field_document(
        "<textarea id=t cols=6 placeholder='a\nb\nc\nd\ne\nf' style='display: block; font: 20px Ahem'></textarea>",
    );
    wheel(&mut document, 60.);
    document
        .dom_mut()
        .set_attribute(field, "cols", "7")
        .unwrap();
    document.paint();
    assert_eq!(document.scroll_offset(field), Some((0., 60.)));
    type_text(&mut document, "x");
    document.paint();
    assert_eq!(document.scroll_offset(field), Some((0., 0.)));
}

#[test]
fn a_press_on_a_textareas_scrollbar_leaves_its_caret_and_selection() {
    // Recorded: a press there scrolls, whatever the selection.
    for (start, end) in [(1, 1), (1, 3)] {
        let (mut document, field) = wheeled_textarea("");
        document.set_selection_range(field, start, end);
        document.paint();
        down(&mut document, 133., 35., 1);
        up(&mut document, 133., 35.);
        assert_eq!(document.dom().selection_range(field), Some((start, end)));
    }
}

#[test]
fn a_caret_move_shows_though_a_scrollbar_press_follows_in_the_same_frame() {
    type Move = fn(&mut Document, NodeId);
    let moves: [(&str, f32, Move); 3] = [
        ("typing", 2., |document, _| type_text(document, "x")),
        ("a key", 2., |document, _| {
            press(document, Key::ArrowLeft, false)
        }),
        ("a selection from Rust", 60., |document, field| {
            assert!(document.set_selection_range(field, 0, 0));
        }),
    ];
    for (what, offset, change) in moves {
        let (mut document, field) = wheeled_textarea("");
        assert_eq!(document.scroll_offset(field), Some((0., 60.)));
        change(&mut document, field);
        // Only the primary button would scroll by itself.
        handle(
            &mut document,
            Input::PointerDown {
                x: 133.,
                y: 35.,
                button: Button::Middle,
                clicks: 1,
            },
        );
        document.paint();
        assert_eq!(document.scroll_offset(field), Some((0., offset)), "{what}");
    }
}

#[test]
fn a_textarea_scrolled_by_its_scrollbar_stays_once_the_pointer_leaves() {
    let (mut document, field) = wheeled_textarea("rows=4");
    wheel(&mut document, -60.);
    down(&mut document, 133., 15., 1);
    document.paint();
    move_to(&mut document, 133., 80.);
    document.paint();
    // The first line is out of view.
    let dragged = Some((0., 40.));
    assert_eq!(document.scroll_offset(field), dragged);
    up(&mut document, 133., 80.);
    move_to(&mut document, 500., 500.);
    document
        .dom_mut()
        .set_attribute(field, "class", "a")
        .unwrap();
    document.paint();
    assert_eq!(document.scroll_offset(field), dragged);
}
