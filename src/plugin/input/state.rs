//! What the input remembers between frames.

use super::{
    keyboard::ModifierKeys,
    pointer::{Clicks, Spot},
    touch::Gesture,
};
use bevy::input::mouse::MouseButton;
use bevy_ecs::prelude::*;
use glam::Vec2;
use std::collections::HashMap;

#[derive(Default, Resource)]
pub(in crate::plugin) struct State {
    // The window's pointer.
    /// Its position in physical pixels, if it is in the window.
    pub(super) position: Option<Vec2>,
    /// The document under it, or the one that a press holds, and where.
    pub(super) owner: Option<Spot>,
    /// The panel that the game declared. While a press holds a panel, this is the
    /// last point on that panel.
    pub(super) panel: Option<Spot>,
    /// The buttons that are down.
    pub(super) held: Vec<MouseButton>,
    /// The document that a press holds: it gets every step until all buttons are
    /// released.
    pub(super) pressed: Option<Entity>,
    /// Whether a press outside of all documents holds the pointer. No document
    /// gets a step then.
    pub(super) outside: bool,
    pub(super) clicks: Clicks,
    /// What the finger that has the pointer does.
    pub(super) touch: Option<Gesture>,
    /// The document from which the finger lifted in this frame.
    pub(super) lifted: Option<Entity>,

    // The keyboard.
    /// The document with key focus.
    pub(super) key: Option<Entity>,
    pub(super) keys: ModifierKeys,

    // The documents.
    /// Those that could get input in the last frame.
    pub(super) shown: Vec<Entity>,
    /// Those that had a focused element when it was last looked at.
    pub(super) focused: Vec<Entity>,
    /// What the input from the game needs, by document.
    pub(super) injected: HashMap<Entity, Injected>,

    // The window.
    /// Whether the window has no focus.
    pub(in crate::plugin) blurred: bool,
    /// Whether it lost focus in this frame.
    pub(super) lost_focus: bool,

    /// The pointers that were released in this frame. Picking must still see what
    /// they were on.
    #[cfg(feature = "picking")]
    pub(super) released: Vec<Pick>,
}

/// What [`UiInject`](super::UiInject) messages for one document share.
#[derive(Default)]
pub(super) struct Injected {
    pub clicks: Clicks,
    pub keys: ModifierKeys,
}

/// A document that a pointer is on.
#[cfg(feature = "picking")]
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Pick {
    /// The finger, or `None` for the mouse.
    pub touch: Option<u64>,
    pub document: Entity,
}

impl State {
    /// Forgets what counts for one frame only.
    pub(super) fn begin_frame(&mut self) {
        self.lost_focus = false;
        self.lifted = None;
        #[cfg(feature = "picking")]
        self.released.clear();
    }

    /// The document of the owner.
    pub(super) fn owner_entity(&self) -> Option<Entity> {
        self.owner.map(|spot| spot.document)
    }

    /// The document that has the window's pointer: the one that a press holds, or
    /// else the one that the pointer is over.
    pub(super) fn holder(&self) -> Option<Entity> {
        self.pressed.or(self.owner_entity())
    }

    /// What picking must see for the window's pointer.
    #[cfg(feature = "picking")]
    pub(super) fn pick(&self) -> Option<Pick> {
        Some(Pick {
            touch: self.touch.as_ref().map(|gesture| gesture.id),
            document: self.holder()?,
        })
    }

    /// Forgets the window's pointer, as if it had left the window with no button
    /// held.
    pub(super) fn clear_pointer(&mut self) {
        self.owner = None;
        self.position = None;
        self.pressed = None;
        self.panel = None;
        self.touch = None;
        self.held.clear();
        self.outside = false;
    }
}
