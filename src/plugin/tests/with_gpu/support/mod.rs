//! What the tests with a GPU use.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `app` | builds an app, runs its frames |
//! | `target` | [`Target`]: the image that stands in for the window |
//! | `files` | the files of documents: pages, stylesheets and images |
//! | `documents` | loads, reloads, shows and changes documents |
//! | `pictures` | reads pictures back, and compares colors |
//! | `device` | destroys the GPU device |

mod app;
mod device;
mod documents;
mod files;
mod pictures;
mod target;

pub(super) use crate::plugin::tests::support::*;
pub(super) use app::*;
pub(super) use device::*;
pub(super) use documents::*;
pub(super) use files::*;
pub(super) use pictures::*;
pub(in crate::plugin) use target::Target;
pub(super) use target::{resize, target_image};

use bevy::{app::App, input::ButtonState, input::mouse::MouseButton};
use bevy_ecs::prelude::*;
use glam::Vec2;

/// Moves the mouse. These apps have no window, so the message names none.
pub(super) fn point(app: &mut App, position: Vec2) {
    send(app, cursor_moved(Entity::PLACEHOLDER, position));
}

/// Presses or releases the left button where the mouse is.
pub(super) fn left_button(app: &mut App, state: ButtonState) {
    send(
        app,
        mouse_button(Entity::PLACEHOLDER, MouseButton::Left, state),
    );
}
