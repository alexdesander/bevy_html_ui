//! The queues of events, actions and diagnostics that a document fills and its
//! owner takes.

use std::collections::HashMap;

use super::{Action, Event};
use crate::{
    Diagnostic, Document, EvalErrorKind, Location,
    diagnostic::Diagnostics,
    limits::{MAX_INPUT_EVENTS, MAX_QUEUED_EVENTS},
};

/// The events, actions and diagnostics that wait to be taken.
#[derive(Default)]
pub(super) struct Output {
    events: Vec<Event>,
    actions: Vec<Action>,
    /// Events of updates and of changes from Rust. The next input or binding
    /// update dispatches them.
    pending: Vec<Event>,
    /// How many events the input that is being handled has queued.
    queued: usize,
    /// Whether events or actions were left out since the queues were taken.
    /// This is reported once.
    left_out: bool,
    /// The diagnostics to report. Evaluating the arguments of an action adds to
    /// them.
    pub(super) reports: Diagnostics,
    /// The kinds of errors that an argument of an action failed with since it
    /// last succeeded, by the place of the argument. They are not reported
    /// again.
    pub(super) failing: HashMap<Location, Vec<EvalErrorKind>>,
}

impl Output {
    /// Starts the count of events that one input may dispatch.
    pub(super) fn begin_input(&mut self) {
        self.queued = 0;
    }

    /// Queues a dispatched event. Returns false if a queue is full and the
    /// event was left out.
    pub(super) fn push_event(&mut self, event: Event) -> bool {
        if self.queued >= MAX_INPUT_EVENTS || self.events.len() >= MAX_QUEUED_EVENTS {
            self.note_left_out();
            return false;
        }
        self.queued += 1;
        self.events.push(event);
        true
    }

    /// Queues an action. Returns false if the queue is full and the action was
    /// left out.
    pub(super) fn push_action(&mut self, action: Action) -> bool {
        if self.actions.len() >= MAX_QUEUED_EVENTS {
            self.note_left_out();
            return false;
        }
        self.actions.push(action);
        true
    }

    /// Keeps an event for the next dispatch.
    pub(super) fn push_pending(&mut self, event: Event) {
        if self.pending.len() >= MAX_QUEUED_EVENTS {
            self.note_left_out();
        } else {
            self.pending.push(event);
        }
    }

    pub(super) fn take_pending(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.pending)
    }

    pub(super) fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    #[cfg(feature = "plugin")]
    pub(super) fn has_output(&self) -> bool {
        !self.events.is_empty() || !self.actions.is_empty()
    }

    pub(super) fn take_reports(&mut self) -> Vec<Diagnostic> {
        std::mem::take(&mut self.reports).into_vec()
    }

    pub(super) fn report(&mut self, location: Location, message: &str) {
        self.reports.push(location, message);
    }

    fn note_left_out(&mut self) {
        if !self.left_out {
            self.left_out = true;
            let message = format!(
                "more than {MAX_QUEUED_EVENTS} events or actions wait to be taken, or one input dispatched more than {MAX_INPUT_EVENTS}: further ones are left out"
            );
            self.report(Location::START, &message);
        }
    }
}

impl Document {
    /// Takes the events dispatched since the last call, in order.
    ///
    /// At most [`MAX_QUEUED_EVENTS`] are kept. Further ones are left out, with
    /// one diagnostic from the next [`update_bindings`](Self::update_bindings).
    pub fn take_events(&mut self) -> Vec<Event> {
        let output = &mut self.interaction_mut().output;
        output.left_out = false;
        std::mem::take(&mut output.events)
    }

    /// Takes the actions sent since the last call, in order. They are bounded
    /// as [`take_events`](Self::take_events) says.
    pub fn take_actions(&mut self) -> Vec<Action> {
        let output = &mut self.interaction_mut().output;
        output.left_out = false;
        std::mem::take(&mut output.actions)
    }
}
