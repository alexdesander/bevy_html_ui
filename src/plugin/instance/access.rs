//! Using the document of an instance together with its sources, which are
//! elsewhere in the world.

use super::{UiDocument, UiInstance};
use crate::{
    Diagnostic, Document, Dom,
    plugin::{
        UiFormatters, UiSources,
        assets::{DocumentSource, located},
        sources::WorldSources,
    },
};
use bevy::asset::Assets;
use bevy_ecs::prelude::*;
use std::{cell::RefCell, mem};
use tracing::warn;

/// Calls `work` with the document on `entity`, its sources and the formatters.
///
/// Returns `None` if the entity has no instance. The change tick of the instance
/// does not move.
///
/// `work` changes the document and reads its sources from the world. Both are in
/// the world, so the document is swapped out for the time of the call.
pub(in crate::plugin) fn with_document<R>(
    world: &mut World,
    entity: Entity,
    work: impl FnOnce(&mut Document, &WorldSources, &UiFormatters) -> R,
) -> Option<R> {
    thread_local! {
        /// What takes the document's place.
        static SPARE: RefCell<Document> = RefCell::new(Document::new(Dom::new()));
    }

    fn swap(world: &mut World, entity: Entity, spare: &mut Document) {
        let mut instance = world.get_mut::<UiInstance>(entity).unwrap();
        mem::swap(&mut instance.bypass_change_detection().document, spare);
    }

    world.get::<UiInstance>(entity)?;
    SPARE.with_borrow_mut(|document| {
        swap(world, entity, document);
        let read: &World = world;
        let sources = WorldSources {
            world: read,
            sources: read.get::<UiSources>(entity),
        };
        let result = work(document, &sources, read.resource::<UiFormatters>());
        swap(world, entity, document);
        Some(result)
    })
}

/// Logs `diagnostics` about the bindings and actions of the document on `entity`,
/// with the path of its file.
pub(in crate::plugin) fn log_diagnostics(
    world: &mut World,
    entity: Entity,
    diagnostics: &[Diagnostic],
) {
    if diagnostics.is_empty() {
        return;
    }
    let source = &world.get::<UiDocument>(entity).unwrap().source;
    let Some(source) = world.resource::<Assets<DocumentSource>>().get(source) else {
        return;
    };
    let path = &source.path;
    let messages: Vec<String> = diagnostics
        .iter()
        .map(|diagnostic| located(path, diagnostic))
        .collect();
    for message in &messages {
        warn!("{message}");
    }
    #[cfg(test)]
    world
        .get_mut::<UiInstance>(entity)
        .unwrap()
        .logged
        .extend(messages);
}
