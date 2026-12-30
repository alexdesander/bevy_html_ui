use super::{element, instance};
use bevy::app::App;
use bevy_ecs::prelude::*;

/// The value of the form control with this `id`.
pub(crate) fn value(app: &App, entity: Entity, id: &str) -> Option<String> {
    let node = element(app, entity, id);
    let value = instance(app, entity).dom().value(node);
    value.map(|value| value.to_string())
}

/// The width of the element with this `id`, in CSS px.
pub(crate) fn width(app: &App, entity: Entity, id: &str) -> f32 {
    let node = element(app, entity, id);
    instance(app, entity).border_box(node).unwrap().width
}

/// How far down the viewport of a document is scrolled, in CSS px.
pub(crate) fn scrolled(app: &App, entity: Entity) -> f32 {
    let live = instance(app, entity);
    live.scroll_offset(live.scroller().unwrap()).unwrap().1
}
