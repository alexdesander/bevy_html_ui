//! What a key does.
//!
//! A key sends `keydown` or `keyup` to the focused element, or to the body.
//! Then the first of these that uses the key takes it:
//!
//! 1. an open composition, which takes every key
//! 2. the focused text field
//! 3. the focused range slider
//! 4. the focused select, or the open picker
//! 5. the scroll containers around the focused element
//!
//! A key that navigates does not scroll, and the other way round. The arrows
//! only make navigation actions, which scroll where they find no element.
//! PageUp, PageDown, Home and End make none.

use super::{Clipboard, Context, EventInfo, EventKind, EventSource, Interaction, KeyInput};
use crate::{Document, ElementState, NodeId};

impl Document {
    /// Handles a key, and returns whether a control used it. It must then make
    /// no navigation action.
    pub(super) fn handle_key(
        &mut self,
        state: &mut Interaction,
        key: &KeyInput,
        context: &Context,
        clipboard: &mut dyn Clipboard,
    ) -> bool {
        if key.pressed {
            state.focus.from_pointer = false;
            // Recorded from Chromium: a key makes the focus visible on an
            // element that the pointer focused.
            if let Some(node) = self.focused_in_tree(state) {
                let _ = self
                    .dom_mut()
                    .set_owned_state(node, ElementState::FOCUS_VISIBLE, true);
            }
        }
        let Some(target) = self.key_target(state) else {
            return false;
        };
        let kind = if key.pressed {
            EventKind::KeyDown
        } else {
            EventKind::KeyUp
        };
        let composing = self.composing(target);
        let info = EventInfo {
            composing,
            ..key_info(state, key)
        };
        self.dispatch(state, kind, target, info, context);
        if composing || self.field_key(state, key, context, clipboard) {
            return true;
        }
        let focused = self.focused_in_tree(state);
        if self.slider_key(state, focused, key, context)
            || self.select_key(state, focused, key, context)
        {
            return true;
        }
        self.scroll_key(focused, key);
        false
    }

    /// The element that keys and `cancel` go to: the focused one, or the body.
    pub(super) fn key_target(&self, state: &Interaction) -> Option<NodeId> {
        let dom = self.dom();
        self.focused_in_tree(state)
            .or_else(|| dom.body())
            .or_else(|| dom.document_element())
    }
}

/// The information of an event that `key` causes.
pub(super) fn key_info(state: &Interaction, key: &KeyInput) -> EventInfo {
    EventInfo {
        modifiers: key.modifiers,
        key: Some(key.clone()),
        ..EventInfo::without_pointer(state, EventSource::Keyboard)
    }
}
