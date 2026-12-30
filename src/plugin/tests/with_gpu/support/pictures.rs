use super::{Target, run};
use crate::{
    plugin::render_app::UiRender,
    render::{gpu::tests::Image, testing::readback_level},
};
use bevy::app::App;
use bevy_ecs::prelude::*;
use bevy_render::{
    RenderApp,
    render_asset::RenderAssets,
    renderer::{RenderDevice, RenderQueue},
    texture::GpuImage,
    view::screenshot::{Screenshot, ScreenshotCaptured},
};
use std::time::Duration;

/// Nothing drawn.
pub(crate) const CLEAR: [u8; 4] = [0; 4];
/// What the camera clears the picture to.
pub(crate) const BLUE: [u8; 4] = [0, 0, 255, 255];
pub(crate) const RED: [u8; 4] = [255, 0, 0, 255];
/// The color `lime` of CSS.
pub(crate) const GREEN: [u8; 4] = [0, 255, 0, 255];
pub(crate) const YELLOW: [u8; 4] = [255, 255, 0, 255];
pub(crate) const WHITE: [u8; 4] = [255, 255, 255, 255];

/// Whether two colors differ by at most 1 in each channel.
pub(crate) fn near(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1)
}

/// The color that `below` shows under a layer of the premultiplied color `layer`.
pub(crate) fn under(below: [u8; 4], layer: [u8; 4]) -> [u8; 4] {
    std::array::from_fn(|i| {
        let rest = f32::from(below[i]) * (1. - f32::from(layer[3]) / 255.);
        (f32::from(layer[i]) + rest).round() as u8
    })
}

/// The renderer of the UI, with its counters.
pub(crate) fn render(app: &App) -> &UiRender {
    app.sub_app(RenderApp).world().resource::<UiRender>()
}

/// How often documents were drawn, and how often they were blended over the
/// picture, since the app started.
pub(crate) fn passes(app: &App) -> (usize, usize) {
    let ui = render(app);
    (ui.draws, ui.compositor.composites)
}

/// Reads back the [`Target`]: what the player sees.
pub(crate) fn picture(app: &App) -> Image {
    let world = app.sub_app(RenderApp).world();
    let gpu = world
        .resource::<RenderAssets<GpuImage>>()
        .get(app.world().resource::<Target>().handle.id())
        .unwrap();
    read(app, &gpu.texture)
}

/// Reads back what one document was drawn into, with premultiplied alpha.
pub(crate) fn drawn(app: &App, entity: Entity) -> Image {
    read(app, render(app).texture(entity).unwrap())
}

/// Reads back a texture.
pub(crate) fn read(app: &App, texture: &wgpu::Texture) -> Image {
    read_level(app, texture, 0)
}

/// Reads back a mip level of a texture.
pub(crate) fn read_level(app: &App, texture: &wgpu::Texture, level: u32) -> Image {
    let world = app.sub_app(RenderApp).world();
    let device = world.resource::<RenderDevice>();
    let queue = world.resource::<RenderQueue>();

    let (buffer, stride) = readback_level(device, queue, texture, level);
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = buffer.slice(..).get_mapped_range().unwrap();
    let width = (texture.width() >> level).max(1);
    Image {
        width,
        height: (texture.height() >> level).max(1),
        texels: data
            .chunks_exact(stride)
            .flat_map(|row| &row[..width as usize * 4])
            .copied()
            .collect(),
    }
}

/// The bytes of the screenshots that [`take_screenshot`] took.
#[derive(Resource, Default)]
pub(crate) struct Screenshots(pub(crate) Vec<Vec<u8>>);

/// Takes a screenshot of the [`Target`] in this frame, from a system.
pub(crate) fn take_screenshot(commands: &mut Commands, target: &Target) {
    commands
        .spawn(Screenshot::image(target.handle.clone()))
        .observe(
            |event: On<ScreenshotCaptured>, mut screenshots: ResMut<Screenshots>| {
                screenshots.0.push(event.image.data.clone().unwrap());
            },
        );
}

/// Runs 20 frames and returns the screenshots taken so far. The last ones may be
/// missing, because they arrive a few frames later.
pub(crate) fn run_and_collect_screenshots(app: &mut App) -> &[Vec<u8>] {
    for _ in 0..20 {
        run(app);
        std::thread::sleep(Duration::from_millis(5));
    }
    &app.world().resource::<Screenshots>().0
}
