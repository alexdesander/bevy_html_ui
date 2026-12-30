//! Bindings to resources and components.

use super::support::*;
use crate::{Nav, UiDocument, UiKeyFocus, UiNavigate, UiSources, Work, dump};
use bevy::{
    app::{App, Update},
    input::{
        ButtonState,
        keyboard::{Key, KeyCode},
    },
};
use bevy_ecs::prelude::*;
use bevy_reflect::Reflect;

#[derive(Resource, Reflect, Default)]
struct Counter {
    value: u32,
}

#[test]
fn a_bound_value_changed_in_update_is_encoded_in_the_same_frame() {
    let folder = Folder::new("bound");
    folder.write("page.css", BASE);
    folder.write("page.html", page("<p>n {{counter.value}}</p>"));
    let mut app = ui_app(&folder, 64, 16);
    app.init_resource::<Counter>()
        .add_systems(Update, |mut counter: ResMut<Counter>| counter.value += 1);
    let source = load(&mut app, "page.html");
    let entity = app
        .world_mut()
        .spawn((
            UiDocument::new(source),
            UiSources::new().resource::<Counter>("counter"),
        ))
        .id();
    for _ in 0..3 {
        run(&mut app);
        let value = app.world().resource::<Counter>().value;
        let live = instance(&app, entity);
        let list = dump::display_list(live);
        assert!(list.contains(&format!("n {value}")), "{list}");
        assert_eq!(
            live.encoded.as_ref().map(|encoded| encoded.revision),
            Some(live.display_list().revision)
        );
    }
    assert!(instance(&app, entity).logged.is_empty());
}

#[derive(Component, Reflect)]
struct Health(u32);

#[derive(Resource, Reflect, Default)]
struct Profile {
    name: String,
}

/// The values that [`watch`] saw changed, in order.
#[derive(Resource, Default)]
struct Changes {
    profile: Vec<String>,
    health: Vec<u32>,
}

/// Records in `Update` what changed, except that a value was added.
fn watch(
    profile: Res<Profile>,
    health: Query<Ref<Health>, With<UiDocument>>,
    mut changes: ResMut<Changes>,
) {
    if profile.is_changed() && !profile.is_added() {
        changes.profile.push(profile.name.clone());
    }
    for health in &health {
        if health.is_changed() && !health.is_added() {
            changes.health.push(health.0);
        }
    }
}

/// Presses a key that types `text`, or the End key.
fn press(app: &mut App, key_code: KeyCode, text: Option<&str>) {
    let logical_key = text.map_or(Key::End, |s| Key::Character(s.into()));
    let window = Entity::PLACEHOLDER;
    let pressed = ButtonState::Pressed;
    send(
        app,
        keyboard_input(window, key_code, logical_key, text, pressed),
    );
}

#[test]
fn input_writes_a_resource_and_a_component_for_the_same_frames_update_once_and_without_a_loop() {
    let folder = Folder::new("two-way");
    folder.write(
        "page.html",
        "<!DOCTYPE html><html><head></head><body>\
             <input id=\"name\" data-value=\"settings.name\">\
             <input id=\"health\" type=\"range\" min=\"-5\" max=\"10\" data-value=\"player.0\">\
             </body></html>",
    );
    let mut app = ui_app(&folder, 300, 200);
    app.insert_resource(Profile { name: "Ann".into() })
        .init_resource::<Changes>()
        .add_systems(Update, watch);

    let source = load(&mut app, "page.html");
    let document = app
        .world_mut()
        .spawn((UiDocument::new(source), Health(3)))
        .id();
    let sources = UiSources::new()
        .resource::<Profile>("settings")
        .component::<Health>("player", document);
    app.world_mut().entity_mut(document).insert(sources);
    run(&mut app);
    run(&mut app);

    assert_eq!(
        instance(&app, document)
            .dom()
            .value(element(&app, document, "health"))
            .unwrap(),
        "3"
    );
    app.world_mut().resource_mut::<UiKeyFocus>().set(document);
    let name = element(&app, document, "name");
    instance_mut(&mut app, document).focus(name);
    run(&mut app);
    assert!(app.world().resource::<Changes>().profile.is_empty());

    // Two keys of one frame make one write, which `Update` of that frame sees.
    press(&mut app, KeyCode::End, None);
    press(&mut app, KeyCode::KeyX, Some("x"));
    press(&mut app, KeyCode::KeyY, Some("y"));
    run(&mut app);
    assert_eq!(app.world().resource::<Profile>().name, "Annxy");
    assert_eq!(app.world().resource::<Changes>().profile, ["Annxy"]);
    // Reading back what was written changes nothing, so the next frames do no work.
    let before = *instance(&app, document).work();
    run(&mut app);
    run(&mut app);
    assert_eq!(*instance(&app, document).work() - before, Work::default());
    assert_eq!(app.world().resource::<Changes>().profile, ["Annxy"]);

    let health = element(&app, document, "health");
    instance_mut(&mut app, document).focus(health);
    app.world_mut().write_message(UiNavigate(Nav::Right));
    run(&mut app);
    assert_eq!(app.world().get::<Health>(document).unwrap().0, 4);
    assert_eq!(app.world().resource::<Changes>().health, [4]);
    run(&mut app);
    assert_eq!(app.world().resource::<Changes>().health, [4]);
    assert_eq!(app.world().resource::<Changes>().profile, ["Annxy"]);

    // A value that does not fit is logged once and not written.
    app.world_mut().get_mut::<Health>(document).unwrap().0 = 0;
    run(&mut app);
    for _ in 0..2 {
        app.world_mut().write_message(UiNavigate(Nav::Left));
        run(&mut app);
    }
    assert_eq!(app.world().get::<Health>(document).unwrap().0, 0);
    assert_eq!(app.world().resource::<Changes>().health, [4, 0]);
    let logged = &instance(&app, document).logged;
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert!(logged[0].contains("-1 does not fit in u32"), "{logged:?}");
}
