//! Compositions: their events, commits, interruptions and undo.

use super::*;
use crate::limits::MAX_FIELD_VALUE;

#[test]
fn ime_cursor_ends_in_a_textarea_count_a_crlf_as_one_line_break() {
    for (text, cursor, value, selection) in [
        ("a\r\nbc", (3, 4), "xa\nbcy", (3, 4)),
        ("a\r\nbc", (0, 2), "xa\nbcy", (1, 3)),
        ("\r\n\r\né", (4, 6), "x\n\néy", (3, 5)),
        ("a\tb\rc", (2, 4), "xab\ncy", (2, 4)),
    ] {
        let (mut document, field) = field_document("<textarea id=t>xy</textarea>");
        document.set_selection_range(field, 1, 1);
        preedit(&mut document, text, Some(cursor));
        assert_eq!(document.dom().value(field).as_deref(), Some(value));
        let editor = document.dom().editor(field).unwrap();
        assert_eq!(editor.selection(), selection, "{text:?} {cursor:?}");
        assert_eq!(editor.composition, Some((1, value.len() - 1)));
    }
}

#[test]
fn a_commit_of_several_lines_keeps_to_maxlength_and_undoes_whole() {
    let (mut document, field) =
        field_document("<textarea id=t maxlength=6 style='font: 20px Ahem'>ab</textarea>");
    document.set_selection_range(field, 2, 2);
    preedit(&mut document, "k\nk\nk\nk", None);
    assert_eq!(document.dom().value(field).as_deref(), Some("abk\nk\nk\nk"));
    handle(&mut document, Input::Commit("1\r\n2\r\n3".into()));
    assert_eq!(document.dom().value(field).as_deref(), Some("ab1\n2\n"));
    assert_eq!(document.dom().selection_range(field), Some((6, 6)));
    press(&mut document, Key::Character("z".into()), true);
    assert_eq!(document.dom().value(field).as_deref(), Some("ab"));
}

#[test]
fn a_commit_without_a_preedit_types_its_line_breaks_into_a_textarea_alone() {
    for (body, expected) in [
        ("<textarea id=t>x</textarea>", "a\nbx"),
        ("<input id=t value=x>", "abx"),
    ] {
        let (mut document, field) = field_document(body);
        handle(&mut document, Input::Commit("a\r\nb".into()));
        assert_eq!(document.dom().value(field).as_deref(), Some(expected));
    }
}

#[test]
fn a_textareas_scrollbar_takes_focus_without_selecting_text_or_ending_composition() {
    let (mut document, field) = wheeled_textarea("");
    document.blur();
    document.paint();
    for clicks in 1..=3 {
        down(&mut document, 133., 35., clicks);
        up(&mut document, 133., 35.);
        document.paint();
        assert_eq!(document.focused(), Some(field));
        assert_eq!(document.dom().selection_range(field), Some((1, 1)));
        assert_eq!(document.scroll_offset(field), Some((0., 60.)));
    }
    preedit(&mut document, "k", Some((1, 1)));
    document.paint();
    let before = document.scroll_offset(field).unwrap().1;
    down(&mut document, 133., 35., 1);
    up(&mut document, 133., 35.);
    document.paint();
    assert!(document.ime_field().unwrap().composing);
    assert_eq!(document.dom().selection_range(field), Some((2, 2)));
    assert!(document.scroll_offset(field).unwrap().1 > before);
}

#[test]
fn a_press_on_the_label_of_a_composing_field_commits_it_then_focuses_it_again() {
    for field in ["<textarea id=t></textarea>", "<input id=t>"] {
        let (mut document, field) = field_document(&format!(
            "<label id=l for=t style='display: block'>name</label>{field}"
        ));
        preedit(&mut document, "ka", Some((2, 2)));
        document.paint();
        document.take_events();
        // Recorded with a textarea.
        down(&mut document, 10., 5., 1);
        let events = log(&mut document);
        let from = events.iter().position(|e| e == "pointerdown #l").unwrap();
        assert_eq!(
            events[from + 1..],
            ["compositionend #t", "change #t", "blur #t", "focusout #t"]
        );
        assert_eq!(document.focused(), None);
        up(&mut document, 10., 5.);
        assert_eq!(
            log(&mut document),
            [
                "pointerup #l",
                "click #l",
                "focus #t",
                "focusin #t",
                "click #t"
            ]
        );
        assert_eq!(document.focused(), Some(field));
        assert_eq!(document.dom().selection_range(field), Some((2, 2)));
    }
}

#[test]
fn composition_actions_bubble_and_keys_are_claimed_without_editing_or_navigating() {
    let mut document = bound(
        SHEET,
        "<div data-on-compositionstart=start data-on-compositionupdate=update data-on-compositionend=end data-on-keydown=down data-on-keyup=up><input id=t value=abc><input></div>",
    );
    document.paint();
    let field = document.dom().element_by_id("t").unwrap();
    assert!(document.focus(field));
    document.set_selection_range(field, 1, 2);
    let generation = document.ime_field().unwrap().generation;
    preedit(&mut document, "に", Some((3, 3)));
    let actions = document.take_actions();
    assert_eq!(actions.len(), 2);
    assert_eq!(actions[0].event.data.as_deref(), Some("b"));
    assert_eq!(actions[1].event.data.as_deref(), Some("に"));
    assert_ne!(actions[1].element, field);
    document.take_events();
    for k in [
        Key::Tab,
        Key::Enter,
        Key::Escape,
        Key::ArrowUp,
        Key::ArrowLeft,
        Key::Backspace,
        Key::PageDown,
        Key::Character("x".into()),
    ] {
        for pressed in [true, false] {
            assert!(handle(&mut document, Input::Key(key_input(k.clone(), pressed))).key_used);
        }
        type_text(&mut document, "x");
        let events = document.take_events();
        assert_eq!(
            events.iter().map(|e| e.kind).collect::<Vec<_>>(),
            [EventKind::KeyDown, EventKind::KeyUp]
        );
        assert!(events.iter().all(|e| e.info.composing));
        let actions = document.take_actions();
        assert_eq!(actions.len(), 2);
        assert!(actions.iter().all(|a| a.event.composing));
        assert_eq!(document.focused(), Some(field));
        assert_eq!(document.dom().value(field).as_deref(), Some("aにc"));
        assert_eq!(document.dom().selection_range(field), Some((2, 2)));
    }
    preedit(&mut document, "", None);
    assert_eq!(document.dom().value(field).as_deref(), Some("ac"));
    let actions = document.take_actions();
    assert_eq!(actions.last().unwrap().kind, EventKind::CompositionEnd);
    assert_eq!(actions.last().unwrap().event.data.as_deref(), Some(""));
    assert_eq!(document.ime_field().unwrap().generation, generation);
}

#[test]
fn a_commit_without_preedit_replaces_the_selection_and_joins_typing() {
    let (mut document, field) = field_document("<input id=t value=abc>");
    document.set_selection_range(field, 1, 2);
    handle(&mut document, Input::Focus);
    document.take_events();
    handle(&mut document, Input::Commit("é".into()));
    let events = document.take_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::Input);
    assert_eq!(events[0].info.data.as_deref(), Some("é"));
    assert!(!events[0].info.composing);
    type_text(&mut document, "d");
    assert_eq!(document.dom().value(field).as_deref(), Some("aédc"));
    press(&mut document, Key::Enter, false);
    let change = document
        .take_events()
        .into_iter()
        .find(|e| e.kind == EventKind::Change)
        .unwrap();
    assert_eq!(change.info.data, None);
    assert!(!change.info.composing);
    press(&mut document, Key::Character("z".into()), true);
    assert_eq!(document.dom().value(field).as_deref(), Some("abc"));
    assert_eq!(document.dom().selection_range(field), Some((1, 2)));
}

#[test]
fn surrounding_bytes_snap_inward_keep_the_selection_and_undo_together() {
    let (mut document, field) = field_document("<input id=t value='éax猫😀z'>");
    document.set_selection_range(field, 2, 3);
    handle(
        &mut document,
        Input::DeleteSurrounding {
            before: 2,
            after: 2,
        },
    );
    assert_eq!(document.dom().value(field).as_deref(), Some("éx猫😀z"));
    assert_eq!(document.dom().selection_range(field), Some((1, 2)));
    handle(
        &mut document,
        Input::DeleteSurrounding {
            before: usize::MAX,
            after: usize::MAX,
        },
    );
    assert_eq!(document.dom().value(field).as_deref(), Some("x"));
    press(&mut document, Key::Character("z".into()), true);
    assert_eq!(document.dom().value(field).as_deref(), Some("éx猫😀z"));
    press(&mut document, Key::Character("z".into()), true);
    assert_eq!(document.dom().value(field).as_deref(), Some("éax猫😀z"));
    assert_eq!(document.dom().selection_range(field), Some((2, 3)));
    press(&mut document, Key::Character("y".into()), true);
    assert_eq!(document.dom().selection_range(field), Some((1, 2)));
}

#[test]
fn surrounding_deletion_joins_a_commit_and_survives_cancel() {
    for cancel in [false, true] {
        let (mut document, field) = field_document("<input id=t value='aé猫b'>");
        document.set_selection_range(field, 2, 2);
        let generation = document.ime_field().unwrap().generation;
        preedit(&mut document, "abc", Some((1, 2)));
        document.take_events();
        handle(
            &mut document,
            Input::DeleteSurrounding {
                before: 2,
                after: 3,
            },
        );
        let events = document.take_events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, EventKind::Input);
        assert!(events[0].info.composing);
        assert_eq!(document.dom().value(field).as_deref(), Some("aabcb"));
        assert_eq!(document.dom().selection_range(field), Some((2, 3)));
        preedit(&mut document, "か", None);
        if cancel {
            preedit(&mut document, "", None);
            assert_eq!(document.dom().value(field).as_deref(), Some("ab"));
        } else {
            handle(&mut document, Input::Commit("蚊".into()));
            assert_eq!(document.dom().value(field).as_deref(), Some("a蚊b"));
        }
        assert_eq!(document.ime_field().unwrap().generation, generation);
        press(&mut document, Key::Character("z".into()), true);
        assert_eq!(document.dom().value(field).as_deref(), Some("aé猫b"));
        assert_eq!(document.dom().selection_range(field), Some((2, 2)));
    }
}

#[test]
fn disruptions_commit_once_before_blur_and_switch_the_ime_input() {
    for cause in [
        "off", "window", "press", "drag", "left", "right", "focus", "blur", "outside", "hide",
        "disable",
    ] {
        let (mut document, field) = field_document("<input id=t><input id=u>");
        let other = document.dom().element_by_id("u").unwrap();
        let generation = document.ime_field().unwrap().generation;
        if cause == "drag" {
            down(&mut document, 10.0, 15.0, 1);
        }
        preedit(&mut document, "abc", Some((1, 1)));
        document.paint();
        document.take_events();
        assert_eq!(document.ime_field().unwrap().generation, generation);
        match cause {
            "off" => {
                handle(&mut document, Input::ImeDisabled);
            }
            "window" => {
                handle(&mut document, Input::Blur);
            }
            "press" => down(&mut document, 28.0, 15.0, 1),
            "drag" => move_to(&mut document, 48.0, 15.0),
            "left" => {
                handle(&mut document, Input::Navigate(Nav::Left));
            }
            "right" => {
                handle(&mut document, Input::Navigate(Nav::Right));
            }
            "focus" => assert!(document.focus(other)),
            "blur" => document.blur(),
            "outside" => down(&mut document, 20.0, 47.0, 1),
            "hide" => document
                .dom_mut()
                .set_style_property(field, "display", "none")
                .unwrap(),
            "disable" => document
                .dom_mut()
                .set_attribute(field, "disabled", "")
                .unwrap(),
            _ => unreachable!(),
        }
        document.paint();
        document.update_bindings(&Named::default(), &Formatters::new());
        assert_eq!(
            document.dom().value(field).as_deref(),
            Some("abc"),
            "{cause}"
        );
        let events = document.take_events();
        let edits: Vec<_> = events
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    EventKind::Input
                        | EventKind::CompositionEnd
                        | EventKind::Change
                        | EventKind::Blur
                )
            })
            .collect();
        let mut expected = vec![EventKind::CompositionEnd];
        if matches!(cause, "focus" | "blur" | "outside" | "hide" | "disable") {
            expected.extend([EventKind::Change, EventKind::Blur]);
        }
        assert_eq!(
            edits.iter().map(|e| e.kind).collect::<Vec<_>>(),
            expected,
            "{cause}"
        );
        assert_eq!(edits[0].info.data.as_deref(), Some("abc"));
        if let Some(owner) = document.ime_field() {
            assert!(!owner.composing);
            assert_ne!(owner.generation, generation);
        }
        if cause == "off" {
            press(&mut document, Key::Character("z".into()), true);
            assert_eq!(document.dom().value(field).as_deref(), Some(""));
        }
    }
}

#[test]
fn an_interrupted_composition_keeps_to_maxlength() {
    let (mut document, field) = field_document("<input id=t value=abc maxlength=5>");
    press(&mut document, Key::End, false);
    preedit(&mut document, "defg", Some((0, 1)));
    document.take_events();
    handle(&mut document, Input::ImeDisabled);
    let events: Vec<_> = document
        .take_events()
        .into_iter()
        .map(|event| (event.kind, event.info.data.unwrap(), event.info.composing))
        .collect();
    assert_eq!(
        events,
        [
            (EventKind::CompositionUpdate, "defg".into(), false),
            (EventKind::Input, "de".into(), true),
            (EventKind::CompositionEnd, "defg".into(), false),
        ]
    );
    assert_eq!(document.dom().value(field).as_deref(), Some("abcde"));
    assert_eq!(document.dom().selection_range(field), Some((5, 5)));
    press(&mut document, Key::Character("z".into()), true);
    assert_eq!(document.dom().value(field).as_deref(), Some("abc"));
}

#[test]
fn rust_interruptions_are_silent_and_switch_the_ime_input() {
    for cause in [
        "value",
        "equal",
        "selection",
        "readonly",
        "type",
        "remove",
        "ancestor",
    ] {
        let (mut document, field) = field_document("<div id=p><input id=t></div>");
        let parent = document.dom().parent(field).unwrap();
        let generation = document.ime_field().unwrap().generation;
        preedit(&mut document, "abc", Some((0, 2)));
        document.take_events();
        match cause {
            "value" => assert!(document.dom_mut().set_value(field, "new")),
            "equal" => assert!(document.dom_mut().set_value(field, "abc")),
            "selection" => assert!(document.set_selection_range(field, 0, 1)),
            "readonly" => document
                .dom_mut()
                .set_attribute(field, "readonly", "")
                .unwrap(),
            "type" => document
                .dom_mut()
                .set_attribute(field, "type", "password")
                .unwrap(),
            "remove" => document.dom_mut().remove(field),
            "ancestor" => document.dom_mut().remove(parent),
            _ => unreachable!(),
        }
        assert!(document.take_events().is_empty());
        if let Some(owner) = document.ime_field() {
            assert!(!owner.composing);
            assert_ne!(owner.generation, generation);
        }
        if document.dom().contains(field) {
            assert_eq!(
                document.dom().value(field).as_deref(),
                Some(if cause == "value" { "new" } else { "abc" })
            );
            let selection = if cause == "selection" { (0, 1) } else { (3, 3) };
            assert_eq!(
                document.dom().selection_range(field),
                Some(selection),
                "{cause}"
            );
        }
        document.paint();
        document.update_bindings(&Named::default(), &Formatters::new());
        assert!(
            !document
                .take_events()
                .iter()
                .any(|e| matches!(e.kind, EventKind::Input | EventKind::CompositionEnd))
        );
    }
}

/// Presses Control+`letter` until the value stops changing.
fn exhaust(document: &mut Document, field: NodeId, letter: &str) {
    loop {
        document.take_events();
        press(document, Key::Character(letter.into()), true);
        if !document
            .take_events()
            .iter()
            .any(|event| event.kind == EventKind::Input)
        {
            break;
        }
        assert!(document.dom().value(field).is_some());
    }
}

#[test]
fn random_compositions_pair_their_events_paint_as_fresh_builds_and_undo_whole() {
    let texts = ["a", "ka", "に本", "a😀b", "e\u{301}", "", "x\r\ny"];
    for seed in 0..80 {
        let mut random = Random::new(seed);
        let body = random.pick(&[
            "<input id=t value='é猫b' size=5>",
            "<input id=t value=abc maxlength=5>",
            "<input id=t placeholder=p>",
            "<textarea id=t cols=4 maxlength=9>é猫\nb</textarea>",
        ]);
        let (mut document, field) = field_document(body);
        let start = document.dom().value(field).unwrap();
        document.update_bindings(&Named::default(), &Formatters::new());
        document.take_events();
        let mut open = false;
        for step in 0..30 {
            let text = random.pick(&texts);
            match random.below(12) {
                0..=4 => {
                    let cursor = (random.below(4) != 0).then(|| (random.below(9), random.below(9)));
                    preedit(&mut document, text, cursor);
                }
                5 | 6 => {
                    handle(&mut document, Input::Commit(text.into()));
                }
                7 => {
                    let (before, after) = (random.below(5), random.below(5));
                    handle(&mut document, Input::DeleteSurrounding { before, after });
                }
                8 => {
                    handle(&mut document, Input::ImeDisabled);
                }
                9 => type_text(&mut document, text),
                10 => {
                    let nav = [Nav::Left, Nav::Right][random.below(2)];
                    handle(&mut document, Input::Navigate(nav));
                }
                _ => {
                    let key = [Key::Backspace, Key::Delete, Key::ArrowLeft, Key::End];
                    press(&mut document, key[random.below(4)].clone(), false);
                }
            }
            let at = format!("seed {seed} step {step}");
            for event in document.take_events() {
                match event.kind {
                    EventKind::CompositionStart => {
                        assert!(!open, "{at}");
                        open = true;
                    }
                    EventKind::CompositionUpdate => assert!(open, "{at}"),
                    EventKind::CompositionEnd => {
                        assert!(open, "{at}");
                        open = false;
                    }
                    _ => assert_eq!(event.info.composing, open, "{at}"),
                }
            }
            assert_eq!(document.ime_field().unwrap().composing, open, "{at}");
            let value = document.dom().value(field).unwrap();
            let editor = document.dom().editor(field).unwrap();
            let (from, to) = editor.composition.unwrap_or((0, value.len()));
            for index in [editor.caret, editor.anchor] {
                assert!(value.is_char_boundary(index), "{at}");
                assert!((from..=to).contains(&index), "{at}");
            }
            if random.below(3) == 0 {
                document.paint();
                let mut fresh = Document::new(document.dom().clone());
                fresh.set_sheets(vec![sheet(SHEET)]);
                fresh.set_viewport(VIEWPORT);
                fresh.paint();
                let (x, y) = document.scroll_offset(field).unwrap();
                fresh.scroll_to(field, x, y);
                fresh.paint();
                assert_eq!(
                    dump::display_list(&document),
                    dump::display_list(&fresh),
                    "{at} in {value:?}"
                );
            }
        }
        handle(&mut document, Input::ImeDisabled);
        let end = document.dom().value(field).unwrap();
        exhaust(&mut document, field, "z");
        assert_eq!(document.dom().value(field).unwrap(), start, "seed {seed}");
        exhaust(&mut document, field, "y");
        assert_eq!(document.dom().value(field).unwrap(), end, "seed {seed}");
    }
}

#[test]
fn a_preedit_past_the_value_limit_is_cut_with_one_diagnostic_and_can_be_canceled() {
    let (mut document, field) = field_document("<input id=t>");
    let full = "x".repeat(MAX_FIELD_VALUE - 4);
    document.dom_mut().set_value(field, &full);
    document.set_selection_range(field, 1, 1);
    for _ in 0..2 {
        preedit(&mut document, "にほ", Some((3, 6)));
        assert_eq!(
            document.dom().value(field).unwrap().len(),
            MAX_FIELD_VALUE - 1
        );
        assert_eq!(document.dom().selection_range(field), Some((2, 2)));
    }
    document.paint();
    let reports = document.update_bindings(&Named::default(), &Formatters::new());
    let cut = reports.iter().filter(|r| r.message.contains("longer than"));
    assert_eq!(cut.count(), 1, "{reports:?}");
    preedit(&mut document, "", None);
    assert_eq!(document.dom().value(field).unwrap(), full);
}

#[test]
fn a_late_commit_after_an_interruption_is_typed_text_in_a_step_of_its_own() {
    let (mut document, field) = field_document("<input id=t>");
    preedit(&mut document, "ka", Some((2, 2)));
    handle(&mut document, Input::ImeDisabled);
    document.take_events();
    handle(&mut document, Input::Commit("か".into()));
    let events = document.take_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::Input);
    assert!(!events[0].info.composing);
    for value in ["kaか", "ka", ""] {
        assert_eq!(document.dom().value(field).as_deref(), Some(value));
        press(&mut document, Key::Character("z".into()), true);
    }
}

#[test]
fn an_interruption_in_a_full_field_keeps_none_of_the_composition() {
    let (mut document, field) = field_document("<input id=t value=abc maxlength=3>");
    press(&mut document, Key::End, false);
    preedit(&mut document, "x", Some((1, 1)));
    assert_eq!(document.dom().value(field).as_deref(), Some("abcx"));
    handle(&mut document, Input::Blur);
    assert_eq!(document.dom().value(field).as_deref(), Some("abc"));
    assert_eq!(document.dom().selection_range(field), Some((3, 3)));
    assert!(!document.ime_field().unwrap().composing);
}

#[test]
fn ime_cursor_ends_skip_dropped_control_characters_and_land_on_characters() {
    // `\u{85}` is a control character of two bytes.
    for (text, cursor, value, selection) in [
        ("a\tbc", (2, 4), "xabcy", (2, 4)),
        ("a\tbc", (3, 3), "xabcy", (3, 3)),
        ("a\tbc", (0, 1), "xabcy", (1, 2)),
        ("a\tbc", (1, 2), "xabcy", (2, 2)),
        ("\t\nab", (0, 2), "xaby", (1, 1)),
        ("ab\n", (2, 3), "xaby", (3, 3)),
        ("\u{85}é\u{85}猫", (2, 6), "xé猫y", (1, 3)),
        ("\u{85}é\u{85}猫", (1, 7), "xé猫y", (1, 3)),
        ("é\t猫", (1, 5), "xé猫y", (1, 3)),
        ("é\t猫", (3, usize::MAX), "xé猫y", (3, 6)),
        ("é猫", (1, 4), "xé猫y", (1, 3)),
        ("é猫", (2, 100), "xé猫y", (3, 6)),
    ] {
        for (from, to) in [cursor, (cursor.1, cursor.0)] {
            let (mut document, field) = field_document("<input id=t value=xy>");
            document.set_selection_range(field, 1, 1);
            preedit(&mut document, text, Some((from, to)));
            assert_eq!(document.dom().value(field).as_deref(), Some(value));
            let editor = document.dom().editor(field).unwrap();
            assert_eq!(editor.selection(), selection, "{text:?} {from} {to}");
            assert_eq!(editor.composition, Some((1, value.len() - 1)));
        }
    }
}

#[test]
fn a_preedit_cut_after_a_control_character_keeps_its_cursor_in_the_kept_text() {
    let (mut document, field) = field_document("<input id=t>");
    let full = "x".repeat(MAX_FIELD_VALUE - 4);
    for (cursor, selection) in [((1, 4), (0, 3)), ((4, 7), (3, 3)), ((7, 7), (3, 3))] {
        document.dom_mut().set_value(field, &full);
        document.set_selection_range(field, 0, 0);
        preedit(&mut document, "\tにほ", Some(cursor));
        assert_eq!(
            document.dom().value(field).unwrap().len(),
            MAX_FIELD_VALUE - 1
        );
        let editor = document.dom().editor(field).unwrap();
        assert_eq!(editor.composition, Some((0, 3)));
        assert_eq!(editor.selection(), selection, "{cursor:?}");
    }
}
