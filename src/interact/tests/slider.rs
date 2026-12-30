//! Range sliders: steps, drags, the states of the parts, and extreme bounds.

use super::*;
use crate::{ControlKind, controls::RangeStep, css::PseudoElement, css::values::Color};

const CSS: &str =
    "body { margin: 0 } input { position: absolute; margin: 0; left: 20px; width: 200px }";

fn value(document: &Document, name: &str) -> String {
    document.dom().value(id(document, name)).unwrap()
}

fn key(document: &mut Document, key: Key) {
    handle(document, Input::Key(key_input(key.clone(), true)));
    handle(document, Input::Key(key_input(key, false)));
}

#[test]
fn left_and_right_step_a_focused_slider_and_up_and_down_move_focus() {
    let mut document = new_document(
        CSS,
        "<input type=\"range\" id=\"a\" style=\"top: 20px\" min=\"0\" max=\"1\" step=\"any\" value=\"0.5\">\
         <input type=\"range\" id=\"b\" style=\"top: 60px\" min=\"-4\" max=\"4\" step=\"2\" value=\"0\">",
        VIEWPORT,
    );
    document.paint();
    document.focus(id(&document, "a"));
    document.update_bindings(&Named::default(), &Formatters::new());
    log(&mut document);
    nav(&mut document, Nav::Right);
    // A hundredth of the range where the step is `any`.
    assert_eq!(value(&document, "a"), "0.51");
    assert_eq!(log(&mut document), ["input #a", "change #a"]);
    nav(&mut document, Nav::Left);
    nav(&mut document, Nav::Left);
    assert_eq!(value(&document, "a"), "0.49");
    // Down moves focus, and changes nothing.
    nav(&mut document, Nav::Down);
    assert_eq!(document.focused(), Some(id(&document, "b")));
    assert_eq!(value(&document, "a"), "0.49");
    nav(&mut document, Nav::Left);
    nav(&mut document, Nav::Left);
    assert_eq!(value(&document, "b"), "-4");
    log(&mut document);
    // At the minimum, a step down changes nothing and fires nothing.
    nav(&mut document, Nav::Left);
    assert_eq!(value(&document, "b"), "-4");
    assert!(log(&mut document).is_empty());
    nav(&mut document, Nav::Up);
    assert_eq!(document.focused(), Some(id(&document, "a")));
}

#[test]
fn page_keys_home_and_end_change_a_focused_slider_instead_of_scrolling() {
    let mut document = new_document(
        "html { overflow: auto } body { margin: 0; height: 2000px } input { margin: 0 }",
        "<input type=\"range\" id=\"a\">",
        VIEWPORT,
    );
    document.paint();
    document.focus(id(&document, "a"));
    document.update_bindings(&Named::default(), &Formatters::new());
    log(&mut document);
    key(&mut document, Key::PageDown);
    assert_eq!(value(&document, "a"), "40");
    key(&mut document, Key::End);
    assert_eq!(value(&document, "a"), "100");
    let viewport = document.scroller().unwrap();
    assert_eq!(document.scroll_offset(viewport), Some((0.0, 0.0)));
    assert_eq!(
        log(&mut document),
        [
            "keydown #a",
            "input #a",
            "change #a",
            "keyup #a",
            "keydown #a",
            "input #a",
            "change #a",
            "keyup #a"
        ]
    );
}

#[test]
fn a_drag_step_moves_the_thumb_by_paint_alone() {
    for css in [
        "",
        "input { appearance: none } input::-webkit-slider-runnable-track { height: 6px; background: gray } \
         input::-webkit-slider-thumb { appearance: none; width: 10px; height: 10px; background: red }",
    ] {
        let mut document = new_document(
            &format!("{CSS} {css}"),
            "<input type=\"range\" id=\"a\" style=\"top: 20px\" step=\"any\">",
            VIEWPORT,
        );
        document.paint();
        down(&mut document, 50.0, 23.0, 1);
        document.paint();
        let before = dump::display_list(&document);
        let work = *document.work();
        move_to(&mut document, 90.0, 23.0);
        document.paint();
        let done = *document.work() - work;
        assert_eq!(done.laid_out, 0, "{css}");
        assert_eq!(done.boxed, 0, "{css}");
        assert_ne!(dump::display_list(&document), before, "{css}");
        up(&mut document, 90.0, 23.0);
        assert_eq!(
            log(&mut document),
            [
                "pointerover #a",
                "pointerenter html",
                "pointerenter body",
                "pointerenter #a",
                "pointerdown #a",
                "input #a",
                "focus #a",
                "focusin #a",
                "pointermove #a",
                "input #a",
                "pointerup #a",
                "change #a",
                "click #a"
            ],
            "{css}"
        );
    }
}

#[test]
fn a_slider_disabled_while_held_does_not_follow_the_pointer() {
    let mut document = new_document(
        CSS,
        "<input type=\"range\" id=\"a\" style=\"top: 20px\" step=\"any\">",
        VIEWPORT,
    );
    document.paint();
    down(&mut document, 50.0, 23.0, 1);
    let held = value(&document, "a");
    let node = id(&document, "a");
    document
        .dom_mut()
        .set_attribute(node, "disabled", "")
        .unwrap();
    document.paint();
    log(&mut document);
    move_to(&mut document, 150.0, 23.0);
    up(&mut document, 150.0, 23.0);
    assert_eq!(value(&document, "a"), held);
    let events = log(&mut document);
    assert!(
        !events.iter().any(|event| event.starts_with("input")),
        "{events:?}"
    );
}

/// A press on a range whose `type` changes before the release ends with no
/// `change`: the element is no range by then, and its value is not one the
/// drag made (HTML fires a range's `change` only in the range state).
#[test]
fn a_slider_whose_type_changes_while_held_sends_no_change_at_the_release() {
    for kind in ["text", "checkbox", "radio"] {
        let mut document = new_document(
            CSS,
            "<input type=\"range\" id=\"a\" style=\"top: 20px\" value=\"-3\">",
            VIEWPORT,
        );
        document.paint();
        down(&mut document, 50.0, 23.0, 1);
        let node = id(&document, "a");
        document
            .dom_mut()
            .set_attribute(node, "type", kind)
            .unwrap();
        document.paint();
        log(&mut document);
        move_to(&mut document, 150.0, 23.0);
        up(&mut document, 150.0, 23.0);
        let events = log(&mut document);
        assert!(
            !events.iter().any(|event| event.starts_with("change")),
            "{kind}: {events:?}"
        );
    }
}

/// The background color of the part `pseudo` of `node`.
fn part_color(document: &Document, node: NodeId, pseudo: PseudoElement) -> Color {
    document
        .pseudo_style(node, pseudo)
        .unwrap()
        .background_color
}

#[test]
fn the_thumb_is_hovered_under_the_pointer_and_active_only_when_pressed_on_it() {
    use PseudoElement::{SliderThumb, SliderTrack};
    let mut document = new_document(
        &format!(
            "{CSS} input {{ appearance: none }} \
             input::-webkit-slider-runnable-track {{ height: 8px; background: rgb(1, 1, 1) }} \
             input::-webkit-slider-runnable-track:hover {{ background: rgb(2, 2, 2) }} \
             input::-webkit-slider-thumb {{ appearance: none; width: 20px; height: 8px; background: rgb(3, 3, 3) }} \
             input::-webkit-slider-thumb:hover {{ background: rgb(4, 4, 4) }} \
             input::-webkit-slider-thumb:active {{ background: rgb(5, 5, 5) }}"
        ),
        "<input type=\"range\" id=\"a\" style=\"top: 20px\">",
        VIEWPORT,
    );
    document.paint();
    let node = id(&document, "a");
    let rgb = |value: u8| Color::Rgba {
        r: value,
        g: value,
        b: value,
        a: 255,
    };
    // The thumb spans 110 to 130 at the value 50.
    move_to(&mut document, 40.0, 24.0);
    document.paint();
    assert_eq!(part_color(&document, node, SliderTrack), rgb(2));
    assert_eq!(part_color(&document, node, SliderThumb), rgb(3));
    move_to(&mut document, 120.0, 24.0);
    document.paint();
    assert_eq!(part_color(&document, node, SliderThumb), rgb(4));
    down(&mut document, 120.0, 24.0, 1);
    document.paint();
    assert_eq!(part_color(&document, node, SliderThumb), rgb(5));
    up(&mut document, 120.0, 24.0);
    // A press on the track brings the thumb under the pointer, hovered but
    // not active (recorded).
    down(&mut document, 40.0, 24.0, 1);
    document.paint();
    assert_eq!(value(&document, "a"), "6");
    assert_eq!(part_color(&document, node, SliderThumb), rgb(4));
    up(&mut document, 40.0, 24.0);
    handle(&mut document, Input::PointerLeave);
    document.paint();
    assert_eq!(part_color(&document, node, SliderTrack), rgb(1));
    assert_eq!(part_color(&document, node, SliderThumb), rgb(3));
}

#[test]
fn a_step_on_a_range_with_extreme_bounds_stays_finite() {
    let mut document = new_document(
        CSS,
        "<input type=\"range\" id=\"a\" min=\"-1e308\" max=\"1e308\" step=\"any\">",
        VIEWPORT,
    );
    document.paint();
    let node = id(&document, "a");
    for step in [
        RangeStep::Up,
        RangeStep::PageUp,
        RangeStep::Max,
        RangeStep::At(0.25),
        RangeStep::At(f64::NAN),
        RangeStep::PageDown,
    ] {
        let found = document.dom().range_step(node, step).unwrap();
        let number: f64 = found.parse().unwrap();
        assert!(number.is_finite(), "{step:?} {found}");
    }
}

/// A random document with default and styled sliders, some disabled, in
/// rows 40 px apart.
fn random_sliders(random: &mut Random) -> String {
    let mut body = String::new();
    for index in 0..1 + random.below(4) {
        let top = 20 + index * 40;
        let class = random.pick(&["", "styled", "wide"]);
        let range = random.pick(&[
            "",
            " min=\"-10\" max=\"10\" step=\"3\"",
            " min=\"0\" max=\"1\" step=\"any\"",
            " step=\"0.5\" value=\"7\"",
        ]);
        let disabled = if random.below(5) == 0 {
            " disabled"
        } else {
            ""
        };
        body += &format!(
            "<input type=\"range\" id=\"e{index}\" class=\"{class}\" style=\"top: {top}px\"{range}{disabled}>"
        );
    }
    body
}

const RANDOM_CSS: &str = "body { margin: 0 } input { position: absolute; margin: 0; left: 20px; width: 200px } \
    .styled { appearance: none } .styled::-webkit-slider-runnable-track { height: 6px; padding: 1px; background: gray } \
    .styled::-webkit-slider-thumb { appearance: none; width: 12px; height: 12px; margin-top: -3px; background: red } \
    .styled::-webkit-slider-thumb:hover { background: blue } .styled::-webkit-slider-thumb:active { width: 16px } \
    .styled::-webkit-slider-runnable-track:hover { height: 10px } \
    .wide { height: 30px; padding: 2px 6px }";

/// A random input over the sliders: presses, releases, drags, keys and
/// navigation actions.
fn random_input(random: &mut Random) -> Vec<Input> {
    let x = random.below(260) as f32;
    let y = (10 + random.below(4) * 40 + random.below(30)) as f32;
    let button = Button::Primary;
    match random.below(9) {
        0 | 1 => vec![Input::PointerDown {
            x,
            y,
            button,
            clicks: 1,
        }],
        2 | 3 => vec![Input::PointerMove { x, y }],
        4 => vec![Input::PointerUp { x, y, button }],
        5 => {
            let keys = [Key::Home, Key::End, Key::PageUp, Key::PageDown];
            vec![Input::Key(key_input(
                keys[random.below(keys.len())].clone(),
                true,
            ))]
        }
        _ => {
            let navs = [Nav::Next, Nav::Up, Nav::Down, Nav::Left, Nav::Right];
            vec![Input::Navigate(navs[random.below(navs.len())])]
        }
    }
}

#[test]
fn random_drags_and_keys_on_sliders_leave_values_and_pictures_equal_to_a_fresh_build() {
    for seed in 0..60 {
        let mut random = Random::new(seed);
        let body = random_sliders(&mut random);
        let mut document = new_document(RANDOM_CSS, &body, VIEWPORT);
        document.paint();
        for step in 0..40 {
            for input in random_input(&mut random) {
                handle(&mut document, input);
            }
            if random.below(2) == 0 {
                document.paint();
                // A fresh build of the same tree, so with the same values and
                // states, given the same part states, paints the same.
                let mut fresh = Document::new(document.dom().clone());
                fresh.set_sheets(vec![sheet(RANDOM_CSS)]);
                fresh.set_viewport(VIEWPORT);
                let dom = document.dom();
                for node in dom.descendants(dom.root()) {
                    fresh.set_slider_part(node, document.slider_part(node));
                }
                fresh.paint();
                for node in dom.descendants(dom.root()) {
                    for pseudo in [PseudoElement::SliderTrack, PseudoElement::SliderThumb] {
                        assert_eq!(
                            document.pseudo_style(node, pseudo),
                            fresh.pseudo_style(node, pseudo),
                            "seed {seed} step {step}"
                        );
                    }
                }
                assert_eq!(
                    dump::display_list(&document),
                    dump::display_list(&fresh),
                    "seed {seed} step {step}"
                );
            }
            // `change` follows an `input` at the same slider, or a release.
            let events = document.take_events();
            for (at, event) in events.iter().enumerate() {
                if event.kind == EventKind::Change {
                    let before = &events[at - 1];
                    assert!(
                        matches!(before.kind, EventKind::Input | EventKind::PointerUp),
                        "seed {seed} step {step}"
                    );
                    assert_eq!(before.target, event.target, "seed {seed} step {step}");
                }
            }
        }
        handle(&mut document, Input::Blur);
        handle(&mut document, Input::PointerLeave);
        document.blur();
        document.paint();
        let mut fresh = new_document(RANDOM_CSS, &body, VIEWPORT);
        let dom = document.dom();
        let pairs: Vec<(NodeId, NodeId)> = dom
            .descendants(dom.root())
            .zip(fresh.dom().descendants(fresh.dom().root()))
            .collect();
        for &(node, theirs) in &pairs {
            if dom.control_kind(node) == Some(ControlKind::Range) {
                let value = dom.value(node).unwrap();
                fresh.dom_mut().set_value(theirs, &value);
            }
        }
        fresh.paint();
        for &(node, theirs) in &pairs {
            let state = |document: &Document, node| {
                let state = document.dom().state(node);
                state.contains(ElementState::DISABLED)
            };
            assert_eq!(state(&document, node), state(&fresh, theirs), "seed {seed}");
            assert_eq!(
                document.dom().value(node),
                fresh.dom().value(theirs),
                "seed {seed}"
            );
            assert_eq!(document.style(node), fresh.style(theirs), "seed {seed}");
        }
        assert_eq!(
            dump::display_list(&document),
            dump::display_list(&fresh),
            "seed {seed}"
        );
    }
}
