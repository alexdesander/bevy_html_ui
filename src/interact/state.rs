//! What a document remembers from one input to the next.

use std::time::Duration;

use super::{
    Button, Modifiers, field::FieldInput, output::Output, pointer::ClickPress,
    scrollbar::ScrollbarPress, slider::SliderPress,
};
use crate::{ControlKind, Diagnostic, Document, Dom, Location, NodeId};

/// The interaction state of a document.
///
/// The methods that handle an input take it as an argument beside the document,
/// which [`Document::with_interaction`] makes possible.
#[derive(Default)]
pub(crate) struct Interaction {
    /// The real time that the owner gave last. The caret blinks by it.
    pub(crate) now: Duration,
    /// Whether the window lost focus, with no input since that shows it has
    /// focus again. The caret is hidden meanwhile.
    pub(crate) window_blurred: bool,
    /// Whether the elements under the pointer may have changed since hover was
    /// computed.
    pub(crate) hover_stale: bool,
    /// Whether elements were styled since focus was last checked.
    pub(crate) restyled: bool,
    /// The modifier keys that events carry.
    pub(super) modifiers: Modifiers,
    /// Whether the pointer passes through the root element and the body.
    pub(super) pass_through: bool,
    pub(super) pointer: Pointer,
    pub(super) hover: Hover,
    pub(super) active: Active,
    pub(super) focus: Focus,
    pub(super) field: FieldInput,
    pub(super) scrollbar: PartInput<ScrollbarPress>,
    pub(super) slider: PartInput<SliderPress>,
    pub(super) output: Output,
}

/// The pointer and its buttons.
#[derive(Default)]
pub(super) struct Pointer {
    /// Where the pointer is, until it leaves.
    pub(super) position: Option<(f32, f32)>,
    /// The buttons that were pressed on the document and are still held. While
    /// there is one, the document keeps the pointer.
    pub(super) held: Vec<Button>,
    pub(super) press: Option<ClickPress>,
}

/// The elements that match `:hover`.
#[derive(Default)]
pub(super) struct Hover {
    /// The element under the pointer, then its ancestors.
    pub(super) chain: Vec<NodeId>,
    /// The elements with the `HOVER` flag. They are not always those of
    /// `chain`: a label passes the flag to its control.
    pub(super) flagged: Vec<NodeId>,
    /// The select that was open when the flags were set. The options of an open
    /// picker take the flag without their ancestors.
    pub(super) open_select: Option<NodeId>,
    /// Whether the tree changed while a label was hovered. The label may belong
    /// to another control by now, so the flags are set again.
    pub(super) relabel: bool,
}

/// The elements that match `:active`, and what made them.
///
/// Either a button of the pointer or [`Nav::ActivatePress`](super::Nav) makes
/// elements active.
#[derive(Default)]
pub(super) struct Active {
    /// The elements with the `ACTIVE` flag: the pressed one, its ancestors, and
    /// the controls of the labels among them.
    pub(super) chain: Vec<NodeId>,
    /// The button whose press set `chain`. `None` if a navigation action did.
    pub(super) button: Option<Button>,
    /// The element that [`Nav::ActivatePress`](super::Nav) pressed, until its
    /// release.
    pub(super) activated: Option<NodeId>,
    /// Whether a pressed element left the tree. `:active` then moves to the
    /// hovered elements when hover is computed next.
    pub(super) follows_hover: bool,
    /// What was seen of the tree's moves when the pressed elements were last
    /// checked.
    pub(super) moves_seen: MovesSeen,
}

/// How many moves of the tree were seen.
#[derive(Clone, Copy, Default)]
pub(super) struct MovesSeen {
    /// The length of [`Dom::moved`].
    pub(super) listed: usize,
    /// The count of [`Dom::moves`], which also counts moves that are not
    /// listed.
    pub(super) count: u64,
}

/// The focused element.
#[derive(Default)]
pub(super) struct Focus {
    pub(super) node: Option<NodeId>,
    /// The elements with the `FOCUS_WITHIN` flag: the focused one, then its
    /// ancestors.
    pub(super) chain: Vec<NodeId>,
    /// Whether the last focus came from the pointer, with no key pressed since.
    /// Focus from Rust then does not match `:focus-visible`.
    pub(super) from_pointer: bool,
    /// Whether the first update looked for an `autofocus` element.
    pub(super) autofocus_done: bool,
}

/// A kind of control whose parts take the pointer: scrollbars or sliders.
pub(super) struct PartInput<Press> {
    /// The press of the primary button on a part, until its release.
    pub(super) press: Option<Press>,
    /// The elements with a part that is hovered or active.
    pub(super) marked: Vec<NodeId>,
}

impl<Press> Default for PartInput<Press> {
    fn default() -> Self {
        Self {
            press: None,
            marked: Vec::new(),
        }
    }
}

impl Document {
    /// Runs `change` with the interaction state taken out of the document, so
    /// that it can change both.
    ///
    /// Until `change` returns, [`interaction`](Self::interaction) is an empty
    /// state. Methods that `change` calls must take `state` as an argument.
    pub(super) fn with_interaction<T>(
        &mut self,
        change: impl FnOnce(&mut Document, &mut Interaction) -> T,
    ) -> T {
        let mut state = std::mem::take(self.interaction_mut());
        let result = change(self, &mut state);
        *self.interaction_mut() = state;
        result
    }

    /// Sets the modifier keys that the events of later inputs carry.
    pub fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.interaction_mut().modifiers = modifiers;
    }

    /// Lets the pointer pass through the root element and the body if `on`. It
    /// is off by default.
    ///
    /// The document then takes the pointer only over another element, or
    /// anywhere while its viewport can scroll. Elsewhere the pointer counts as
    /// outside of it. The plugin turns this on for documents on the screen.
    pub fn set_pass_through(&mut self, on: bool) {
        self.interaction_mut().pass_through = on;
    }
}

/// What the other stages of a document ask and tell.
impl Interaction {
    /// Where the pointer is, until it leaves.
    pub(crate) fn pointer(&self) -> Option<(f32, f32)> {
        self.pointer.position
    }

    /// Whether an update must check focus: the first one does, for `autofocus`,
    /// and later ones do after styling while an element has focus.
    pub(crate) fn checks_focus(&self) -> bool {
        !self.focus.autofocus_done || (self.restyled && self.focus.node.is_some())
    }

    /// Notes that the lists of changes in the [`Dom`] start again.
    pub(crate) fn changes_cleared(&mut self) {
        self.active.moves_seen.listed = 0;
    }

    /// Notes that the tree changed.
    pub(crate) fn tree_changed(&mut self, dom: &Dom) {
        let is_label = |node: &NodeId| dom.control_kind(*node) == Some(ControlKind::Label);
        if self.hover.chain.iter().any(is_label) {
            self.hover.relabel = true;
            self.hover_stale = true;
        }
    }

    /// Whether events wait for the next dispatch.
    pub(crate) fn has_pending(&self) -> bool {
        self.output.has_pending()
    }

    /// Whether events or actions wait to be taken.
    #[cfg(feature = "plugin")]
    pub(crate) fn has_output(&self) -> bool {
        self.output.has_output()
    }

    /// Takes the diagnostics since the last call.
    pub(crate) fn take_reports(&mut self) -> Vec<Diagnostic> {
        self.output.take_reports()
    }

    /// Adds a diagnostic for the next [`take_reports`](Self::take_reports).
    pub(crate) fn report(&mut self, location: Location, message: &str) {
        self.output.report(location, message);
    }
}
