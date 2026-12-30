//! Text fields that show their data while someone types in them.

use super::*;

#[test]
fn a_same_frame_reset_of_a_string_replaces_the_focused_edit() {
    for (before, typed) in [("", "q"), ("1", "0"), ("1", ".0")] {
        let mut data = Data::new();
        data.change(|settings| settings.name = before.into());
        let (mut document, _) = page("<input id=t data-value=settings.name>", &data);
        type_into(&mut document, &data, "t", typed);
        let writes = document.take_writes();
        let [write] = writes.as_slice() else { panic!() };
        write.apply(&mut data.settings).unwrap();
        document.report_write(write, Ok(()));
        assert_eq!(data.settings.name, format!("{before}{typed}"));
        data.change(|settings| settings.name = before.into());
        frame(&mut document, &mut data);
        assert_eq!(value(&document, "t"), before);
    }
}

#[test]
fn half_typed_numbers_are_not_written_or_reported_and_a_focused_field_is_not_rewritten() {
    let mut data = Data::new();
    let (mut document, _) = page(
        "<input id=v data-value=\"settings.volume\"><input id=l data-value=\"settings.level\">",
        &data,
    );
    assert_eq!(value(&document, "v"), "0.5");
    let field = id(&document, "v");
    document.focus(field);
    press(&mut document, &data, Key::End);
    for _ in 0..3 {
        press(&mut document, &data, Key::Backspace);
    }
    assert_eq!(value(&document, "v"), "");
    // Typed text, or a backspace for `None`, and the volume written after.
    for (text, written) in [
        (Some("-"), 0.5),
        (None, 0.5),
        (Some("1"), 1.0),
        (Some("."), 1.0),
        (Some("5"), 1.5),
        (Some("0"), 1.5),
    ] {
        match text {
            Some(text) => handle(&mut document, &data, Input::Text(text.into())),
            None => press(&mut document, &data, Key::Backspace),
        }
        let (results, diagnostics) = frame(&mut document, &mut data);
        assert!(diagnostics.is_empty(), "{text:?}: {diagnostics:?}");
        assert!(results.len() <= 1);
        assert_eq!(data.settings.volume, written, "after {text:?}");
    }
    // `1.50` reads as the 1.5 written, so the focused field keeps its text.
    assert_eq!(value(&document, "v"), "1.50");
    // Half-typed text stays while the bindings read the data again.
    press(&mut document, &data, Key::Backspace);
    press(&mut document, &data, Key::Backspace);
    data.change(|_| {});
    let (results, diagnostics) = frame(&mut document, &mut data);
    assert_eq!(kinds(&results), [Some(WriteErrorKind::Unfinished)]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(value(&document, "v"), "1.");
    // Another number from the data shows in the focused field.
    data.change(|settings| settings.volume = 2.0);
    frame(&mut document, &mut data);
    assert_eq!(value(&document, "v"), "2");
    // Text that never reads as a number is not reported either.
    type_into(&mut document, &data, "l", "x");
    let (results, diagnostics) = frame(&mut document, &mut data);
    assert_eq!(kinds(&results), [Some(WriteErrorKind::Unfinished)]);
    assert!(diagnostics.is_empty());
    document.blur();
    data.change(|settings| settings.level = 9);
    frame(&mut document, &mut data);
    assert_eq!(value(&document, "l"), "9");
}

#[test]
fn live_preedit_survives_its_own_write_and_ends_on_a_different_bound_value() {
    let mut data = Data::new();
    let (mut document, diagnostics) = page("<input id=t data-value='settings.name'>", &data);
    assert!(diagnostics.is_empty());
    assert!(document.focus(id(&document, "t")));
    press(&mut document, &data, Key::End);
    let generation = document.ime_field().unwrap().generation;
    for text in ["ka", "か"] {
        handle(
            &mut document,
            &data,
            Input::Preedit {
                text: text.into(),
                cursor: Some((0, text.len())),
            },
        );
    }
    let (writes, diagnostics) = frame(&mut document, &mut data);
    assert!(diagnostics.is_empty());
    assert!(writes.iter().all(Result::is_ok));
    assert_eq!(data.settings.name, "Annか");
    let owner = document.ime_field().unwrap();
    assert!(owner.composing);
    assert_eq!(owner.generation, generation);
    document.take_events();
    data.change(|settings| settings.name = "Johanna".into());
    frame(&mut document, &mut data);
    assert_eq!(value(&document, "t"), "Johanna");
    let field = id(&document, "t");
    assert_eq!(document.dom().selection_range(field), Some((6, 6)));
    let owner = document.ime_field().unwrap();
    assert!(!owner.composing);
    assert_ne!(owner.generation, generation);
    assert!(document.take_events().is_empty());
}

#[test]
fn a_composition_in_a_number_field_stays_open_until_its_commit_reads_as_a_number() {
    let mut data = Data::new();
    let (mut document, _) = page("<input id=t data-value='settings.count'>", &data);
    let field = id(&document, "t");
    assert!(document.focus(field));
    assert!(document.set_selection_range(field, 0, 9));
    let compose = |document: &mut Document, data: &Data, text: &str| {
        let cursor = Some((text.len(), text.len()));
        let text = text.into();
        handle(document, data, Input::Preedit { text, cursor });
    };
    let generation = document.ime_field().unwrap().generation;
    compose(&mut document, &data, "に");
    frame(&mut document, &mut data);
    // Other data that changes shows the number again.
    data.change(|settings| settings.level = 4);
    frame(&mut document, &mut data);
    assert_eq!(value(&document, "t"), "に");
    assert_eq!(data.settings.count, -2);
    assert!(document.ime_field().unwrap().composing);
    handle(&mut document, &data, Input::Commit("2".into()));
    frame(&mut document, &mut data);
    assert_eq!(value(&document, "t"), "2");
    assert_eq!(data.settings.count, 2);
    assert_eq!(document.ime_field().unwrap().generation, generation);
}
