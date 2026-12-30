//! Hits for Bevy's picking: the document that has the window's pointer comes
//! before everything in the scene.

use super::{State, state::Pick};
use crate::plugin::HtmlUiSystems;
use bevy::{
    app::{App, PreUpdate},
    camera::{Camera, RenderTarget},
    picking::{
        PickingSystems,
        backend::{HitData, PointerHits},
        pointer::PointerId,
    },
    window::PrimaryWindow,
};
use bevy_ecs::prelude::*;

pub(super) fn install(app: &mut App) {
    app.add_systems(
        PreUpdate,
        hits.after(HtmlUiSystems::Input)
            .in_set(PickingSystems::Backend)
            .run_if(resource_exists::<Messages<PointerHits>>),
    );
}

/// Reports the document that has the pointer, and those that lost it in this
/// frame through a release. Their release must not reach the scene.
fn hits(
    state: Res<State>,
    windows: Query<Entity, With<PrimaryWindow>>,
    cameras: Query<(Entity, &Camera, &RenderTarget)>,
    mut hits: MessageWriter<PointerHits>,
) {
    let held = state.pick().filter(|pick| !state.released.contains(pick));
    if held.is_none() && state.released.is_empty() {
        return;
    }
    // A hit names the camera it is from: the topmost one of the window.
    let window = windows.single().ok();
    let target = RenderTarget::default().normalize(window);
    let camera = cameras
        .iter()
        .filter(|(_, camera, shown_on)| camera.is_active && shown_on.normalize(window) == target)
        .max_by_key(|(_, camera, _)| camera.order)
        .map_or(Entity::PLACEHOLDER, |(entity, _, _)| entity);
    for Pick { touch, document } in held.into_iter().chain(state.released.iter().copied()) {
        hits.write(PointerHits::new(
            touch.map_or(PointerId::Mouse, PointerId::Touch),
            vec![(document, HitData::new(camera, 0., None, None))],
            f32::MAX,
        ));
    }
}
