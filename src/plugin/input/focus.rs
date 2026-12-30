//! Key focus: which document gets keys and navigation actions.
//!
//! Each document has a focused element of its own, or none. Key focus is about
//! the documents: it says whose focused element counts.

use super::{Router, shown::Shown};
use crate::plugin::{UiInstance, instance::with_document};
use bevy_ecs::prelude::*;

/// Which document gets keys and navigation actions.
///
/// At first there is none. A document gets key focus when
///
/// - a press lands on it,
/// - one of its elements gets focus while no document has key focus, from
///   `autofocus` or from Rust,
/// - the game calls [`set`](Self::set).
///
/// A press that no document takes clears it, so that keys go to the game again.
/// The focused element of a document that loses key focus loses its focus too.
#[derive(Resource, Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct UiKeyFocus {
    pub(super) document: Option<Entity>,
}

impl UiKeyFocus {
    /// The entity of the document with key focus.
    pub fn document(&self) -> Option<Entity> {
        self.document
    }

    /// Gives key focus to the document on `entity`.
    pub fn set(&mut self, entity: Entity) {
        self.document = Some(entity);
    }

    /// Gives keys back to the game.
    pub fn clear(&mut self) {
        self.document = None;
    }
}

/// Whether an element of the document on `entity` has focus.
pub(super) fn has_focused_element(world: &World, entity: Entity) -> bool {
    world
        .get::<UiInstance>(entity)
        .is_some_and(|instance| instance.focused().is_some())
}

impl Router<'_> {
    /// Takes over the key focus that the game set. A document that is not shown
    /// cannot have it.
    pub(super) fn adopt_key_focus(&mut self) {
        let wanted = self.world.resource::<UiKeyFocus>().document;
        self.move_key_focus(wanted.filter(|&entity| self.is_shown(entity)));
    }

    /// Moves key focus to `key`. The focused element of the document that had it
    /// loses its focus.
    pub(super) fn move_key_focus(&mut self, key: Option<Entity>) {
        if self.state.key != key
            && let Some(old) = self.state.key
        {
            with_document(self.world, old, |document, _, _| document.blur());
        }
        self.state.key = key;
        // Written only if it differs, so that change detection sees real changes.
        let mut focus = self.world.resource_mut::<UiKeyFocus>();
        if focus.document != key {
            focus.document = key;
        }
    }

    /// Notes which documents have a focused element. If none has key focus, one
    /// that has a focused element since the last call gets it.
    pub(super) fn note_focus(&mut self) {
        let focused: Vec<Entity> = self
            .shown
            .iter()
            .map(|&Shown { entity, .. }| entity)
            .filter(|&entity| has_focused_element(self.world, entity))
            .collect();
        if self.state.key.is_none()
            && let Some(&gained) = focused
                .iter()
                .find(|entity| !self.state.focused.contains(entity))
        {
            self.move_key_focus(Some(gained));
        }
        self.state.focused = focused;
    }
}
