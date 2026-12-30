//! What documents send: their events and actions become messages.

use super::{UiAction, UiEvent};
use crate::{
    Action, Event, EventInfo, EventKind, NodeId, PseudoElement,
    limits::MAX_QUEUED_EVENTS,
    plugin::{UiDocument, UiInstance, instance::log_diagnostics, sources::apply_writes},
};
use bevy_ecs::prelude::*;
use std::{
    collections::{HashMap, HashSet},
    mem,
};

/// Applies the writes of the two-way bindings of the document on `entity`, then
/// writes the events and actions that it queued.
///
/// Those of transitions and animations wait while the document is hidden. Once it
/// is shown, they come first.
pub(in crate::plugin) fn take_queues(world: &mut World, entity: Entity) {
    apply_writes(world, entity);
    let visible = world
        .get::<UiDocument>(entity)
        .is_some_and(|document| document.visible);
    let Some(mut instance) = world.get_mut::<UiInstance>(entity) else {
        return;
    };
    let instance = instance.bypass_change_detection();
    let reports = instance.interaction_mut().take_reports();
    let mut events = instance.take_events();
    let mut actions = instance.take_actions();
    if visible {
        instance.held.give_back(&mut events, &mut actions);
    } else {
        instance.held.hold_motion(&mut events, &mut actions);
    }
    log_diagnostics(world, entity, &reports);
    world.write_message_batch(events.into_iter().map(|event| UiEvent {
        document: entity,
        event,
    }));
    world.write_message_batch(actions.into_iter().map(|action| UiAction {
        document: entity,
        action,
    }));
}

/// The events of transitions and animations in a hidden document, and their
/// actions. They wait until it is shown.
#[derive(Default)]
pub(in crate::plugin) struct HeldMotion {
    events: Vec<Event>,
    actions: Vec<Action>,
}

impl HeldMotion {
    pub(in crate::plugin) fn is_empty(&self) -> bool {
        self.events.is_empty() && self.actions.is_empty()
    }

    /// Takes the events of motion, and their actions, out of the lists.
    fn hold_motion(&mut self, events: &mut Vec<Event>, actions: &mut Vec<Action>) {
        let held = (self.events.len(), self.actions.len());
        self.events
            .extend(events.extract_if(.., |event| event.info.motion.is_some()));
        self.actions
            .extend(actions.extract_if(.., |action| action.event.motion.is_some()));
        if held == (self.events.len(), self.actions.len()) {
            return;
        }
        drop_repeated_iterations(&mut self.events, &mut self.actions);
        // A document keeps as many until they are taken.
        self.events.truncate(MAX_QUEUED_EVENTS);
        self.actions.truncate(MAX_QUEUED_EVENTS);
    }

    /// Puts what waited in front of the lists.
    fn give_back(&mut self, events: &mut Vec<Event>, actions: &mut Vec<Action>) {
        if self.is_empty() {
            return;
        }
        events.splice(0..0, mem::take(&mut self.events));
        actions.splice(0..0, mem::take(&mut self.actions));
        drop_repeated_iterations(events, actions);
    }
}

/// Drops each `animationiteration` that a later event of the same animation
/// follows, with its actions.
///
/// A document that is shown again then sends what one long frame would send. After
/// skipped frames Chromium sends at most one iteration event per animation, and
/// none for an animation that ended.
fn drop_repeated_iterations(events: &mut Vec<Event>, actions: &mut Vec<Action>) {
    let mut last = HashMap::new();
    for (index, event) in events.iter().enumerate() {
        if let Some(animation) = Animation::of(event.kind, event.target, &event.info) {
            last.insert(animation, index);
        }
    }
    let mut kept = HashSet::new();
    let mut index = 0;
    events.retain(|event| {
        let this = index;
        index += 1;
        let Some(iteration) = Iteration::of(event.kind, event.target, &event.info) else {
            return true;
        };
        let is_last = last[&iteration.animation] == this;
        if is_last {
            kept.insert(iteration);
        }
        is_last
    });
    actions.retain(|action| {
        Iteration::of(action.kind, action.target, &action.event)
            .is_none_or(|iteration| kept.contains(&iteration))
    });
}

/// Which animation an event is about.
#[derive(PartialEq, Eq, Hash)]
struct Animation {
    target: NodeId,
    name: String,
    pseudo: Option<PseudoElement>,
}

impl Animation {
    /// `None` for an event of something else.
    fn of(kind: EventKind, target: NodeId, info: &EventInfo) -> Option<Self> {
        let motion = info.motion.as_ref()?;
        let animates = matches!(
            kind,
            EventKind::AnimationStart
                | EventKind::AnimationIteration
                | EventKind::AnimationEnd
                | EventKind::AnimationCancel
        );
        animates.then(|| Self {
            target,
            name: motion.name.clone(),
            pseudo: motion.pseudo,
        })
    }
}

/// Which `animationiteration` an event or an action is about.
#[derive(PartialEq, Eq, Hash)]
struct Iteration {
    animation: Animation,
    /// The bits of the elapsed time.
    elapsed: u32,
}

impl Iteration {
    /// `None` for an event of another kind.
    fn of(kind: EventKind, target: NodeId, info: &EventInfo) -> Option<Self> {
        if kind != EventKind::AnimationIteration {
            return None;
        }
        Some(Self {
            animation: Animation::of(kind, target, info)?,
            elapsed: info.motion.as_ref()?.elapsed.to_bits(),
        })
    }
}
