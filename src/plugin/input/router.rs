//! Which document gets a step of the window's pointer.

use super::{
    State,
    pointer::{PointerStep, Spot},
    shown::{Shown, is_on_screen},
};
use crate::{
    Clipboard, Document, Input,
    plugin::{UiDocument, UiInstance, instance::with_document},
};
use bevy::input::mouse::MouseButton;
use bevy_ecs::prelude::*;
use glam::Vec2;

/// The document under the window's pointer, or the one that a press holds, and
/// the position in its CSS px.
pub(in crate::plugin) fn window_pointer(world: &World) -> Option<(Entity, Vec2)> {
    let Spot { document, point } = world.resource::<State>().owner?;
    let is_shown = world.get::<UiDocument>(document)?.visible
        && !world.get::<UiInstance>(document)?.state.first_show;
    is_shown.then_some((document, point))
}

/// What a frame of input works on: the documents, and what is remembered about
/// them.
///
/// The methods here are about the pointer. Those for key focus are in `focus`,
/// those for fingers in `touch`, and the others where they are used.
pub(super) struct Router<'a> {
    pub world: &'a mut World,
    pub clipboard: &'a mut dyn Clipboard,
    pub state: &'a mut State,
    /// The documents that can get input, from the top to the bottom.
    pub shown: &'a [Shown],
}

impl Router<'_> {
    pub(super) fn is_shown(&self, entity: Entity) -> bool {
        self.shown.iter().any(|shown| shown.entity == entity)
    }

    /// Hands `input` to the document on `entity`.
    pub(super) fn send(&mut self, entity: Entity, input: Input) {
        with_document(self.world, entity, |document, sources, formatters| {
            document.handle(input, sources, formatters, self.clipboard);
        });
    }

    /// The document that gets a step at `position`, in physical pixels: the one
    /// that a press holds, or else the topmost screen document that has something
    /// there, or else the declared panel.
    pub(super) fn target(&self, position: Option<Vec2>) -> Option<Spot> {
        if let Some(pressed) = self.state.pressed {
            if !is_on_screen(self.world, pressed) {
                return self.state.panel;
            }
            let scale = self.world.get::<UiInstance>(pressed)?.viewport().scale;
            return Some(Spot {
                document: pressed,
                point: position? / scale,
            });
        }
        self.screen_target(position).or(self.state.panel)
    }

    fn screen_target(&self, position: Option<Vec2>) -> Option<Spot> {
        let position = position?;
        self.shown
            .iter()
            .filter(|shown| shown.on_screen)
            .find_map(|shown| {
                let point = position / shown.scale;
                let instance = self.world.get::<UiInstance>(shown.entity)?;
                takes_pointer(instance, point).then_some(Spot {
                    document: shown.entity,
                    point,
                })
            })
    }

    /// Hands a step of the pointer at `position` to its document, and updates who
    /// holds the pointer.
    pub(super) fn route(&mut self, position: Option<Vec2>, step: PointerStep) {
        self.state.position = position;
        if !self.state.outside {
            let target = self.target(position);
            if let PointerStep::Up(button) = step
                && target.is_none()
                && self.state.pressed.is_some()
            {
                self.release_nowhere(button);
                return;
            }
            self.deliver(target, step);
        }
        match step {
            PointerStep::Down { button, .. } => self.hold(button),
            PointerStep::Up(button) => self.release(button),
            PointerStep::Move | PointerStep::Wheel(_) => {}
        }
    }

    /// Makes `target` the owner and hands it the step.
    fn deliver(&mut self, target: Option<Spot>, step: PointerStep) {
        if target.map(|spot| spot.document) != self.state.owner_entity() {
            self.leave();
        }
        if let Some(spot) = target {
            with_document(
                self.world,
                spot.document,
                |document, sources, formatters| {
                    document.set_modifiers(self.state.keys.held());
                    let input = step.at(spot.point, document.viewport().scale);
                    document.handle(input, sources, formatters, self.clipboard);
                },
            );
        }
        self.state.owner = target;
    }

    /// Notes a press. The first button decides who holds the pointer, and who has
    /// key focus.
    fn hold(&mut self, button: MouseButton) {
        if !self.state.held.contains(&button) {
            self.state.held.push(button);
        }
        if self.state.pressed.is_none() && !self.state.outside {
            self.state.pressed = self.state.owner_entity();
            self.state.outside = self.state.pressed.is_none();
            self.move_key_focus(self.state.pressed);
        }
    }

    /// Notes a release. The last one ends the hold.
    fn release(&mut self, button: MouseButton) {
        self.state.held.retain(|held| *held != button);
        if !self.state.held.is_empty() {
            return;
        }
        self.state.outside = false;
        self.state.pressed = None;
        // A press can be dragged to where its document has nothing.
        if let Some(Spot { document, point }) = self.state.owner
            && is_on_screen(self.world, document)
            && !takes_pointer(self.world.get::<UiInstance>(document).unwrap(), point)
        {
            self.leave();
        }
    }

    /// Notes a release that has no position, because the pointer left the window.
    ///
    /// The press must end without a click. A release at a position outside of the
    /// document could click `<html>`.
    fn release_nowhere(&mut self, button: MouseButton) {
        self.state.held.retain(|held| *held != button);
        if self.state.held.is_empty() {
            self.cancel();
        }
    }

    /// Takes the pointer from its owner.
    pub(super) fn leave(&mut self) {
        if let Some(owner) = self.state.owner.take() {
            self.send(owner.document, Input::PointerLeave);
        }
    }

    /// Ends a press without a click, or else hover, and forgets the pointer.
    pub(super) fn cancel(&mut self) {
        if let Some(pressed) = self.state.pressed {
            // Losing the window's focus is what ends a press in a document.
            with_document(self.world, pressed, |document, sources, formatters| {
                document.handle(Input::Blur, sources, formatters, self.clipboard);
                document.handle(Input::Focus, sources, formatters, self.clipboard);
            });
        } else {
            self.leave();
        }
        self.state.clear_pointer();
    }
}

/// Whether a screen document takes a pointer at `point`: an element other than
/// `<html>` and `<body>` is there, or the viewport scrolls.
fn takes_pointer(document: &Document, point: Vec2) -> bool {
    let dom = document.dom();
    let scrolls = document
        .scroller()
        .and_then(|root| document.scroll_range(root))
        .is_some_and(|(x, y)| x > 0.0 || y > 0.0);
    document.hit_test(point.x, point.y).is_some_and(|hit| {
        scrolls || (Some(hit) != dom.document_element() && Some(hit) != dom.body())
    })
}
