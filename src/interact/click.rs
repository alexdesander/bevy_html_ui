//! What a click does to controls, as recorded from Chromium.
//!
//! - A checkbox toggles, or a radio is checked, before `click` is dispatched.
//!   `input` and `change` follow at the control if it changed.
//! - A label focuses and clicks its control. It does not if the click was on
//!   the control or on other interactive content inside the label.
//! - An option of an open picker is picked, as `select` says.

use super::{Context, EventInfo, EventKind, EventSource, Interaction};
use crate::{ControlKind, Document, NodeId};

impl Document {
    /// Dispatches `click` at `target`, and does what it does to controls.
    pub(super) fn click(
        &mut self,
        state: &mut Interaction,
        target: NodeId,
        info: EventInfo,
        context: &Context,
    ) {
        let interactive = self.nearest_interactive(target);
        if self.click_option(state, target, &info, context) {
            self.dispatch(state, EventKind::Click, target, info, context);
            return;
        }
        match interactive {
            Some(label) if self.dom().control_kind(label) == Some(ControlKind::Label) => {
                self.click_label(state, label, target, info, context);
            }
            _ => self.click_control(state, interactive, target, info, context),
        }
    }

    /// A click at `target`, whose nearest interactive element is `interactive`.
    /// A label does nothing here.
    fn click_control(
        &mut self,
        state: &mut Interaction,
        interactive: Option<NodeId>,
        target: NodeId,
        info: EventInfo,
        context: &Context,
    ) {
        let checkable = interactive.filter(|&node| {
            let kind = self.dom().control_kind(node);
            matches!(kind, Some(ControlKind::Checkbox | ControlKind::Radio))
        });
        let changed = checkable.filter(|&control| self.toggle(control));
        self.dispatch(state, EventKind::Click, target, info.clone(), context);
        if let Some(control) = changed {
            self.dispatch(state, EventKind::Input, control, info.clone(), context);
            self.dispatch(state, EventKind::Change, control, info, context);
        }
    }

    /// A click at `target` inside `label`, which goes on to the control of the
    /// label.
    fn click_label(
        &mut self,
        state: &mut Interaction,
        label: NodeId,
        target: NodeId,
        info: EventInfo,
        context: &Context,
    ) {
        self.dispatch(state, EventKind::Click, target, info.clone(), context);
        let Some(control) = self.dom().labeled_control(label) else {
            return;
        };
        if self.disabled(control) || self.chain(Some(target)).contains(&control) {
            return;
        }
        if self.is_focusable(control) {
            let by_pointer = info.source == EventSource::Pointer;
            state.focus.from_pointer = by_pointer;
            self.focus_and_dispatch(state, Some(control), !by_pointer, &info, context);
        }
        // No other label forwards this click again.
        let interactive = self.nearest_interactive(control);
        self.click_control(state, interactive, control, info, context);
    }

    /// The nearest interactive element that is `target` or around it. It takes
    /// the click, so a control inside a label comes before the label.
    fn nearest_interactive(&self, target: NodeId) -> Option<NodeId> {
        self.chain(Some(target))
            .into_iter()
            .find(|&node| self.is_interactive(node))
    }

    /// Whether `node` is interactive content, as Chromium decides it for
    /// labels.
    fn is_interactive(&self, node: NodeId) -> bool {
        let dom = self.dom();
        match dom.tag(node) {
            Some("button" | "input" | "textarea" | "select" | "label") => true,
            Some("a") => dom.attribute(node, "href").is_some(),
            Some("img") => dom.attribute(node, "usemap").is_some(),
            _ => false,
        }
    }

    /// Toggles a checkbox, which also ends its indeterminate state, or checks a
    /// radio. Returns whether its checkedness changed.
    fn toggle(&mut self, control: NodeId) -> bool {
        let dom = self.dom_mut();
        let was_checked = dom.checked(control);
        if dom.control_kind(control) == Some(ControlKind::Checkbox) {
            dom.set_indeterminate(control, false);
            dom.set_checked(control, !was_checked);
            return true;
        }
        dom.set_checked(control, true);
        !was_checked
    }
}
