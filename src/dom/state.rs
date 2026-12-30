//! The state flags of an element, which pseudo-classes such as `:hover`
//! match.

use super::{Dirt, Dom, DomError, NodeId, bit_set};

bit_set! {
    /// The state flags of an element. State pseudo-classes such as `:hover`
    /// match them.
    pub ElementState(u16) {
        /// `:hover`.
        HOVER = 0;
        /// `:active`.
        ACTIVE = 1;
        /// `:focus`.
        FOCUS = 2;
        /// `:focus-visible`.
        FOCUS_VISIBLE = 3;
        /// `:disabled`.
        DISABLED = 4;
        /// `:checked`.
        CHECKED = 5;
        /// `:focus-within`: set on the focused element and its ancestors.
        FOCUS_WITHIN = 6;
        /// `:indeterminate`.
        INDETERMINATE = 7;
        /// `:placeholder-shown`.
        PLACEHOLDER_SHOWN = 8;
        /// `:read-write`. `:read-only` matches where it is not set.
        READ_WRITE = 9;
        /// `:open`: a `<select>` whose picker shows.
        OPEN = 10;
    }
}

impl ElementState {
    /// The flags that belong to focus.
    pub(crate) const FOCUS_FLAGS: ElementState =
        ElementState(Self::FOCUS.0 | Self::FOCUS_VISIBLE.0 | Self::FOCUS_WITHIN.0);

    /// The flags that follow from the attributes and the state of a form
    /// control.
    const DERIVED_FLAGS: ElementState = ElementState(
        Self::DISABLED.0
            | Self::CHECKED.0
            | Self::INDETERMINATE.0
            | Self::PLACEHOLDER_SHOWN.0
            | Self::READ_WRITE.0,
    );

    /// The flags that belong to the form controls: the derived ones, and the
    /// one that opening a picker sets.
    const CONTROL_FLAGS: ElementState = ElementState(Self::DERIVED_FLAGS.0 | Self::OPEN.0);

    fn with(self, flags: ElementState, on: bool) -> ElementState {
        if on {
            ElementState(self.0 | flags.0)
        } else {
            ElementState(self.0 & !flags.0)
        }
    }
}

impl Dom {
    /// An element's state flags.
    pub fn state(&self, node: NodeId) -> ElementState {
        self.element(node)
            .map_or(ElementState::empty(), |element| element.state)
    }

    /// Sets the flags of `state` on an element if `on`, else clears them.
    ///
    /// Some flags have an owner that keeps them right. A `state` that holds
    /// one of them changes nothing, and is a debug assertion:
    ///
    /// - `FOCUS`, `FOCUS_VISIBLE` and `FOCUS_WITHIN` belong to focus, which
    ///   moves only through [`Document::focus`](crate::Document::focus),
    ///   [`Document::blur`](crate::Document::blur) and input.
    /// - `DISABLED`, `CHECKED`, `INDETERMINATE`, `PLACEHOLDER_SHOWN`,
    ///   `READ_WRITE` and `OPEN` belong to the form controls, which derive
    ///   them from their attributes and values. See
    ///   [`set_value`](Self::set_value) and
    ///   [`set_checked`](Self::set_checked).
    ///
    /// # Errors
    /// [`DomError::NoSuchNode`] or [`DomError::NotAnElement`].
    pub fn set_state(
        &mut self,
        node: NodeId,
        state: ElementState,
        on: bool,
    ) -> Result<(), DomError> {
        self.element_mut(node)?;
        if state.intersects(ElementState::FOCUS_FLAGS) {
            debug_assert!(false, "focus flags change only through focus and blur");
            return Ok(());
        }
        if state.intersects(ElementState::CONTROL_FLAGS) {
            debug_assert!(
                false,
                "control flags follow the controls' attributes and values"
            );
            return Ok(());
        }
        self.set_owned_state(node, state, on)
    }

    /// As [`set_state`](Self::set_state), but it takes every flag. It is for
    /// the owners of the flags that `set_state` refuses.
    pub(crate) fn set_owned_state(
        &mut self,
        node: NodeId,
        state: ElementState,
        on: bool,
    ) -> Result<(), DomError> {
        self.update_state(node, |old| old.with(state, on))
    }

    /// Gives the form control `node` the flags that follow from its
    /// attributes and state.
    pub(crate) fn sync_flags(&mut self, node: NodeId) {
        let flags = self.control_flags(node);
        // What is no element has no flags to update.
        let _ = self.update_state(node, |old| {
            old.with(ElementState::DERIVED_FLAGS, false) | flags
        });
    }

    /// Changes an element's flags, and marks it if they differ.
    fn update_state(
        &mut self,
        node: NodeId,
        change: impl FnOnce(ElementState) -> ElementState,
    ) -> Result<(), DomError> {
        let element = self.element_mut(node)?;
        let old = element.state;
        let new = change(old);
        if new != old {
            element.changed_state |= ElementState(new.0 ^ old.0);
            element.state = new;
            self.mark(node.index, Dirt::STATE);
        }
        Ok(())
    }
}
