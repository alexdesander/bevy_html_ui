//! Typed text, the editing keys and the limits of a value.

use std::time::Duration;

use super::*;
use crate::limits::MAX_FIELD_VALUE;

#[test]
fn only_a_character_outside_ascii_takes_its_shortcut_from_the_physical_key() {
    for (logical, code, end) in [
        (Key::Character("q".into()), "KeyA", 0),
        (Key::Character("A".into()), "KeyQ", 3),
        (Key::Character(";".into()), "KeyA", 0),
        (Key::Character("ф".into()), "KeyA", 3),
        (Key::Character("é".into()), "Digit2", 0),
        (Key::Character("ф".into()), "Unidentified", 0),
        (Key::Home, "KeyA", 0),
        (Key::Other("Dead".into()), "KeyA", 0),
    ] {
        let (mut document, field) = field_document("<input id=t value=abc>");
        let mut input = key_input(logical, true);
        input.code = code.into();
        input.modifiers.ctrl = true;
        handle(&mut document, Input::Key(input));
        assert_eq!(document.dom().selection_range(field), Some((0, end)));
    }
}

#[test]
fn a_focused_field_takes_its_keys_before_navigation_and_up_and_down_move_focus() {
    let (mut document, field) =
        field_document("<input id=t value=abc><input id=u><button id=b>b</button>");
    let other = document.dom().element_by_id("u").unwrap();
    for used in [
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::Home,
        Key::End,
        Key::Enter,
        Key::Space,
        Key::Backspace,
    ] {
        let handled = handle(&mut document, Input::Key(key_input(used.clone(), true)));
        assert!(handled.key_used, "{used:?}");
        assert_eq!(document.focused(), Some(field), "{used:?}");
    }
    for free in [Key::ArrowDown, Key::Tab, Key::Escape] {
        let handled = handle(&mut document, Input::Key(key_input(free.clone(), true)));
        assert!(!handled.key_used, "{free:?}");
    }
    press(&mut document, Key::ArrowDown, false);
    document.paint();
    assert_eq!(document.focused(), Some(other));
    press(&mut document, Key::ArrowUp, false);
    document.paint();
    assert_eq!(document.focused(), Some(field));
    // Navigation actions do as the keys: Left and Right move the caret.
    handle(&mut document, Input::Navigate(Nav::Left));
    assert_eq!(document.focused(), Some(field));
    // Focus from a key selected the whole value, whose start the caret
    // takes.
    assert_eq!(document.dom().selection_range(field), Some((0, 0)));
}

#[test]
fn typed_text_loses_control_characters_and_goes_only_to_a_focused_field() {
    let (mut document, field) = field_document("<input id=t><button id=b>b</button>");
    // The focus events from Rust go out with the next frame.
    document.update_bindings(&Named::default(), &Formatters::new());
    document.take_events();
    type_text(&mut document, "a\u{7}\tb\nc");
    assert_eq!(document.dom().value(field).as_deref(), Some("abc"));
    let events: Vec<EventKind> = document
        .take_events()
        .iter()
        .map(|event| event.kind)
        .collect();
    assert_eq!(events, [EventKind::Input]);
    type_text(&mut document, "\u{1b}\u{7f}");
    assert!(document.take_events().is_empty());
    let button = document.dom().element_by_id("b").unwrap();
    assert!(document.focus(button));
    document.paint();
    document.update_bindings(&Named::default(), &Formatters::new());
    document.take_events();
    type_text(&mut document, "x");
    assert_eq!(document.dom().value(field).as_deref(), Some("abc"));
    assert!(document.take_events().is_empty());
}

#[test]
fn the_text_of_tab_and_enter_keeps_a_selected_value() {
    let (mut document, field) = field_document("<input id=u><input id=t value=abc>");
    let first = document.dom().element_by_id("u").unwrap();
    assert!(document.focus(first));
    document.paint();
    // Focus from Tab selects the whole value; Enter's and Tab's own text
    // (as winit gives it) then types nothing.
    handle(&mut document, Input::Navigate(Nav::Next));
    assert_eq!(document.focused(), Some(field));
    assert_eq!(document.dom().selection_range(field), Some((0, 3)));
    type_text(&mut document, "\r");
    type_text(&mut document, "\t");
    assert_eq!(document.dom().value(field).as_deref(), Some("abc"));
    assert_eq!(document.dom().selection_range(field), Some((0, 3)));
}

#[test]
fn long_typed_text_is_cut_at_the_value_limit_with_one_diagnostic() {
    let (mut document, field) = field_document("<input id=t>");
    let long = "x".repeat(MAX_FIELD_VALUE + 100);
    type_text(&mut document, &long);
    type_text(&mut document, "y");
    assert_eq!(
        document.dom().value(field).map(|value| value.len()),
        Some(MAX_FIELD_VALUE)
    );
    let reports = document.update_bindings(&Named::default(), &Formatters::new());
    let cut: Vec<_> = reports
        .iter()
        .filter(|report| report.message.contains("longer than"))
        .collect();
    assert_eq!(cut.len(), 1, "{reports:?}");
    document.paint();
}

#[test]
fn random_typing_and_editing_keys_paint_what_a_fresh_build_paints() {
    let keys = [
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::Home,
        Key::End,
        Key::Backspace,
        Key::Delete,
        Key::Enter,
    ];
    let texts = ["a", "b c", "  ", "xyz", "\u{e9}"];
    for seed in 0..60 {
        let mut random = Random::new(seed);
        let body = random.pick(&[
            "<input id=t size=4>",
            "<input id=t type=password size=3 value=ab>",
            "<input id=t placeholder='p q' size=5>",
            "<input id=t maxlength=6 style='padding: 3px 7px'>",
            "<div style='display: flex'><input id=t size=4><span>12</span></div>",
            "<div style='display: flex; width: 90px'><input id=t style='flex: 1; min-width: 0'><b>x</b></div>",
            "<textarea id=t cols=4>ab</textarea>",
            "<div style='display: flex; width: 90px'><textarea id=t rows=1 placeholder='p q r s' style='flex: 1; min-width: 0'></textarea><b>x</b></div>",
        ]);
        let (mut document, field) = field_document(body);
        for _ in 0..30 {
            match random.below(3) {
                0 => type_text(&mut document, random.pick(&texts)),
                _ => press(
                    &mut document,
                    keys[random.below(keys.len())].clone(),
                    random.below(4) == 0,
                ),
            }
            if random.below(3) == 0 {
                document.set_time(Duration::from_millis(random.below(4000) as u64));
            }
            if random.below(2) == 0 {
                document.paint();
                let fresh = document.whole_display_list();
                let list = document.display_list();
                assert!(
                    list.same_content(&fresh) && list.text == fresh.text,
                    "seed {seed} in {:?}",
                    document.dom().value(field)
                );
                // A new document given the same value, caret, time and
                // scroll offset lays out and paints the same.
                let mut fresh = Document::new(document.dom().clone());
                fresh.set_sheets(vec![sheet(SHEET)]);
                fresh.set_viewport(VIEWPORT);
                fresh.set_time(document.interaction().now);
                fresh.paint();
                assert!(fresh.focus(field));
                *fresh.dom_mut().editor_mut(field).unwrap() =
                    document.dom().editor(field).unwrap().clone();
                fresh.paint();
                let (x, y) = document.scroll_offset(field).unwrap();
                fresh.scroll_to(field, x, y);
                fresh.paint();
                assert_eq!(
                    dump::display_list(&document),
                    dump::display_list(&fresh),
                    "seed {seed} in {:?}",
                    document.dom().value(field)
                );
            }
        }
    }
}
