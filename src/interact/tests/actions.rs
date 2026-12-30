//! Markup actions: their path, their arguments and the limits of the queues.

use bevy_reflect::Reflect;

use super::*;
use crate::limits::{MAX_DEPTH, MAX_QUEUED_EVENTS};

#[derive(Reflect, Clone, PartialEq, Debug)]
struct Entry {
    id: u32,
    tags: Vec<String>,
}

#[test]
fn every_handler_on_the_path_fires_in_bubbling_order_until_one_stops() {
    let mut document = bound(
        BOXES,
        "<div id=\"a\" data-on-click=\"outer\" data-on-pointerenter=\"entered('a')\">\
         <div id=\"b\" data-on-click=\"inner(1, 'two', true)\" data-on-pointerdown=\"pressed\" data-stop-pointerdown></div>\
         <div id=\"c\" data-on-click=\"side\" data-stop-click></div></div>",
    );
    let sources = Named::default();
    document.update_bindings(&sources, &Formatters::new());
    document.paint();
    down(&mut document, 70.0, 70.0, 1);
    up(&mut document, 70.0, 70.0);
    assert_eq!(
        actions(&mut document),
        [
            "pointerenter entered #a [\"a\"]",
            "pointerdown pressed #b []",
            "click inner #b [1, \"two\", true]",
            "click outer #a []"
        ]
    );
    down(&mut document, 175.0, 25.0, 1);
    up(&mut document, 175.0, 25.0);
    assert_eq!(actions(&mut document), ["click side #c []"]);
    let target = document.dom().element_by_id("c").unwrap();
    let events = document.take_events();
    let mut clicks = events.iter().filter(|event| event.kind == EventKind::Click);
    assert_eq!(clicks.next_back().map(|event| event.target), Some(target));
}

#[test]
fn arguments_read_loop_names_when_the_event_fires_and_a_failing_one_is_null_reported_once() {
    let mut document = bound(
        "body { margin: 0 } ul { margin: 0; padding: 0 } li { height: 20px }",
        "<ul><li data-for=\"entry, n : entries\" data-on-click=\"pick(entry.id, n, entry.nope)\">{{entry.id}}</li></ul>",
    );
    let entries = vec![
        Entry {
            id: 7,
            tags: vec!["a".into()],
        },
        Entry {
            id: 9,
            tags: Vec::new(),
        },
    ];
    let sources = Named(Some(("entries", Box::new(entries))));
    let formatters = Formatters::new();
    document.update_bindings(&sources, &formatters);
    document.paint();
    let click = |document: &mut Document, y: f32| {
        let button = Button::Primary;
        let x = 5.0;
        document.handle(
            Input::PointerDown {
                x,
                y,
                button,
                clicks: 1,
            },
            &sources,
            &formatters,
            &mut MemoryClipboard::default(),
        );
        document.handle(
            Input::PointerUp { x, y, button },
            &sources,
            &formatters,
            &mut MemoryClipboard::default(),
        );
    };
    click(&mut document, 25.0);
    assert_eq!(actions(&mut document), ["click pick li [9, 1, null]"]);
    let reports = document.update_bindings(&sources, &formatters);
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(
        reports[0]
            .message
            .contains("argument 3 of the action `pick`")
    );
    click(&mut document, 5.0);
    assert_eq!(actions(&mut document), ["click pick li [7, 0, null]"]);
    // Reported once until it succeeds.
    assert!(document.update_bindings(&sources, &formatters).is_empty());
}

#[test]
fn reflected_arguments_are_owned_copies() {
    let mut document = bound(
        "body { margin: 0 } p { height: 20px; margin: 0 }",
        "<p data-on-pointerdown=\"take(entry, entry.tags)\">x</p>",
    );
    let entry = Entry {
        id: 3,
        tags: vec!["t".into()],
    };
    let sources = Named(Some(("entry", Box::new(entry.clone()))));
    let formatters = Formatters::new();
    document.update_bindings(&sources, &formatters);
    document.paint();
    let (x, y, button) = (5.0, 5.0, Button::Primary);
    document.handle(
        Input::PointerDown {
            x,
            y,
            button,
            clicks: 1,
        },
        &sources,
        &formatters,
        &mut MemoryClipboard::default(),
    );
    drop(sources);
    let mut taken = document.take_actions();
    let action = taken.pop().unwrap();
    let [OwnedValue::Data(copy), OwnedValue::Data(tags)] = &action.args[..] else {
        panic!("{:?}", action.args);
    };
    assert_eq!(copy.try_downcast_ref::<Entry>(), Some(&entry));
    assert_eq!(tags.reflect_partial_eq(&vec!["t".to_owned()]), Some(true));
}

#[test]
fn an_action_that_does_not_parse_is_reported_at_its_place() {
    let mut document = bound(
        "",
        "<p data-on-click=\"go(1,\">x</p><p data-on-click=\"9x\">y</p>",
    );
    let reports = document.update_bindings(&Named::default(), &Formatters::new());
    assert_eq!(reports.len(), 2, "{reports:?}");
    assert!(
        reports
            .iter()
            .all(|report| report.message.contains("does not parse"))
    );
}

#[test]
fn the_longest_bubbling_path_sends_every_handler_and_queues_beyond_the_limit_are_cut_with_one_report()
 {
    // Elements nested as deep as the tree goes, each with handlers, the
    // innermost focusable.
    let levels = MAX_DEPTH - 6;
    let body = format!(
        "{}<p id=\"in\" tabindex=\"0\" data-on-cancel=\"c(1)\"></p>{}",
        "<div data-on-cancel=\"c(1)\" data-on-click=\"k\" data-on-pointerenter=\"e\">"
            .repeat(levels),
        "</div>".repeat(levels)
    );
    let mut document = bound(
        "body { margin: 0 } div { padding-left: 1px; height: 20px }",
        &body,
    );
    document.paint();
    assert!(
        document
            .update_bindings(&Named::default(), &Formatters::new())
            .is_empty()
    );
    let deepest = document.dom().element_by_id("in").unwrap();
    assert!(document.focus(deepest));
    document.update_bindings(&Named::default(), &Formatters::new());
    document.take_events();
    // A cancel bubbles through every element.
    handle(&mut document, Input::Navigate(Nav::Cancel));
    let cancels: Vec<Action> = document.take_actions();
    assert_eq!(cancels.len(), levels + 1);
    assert!(cancels.iter().all(|action| action.target == deepest));
    assert_eq!(cancels[0].element, deepest);
    // Boxes end deeper in; the pointer enters each element laid out and
    // a click bubbles from the deepest of them.
    move_to(&mut document, levels as f32, 10.0);
    let enters = document
        .take_events()
        .iter()
        .filter(|event| event.kind == EventKind::PointerEnter)
        .count();
    assert!(enters > 20, "{enters}");
    assert_eq!(document.take_actions().len(), enters - 2);
    down(&mut document, levels as f32, 10.0, 1);
    up(&mut document, levels as f32, 10.0);
    assert_eq!(document.take_actions().len(), enters - 2);
    assert!(
        document
            .update_bindings(&Named::default(), &Formatters::new())
            .is_empty()
    );
    // The press cleared focus. Cancels nobody takes fill the queue up to
    // its limit, then are cut.
    assert!(document.focus(deepest));
    for _ in 0..MAX_QUEUED_EVENTS / levels + 2 {
        handle(&mut document, Input::Navigate(Nav::Cancel));
    }
    let reports = document.update_bindings(&Named::default(), &Formatters::new());
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert_eq!(document.take_actions().len(), MAX_QUEUED_EVENTS);
    assert!(document.take_events().len() <= MAX_QUEUED_EVENTS);
    // Taken, the queues fill again, without a report.
    handle(&mut document, Input::Navigate(Nav::Cancel));
    assert_eq!(document.take_actions().len(), levels + 1);
    assert!(
        document
            .update_bindings(&Named::default(), &Formatters::new())
            .is_empty()
    );
}
