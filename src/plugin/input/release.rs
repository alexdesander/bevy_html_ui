//! Ending the input to a document that is about to be rebuilt.

use super::{State, UiCapture, UiKeyFocus, take_queues};
use crate::{Input, MemoryClipboard, plugin::instance::with_document};
use bevy_ecs::prelude::*;

/// Ends the input to the old tree of the document on `entity`, and writes what it
/// still sends. The old picture may stay visible for some frames.
pub(in crate::plugin) fn release(world: &mut World, entity: Entity) {
    let Some(mut state) = world.remove_resource::<State>() else {
        return;
    };
    with_document(world, entity, |document, sources, formatters| {
        // Nothing here copies or pastes.
        let clipboard = &mut MemoryClipboard::default();
        document.handle(Input::Blur, sources, formatters, clipboard);
        document.blur();
        document.dispatch_frame_events(sources, formatters);
    });
    take_queues(world, entity);

    state.shown.retain(|&shown| shown != entity);
    state.focused.retain(|&focused| focused != entity);
    state.injected.remove(&entity);
    if state.panel.is_some_and(|spot| spot.document == entity) {
        state.panel = None;
    }
    if state.owner_entity() == Some(entity) || state.pressed == Some(entity) {
        state.owner = None;
        state.pressed = None;
        state.held.clear();
        state.touch = None;
        let mut capture = world.resource_mut::<UiCapture>();
        capture.pointer = false;
        capture.screen_pointer = false;
    }
    if state.key == Some(entity) {
        state.key = None;
        world.resource_mut::<UiCapture>().keyboard = false;
    }
    if world.resource::<UiKeyFocus>().document() == Some(entity) {
        world.resource_mut::<UiKeyFocus>().clear();
    }
    world.insert_resource(state);
}
