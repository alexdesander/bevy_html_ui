//! Focus by Rust, the pointer and `autofocus`, its flags and events, and what
//! ends it.

use super::*;

#[test]
fn focus_moves_by_rust_and_pressing_with_its_events_and_chains_and_visible_only_from_keys() {
    let mut document = focus_document();
    let (f, b, p) = (id(&document, "f"), id(&document, "b"), id(&document, "p"));
    assert!(!document.focus(p));
    assert!(document.focus(f));
    assert_eq!(document.focused(), Some(f));
    // Events from Rust wait for the next binding update or input.
    assert!(log(&mut document).is_empty());
    flush(&mut document);
    assert_eq!(log(&mut document), ["focus #f", "focusin #f"]);
    assert_eq!(with(&document, ElementState::FOCUS), ["#f"]);
    assert_eq!(with(&document, ElementState::FOCUS_VISIBLE), ["#f"]);
    assert_eq!(
        with(&document, ElementState::FOCUS_WITHIN),
        ["html", "body", "#s", "#d", "#f"]
    );
    // The button is at 0..50 x 16..36.
    down(&mut document, 10.0, 25.0, 1);
    up(&mut document, 10.0, 25.0);
    let events = log(&mut document);
    let at = events.iter().position(|e| e == "pointerdown #b").unwrap();
    assert_eq!(
        events[at..at + 6],
        [
            "pointerdown #b",
            "blur #f",
            "focusout #f",
            "focus #b",
            "focusin #b",
            "pointerup #b"
        ]
    );
    assert_eq!(document.focused(), Some(b));
    assert!(with(&document, ElementState::FOCUS_VISIBLE).is_empty());
    assert_eq!(
        with(&document, ElementState::FOCUS_WITHIN),
        ["html", "body", "#b"]
    );
    // After a press, focus from Rust is not visible; after a key it is.
    document.focus(f);
    assert!(with(&document, ElementState::FOCUS_VISIBLE).is_empty());
    handle(
        &mut document,
        Input::Key(key_input(Key::Character("a".into()), true)),
    );
    document.focus(b);
    assert_eq!(with(&document, ElementState::FOCUS_VISIBLE), ["#b"]);
    log(&mut document);
    // A press on what cannot focus clears focus.
    down(&mut document, 10.0, 45.0, 1);
    let events = log(&mut document);
    assert!(events.ends_with(&["blur #b".to_owned(), "focusout #b".to_owned()]));
    assert_eq!(document.focused(), None);
    assert!(with(&document, ElementState::FOCUS_WITHIN).is_empty());
    up(&mut document, 10.0, 45.0);
    log(&mut document);
    document.focus(f);
    document.blur();
    flush(&mut document);
    assert_eq!(
        log(&mut document),
        ["focus #f", "focusin #f", "blur #f", "focusout #f"]
    );
    assert!(with(&document, ElementState::FOCUS).is_empty());
}

#[test]
fn a_press_on_a_disabled_element_clears_focus_as_on_one_that_cannot_take_it() {
    let mut document = focus_document();
    let (f, b) = (id(&document, "f"), id(&document, "b"));
    document.dom_mut().set_attribute(b, "disabled", "").unwrap();
    document.paint();
    document.focus(f);
    down(&mut document, 10.0, 25.0, 1);
    up(&mut document, 10.0, 25.0);
    assert_eq!(document.focused(), None);
}

#[test]
#[cfg_attr(debug_assertions, should_panic(expected = "focus flags"))]
fn set_state_refuses_the_focus_flags() {
    let mut document = focus_document();
    let f = id(&document, "f");
    for flag in [
        ElementState::FOCUS,
        ElementState::FOCUS_VISIBLE,
        ElementState::FOCUS_WITHIN,
        ElementState::HOVER | ElementState::FOCUS,
    ] {
        document.dom_mut().set_state(f, flag, true).unwrap();
        assert_eq!(document.dom().state(f), ElementState::empty());
    }
}

#[test]
fn keys_go_to_the_focused_element_or_the_body_and_do_nothing_else() {
    let mut document = focus_document();
    for pressed in [true, false] {
        handle(&mut document, Input::Key(key_input(Key::Enter, pressed)));
    }
    assert_eq!(log(&mut document), ["keydown body", "keyup body"]);
    let f = id(&document, "f");
    document.focus(f);
    flush(&mut document);
    log(&mut document);
    let mut shifted = key_input(Key::Tab, true);
    shifted.modifiers.shift = true;
    handle(&mut document, Input::Key(shifted.clone()));
    handle(&mut document, Input::Key(key_input(Key::Space, true)));
    let events = document.take_events();
    let kinds: Vec<(EventKind, NodeId)> = events.iter().map(|e| (e.kind, e.target)).collect();
    assert_eq!(kinds, [(EventKind::KeyDown, f), (EventKind::KeyDown, f)]);
    assert_eq!(events[0].info.key, Some(shifted));
    assert!(events[0].info.modifiers.shift);
    assert_eq!(document.focused(), Some(f));
    assert!(with(&document, ElementState::ACTIVE).is_empty());
}

#[test]
fn a_focused_element_removed_hidden_or_disabled_loses_focus_and_its_chain_with_blur_and_focusout() {
    // The events, as `kind`, at `target`, of what the next frame dispatches.
    let lost = |document: &mut Document, target: NodeId| {
        flush(document);
        let events: Vec<(EventKind, NodeId)> = document
            .take_events()
            .iter()
            .map(|event| (event.kind, event.target))
            .collect();
        assert_eq!(
            events,
            [(EventKind::Blur, target), (EventKind::FocusOut, target)]
        );
        assert_eq!(document.focused(), None);
        for flag in [
            ElementState::FOCUS,
            ElementState::FOCUS_VISIBLE,
            ElementState::FOCUS_WITHIN,
        ] {
            assert!(with(document, flag).is_empty(), "{flag:?}");
        }
    };
    let mut document = bound(
        FOCUS_CSS,
        "<div id=\"d\"><div id=\"f\" tabindex=\"0\" data-on-blur=\"gone\"></div></div>",
    );
    flush(&mut document);
    document.paint();
    let (d, f) = (id(&document, "d"), id(&document, "f"));
    document.focus(f);
    flush(&mut document);
    log(&mut document);
    document.dom_mut().remove(d);
    document.paint();
    // Input dispatches them before the bindings learn of the removal.
    handle(&mut document, Input::Blur);
    lost(&mut document, f);
    // A removed element's actions went with it.
    assert!(actions(&mut document).is_empty());
    for (property, value) in [("display", "none"), ("visibility", "hidden")] {
        let mut document = focus_document();
        let b = id(&document, "b");
        document.focus(b);
        flush(&mut document);
        log(&mut document);
        document
            .dom_mut()
            .set_style_property(b, property, value)
            .unwrap();
        document.paint();
        lost(&mut document, b);
    }
    let mut document = focus_document();
    let b = id(&document, "b");
    document.focus(b);
    flush(&mut document);
    log(&mut document);
    document.dom_mut().set_attribute(b, "disabled", "").unwrap();
    document.paint();
    lost(&mut document, b);
}

#[test]
fn autofocus_focuses_the_first_focusable_such_element_at_the_first_update_and_styles_it() {
    let mut document = new_document(
        "button { display: block; width: 50px; height: 20px } button:focus-visible { width: 77px } .gone { display: none }",
        "<div tabindex=\"0\"></div><button id=\"x\" class=\"gone\" autofocus></button>\
         <button id=\"b\" autofocus></button><button id=\"c\" autofocus></button>",
        VIEWPORT,
    );
    document.paint();
    let b = id(&document, "b");
    assert_eq!(document.focused(), Some(b));
    assert_eq!(document.border_box(b).unwrap().width, 77.0);
    flush(&mut document);
    assert_eq!(log(&mut document), ["focus #b", "focusin #b"]);
    // Only at the first update.
    document.blur();
    document.paint();
    assert_eq!(document.focused(), None);
}

/// A sheet with rules on each focus flag in several places.
const FOCUS_RULES: &str = "body { margin: 0 } li { height: 10px } li:focus { color: red } \
    li:focus-visible { padding-left: 1px } .menu:focus-within .label { color: blue } \
    ul:focus-within > .first { color: green }";

fn focus_rules_document() -> Document {
    let items = "<li class=\"first\" tabindex=\"0\">i</li>".to_owned()
        + &"<li tabindex=\"0\">i</li>".repeat(29);
    let mut document = new_document(
        FOCUS_RULES,
        &format!(
            "<ul>{items}</ul><div class=\"menu\"><span class=\"label\">l</span><b tabindex=\"0\">m</b><i class=\"label\">n</i></div><p>p</p>"
        ),
        VIEWPORT,
    );
    document.paint();
    document
}

#[test]
fn a_focus_change_restyles_only_elements_whose_rules_test_the_flags_that_changed() {
    let mut document = focus_rules_document();
    let dom = document.dom();
    let body = dom.body().unwrap();
    let list = dom.children(body).next().unwrap();
    let items: Vec<NodeId> = dom.children(list).collect();
    let menu = dom.children(body).nth(1).unwrap();
    let inner = dom.children(menu).nth(1).unwrap();
    let restyled = |document: &mut Document, change: &dyn Fn(&mut Document)| {
        let before = document.work().styled;
        change(document);
        document.paint();
        document.work().styled - before
    };
    // The item (`li:focus`, `li:focus-visible`) and the first item
    // (`ul:focus-within > li:first-child`).
    assert_eq!(restyled(&mut document, &|d| assert!(d.focus(items[5]))), 2);
    // The item and the first again, and the two labels.
    assert_eq!(restyled(&mut document, &|d| assert!(d.focus(inner))), 4);
    assert_eq!(restyled(&mut document, &|d| d.blur()), 2);
    assert_fresh_with_focus(&document, FOCUS_RULES);
}

/// A random input with keys and navigation actions.
fn random_input(random: &mut Random) -> Input {
    let x = random.below(420) as f32 - 10.0;
    let y = random.below(320) as f32 - 10.0;
    let navs = [
        Nav::Next,
        Nav::Previous,
        Nav::Up,
        Nav::Down,
        Nav::Left,
        Nav::Right,
        Nav::ActivatePress,
        Nav::ActivateRelease,
        Nav::Cancel,
    ];
    let keys = [
        Key::Tab,
        Key::Enter,
        Key::Escape,
        Key::Character("q".into()),
    ];
    match random.below(10) {
        0 | 1 => Input::PointerMove { x, y },
        2 => Input::PointerDown {
            x,
            y,
            button: Button::Primary,
            clicks: 1,
        },
        3 => Input::PointerUp {
            x,
            y,
            button: Button::Primary,
        },
        4 => Input::Key(key_input(
            keys[random.below(keys.len())].clone(),
            random.below(2) == 0,
        )),
        5 => Input::Blur,
        _ => Input::Navigate(navs[random.below(navs.len())]),
    }
}

#[test]
fn random_input_with_keys_and_navigation_leaves_states_equal_to_fresh_builds_with_the_same_focus() {
    for seed in 0..12 {
        let mut random = Random::new(seed);
        let mut document = focus_rules_document();
        for step in 0..40 {
            let input = random_input(&mut random);
            handle(&mut document, input.clone());
            if random.below(8) == 0 {
                document.blur();
            }
            document.paint();
            flush(&mut document);
            // `:focus-within` is on the focused element and its ancestors.
            let dom = document.dom();
            let chain: Vec<NodeId> = document
                .focused()
                .map(|node| {
                    std::iter::successors(Some(node), |&up| dom.parent(up))
                        .filter(|&up| dom.tag(up).is_some())
                        .collect()
                })
                .unwrap_or_default();
            let within: Vec<NodeId> = dom
                .descendants(dom.root())
                .filter(|&node| dom.state(node).contains(ElementState::FOCUS_WITHIN))
                .collect();
            assert_eq!(
                within.len(),
                chain.len(),
                "seed {seed} step {step} {input:?}"
            );
            assert!(within.iter().all(|node| chain.contains(node)));
            if step % 8 == 7 {
                assert_fresh_with_focus(&document, FOCUS_RULES);
            }
            document.take_events();
            document.take_actions();
        }
    }
}

#[test]
fn a_focused_element_moved_keeps_focus_and_its_chain_follows_even_after_a_styling_alone() {
    let mut document = focus_document();
    let (s, f) = (id(&document, "s"), id(&document, "f"));
    document.focus(f);
    document.paint();
    let body = document.dom().body().unwrap();
    document.dom_mut().append_child(body, f).unwrap();
    // Styling alone clears the tree's dirt before the update.
    document.update_styles();
    document.paint();
    assert_eq!(document.focused(), Some(f));
    assert_eq!(
        with(&document, ElementState::FOCUS_WITHIN),
        ["html", "body", "#f"]
    );
    assert!(!document.dom().state(s).contains(ElementState::FOCUS_WITHIN));
}

#[test]
fn an_input_whose_type_rust_sets_to_hidden_shows_nothing_and_takes_no_focus_whatever_the_author_says()
 {
    // Recorded: Chromium's `display: none !important` beats an inline
    // `display: inline-block`, and `focus()` does nothing.
    let mut document = new_document(
        "input { display: inline-block }",
        "<input id=\"a\" style=\"display: block\"><input id=\"b\">",
        VIEWPORT,
    );
    let a = id(&document, "a");
    document
        .dom_mut()
        .set_attribute(a, "type", "HIDDEN")
        .unwrap();
    document.paint();
    assert!(!document.is_focusable(a));
    assert!(!document.focus(a));
    nav(&mut document, Nav::Next);
    assert_eq!(focused(&document), "#b");
    assert_eq!(document.border_box(a), None);
}
