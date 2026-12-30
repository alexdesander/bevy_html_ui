//! Applying the bindings, and telling the game that a document is ready.

use super::{UiDocument, UiInstance, log_diagnostics, with_document};
use crate::plugin::{debug::Overlay, sources::apply_writes};
use bevy_ecs::prelude::*;
use std::mem;

/// Written when a [`UiInstance`] was built from its source.
///
/// This happens once the HTML file and its stylesheets are loaded, whether the
/// images are or not. It happens again after every reload of the HTML file, which
/// drops the changes made to the old document.
#[derive(Message, Clone, Copy, PartialEq, Eq, Debug)]
pub struct UiDocumentReady {
    /// The entity of the [`UiDocument`].
    pub entity: Entity,
}

/// Applies the bindings of every document that has some, then writes
/// [`UiDocumentReady`] for the documents that were built in this frame.
///
/// In this order the game finds the generated elements when it gets the message,
/// and no `{{...}}` ever shows.
///
/// This runs in every frame. A document without bindings costs the check of a
/// flag. One whose sources did not change costs the read of a tick per source,
/// and no allocation.
pub(in crate::plugin) fn bind(
    world: &mut World,
    instances: &mut QueryState<(Entity, &UiInstance), With<UiDocument>>,
    mut pending: Local<Vec<(Entity, bool)>>,
) {
    pending.clear();
    pending.extend(
        instances
            .iter(world)
            .filter(|(_, instance)| instance.binds || instance.unannounced)
            .map(|(entity, instance)| (entity, instance.binds)),
    );
    for &(entity, binds) in pending.iter() {
        if binds {
            apply_writes(world, entity);
            let diagnostics = with_document(world, entity, |document, sources, formatters| {
                document.update_bindings(sources, formatters)
            });
            log_diagnostics(world, entity, &diagnostics.unwrap_or_default());
        }
        let mut instance = world.get_mut::<UiInstance>(entity).unwrap();
        let unannounced = mem::take(&mut instance.bypass_change_detection().unannounced);
        if unannounced && world.get::<Overlay>(entity).is_none() {
            world.write_message(UiDocumentReady { entity });
        }
    }
}
