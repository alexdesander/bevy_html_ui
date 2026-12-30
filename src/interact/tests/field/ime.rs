//! What a document tells the input method of the system.

use super::*;

#[test]
fn a_readonly_or_disabled_textarea_has_no_ime_field() {
    let (mut document, field) = field_document("<textarea id=t readonly>ab</textarea>");
    assert!(document.ime_field().is_none());
    preedit(&mut document, "k", None);
    handle(&mut document, Input::Commit("k".into()));
    assert_eq!(document.dom().value(field).as_deref(), Some("ab"));
    document
        .dom_mut()
        .remove_attribute(field, "readonly")
        .unwrap();
    document.paint();
    assert!(document.ime_field().unwrap().multiline);
    document
        .dom_mut()
        .set_attribute(field, "disabled", "")
        .unwrap();
    document.paint();
    assert!(document.ime_field().is_none());
}

#[test]
fn navigation_wrapping_to_the_only_field_keeps_its_ime_cursor() {
    let (mut document, field) = field_document("<input id=t value=ab>");
    document.set_selection_range(field, 1, 1);
    preedit(&mut document, "é", Some((1, usize::MAX)));
    handle(&mut document, Input::Navigate(Nav::Next));
    assert_eq!(document.dom().selection_range(field), Some((1, 2)));
    handle(
        &mut document,
        Input::DeleteSurrounding {
            before: 1,
            after: 1,
        },
    );
    assert_eq!(document.dom().value(field).as_deref(), Some("é"));
    assert_eq!(document.dom().selection_range(field), Some((0, 1)));
}

#[test]
fn ime_ownership_tracks_focus_and_reads_the_current_inputmode() {
    let (mut document, field) =
        field_document("<input id=t><input id=p type=password><button id=b>go</button>");
    let password = document.dom().element_by_id("p").unwrap();
    let button = document.dom().element_by_id("b").unwrap();
    let owner = document.ime_field().unwrap();
    assert!(owner.ime && !owner.multiline && !owner.composing);
    assert_eq!(owner.mode, InputMode::Text);
    for (name, mode) in [
        ("none", InputMode::None),
        ("decimal", InputMode::Decimal),
        ("NuMeRiC", InputMode::Numeric),
        ("tel", InputMode::Tel),
        ("search", InputMode::Search),
        ("email", InputMode::Email),
        ("url", InputMode::Url),
        ("text", InputMode::Text),
        ("bogus", InputMode::Text),
    ] {
        document
            .dom_mut()
            .set_attribute(field, "inputmode", name)
            .unwrap();
        assert_eq!(document.ime_field().unwrap().mode, mode);
    }
    assert!(document.focus(password));
    let secret = document.ime_field().unwrap();
    assert_eq!(secret.node, password);
    assert!(!secret.ime);
    assert_ne!(owner.generation, secret.generation);
    preedit(&mut document, "x", None);
    assert_eq!(document.dom().value(password).as_deref(), Some(""));
    assert!(document.focus(button));
    assert_eq!(document.ime_field(), None);
    assert!(document.focus(field));
    assert_ne!(document.ime_field().unwrap().generation, owner.generation);
    document
        .dom_mut()
        .set_attribute(field, "readonly", "")
        .unwrap();
    assert_eq!(document.ime_field(), None);
    document
        .dom_mut()
        .remove_attribute(field, "readonly")
        .unwrap();
    document
        .dom_mut()
        .set_attribute(field, "disabled", "")
        .unwrap();
    assert_eq!(document.ime_field(), None);
}

#[test]
fn ime_caret_follows_transform_scroll_and_the_hidden_cursor() {
    let (mut document, field) =
        field_document("<input id=t style='width: 60px; transform-origin: 0 0'>");
    let start = document.ime_field().unwrap().caret;
    assert_eq!(start.width, 1.0);
    assert!(start.height > 0.0);
    document
        .dom_mut()
        .set_style_property(field, "transform", "translate(10px, 30px) scale(2)")
        .unwrap();
    document.paint();
    let transformed = document.ime_field().unwrap().caret;
    assert_eq!(transformed.x, 4.0 + 10.0 + 2.0 * (start.x - 4.0));
    assert_eq!(transformed.y, 4.0 + 30.0 + 2.0 * (start.y - 4.0));
    assert_eq!(transformed.width, 2.0);
    assert_eq!(transformed.height, 2.0 * start.height);
    preedit(&mut document, "abcdef", Some((1, 1)));
    document.paint();
    assert_eq!(document.ime_field().unwrap().caret.x, transformed.x + 40.0);
    preedit(&mut document, "abcdef", None);
    document.paint();
    assert!(caret(&document, field).is_none());
    let scroll = document.scroll_offset(field).unwrap().0;
    assert!(scroll > 0.0);
    assert_eq!(
        document.ime_field().unwrap().caret.x,
        transformed.x + 2.0 * (120.0 - scroll)
    );
}

#[test]
fn the_ime_edits_only_an_editable_text_field() {
    for body in [
        "<input id=t type=password value=abc>",
        "<input id=t value=abc readonly>",
        "<input id=t type=range value=50>",
        "<input id=t type=checkbox value=abc>",
        "<button id=t>b</button>",
        "<input id=t value=abc data-off>",
    ] {
        let (mut document, field) = field_document(body);
        if body.contains("data-off") {
            // Focus leaves at the next update only.
            document
                .dom_mut()
                .set_attribute(field, "disabled", "")
                .unwrap();
        }
        document.update_bindings(&Named::default(), &Formatters::new());
        document.take_events();
        let value = document.dom().value(field);
        let generation = document.dom().ime_generation;
        preedit(&mut document, "か", Some((0, 3)));
        for input in [
            Input::DeleteSurrounding {
                before: 1,
                after: 1,
            },
            Input::ImeDisabled,
        ] {
            handle(&mut document, input);
        }
        assert_eq!(document.dom().value(field), value, "{body}");
        assert!(document.take_events().is_empty(), "{body}");
        assert_eq!(document.dom().ime_generation, generation, "{body}");
    }
    let mut document = new_document(SHEET, "<input id=t value=abc>", VIEWPORT);
    document.paint();
    preedit(&mut document, "か", None);
    handle(&mut document, Input::Commit("か".into()));
    assert_eq!(document.ime_field(), None);
    assert!(document.take_events().is_empty());
}

#[test]
fn the_ime_caret_follows_a_scrolled_ancestor_and_survives_a_stale_layout() {
    let (mut document, field) = field_document(
        "<div id=s style='height: 60px; overflow: auto'><input id=t placeholder=猫猫><div style='height: 300px'></div></div>",
    );
    let empty = document.ime_field().unwrap().caret;
    assert!(empty.height > 0.0);
    // The layout still holds the placeholder's bytes.
    preedit(&mut document, "a猫b", Some((1, 4)));
    document.ime_field().unwrap();
    document.paint();
    let composed = document.ime_field().unwrap().caret;
    assert_eq!(
        (composed.x, composed.y, composed.height),
        (empty.x + 40.0, empty.y, empty.height)
    );
    let scroller = document.dom().element_by_id("s").unwrap();
    document.scroll_to(scroller, 0.0, 15.0);
    document.paint();
    let scrolled = document.ime_field().unwrap();
    assert_eq!(
        (scrolled.caret.x, scrolled.caret.y),
        (composed.x, composed.y - 15.0)
    );
    assert!(scrolled.composing);
    assert_eq!(document.dom().value(field).as_deref(), Some("a猫b"));
}
