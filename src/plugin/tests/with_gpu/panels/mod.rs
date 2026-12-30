//! World panels: documents drawn into an image of their own.
//!
//! | File | What it tests |
//! | --- | --- |
//! | `image` | the image of a panel: its size, its life, and what it keeps showing |
//! | `mips` | the mip levels of panels, compared with an average computed on the CPU |
//! | `scene` | panels on meshes in the game's scene |

mod image;
mod mips;
mod scene;

use super::support::*;
use bevy::app::App;
use bevy_ecs::prelude::*;
use bevy_render::{RenderApp, render_asset::RenderAssets, texture::GpuImage};

/// The texture of a panel, which a game shows in its scene.
fn panel(app: &App, entity: Entity) -> &wgpu::Texture {
    let id = instance(app, entity).panel_texture().unwrap().id();
    &app.sub_app(RenderApp)
        .world()
        .resource::<RenderAssets<GpuImage>>()
        .get(id)
        .unwrap()
        .texture
}
