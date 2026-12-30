//! The events of transitions and animations, in the order in which Chromium
//! sends them.

use std::collections::HashMap;

use smol_str::SmolStr;

use super::Document;
use crate::{
    Dom, NodeId,
    css::PseudoElement,
    interact::{EventKind, MotionInfo},
    style::animate::MotionEvent,
};

impl Document {
    /// Queues the events that the last styling pass sent, in the order of
    /// [`EventOrder::key`].
    pub(super) fn queue_motion_events(&mut self) {
        let mut events = std::mem::take(&mut self.motions.events);
        events.retain(|event| sends_events(event.owner.pseudo()));
        if events.is_empty() {
            return;
        }
        let dom = &self.dom;
        if events.len() > 1 {
            let order = EventOrder::new(dom, self.motions.generation);
            events.sort_by_key(|event| order.key(event));
        }
        let events = events
            .into_iter()
            .filter(|event| dom.contains(event.owner.node()))
            .map(|event| {
                let motion = MotionInfo {
                    name: event.name.to_string(),
                    elapsed: event.elapsed as f32,
                    pseudo: event.owner.pseudo(),
                };
                (event.kind, event.owner.node(), motion)
            })
            .collect();
        self.push_motion_events(events);
    }
}

/// Whether an element or its pseudo-element `pseudo` sends events. Chromium
/// keeps the parts of its controls in shadow trees, and they send none
/// (recorded).
fn sends_events(pseudo: Option<PseudoElement>) -> bool {
    !matches!(
        pseudo,
        Some(
            PseudoElement::ProgressBar
                | PseudoElement::ProgressValue
                | PseudoElement::SliderTrack
                | PseudoElement::SliderThumb
                | PseudoElement::Placeholder
                | PseudoElement::Picker
        )
    )
}

/// The order of the events of one styling pass.
struct EventOrder {
    /// The place of each node in the order of the tree.
    places: HashMap<NodeId, usize>,
    /// The number of the pass.
    generation: u64,
}

/// What events are sorted by, the most important first.
///
/// 1. In the first styling of a document, the events of animations that were
///    paused or had ended at their first sample come first.
/// 2. Transitions come before animations.
/// 3. The transitions that this pass started come after the others.
/// 4. Elements come in the order of the tree. The pseudo-elements of an
///    element come after it and before its children.
/// 5. Transitions come in the order of the passes that started them, then by
///    the name of their property. Animations come in the order of
///    `animation-name`.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct EventKey {
    is_later: bool,
    is_animation: bool,
    is_new_transition: bool,
    place: usize,
    pseudo: u8,
    generation: u64,
    position: usize,
    /// Empty for an animation.
    property: SmolStr,
}

impl EventOrder {
    fn new(dom: &Dom, generation: u64) -> EventOrder {
        let places = dom.descendants(dom.root()).enumerate();
        EventOrder {
            places: places.map(|(index, node)| (node, index)).collect(),
            generation,
        }
    }

    fn key(&self, event: &MotionEvent) -> EventKey {
        let is_transition = matches!(
            event.kind,
            EventKind::TransitionRun
                | EventKind::TransitionStart
                | EventKind::TransitionEnd
                | EventKind::TransitionCancel
        );
        let place = self.places.get(&event.owner.node()).copied();
        EventKey {
            is_later: !event.first,
            is_animation: !is_transition,
            is_new_transition: is_transition && event.generation == self.generation,
            place: place.unwrap_or(usize::MAX),
            pseudo: match event.owner.pseudo() {
                None => 0,
                Some(PseudoElement::Before) => 1,
                Some(_) => 2,
            },
            generation: event.generation,
            position: event.position,
            property: if is_transition {
                event.name.clone()
            } else {
                SmolStr::default()
            },
        }
    }
}
