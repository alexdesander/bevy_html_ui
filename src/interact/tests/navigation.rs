//! Tab order, the default key bindings, activation and cancel.

use super::*;

const TAB_CSS: &str = "body { margin: 0 } div, a, button { display: block; width: 50px; height: 20px; margin: 2px } \
    .gone { display: none } .hidden { visibility: hidden }";

const TAB_BODY: &str = "<div id=\"z1\" tabindex=\"0\"></div><button id=\"b1\"></button>\
    <div id=\"p2\" tabindex=\"2\"></div><div id=\"n\" tabindex=\"-1\"></div><a id=\"l\" href=\"#x\"></a>\
    <div id=\"p1\" tabindex=\"1\"></div><button id=\"g\" class=\"gone\"></button>\
    <div id=\"h\" class=\"hidden\" tabindex=\"0\"></div><div class=\"gone\"><div id=\"gc\" tabindex=\"0\"></div></div>\
    <a id=\"nohref\"></a><div id=\"bad\" tabindex=\"x\"></div><div id=\"w\" tabindex=\" +3x\"></div>\
    <div id=\"p1b\" tabindex=\"1\"></div><div id=\"z2\" tabindex=\"0\"></div><button id=\"d\"></button>";

fn tab_document() -> Document {
    let mut document = new_document(TAB_CSS, TAB_BODY, VIEWPORT);
    let disabled = id(&document, "d");
    document
        .dom_mut()
        .set_attribute(disabled, "disabled", "")
        .unwrap();
    document.paint();
    document
}

#[test]
fn tab_order_takes_positive_tabindex_first_then_tree_order_skipping_what_cannot_focus_and_wraps() {
    let mut document = tab_document();
    let mut seen = Vec::new();
    for _ in 0..9 {
        nav(&mut document, Nav::Next);
        seen.push(focused(&document));
    }
    assert_eq!(
        seen,
        ["#p1", "#p1b", "#p2", "#w", "#z1", "#b1", "#l", "#z2", "#p1"]
    );
    nav(&mut document, Nav::Previous);
    assert_eq!(focused(&document), "#z2");
    nav(&mut document, Nav::Previous);
    assert_eq!(focused(&document), "#l");
    // An element out of Tab order moves on from its place in tree order.
    let negative = id(&document, "n");
    assert!(document.focus(negative));
    nav(&mut document, Nav::Next);
    assert_eq!(focused(&document), "#l");
    for gone in ["g", "h", "gc", "nohref", "bad", "d"] {
        let node = id(&document, gone);
        assert!(!document.is_focusable(node), "{gone}");
        assert!(!document.focus(node), "{gone}");
    }
    // Previous with nothing focused takes the last.
    let mut document = tab_document();
    nav(&mut document, Nav::Previous);
    assert_eq!(focused(&document), "#z2");
}

#[test]
fn the_default_bindings_map_tab_arrows_enter_space_and_escape() {
    let press = |name: Key| nav_for_key(&key_input(name, true));
    let release = |name: Key| nav_for_key(&key_input(name, false));
    assert_eq!(press(Key::Tab), Some(Nav::Next));
    let mut back = key_input(Key::Tab, true);
    back.modifiers.shift = true;
    assert_eq!(nav_for_key(&back), Some(Nav::Previous));
    assert_eq!(press(Key::ArrowUp), Some(Nav::Up));
    assert_eq!(press(Key::ArrowDown), Some(Nav::Down));
    assert_eq!(press(Key::ArrowLeft), Some(Nav::Left));
    assert_eq!(press(Key::ArrowRight), Some(Nav::Right));
    for activate in [Key::Enter, Key::Space] {
        assert_eq!(press(activate.clone()), Some(Nav::ActivatePress));
        assert_eq!(release(activate.clone()), Some(Nav::ActivateRelease));
        let mut repeat = key_input(activate, true);
        repeat.repeat = true;
        assert_eq!(nav_for_key(&repeat), None);
    }
    assert_eq!(press(Key::Escape), Some(Nav::Cancel));
    assert_eq!(release(Key::Escape), None);
    assert_eq!(release(Key::Tab), None);
    assert_eq!(press(Key::Character("a".into())), None);
    let mut control = key_input(Key::Tab, true);
    control.modifiers.ctrl = true;
    assert_eq!(nav_for_key(&control), None);
}

#[test]
fn activation_sets_active_and_clicks_any_focused_element_and_cancel_bubbles_with_actions() {
    let mut document = bound(
        FOCUS_CSS,
        "<div id=\"m\" tabindex=\"0\" data-on-click=\"pick(1)\" data-on-cancel=\"back\">\
         <div id=\"i\" tabindex=\"0\" data-on-cancel=\"inner\"></div></div>",
    );
    flush(&mut document);
    document.paint();
    let i = id(&document, "i");
    assert!(document.focus(i));
    flush(&mut document);
    log(&mut document);
    nav(&mut document, Nav::ActivatePress);
    assert_eq!(with(&document, ElementState::ACTIVE), ["#i"]);
    assert!(log(&mut document).is_empty());
    nav(&mut document, Nav::ActivateRelease);
    assert!(with(&document, ElementState::ACTIVE).is_empty());
    assert_eq!(log(&mut document), ["click #i"]);
    assert_eq!(actions(&mut document), ["click pick #m [1]"]);
    // A release without a press clicks nothing.
    nav(&mut document, Nav::ActivateRelease);
    assert!(log(&mut document).is_empty());
    nav(&mut document, Nav::Cancel);
    assert_eq!(log(&mut document), ["cancel #i"]);
    assert_eq!(
        actions(&mut document),
        ["cancel inner #i []", "cancel back #m []"]
    );
    document.blur();
    flush(&mut document);
    log(&mut document);
    nav(&mut document, Nav::Cancel);
    assert_eq!(log(&mut document), ["cancel body"]);
    // Activation with nothing focused does nothing.
    nav(&mut document, Nav::ActivatePress);
    assert!(with(&document, ElementState::ACTIVE).is_empty());
}

#[test]
fn a_pointer_press_during_an_activation_takes_active_to_its_own_chain() {
    let mut document = focus_document();
    assert!(document.focus(id(&document, "b")));
    nav(&mut document, Nav::ActivatePress);
    assert_eq!(with(&document, ElementState::ACTIVE), ["#b"]);
    down(&mut document, 10.0, 50.0, 1);
    assert_eq!(
        with(&document, ElementState::ACTIVE),
        ["html", "body", "#p"]
    );
    up(&mut document, 10.0, 50.0);
    assert!(with(&document, ElementState::ACTIVE).is_empty());
    log(&mut document);
    // The release ended the activation too.
    nav(&mut document, Nav::ActivateRelease);
    assert!(with(&document, ElementState::ACTIVE).is_empty());
    assert!(!log(&mut document).contains(&"click #b".to_owned()));
}

#[test]
fn an_activation_during_a_pointer_press_leaves_active_on_the_pressed_chain_and_still_clicks() {
    let mut document = focus_document();
    // The press on the text clears focus; Rust focuses the button after.
    down(&mut document, 10.0, 50.0, 1);
    assert!(document.focus(id(&document, "b")));
    flush(&mut document);
    log(&mut document);
    nav(&mut document, Nav::ActivatePress);
    assert_eq!(
        with(&document, ElementState::ACTIVE),
        ["html", "body", "#p"]
    );
    nav(&mut document, Nav::ActivateRelease);
    assert_eq!(log(&mut document), ["click #b"]);
    assert_eq!(
        with(&document, ElementState::ACTIVE),
        ["html", "body", "#p"],
        "the pointer still holds"
    );
    up(&mut document, 10.0, 50.0);
    assert!(with(&document, ElementState::ACTIVE).is_empty());
    assert_eq!(log(&mut document), ["pointerup #p", "click #p"]);
}

#[test]
fn a_secondary_press_during_an_activation_holds_active_until_its_own_release() {
    let mut document = focus_document();
    assert!(document.focus(id(&document, "b")));
    nav(&mut document, Nav::ActivatePress);
    // The secondary press takes `:active`, and its focus change ends the
    // activation's click.
    let (x, y, button) = (10.0, 50.0, Button::Secondary);
    handle(
        &mut document,
        Input::PointerDown {
            x,
            y,
            button,
            clicks: 1,
        },
    );
    assert_eq!(
        with(&document, ElementState::ACTIVE),
        ["html", "body", "#p"]
    );
    log(&mut document);
    nav(&mut document, Nav::ActivateRelease);
    assert_eq!(
        with(&document, ElementState::ACTIVE),
        ["html", "body", "#p"]
    );
    assert!(log(&mut document).is_empty());
    // A primary press now leaves `:active` with the secondary one.
    down(&mut document, 10.0, 30.0, 1);
    assert_eq!(
        with(&document, ElementState::ACTIVE),
        ["html", "body", "#p"]
    );
    handle(&mut document, Input::PointerUp { x, y, button });
    assert!(with(&document, ElementState::ACTIVE).is_empty());
}

#[test]
fn an_activation_whose_focus_moves_away_clicks_nothing_and_a_repeated_press_clicks_once() {
    let mut document = focus_document();
    assert!(document.focus(id(&document, "f")));
    nav(&mut document, Nav::ActivatePress);
    nav(&mut document, Nav::Next);
    assert_eq!(focused(&document), "#b");
    nav(&mut document, Nav::ActivateRelease);
    assert!(with(&document, ElementState::ACTIVE).is_empty());
    assert!(
        !log(&mut document)
            .iter()
            .any(|event| event.starts_with("click"))
    );
    // A held key repeats the press.
    nav(&mut document, Nav::ActivatePress);
    nav(&mut document, Nav::ActivatePress);
    assert_eq!(with(&document, ElementState::ACTIVE), ["#b"]);
    nav(&mut document, Nav::ActivateRelease);
    nav(&mut document, Nav::ActivateRelease);
    assert_eq!(log(&mut document), ["click #b"]);
    // A blur of the window ends an activation without a click.
    nav(&mut document, Nav::ActivatePress);
    handle(&mut document, Input::Blur);
    assert!(with(&document, ElementState::ACTIVE).is_empty());
    nav(&mut document, Nav::ActivateRelease);
    assert!(log(&mut document).is_empty());
}
