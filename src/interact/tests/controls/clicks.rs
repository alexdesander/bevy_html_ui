//! Clicks and keys on checkboxes, radios and labels, and actions that read
//! `value` and `checked`.

use super::*;
use crate::ControlKind;

/// Clicks at `(x, y)` reading `sources`, and returns the actions.
fn click_with(document: &mut Document, x: f32, y: f32, sources: &dyn Sources) -> Vec<String> {
    let formatters = Formatters::new();
    let button = Button::Primary;
    let press = Input::PointerDown {
        x,
        y,
        button,
        clicks: 1,
    };
    document.handle(press, sources, &formatters, &mut MemoryClipboard::default());
    document.handle(
        Input::PointerUp { x, y, button },
        sources,
        &formatters,
        &mut MemoryClipboard::default(),
    );
    actions(document)
}

#[test]
fn activation_by_navigation_toggles_a_checkbox_and_checks_a_radio_with_click_input_and_change() {
    let mut document = controls();
    let c1 = id(&document, "c1");
    assert!(document.focus(c1));
    settle(&mut document);
    nav(&mut document, Nav::ActivatePress);
    assert_eq!(with(&document, ElementState::ACTIVE), ["#c1"]);
    assert!(log(&mut document).is_empty());
    nav(&mut document, Nav::ActivateRelease);
    assert_eq!(log(&mut document), ["click #c1", "input #c1", "change #c1"]);
    assert_eq!(checked(&document), ["#c1"]);
    activate(&mut document);
    assert_eq!(log(&mut document), ["click #c1", "input #c1", "change #c1"]);
    assert!(checked(&document).is_empty());
    // An indeterminate checkbox loses the flag and toggles.
    document.dom_mut().set_indeterminate(c1, true);
    activate(&mut document);
    assert!(!document.dom().indeterminate(c1));
    assert_eq!(checked(&document), ["#c1"]);
    // A radio is checked once: activating it again only clicks.
    assert!(document.focus(id(&document, "r3")));
    settle(&mut document);
    activate(&mut document);
    assert_eq!(log(&mut document), ["click #r3", "input #r3", "change #r3"]);
    activate(&mut document);
    assert_eq!(log(&mut document), ["click #r3"]);
    assert_eq!(checked(&document), ["#r3", "#c1"]);
}

#[test]
fn activating_a_focused_label_focuses_and_clicks_its_control_with_visible_focus() {
    let mut document = controls();
    assert!(document.focus(id(&document, "l")));
    settle(&mut document);
    nav(&mut document, Nav::ActivatePress);
    // The label passes `:active` to its control.
    assert_eq!(with(&document, ElementState::ACTIVE), ["#c2", "#l"]);
    nav(&mut document, Nav::ActivateRelease);
    assert_eq!(
        log(&mut document),
        [
            "click #l",
            "blur #l",
            "focusout #l",
            "focus #c2",
            "focusin #c2",
            "click #c2",
            "input #c2",
            "change #c2"
        ]
    );
    assert_eq!(with(&document, ElementState::FOCUS_VISIBLE), ["#c2"]);
    assert_eq!(checked(&document), ["#c2"]);
}

#[test]
fn a_hovered_label_passes_hover_to_the_control_it_names_after_a_change_under_a_still_pointer() {
    let mut document = controls();
    move_to(&mut document, 20.0, 100.0);
    assert!(with(&document, ElementState::HOVER).contains(&"#c2".to_owned()));
    let label = id(&document, "l");
    document
        .dom_mut()
        .set_attribute(label, "for", "c1")
        .unwrap();
    document.paint();
    settle(&mut document);
    let hovered = with(&document, ElementState::HOVER);
    assert!(hovered.contains(&"#c1".to_owned()), "{hovered:?}");
    assert!(!hovered.contains(&"#c2".to_owned()), "{hovered:?}");
}

#[test]
fn left_and_right_on_a_radio_check_the_previous_or_next_of_its_group_skipping_disabled_and_wrapping()
 {
    let mut document = controls();
    click(&mut document, 20.0, 20.0);
    assert_eq!(checked(&document), ["#r1"]);
    log(&mut document);
    let mut seen = Vec::new();
    for step in [Nav::Right, Nav::Right, Nav::Right, Nav::Left, Nav::Left] {
        nav(&mut document, step);
        document.paint();
        seen.push((focused_id(&document), checked(&document)));
    }
    let expected: Vec<(String, Vec<String>)> = ["r3", "r4", "r1", "r4", "r3"]
        .iter()
        .map(|id| (id.to_string(), vec![format!("#{id}")]))
        .collect();
    assert_eq!(seen, expected);
    assert_eq!(
        log(&mut document)[..7],
        [
            "blur #r1",
            "focusout #r1",
            "focus #r3",
            "focusin #r3",
            "click #r3",
            "input #r3",
            "change #r3"
        ]
    );
    assert_eq!(with(&document, ElementState::FOCUS_VISIBLE), ["#r3"]);
    // Up and Down move focus, as for any element.
    nav(&mut document, Nav::Down);
    assert_eq!(focused_id(&document), "c2");
    assert_eq!(checked(&document), ["#r3"]);
    // A radio without a group stays where it is.
    assert!(document.focus(id(&document, "lone")));
    settle(&mut document);
    nav(&mut document, Nav::Right);
    nav(&mut document, Nav::Left);
    assert_eq!(focused_id(&document), "lone");
    assert!(log(&mut document).is_empty());
}

#[test]
fn input_and_change_bubble_and_send_their_actions() {
    let mut document = bound(
        CSS,
        "<div data-on-input=\"typed\" data-on-change=\"changed\">\
         <input type=\"checkbox\" id=\"c\" data-on-change=\"own\" style=\"left: 10px; top: 10px\"></div>",
    );
    settle(&mut document);
    assert!(EventKind::Input.bubbles() && EventKind::Change.bubbles());
    assert_eq!(EventKind::Input.name(), "input");
    assert_eq!(EventKind::Change.name(), "change");
    click(&mut document, 20.0, 20.0);
    assert_eq!(
        actions(&mut document),
        [
            "input typed div []",
            "change own #c []",
            "change changed div []"
        ]
    );
}

#[test]
fn action_arguments_read_value_and_checked_of_the_target_hiding_sources_but_not_loop_names() {
    let mut document = bound(
        CSS,
        "<div data-on-click=\"outer(value, checked)\" data-on-change=\"set(value, checked, other)\">\
         <input type=\"checkbox\" id=\"c\" value=\"tea\" style=\"left: 10px; top: 10px\">\
         <input type=\"radio\" id=\"r\" style=\"left: 50px; top: 10px\">\
         <button id=\"b\" value=\"go\" style=\"left: 90px; top: 10px\"></button>\
         <p data-for=\"value : names\" data-on-click=\"looped(value, checked)\" \
            style=\"position: absolute; left: 0; top: 50px; width: 50px; height: 20px; margin: 0\"></p></div>",
    );
    let sources = Named::one("names", Box::new(vec!["ann".to_owned()]));
    document.update_bindings(&sources, &Formatters::new());
    document.paint();
    // The click sees the checkedness its activation set.
    assert_eq!(
        click_with(&mut document, 20.0, 20.0, &sources),
        [
            "click outer div [\"tea\", true]",
            "change set div [\"tea\", true, null]"
        ]
    );
    assert_eq!(
        click_with(&mut document, 20.0, 20.0, &sources),
        [
            "click outer div [\"tea\", false]",
            "change set div [\"tea\", false, null]"
        ]
    );
    assert_eq!(
        click_with(&mut document, 60.0, 20.0, &sources),
        [
            "click outer div [\"on\", true]",
            "change set div [\"on\", true, null]"
        ]
    );
    // A button has a value but no checkedness; a paragraph neither.
    assert_eq!(
        click_with(&mut document, 100.0, 20.0, &sources),
        ["click outer div [\"go\", null]"]
    );
    assert_eq!(
        click_with(&mut document, 10.0, 60.0, &sources),
        [
            "click looped p [\"ann\", null]",
            "click outer div [null, null]"
        ]
    );
    // A source named `value` is hidden in action arguments only.
    let mut document = bound(
        CSS,
        "<p data-on-click=\"show(value)\" style=\"margin: 0; height: 20px\">{{value}}</p>",
    );
    let sources = Named::one("value", Box::new(5));
    document.update_bindings(&sources, &Formatters::new());
    document.paint();
    let body = document.dom().body().unwrap();
    assert_eq!(document.dom().text_content(body), "5");
    assert_eq!(
        click_with(&mut document, 5.0, 5.0, &sources),
        ["click show p [null]"]
    );
}

#[test]
fn disabled_controls_and_labels_of_disabled_controls_change_nothing_and_send_no_actions() {
    let mut document = bound(
        CSS,
        "<div data-on-click=\"clicked\" data-on-input=\"typed\" data-on-change=\"changed\">\
         <input type=\"checkbox\" id=\"c\" disabled style=\"left: 10px; top: 10px\">\
         <input type=\"radio\" name=\"g\" id=\"r\" disabled style=\"left: 50px; top: 10px\">\
         <label id=\"l\" for=\"c\" style=\"left: 10px; top: 50px\">c</label></div>",
    );
    settle(&mut document);
    click(&mut document, 20.0, 20.0);
    click(&mut document, 60.0, 20.0);
    assert!(actions(&mut document).is_empty());
    assert!(checked(&document).is_empty());
    assert_eq!(document.focused(), None);
    // The label's own click still sends its action; its control nothing.
    click(&mut document, 20.0, 60.0);
    assert_eq!(actions(&mut document), ["click clicked div []"]);
    assert!(checked(&document).is_empty());
    // Disabled controls are out of Tab order, so keys do not reach them.
    nav(&mut document, Nav::Next);
    assert_eq!(document.focused(), None);
    activate(&mut document);
    assert!(actions(&mut document).is_empty());
}

/// A random document with checkboxes, radios in two groups and without
/// one, labels by `for` and by wrapping, buttons and disabled controls,
/// each 20 px square in a grid of 40 px cells.
fn random_controls(random: &mut Random) -> String {
    let mut body = String::new();
    let count = 4 + random.below(10);
    for index in 0..count {
        let (x, y) = (10 + (index % 6) * 40, 10 + (index / 6) * 40);
        let place = format!("style=\"left: {x}px; top: {y}px\"");
        let disabled = if random.below(5) == 0 {
            " disabled"
        } else {
            ""
        };
        let checked = if random.below(3) == 0 { " checked" } else { "" };
        let name = ["", " name=\"a\"", " name=\"b\""][random.below(3)];
        body += &match random.below(6) {
            0 | 1 => {
                format!("<input type=\"checkbox\" id=\"e{index}\" {place}{disabled}{checked}>")
            }
            2 | 3 => {
                format!("<input type=\"radio\" id=\"e{index}\" {place}{name}{disabled}{checked}>")
            }
            4 => format!("<button id=\"e{index}\" {place}{disabled}></button>"),
            _ if random.below(2) == 0 => format!(
                "<label id=\"e{index}\" for=\"e{}\" {place}>x</label>",
                random.below(count)
            ),
            _ => format!(
                "<label id=\"e{index}\" {place}>x<input type=\"checkbox\"{disabled}{checked} \
                 style=\"left: 10px; top: 0\"></label>"
            ),
        };
    }
    body
}

const RANDOM_CSS: &str = "body { margin: 0 } input, button { position: absolute; margin: 0; padding: 0; \
    width: 20px; height: 20px } label { position: absolute; display: block; width: 20px; height: 20px } \
    :checked { outline: 2px solid red } :indeterminate { opacity: 0.5 } :disabled { background: gray }";

/// A random input over the controls: presses, releases and clicks at
/// their places, moves and navigation actions.
fn random_input(random: &mut Random) -> Vec<Input> {
    let x = (10 + random.below(6) * 40 + random.below(24)) as f32;
    let y = (10 + random.below(3) * 40 + random.below(22)) as f32;
    let button = Button::Primary;
    let press = Input::PointerDown {
        x,
        y,
        button,
        clicks: 1,
    };
    match random.below(11) {
        0..=4 => vec![press, Input::PointerUp { x, y, button }],
        5 => vec![press],
        6 => vec![Input::PointerUp { x, y, button }],
        7 => vec![Input::PointerMove { x, y }],
        _ => {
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
            vec![Input::Navigate(navs[random.below(navs.len())])]
        }
    }
}

#[test]
fn random_input_on_controls_leaves_values_and_states_equal_to_a_fresh_build_given_the_same_values()
{
    for seed in 0..60 {
        let mut random = Random::new(seed);
        let body = random_controls(&mut random);
        let mut document = new_document(RANDOM_CSS, &body, VIEWPORT);
        document.paint();
        for step in 0..30 {
            for input in random_input(&mut random) {
                handle(&mut document, input);
            }
            if random.below(2) == 0 {
                document.paint();
            }
            // `change` comes right after `input`, at the same control.
            let events = document.take_events();
            for (at, event) in events.iter().enumerate() {
                if event.kind == EventKind::Change {
                    let before = &events[at - 1];
                    assert_eq!(before.kind, EventKind::Input, "seed {seed} step {step}");
                    assert_eq!(before.target, event.target, "seed {seed} step {step}");
                }
            }
        }
        // Without hover, activation and focus, the document equals a
        // fresh one given its values through the API.
        handle(&mut document, Input::Blur);
        handle(&mut document, Input::PointerLeave);
        document.blur();
        document.paint();
        let mut fresh = new_document(RANDOM_CSS, &body, VIEWPORT);
        // The trees are equal, but their node ids are not.
        let dom = document.dom();
        let pairs: Vec<(NodeId, NodeId)> = dom
            .descendants(dom.root())
            .zip(fresh.dom().descendants(fresh.dom().root()))
            .collect();
        for &(node, theirs) in &pairs {
            if dom.control_kind(node) == Some(ControlKind::Checkbox) {
                let indeterminate = dom.indeterminate(node);
                fresh.dom_mut().set_indeterminate(theirs, indeterminate);
            }
        }
        // Unchecking first, so that no check is undone by another.
        for on in [false, true] {
            for &(node, theirs) in &pairs {
                if dom.checked(node) == on {
                    fresh.dom_mut().set_checked(theirs, on);
                }
            }
        }
        fresh.paint();
        let fresh_dom = fresh.dom();
        for &(node, theirs) in &pairs {
            assert_eq!(
                dom.state(node),
                fresh_dom.state(theirs),
                "seed {seed} {node:?}"
            );
            assert_eq!(dom.checked(node), fresh_dom.checked(theirs), "seed {seed}");
            assert_eq!(dom.value(node), fresh_dom.value(theirs), "seed {seed}");
            assert_eq!(document.style(node), fresh.style(theirs), "seed {seed}");
        }
        assert_eq!(
            dump::display_list(&document),
            dump::display_list(&fresh),
            "seed {seed}"
        );
    }
}
