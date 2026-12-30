//! A composition that is cut off, and the late commits that follow.

use super::{
    super::support::*, CSS, FIELDS, ImeArea, active, caret, commit, compose, ends, fields, inputs,
    interrupt_unfocused, owner, preedit, press,
};
use crate::{UiDocument, UiDocumentReady, UiKeyFocus, UiSources, test_support::LayOut};
use bevy::{
    app::{App, Update},
    input::{
        ButtonState,
        keyboard::{Key, KeyCode},
    },
    window::Ime,
};
use bevy_ecs::prelude::*;
use bevy_reflect::Reflect;
use glam::Vec2;

/// Builds the document of `entity` from its source, which counts as drawn.
fn build_shown(app: &mut App, entity: Entity) {
    rebuild(app, entity);
    instance_mut(app, entity).mark_shown();
}

#[test]
fn an_interruption_resets_input_and_discards_the_remaining_messages() {
    let (mut app, entity) = fields();
    let old = active(&app);
    let window = Entity::PLACEHOLDER;
    send(&mut app, Ime::Disabled { window });
    preedit(&mut app, "open", None);
    send(&mut app, Ime::Disabled { window });
    commit(&mut app, "late");
    frame(&mut app);
    assert_eq!(value(&app, entity, "a").as_deref(), Some("open"));
    assert_eq!(active(&app), None);
    frame(&mut app);
    assert!(active(&app).is_some());
    assert_ne!(active(&app), old);
    window_focus(&mut app, false);
    frames(&mut app, 2);
    assert_eq!(active(&app), None);
}

#[test]
fn an_interruption_by_the_game_or_a_press_keeps_the_value_and_drops_queued_and_late_commits() {
    // What interrupts, the value after it, whether the field still gets the text,
    // and whether the input goes on again.
    for (cause, left, owned, on) in [
        ("press", Some("ab"), true, true),
        ("set_value", Some("set"), true, true),
        ("equal", Some("ab"), true, true),
        ("selection", Some("ab"), true, true),
        ("readonly", Some("ab"), false, false),
        ("readonly and back", Some("ab"), true, true),
        ("disabled", Some("ab"), false, false),
        ("type", Some("ab"), true, false),
        ("type and back", Some("ab"), true, true),
        ("remove", None, false, false),
        ("ancestor", None, false, false),
        ("replace", Some(""), true, true),
    ] {
        let (mut app, entity) = fields();
        let mut node = element(&app, entity, "a");
        let parent = element(&app, entity, "p");
        let old = compose(&mut app);
        if cause == "press" {
            button(&mut app, 4., 16., ButtonState::Pressed);
            button(&mut app, 4., 16., ButtonState::Released);
        } else {
            let mut instance = instance_mut(&mut app, entity);
            let dom = instance.dom_mut();
            match cause {
                "set_value" => assert!(dom.set_value(node, "set")),
                "equal" => assert!(dom.set_value(node, "ab")),
                "selection" => assert!(instance.set_selection_range(node, 2, 2)),
                "readonly and back" => {
                    dom.set_attribute(node, "readonly", "").unwrap();
                    dom.remove_attribute(node, "readonly").unwrap();
                }
                "type" => dom.set_attribute(node, "type", "password").unwrap(),
                "type and back" => {
                    dom.set_attribute(node, "type", "password").unwrap();
                    dom.set_attribute(node, "type", "text").unwrap();
                }
                "remove" => dom.remove(node),
                "ancestor" => dom.remove(parent),
                "replace" => {
                    dom.remove(node);
                    let new = dom.create_element("input").unwrap();
                    // It takes the freed slot, so only the generation of the id differs.
                    assert_eq!(new.index(), node.index());
                    dom.append_child(parent, new).unwrap();
                    instance.paint();
                    assert!(instance.focus(new));
                    node = new;
                }
                attribute => dom.set_attribute(node, attribute, "").unwrap(),
            }
        }
        commit(&mut app, "late");
        let now = |app: &App| {
            let live = instance(app, entity);
            live.dom().value(node).map(|value| value.to_string())
        };
        frame(&mut app);
        assert_eq!(active(&app), None, "{cause}");
        assert_eq!(now(&app).as_deref(), left, "{cause}");
        // A commit does not say for which input it is. While the input is off, the
        // UI drops it.
        commit(&mut app, "later");
        frame(&mut app);
        assert_eq!(owner(&app).is_some(), owned, "{cause}");
        assert_eq!(active(&app).is_some(), on, "{cause}");
        assert_ne!(active(&app), Some(old), "{cause}");
        // The input goes off for one frame only.
        let new = active(&app);
        assert_eq!(inputs(&mut app, 3), [new; 3], "{cause}");
        assert_eq!(now(&app).as_deref(), left, "{cause}");
        assert!(ends(&mut app) <= 1, "{cause}");
        if on {
            commit(&mut app, "ok");
            frame(&mut app);
            let expected = match cause {
                // The press put the caret at the start.
                "press" => "okab".into(),
                _ => format!("{}ok", left.unwrap()),
            };
            assert_eq!(now(&app), Some(expected), "{cause}");
            assert_eq!(active(&app), new, "{cause}");
        }
    }
}

#[test]
fn a_different_bound_value_switches_the_input_once_and_drops_a_late_commit() {
    #[derive(Resource, Reflect)]
    struct Player {
        name: String,
    }
    /// The name the game writes in the next `Update`.
    #[derive(Resource)]
    struct Rename(Option<&'static str>);

    for committed in [false, true] {
        let mut app = app(true);
        app.add_message::<UiDocumentReady>()
            .insert_resource(Player {
                name: String::new(),
            })
            .insert_resource(Rename(None))
            .add_systems(
                Update,
                |mut rename: ResMut<Rename>, mut player: ResMut<Player>| {
                    if let Some(name) = rename.0.take() {
                        player.name = name.into();
                    }
                },
            );
        let source = add_source(
            &mut app,
            "ime.html",
            "<!DOCTYPE html><html><head></head><body>\
             <input id=a autofocus data-value='player.name'></body></html>",
        );
        let sources = UiSources::new().resource::<Player>("player");
        let entity = app
            .world_mut()
            .spawn((UiDocument::new(source), sources))
            .id();
        build_shown(&mut app, entity);
        window_focus(&mut app, true);
        frame(&mut app);
        let old = compose(&mut app);
        assert_eq!(app.world().resource::<Player>().name, "ab");
        // The binding reads back what the field wrote, which leaves the composition open.
        assert_eq!(inputs(&mut app, 2), [Some(old); 2]);
        if committed {
            commit(&mut app, "か");
        }
        app.world_mut().resource_mut::<Rename>().0 = Some("set");
        frame(&mut app);
        assert_eq!(value(&app, entity, "a").as_deref(), Some("set"));
        commit(&mut app, "x");
        let ids = if committed {
            // No composition was open, so the input stays on.
            assert_eq!(active(&app), Some(old));
            inputs(&mut app, 3)
        } else {
            assert_eq!(active(&app), None);
            let ids = inputs(&mut app, 3);
            assert!(ids[0].is_some_and(|id| id != old), "{ids:?}");
            assert_eq!(value(&app, entity, "a").as_deref(), Some("set"));
            commit(&mut app, "x");
            frame(&mut app);
            ids
        };
        assert_eq!(ids, [ids[0]; 3]);
        let name = &app.world().resource::<Player>().name;
        assert_eq!(value(&app, entity, "a").as_ref(), Some(name));
        assert_eq!(name.matches('x').count(), 1, "{name}");
        assert_eq!(name.len(), 4, "{name}");
    }
}

#[test]
fn a_click_tab_or_refocus_disowns_even_a_commit_already_in_the_queue() {
    for cause in ["click", "tab", "refocus"] {
        let (mut app, entity) = fields();
        let old = active(&app).unwrap();
        let target = match cause {
            "click" => {
                button(&mut app, 12., 48., ButtonState::Pressed);
                button(&mut app, 12., 48., ButtonState::Released);
                "b"
            }
            "tab" => {
                press(&mut app, KeyCode::Tab, Key::Tab);
                "b"
            }
            _ => {
                let node = element(&app, entity, "a");
                let mut instance = instance_mut(&mut app, entity);
                instance.blur();
                assert!(instance.focus(node));
                "a"
            }
        };
        commit(&mut app, "late");
        frame(&mut app);
        assert_eq!(
            focused(&app, entity),
            Some(element(&app, entity, target)),
            "{cause}"
        );
        assert_eq!(active(&app), None);
        frame(&mut app);
        assert_ne!(active(&app).unwrap(), old);
        commit(&mut app, "ok");
        frame(&mut app);
        assert_eq!(
            value(&app, entity, target).as_deref(),
            Some("ok"),
            "{cause}"
        );
    }
}

#[test]
fn matching_nodes_in_different_documents_are_different_inputs() {
    let (mut app, first) = fields();
    let second = spawn(&mut app, 1, CSS, FIELDS);
    frame(&mut app);
    let id = active(&app).unwrap();
    app.world_mut().resource_mut::<UiKeyFocus>().set(second);
    commit(&mut app, "late");
    frame(&mut app);
    assert_eq!(active(&app), None);
    frame(&mut app);
    assert_ne!(active(&app).unwrap(), id);
    commit(&mut app, "now");
    frame(&mut app);
    assert_eq!(value(&app, first, "a").as_deref(), Some(""));
    assert_eq!(value(&app, second, "a").as_deref(), Some("now"));
}

#[test]
fn key_focus_that_moves_from_a_panel_to_the_screen_commits_there_and_drops_the_queued_commit() {
    for by_click in [false, true] {
        let mut app = app(true);
        let world = panel(&mut app, CSS, FIELDS);
        window_focus(&mut app, true);
        frame(&mut app);
        assert_eq!(key_focus(&app), Some(world));
        let screen = spawn(&mut app, 0, CSS, "<input id=a>");
        frame(&mut app);
        let old = compose(&mut app);
        if by_click {
            button(&mut app, 4., 16., ButtonState::Pressed);
            button(&mut app, 4., 16., ButtonState::Released);
            commit(&mut app, "late");
            frame(&mut app);
        } else {
            let node = element(&app, screen, "a");
            let mut instance = instance_mut(&mut app, screen);
            assert!(instance.focus(node));
            app.world_mut().resource_mut::<UiKeyFocus>().set(screen);
            commit(&mut app, "late");
            frame(&mut app);
        }
        assert_eq!(key_focus(&app), Some(screen));
        assert_eq!(active(&app), None);
        frame(&mut app);
        assert_eq!(ends(&mut app), 1);
        let new = active(&app).unwrap();
        assert_ne!(new, old);
        commit(&mut app, "ok");
        frame(&mut app);
        assert_eq!(active(&app), Some(new));
        assert_eq!(
            caret(&app),
            ImeArea {
                position: Vec2::new(32., 8.),
                size: Vec2::new(1., 16.),
            }
        );
        assert_eq!(value(&app, world, "a").as_deref(), Some("ab"));
        assert_eq!(value(&app, screen, "a").as_deref(), Some("ok"));
    }
}

#[test]
fn a_document_let_go_while_composing_enables_input_once_when_its_field_is_focused_again() {
    for hide in [true, false] {
        let (mut app, entity) = fields();
        let node = element(&app, entity, "a");
        let old = compose(&mut app);
        let show = |app: &mut App, visible| {
            let mut document = document_mut(app, entity);
            document.visible = visible;
        };
        commit(&mut app, "late");
        if hide {
            show(&mut app, false);
        } else {
            app.world_mut().resource_mut::<UiKeyFocus>().clear();
        }
        frame(&mut app);
        assert_eq!(owner(&app), None, "hide: {hide}");
        assert_eq!(active(&app), None, "hide: {hide}");
        frames(&mut app, 2);
        assert_eq!(value(&app, entity, "a").as_deref(), Some("ab"));
        assert_eq!(focused(&app, entity), None);
        show(&mut app, true);
        frame(&mut app);
        let mut instance = instance_mut(&mut app, entity);
        assert!(instance.focus(node));
        frame(&mut app);
        let new = active(&app).unwrap();
        assert_ne!(new, old);
        frame(&mut app);
        assert_eq!(active(&app), Some(new), "hide: {hide}");
    }
}

/// `Update` runs after the input of the frame, so the composition ends a frame
/// later.
#[test]
fn a_document_let_go_in_update_while_composing_enables_input_once_when_focused_again() {
    /// The document to let go in the next `Update`, and whether to hide it or
    /// to take the keys from it.
    #[derive(Resource)]
    struct Go(Option<(Entity, bool)>);

    for hide in [true, false] {
        let (mut app, entity) = fields();
        app.insert_resource(Go(None)).add_systems(
            Update,
            |mut go: ResMut<Go>,
             mut documents: Query<&mut UiDocument>,
             mut key: ResMut<UiKeyFocus>| {
                match go.0.take() {
                    Some((entity, true)) => documents.get_mut(entity).unwrap().visible = false,
                    Some((_, false)) => key.clear(),
                    None => {}
                }
            },
        );
        let node = element(&app, entity, "a");
        compose(&mut app);
        app.world_mut().resource_mut::<Go>().0 = Some((entity, hide));
        frame(&mut app);
        assert_eq!(owner(&app), None, "hide: {hide}");
        assert_eq!(active(&app), None, "hide: {hide}");
        commit(&mut app, "late");
        frames(&mut app, 2);
        assert_eq!(value(&app, entity, "a").as_deref(), Some("ab"));
        assert_eq!(ends(&mut app), 1);
        let mut document = document_mut(&mut app, entity);
        document.visible = true;
        frame(&mut app);
        let mut instance = instance_mut(&mut app, entity);
        assert!(instance.focus(node));
        frame(&mut app);
        assert!(active(&app).is_some());
        preedit(&mut app, "c", Some((1, 1)));
        frame(&mut app);
        commit(&mut app, "d");
        frame(&mut app);
        assert_eq!(value(&app, entity, "a").as_deref(), Some("abd"));
    }
}

#[test]
fn a_rebuilt_or_respawned_document_gets_no_commit_of_the_old_tree() {
    for rebuild in [true, false] {
        let mut app = app(true);
        let [first, second] = [(); 2].map(|()| {
            let html =
                "<!DOCTYPE html><html><head></head><body><input id=a autofocus></body></html>";
            add_source(&mut app, "test.html", html)
        });
        let mut entity = app.world_mut().spawn(UiDocument::new(first.clone())).id();
        build_shown(&mut app, entity);
        window_focus(&mut app, true);
        frame(&mut app);
        let old = compose(&mut app);
        let tree = element(&app, entity, "a");
        commit(&mut app, "late");
        if rebuild {
            document_mut(&mut app, entity).source = second;
        } else {
            app.world_mut().despawn(entity);
            entity = app.world_mut().spawn(UiDocument::new(first)).id();
        }
        build_shown(&mut app, entity);
        frame(&mut app);
        assert_ne!(element(&app, entity, "a"), tree);
        assert_eq!(focused(&app, entity), Some(element(&app, entity, "a")));
        assert_eq!(value(&app, entity, "a").as_deref(), Some(""));
        assert_eq!(active(&app), None, "rebuild: {rebuild}");
        // A message for the old input that arrives while the input is off.
        commit(&mut app, "later");
        frame(&mut app);
        let new = active(&app).unwrap();
        assert_ne!(new, old);
        commit(&mut app, "ok");
        frame(&mut app);
        assert_eq!(value(&app, entity, "a").as_deref(), Some("ok"));
        assert_eq!(active(&app), Some(new), "rebuild: {rebuild}");
    }
}

#[test]
fn an_interruption_in_a_document_without_key_focus_leaves_the_other_documents_composition_open() {
    for other_first in [true, false] {
        let mut app = app(true);
        let mut others = Vec::new();
        if other_first {
            others.push(spawn(&mut app, 0, CSS, "<input id=a>"));
        }
        let owner = spawn(&mut app, 0, CSS, FIELDS);
        others.push(spawn(&mut app, 0, CSS, "<input id=a>"));
        window_focus(&mut app, true);
        frame(&mut app);
        assert_eq!(key_focus(&app), Some(owner));
        let id = compose(&mut app);
        for &other in &others {
            interrupt_unfocused(&mut app, other);
        }
        assert_eq!(inputs(&mut app, 3), [Some(id); 3]);
        commit(&mut app, "x");
        frame(&mut app);
        assert_eq!(value(&app, owner, "a").as_deref(), Some("x"));
        assert_eq!(value(&app, others[0], "a").as_deref(), Some("set"));
    }
}

#[test]
fn interruptions_of_the_owner_and_of_another_document_in_one_frame_switch_the_input_once() {
    for other_first in [true, false] {
        let mut app = app(true);
        let other = |app: &mut App| spawn(app, 0, CSS, "<input id=a>");
        let before = other_first.then(|| other(&mut app));
        let owner = spawn(&mut app, 0, CSS, FIELDS);
        let other = before.unwrap_or_else(|| other(&mut app));
        window_focus(&mut app, true);
        frame(&mut app);
        assert_eq!(key_focus(&app), Some(owner));
        let old = compose(&mut app);
        interrupt_unfocused(&mut app, other);
        let node = element(&app, owner, "a");
        let mut instance = instance_mut(&mut app, owner);
        assert!(instance.dom_mut().set_value(node, "new"));
        let ids = inputs(&mut app, 4);
        assert_eq!(ids[0], None);
        assert!(ids[1].is_some_and(|id| id != old), "{ids:?}");
        assert_eq!(ids[1..], [ids[1]; 3]);
    }
}

#[test]
fn an_interruption_while_the_enable_is_pending_does_not_delay_or_repeat_it() {
    let (mut app, entity) = fields();
    let node = element(&app, entity, "a");
    let old = compose(&mut app);
    let mut instance = instance_mut(&mut app, entity);
    assert!(instance.dom_mut().set_value(node, "new"));
    assert_eq!(inputs(&mut app, 1), [None]);
    interrupt_unfocused(&mut app, entity);
    let ids = inputs(&mut app, 3);
    assert!(ids[0].is_some_and(|id| id != old), "{ids:?}");
    assert_eq!(ids, [ids[0]; 3]);
    commit(&mut app, "x");
    frame(&mut app);
    assert_eq!(value(&app, entity, "a").as_deref(), Some("setx"));
}
