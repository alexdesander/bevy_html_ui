//! Dispatching an event: it is queued for the owner, and the elements on its
//! path send their markup actions.

use super::{Action, Event, EventInfo, EventKind, EventSource, Interaction, MotionInfo};
use crate::{
    Document, NodeId,
    bind::{ActionEvent, ArgumentReports, Formatters, Sources},
};

/// What the arguments of actions are evaluated with.
pub(super) struct Context<'a> {
    pub(super) sources: &'a dyn Sources,
    pub(super) formatters: &'a Formatters,
}

impl Document {
    /// Queues the event `kind` at `target`, and the actions of the elements on
    /// its path.
    ///
    /// An `input` event also queues the write of a two-way binding. The write
    /// happens even where a full queue leaves the event out.
    pub(super) fn dispatch(
        &mut self,
        state: &mut Interaction,
        kind: EventKind,
        target: NodeId,
        info: EventInfo,
        context: &Context,
    ) {
        if kind == EventKind::Input
            && let Some((location, message)) =
                self.queue_write(target, context.sources, context.formatters)
        {
            state.output.report(location, &message);
        }
        let event = Event {
            kind,
            target,
            info: info.clone(),
        };
        if state.output.push_event(event) {
            self.send_actions(state, kind, target, info, context);
        }
    }

    /// Dispatches each of `events` with the same `info`.
    pub(super) fn dispatch_all(
        &mut self,
        state: &mut Interaction,
        events: Vec<(EventKind, NodeId)>,
        info: &EventInfo,
        context: &Context,
    ) {
        for (kind, target) in events {
            self.dispatch(state, kind, target, info.clone(), context);
        }
    }

    /// Queues the actions that the event `kind` at `target` sends: those of
    /// each element from the target up, until one with `data-stop-<event>`.
    ///
    /// A disabled target sends none. Neither does a removed one, whose actions
    /// went with it.
    fn send_actions(
        &mut self,
        state: &mut Interaction,
        kind: EventKind,
        target: NodeId,
        info: EventInfo,
        context: &Context,
    ) {
        let name = kind.name();
        if !self.bindings().has_actions(name)
            || self.disabled(target)
            || !self.dom().contains(target)
        {
            return;
        }
        let path = if kind.bubbles() {
            self.chain(Some(target))
        } else {
            vec![target]
        };
        let stop = format!("data-stop-{name}");
        for element in path {
            let mut reports = ArgumentReports {
                diagnostics: &mut state.output.reports,
                failing: &mut state.output.failing,
            };
            let fired = self.bindings().fire(
                self.dom(),
                element,
                ActionEvent { name, target },
                context.sources,
                context.formatters,
                &mut reports,
            );
            for (name, args) in fired {
                let queued = state.output.push_action(Action {
                    name,
                    args,
                    target,
                    element,
                    event: info.clone(),
                    kind,
                });
                if !queued {
                    return;
                }
            }
            if self.dom().attribute(element, &stop).is_some() {
                break;
            }
        }
    }

    /// Dispatches the events that waited, then a `scroll` for each container in
    /// `scrolled` that still exists.
    pub(super) fn dispatch_pending(
        &mut self,
        state: &mut Interaction,
        scrolled: Vec<NodeId>,
        context: &Context,
    ) {
        let mut events = state.output.take_pending();
        for node in scrolled {
            if !self.dom().contains(node) {
                continue;
            }
            // The `scroll` of the viewport goes to the document node.
            let target = if Some(node) == self.scroller() {
                self.dom().root()
            } else {
                node
            };
            events.push(Event {
                kind: EventKind::Scroll,
                target,
                info: EventInfo::without_pointer(state, EventSource::Script),
            });
        }
        for Event { kind, target, info } in events {
            self.dispatch(state, kind, target, info, context);
        }
    }

    /// Keeps the events of transitions and animations for the next dispatch.
    pub(crate) fn push_motion_events(&mut self, events: Vec<(EventKind, NodeId, MotionInfo)>) {
        let state = self.interaction_mut();
        for (kind, target, motion) in events {
            let mut info = EventInfo::without_pointer(state, EventSource::Script);
            info.motion = Some(motion);
            state.output.push_pending(Event { kind, target, info });
        }
    }
}
