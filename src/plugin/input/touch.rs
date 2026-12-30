//! Fingers. The first finger has the pointer until it lifts.
//!
//! On something that scrolls, a press waits: the finger may pan. If it lifts
//! without panning, the press and the release follow as a tap. Elsewhere the
//! finger acts as the mouse does.

#[cfg(feature = "picking")]
use super::state::Pick;
use super::{
    Router,
    pointer::{PointerStep, Spot},
    shown::is_on_screen,
};
use crate::{ControlKind, Document, NodeId, ScrollBehavior, plugin::UiInstance};
use bevy::{
    input::{mouse::MouseButton, touch::TouchPhase},
    platform::time::Instant,
};
use bevy_ecs::prelude::*;
use glam::Vec2;

/// How far a finger moves before it pans, in CSS px.
const PAN_DISTANCE: f32 = 8.0;

/// What the finger that has the pointer does. Points are in CSS px of the
/// document.
pub(super) struct Gesture {
    pub id: u64,
    start: Vec2,
    last: Vec2,
    /// What it can pan, from the inside to the outside. Empty if the press did
    /// not wait.
    scrollers: Vec<NodeId>,
    panning: bool,
    /// What it pans, until it lifts.
    panned: Option<NodeId>,
}

impl Gesture {
    /// Whether the press waits until the finger lifts.
    fn delays_press(&self) -> bool {
        !self.scrollers.is_empty()
    }

    /// Scrolls with the finger, which moved to `point`.
    fn pan(&mut self, document: &mut Document, point: Vec2) {
        if !self.panning && point.distance(self.start) <= PAN_DISTANCE {
            return;
        }
        self.panning = true;
        let delta = self.last - point;
        self.last = point;
        let instant = ScrollBehavior::Instant;
        if self.panned.is_none() {
            // The main direction decides which element scrolls.
            let (dx, dy) = if delta.y.abs() >= delta.x.abs() {
                (0., delta.y)
            } else {
                (delta.x, 0.)
            };
            self.panned = self
                .scrollers
                .iter()
                .copied()
                .find(|&node| document.user_scroll_taken(node, dx, dy, instant).is_some());
        }
        if let Some(node) = self.panned
            && let Some((dx, dy)) = document.user_scroll_taken(node, delta.x, delta.y, instant)
        {
            document.scroll_by_with(node, dx, dy, instant);
        }
    }
}

/// The elements that a finger at `point` can pan, from the inside to the outside.
///
/// Empty on a scrollbar, a range and the focused text field, where dragging does
/// something else.
fn scrollers_at(document: &Document, point: Vec2) -> Vec<NodeId> {
    let Some(hit) = document.hit_test(point.x, point.y) else {
        return Vec::new();
    };
    if document.scrollbar_at(point.x, point.y).is_some()
        || document.dom().control_kind(hit) == Some(ControlKind::Range)
        || document.caret_field() == Some(hit)
    {
        return Vec::new();
    }
    let mut scrollers = document.scrollers_from(hit);
    scrollers.retain(|&node| {
        [-1., 1.].into_iter().any(|delta| {
            document
                .user_scroll_taken(node, delta, delta, ScrollBehavior::Instant)
                .is_some()
        })
    });
    scrollers
}

impl Router<'_> {
    /// Handles what the finger `id` does at `position`, in physical pixels.
    pub(super) fn finger(&mut self, id: u64, phase: TouchPhase, position: Vec2) {
        let gesture = self.state.touch.as_ref();
        // Whether the press of this finger waits, if it is the one with the
        // pointer.
        let delayed = gesture
            .filter(|gesture| gesture.id == id)
            .map(Gesture::delays_press);
        match (phase, delayed) {
            (TouchPhase::Started, _) => self.finger_down(id, position),
            (_, None) => {}
            (TouchPhase::Moved, Some(true)) => {
                self.pan(position);
            }
            (TouchPhase::Moved, Some(false)) => self.route(Some(position), PointerStep::Move),
            (TouchPhase::Ended, Some(delayed)) => {
                self.note_lifted();
                self.finger_up(position, delayed);
            }
            (TouchPhase::Canceled, Some(delayed)) => {
                self.note_lifted();
                if delayed {
                    self.state.clear_pointer();
                } else {
                    self.cancel();
                }
            }
        }
    }

    fn finger_down(&mut self, id: u64, position: Vec2) {
        // A finger ends a press of the mouse.
        if !self.state.held.is_empty() {
            self.cancel();
        }
        self.leave();
        let target = self.target(Some(position));
        #[cfg(target_arch = "wasm32")]
        self.tell_browser(id, target);
        let (start, scrollers) = target.map_or((Vec2::ZERO, Vec::new()), |spot| {
            let instance = self.world.get::<UiInstance>(spot.document).unwrap();
            (spot.point, scrollers_at(instance, spot.point))
        });
        let gesture = Gesture {
            id,
            start,
            last: start,
            scrollers,
            panning: false,
            panned: None,
        };
        let delayed = gesture.delays_press();
        self.state.touch = Some(gesture);
        if delayed {
            self.state.pressed = target.map(|spot| spot.document);
            self.state.position = Some(position);
        } else {
            self.route(Some(position), PointerStep::Move);
            self.press(position);
        }
    }

    /// Ends the gesture. If the press waited, this is a tap or the end of a pan.
    fn finger_up(&mut self, mut position: Vec2, delayed: bool) {
        if delayed {
            let Some(document) = self.pan(position) else {
                return;
            };
            let gesture = self.state.touch.as_ref().unwrap();
            if gesture.panning {
                self.state.clear_pointer();
                return;
            }
            // The tap is where the finger landed. It may have drifted off a small
            // control.
            let start = gesture.start;
            if is_on_screen(self.world, document) {
                let instance = self.world.get::<UiInstance>(document).unwrap();
                position = start * instance.viewport().scale;
            } else {
                self.state.panel = Some(Spot {
                    document,
                    point: start,
                });
            }
            self.route(Some(position), PointerStep::Move);
            self.state.pressed = None;
            self.press(position);
        }
        self.route(Some(position), PointerStep::Up(MouseButton::Left));
        self.leave();
        self.state.clear_pointer();
    }

    /// Pans with the finger. Returns the document that it is on.
    ///
    /// If the document is gone, this ends the gesture and returns `None`.
    fn pan(&mut self, position: Vec2) -> Option<Entity> {
        self.state.position = Some(position);
        let Some(Spot { document, point }) = self.target(Some(position)) else {
            self.state.clear_pointer();
            return None;
        };
        let gesture = self.state.touch.as_mut().unwrap();
        let mut instance = self.world.get_mut::<UiInstance>(document).unwrap();
        gesture.pan(instance.bypass_change_detection(), point);
        #[cfg(target_arch = "wasm32")]
        if gesture.panning {
            let id = gesture.id;
            self.tell_browser(id, None);
        }
        Some(document)
    }

    fn press(&mut self, position: Vec2) {
        let button = MouseButton::Left;
        let clicks = self.state.clicks.press(button, position, Instant::now());
        self.route(Some(position), PointerStep::Down { button, clicks });
    }

    /// Notes for the rest of the frame which document the finger was on.
    fn note_lifted(&mut self) {
        self.state.lifted = self.state.pressed;
        #[cfg(feature = "picking")]
        if let Some(document) = self.state.pressed {
            let touch = self.state.touch.as_ref().map(|gesture| gesture.id);
            self.state.released.push(Pick { touch, document });
        }
    }

    /// Tells the hidden text field of the browser what a tap at `target` would
    /// focus. It must take focus in the browser's own event, before the next
    /// frame.
    #[cfg(target_arch = "wasm32")]
    fn tell_browser(&self, id: u64, target: Option<Spot>) {
        let screen_target = target.filter(|spot| is_on_screen(self.world, spot.document));
        let hit = screen_target
            .and_then(|spot| Some((self.world.get::<UiInstance>(spot.document)?, spot.point)));
        self.world
            .non_send::<crate::plugin::web::Bridge>()
            .touch(id, hit);
    }
}
