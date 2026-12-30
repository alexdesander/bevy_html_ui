//! Random input, compared with the same input spread over more frames or without the document.

use super::{super::support::*, Stage};
use crate::test_support::Random;
use bevy::{
    input::{
        ButtonState,
        mouse::{MouseButton, MouseScrollUnit},
        touch::TouchPhase::{self, Canceled, Ended, Moved, Started},
    },
    picking::{
        events::{
            PointerCancel, PointerClick, PointerDrag, PointerDragDrop, PointerDragEnd,
            PointerDragEnter, PointerDragLeave, PointerDragOver, PointerDragStart, PointerEnter,
            PointerLeave, PointerMove, PointerOut, PointerOver, PointerPress, PointerRelease,
            PointerScroll,
        },
        hover::HoverMap,
        pointer::PointerId,
        prelude::Pickable,
    },
    prelude::{Color, Sprite, Transform, Visibility},
    window::Window,
};
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::*;
use glam::Vec2;

/// Two sprites on a [`Stage`]: one behind the button, which ends at 80 px, and one
/// from 90 to 120 px. Past it is the window alone.
struct Scene {
    stage: Stage,
    document: Entity,
    group: Entity,
    near: Entity,
    far: Entity,
}

/// An event that the game observed.
struct Observed {
    pointer: PointerId,
    kind: &'static str,
    entity: Entity,
    /// The entity that is dragged over this one or dropped on it.
    dragged: Option<Entity>,
    detail: String,
}

#[derive(Resource, Default)]
struct Log(Vec<Observed>);

/// Adds observers that log each event once, for the entity that it was sent to.
macro_rules! log_events {
    ($app:expr, $($event:ident: |$e:ident| $dragged:expr, $detail:expr;)*) => {
        $($app.add_observer(|$e: On<$event>, mut log: ResMut<Log>| {
            if $e.original_event_target() == $e.event_target() {
                log.0.push(Observed {
                    pointer: $e.pointer.id,
                    kind: stringify!($event),
                    entity: $e.entity,
                    dragged: $dragged,
                    detail: $detail,
                });
            }
        });)*
    };
}

/// One message of the window.
#[derive(Clone, Copy, Debug)]
enum Step {
    Move(f32, f32),
    Button(MouseButton, ButtonState),
    Wheel,
    Touch(u64, TouchPhase, f32, f32),
}

impl Scene {
    /// `name` is the folder's, which no other test may use.
    fn new(name: &str) -> Self {
        let mut stage = Stage::new(name);
        let app = &mut stage.app;
        app.init_resource::<Log>();
        // The pointer enters and leaves the parent of both once.
        let group = app
            .world_mut()
            .spawn((Transform::default(), Visibility::default()))
            .id();
        let [near, far] = [(-40., 80.), (25., 30.)].map(|(x, width)| {
            app.world_mut()
                .spawn((
                    Sprite::from_color(Color::WHITE, Vec2::new(width, 80.)),
                    Transform::from_xyz(x, 0., 0.),
                    Pickable::default(),
                    ChildOf(group),
                ))
                .id()
        });
        log_events!(app,
            PointerOver: |e| None, String::new();
            PointerOut: |e| None, String::new();
            PointerEnter: |e| None, String::new();
            PointerLeave: |e| None, String::new();
            PointerPress: |e| None, format!("{:?}", e.button);
            PointerRelease: |e| None, format!("{:?}", e.button);
            PointerClick: |e| None, format!("{:?}", e.button);
            PointerMove: |e| None, format!("{}", e.delta);
            PointerScroll: |e| None, format!("{}", e.y);
            PointerCancel: |e| None, String::new();
            PointerDragStart: |e| None, format!("{:?}", e.button);
            PointerDrag: |e| None, format!("{:?} {} {}", e.button, e.delta, e.distance);
            PointerDragEnd: |e| None, format!("{:?} {}", e.button, e.distance);
            PointerDragEnter: |e| Some(e.dragged), format!("{:?}", e.button);
            PointerDragOver: |e| Some(e.dragged), format!("{:?}", e.button);
            PointerDragLeave: |e| Some(e.dragged), format!("{:?}", e.button);
            PointerDragDrop: |e| Some(e.dropped), format!("{:?}", e.button);
        );
        let document = show_page(app);
        run_until_shown(app, document);
        let mut scene = Self {
            stage,
            document,
            group,
            near,
            far,
        };
        // The pointer starts over the window alone.
        scene.play(&[Step::Move(150., 20.)]);
        scene.frame();
        scene.stage.app.world_mut().resource_mut::<Log>().0.clear();
        scene
    }

    /// Writes the messages of `steps`, for the next frame.
    fn play(&mut self, steps: &[Step]) {
        let window = self.stage.window;
        for &step in steps {
            let app = &mut self.stage.app;
            match step {
                Step::Move(x, y) => {
                    let position = Vec2::new(x, y);
                    // As winit does. A press after a touch looks the position up.
                    app.world_mut()
                        .get_mut::<Window>(window)
                        .unwrap()
                        .set_cursor_position(Some(position));
                    send(app, cursor_moved(window, position));
                }
                Step::Button(button, state) => send(app, mouse_button(window, button, state)),
                Step::Wheel => send(app, mouse_wheel(window, MouseScrollUnit::Pixel, 5.)),
                Step::Touch(id, phase, x, y) => self.stage.touch(id, phase, Vec2::new(x, y)),
            }
        }
    }

    /// Runs a frame.
    fn frame(&mut self) {
        run(&mut self.stage.app);
    }

    fn name(&self, entity: Entity) -> &'static str {
        match entity {
            e if e == self.document => "document",
            e if e == self.group => "group",
            e if e == self.near => "near",
            e if e == self.far => "far",
            e if e == self.stage.window => "window",
            _ => "other",
        }
    }

    /// What the pointer hovered in the last frame.
    fn hovered(&self, pointer: PointerId) -> Option<&'static str> {
        let hover = self
            .stage
            .app
            .world()
            .resource::<HoverMap>()
            .get(&pointer)?;
        assert!(hover.len() <= 1, "{hover:?}");
        hover.keys().next().map(|&entity| self.name(entity))
    }

    /// The events of each pointer since the last call.
    fn take(&mut self, pointers: [PointerId; 2]) -> [Vec<Event>; 2] {
        let log = std::mem::take(&mut self.stage.app.world_mut().resource_mut::<Log>().0);
        pointers.map(|pointer| {
            log.iter()
                .filter(|event| event.pointer == pointer)
                .map(|event| Event {
                    kind: event.kind,
                    entity: self.name(event.entity),
                    dragged: event.dragged.map(|dragged| self.name(dragged)),
                    detail: event.detail.clone(),
                })
                .collect()
        })
    }
}

/// An [`Observed`] event with names, to compare it with one of another app.
#[derive(PartialEq, Debug)]
struct Event {
    kind: &'static str,
    entity: &'static str,
    dragged: Option<&'static str>,
    detail: String,
}

/// A place on the button, the near sprite, the far one or the window.
fn place(random: &mut Random) -> (f32, f32) {
    let (left, width) = [(5, 50), (5, 50), (65, 13), (92, 26), (125, 30)][random.below(5)];
    (
        (left + random.below(width)) as f32,
        (8 + random.below(24)) as f32,
    )
}

/// The name of what is at `x`, with or without the document over it.
fn entity_at(x: f32, document: bool) -> &'static str {
    match x {
        x if x < 60. && document => "document",
        x if x < 80. => "near",
        x if (90. ..120.).contains(&x) => "far",
        _ => "window",
    }
}

/// Who has the mouse while a button is held.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hold {
    None,
    Document,
    Game,
}

/// Random input, and what is known about it.
struct RandomInput {
    random: Random,
    /// Where the mouse is.
    at: (f32, f32),
    hold: Hold,
    /// The buttons that are down.
    down: Vec<MouseButton>,
    /// Those of them whose press the UI still counts. A finger that takes over ends
    /// the presses of the mouse for the UI.
    known: Vec<MouseButton>,
    /// The finger that is down, and whether it pressed on the document.
    finger: Option<(u64, bool)>,
    /// The id of the last finger.
    fingers: u64,
}

/// The input of one round, by the mouse or by a finger.
struct Round {
    steps: Vec<Step>,
    touch: bool,
    /// What the pointer hovered before the round.
    old: Option<&'static str>,
    /// What it hovers after it.
    new: Option<&'static str>,
    /// Whether a button or the finger is released.
    release: bool,
    canceled: bool,
    /// Whether a press or a release belongs to another side than those around it.
    split: bool,
}

impl Round {
    /// Whether the document is involved.
    fn on_document(&self) -> bool {
        self.old == Some("document") || self.new == Some("document")
    }

    /// Whether the steps give the same events in one frame as in a frame each.
    /// Between two entities of the game, only Bevy's own rule is at work.
    fn fits_one_frame(&self) -> bool {
        let game = !self.touch && (!self.release || self.old == self.new);
        !self.canceled && !self.split && (self.on_document() || game)
    }
}

impl RandomInput {
    fn new() -> Self {
        Self {
            random: Random::new(1905),
            at: (150., 20.),
            hold: Hold::None,
            down: Vec::new(),
            known: Vec::new(),
            finger: None,
            fingers: 100,
        }
    }

    /// Draws the next round. `scene` tells what the pointers hover.
    fn round(&mut self, scene: &Scene) -> Round {
        if self.random.below(4) == 0 {
            self.touch_round(scene)
        } else {
            self.mouse_round(scene)
        }
    }

    /// A finger goes down if none is, may move, and may be lifted or canceled.
    fn touch_round(&mut self, scene: &Scene) -> Round {
        let random = &mut self.random;
        let mut steps = Vec::new();
        let mut release = false;
        let mut canceled = false;
        let (x, y) = place(random);
        let (id, on_document) = match self.finger {
            Some(finger) => finger,
            None => {
                self.fingers += 1;
                steps.push(Step::Touch(self.fingers, Started, x, y));
                self.hold = Hold::None;
                self.known.clear();
                (self.fingers, x < 60.)
            }
        };
        self.finger = Some((id, on_document));
        if random.below(2) == 0 {
            let (x, y) = place(random);
            steps.push(Step::Touch(id, Moved, x, y));
        }
        if random.below(2) == 0 {
            let (x, y) = match steps.last() {
                Some(&Step::Touch(_, _, x, y)) => (x, y),
                _ => (x, y),
            };
            let phase = if random.below(4) == 0 {
                Canceled
            } else {
                Ended
            };
            steps.push(Step::Touch(id, phase, x, y));
            // Bevy drops the hover of a canceled finger for its whole frame.
            canceled = phase == Canceled;
            release = true;
            self.finger = None;
        }
        Round {
            steps,
            touch: true,
            old: scene.hovered(PointerId::Touch(id)),
            new: on_document.then_some("document"),
            release,
            canceled,
            split: false,
        }
    }

    /// The mouse may move and scroll, and presses or releases up to three times.
    fn mouse_round(&mut self, scene: &Scene) -> Round {
        let mut steps = Vec::new();
        if self.random.below(3) > 0 {
            self.at = place(&mut self.random);
            steps.push(Step::Move(self.at.0, self.at.1));
        }
        if self.random.below(6) == 0 {
            steps.push(Step::Wheel);
        }
        let new = match self.hold {
            _ if self.finger.is_some() => entity_at(self.at.0, false),
            Hold::Document => "document",
            Hold::Game => entity_at(self.at.0, false),
            Hold::None => entity_at(self.at.0, true),
        };
        let mut round = Round {
            steps,
            touch: false,
            old: scene.hovered(PointerId::Mouse),
            new: Some(new),
            release: false,
            canceled: false,
            split: false,
        };
        // Whether a hold ended while the mouse was over the other side.
        let mut let_go = false;
        for _ in 0..self.random.below(4) {
            let button = [MouseButton::Left, MouseButton::Right][self.random.below(2)];
            let pressed = !self.down.contains(&button);
            // Bevy knows one hover a frame. So a press right after the end of a hold of
            // the other side goes where the document is, before or after it.
            round.split |= pressed && let_go;
            round.release |= !pressed;
            round.steps.push(Step::Button(
                button,
                if pressed {
                    self.down.push(button);
                    ButtonState::Pressed
                } else {
                    self.down.retain(|b| *b != button);
                    ButtonState::Released
                },
            ));
            if self.finger.is_some() {
                continue;
            }
            let over_document = entity_at(self.at.0, true) == "document";
            if pressed {
                if self.hold == Hold::None {
                    self.hold = if over_document {
                        Hold::Document
                    } else {
                        Hold::Game
                    };
                }
                self.known.push(button);
            } else {
                // The release of a press that a finger took over ends no hold.
                round.split |= !self.known.contains(&button);
                self.known.retain(|b| *b != button);
                if self.known.is_empty() {
                    let_go |= (self.hold == Hold::Document) != over_document;
                    self.hold = Hold::None;
                }
            }
        }
        let idle = self.finger.is_none() && self.down.is_empty() && round.steps.is_empty();
        if idle && round.old == Some("document") {
            // A whole drag off the document.
            self.at = place(&mut self.random);
            round.steps = vec![
                Step::Button(MouseButton::Left, ButtonState::Pressed),
                Step::Move(self.at.0, self.at.1),
                Step::Button(MouseButton::Left, ButtonState::Released),
            ];
            round.release = true;
        }
        round
    }
}

/// Only releases and clicks depend on which entity was hovered a frame earlier.
#[test]
fn steps_of_one_frame_give_the_pointer_events_of_a_frame_each() {
    let mut merged = Scene::new("picking-merged");
    let mut spread = Scene::new("picking-spread");
    let mut input = RandomInput::new();
    // The rounds of several steps in one frame: without a release on the document,
    // and with one.
    let mut together = [0; 2];
    let mut history = Vec::new();
    for index in 0..400 {
        let round = input.round(&merged);
        let steps = &round.steps;
        let one_frame = round.fits_one_frame();
        let pointers = [PointerId::Mouse, PointerId::Touch(input.fingers)];
        let active = usize::from(round.touch);
        history.push(format!("{one_frame} {steps:?}"));
        if one_frame {
            merged.play(steps);
            merged.frame();
            if round.new == Some("document") {
                for event in &merged.stage.app.world().resource::<Log>().0 {
                    let kind = event.kind;
                    if event.pointer == pointers[active]
                        && matches!(kind, "PointerClick" | "PointerPress" | "PointerOver")
                    {
                        let entity = event.entity;
                        assert_eq!(entity, merged.document, "round {index}, {kind}: {steps:?}");
                    }
                }
            }
            together[usize::from(round.on_document() && round.release)] +=
                usize::from(steps.len() > 1);
        } else {
            for &step in steps {
                merged.play(&[step]);
                merged.frame();
            }
        }
        for &step in steps {
            spread.play(&[step]);
            spread.frame();
        }
        let events = |scene: &mut Scene| {
            let mut events = scene.take(pointers);
            // Bevy tells a dragged entity that it is over itself only from the second frame on.
            for pointer in &mut events {
                pointer.retain(|event| event.dragged != Some(event.entity));
            }
            if one_frame && round.release && round.old != round.new {
                events[active]
                    .retain(|event| !matches!(event.kind, "PointerRelease" | "PointerClick"));
            }
            events
        };
        for scene in [&mut merged, &mut spread] {
            scene.frame();
        }
        let recent = &history[history.len().saturating_sub(4)..];
        assert_eq!(
            events(&mut merged),
            events(&mut spread),
            "round {index}, {:?}: {recent:#?}",
            input.hold
        );
    }
    assert!(together.iter().all(|&count| count > 30), "{together:?}");
}

/// The events of one pointer must not depend on the releases of another one over a
/// document.
#[test]
fn taps_on_a_document_change_nothing_for_the_mouse_and_a_second_finger() {
    const SECOND: u64 = 7;
    let mut tapped = Scene::new("picking-tapped");
    let mut alone = Scene::new("picking-alone");
    document_mut(&mut alone.stage.app, alone.document).visible = false;
    alone.frame();
    let mut random = Random::new(88);
    let mut first = None;
    let mut taps = 100;
    let mut second = false;
    let mut left = false;
    let mut history = Vec::new();
    for round in 0..800 {
        // The first finger stays the UI's pointer, so the others are all the game's.
        if first.is_none() {
            taps += 1;
            first = Some(taps);
            tapped.play(&[Step::Touch(taps, Started, 20., 20.)]);
        }
        let mut steps = Vec::new();
        if random.below(2) == 0 {
            let (x, y) = place(&mut random);
            steps.push(Step::Move(x, y));
        }
        if random.below(3) == 0 {
            left = !left;
            let state = if left {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            };
            steps.push(Step::Button(MouseButton::Left, state));
        }
        if random.below(2) == 0 {
            let (x, y) = place(&mut random);
            let phase = match second {
                false => Started,
                true => [Moved, Moved, Ended, Canceled][random.below(4)],
            };
            second = matches!(phase, Started | Moved);
            steps.push(Step::Touch(SECOND, phase, x, y));
        }
        for scene in [&mut tapped, &mut alone] {
            scene.play(&steps);
        }
        let lift = random.below(2) == 0;
        if lift {
            tapped.play(&[Step::Touch(first.take().unwrap(), Ended, 20., 20.)]);
        }
        history.push(format!("lift {lift} {steps:?}"));
        for scene in [&mut tapped, &mut alone] {
            scene.frame();
        }
        let others = [PointerId::Mouse, PointerId::Touch(SECOND)];
        let recent = &history[history.len().saturating_sub(4)..];
        assert_eq!(
            tapped.take(others),
            alone.take(others),
            "round {round}: {recent:#?}"
        );
    }
    assert!(taps > 300);
}

#[test]
fn a_tap_on_a_document_adds_no_drag_event_to_a_mouse_leaving_what_it_drags() {
    let mut scene = Scene::new("picking-drag-leaves");
    scene.play(&[Step::Touch(1, Started, 20., 20.), Step::Move(70., 20.)]);
    scene.frame();
    scene.play(&[Step::Button(MouseButton::Left, ButtonState::Pressed)]);
    scene.frame();
    // The drag starts and the first finger lifts, so the next one is the UI's.
    scene.play(&[Step::Move(72., 20.), Step::Touch(1, Ended, 20., 20.)]);
    scene.frame();
    scene.take([PointerId::Mouse; 2]);
    scene.play(&[
        Step::Touch(2, Started, 20., 20.),
        Step::Move(100., 20.),
        Step::Touch(2, Ended, 20., 20.),
    ]);
    scene.frame();
    let [events, _] = scene.take([PointerId::Mouse; 2]);
    let entered: Vec<_> = events
        .iter()
        .filter(|event| event.kind == "PointerDragEnter")
        .map(|event| event.entity)
        .collect();
    assert_eq!(entered, ["far"], "{events:#?}");
}
