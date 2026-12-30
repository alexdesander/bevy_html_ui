//! Images of the game in documents, by `texture:` URLs.
//!
//! | File | What it tests |
//! | --- | --- |
//! | `changes` | images that change, are replaced, or go |
//! | `kinds` | which images the UI can show, in which size and encoding |
//! | `arrival` | images that reach the GPU late, from files or after a lost device |
//! | `cameras` | images that a camera draws into |

mod arrival;
mod cameras;
mod changes;
mod kinds;

use super::support::*;
use crate::{UiTexture, UiTextures};
use bevy::{
    app::App,
    asset::{Assets, Handle},
    image::Image,
};
use wgpu::TextureFormat;

/// A folder whose `page.html` shows the texture `t` in an `<img>`.
fn image_page(name: &str) -> Folder {
    let folder = Folder::new(name);
    folder.write("page.css", "body {margin:0} img {display:block}");
    folder.write("page.html", page("<img src=\"texture:t\">"));
    folder
}

/// An image of one color, without a file.
fn solid(width: u32, height: u32, color: [u8; 4]) -> Image {
    Image::new_fill(
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        wgpu::TextureDimension::D2,
        &color,
        TextureFormat::Rgba8Unorm,
        Default::default(),
    )
}

/// Adds an image and registers it as the texture `name`.
fn set_texture(app: &mut App, name: &str, image: Image) -> Handle<Image> {
    let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.world_mut()
        .resource_mut::<UiTextures>()
        .set(name, UiTexture::new(image.clone()));
    image
}

/// As [`set_texture`], and runs a frame.
fn set_and_run(app: &mut App, name: &str, image: Image) -> Handle<Image> {
    let handle = set_texture(app, name, image);
    run(app);
    handle
}

/// Fills an image of 4 by 4 px with another color.
fn write(app: &mut App, image: &Handle<Image>, color: [u8; 4]) {
    app.world_mut()
        .resource_mut::<Assets<Image>>()
        .get_mut(image)
        .unwrap()
        .data = Some(color.repeat(16));
}
