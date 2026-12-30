//! What the screen documents are shown on.

use bevy::{
    camera::{NormalizedRenderTarget, RenderTarget},
    window::{PrimaryWindow, Window},
};
use bevy_ecs::prelude::*;
use glam::UVec2;

/// The primary window as of this frame.
#[derive(Resource, Default)]
pub(in crate::plugin) struct Screen {
    /// The size in physical pixels.
    pub size: UVec2,
    /// The physical pixels per logical pixel. 1 without a window.
    pub scale: f32,
    /// What the cameras that show the window draw to.
    pub target: Option<NormalizedRenderTarget>,
}

pub(super) fn screen(window: Option<(Entity, &Window)>) -> Screen {
    let Some((entity, window)) = window else {
        return Screen {
            scale: 1.,
            ..Default::default()
        };
    };
    Screen {
        size: window.physical_size(),
        scale: window.scale_factor(),
        target: RenderTarget::default().normalize(Some(entity)),
    }
}

pub(in crate::plugin) fn update_screen(
    window: Query<(Entity, &Window), With<PrimaryWindow>>,
    mut current: ResMut<Screen>,
    #[cfg(test)] override_target: Option<Res<crate::plugin::tests::Target>>,
) {
    *current = screen(window.single().ok());
    #[cfg(test)]
    if let Some(target) = override_target {
        *current = target.screen();
    }
}
