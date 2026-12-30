//! The keys of a `textarea`.

use super::*;
use crate::limits::MAX_FIELD_VALUE;

#[test]
fn textarea_arrows_leave_at_the_ends_and_shift_extends_to_them() {
    let (mut document, field) = field_document(
        "<input id=above><textarea id=t style='display:block; font:20px Ahem'>abc\ndef</textarea><input id=below>",
    );
    for (arrow, at, selection, target) in [
        (Key::ArrowUp, 2, (0, 2), "above"),
        (Key::ArrowDown, 5, (5, 7), "below"),
    ] {
        assert!(document.focus(field));
        document.set_selection_range(field, at, at);
        let mut shifted = key_input(arrow.clone(), true);
        shifted.modifiers.shift = true;
        assert!(handle(&mut document, Input::Key(shifted)).key_used);
        assert_eq!(document.focused(), Some(field));
        assert_eq!(document.dom().selection_range(field), Some(selection));
        document.set_selection_range(field, at, at);
        press(&mut document, arrow, false);
        assert_eq!(document.focused(), document.dom().element_by_id(target));
    }
}

#[test]
fn textarea_vertical_moves_remember_x_until_a_horizontal_move_or_edit() {
    for (action, expected) in [("continue", 13), ("left", 9), ("type", 12)] {
        let (mut document, field) =
            field_document("<textarea id=t style='font:20px Ahem'>abcdef\nx\nabcdef</textarea>");
        document.set_selection_range(field, 4, 4);
        press(&mut document, Key::ArrowDown, false);
        assert_eq!(document.dom().selection_range(field), Some((8, 8)));
        assert_eq!(document.focused(), Some(field));
        match action {
            "left" => press(&mut document, Key::ArrowLeft, false),
            "type" => type_text(&mut document, "y"),
            _ => {}
        }
        document.paint();
        press(&mut document, Key::ArrowDown, false);
        assert_eq!(
            document.dom().selection_range(field),
            Some((expected, expected)),
            "{action}"
        );
    }
}

#[test]
fn textarea_arrows_leave_only_from_the_first_and_last_visual_line() {
    // The text, the attributes, then the caret and where the arrow takes it: `None` leaves.
    let cases = [
        ("abcdefgh", "", Key::ArrowDown, 1, Some(6)),
        ("abcdefgh", "", Key::ArrowUp, 6, Some(1)),
        ("abcdefgh", "", Key::ArrowDown, 6, None),
        ("abcdefgh", "", Key::ArrowUp, 1, None),
        ("ab\n", "", Key::ArrowDown, 1, Some(3)),
        ("ab\n", "", Key::ArrowDown, 3, None),
        ("ab\ncd", "readonly", Key::ArrowDown, 1, Some(4)),
        ("ab\ncd", "readonly", Key::ArrowDown, 4, None),
        ("", "", Key::ArrowDown, 0, None),
        ("", "placeholder='p q r s t'", Key::ArrowDown, 0, None),
        ("", "placeholder='p q r s t'", Key::ArrowUp, 0, None),
    ];
    for (text, attributes, arrow, at, expected) in cases {
        let (mut document, field) = field_document(&format!(
            "<input id=above><textarea id=t cols=5 {attributes} style='display:block; font:20px Ahem'>{text}</textarea><input id=below>",
        ));
        document.set_selection_range(field, at, at);
        let mut shifted = key_input(arrow.clone(), true);
        shifted.modifiers.shift = true;
        assert!(handle(&mut document, Input::Key(shifted)).key_used);
        assert_eq!(document.focused(), Some(field));
        document.set_selection_range(field, at, at);
        document.paint();
        let left = if arrow == Key::ArrowUp {
            "above"
        } else {
            "below"
        };
        press(&mut document, arrow.clone(), false);
        let name = format!("{arrow:?} at {at} in {text:?} {attributes}");
        let focused = document.focused();
        if let Some(moved) = expected {
            assert_eq!(focused, Some(field), "{name}");
            let selection = document.dom().selection_range(field);
            assert_eq!(selection, Some((moved, moved)), "{name}");
        } else {
            assert_eq!(focused, document.dom().element_by_id(left), "{name}");
        }
    }
}

#[test]
fn textarea_vertical_moves_forget_x_when_the_caret_is_placed_again() {
    type Place = fn(&mut Document, NodeId);
    // Each leaves the caret after the `x`, one character into its line.
    let places: [(&str, Place); 6] = [
        ("a click", |document, _| {
            down(document, 23., 33., 1);
            up(document, 23., 33.);
        }),
        ("a selection from Rust", |document, field| {
            document.set_selection_range(field, 8, 8);
        }),
        ("focus", |document, field| {
            document.blur();
            document.focus(field);
        }),
        ("undo", |document, _| {
            type_text(document, "y");
            press(document, Key::Character("z".into()), true);
        }),
        ("a canceled composition", |document, _| {
            preedit(document, "ka", None);
            preedit(document, "", None);
        }),
        ("navigation", |document, _| {
            handle(document, Input::Navigate(Nav::Left));
            handle(document, Input::Navigate(Nav::Right));
        }),
    ];
    for (what, place) in places {
        let (mut document, field) =
            field_document("<textarea id=t style='font:20px Ahem'>abcdef\nx\nabcdef</textarea>");
        document.set_selection_range(field, 4, 4);
        press(&mut document, Key::ArrowDown, false);
        place(&mut document, field);
        document.paint();
        assert_eq!(
            document.dom().selection_range(field),
            Some((8, 8)),
            "{what}"
        );
        press(&mut document, Key::ArrowDown, false);
        let selection = document.dom().selection_range(field);
        assert_eq!(selection, Some((10, 10)), "{what}");
    }
}

/// The model: lines of characters a column each, and the column that Up
/// and Down go back to.
#[test]
fn random_textarea_moves_and_edits_equal_a_model_of_lines_and_columns() {
    for seed in 0..60 {
        let mut random = Random::new(seed);
        let (mut document, field) =
            field_document("<textarea id=t cols=40 rows=3 style='font:20px Ahem'></textarea>");
        let mut text = String::new();
        let (mut caret, mut anchor, mut goal) = (0, 0, None);
        for step in 0..80 {
            let start = text[..caret].rfind('\n').map_or(0, |at| at + 1);
            let end = text[caret..].find('\n').map_or(text.len(), |at| caret + at);
            let (shift, ctrl) = (random.below(3) == 0, random.below(5) == 0);
            let op = random.below(10);
            let mut kept = None;
            let mut to = |at: usize| {
                kept = Some(at);
                at
            };
            let pressed = match op {
                0..=2 => {
                    let typed = random.pick(&["a", "bcd", "\n"]);
                    let (from, until) = (caret.min(anchor), caret.max(anchor));
                    text.replace_range(from..until, typed);
                    caret = from + typed.len();
                    (anchor, goal) = (caret, None);
                    if typed == "\n" {
                        press(&mut document, Key::Enter, false);
                    } else {
                        type_text(&mut document, typed);
                    }
                    None
                }
                3 => {
                    let from = if caret == anchor {
                        caret.saturating_sub(1)
                    } else {
                        caret.min(anchor)
                    };
                    // Recorded: a Backspace that deletes nothing keeps the column.
                    if from != caret.max(anchor) {
                        goal = None;
                    }
                    text.replace_range(from..caret.max(anchor), "");
                    (caret, anchor) = (from, from);
                    press(&mut document, Key::Backspace, false);
                    None
                }
                4 => Some((Key::Home, ctrl, if ctrl { 0 } else { start })),
                5 => Some((Key::End, ctrl, if ctrl { text.len() } else { end })),
                6 | 7 => {
                    let column = to(goal.unwrap_or(caret - start));
                    let at = match start.checked_sub(1) {
                        Some(above) => {
                            let first = text[..above].rfind('\n').map_or(0, |at| at + 1);
                            above.min(first + column)
                        }
                        // Alone in the document, a plain Up finds nowhere to go.
                        None if shift => 0,
                        None => continue,
                    };
                    Some((Key::ArrowUp, false, at))
                }
                _ => {
                    let column = to(goal.unwrap_or(caret - start));
                    let at = if end < text.len() {
                        let rest = &text[end + 1..];
                        end + 1 + rest.find('\n').unwrap_or(rest.len()).min(column)
                    } else if shift {
                        text.len()
                    } else {
                        continue;
                    };
                    Some((Key::ArrowDown, false, at))
                }
            };
            let at = format!("seed {seed} step {step} op {op} in {text:?}");
            if let Some((pressed, ctrl, target)) = pressed {
                let before = (caret, anchor);
                caret = target;
                if !shift {
                    anchor = caret;
                }
                // A key that moves nothing keeps the column.
                if before != (caret, anchor) || kept.is_some() {
                    goal = kept;
                }
                let mut input = key_input(pressed, true);
                input.modifiers.shift = shift;
                input.modifiers.ctrl = ctrl;
                assert!(handle(&mut document, Input::Key(input)).key_used, "{at}");
            }
            document.paint();
            assert_eq!(document.dom().value(field).as_deref(), Some(&*text), "{at}");
            let editor = document.dom().editor(field).unwrap();
            assert_eq!((editor.caret, editor.anchor), (caret, anchor), "{at}");
            // The caret's line is in view.
            let line = text[..caret].matches('\n').count() as f32 * 20.;
            let offset = document.scroll_offset(field).unwrap().1;
            assert!(
                (line - 42.0..=line + 2.0).contains(&offset),
                "{at}: {offset}"
            );
        }
    }
}

#[test]
fn textarea_keys_after_typing_in_the_same_frame_see_the_typed_lines() {
    let html = "<textarea id=t style='font:20px Ahem'></textarea>";
    for (keys, expected) in [
        (vec![Key::End], 5),
        (vec![Key::Home], 3),
        (vec![Key::ArrowUp], 2),
        (vec![Key::ArrowUp, Key::Home, Key::ArrowDown], 3),
        (vec![Key::ArrowUp, Key::ArrowDown], 5),
    ] {
        let (mut document, field) = field_document(html);
        type_text(&mut document, "ab");
        press(&mut document, Key::Enter, false);
        type_text(&mut document, "cd");
        for key in &keys {
            press(&mut document, key.clone(), false);
        }
        assert_eq!(document.focused(), Some(field));
        assert_eq!(
            document.dom().selection_range(field),
            Some((expected, expected)),
            "{keys:?}"
        );
    }
}

#[test]
fn textarea_enter_replaces_the_selection_and_leaves_change_for_blur() {
    let (mut document, field) = field_document("<textarea id=t>ab cd</textarea>");
    assert!(document.ime_field().unwrap().multiline);
    document.set_selection_range(field, 2, 3);
    press(&mut document, Key::Enter, false);
    type_text(&mut document, "\r");
    document
        .dom_mut()
        .set_text_content(field, "new default")
        .unwrap();
    assert_eq!(document.dom().value(field).as_deref(), Some("ab\ncd"));
    assert_eq!(document.dom().selection_range(field), Some((3, 3)));
    let edits = |document: &mut Document| {
        document
            .take_events()
            .into_iter()
            .filter_map(|event| {
                matches!(event.kind, EventKind::Input | EventKind::Change)
                    .then_some((event.kind, event.info.data))
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(edits(&mut document), [(EventKind::Input, None)]);
    document.blur();
    document.update_bindings(&Named::default(), &Formatters::new());
    assert_eq!(edits(&mut document), [(EventKind::Change, None)]);
}

#[test]
fn textarea_caret_and_vertical_moves_follow_the_lines_of_hebrew_text() {
    let (mut document, field) = field_document(
        "<textarea id=t rows=4 style='display:block; font:20px Ahem'>אבג דה\nab אבג\nאב cd\nxy</textarea>",
    );
    for (at, y, arrow, target) in [
        (0, 3., Key::ArrowDown, 7..=13),
        (6, 3., Key::ArrowDown, 7..=13),
        (7, 23., Key::ArrowUp, 0..=6),
        (12, 23., Key::ArrowDown, 14..=19),
        (13, 23., Key::ArrowDown, 14..=19),
        (14, 43., Key::ArrowUp, 7..=13),
        (19, 43., Key::ArrowUp, 7..=13),
    ] {
        document.set_selection_range(field, at, at);
        document.paint();
        assert_eq!(document.ime_field().unwrap().caret.y, y, "at {at}");
        press(&mut document, arrow, false);
        document.paint();
        let (moved, _) = document.dom().selection_range(field).unwrap();
        assert!(target.contains(&moved), "from {at} to {moved}");
    }
}

#[test]
fn textarea_vertical_moves_reach_a_wrapped_line_that_ends_with_a_tab() {
    // The lines: "a b", "c" with the tab, "d e".
    let (mut document, field) =
        field_document("<textarea id=t cols=4 rows=3 style='font:20px Ahem'>a b c\td e</textarea>");
    let caret_y = |document: &Document| document.ime_field().unwrap().caret.y;
    for (at, arrow) in [(2, Key::ArrowDown), (8, Key::ArrowUp)] {
        document.set_selection_range(field, at, at);
        document.paint();
        press(&mut document, arrow.clone(), false);
        document.paint();
        assert_eq!(document.focused(), Some(field), "{arrow:?} from {at}");
        assert_eq!(caret_y(&document), 23., "{arrow:?} from {at}");
    }
    // The first half of the tab is before it.
    down(&mut document, 28., 33., 1);
    up(&mut document, 28., 33.);
    assert_eq!(document.dom().selection_range(field), Some((5, 5)));
}

#[test]
fn textarea_offsets_on_the_second_line_exclude_the_first_lines_tab_box() {
    let (mut document, field) =
        field_document("<textarea id=t style='display:block; font:20px Ahem'>a\tb\ncde</textarea>");
    document.set_selection_range(field, 5, 5);
    document.paint();
    let caret = document.ime_field().unwrap().caret;
    assert_eq!((caret.x, caret.y), (23., 23.));
    down(&mut document, 43., 33., 1);
    up(&mut document, 43., 33.);
    assert_eq!(document.dom().selection_range(field), Some((6, 6)));
}

#[test]
fn a_held_enter_adds_a_line_each_repeat_up_to_maxlength() {
    let (mut document, field) =
        field_document("<textarea id=t maxlength=5 style='font: 20px Ahem'>ab</textarea>");
    document.set_selection_range(field, 2, 2);
    for repeat in [false, true, true, true, true] {
        let mut input = key_input(Key::Enter, true);
        input.repeat = repeat;
        assert!(handle(&mut document, Input::Key(input)).key_used);
        type_text(&mut document, "\r");
    }
    assert_eq!(document.dom().value(field).as_deref(), Some("ab\n\n\n"));
    document.paint();
    let caret = document.ime_field().unwrap().caret;
    assert_eq!((caret.x, caret.height), (3., 20.));
    // The last, empty line is in view at the bottom of the two rows.
    assert_eq!(document.scroll_offset(field), Some((0., 38.)));
}

#[test]
fn enter_in_a_full_textarea_is_reported_once_and_changes_nothing() {
    let (mut document, field) = field_document("<textarea id=t></textarea>");
    let full = "x".repeat(MAX_FIELD_VALUE);
    document.dom_mut().set_value(field, &full);
    document.take_events();
    for _ in 0..2 {
        press(&mut document, Key::Enter, false);
    }
    assert!(document.dom().value(field) == Some(full));
    assert!(
        document
            .take_events()
            .iter()
            .all(|event| event.kind != EventKind::Input)
    );
    let reports = document.update_bindings(&Named::default(), &Formatters::new());
    let cut = reports
        .iter()
        .filter(|report| report.message.contains("longer than"));
    assert_eq!(cut.count(), 1, "{reports:?}");
}

#[test]
fn navigation_and_labels_keep_a_textareas_caret_and_navigation_selects_an_input() {
    let html = "<label for=t style='display: block'>name</label><input id=u value=abcd>";
    for (field, navigated) in [
        ("<textarea id=t>ab\ncd</textarea>", (2, 2)),
        ("<input id=t value=abcde>", (0, 5)),
    ] {
        let (mut document, field) = field_document(&format!("{html}{field}"));
        let other = document.dom().element_by_id("u").unwrap();
        for (input, expected) in [
            (Input::Navigate(Nav::Next), navigated),
            (Input::Navigate(Nav::Down), navigated),
        ] {
            document.set_selection_range(field, 2, 2);
            assert!(document.focus(other));
            document.paint();
            handle(&mut document, input);
            assert_eq!(document.focused(), Some(field));
            assert_eq!(document.dom().selection_range(field), Some(expected));
        }
        document.set_selection_range(field, 2, 2);
        assert!(document.focus(other));
        document.paint();
        down(&mut document, 10., 5., 1);
        up(&mut document, 10., 5.);
        assert_eq!(document.focused(), Some(field));
        assert_eq!(document.dom().selection_range(field), Some((2, 2)));
    }
}
