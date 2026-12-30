//! Dispatching the events that arose outside of the input.

use super::{UiDocument, UiInstance, log_diagnostics, with_document};
use crate::plugin::input::take_queues;
use bevy_ecs::prelude::*;

/// Dispatches the events that the update and changes from Rust caused, and those
/// that waited while a document was hidden.
///
/// If no input comes, nothing else would take the event of a finished animation,
/// and its document would never be idle.
pub(in crate::plugin) fn dispatch(
    world: &mut World,
    instances: &mut QueryState<(Entity, &UiDocument, &UiInstance)>,
    mut pending: Local<Vec<Entity>>,
) {
    pending.clear();
    pending.extend(
        instances
            .iter(world)
            .filter(|(_, document, instance)| {
                let interaction = instance.interaction();
                interaction.has_pending()
                    || interaction.has_output()
                    || interaction.hover_stale
                    || !instance.scrolled.is_empty()
                    || (document.visible && !instance.held.is_empty())
            })
            .map(|(entity, _, _)| entity),
    );
    for &entity in pending.iter() {
        let reports = with_document(world, entity, |document, sources, formatters| {
            let mut reports = document.compile_actions();
            document.dispatch_frame_events(sources, formatters);
            reports.extend(document.interaction_mut().take_reports());
            reports
        });
        log_diagnostics(world, entity, &reports.unwrap_or_default());
        take_queues(world, entity);
    }
}
