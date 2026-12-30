//! What observers of a sprite or a mesh behind a button receive.

use super::{super::support::*, Stage};
use crate::dump;
use bevy::{
    asset::Assets,
    input::{
        ButtonState,
        touch::TouchPhase::{Canceled, Ended, Moved, Started},
    },
    picking::{
        events::{
            PointerCancel, PointerClick, PointerMove, PointerOut, PointerOver, PointerPress,
            PointerRelease,
        },
        pointer::PointerId,
        prelude::Pickable,
    },
    prelude::{Color, Mesh, Mesh3d, Rectangle, Sprite},
};
use bevy_ecs::prelude::*;
use glam::Vec2;

#[test]
fn sprite_and_mesh_observers_receive_only_unclaimed_pointers() {
    #[derive(Resource, Default, Debug)]
    struct Observed(Vec<(PointerId, &'static str)>);
    for mesh in [false, true] {
        let mut stage = Stage::with_mesh_picking("picking");
        let app = &mut stage.app;
        app.init_resource::<Observed>();
        let target = if mesh {
            let handle = app
                .world_mut()
                .resource_mut::<Assets<Mesh>>()
                .add(Rectangle::new(200., 120.));
            app.world_mut()
                .spawn((Mesh3d(handle), Pickable::default()))
                .id()
        } else {
            app.world_mut()
                .spawn((
                    Sprite::from_color(Color::WHITE, Vec2::new(200., 120.)),
                    Pickable::default(),
                ))
                .id()
        };
        app.world_mut()
            .entity_mut(target)
            .observe(|e: On<PointerPress>, mut log: ResMut<Observed>| {
                log.0.push((e.pointer.id, "press"))
            })
            .observe(|e: On<PointerRelease>, mut log: ResMut<Observed>| {
                log.0.push((e.pointer.id, "release"))
            })
            .observe(|e: On<PointerClick>, mut log: ResMut<Observed>| {
                log.0.push((e.pointer.id, "click"))
            })
            .observe(|e: On<PointerMove>, mut log: ResMut<Observed>| {
                log.0.push((e.pointer.id, "move"))
            });
        let doc = show_page(app);
        run_until_shown(app, doc);
        assert!(
            instance(app, doc).hit_test(15., 18.).is_some(),
            "{}",
            dump::boxes(instance(app, doc))
        );
        let read = |stage: &mut Stage| {
            run(&mut stage.app);
            std::mem::take(&mut stage.app.world_mut().resource_mut::<Observed>().0)
        };
        let click = |stage: &mut Stage| {
            stage.left_button(ButtonState::Pressed);
            stage.left_button(ButtonState::Released);
            read(stage)
        };
        stage.move_to(120.);
        assert_eq!(
            read(&mut stage),
            [(PointerId::Mouse, "move")],
            "mesh={mesh}"
        );
        stage.move_to(15.);
        assert_eq!(click(&mut stage), [(PointerId::Mouse, "release")]);
        assert!(capture(&stage.app).pointer);
        stage.move_to(120.);
        assert_eq!(
            click(&mut stage),
            [(PointerId::Mouse, "move"), (PointerId::Mouse, "press")]
        );
        stage.move_to(15.);
        stage.left_button(ButtonState::Pressed);
        assert!(read(&mut stage).is_empty());
        stage.move_to(110.);
        assert!(read(&mut stage).is_empty());
        stage.left_button(ButtonState::Released);
        assert!(read(&mut stage).is_empty());
        stage.move_to(120.);
        assert_eq!(read(&mut stage), [(PointerId::Mouse, "move")]);
        assert_eq!(
            click(&mut stage),
            [
                (PointerId::Mouse, "press"),
                (PointerId::Mouse, "click"),
                (PointerId::Mouse, "release")
            ]
        );
        for phase in [Started, Ended] {
            for id in [42, 43] {
                stage.touch(id, phase, Vec2::splat(18.));
            }
            let events = read(&mut stage);
            assert!(!events.is_empty());
            assert!(
                events.iter().all(|(id, _)| *id == PointerId::Touch(43)),
                "{events:?}"
            );
        }
    }
}

/// A sprite of 200 by 120 px behind the button of a [`Stage`], with observers.
struct Picked(Stage);

/// What the sprite of [`Picked`] observed since the last frame.
#[derive(Resource, Default)]
struct Observed(Vec<&'static str>);

impl Picked {
    /// `name` is the folder's, which no other test may use.
    fn new(name: &str) -> Self {
        let mut stage = Stage::new(name);
        let app = &mut stage.app;
        app.init_resource::<Observed>();
        app.world_mut()
            .spawn((
                Sprite::from_color(Color::WHITE, Vec2::new(200., 120.)),
                Pickable::default(),
            ))
            .observe(|_: On<PointerOver>, mut log: ResMut<Observed>| log.0.push("over"))
            .observe(|_: On<PointerOut>, mut log: ResMut<Observed>| log.0.push("out"))
            .observe(|_: On<PointerPress>, mut log: ResMut<Observed>| log.0.push("press"))
            .observe(|_: On<PointerRelease>, mut log: ResMut<Observed>| log.0.push("release"))
            .observe(|_: On<PointerClick>, mut log: ResMut<Observed>| log.0.push("click"))
            .observe(|_: On<PointerCancel>, mut log: ResMut<Observed>| log.0.push("cancel"));
        let document = show_page(app);
        run_until_shown(app, document);
        Self(stage)
    }

    /// Clicks where the mouse is.
    fn click(&mut self) {
        self.0.left_button(ButtonState::Pressed);
        self.0.left_button(ButtonState::Released);
    }

    /// Runs a frame, and returns what the sprite observed in it.
    fn frame(&mut self) -> Vec<&'static str> {
        let app = &mut self.0.app;
        run(app);
        std::mem::take(&mut app.world_mut().resource_mut::<Observed>().0)
    }
}

#[test]
fn a_sprite_is_left_when_the_pointer_moves_to_a_button_and_clicks_it_in_one_frame() {
    let mut picked = Picked::new("picking-left");
    picked.0.move_to(120.);
    assert_eq!(picked.frame(), ["over"]);
    picked.0.move_to(15.);
    picked.click();
    assert_eq!(picked.frame(), ["out", "release"]);
    assert!(picked.frame().is_empty());
}

#[test]
fn a_sprite_is_entered_when_the_pointer_leaves_a_button_and_clicks_it_in_one_frame() {
    let mut picked = Picked::new("picking-entered");
    picked.0.move_to(15.);
    assert!(picked.frame().is_empty());
    picked.0.move_to(120.);
    picked.click();
    let observed = picked.frame();
    assert_eq!(observed.first(), Some(&"over"), "{observed:?}");
    assert!(observed.contains(&"press"), "{observed:?}");
}

#[test]
fn a_touch_dragged_off_a_button_is_not_seen_by_the_sprite_it_ends_over() {
    let mut picked = Picked::new("picking-touch");
    for last in [Ended, Canceled] {
        for (phase, x) in [(Started, 15.), (Moved, 120.), (last, 121.)] {
            picked.0.touch(5, phase, Vec2::new(x, 18.));
            assert!(picked.frame().is_empty(), "{phase:?} {last:?}");
        }
        assert!(picked.frame().is_empty(), "{last:?}");
    }
}
