use super::{document_mut, instance_mut};
use crate::{
    DocumentSource, UiDocument, UiInstance, Viewport,
    plugin::instance::{build_instances, release_replaced},
    test_support::{LayOut, bound_source, sheet},
};
use bevy::{
    app::App,
    asset::{Assets, Handle},
};
use bevy_ecs::{prelude::*, system::RunSystemOnce};
use glam::UVec2;

/// The size of the screen and of every panel.
pub(crate) const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
    scale: 1.0,
};

/// The style of a page with one button of 80 by 40 px at the top left.
pub(crate) const BUTTON: &str =
    "body { margin: 0 } button { width: 80px; height: 40px; cursor: grab }";
/// The body of a page with one button.
pub(crate) const OK: &str = r#"<button id="ok">OK</button>"#;

impl UiInstance {
    /// Marks the document as drawn, which no renderer does here. A document that
    /// was never drawn gets no input.
    pub(crate) fn mark_shown(&mut self) {
        self.state.shows = true;
        self.state.first_show = false;
        self.state.drawn = Some(1);
    }
}

/// Spawns a document of the screen with the order `order`, which counts as drawn.
pub(crate) fn spawn(app: &mut App, order: i32, css: &str, body: &str) -> Entity {
    let mut instance = UiInstance::default();
    let mut document = bound_source(&format!(
        "<!DOCTYPE html>\n<html><head></head><body>{body}</body></html>"
    ));
    document.set_sheets(vec![sheet(css)]);
    document.set_viewport(VIEWPORT);
    document.paint();
    *instance = document;
    instance.mark_shown();
    let document = UiDocument {
        order,
        ..UiDocument::new(Default::default())
    };
    app.world_mut().spawn((document, instance)).id()
}

/// Spawns a panel of 400 by 300 px, which counts as drawn.
pub(crate) fn panel(app: &mut App, css: &str, body: &str) -> Entity {
    let entity = spawn(app, 0, css, body);
    let source = document_mut(app, entity).source.clone();
    app.world_mut()
        .entity_mut(entity)
        .insert(UiDocument::panel(source, UVec2::new(400, 300)));
    instance_mut(app, entity).mark_shown();
    entity
}

/// Spawns two documents that overlap, and returns the top one first.
///
/// The top one has a panel with a button, 100 by 100 px at the top left. The
/// bottom one has a bar from y = 50 to 150 px, partly under that panel.
pub(crate) fn stacked(app: &mut App) -> (Entity, Entity) {
    let css = "body { margin: 0 } div { position: absolute; cursor: pointer }";
    let top = spawn(
        app,
        1,
        css,
        r#"<div id="panel" style="left: 0; top: 0; width: 100px; height: 100px"><button id="ok" style="width: 50px; height: 50px; border: 0; padding: 0">ok</button></div>"#,
    );
    let bottom = spawn(
        app,
        0,
        css,
        r#"<div id="bar" tabindex="0" style="left: 0; top: 50px; width: 400px; height: 100px; cursor: move"></div>"#,
    );
    (top, bottom)
}

/// Adds the HTML `source` as if it was loaded from a file at `path`.
pub(crate) fn add_source(app: &mut App, path: &str, source: &str) -> Handle<DocumentSource> {
    let source = DocumentSource::parse(path.as_ref(), source).unwrap();
    app.world_mut()
        .resource_mut::<Assets<DocumentSource>>()
        .add(source)
}

/// Builds the document of `entity` from its source and lays it out, without a
/// frame. It does not count as drawn.
pub(crate) fn build(app: &mut App, entity: Entity) {
    app.world_mut().run_system_once(build_instances).unwrap();
    let mut instance = instance_mut(app, entity);
    instance.set_viewport(VIEWPORT);
    instance.paint();
}

/// As [`build`], after the end of the input to a tree that is replaced.
pub(crate) fn rebuild(app: &mut App, entity: Entity) {
    app.world_mut().run_system_once(release_replaced).unwrap();
    build(app, entity);
}
