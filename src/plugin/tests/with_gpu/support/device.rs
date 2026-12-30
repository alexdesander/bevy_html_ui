use super::render;
use bevy::app::App;
use bevy_ecs::{change_detection::Tick, prelude::*};
use bevy_render::{
    RenderApp,
    error_handler::{RenderErrorHandler, RenderErrorPolicy},
    renderer::RenderDevice,
};

/// Lets the renderer create a new device after a lost one.
pub(crate) fn recover_from_losses(app: &mut App) {
    app.insert_resource(RenderErrorHandler(|_, _, _| {
        RenderErrorPolicy::Recover(Default::default())
    }));
}

/// Whether rendering stands still after a lost device. Once it is false, the
/// renderer creates a new device.
#[derive(Resource)]
pub(crate) struct Stopped(pub(crate) bool);

/// Lets [`Stopped`] decide what follows a lost device. It starts as true.
pub(crate) fn stop_after_losses(app: &mut App) {
    app.insert_resource(Stopped(true))
        .insert_resource(RenderErrorHandler(|_, main, _| {
            if main.resource::<Stopped>().0 {
                RenderErrorPolicy::StopRendering
            } else {
                RenderErrorPolicy::Recover(Default::default())
            }
        }));
}

/// Destroys the GPU device, as a crash of the driver does. Returns the
/// `device_tick` of the renderer, which changes with the next device.
pub(crate) fn lose_device(app: &App) -> Tick {
    let tick = render(app).device_tick;
    let world = app.sub_app(RenderApp).world();
    let device = world.resource::<RenderDevice>().clone();
    device.wgpu_device().destroy();
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    tick
}
