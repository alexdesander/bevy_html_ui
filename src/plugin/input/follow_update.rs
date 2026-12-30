//! What changes for the input when the documents are updated.

use super::{Router, State, shown::shown_documents, take_queues};
use crate::MemoryClipboard;
use bevy_ecs::prelude::*;

/// Looks again at which element has focus and which document is under a still
/// pointer, after [`HtmlUiSystems::Update`](crate::HtmlUiSystems::Update).
pub(super) fn follow_update(world: &mut World) {
    let shown = shown_documents(world);
    world.resource_scope(|world, mut state: Mut<State>| {
        let mut router = Router {
            world,
            // Nothing here copies or pastes.
            clipboard: &mut MemoryClipboard::default(),
            state: &mut state,
            shown: &shown,
        };
        router.note_focus();
        router.follow_documents();
    });
}

impl Router<'_> {
    /// Gives a still pointer to the document that is under it, unless a press
    /// holds it.
    fn follow_documents(&mut self) {
        if self.state.pressed.is_some() || self.state.outside || self.state.position.is_none() {
            return;
        }
        let target = self.target(self.state.position);
        if let Some(old) = self.state.owner_entity()
            && target.is_none_or(|target| target.document != old)
        {
            self.leave();
            take_queues(self.world, old);
        }
        self.state.owner = target;
        self.update_pointer_capture();
    }
}
