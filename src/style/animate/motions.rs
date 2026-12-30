//! The motions of all elements of a document, and sampling them at a new
//! clock time.

use std::collections::{HashMap, HashSet};

use super::{Motion, MotionEvent, animation::Animation, apply_at, transition::Transition};
use crate::{
    NodeId, Owner,
    css::{PseudoElement, values::Display},
    style::ComputedStyle,
};

/// The motions of a document's elements and pseudo-elements, and the state of
/// the styling pass that samples them.
#[derive(Default)]
pub(crate) struct Motions {
    /// Only the owners with an animation or a transition.
    pub(super) by_owner: HashMap<Owner, Motion>,
    /// How many animations and transitions the document runs.
    pub(super) running: usize,
    /// The clock time of the styling pass, in seconds.
    pub(crate) now: f64,
    /// The number of the styling pass, which orders the events of
    /// transitions.
    pub(crate) generation: u64,
    /// Whether the document's first styling is done.
    pub(crate) loaded: bool,
    /// Whether a style has declared a transition. From then on, showing an
    /// element styles its subtree, which may start transitions.
    pub(crate) declared: bool,
    /// The elements that newly got a box in this pass. Their children newly
    /// get one too.
    pub(crate) entered: HashSet<NodeId>,
    /// The styles of elements without the motions of the elements themselves
    /// and of their ancestors, as computed in this pass. The style is none if
    /// it is the one that the element has.
    pub(crate) unanimated: HashMap<NodeId, Option<ComputedStyle>>,

    /// The events queued since they were last taken.
    pub(crate) events: Vec<MotionEvent>,
    /// How many times the motion of an element was sampled.
    pub(crate) sampled: u64,
    /// Whether an animation or a transition did not start because the
    /// document runs [`MAX_ANIMATIONS`](crate::limits::MAX_ANIMATIONS), since
    /// this flag was last cleared.
    pub(crate) left_out: bool,
}

impl Motions {
    /// Whether `owner` has animations or transitions.
    pub(crate) fn has(&self, owner: Owner) -> bool {
        self.by_owner.contains_key(&owner)
    }

    /// The elements with a motion that a later clock time may change.
    pub(crate) fn live_nodes(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.by_owner
            .iter()
            .filter(|(_, motion)| {
                !motion.transitions.is_empty() || motion.animations.iter().any(Animation::is_live)
            })
            .map(|(owner, _)| owner.node())
    }

    /// Whether a later clock time may change a motion.
    pub(crate) fn is_animating(&self) -> bool {
        self.live_nodes().next().is_some()
    }

    /// The style of `owner` at the pass's time, from the style that the
    /// cascade last gave it.
    ///
    /// It is none if `owner` has no motion, or if one of its animations moves
    /// a custom property, because that needs the cascade.
    pub(crate) fn resample(&mut self, owner: Owner) -> Option<ComputedStyle> {
        let mut motion = self.by_owner.remove(&owner)?;
        let needs_cascade = motion
            .animations
            .iter()
            .any(|animation| !animation.tracks.custom.is_empty());
        if needs_cascade {
            self.by_owner.insert(owner, motion);
            return None;
        }
        let style = self.sample(owner, &mut motion);
        if style.display == Display::None {
            // The box went when the transition of `display` ended, and the
            // other transitions go with it.
            self.running -= motion.transitions.len();
            for transition in std::mem::take(&mut motion.transitions) {
                transition.cancel(owner, self.now, &mut self.events);
            }
        }
        self.keep(owner, motion);
        Some(style)
    }

    /// The animated style of `motion` at the pass's time. Queues its events
    /// and drops the transitions that have ended.
    pub(super) fn sample(&mut self, owner: Owner, motion: &mut Motion) -> ComputedStyle {
        self.sampled += 1;
        for animation in &mut motion.animations {
            animation.advance(owner, self.now, !self.loaded, &mut self.events);
        }
        self.advance_transitions(owner, motion);
        apply_at(&motion.base, motion, self.now)
    }

    /// Samples the transitions of `motion` and queues their events. Takes out
    /// those that have ended and returns them.
    pub(super) fn advance_transitions(
        &mut self,
        owner: Owner,
        motion: &mut Motion,
    ) -> Vec<Transition> {
        for transition in &mut motion.transitions {
            transition.advance(owner, self.now, &mut self.events);
        }
        let (ended, running) = std::mem::take(&mut motion.transitions)
            .into_iter()
            .partition::<Vec<_>, _>(Transition::has_ended);
        motion.transitions = running;
        self.running -= ended.len();
        ended
    }

    /// Stores `motion` as that of `owner` if it runs anything.
    pub(super) fn keep(&mut self, owner: Owner, motion: Motion) {
        if motion.len() > 0 {
            self.by_owner.insert(owner, motion);
        }
    }

    /// Cancels the animations and transitions of `owner` and queues their
    /// events.
    pub(crate) fn cancel(&mut self, owner: Owner) {
        if let Some(motion) = self.by_owner.remove(&owner) {
            self.running -= motion.len();
            self.queue_cancelled(owner, motion.animations, motion.transitions);
        }
    }

    /// Queues the events of `animations` and `transitions` of `owner`, which
    /// are cancelled.
    pub(super) fn queue_cancelled(
        &mut self,
        owner: Owner,
        animations: Vec<Animation>,
        transitions: Vec<Transition>,
    ) {
        for animation in animations {
            animation.cancel(owner, self.now, &mut self.events);
        }
        for transition in transitions {
            transition.cancel(owner, self.now, &mut self.events);
        }
    }

    /// Forgets the animations and transitions of the element `node` and its
    /// pseudo-elements, which left the tree. They send no events.
    pub(crate) fn remove(&mut self, node: NodeId) {
        if self.by_owner.is_empty() {
            return;
        }
        let pseudo = PseudoElement::GENERATED.map(|pseudo| Owner::pseudo_of(node, pseudo));
        for owner in std::iter::once(Owner::from(node)).chain(pseudo) {
            if let Some(motion) = self.by_owner.remove(&owner) {
                self.running -= motion.len();
            }
        }
    }

    /// Keeps only the motions of the owners that `keep` accepts. The others
    /// send no events.
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(Owner) -> bool) {
        let running = &mut self.running;
        self.by_owner.retain(|&owner, motion| {
            let is_kept = keep(owner);
            if !is_kept {
                *running -= motion.len();
            }
            is_kept
        });
    }
}
