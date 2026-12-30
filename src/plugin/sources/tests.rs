use super::*;
use crate::{
    DocumentSource, NodeId, UiDocument, UiDocumentReady, Viewport, dump,
    plugin::{
        assets,
        instance::{bind, build_instances, set_translators},
        tests::{Folder, allocations_of_five_runs},
    },
    test_support::{LayOut, OneText},
    translation::UiTranslator,
};
use bevy::{
    MinimalPlugins,
    app::{App, Last, PreUpdate, Update},
    asset::{AssetPlugin, AssetServer, Assets, Handle},
};
use std::time::Duration;

#[derive(Resource, Reflect, Default)]
struct Clock {
    seconds: u32,
    names: Vec<String>,
}

#[derive(Component, Reflect)]
struct Health(u32);

/// How much `advance` adds to the clock in `Update`.
#[derive(Resource, Default)]
struct Step(u32);

/// What each `UiDocumentReady` found: the texts of the `<li>`s.
#[derive(Resource, Default)]
struct Seen(Vec<Vec<String>>);

fn advance(step: Res<Step>, clock: Option<ResMut<Clock>>) {
    if let Some(mut clock) = clock
        && step.0 > 0
    {
        clock.seconds += step.0;
    }
}

fn see(
    mut ready: MessageReader<UiDocumentReady>,
    instances: Query<&UiInstance>,
    mut seen: ResMut<Seen>,
) {
    for ready in ready.read() {
        // A document despawned since is not seen.
        if let Ok(instance) = instances.get(ready.entity) {
            seen.0.push(items(instance));
        }
    }
}

/// Paints every built document with Ahem, where the plugin's update
/// would, after the bindings.
fn paint(mut instances: Query<&mut UiInstance>) {
    for mut instance in &mut instances {
        instance.set_viewport(Viewport {
            width: 400.0,
            height: 300.0,
            scale: 1.0,
        });
        instance.paint();
    }
}

/// The UI's systems that need no GPU, with documents from `folder`.
fn app(folder: &Folder) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            file_path: folder.0.to_string_lossy().into_owned(),
            watch_for_changes_override: Some(false),
            ..Default::default()
        },
    ));
    assets::register(&mut app);
    app.insert_resource(crate::HtmlUiPlugin::default())
        .init_resource::<UiFormatters>()
        .init_resource::<Step>()
        .init_resource::<Seen>()
        .add_message::<UiDocumentReady>()
        .add_systems(Update, (advance, see))
        .add_systems(Last, (build_instances, bind, paint).chain());
    app.finish();
    app.cleanup();
    app
}

fn frame(app: &mut App) {
    app.update();
}

fn load(app: &mut App, path: &str) -> Handle<DocumentSource> {
    let handle = app.world().resource::<AssetServer>().load(path.to_owned());
    for _ in 0..5000 {
        frame(app);
        if app
            .world()
            .resource::<AssetServer>()
            .is_loaded_with_dependencies(handle.id())
        {
            return handle;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("asset never loaded")
}

fn instance(app: &App, entity: Entity) -> &UiInstance {
    app.world().get::<UiInstance>(entity).unwrap()
}

fn text(app: &App, entity: Entity, id: &str) -> String {
    let dom = instance(app, entity).dom();
    dom.text_content(dom.element_by_id(id).unwrap())
}

fn items(instance: &UiInstance) -> Vec<String> {
    let dom = instance.dom();
    let items: Vec<NodeId> = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node) == Some("li"))
        .collect();
    items.iter().map(|&node| dom.text_content(node)).collect()
}

fn evaluated(app: &App, entity: Entity) -> u64 {
    instance(app, entity).work().evaluated
}

const PAGE: &str = "<!DOCTYPE html><html><head></head><body>\
    <p id=\"seconds\">{{clock.seconds}} s</p><p id=\"own\">{{own.0}}</p>\
    <p id=\"other\">{{other.0}}</p>\
    <ul><li data-for=\"name : clock.names\">{{name}}</li></ul></body></html>";

/// A document of `page.html` holding `PAGE`, bound to the clock, its
/// own `Health(3)` and another entity's `Health(5)`, shown after a frame.
fn bound(folder: &Folder) -> (App, Entity, Entity) {
    folder.write("page.html", PAGE);
    let mut app = app(folder);
    app.insert_resource(Clock {
        seconds: 1,
        names: vec!["Ada".into(), "Bo".into(), "Cy".into()],
    });
    let other = app.world_mut().spawn(Health(5)).id();
    let source = load(&mut app, "page.html");
    let document = app
        .world_mut()
        .spawn((UiDocument::new(source), Health(3)))
        .id();
    let sources = UiSources::new()
        .resource::<Clock>("clock")
        .component::<Health>("own", document)
        .component::<Health>("other", other);
    app.world_mut().entity_mut(document).insert(sources);
    frame(&mut app);
    (app, document, other)
}

#[test]
fn a_resource_and_components_of_its_own_and_another_entity_show_through_bindings() {
    let folder = Folder::new("show");
    let (mut app, document, other) = bound(&folder);
    assert_eq!(text(&app, document, "seconds"), "1 s");
    assert_eq!(text(&app, document, "own"), "3");
    assert_eq!(text(&app, document, "other"), "5");
    assert_eq!(items(instance(&app, document)), ["Ada", "Bo", "Cy"]);
    assert!(dump::display_list(instance(&app, document)).contains("1 s"));

    // Both healths were spawned at the same change tick.
    let mut sources = app.world_mut().get_mut::<UiSources>(document).unwrap();
    sources.insert_component::<Health>("own", other);
    frame(&mut app);
    assert_eq!(text(&app, document, "own"), "5");

    app.world_mut().get_mut::<Health>(other).unwrap().0 = 9;
    app.world_mut().resource_mut::<Clock>().names.pop();
    frame(&mut app);
    assert_eq!(text(&app, document, "other"), "9");
    assert_eq!(items(instance(&app, document)), ["Ada", "Bo"]);

    // Another source under a name takes its place.
    let mut sources = app.world_mut().get_mut::<UiSources>(document).unwrap();
    sources.insert_component::<Health>("own", other);
    frame(&mut app);
    assert_eq!(text(&app, document, "own"), "9");
    assert!(instance(&app, document).logged.is_empty());
}

#[test]
fn a_part_of_a_resource_is_a_source_that_follows_and_writes_the_whole() {
    #[derive(Resource)]
    struct Desk {
        clock: Clock,
    }

    let sources = UiSources::new().part(
        "clock",
        |world, _| {
            let changed = world.get_resource_change_ticks::<Desk>()?.changed;
            Some((&world.get_resource::<Desk>()?.clock, changed.get()))
        },
        |world, _, change| {
            if let Some(mut desk) = world.get_resource_mut::<Desk>() {
                change(&mut desk.clock);
            }
        },
    );
    let revision = |world: &World| {
        let sources = Some(&sources);
        WorldSources { world, sources }.revision("clock")
    };
    let mut world = World::new();
    assert_eq!(revision(&world), None, "there is no desk");
    let clock = Clock::default();
    world.insert_resource(Desk { clock });
    let before = revision(&world);
    assert!(before.is_some());
    world.increment_change_tick();
    assert_eq!(revision(&world), before);

    let write = sources.entries[0].write;
    write(&mut world, Entity::PLACEHOLDER, &mut |value| {
        let clock = value.try_downcast_mut::<Clock>().unwrap();
        clock.seconds = 7;
    });
    assert_eq!(world.resource::<Desk>().clock.seconds, 7);
    assert_ne!(revision(&world), before);
}

#[test]
fn a_change_in_update_shows_in_the_same_frames_display_list() {
    let folder = Folder::new("same-frame");
    let (mut app, document, _) = bound(&folder);
    app.insert_resource(Step(2));
    for seconds in [3, 5, 7] {
        frame(&mut app);
        assert_eq!(text(&app, document, "seconds"), format!("{seconds} s"));
        let list = dump::display_list(instance(&app, document));
        assert!(list.contains(&format!("{seconds} s")), "{list}");
    }
}

#[test]
fn an_unchanged_world_evaluates_nothing_and_allocates_nothing() {
    let folder = Folder::new("idle");
    let (mut app, document, _) = bound(&folder);
    frame(&mut app);
    let before = evaluated(&app, document);
    assert!(before > 0);
    for _ in 0..3 {
        frame(&mut app);
    }
    assert_eq!(evaluated(&app, document), before);

    let allocated = allocations_of_five_runs(&mut app, bind);
    assert_eq!(allocated[2..], [0; 3], "{allocated:?}");
    assert_eq!(evaluated(&app, document), before);

    // A write without a change evaluates what reads it, and changes
    // nothing in the document.
    let styled = instance(&app, document).work().styled;
    app.world_mut().resource_mut::<Clock>().set_changed();
    frame(&mut app);
    assert!(evaluated(&app, document) > before);
    assert_eq!(instance(&app, document).work().styled, styled);
}

#[test]
fn a_missing_resource_entity_or_component_is_null_and_logged_once_until_it_existed() {
    let folder = Folder::new("missing");
    folder.write(
        "page.html",
        "<!DOCTYPE html><html><head></head><body>\n<p id=\"a\">{{clock.seconds}}</p>\
         <p id=\"b\">{{gone.0}}</p><p id=\"c\">{{bare.0}}</p><p id=\"d\">{{unlisted}}</p>\
         </body></html>",
    );
    let mut app = app(&folder);
    let gone = app.world_mut().spawn(Health(1)).id();
    app.world_mut().despawn(gone);
    let bare = app.world_mut().spawn_empty().id();
    let source = load(&mut app, "page.html");
    let sources = UiSources::new()
        .resource::<Clock>("clock")
        .component::<Health>("gone", gone)
        .component::<Health>("bare", bare);
    let document = app
        .world_mut()
        .spawn((UiDocument::new(source), sources))
        .id();
    for _ in 0..3 {
        frame(&mut app);
    }
    let logged = &instance(&app, document).logged;
    assert_eq!(
        logged,
        &[
            "page.html:2:11: the source `clock` has no value",
            "page.html:2:42: the source `gone` has no value",
            "page.html:2:66: the source `bare` has no value",
            "page.html:2:90: the source `unlisted` has no value",
        ],
    );
    for id in ["a", "b", "c", "d"] {
        assert_eq!(text(&app, document, id), "");
    }

    app.insert_resource(Clock {
        seconds: 4,
        names: Vec::new(),
    });
    app.world_mut().entity_mut(bare).insert(Health(2));
    frame(&mut app);
    assert_eq!(text(&app, document, "a"), "4");
    assert_eq!(text(&app, document, "c"), "2");
    app.world_mut().remove_resource::<Clock>();
    frame(&mut app);
    frame(&mut app);
    assert_eq!(text(&app, document, "a"), "");
    let logged = &instance(&app, document).logged;
    assert_eq!(logged.len(), 5, "{logged:?}");
    assert_eq!(logged[4], "page.html:2:11: the source `clock` has no value");
}

#[test]
fn the_ready_message_sees_generated_elements_and_no_braces() {
    let folder = Folder::new("ready");
    let (mut app, document, _) = bound(&folder);
    frame(&mut app);
    assert_eq!(app.world().resource::<Seen>().0, [["Ada", "Bo", "Cy"]]);
    assert_eq!(text(&app, document, "seconds"), "1 s");
}

#[test]
fn translation_without_a_translator_logs_a_binding_error() {
    let folder = Folder::new("no-translations");
    folder.write(
        "page.html",
        "<!DOCTYPE html><html><head></head><body>{{t('title')}}</body></html>",
    );
    let mut app = app(&folder);
    let source = load(&mut app, "page.html");
    let document = app.world_mut().spawn(UiDocument::new(source)).id();
    frame(&mut app);
    let logged = &instance(&app, document).logged;
    assert_eq!(logged.len(), 1);
    assert!(logged[0].contains("needs a translator"));
}

#[test]
fn documents_take_the_translator_of_the_app_when_they_are_built_and_when_it_is_replaced() {
    let folder = Folder::new("translator");
    folder.write(
        "page.html",
        "<!DOCTYPE html><html><head></head><body><p id=\"a\">{{t('title')}}</p></body></html>",
    );
    let mut app = app(&folder);
    app.add_systems(PreUpdate, set_translators);
    let first = OneText::new("One");
    app.insert_resource(UiTranslator(first.clone()));
    let source = load(&mut app, "page.html");
    let document = app.world_mut().spawn(UiDocument::new(source)).id();
    frame(&mut app);
    assert_eq!(text(&app, document, "a"), "One");
    first.set("Two");
    frame(&mut app);
    assert_eq!(text(&app, document, "a"), "Two");
    app.insert_resource(UiTranslator(OneText::new("Three")));
    frame(&mut app);
    assert_eq!(text(&app, document, "a"), "Three");
    assert!(instance(&app, document).logged.is_empty());
    app.world_mut().remove_resource::<UiTranslator>();
    frame(&mut app);
    assert_eq!(text(&app, document, "a"), "");
    assert_eq!(instance(&app, document).logged.len(), 1);
}

#[test]
fn a_reload_of_the_html_rebuilds_and_binds_again_and_one_of_a_sheet_keeps_the_bindings() {
    let folder = Folder::new("reload");
    folder.write("page.css", "p { color: red }");
    let page = PAGE.replace(
        "<head></head>",
        "<head><link rel=\"stylesheet\" href=\"page.css\"></head>",
    );
    folder.write("page.html", &page);
    let (mut app, document, _) = {
        let mut app = app(&folder);
        app.insert_resource(Clock {
            seconds: 1,
            names: vec!["Ada".into()],
        });
        let source = load(&mut app, "page.html");
        let document = app
            .world_mut()
            .spawn((UiDocument::new(source), Health(3)))
            .id();
        let sources = UiSources::new()
            .resource::<Clock>("clock")
            .component::<Health>("own", document)
            .component::<Health>("other", document);
        app.world_mut().entity_mut(document).insert(sources);
        frame(&mut app);
        (app, document, ())
    };
    assert_eq!(text(&app, document, "seconds"), "1 s");

    let wait_version = |app: &mut App, path: &str| {
        let server = app.world().resource::<AssetServer>().clone();
        let version = |app: &App| {
            if path.ends_with(".html") {
                app.world()
                    .resource::<Assets<DocumentSource>>()
                    .iter()
                    .next()
                    .unwrap()
                    .1
                    .version
            } else {
                app.world()
                    .resource::<Assets<crate::SheetSource>>()
                    .iter()
                    .next()
                    .unwrap()
                    .1
                    .version
            }
        };
        let before = version(app);
        server.reload(path.to_owned());
        for _ in 0..5000 {
            frame(app);
            if version(app) != before {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("not reloaded");
    };
    folder.write("page.css", "p { color: blue }");
    wait_version(&mut app, "page.css");
    app.world_mut().resource_mut::<Clock>().seconds = 2;
    frame(&mut app);
    assert_eq!(text(&app, document, "seconds"), "2 s");
    assert_eq!(app.world().resource::<Seen>().0.len(), 1);

    // The HTML file: a new tree, bound before it is announced.
    folder.write("page.html", page.replace(" s</p>", " seconds</p>"));
    wait_version(&mut app, "page.html");
    frame(&mut app);
    assert_eq!(text(&app, document, "seconds"), "2 seconds");
    assert_eq!(app.world().resource::<Seen>().0, [["Ada"], ["Ada"]]);
    app.world_mut().resource_mut::<Clock>().seconds = 3;
    frame(&mut app);
    assert_eq!(text(&app, document, "seconds"), "3 seconds");
}

#[test]
fn random_changes_of_the_world_and_the_sources_show_as_a_fresh_build_does() {
    let folder = Folder::new("random");
    folder.write(
        "page.html",
        "<!DOCTYPE html><html><head></head><body>\
         <p data-class-odd=\"clock.seconds % 2\">{{clock.seconds}} {{own.0}}</p>\
         <p data-if=\"other.0 > 2\" data-style-width=\"other.0 + 'px'\">{{other.0}}</p>\
         <ul><li data-for=\"name, index : clock.names\">{{index}} {{name}} {{own.0}}</li></ul>\
         </body></html>",
    );
    let mut app = app(&folder);
    let source = load(&mut app, "page.html");
    let mut entities = [
        app.world_mut().spawn(Health(1)).id(),
        app.world_mut().spawn(Health(4)).id(),
    ];
    // What each name is: `None` the clock, `Some(entity)` its health.
    let mut model: Vec<(&str, Option<Entity>)> = vec![
        ("clock", None),
        ("own", Some(entities[0])),
        ("other", Some(entities[1])),
    ];
    let sources_of = |model: &[(&str, Option<Entity>)]| {
        let mut sources = UiSources::new();
        for &(name, kind) in model {
            match kind {
                None => sources.insert_resource::<Clock>(name),
                Some(entity) => sources.insert_component::<Health>(name, entity),
            }
        }
        sources
    };
    app.insert_resource(Clock::default());
    let live = app
        .world_mut()
        .spawn((UiDocument::new(source.clone()), sources_of(&model)))
        .id();
    frame(&mut app);
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut next = |bound: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % bound
    };
    let tree = |app: &App, entity| dump::tree(instance(app, entity).dom());
    for step in 0..400 {
        let index = next(2) as usize;
        let world = app.world_mut();
        match next(9) {
            0 => {
                if let Some(mut clock) = world.get_resource_mut::<Clock>() {
                    clock.seconds += 1;
                }
            }
            1 => {
                let push = next(2) == 0;
                if let Some(mut clock) = world.get_resource_mut::<Clock>() {
                    if push {
                        clock.names.push(format!("n{step}"));
                    } else {
                        clock.names.pop();
                    }
                }
            }
            2 => {
                if world.remove_resource::<Clock>().is_none() {
                    world.insert_resource(Clock::default());
                }
            }
            3 => {
                let value = next(6) as u32;
                if let Some(mut health) = world.get_mut::<Health>(entities[index]) {
                    health.0 = value;
                }
            }
            4 => {
                let value = next(6) as u32;
                let mut entity = world.entity_mut(entities[index]);
                if entity.take::<Health>().is_none() {
                    entity.insert(Health(value));
                }
            }
            5 => {
                world.despawn(entities[index]);
                entities[index] = world.spawn(Health(next(6) as u32)).id();
            }
            6 => {
                let name = ["clock", "own", "other"][next(3) as usize];
                let kind = [None, Some(entities[0]), Some(entities[1])][next(3) as usize];
                model.retain(|&(known, _)| known != name);
                model.push((name, kind));
                let mut sources = world.get_mut::<UiSources>(live).unwrap();
                match kind {
                    None => sources.insert_resource::<Clock>(name),
                    Some(entity) => sources.insert_component::<Health>(name, entity),
                }
            }
            7 => {
                let name = ["clock", "own", "other"][next(3) as usize];
                model.retain(|&(known, _)| known != name);
                world.get_mut::<UiSources>(live).unwrap().remove(name);
            }
            _ => {
                if let Some(mut clock) = world.get_resource_mut::<Clock>() {
                    clock.set_changed();
                }
            }
        }
        frame(&mut app);
        let shown = tree(&app, live);
        let fresh = app
            .world_mut()
            .spawn((UiDocument::new(source.clone()), sources_of(&model)))
            .id();
        frame(&mut app);
        assert_eq!(shown, tree(&app, fresh), "step {step}");
        app.world_mut().despawn(fresh);
    }
}
