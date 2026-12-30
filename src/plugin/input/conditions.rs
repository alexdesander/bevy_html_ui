//! The run conditions of the input systems. In a frame without input or changes,
//! they save sorting the documents, access to their sources and hit tests.

use super::{InputQueue, State, UiKeyFocus, UiPanelCursor};
use crate::plugin::{HtmlUiPlugin, UiDocument, UiInstance, debug::Overlay};
use bevy::window::{CursorOptions, PrimaryWindow};
use bevy_ecs::prelude::*;

/// What decides which document a still pointer hits, and which one gets key
/// focus.
#[derive(PartialEq)]
pub(super) struct Look {
    entity: Entity,
    order: i32,
    is_panel: bool,
    generation: u64,
    /// How often it was painted and scrolled, from [`Work`](crate::Work).
    painted: u64,
    scrolled: u64,
    has_focus: bool,
}

/// Whether the shown documents look different from the last call.
pub(super) fn documents_changed(
    documents: Query<(Entity, &UiDocument, &UiInstance), Without<Overlay>>,
    mut previous: Local<Vec<Look>>,
) -> bool {
    let mut count = 0;
    let mut changed = false;
    for (entity, document, instance) in &documents {
        if !document.visible || instance.state.first_show {
            continue;
        }
        let look = Look {
            entity,
            order: document.order,
            is_panel: document.is_panel(),
            generation: instance.state.generation,
            painted: instance.work().painted,
            scrolled: instance.work().scrolled,
            has_focus: instance.focused().is_some(),
        };
        if let Some(old) = previous.get_mut(count) {
            if *old != look {
                *old = look;
                changed = true;
            }
        } else {
            previous.push(look);
            changed = true;
        }
        count += 1;
    }
    changed |= count != previous.len();
    previous.truncate(count);
    changed
}

/// Whether there is input, or something else than a document changed that the
/// input depends on.
pub(super) fn input_pending(
    state: Res<State>,
    queue: Res<InputQueue>,
    focus: Res<UiKeyFocus>,
    panel: Res<UiPanelCursor>,
    settings: Res<HtmlUiPlugin>,
    cursor: Query<(), (With<PrimaryWindow>, Changed<CursorOptions>)>,
) -> bool {
    #[cfg(feature = "picking")]
    if !state.released.is_empty() {
        return true;
    }
    !queue.0.is_empty()
        || state.lost_focus
        || state.lifted.is_some()
        || focus.document() != state.key
        || panel.is_changed()
        || !cursor.is_empty()
        || settings.is_changed()
}
