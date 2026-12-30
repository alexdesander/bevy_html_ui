//! Random wheels, drags, keys and tree changes on scroll containers.

use super::*;
use crate::{css::PseudoElement, layout::ScrollbarPart, limits::MAX_QUEUED_EVENTS};

const RANDOM_CSS: &str = "html { overflow: auto } body { margin: 0 } #tall { height: 900px } \
    #o { position: absolute; left: 0; top: 0; width: 300px; height: 250px; overflow: auto } \
    #i { margin: 10px; width: 200px; height: 120px; overflow: scroll } \
    #i div { height: 400px; width: 300px } #sp { height: 500px; width: 30px } \
    #o:hover { outline: 1px solid red } #i:active { background: blue }";

/// A random input over the scrollers, their bars and beyond.
fn random_input(random: &mut Random) -> Input {
    // Often on the bars, at x 195..210 (inner), 285..300 (outer) and
    // 385..400 (the viewport's).
    let x = match random.below(5) {
        0 => 195.0 + random.below(15) as f32,
        1 => 285.0 + random.below(15) as f32,
        2 => 385.0 + random.below(15) as f32,
        _ => random.below(360) as f32 - 20.0,
    };
    let y = random.below(300) as f32 - 10.0;
    match random.below(12) {
        0..=3 => Input::PointerMove { x, y },
        4 | 5 => Input::PointerDown {
            x,
            y,
            button: if random.below(4) == 0 {
                Button::Secondary
            } else {
                Button::Primary
            },
            clicks: 1,
        },
        6 => Input::PointerUp {
            x,
            y,
            button: Button::Primary,
        },
        7 | 8 => Input::Wheel {
            x,
            y,
            dx: random.below(3) as f32 * 40.0 - 40.0,
            dy: random.below(5) as f32 * 60.0 - 120.0,
        },
        9 => key(
            [Key::PageDown, Key::PageUp, Key::Home, Key::End][random.below(4)].clone(),
            Modifiers::default(),
        ),
        10 => Input::Navigate([Nav::Up, Nav::Down, Nav::Next][random.below(3)]),
        11 if random.below(2) == 0 => Input::PointerLeave,
        _ => Input::Blur,
    }
}

#[test]
fn random_wheels_drags_and_scroll_keys_leave_documents_equal_to_fresh_builds() {
    let css = format!(
        "{RANDOM_CSS} {} {}",
        STYLED_CSS.replace("#s", "#i"),
        STYLED_CSS.replace("#s", "html")
    );
    let (mut pressed_bars, mut pressed_viewport) = (0, 0);
    for seed in 0..16 {
        let mut random = Random::new(seed);
        let mut document = new_document(
            &css,
            "<div id=\"o\" tabindex=\"0\"><div id=\"i\" tabindex=\"0\"><div></div></div><div id=\"sp\"></div></div><div id=\"tall\"></div>",
            VIEWPORT,
        );
        document.paint();
        for step in 0..40 {
            let input = random_input(&mut random);
            handle(&mut document, input.clone());
            if random.below(2) == 0 {
                frame(&mut document);
            }
            document.paint();
            let dom = document.dom();
            for node in dom.descendants(dom.root()) {
                let part = document.scrollbar_part(node);
                pressed_bars += usize::from(part.active.is_some());
                if Some(node) == document.scroller() {
                    pressed_viewport += usize::from(part.active.is_some());
                }
                if part != ScrollbarPart::default() {
                    assert!(
                        document.scroll_range(node).is_some(),
                        "seed {seed} step {step}"
                    );
                }
                if let (Some(offset), Some(range)) =
                    (document.scroll_offset(node), document.scroll_range(node))
                {
                    let within = |at: f32, end: f32| at.is_finite() && (0.0..=end).contains(&at);
                    assert!(within(offset.0, range.0) && within(offset.1, range.1));
                }
            }
            if step % 5 == 4 {
                let fresh = fresh(&document, &css);
                let at = format!("seed {seed} step {step} {input:?}");
                assert_eq!(
                    dump::display_list(&document),
                    dump::display_list(&fresh),
                    "{at}"
                );
                for node in dom.descendants(dom.root()) {
                    assert_eq!(document.style(node), fresh.style(node), "{at}");
                    for pseudo in PseudoElement::ALL {
                        let (own, anew) = (
                            document.pseudo_style(node, pseudo),
                            fresh.pseudo_style(node, pseudo),
                        );
                        assert_eq!(own, anew, "{at} {pseudo:?}");
                    }
                }
                let (x, y) = (random.below(400) as f32, random.below(300) as f32);
                assert_eq!(document.elements_at(x, y), document.whole_elements_at(x, y));
            }
            document.take_events();
        }
    }
    assert!(
        pressed_bars > 20 && pressed_viewport > 5,
        "the inputs press scrollbars: {pressed_bars}, the viewport's {pressed_viewport}"
    );
}

/// Scroll containers of every kind: one with both bars and a scroller
/// inside, one smaller than its bars, a transformed one with content of a
/// million px,
/// one with zero-size bars and one with hidden bars, in a viewport that
/// scrolls, with focusable elements, a pseudo-element, actions and state
/// rules that change layout.
const WIDE_CSS: &str = "html { overflow: auto } body { margin: 0 } \
    #tall { position: absolute; left: 0; top: 0; width: 1px; height: 900px } \
    #o { position: absolute; left: 0; top: 0; width: 260px; height: 200px; overflow: auto } \
    #o > .w { width: 400px; height: 120px } \
    #i { width: 150px; height: 80px; overflow: scroll } #i div { height: 300px } \
    #t { position: absolute; left: 270px; top: 0; width: 12px; height: 12px; overflow: scroll } \
    #t div { width: 40px; height: 40px } \
    #h { position: absolute; left: 290.3px; top: 0.6px; width: 60px; height: 100px; overflow: scroll; \
         transform: rotate(10deg) scale(1.2); transform-origin: 13% 7% } \
    #h div { width: 2000000px; height: 1000000px } \
    #z { position: absolute; left: 290px; top: 110px; width: 60px; height: 60px; overflow: auto } \
    #z::-webkit-scrollbar { width: 0; height: 0 } #z div { height: 200px } \
    #n { position: absolute; left: 0; top: 210px; width: 120px; height: 60px; overflow: auto; scrollbar-width: none } \
    #n div { height: 200px } \
    .x { display: none } .p::before { content: 'ab'; cursor: help } \
    #o:hover { padding-left: 3px } .f:hover { cursor: pointer } :active { background: blue } \
    #o:focus-within { outline: 2px solid red } button:focus-visible { margin-top: 2px } \
    #o::-webkit-scrollbar-thumb:hover { background: red } \
    #h::-webkit-scrollbar-thumb:active { background: green } \
    #h::-webkit-scrollbar-corner { background: yellow }";

const WIDE_BODY: &str = "<div id=\"tall\"></div>\
    <div id=\"o\" tabindex=\"-1\" data-on-scroll=\"s\">\
      <div class=\"w\"><div class=\"f p\" tabindex=\"0\" data-on-click=\"c(1)\" data-stop-click>a</div>\
      <button data-on-pointerdown=\"d\">b</button><a href=\"#\" data-on-focus=\"f\">c</a></div>\
      <div id=\"i\" tabindex=\"0\"><div></div></div>\
    </div>\
    <div id=\"t\"><div></div></div><div id=\"h\" tabindex=\"0\"><div></div></div>\
    <div id=\"z\"><div class=\"f\" tabindex=\"3\"></div></div><div id=\"n\"><div tabindex=\"2\"></div></div>";

/// A random place: often on a random scroll container's scrollbars, else
/// anywhere over the viewport and a bit beyond.
fn wide_place(document: &Document, random: &mut Random) -> (f32, f32) {
    let ids = ["o", "i", "t", "h", "z", "n"];
    let rect = document
        .dom()
        .element_by_id(ids[random.below(ids.len())])
        .and_then(|node| document.border_box(node));
    match rect {
        Some(rect) if random.below(2) == 0 => {
            let inset = random.below(18) as f32;
            let along = random.below(rect.width.max(rect.height).min(400.0) as usize + 1) as f32;
            if random.below(2) == 0 {
                (rect.x + rect.width - inset, rect.y + along.min(rect.height))
            } else {
                (rect.x + along.min(rect.width), rect.y + rect.height - inset)
            }
        }
        _ => (
            random.below(440) as f32 - 20.0,
            random.below(340) as f32 - 20.0,
        ),
    }
}

/// A random input of any kind.
fn wide_input(document: &Document, random: &mut Random) -> Input {
    let (x, y) = wide_place(document, random);
    let button = [Button::Primary, Button::Primary, Button::Secondary][random.below(3)];
    let amount = |random: &mut Random| match random.below(12) {
        0 => f32::NAN,
        1 => f32::INFINITY,
        2 => -1e9,
        n => n as f32 * 30.0 - 180.0,
    };
    match random.below(16) {
        0..=4 => Input::PointerMove { x, y },
        5 | 6 => Input::PointerDown {
            x,
            y,
            button,
            clicks: 1 + random.below(2) as u8,
        },
        7 | 8 => Input::PointerUp { x, y, button },
        9 | 10 => Input::Wheel {
            x,
            y,
            dx: if random.below(3) == 0 {
                amount(random)
            } else {
                0.0
            },
            dy: amount(random),
        },
        11 => {
            let keys = [
                Key::PageDown,
                Key::PageUp,
                Key::Home,
                Key::End,
                Key::Tab,
                Key::Space,
                Key::Character("q".into()),
            ];
            let mut input = KeyInput {
                key: keys[random.below(keys.len())].clone(),
                code: "KeyX".into(),
                pressed: random.below(3) > 0,
                repeat: false,
                modifiers: Modifiers::default(),
            };
            input.modifiers.shift = random.below(4) == 0;
            Input::Key(input)
        }
        12 | 13 => Input::Navigate(
            [
                Nav::Next,
                Nav::Previous,
                Nav::Up,
                Nav::Down,
                Nav::Left,
                Nav::Right,
                Nav::ActivatePress,
                Nav::ActivateRelease,
                Nav::Cancel,
            ][random.below(9)],
        ),
        14 => Input::PointerLeave,
        _ => Input::Blur,
    }
}

/// A viewport of a random size and scale.
fn wide_viewport(random: &mut Random) -> Viewport {
    Viewport {
        width: [400.0, 250.0, 380.5][random.below(3)],
        height: [300.0, 150.0, 900.0][random.below(3)],
        scale: [1.0, 1.25, 1.5, 2.0][random.below(4)],
    }
}

/// A random change to the tree from Rust, a Rust focus or scroll call, a
/// new viewport, or pass-through switched.
fn wide_change(document: &mut Document, random: &mut Random) {
    let dom = document.dom();
    let (html, body) = (dom.document_element(), dom.body());
    let elements: Vec<NodeId> = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node).is_some())
        .collect();
    let node = elements[random.below(elements.len())];
    let amount = |random: &mut Random| match random.below(10) {
        0 => f32::NAN,
        1 => f32::NEG_INFINITY,
        n => n as f32 * 50.0 - 100.0,
    };
    let inner = Some(node) != html && Some(node) != body;
    match random.below(12) {
        0 if inner => {
            let on = random.below(2) == 0;
            let _ = document.dom_mut().toggle_class(node, "x", on);
        }
        1 if inner && random.below(3) == 0 => document.dom_mut().remove(node),
        2 => {
            let dom = document.dom_mut();
            let _ = if random.below(2) == 0 {
                dom.set_attribute(node, "disabled", "")
            } else {
                dom.remove_attribute(node, "disabled")
            };
        }
        3 => {
            let dom = document.dom_mut();
            if let Ok(child) = dom.create_element("div") {
                let _ = dom.set_attribute(child, "tabindex", "0");
                let _ = dom.set_attribute(child, "style", "height: 30px");
                let _ = dom.append_child(node, child);
            }
        }
        4 if inner => {
            let size = format!("{}px", random.below(5) * 60);
            let _ = document.dom_mut().set_style_property(node, "height", &size);
        }
        5 => {
            document.focus(node);
        }
        6 => document.blur(),
        7 => document.scroll_to(node, amount(random), amount(random)),
        8 => document.scroll_by(node, amount(random), amount(random)),
        9 => document.scroll_into_view(node),
        10 if random.below(2) == 0 => document.set_viewport(wide_viewport(random)),
        _ => document.set_pass_through(random.below(2) == 0),
    }
}

/// Asserts what holds after every update:
///
/// - Hover is on the element at the pointer and its ancestors, unless a
///   scrollbar is held or the update changed what is under the pointer.
/// - `:active` is on the elements that the input made active.
/// - `:focus-within` is on the focused element and its ancestors.
/// - Scroll offsets are finite and in range.
fn assert_consistent(document: &Document, at: &str) {
    let state = document.interaction();
    let dom = document.dom();
    // A hover change that moved boxes leaves hover to the next update.
    if state.scrollbar.press.is_none() && !state.hover_stale {
        let hit = state.pointer().and_then(|(x, y)| document.hit_test(x, y));
        assert_eq!(state.hover.chain, document.chain(hit), "{at}: hover");
    }
    let flagged = |flag: ElementState| -> Vec<NodeId> {
        dom.descendants(dom.root())
            .filter(|&node| dom.state(node).contains(flag))
            .collect()
    };
    let mut active: Vec<NodeId> = state
        .active
        .chain
        .iter()
        .copied()
        .filter(|&node| dom.contains(node))
        .collect();
    active.reverse();
    assert_eq!(flagged(ElementState::ACTIVE), active, "{at}: active");
    // A scrollbar press keeps hover, even on elements removed since.
    let mut hovered: Vec<NodeId> = state
        .hover
        .chain
        .iter()
        .copied()
        .filter(|&node| dom.contains(node))
        .collect();
    hovered.reverse();
    assert_eq!(flagged(ElementState::HOVER), hovered, "{at}: hover flags");
    let mut within = document.chain(document.focused());
    within.reverse();
    assert_eq!(flagged(ElementState::FOCUS_WITHIN), within, "{at}: within");
    assert!(
        state
            .active
            .button
            .is_none_or(|button| state.pointer.held.contains(&button)),
        "{at}: the button that set active is held"
    );
    for node in dom.descendants(dom.root()) {
        if let (Some(offset), Some(range)) =
            (document.scroll_offset(node), document.scroll_range(node))
        {
            let within = |at: f32, end: f32| at.is_finite() && (0.0..=end).contains(&at);
            assert!(
                within(offset.0, range.0) && within(offset.1, range.1),
                "{at}: {offset:?} in {range:?}"
            );
        }
    }
}

#[test]
fn random_input_tree_changes_and_scroll_calls_on_extreme_scrollers_equal_fresh_builds() {
    let (mut pressed, mut moved) = (0, 0);
    for seed in 100..140 {
        let mut random = Random::new(seed);
        let mut document = bound(WIDE_CSS, WIDE_BODY);
        document.set_viewport(wide_viewport(&mut random));
        document.paint();
        for step in 0..60 {
            let before = document.dom().descendants(document.dom().root()).count();
            let input = wide_input(&document, &mut random);
            let at = format!("seed {seed} step {step} {input:?}");
            handle(&mut document, input);
            if random.below(4) == 0 {
                wide_change(&mut document, &mut random);
            }
            frame(&mut document);
            // Hover computed again after the update shows at the next.
            document.paint();
            assert!(document.take_events().len() <= MAX_QUEUED_EVENTS);
            document.take_actions();
            assert_consistent(&document, &at);
            let dom = document.dom();
            for node in dom.descendants(dom.root()) {
                pressed += usize::from(document.scrollbar_part(node).active.is_some());
                moved += usize::from(
                    document
                        .scroll_offset(node)
                        .is_some_and(|(x, y)| x > 0.0 || y > 0.0),
                );
            }
            if step % 4 == 3 || before != dom.descendants(dom.root()).count() {
                let fresh = fresh(&document, WIDE_CSS);
                assert_eq!(
                    dump::display_list(&document),
                    dump::display_list(&fresh),
                    "{at}"
                );
                for node in dom.descendants(dom.root()) {
                    assert_eq!(document.style(node), fresh.style(node), "{at}");
                    for pseudo in PseudoElement::ALL {
                        let (own, anew) = (
                            document.pseudo_style(node, pseudo),
                            fresh.pseudo_style(node, pseudo),
                        );
                        assert_eq!(own, anew, "{at} {pseudo:?}");
                    }
                }
                for _ in 0..3 {
                    let (x, y) = wide_place(&document, &mut random);
                    assert_eq!(
                        document.elements_at(x, y),
                        document.whole_elements_at(x, y),
                        "{at}"
                    );
                    assert_eq!(document.elements_at(x, y), fresh.elements_at(x, y), "{at}");
                    assert_eq!(document.cursor_at(x, y), fresh.cursor_at(x, y), "{at}");
                }
            }
        }
    }
    assert!(
        pressed > 30 && moved > 300,
        "the inputs press scrollbars ({pressed}) and scroll ({moved})"
    );
}

#[test]
fn random_input_and_scroll_calls_gliding_over_random_clock_steps_equal_fresh_builds() {
    let css = format!("{WIDE_CSS} #o, #i {{ scroll-behavior: smooth }}");
    let mut gliding = 0;
    for seed in 200..216 {
        let mut random = Random::new(seed);
        let mut document = bound(&css, WIDE_BODY);
        document.set_smooth_scrolling(true);
        document.set_viewport(wide_viewport(&mut random));
        document.paint();
        let mut ms = 0;
        for step in 0..40 {
            let input = wide_input(&document, &mut random);
            let at = format!("seed {seed} step {step} {input:?}");
            handle(&mut document, input);
            if random.below(4) == 0 {
                wide_change(&mut document, &mut random);
            }
            gliding += usize::from(document.is_animating());
            ms += [0, 16, 40, 100, 400][random.below(5)];
            at_ms(&mut document, ms);
            frame(&mut document);
            document.paint();
            document.take_events();
            document.take_actions();
            assert_consistent(&document, &at);
            if step % 4 == 3 {
                let fresh = fresh(&document, &css);
                assert_eq!(
                    dump::display_list(&document),
                    dump::display_list(&fresh),
                    "{at}"
                );
                let dom = document.dom();
                for node in dom.descendants(dom.root()) {
                    assert_eq!(document.style(node), fresh.style(node), "{at}");
                }
            }
        }
        // Every glide ends.
        at_ms(&mut document, ms + 1000);
        frame(&mut document);
        frame(&mut document);
        assert!(!document.is_animating(), "seed {seed}");
    }
    assert!(gliding > 100, "{gliding} steps glide");
}
