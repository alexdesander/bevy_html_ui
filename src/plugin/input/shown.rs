//! The documents that can get input.

use crate::plugin::{UiDocument, UiInstance, debug::Overlay, instance::documents_from_top};
use bevy_ecs::prelude::*;

/// A document that can get input: it is visible, was drawn before, and is not the
/// debug overlay.
#[derive(Clone, Copy)]
pub(super) struct Shown {
    pub entity: Entity,
    /// How many pixels make one CSS px.
    pub scale: f32,
    /// Whether it is on the screen, not on a world panel.
    pub on_screen: bool,
}

/// The documents that can get input, from the top to the bottom.
pub(super) fn shown_documents(world: &mut World) -> Vec<Shown> {
    documents_from_top(world)
        .into_iter()
        .filter_map(|entity| {
            let instance = world.get::<UiInstance>(entity)?;
            if instance.state.first_show || world.get::<Overlay>(entity).is_some() {
                return None;
            }
            Some(Shown {
                entity,
                scale: instance.viewport().scale,
                on_screen: is_on_screen(world, entity),
            })
        })
        .collect()
}

/// Whether `entity` has a screen document.
pub(super) fn is_on_screen(world: &World, entity: Entity) -> bool {
    world
        .get::<UiDocument>(entity)
        .is_some_and(|document| !document.is_panel())
}
