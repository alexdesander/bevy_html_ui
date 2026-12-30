//! Pointers: where they are, their steps, and how clicks are counted.

use super::UiWheel;
use crate::{Button, Input};
use bevy::{input::mouse::MouseButton, platform::time::Instant};
use bevy_ecs::prelude::*;
use glam::Vec2;
use std::time::Duration;

/// The panel under the window's pointer, and the position in its CSS px.
///
/// Set this in each frame in
/// [`HtmlUiSystems::Inject`](crate::HtmlUiSystems::Inject), or set it to
/// `None` if the pointer is on no panel.
///
/// During a press, go on with points on the panel's plane, also beyond its edges.
/// While the panel is missing or another one is set, the last point stays until
/// the release.
#[derive(Resource, Default)]
pub struct UiPanelCursor(pub Option<(Entity, Vec2)>);

/// The window's pointer as of this frame. It is up to date in
/// [`HtmlUiSystems::Inject`](crate::HtmlUiSystems::Inject).
#[derive(Resource, Clone, Copy, Default, Debug, PartialEq)]
pub struct UiPointer {
    /// Logical pixels from the top left of the window.
    pub position: Option<Vec2>,
    /// The finger that has the pointer, also in the frame in which it lifts.
    /// `None` for the mouse.
    pub touch: Option<u64>,
}

/// A point in a document.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::plugin) struct Spot {
    /// The entity of the document.
    pub document: Entity,
    /// CSS px from the top left of its viewport.
    pub point: Vec2,
}

/// What a pointer does at its position.
#[derive(Clone, Copy)]
pub(super) enum PointerStep {
    Move,
    Down {
        button: MouseButton,
        /// 1 for a single click, 2 for a double click, and so on.
        clicks: u8,
    },
    Up(MouseButton),
    Wheel(UiWheel),
}

impl PointerStep {
    /// The input for a document. `point` is in CSS px, and `scale` is how many
    /// pixels of the wheel make one.
    pub(super) fn at(self, point: Vec2, scale: f32) -> Input {
        let Vec2 { x, y } = point;
        match self {
            Self::Move => Input::PointerMove { x, y },
            Self::Down { button, clicks } => Input::PointerDown {
                x,
                y,
                button: document_button(button),
                clicks,
            },
            Self::Up(button) => Input::PointerUp {
                x,
                y,
                button: document_button(button),
            },
            Self::Wheel(delta) => {
                let delta = delta.css_pixels(scale);
                Input::Wheel {
                    x,
                    y,
                    dx: delta.x,
                    dy: delta.y,
                }
            }
        }
    }
}

fn document_button(button: MouseButton) -> Button {
    match button {
        MouseButton::Left => Button::Primary,
        MouseButton::Right => Button::Secondary,
        MouseButton::Middle => Button::Middle,
        MouseButton::Back => Button::Back,
        MouseButton::Forward => Button::Forward,
        MouseButton::Other(number) => Button::Other(number.try_into().unwrap_or(u8::MAX)),
    }
}

/// Counts the presses that follow each other at one place.
#[derive(Default)]
pub(super) struct Clicks {
    last: Option<Press>,
}

struct Press {
    button: MouseButton,
    position: Vec2,
    time: Instant,
    clicks: u8,
}

impl Clicks {
    /// How long after a press the next one is counted with it.
    const INTERVAL: Duration = Duration::from_millis(500);
    /// How far from a press the next one is counted with it, in the unit of the
    /// positions.
    const DISTANCE: f32 = 4.0;

    /// Counts a press of `button` at `position` at the time `now`.
    pub(super) fn press(&mut self, button: MouseButton, position: Vec2, now: Instant) -> u8 {
        let clicks = match &self.last {
            Some(last)
                if last.button == button
                    && now.saturating_duration_since(last.time) <= Self::INTERVAL
                    && last.position.distance(position) <= Self::DISTANCE =>
            {
                last.clicks.saturating_add(1)
            }
            _ => 1,
        };
        self.last = Some(Press {
            button,
            position,
            time: now,
            clicks,
        });
        clicks
    }
}
