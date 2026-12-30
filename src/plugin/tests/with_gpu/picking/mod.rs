//! Bevy's pointer events with a button in front of the game's entities.
//!
//! | File | What it tests |
//! | --- | --- |
//! | `observers` | what observers of a sprite or a mesh behind a button receive |
//! | `random` | random input, compared with the same input spread over more frames or without the document |

mod observers;
mod random;

use super::support::*;
use bevy::{
    app::{App, PluginGroupBuilder},
    input::{ButtonState, mouse::MouseButton, touch::TouchPhase},
    picking::prelude::MeshPickingPlugin,
    prelude::{Camera2d, Msaa, Transform},
    window::{PrimaryWindow, Window},
};
use bevy_ecs::prelude::*;
use glam::Vec2;

/// An app whose page has a button of 60 by 40 px at the top left, over a camera of a
/// window of 160 by 80 px.
struct Stage {
    app: App,
    window: Entity,
    _folder: Folder,
}

impl Stage {
    /// `name` is the folder's, which no other test may use.
    fn new(name: &str) -> Self {
        Self::build(name, |plugins| plugins, Transform::default())
    }

    /// As [`new`](Self::new), but meshes can be picked too.
    fn with_mesh_picking(name: &str) -> Self {
        let add = |plugins: PluginGroupBuilder| plugins.add(MeshPickingPlugin);
        Self::build(name, add, Transform::from_xyz(0., 0., 5.))
    }

    fn build(
        name: &str,
        plugins: fn(PluginGroupBuilder) -> PluginGroupBuilder,
        camera: Transform,
    ) -> Self {
        let folder = Folder::new(name);
        folder.write(
            "page.css",
            format!("{BASE} button{{width:60px;height:40px}}"),
        );
        folder.write("page.html", page("<button>go</button>"));
        let mut app = AppBuilder::new(&folder, 160, 80).plugins(plugins).build();
        let window = Window {
            resolution: (160, 80).into(),
            ..Default::default()
        };
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        app.world_mut().spawn((Camera2d, camera, Msaa::Off));
        Self {
            app,
            window,
            _folder: folder,
        }
    }

    /// Moves the mouse to `x`, at the height of the button.
    fn move_to(&mut self, x: f32) {
        send(&mut self.app, cursor_moved(self.window, Vec2::new(x, 18.)));
    }

    /// Presses or releases the left button where the mouse is.
    fn left_button(&mut self, state: ButtonState) {
        let message = mouse_button(self.window, MouseButton::Left, state);
        send(&mut self.app, message);
    }

    /// Writes both messages of a finger.
    fn touch(&mut self, id: u64, phase: TouchPhase, position: Vec2) {
        let touch = touch_input(self.window, id, phase, position);
        send(&mut self.app, touch);
        // Bevy's picking reads this one to forget a lifted finger.
        self.app.world_mut().write_message(touch);
    }
}
