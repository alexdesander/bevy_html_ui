//! The pointer: boundary events, clicks, `:hover`, `:active`, pass-through and
//! the cursor.

use super::*;
use crate::css::{Cursor, PseudoElement};

fn boxes() -> Document {
    let mut document = new_document(
        BOXES,
        "<div id=\"a\"><div id=\"b\"></div><div id=\"c\"></div></div>",
        VIEWPORT,
    );
    document.paint();
    document
}

#[test]
fn moving_between_nested_boxes_sends_the_boundary_events_in_chromiums_order() {
    let mut document = boxes();
    move_to(&mut document, 20.0, 20.0);
    assert_eq!(
        log(&mut document),
        [
            "pointerover #a",
            "pointerenter html",
            "pointerenter body",
            "pointerenter #a",
            "pointermove #a"
        ]
    );
    assert_eq!(with(&document, ElementState::HOVER), ["html", "body", "#a"]);
    move_to(&mut document, 70.0, 70.0);
    assert_eq!(
        log(&mut document),
        [
            "pointerout #a",
            "pointerover #b",
            "pointerenter #b",
            "pointermove #b"
        ]
    );
    move_to(&mut document, 75.0, 75.0);
    assert_eq!(log(&mut document), ["pointermove #b"]);
    move_to(&mut document, 175.0, 25.0);
    assert_eq!(
        log(&mut document),
        [
            "pointerout #b",
            "pointerleave #b",
            "pointerover #c",
            "pointerenter #c",
            "pointermove #c"
        ]
    );
    move_to(&mut document, 300.0, 250.0);
    assert_eq!(
        log(&mut document),
        [
            "pointerout #c",
            "pointerleave #c",
            "pointerleave #a",
            "pointerleave body",
            "pointerover html",
            "pointermove html"
        ]
    );
    assert_eq!(with(&document, ElementState::HOVER), ["html"]);
}

#[test]
fn a_click_goes_to_the_nearest_common_ancestor_and_a_second_click_adds_dblclick() {
    let mut document = boxes();
    down(&mut document, 70.0, 70.0, 1);
    up(&mut document, 175.0, 25.0);
    let events = log(&mut document);
    assert_eq!(&events[events.len() - 2..], ["pointerup #c", "click #a"]);
    down(&mut document, 70.0, 70.0, 1);
    up(&mut document, 70.0, 70.0);
    down(&mut document, 70.0, 70.0, 2);
    up(&mut document, 70.0, 70.0);
    let events = log(&mut document);
    let clicks: Vec<&String> = events
        .iter()
        .filter(|event| event.contains("click"))
        .collect();
    assert_eq!(clicks, ["click #b", "click #b", "dblclick #b"]);
    // The secondary button clicks nothing.
    let button = Button::Secondary;
    let (x, y) = (70.0, 70.0);
    handle(
        &mut document,
        Input::PointerDown {
            x,
            y,
            button,
            clicks: 1,
        },
    );
    handle(&mut document, Input::PointerUp { x, y, button });
    assert_eq!(log(&mut document), ["pointerdown #b", "pointerup #b"]);
}

#[test]
fn active_stays_on_the_pressed_chain_until_the_release_wherever_the_pointer_goes() {
    let mut document = boxes();
    down(&mut document, 70.0, 70.0, 1);
    assert_eq!(
        with(&document, ElementState::ACTIVE),
        ["html", "body", "#a", "#b"]
    );
    move_to(&mut document, 300.0, 250.0);
    assert_eq!(with(&document, ElementState::HOVER), ["html"]);
    assert_eq!(
        with(&document, ElementState::ACTIVE),
        ["html", "body", "#a", "#b"]
    );
    up(&mut document, 300.0, 250.0);
    assert!(with(&document, ElementState::ACTIVE).is_empty());
    let events = log(&mut document);
    assert_eq!(events.last().unwrap(), "click html");
}

#[test]
fn hover_follows_a_layout_change_under_a_still_pointer_and_ends_on_leave_and_blur() {
    let mut document = boxes();
    move_to(&mut document, 70.0, 70.0);
    log(&mut document);
    let b = document.dom().element_by_id("b").unwrap();
    document
        .dom_mut()
        .set_style_property(b, "left", "150px")
        .unwrap();
    document.paint();
    // Hover is computed again with the sources of the next binding update.
    document.update_bindings(&Named::default(), &Formatters::new());
    assert_eq!(with(&document, ElementState::HOVER), ["html", "body", "#a"]);
    assert_eq!(
        log(&mut document),
        ["pointerout #b", "pointerleave #b", "pointerover #a"]
    );
    handle(&mut document, Input::PointerLeave);
    assert!(with(&document, ElementState::HOVER).is_empty());
    assert_eq!(
        log(&mut document),
        [
            "pointerout #a",
            "pointerleave #a",
            "pointerleave body",
            "pointerleave html"
        ]
    );
    move_to(&mut document, 20.0, 20.0);
    down(&mut document, 20.0, 20.0, 1);
    handle(&mut document, Input::Blur);
    assert!(with(&document, ElementState::HOVER).is_empty());
    assert!(with(&document, ElementState::ACTIVE).is_empty());
    log(&mut document);
    // The press ended with the focus: a release clicks nothing.
    up(&mut document, 20.0, 20.0);
    assert!(
        !log(&mut document)
            .iter()
            .any(|event| event.contains("click"))
    );
}

#[test]
fn a_disabled_element_and_its_content_get_no_click_and_send_no_actions_but_still_hover_and_moves() {
    let mut document = bound(
        &format!("{BOXES} button {{ position: absolute; padding: 0; border: 0 }}"),
        "<div id=\"a\" data-on-pointerdown=\"pressed\" data-on-click=\"clicked\">\
         <button id=\"b\"></button><div id=\"c\"></div></div>",
    );
    document.update_bindings(&Named::default(), &Formatters::new());
    let b = document.dom().element_by_id("b").unwrap();
    document.dom_mut().set_attribute(b, "disabled", "").unwrap();
    document.paint();
    move_to(&mut document, 70.0, 70.0);
    down(&mut document, 70.0, 70.0, 1);
    up(&mut document, 70.0, 70.0);
    down(&mut document, 70.0, 70.0, 2);
    up(&mut document, 70.0, 70.0);
    // Pressed on an enabled element, released on the disabled one.
    down(&mut document, 175.0, 25.0, 1);
    up(&mut document, 70.0, 70.0);
    let events = log(&mut document);
    assert!(events.contains(&"pointermove #b".to_owned()));
    assert!(events.contains(&"pointerdown #b".to_owned()));
    assert!(
        !events.iter().any(|event| event.contains("click")),
        "{events:?}"
    );
    assert_eq!(
        with(&document, ElementState::HOVER),
        ["html", "body", "#a", "#b"]
    );
    // Only the press on the enabled element sent its action.
    assert_eq!(actions(&mut document), ["pointerdown pressed #a []"]);
    down(&mut document, 175.0, 25.0, 1);
    up(&mut document, 175.0, 25.0);
    assert_eq!(
        actions(&mut document),
        ["pointerdown pressed #a []", "click clicked #a []"]
    );
}

#[test]
fn with_pass_through_a_hit_on_the_root_or_the_body_alone_is_a_miss() {
    let mut document = boxes();
    document.set_pass_through(true);
    let handled = handle(&mut document, Input::PointerMove { x: 300.0, y: 250.0 });
    assert!(!handled.hit);
    assert!(log(&mut document).is_empty());
    assert!(with(&document, ElementState::HOVER).is_empty());
    let handled = handle(&mut document, Input::PointerMove { x: 20.0, y: 20.0 });
    assert!(handled.hit);
    log(&mut document);
    handle(&mut document, Input::PointerMove { x: 300.0, y: 250.0 });
    assert_eq!(
        log(&mut document),
        [
            "pointerout #a",
            "pointerleave #a",
            "pointerleave body",
            "pointerleave html"
        ]
    );
    // Without pass-through the root takes it, as in Chromium.
    document.set_pass_through(false);
    assert!(handle(&mut document, Input::PointerMove { x: 300.0, y: 250.0 }).hit);
    // A press held on the document keeps the pointer.
    document.set_pass_through(true);
    move_to(&mut document, 20.0, 20.0);
    down(&mut document, 20.0, 20.0, 1);
    assert!(handle(&mut document, Input::PointerMove { x: 300.0, y: 250.0 }).hit);
}

/// A sheet with rules on `:hover` in each position, `:focus` and structural
/// pseudo-classes.
const STATES: &str = "body { margin: 0 } li { height: 10px } li:hover { color: red } \
    .menu:hover .label { color: blue } .a:hover + li { color: green } \
    li:focus { color: gray } li:nth-child(odd) { background: #eee } \
    li:first-child:hover::before { content: 'x' } p:not(:hover) { color: teal }";

fn states_document() -> Document {
    let items = "<li>i</li>".repeat(40);
    let mut document = new_document(
        STATES,
        &format!(
            "<ul>{items}</ul><div class=\"menu\"><span class=\"label\">l</span><span>m</span><i class=\"label\">n</i></div><p>p</p>"
        ),
        VIEWPORT,
    );
    document.paint();
    document
}

fn restyled_after(document: &mut Document, node: NodeId, flag: ElementState) -> u64 {
    let before = document.work().styled;
    let on = !document.dom().state(node).contains(flag);
    document.dom_mut().set_owned_state(node, flag, on).unwrap();
    document.paint();
    document.work().styled - before
}

#[test]
fn a_hover_change_restyles_only_elements_whose_rules_test_hover_in_that_place() {
    let mut document = states_document();
    let dom = document.dom();
    let body = dom.body().unwrap();
    let list = dom.children(body).next().unwrap();
    let items: Vec<NodeId> = dom.children(list).collect();
    let menu = dom.children(body).nth(1).unwrap();
    let paragraph = dom.children(body).nth(2).unwrap();
    // `li:hover`: the item alone, on and off.
    assert_eq!(
        restyled_after(&mut document, items[5], ElementState::HOVER),
        1
    );
    assert_eq!(
        restyled_after(&mut document, items[5], ElementState::HOVER),
        1
    );
    // `li:focus` on a focus change.
    assert_eq!(
        restyled_after(&mut document, items[6], ElementState::FOCUS),
        1
    );
    // `.menu:hover .label`: the two labels, not the menu or the other span.
    assert_eq!(restyled_after(&mut document, menu, ElementState::HOVER), 2);
    // `:not(:hover)` is in the subject's place too.
    assert_eq!(
        restyled_after(&mut document, paragraph, ElementState::HOVER),
        1
    );
    // The list has no rule on its hover.
    assert_eq!(restyled_after(&mut document, list, ElementState::HOVER), 0);
    // `.a:hover + li`: the later siblings of the item, and the item itself
    // (`li:hover`).
    document.dom_mut().add_class(items[30], "a").unwrap();
    document.paint();
    assert_eq!(
        restyled_after(&mut document, items[30], ElementState::HOVER),
        10
    );
    // A pseudo-element's rule on the first item.
    let first = items[0];
    restyled_after(&mut document, first, ElementState::HOVER);
    let before = PseudoElement::Before;
    assert!(
        document
            .pseudo_style(first, before)
            .is_some_and(|style| style.generates())
    );
    assert_fresh(&document);
}

/// `document` equals a fresh build of its tree with the same states.
fn assert_fresh(document: &Document) {
    let mut fresh = Document::new(document.dom().clone());
    fresh.set_sheets(vec![sheet(STATES)]);
    fresh.set_viewport(document.viewport());
    fresh.paint();
    assert_eq!(dump::display_list(document), dump::display_list(&fresh));
    let dom = document.dom();
    for node in dom.descendants(dom.root()) {
        assert_eq!(document.style(node), fresh.style(node), "{node:?}");
    }
}

#[test]
fn restyles_after_random_state_changes_equal_fresh_builds() {
    let flags = [
        ElementState::HOVER,
        ElementState::ACTIVE,
        ElementState::FOCUS,
        ElementState::HOVER | ElementState::FOCUS,
    ];
    for seed in 0..12 {
        let mut random = Random::new(seed);
        let mut document = states_document();
        let dom = document.dom();
        let elements: Vec<NodeId> = dom
            .descendants(dom.root())
            .filter(|&node| dom.tag(node).is_some())
            .collect();
        for _ in 0..12 {
            for _ in 0..1 + random.below(4) {
                let node = elements[random.below(elements.len())];
                let flag = flags[random.below(flags.len())];
                let on = random.below(2) == 0;
                document.dom_mut().set_owned_state(node, flag, on).unwrap();
            }
            if random.below(5) == 0 {
                let node = elements[random.below(elements.len())];
                let _ = document.dom_mut().toggle_class(node, "a", true);
            }
            document.paint();
            assert_fresh(&document);
        }
    }
}

/// A random pointer input over the viewport and a bit beyond.
fn random_input(random: &mut Random) -> Input {
    let x = random.below(460) as f32 - 30.0;
    let y = random.below(360) as f32 - 30.0;
    let button = [Button::Primary, Button::Secondary, Button::Middle][random.below(3)];
    match random.below(13) {
        0..=5 => Input::PointerMove { x, y },
        6 | 7 => Input::PointerDown {
            x,
            y,
            button,
            clicks: 1 + random.below(3) as u8,
        },
        8 | 9 => Input::PointerUp { x, y, button },
        10 => Input::PointerLeave,
        11 => Input::Blur,
        _ => Input::Wheel {
            x,
            y,
            dx: 0.0,
            dy: 40.0,
        },
    }
}

#[test]
fn random_input_sequences_leave_documents_equal_to_fresh_builds_with_the_same_states() {
    for seed in 0..16 {
        let mut random = Random::new(seed);
        let mut document = states_document();
        document.set_pass_through(random.below(2) == 0);
        for step in 0..40 {
            let input = random_input(&mut random);
            handle(&mut document, input.clone());
            if random.below(3) > 0 {
                document.paint();
                document.update_bindings(&Named::default(), &Formatters::new());
            }
            document.paint();
            if step % 10 == 9 {
                assert_fresh(&document);
            }
            // The cached hit test equals one from a scene built whole.
            let (x, y) = (random.below(400) as f32, random.below(300) as f32);
            assert_eq!(
                document.elements_at(x, y),
                document.whole_elements_at(x, y),
                "seed {seed} step {step} {input:?}"
            );
            // Hover is a chain from the root element down, or nothing.
            let hovered = with(&document, ElementState::HOVER);
            let chain = hovered.is_empty() || hovered[0] == "html";
            assert!(chain, "{hovered:?}");
            document.take_events();
        }
    }
}

#[test]
fn hit_tests_after_changes_that_only_repaint_equal_uncached_ones() {
    for (prop, value) in [
        ("transform", "translateX(100px)"),
        ("z-index", "-1"),
        ("z-index", "5"),
        ("opacity", "0.5"),
        ("visibility", "hidden"),
        ("background-color", "red"),
        ("left", "200px"),
    ] {
        let mut document = new_document(
            "body { margin: 0 } div { position: absolute; width: 100px; height: 100px } #a { left: 0; top: 0; z-index: 1 } #b { left: 50px; top: 0; z-index: 2 }",
            "<div id=\"a\"></div><div id=\"b\"></div>",
            VIEWPORT,
        );
        document.paint();
        let _ = document.elements_at(60.0, 50.0);
        let b = document.dom().element_by_id("b").unwrap();
        document
            .dom_mut()
            .set_style_property(b, prop, value)
            .unwrap();
        document.paint();
        for x in [10.0, 60.0, 120.0, 170.0] {
            assert_eq!(
                document.elements_at(x, 50.0),
                document.whole_elements_at(x, 50.0),
                "{prop}: {value} at {x}"
            );
        }
    }
}

#[test]
fn the_cursor_handled_is_that_of_the_pseudo_element_hit_and_of_its_element_through_one_that_lets_the_pointer_pass()
 {
    let mut document = new_document(
        "body { margin: 0 } div { cursor: move; width: 200px; height: 50px } \
         #a::before { content: 'ab'; cursor: help } \
         #b::before { content: 'ab'; cursor: help; pointer-events: none } \
         #c::after { content: 'ab'; cursor: auto }",
        "<div id=\"a\">x</div><div id=\"b\">x</div><div id=\"c\">x</div>",
        VIEWPORT,
    );
    document.paint();
    let cursor = |document: &mut Document, x: f32, y: f32| {
        handle(document, Input::PointerMove { x, y }).cursor
    };
    assert_eq!(cursor(&mut document, 5.0, 5.0), Cursor::Help);
    assert_eq!(cursor(&mut document, 150.0, 5.0), Cursor::Move);
    assert_eq!(cursor(&mut document, 5.0, 55.0), Cursor::Move);
    // `auto` on the pseudo-element shows as the default arrow.
    assert_eq!(cursor(&mut document, 25.0, 105.0), Cursor::Default);
    // A press and its release report the same.
    let (x, y, button) = (5.0, 5.0, Button::Primary);
    let pressed = handle(
        &mut document,
        Input::PointerDown {
            x,
            y,
            button,
            clicks: 1,
        },
    );
    assert_eq!(pressed.cursor, Cursor::Help);
    let released = handle(&mut document, Input::PointerUp { x, y, button });
    assert_eq!(released.cursor, Cursor::Help);
}

#[test]
fn with_pass_through_the_viewport_takes_the_pointer_only_while_it_can_scroll() {
    let mut document = new_document(
        "html { overflow: auto } body { margin: 0 } #t { height: 100px; width: 100px } #t.tall { height: 1000px }",
        "<div id=\"t\"></div>",
        VIEWPORT,
    );
    document.set_pass_through(true);
    document.paint();
    // `overflow: auto` with nothing past the viewport lets the pointer pass.
    assert!(!handle(&mut document, Input::PointerMove { x: 200.0, y: 200.0 }).hit);
    assert!(handle(&mut document, Input::PointerMove { x: 50.0, y: 50.0 }).hit);
    // Content that grows past it makes the viewport take it.
    let t = document.dom().element_by_id("t").unwrap();
    document.dom_mut().toggle_class(t, "tall", true).unwrap();
    document.paint();
    assert!(handle(&mut document, Input::PointerMove { x: 200.0, y: 200.0 }).hit);
    assert_eq!(with(&document, ElementState::HOVER), ["html", "body"]);
    let html = document.scroller().unwrap();
    handle(
        &mut document,
        Input::Wheel {
            x: 200.0,
            y: 200.0,
            dx: 0.0,
            dy: 40.0,
        },
    );
    assert_eq!(document.scroll_offset(html), Some((0.0, 40.0)));
    // Shrunk again, it lets the pointer pass, and hover ends.
    document.dom_mut().toggle_class(t, "tall", false).unwrap();
    document.paint();
    document.update_bindings(&Named::default(), &Formatters::new());
    log(&mut document);
    assert!(!handle(&mut document, Input::PointerMove { x: 200.0, y: 200.0 }).hit);
    assert!(with(&document, ElementState::HOVER).is_empty());
}

#[test]
fn without_overflow_on_html_or_body_the_wheel_and_page_keys_scroll_nothing() {
    let mut document = new_document(
        "body { margin: 0 } #t { height: 1000px }",
        "<div id=\"t\" data-x></div>",
        VIEWPORT,
    );
    document.paint();
    assert_eq!(document.scroller(), None);
    handle(
        &mut document,
        Input::Wheel {
            x: 50.0,
            y: 200.0,
            dx: 0.0,
            dy: 400.0,
        },
    );
    for key in [Key::PageDown, Key::End] {
        handle(
            &mut document,
            Input::Key(KeyInput {
                key,
                code: "End".into(),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::default(),
            }),
        );
    }
    document.paint();
    document.update_bindings(&Named::default(), &Formatters::new());
    let events = log(&mut document);
    assert!(events.contains(&"wheel #t".to_owned()), "{events:?}");
    assert!(!events.iter().any(|event| event.starts_with("scroll")));
    // Nothing moved: the box is where layout put it.
    let t = document.dom().element_by_id("t").unwrap();
    assert_eq!(document.border_box(t).unwrap().y, 0.0);
    assert_eq!(document.hit_test(50.0, 5.0), Some(t));
    // `overflow` on the body alone makes the viewport scroll.
    let body = document.dom().body().unwrap();
    document
        .dom_mut()
        .set_style_property(body, "overflow", "auto")
        .unwrap();
    document.paint();
    handle(
        &mut document,
        Input::Wheel {
            x: 50.0,
            y: 200.0,
            dx: 0.0,
            dy: 400.0,
        },
    );
    let html = document.dom().document_element().unwrap();
    assert_eq!(document.scroller(), Some(html));
    assert_eq!(document.scroll_offset(html), Some((0.0, 400.0)));
    assert_eq!(document.scroll_range(body), None);
}
