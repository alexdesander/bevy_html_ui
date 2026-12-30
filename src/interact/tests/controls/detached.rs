//! Presses and activations on controls that leave the tree, also if they are put
//! back.

use super::*;
use crate::limits::MAX_NODES;

/// The activation of a control that leaves the document ends for it, as a
/// detached element loses `:active` in Chromium: put back before the
/// release, it is not active.
#[test]
fn a_control_removed_while_activated_is_not_active_when_it_comes_back() {
    let mut document = controls();
    let c1 = id(&document, "c1");
    document.focus(c1);
    settle(&mut document);
    nav(&mut document, Nav::ActivatePress);
    assert!(document.dom().state(c1).contains(ElementState::ACTIVE));
    let holder = document.dom_mut().create_element("div").unwrap();
    document.dom_mut().append_child(holder, c1).unwrap();
    settle(&mut document);
    let body = document.dom().body().unwrap();
    document.dom_mut().append_child(body, c1).unwrap();
    settle(&mut document);
    assert_eq!(document.focused(), None);
    assert!(!document.dom().state(c1).contains(ElementState::ACTIVE));
}

/// As with an update between (recorded: no click after the removal): a
/// control activated by a navigation action that leaves the document
/// before the release, with no update between, is not clicked by it.
#[test]
fn a_control_removed_while_activated_is_not_clicked_by_a_release_before_an_update() {
    let mut document = controls();
    let c1 = id(&document, "c1");
    document.focus(c1);
    settle(&mut document);
    nav(&mut document, Nav::ActivatePress);
    let holder = document.dom_mut().create_element("div").unwrap();
    document.dom_mut().append_child(holder, c1).unwrap();
    nav(&mut document, Nav::ActivateRelease);
    settle(&mut document);
    assert!(!document.dom().checked(c1));
    assert!(!document.dom().state(c1).contains(ElementState::ACTIVE));
}

/// A checkbox pressed by the pointer or activated by a navigation action,
/// then moved out of the document and back with no update between, is not
/// clicked by the release; one moved out and back before its press, with
/// no update between either, is.
#[test]
fn a_release_clicks_only_a_control_that_stayed_in_the_tree_since_its_press() {
    for pointer in [false, true] {
        for before in [false, true] {
            let at = format!("pointer {pointer}, moved before the press {before}");
            let mut document = controls();
            let c1 = id(&document, "c1");
            document.focus(c1);
            settle(&mut document);
            let out_and_back = |document: &mut Document| {
                let dom = document.dom_mut();
                let body = dom.parent(c1).unwrap();
                let holder = dom.create_element("div").unwrap();
                dom.append_child(holder, c1).unwrap();
                dom.append_child(body, c1).unwrap();
            };
            if before {
                out_and_back(&mut document);
            }
            if pointer {
                down(&mut document, 20.0, 60.0, 1);
            } else {
                nav(&mut document, Nav::ActivatePress);
            }
            if !before {
                out_and_back(&mut document);
            }
            if pointer {
                up(&mut document, 20.0, 60.0);
            } else {
                nav(&mut document, Nav::ActivateRelease);
            }
            let clicked = log(&mut document).contains(&"click #c1".to_owned());
            assert_eq!(clicked, before, "{at}");
            assert_eq!(document.dom().checked(c1), before, "{at}");
            settle(&mut document);
            assert!(with(&document, ElementState::ACTIVE).is_empty(), "{at}");
        }
    }
}

/// A control of every kind pressed by the pointer (dragged for a range),
/// activated by a navigation action or held by Space, moved out of the
/// document and back (with an update between or not), then released and
/// given more input, leaves nothing active, its picture equal to a whole
/// build and the document equal to a fresh build given its values; it is
/// not active once back.
#[test]
fn a_control_moved_out_and_back_while_pressed_or_activated_ends_like_a_fresh_build() {
    use Key;
    for kind in KINDS {
        for how in ["pressed", "activated", "space"] {
            for update in [false, true] {
                let at = format!("{kind} while {how}, update {update}");
                let a = format!("<input id=a type={kind} value=-3 placeholder=p>");
                let b = "<input id=b type=checkbox style=\"top: 50px\">";
                let mut document = new_document(KIND_CSS, &format!("{a}{b}"), VIEWPORT);
                document.paint();
                let node = id(&document, "a");
                match how {
                    "pressed" => {
                        down(&mut document, 30.0, 20.0, 1);
                        move_to(&mut document, 90.0, 20.0);
                    }
                    "activated" => {
                        document.focus(node);
                        settle(&mut document);
                        nav(&mut document, Nav::ActivatePress);
                    }
                    _ => {
                        document.focus(node);
                        settle(&mut document);
                        handle(&mut document, kind_key(Key::Space, true, false));
                    }
                }
                document.paint();
                let holder = document.dom_mut().create_element("div").unwrap();
                document.dom_mut().append_child(holder, node).unwrap();
                if update {
                    document.paint();
                }
                let body = document.dom().body().unwrap();
                document.dom_mut().append_child(body, node).unwrap();
                document.paint();
                // Recorded: a detached element loses `:active`.
                assert!(
                    !document.dom().state(node).contains(ElementState::ACTIVE),
                    "{at}"
                );
                move_to(&mut document, 110.0, 20.0);
                match how {
                    "pressed" => up(&mut document, 110.0, 20.0),
                    "activated" => nav(&mut document, Nav::ActivateRelease),
                    _ => {
                        handle(&mut document, kind_key(Key::Space, false, false));
                    }
                }
                document.paint();
                handle(&mut document, Input::Text("q".into()));
                handle(&mut document, kind_key(Key::ArrowLeft, true, false));
                document.paint();
                assert_eq!(
                    with(&document, ElementState::ACTIVE),
                    Vec::<String>::new(),
                    "{at}"
                );
                let whole = document.whole_display_list();
                let list = document.display_list();
                assert!(list.same_content(&whole) && list.text == whole.text, "{at}");
                handle(&mut document, Input::PointerLeave);
                document.paint();
                assert_kind_fresh(&document, &format!("{b}{a}"), &at);
            }
        }
    }
}

/// As the recorded removal: an element held by Space loses `:active` when an ancestor of
/// it leaves the document, and keeps it when another element does.
#[test]
fn an_activated_control_loses_active_with_an_ancestor_moved_out_and_back_but_not_with_another_element()
 {
    let body = "<div id=d><input id=a type=checkbox></div><span id=s></span><p id=p></p>";
    for (moved, active) in [("d", false), ("s", true), ("p", true)] {
        let mut document = new_document(KIND_CSS, body, VIEWPORT);
        document.paint();
        let a = id(&document, "a");
        document.focus(a);
        settle(&mut document);
        nav(&mut document, Nav::ActivatePress);
        document.paint();
        let node = id(&document, moved);
        let holder = document.dom_mut().create_element("div").unwrap();
        document.dom_mut().append_child(holder, node).unwrap();
        let body = document.dom().body().unwrap();
        document.dom_mut().append_child(body, node).unwrap();
        document.paint();
        assert_eq!(
            document.dom().state(a).contains(ElementState::ACTIVE),
            active,
            "{moved}"
        );
    }
}

/// More moves than the DOM lists before a press, with no update between,
/// do not let a later move of the pressed checkbox out and back go unseen:
/// the release clicks nothing.
#[test]
fn a_control_moved_out_and_back_after_a_press_is_not_clicked_even_when_earlier_moves_overflowed_the_list()
 {
    for pointer in [false, true] {
        let mut document = controls();
        let c1 = id(&document, "c1");
        let c2 = id(&document, "c2");
        document.focus(c1);
        settle(&mut document);
        let out_and_back = |document: &mut Document, node: NodeId| {
            let dom = document.dom_mut();
            let body = dom.parent(node).unwrap();
            let holder = dom.create_element("div").unwrap();
            dom.append_child(holder, node).unwrap();
            dom.append_child(body, node).unwrap();
            dom.remove(holder);
        };
        for _ in 0..MAX_NODES / 2 + 1 {
            out_and_back(&mut document, c2);
        }
        assert!(document.dom().unlisted());
        if pointer {
            down(&mut document, 20.0, 60.0, 1);
        } else {
            nav(&mut document, Nav::ActivatePress);
        }
        out_and_back(&mut document, c1);
        if pointer {
            up(&mut document, 20.0, 60.0);
        } else {
            nav(&mut document, Nav::ActivateRelease);
        }
        assert!(
            !log(&mut document).contains(&"click #c1".to_owned()),
            "pointer {pointer}"
        );
        assert!(!document.dom().checked(c1), "pointer {pointer}");
    }
}

/// While the DOM's moves are unlisted, a press and release with no move
/// between them still click.
#[test]
fn a_press_after_moves_overflowed_the_list_clicks_when_nothing_moves_before_the_release() {
    for pointer in [false, true] {
        let mut document = controls();
        let c1 = id(&document, "c1");
        let c2 = id(&document, "c2");
        document.focus(c1);
        settle(&mut document);
        for _ in 0..MAX_NODES / 2 + 1 {
            let dom = document.dom_mut();
            let body = dom.parent(c2).unwrap();
            let holder = dom.create_element("div").unwrap();
            dom.append_child(holder, c2).unwrap();
            dom.append_child(body, c2).unwrap();
            dom.remove(holder);
        }
        assert!(document.dom().unlisted());
        if pointer {
            down(&mut document, 20.0, 60.0, 1);
            up(&mut document, 20.0, 60.0);
        } else {
            nav(&mut document, Nav::ActivatePress);
            nav(&mut document, Nav::ActivateRelease);
        }
        assert!(
            log(&mut document).contains(&"click #c1".to_owned()),
            "pointer {pointer}"
        );
        assert!(document.dom().checked(c1), "pointer {pointer}");
    }
}
