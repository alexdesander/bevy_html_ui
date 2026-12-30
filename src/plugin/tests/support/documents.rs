use crate::{ElementState, NodeId, UiCapture, UiCursor, UiDocument, UiInstance, UiKeyFocus};
use bevy::{app::App, window::SystemCursorIcon};
use bevy_ecs::prelude::*;

/// The live document on `entity`.
pub(crate) fn instance(app: &App, entity: Entity) -> &UiInstance {
    app.world().get::<UiInstance>(entity).unwrap()
}

/// The live document on `entity`, to change it.
pub(crate) fn instance_mut(app: &mut App, entity: Entity) -> Mut<'_, UiInstance> {
    app.world_mut().get_mut::<UiInstance>(entity).unwrap()
}

/// The [`UiDocument`] component of `entity`, to change it.
pub(crate) fn document_mut(app: &mut App, entity: Entity) -> Mut<'_, UiDocument> {
    app.world_mut().get_mut::<UiDocument>(entity).unwrap()
}

/// The element with this `id`.
pub(crate) fn element(app: &App, entity: Entity, id: &str) -> NodeId {
    instance(app, entity).dom().element_by_id(id).unwrap()
}

/// Whether the element with this `id` has all of `state`.
pub(crate) fn has(app: &App, entity: Entity, id: &str, state: ElementState) -> bool {
    let node = element(app, entity, id);
    instance(app, entity).dom().state(node).contains(state)
}

/// The focused element of a document.
pub(crate) fn focused(app: &App, entity: Entity) -> Option<NodeId> {
    instance(app, entity).focused()
}

/// The document that gets the keys of the window.
pub(crate) fn key_focus(app: &App) -> Option<Entity> {
    app.world().resource::<UiKeyFocus>().document()
}

/// What input the UI claims from the game.
pub(crate) fn capture(app: &App) -> UiCapture {
    *app.world().resource::<UiCapture>()
}

/// The cursor that the UI set. The inner `None` hides the cursor.
pub(crate) fn cursor(app: &App) -> Option<Option<SystemCursorIcon>> {
    app.world().resource::<UiCursor>().applied()
}
