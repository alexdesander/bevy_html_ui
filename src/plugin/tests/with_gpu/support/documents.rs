use super::{instance, instance_mut, run, run_until};
use crate::{DocumentSource, ImageState, SheetSource, UiDocument, UiInstance};
use bevy::{
    app::App,
    asset::{Asset, AssetEvent, AssetServer, Assets, Handle},
};
use bevy_ecs::prelude::*;
use std::time::{Duration, Instant};

/// Starts loading the file at `path`, or finds it loaded.
pub(crate) fn asset<A: Asset>(app: &App, path: &str) -> Handle<A> {
    app.world().resource::<AssetServer>().load(path.to_owned())
}

/// Loads an HTML file and waits until it and all its stylesheets have loaded or
/// failed.
pub(crate) fn load(app: &mut App, path: &str) -> Handle<DocumentSource> {
    let handle = asset::<DocumentSource>(app, path);
    run_until(app, |world| {
        let server = world.resource::<AssetServer>();
        let docs = world.resource::<Assets<DocumentSource>>();
        if server.load_state(handle.id()).is_failed() {
            return true;
        }
        let Some(doc) = docs.get(&handle) else {
            return false;
        };
        let sheets = world.resource::<Assets<SheetSource>>();
        let settled = |sheet: &Handle<SheetSource>| {
            sheets.contains(sheet.id()) || server.load_state(sheet.id()).is_failed()
        };
        doc.sheets.iter().all(|(_, h)| settled(h))
            && sheets
                .iter()
                .all(|(_, s)| s.imports.iter().all(|(_, h)| settled(h)))
            && !server
                .recursive_dependency_load_state(handle.id())
                .is_loading()
    });
    handle
}

/// Loads a file again and runs frames until its new contents are in, at least one.
pub(crate) fn reload<A: Asset>(app: &mut App, handle: &Handle<A>) {
    let mut events = app
        .world()
        .resource::<Messages<AssetEvent<A>>>()
        .get_cursor_current();
    app.world()
        .resource::<AssetServer>()
        .reload(handle.path().unwrap().clone());
    let start = Instant::now();
    loop {
        run(app);
        if events
            .read(app.world().resource::<Messages<AssetEvent<A>>>())
            .any(|event| event.is_modified(handle.id()) || event.is_added(handle.id()))
        {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "reload of {handle:?}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Spawns a document and runs a frame.
pub(crate) fn show(app: &mut App, document: UiDocument) -> Entity {
    let entity = app.world_mut().spawn(document).id();
    run(app);
    entity
}

/// Loads `page.html`, spawns a document of it and runs a frame.
pub(crate) fn show_page(app: &mut App) -> Entity {
    let source = load(app, "page.html");
    show(app, UiDocument::new(source))
}

/// Runs frames until the document has been drawn once. Before that it gets no input.
pub(crate) fn run_until_shown(app: &mut App, entity: Entity) {
    run_until(app, |world| {
        !world.get::<UiInstance>(entity).unwrap().state.first_show
    });
}

/// Sets a property in the `style` attribute of the body's first child.
pub(crate) fn set_style(app: &mut App, entity: Entity, property: &str, value: &str) {
    let mut instance = instance_mut(app, entity);
    let dom = instance.dom_mut();
    let first = dom.first_child(dom.body().unwrap()).unwrap();
    dom.set_style_property(first, property, value).unwrap();
}

/// The URLs and the states of a document's images, in the order of their ids.
pub(crate) fn images(app: &App, entity: Entity) -> Vec<(String, ImageState)> {
    let images = instance(app, entity).images();
    images
        .map(|image| (image.source.url.to_string(), image.state))
        .collect()
}

/// The state of a loaded image of this size.
pub(crate) fn loaded(width: u32, height: u32) -> ImageState {
    ImageState::Loaded { width, height }
}

/// Runs frames until no image of the document is loading, and none if none is.
pub(crate) fn run_until_images(app: &mut App, entity: Entity) {
    run_until(app, |world| {
        let instance = world.get::<UiInstance>(entity).unwrap();
        instance
            .images()
            .all(|image| image.state != ImageState::Loading)
    });
}
