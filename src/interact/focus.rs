//! Which element has focus, and moving it.
//!
//! | When focus moves | Events | Flags |
//! | --- | --- | --- |
//! | away from an element | `blur`, `focusout` | clears the flags |
//! | to an element | `focus`, `focusin` | `:focus`, and `:focus-within` on it and its ancestors |
//!
//! `:focus-visible` matches if the focus came from a key or a navigation action.
//! It matches after a press only on a text field, which takes keys. For focus
//! from Rust, it matches unless the last focus came from the pointer and no key
//! was pressed since.
//!
//! Focus that Rust or an update moves sends its events at the next input or
//! binding update.

use super::{Context, Event, EventInfo, EventKind, EventSource, Interaction, tab_order::tabindex};
use crate::{
    Document, ElementState, NodeId,
    css::values::{Display, Visibility},
};

impl Document {
    /// Focuses the element `node`, as of the last update. Returns false, and
    /// changes nothing, if it is not [focusable](Self::is_focusable).
    ///
    /// The events follow at the next [`handle`](Self::handle) or
    /// [`update_bindings`](Self::update_bindings).
    pub fn focus(&mut self, node: NodeId) -> bool {
        if !self.is_focusable(node) {
            return false;
        }
        self.with_interaction(|document, state| {
            let visible = !state.focus.from_pointer;
            document.focus_and_queue(state, Some(node), visible);
        });
        true
    }

    /// Clears focus. The events follow as for [`focus`](Self::focus).
    pub fn blur(&mut self) {
        self.with_interaction(|document, state| document.focus_and_queue(state, None, false));
    }

    /// The focused element.
    pub fn focused(&self) -> Option<NodeId> {
        self.interaction().focus.node
    }

    /// Whether the element `node` can take focus, as of the last update.
    ///
    /// These can: `a[href]`, `button`, `input`, `textarea`, `select`, and any
    /// element with a valid `tabindex`. A negative one only keeps it out of Tab
    /// order. An element cannot if it is not `visibility: visible`, or if it or
    /// an ancestor is disabled or `display: none`.
    pub fn is_focusable(&self, node: NodeId) -> bool {
        let dom = self.dom();
        let native = match dom.tag(node) {
            None => return false,
            Some("button" | "input" | "textarea" | "select") => true,
            Some("a") => dom.attribute(node, "href").is_some(),
            // In an open picker, the focused option is the highlighted one.
            Some("option") => dom.open_select_of(node).is_some(),
            Some(_) => false,
        };
        (native || tabindex(dom, node).is_some())
            && !self.disabled(node)
            && self
                .style(node)
                .is_some_and(|style| style.visibility == Visibility::Visible)
            && std::iter::successors(Some(node), |&up| dom.parent(up))
                .filter(|&up| dom.tag(up).is_some())
                .all(|up| {
                    self.style(up)
                        .is_some_and(|style| style.display != Display::None)
                })
    }

    /// Brings focus up to date after styling. Returns whether a flag changed.
    ///
    /// The first call also gives a new document its focus.
    pub(crate) fn fix_focus(&mut self) -> bool {
        self.with_interaction(|document, state| {
            state.restyled = false;
            let mut changed = false;
            if let Some(node) = state.focus.node {
                changed = document.recheck_focus(state, node);
            }
            if !state.focus.autofocus_done && state.focus.node.is_none() {
                changed |= document.find_first_focus(state);
            }
            state.focus.autofocus_done = true;
            changed
        })
    }

    /// Clears focus if the focused element `node` can no longer have it, or
    /// else moves `:focus-within` along with it. Returns whether a flag
    /// changed.
    fn recheck_focus(&mut self, state: &mut Interaction, node: NodeId) -> bool {
        if !self.is_focusable(node) {
            self.focus_and_queue(state, None, false);
            return true;
        }
        let chain = self.focus_chain(Some(node));
        if chain == state.focus.chain {
            return false;
        }
        self.set_focus_chain(state, chain);
        true
    }

    /// Gives a new document its focus. Returns whether a flag changed.
    ///
    /// The tree may be a clone of another document's, with the `FOCUS` flag on
    /// an element. That one keeps its focus. Otherwise the first focusable
    /// element with `autofocus` gets it.
    fn find_first_focus(&mut self, state: &mut Interaction) -> bool {
        let dom = self.dom();
        // One walk finds both.
        let mut autofocus = None;
        let focused = dom.descendants(dom.root()).find(|&node| {
            let has_focus = dom.state(node).contains(ElementState::FOCUS);
            let wanted =
                has_focus || (autofocus.is_none() && dom.attribute(node, "autofocus").is_some());
            if !wanted || !self.is_focusable(node) {
                return false;
            }
            if !has_focus {
                autofocus = Some(node);
            }
            has_focus
        });
        if let Some(node) = focused {
            // The flags are set already, and no events are due.
            state.focus.node = Some(node);
            state.focus.chain = self.focus_chain(Some(node));
            // A text field scrolls to its caret, as when it gets focus.
            self.caret_stale = true;
            return false;
        }
        if autofocus.is_some() {
            self.focus_and_queue(state, autofocus, true);
        }
        autofocus.is_some()
    }

    /// Moves focus to `new`, and dispatches the events with `info`.
    /// `:focus-visible` matches if `visible`.
    pub(super) fn focus_and_dispatch(
        &mut self,
        state: &mut Interaction,
        new: Option<NodeId>,
        visible: bool,
        info: &EventInfo,
        context: &Context,
    ) {
        let events = self.move_focus(state, new, visible, Some(context));
        self.dispatch_all(state, events, info, context);
    }

    /// Moves focus to `new`, and keeps the events for the next dispatch.
    /// `:focus-visible` matches if `visible`.
    fn focus_and_queue(&mut self, state: &mut Interaction, new: Option<NodeId>, visible: bool) {
        for (kind, target) in self.move_focus(state, new, visible, None) {
            let info = EventInfo::without_pointer(state, EventSource::Script);
            state.output.push_pending(Event { kind, target, info });
        }
    }

    /// Moves focus to `new` and sets the flags. Returns the events that the
    /// caller must send.
    ///
    /// Only the events of a composition that this ends are sent here: they are
    /// dispatched with `context`, or kept for the next dispatch without one.
    pub(super) fn move_focus(
        &mut self,
        state: &mut Interaction,
        new: Option<NodeId>,
        visible: bool,
        context: Option<&Context>,
    ) -> Vec<(EventKind, NodeId)> {
        let mut events = Vec::new();
        if new == state.focus.node {
            return events;
        }
        self.end_composition(state, context);
        self.dom_mut().reset_ime();
        if let Some(old) = state.focus.node.take() {
            // As in Chromium, a text field commits before it blurs.
            if let Some(change) = self.commit_field(old) {
                events.push((change, old));
            }
            self.field_blurred(old);
            let flags = ElementState::FOCUS | ElementState::FOCUS_VISIBLE;
            let _ = self.dom_mut().set_owned_state(old, flags, false);
            // As in Chromium, a removed element gets these too.
            events.push((EventKind::Blur, old));
            events.push((EventKind::FocusOut, old));
        }
        let chain = self.focus_chain(new);
        self.set_focus_chain(state, chain);
        if let Some(node) = new {
            let flags = if visible {
                ElementState::FOCUS | ElementState::FOCUS_VISIBLE
            } else {
                ElementState::FOCUS
            };
            let _ = self.dom_mut().set_owned_state(node, flags, true);
            state.focus.node = Some(node);
            self.field_focused(state, node);
            events.push((EventKind::Focus, node));
            events.push((EventKind::FocusIn, node));
        }
        self.close_picker_without_focus(state);
        events
    }

    /// The elements that match `:focus-within` while `node` has focus: it and
    /// its ancestors.
    ///
    /// Recorded from Chromium: an option of an open picker is alone, as the
    /// picker is in the top layer.
    fn focus_chain(&self, node: Option<NodeId>) -> Vec<NodeId> {
        match node {
            Some(option) if self.dom().open_select_of(option).is_some() => vec![option],
            _ => self.chain(node),
        }
    }

    /// Moves the `FOCUS_WITHIN` flag to the elements of `chain`.
    fn set_focus_chain(&mut self, state: &mut Interaction, chain: Vec<NodeId>) {
        let within = ElementState::FOCUS_WITHIN;
        for &node in &state.focus.chain {
            if !chain.contains(&node) {
                let _ = self.dom_mut().set_owned_state(node, within, false);
            }
        }
        for &node in &chain {
            let _ = self.dom_mut().set_owned_state(node, within, true);
        }
        state.focus.chain = chain;
    }

    /// The focused element, unless it was removed since the last update.
    pub(super) fn focused_in_tree(&self, state: &Interaction) -> Option<NodeId> {
        state.focus.node.filter(|&node| self.dom().contains(node))
    }
}
