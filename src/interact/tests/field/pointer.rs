//! The pointer in a text field: drags, soft wraps, and presses during a
//! composition.

use std::time::Duration;

use super::*;
use crate::{Owner, paint::Item};

#[test]
fn dragging_past_a_textarea_scrolls_and_selects_in_both_directions() {
    let (mut document, field) = field_document(
        "<textarea id=t style='display:block; font:20px Ahem'>abc\ndef\nghi\njkl\nmno</textarea>",
    );
    down(&mut document, 23., 13., 1);
    document.paint();
    move_to(&mut document, 43., 55.);
    for (ms, offset, end) in [(0, 0., 10), (50, 18., 10), (100, 38., 14), (150, 58., 18)] {
        document.set_time(Duration::from_millis(ms));
        document.paint();
        assert_eq!(document.dom().selection_range(field), Some((1, end)));
        assert_eq!(document.scroll_offset(field), Some((0., offset)));
    }
    move_to(&mut document, 43., -5.);
    for ms in [200, 250, 300] {
        document.set_time(Duration::from_millis(ms));
        document.paint();
    }
    assert_eq!(document.dom().selection_range(field), Some((1, 2)));
    assert_eq!(document.scroll_offset(field), Some((0., 2.)));
}

#[test]
fn dragging_past_the_side_of_a_textarea_stays_on_the_line() {
    let (mut document, field) = field_document(
        "<textarea id=t cols=6 style='display:block; font:20px Ahem'>abc\ndef</textarea>",
    );
    down(&mut document, 23., 13., 1);
    for (x, selection) in [(400., (1, 3)), (-5., (0, 1))] {
        move_to(&mut document, x, 13.);
        let start = document.interaction().now;
        for ms in [50, 100, 150, 200] {
            document.set_time(start + Duration::from_millis(ms));
            document.paint();
        }
        assert_eq!(document.dom().selection_range(field), Some(selection));
    }
}

#[test]
fn textarea_caret_stays_on_the_clicked_side_of_a_soft_wrap() {
    let (mut document, field) = field_document(
        "<textarea id=t style='display:block; font:20px Ahem; width:80px'>abcdef</textarea>",
    );
    for (x, y, expected) in [(81., 12., (82., 3.)), (5., 30., (3., 23.))] {
        down(&mut document, x, y, 1);
        up(&mut document, x, y);
        document.paint();
        assert_eq!(document.dom().selection_range(field), Some((4, 4)));
        let caret = document.ime_field().unwrap().caret;
        assert_eq!((caret.x, caret.y), expected);
        let list = document.display_list();
        let visible = list.items.iter().any(|item| {
            matches!(item,
                Item::Fill { node, rect, clip: Some(clip), .. }
                    if *node == Owner::value_of(field) && {
                        let bounds = list.clips[*clip as usize].rect;
                        rect.x + rect.width <= bounds.x + bounds.width
                    }
            )
        });
        assert!(visible, "{}", dump::display_list(&document));
    }
    // Recorded: Right stops before the next line's first character.
    document.set_selection_range(field, 3, 3);
    press(&mut document, Key::ArrowRight, false);
    document.paint();
    let caret = document.ime_field().unwrap().caret;
    assert_eq!((caret.x, caret.y), (3., 23.));
}

#[test]
fn a_press_past_a_composition_that_maxlength_cuts_lands_in_the_kept_text() {
    for tag in [
        "<textarea id=t maxlength=4 style='display: block; font: 20px Ahem'>abc</textarea>",
        "<input id=t maxlength=4 value=abc>",
    ] {
        let (mut document, field) = field_document(tag);
        document.set_selection_range(field, 3, 3);
        preedit(&mut document, "xyz", Some((3, 3)));
        document.paint();
        document.take_events();
        down(&mut document, 122., 15., 1);
        document.paint();
        assert_eq!(document.dom().value(field).as_deref(), Some("abcx"));
        assert_eq!(document.dom().selection_range(field), Some((4, 4)));
        let kinds: Vec<_> = document.take_events().iter().map(|e| e.kind).collect();
        let from = kinds
            .iter()
            .position(|&kind| kind == EventKind::PointerDown)
            .unwrap();
        assert_eq!(
            kinds[from + 1..],
            [
                EventKind::CompositionUpdate,
                EventKind::Input,
                EventKind::CompositionEnd
            ]
        );
    }
}

#[test]
fn a_drag_begun_in_another_field_leaves_the_composition_open() {
    let (mut document, _) = field_document("<input id=t value=abc><input id=u>");
    let other = document.dom().element_by_id("u").unwrap();
    down(&mut document, 10.0, 15.0, 1);
    assert!(document.focus(other));
    document.paint();
    let generation = document.ime_field().unwrap().generation;
    preedit(&mut document, "ka", Some((2, 2)));
    move_to(&mut document, 48.0, 15.0);
    up(&mut document, 48.0, 15.0);
    let owner = document.ime_field().unwrap();
    assert!(owner.composing);
    assert_eq!(owner.generation, generation);
}

#[test]
fn a_drag_ends_the_composition_of_its_field_and_selects_from_the_end_of_its_text() {
    let (mut document, field) = field_document("<input id=t value=abcdef>");
    down(&mut document, 25.0, 15.0, 1);
    let selection = document.dom().selection_range(field);
    assert_eq!(selection, Some((1, 1)));
    preedit(&mut document, "XY", Some((0, 1)));
    document.paint();
    document.take_events();
    move_to(&mut document, 105.0, 15.0);
    let ended = |document: &mut Document| {
        document
            .take_events()
            .iter()
            .filter(|e| e.kind == EventKind::CompositionEnd)
            .count()
    };
    assert_eq!(ended(&mut document), 1);
    assert_eq!(document.dom().value(field).as_deref(), Some("aXYbcdef"));
    assert_eq!(document.dom().selection_range(field), Some((3, 5)));
    move_to(&mut document, 25.0, 15.0);
    assert_eq!(document.dom().selection_range(field), Some((1, 3)));
    up(&mut document, 25.0, 15.0);
    assert_eq!(ended(&mut document), 0);
    // Released, the pointer's moves leave a new composition alone.
    preedit(&mut document, "か", None);
    move_to(&mut document, 65.0, 15.0);
    assert!(document.ime_field().unwrap().composing);
    assert_eq!(document.dom().value(field).as_deref(), Some("aかbcdef"));
}

#[test]
fn a_drag_by_words_over_a_composition_that_replaced_its_word_stays_in_the_value() {
    let (mut document, field) = field_document("<input id=t value='ab cdefgh'>");
    down(&mut document, 105.0, 15.0, 2);
    assert_eq!(document.dom().selection_range(field), Some((3, 9)));
    // No layout between: the pointer still meets the old text.
    preedit(&mut document, "猫", Some((3, 3)));
    move_to(&mut document, 170.0, 15.0);
    assert!(!document.ime_field().unwrap().composing);
    assert_eq!(document.dom().value(field).as_deref(), Some("ab 猫"));
    assert_eq!(document.dom().selection_range(field), Some((3, 4)));
    document.paint();
    for (x, selection) in [(10.0, (0, 4)), (70.0, (3, 4)), (170.0, (3, 4))] {
        move_to(&mut document, x, 15.0);
        let selected = document.dom().selection_range(field);
        assert_eq!(selected, Some(selection), "{x}");
    }
}

#[test]
fn a_drag_held_past_the_edge_scrolls_again_once_a_move_ends_the_composition() {
    let (mut document, field) =
        field_document("<input id=t value=abcdefghijklmnopqrstuvwxyz style='width: 60px'>");
    down(&mut document, 25.0, 15.0, 1);
    move_to(&mut document, 200.0, 15.0);
    preedit(&mut document, "XY", Some((1, 1)));
    let value = document.dom().value(field).unwrap();
    let caret = document.dom().editor(field).unwrap().caret;
    let now = |step: u64| Duration::from_millis(100 * step);
    for step in 1..4 {
        document.set_time(now(step));
        document.paint();
    }
    assert!(document.ime_field().unwrap().composing);
    assert_eq!(document.dom().editor(field).unwrap().caret, caret);
    move_to(&mut document, 201.0, 15.0);
    assert!(!document.ime_field().unwrap().composing);
    let caret = document.dom().editor(field).unwrap().caret;
    document.set_time(now(5));
    document.paint();
    assert_eq!(document.dom().editor(field).unwrap().caret, caret + 1);
    assert_eq!(document.dom().value(field).unwrap(), value);
}

#[test]
fn random_drags_end_only_the_composition_of_the_field_they_began_in() {
    for seed in 0..60 {
        let mut random = Random::new(seed);
        let (mut document, first) =
            field_document("<input id=t value='é猫b cd'><input id=u value=abcdef>");
        let second = document.dom().element_by_id("u").unwrap();
        document.update_bindings(&Named::default(), &Formatters::new());
        document.take_events();
        let mut open = None;
        let mut dragged = None;
        for step in 0..60 {
            let at = format!("seed {seed} step {step}");
            let row = random.below(2);
            let point = (5.0 + 10.0 * random.below(16) as f32, [15.0, 43.0][row]);
            let before = open;
            let (mut stays, mut ends) = (false, false);
            match random.below(9) {
                0 | 1 => {
                    let text = random.pick(&["か\tb", "a\u{85}", "xyz", "😀"]);
                    let cursor = (random.below(4) != 0).then(|| (random.below(8), random.below(8)));
                    preedit(&mut document, text, cursor);
                }
                2 => {
                    if dragged.is_none() {
                        down(&mut document, point.0, point.1, 1 + random.below(3) as u8);
                        dragged = Some([first, second][row]);
                    }
                }
                3 => {
                    up(&mut document, point.0, point.1);
                    dragged = None;
                    stays = true;
                }
                4 => {
                    assert!(document.focus([first, second][row]));
                    // Sends the events the focus change queued.
                    document.update_bindings(&Named::default(), &Formatters::new());
                }
                5 => {
                    document.paint();
                }
                _ => {
                    move_to(&mut document, point.0, point.1);
                    stays = dragged != before;
                    ends = dragged == before;
                }
            }
            for event in document.take_events() {
                match event.kind {
                    EventKind::CompositionStart => {
                        assert_eq!(open.replace(event.target), None, "{at}");
                    }
                    EventKind::CompositionEnd => {
                        assert_eq!(open.take(), Some(event.target), "{at}");
                    }
                    _ => {}
                }
            }
            if stays {
                assert_eq!(open, before, "{at}");
            }
            if ends {
                assert_eq!(open, None, "{at}");
            }
            let owner = document.ime_field().unwrap();
            assert_eq!(owner.composing.then_some(owner.node), open, "{at}");
            for field in [first, second] {
                let units = document.dom().value(field).unwrap().encode_utf16().count();
                let (start, end) = document.dom().selection_range(field).unwrap();
                assert!(start <= end && end <= units, "{at}");
            }
        }
    }
}
