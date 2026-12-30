//! Controls whose `type` changes under input.

use super::*;
use crate::ControlKind;

/// HTML lets script change an input's `type` at any time: for every pair
/// of kinds, a change while the control is focused with an edit and a
/// selection, pressed by the pointer (dragged for a range), activated by
/// a navigation action or held by Space, followed by the release and more
/// input, leaves nothing active, sends `change` only after `input` at a
/// checkbox or radio, keeps the picture equal to a whole build and the
/// document equal to a fresh build of the new kind given its values.
#[test]
fn a_type_change_between_any_two_kinds_while_focused_pressed_or_activated_ends_like_a_fresh_build()
{
    use Key;
    for from in KINDS {
        for to in KINDS {
            for how in ["focused", "pressed", "activated", "space"] {
                let at = format!("{from} to {to} while {how}");
                let body = |kind: &str| {
                    format!(
                        "<input id=a type={kind} value=-3 placeholder=p>\
                         <input id=b type=checkbox style=\"top: 50px\">"
                    )
                };
                let mut document = new_document(KIND_CSS, &body(from), VIEWPORT);
                document.paint();
                let a = id(&document, "a");
                let mut clipboard = MemoryClipboard::default();
                let mut send = |document: &mut Document, input: Input| {
                    handle_with(document, input, &mut clipboard);
                };
                match how {
                    "focused" => {
                        click(&mut document, 30.0, 20.0);
                        send(&mut document, Input::Text("xy".into()));
                        send(&mut document, kind_key(Key::Home, true, false));
                        send(&mut document, kind_key(Key::ArrowRight, true, false));
                        let shift = Input::Key(KeyInput {
                            key: Key::ArrowRight,
                            code: "".into(),
                            pressed: true,
                            repeat: false,
                            modifiers: Modifiers {
                                shift: true,
                                ..Modifiers::default()
                            },
                        });
                        send(&mut document, shift);
                    }
                    "pressed" => {
                        down(&mut document, 30.0, 20.0, 1);
                        move_to(&mut document, 90.0, 20.0);
                    }
                    "activated" => {
                        document.focus(a);
                        settle(&mut document);
                        nav(&mut document, Nav::ActivatePress);
                    }
                    _ => {
                        document.focus(a);
                        settle(&mut document);
                        send(&mut document, kind_key(Key::Space, true, false));
                    }
                }
                document.paint();
                document.dom_mut().set_attribute(a, "type", to).unwrap();
                document.paint();
                document.take_events();
                move_to(&mut document, 110.0, 20.0);
                match how {
                    "pressed" => up(&mut document, 110.0, 20.0),
                    "activated" => nav(&mut document, Nav::ActivateRelease),
                    "space" => send(&mut document, kind_key(Key::Space, false, false)),
                    _ => {}
                }
                document.paint();
                send(&mut document, Input::Text("q".into()));
                send(&mut document, kind_key(Key::ArrowLeft, true, false));
                send(
                    &mut document,
                    kind_key(Key::Character("z".into()), true, true),
                );
                send(
                    &mut document,
                    kind_key(Key::Character("x".into()), true, true),
                );
                send(
                    &mut document,
                    kind_key(Key::Character("v".into()), true, true),
                );
                document.paint();
                let events = document.take_events();
                let dom = document.dom();
                for (index, event) in events.iter().enumerate() {
                    if event.kind == EventKind::Change
                        && matches!(
                            dom.control_kind(event.target),
                            Some(ControlKind::Checkbox | ControlKind::Radio)
                        )
                    {
                        let before = &events[index - 1];
                        assert!(
                            before.kind == EventKind::Input && before.target == event.target,
                            "{at}: {events:?}"
                        );
                    }
                }
                assert_eq!(
                    with(&document, ElementState::ACTIVE),
                    Vec::<String>::new(),
                    "{at}"
                );
                let whole = document.whole_display_list();
                let list = document.display_list();
                assert!(list.same_content(&whole) && list.text == whole.text, "{at}");
                // Hover is not set through the Rust API.
                handle(&mut document, Input::PointerLeave);
                document.paint();
                assert_kind_fresh(&document, &body(to), &at);
            }
        }
    }
}
