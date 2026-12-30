//! Input from the game to one document: [`UiInject`].

use super::{
    LOG_TARGET, Router, UiInject, UiInput,
    keyboard::{key_input, send_key},
    pointer::PointerStep,
    state::Injected,
};
use crate::{Handled, Input, plugin::instance::with_document};
use bevy::platform::time::Instant;
use bevy_ecs::{message::MessageCursor, prelude::*};
use std::{collections::HashMap, mem};

/// How many inputs a document takes per frame before moves and wheel steps are
/// dropped. Presses, releases and keys are never dropped.
const LIMIT: usize = 1024;

/// Reads the [`UiInject`] messages, and warns once about each problem.
#[derive(Default)]
pub(super) struct InjectReader {
    messages: MessageCursor<UiInject>,
    warned_not_finite: bool,
    warned_limit: bool,
}

/// The inputs for a document in this frame.
#[derive(Default)]
struct Pending {
    inputs: Vec<UiInput>,
    /// How many of them count for the limit. Moves do not, because moves without
    /// another input between them become one.
    count: usize,
}

impl InjectReader {
    /// The new inputs for the documents in `shown`.
    fn read(&mut self, world: &World, shown: &[Entity]) -> HashMap<Entity, Pending> {
        let mut pending = HashMap::<Entity, Pending>::new();
        let messages = world.resource::<Messages<UiInject>>();
        for UiInject { document, input } in self.messages.read(messages) {
            if !shown.contains(document) {
                continue;
            }
            if !input.is_finite() {
                if !mem::replace(&mut self.warned_not_finite, true) {
                    tracing::warn!(target: LOG_TARGET, "UiInject: dropped a non-finite position or wheel delta");
                }
                continue;
            }
            let Pending { inputs, count } = pending.entry(*document).or_default();
            let is_move = matches!(input, UiInput::PointerMove(_));
            if *count >= LIMIT && (is_move || matches!(input, UiInput::Wheel { .. })) {
                if !mem::replace(&mut self.warned_limit, true) {
                    tracing::warn!(
                        target: LOG_TARGET,
                        "UiInject: dropping moves and wheel steps past {LIMIT} inputs per document per frame"
                    );
                }
                continue;
            }
            if !is_move {
                *count += 1;
            } else if matches!(inputs.last(), Some(UiInput::PointerMove(_))) {
                inputs.pop();
            }
            inputs.push(input.clone());
        }
        pending
    }
}

impl Router<'_> {
    /// Hands the [`UiInject`] messages to their documents. `navigates` says
    /// whether keys navigate.
    pub(super) fn inject(&mut self, reader: &mut InjectReader, navigates: bool) {
        for (entity, pending) in reader.read(self.world, &self.state.shown) {
            let injected = self.state.injected.entry(entity).or_default();
            with_document(self.world, entity, |document, sources, formatters| {
                document.set_modifiers(self.state.keys.held());
                for input in pending.inputs {
                    input.send(injected, navigates, |input| {
                        document.handle(input, sources, formatters, self.clipboard)
                    });
                }
                // Injected input does not move key focus. Noted here, a focused
                // element is not new to `note_focus`.
                self.state.focused.retain(|&focused| focused != entity);
                if document.focused().is_some() {
                    self.state.focused.push(entity);
                }
            });
        }
    }
}

impl UiInput {
    fn is_finite(&self) -> bool {
        match self {
            Self::PointerMove(position)
            | Self::PointerDown { position, .. }
            | Self::PointerUp { position, .. } => position.is_finite(),
            Self::Wheel { position, delta } => {
                position.is_finite() && delta.css_pixels(1.).is_finite()
            }
            Self::PointerLeave | Self::Key(_) | Self::Navigate(_) => true,
        }
    }

    /// Sends this to a document as the inputs that it takes.
    fn send(
        self,
        injected: &mut Injected,
        navigates: bool,
        mut send: impl FnMut(Input) -> Handled,
    ) {
        send(match self {
            Self::PointerMove(position) => PointerStep::Move.at(position, 1.),
            Self::PointerDown { position, button } => {
                let clicks = injected.clicks.press(button, position, Instant::now());
                PointerStep::Down { button, clicks }.at(position, 1.)
            }
            Self::PointerUp { position, button } => PointerStep::Up(button).at(position, 1.),
            Self::PointerLeave => Input::PointerLeave,
            Self::Wheel { position, delta } => PointerStep::Wheel(delta).at(position, 1.),
            Self::Key(key) => {
                let modifiers = injected.keys.update(&key);
                let input = key_input(&key, modifiers);
                return send_key(input, key.text.as_deref(), navigates, send);
            }
            Self::Navigate(nav) => Input::Navigate(nav),
        });
    }
}
