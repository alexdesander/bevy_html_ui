//! The pointer in a text field: it places the caret and selects.
//!
//! | Press of the primary button | What it does | What a drag does |
//! | --- | --- | --- |
//! | first click | places the caret, with Shift extends the selection | selects |
//! | second click | selects a word | selects by words |
//! | third click and later | selects a paragraph | selects by paragraphs |
//! | first click inside the selection | keeps the selection | nothing |
//! | second click inside the selection | keeps the selection | nothing |
//!
//! The release of a first click inside the selection places the caret there,
//! unless the pointer moved. All of this is as in Chromium.
//!
//! While a drag holds the pointer outside of the field, the field scrolls by
//! time.

use std::time::Duration;

use parley::Affinity;

use crate::{
    Document, NodeId,
    controls::editor::{By, Move, paragraph_at, word_at},
    interact::{Button, Context, Interaction, pointer::Press},
};

/// How often a field scrolls while a drag holds the pointer outside of it.
const AUTOSCROLL: Duration = Duration::from_millis(50);

/// A press of the primary button in a text field, until its release.
#[derive(Clone, Copy, Debug)]
pub(in crate::interact) struct FieldPress {
    field: NodeId,
    effect: PressEffect,
    /// When the drag last scrolled the field.
    scrolled_at: Duration,
}

/// What happens until the release of a press.
#[derive(Clone, Copy, PartialEq, Debug)]
enum PressEffect {
    /// The release places the caret. A move of the pointer turns this into
    /// [`KeepSelection`](Self::KeepSelection).
    PlaceCaretAtRelease,
    KeepSelection,
    /// A drag selects by graphemes.
    Select,
    /// A drag selects by words or paragraphs. The selection always holds
    /// `first`, the one that was pressed.
    SelectUnits {
        unit: Unit,
        first: (usize, usize),
    },
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Unit {
    Word,
    Paragraph,
}

impl Unit {
    /// The bounds of the unit at the offset `at` into `value`. The whole of a
    /// password counts as one word.
    fn span_at(self, value: &str, at: usize, password: bool) -> (usize, usize) {
        match self {
            Unit::Word => word_at(value, at, password),
            Unit::Paragraph => paragraph_at(value, at),
        }
    }
}

impl PressEffect {
    fn selects(self) -> bool {
        matches!(self, PressEffect::Select | PressEffect::SelectUnits { .. })
    }
}

/// The place for a caret that is nearest to a point.
struct CaretPlace {
    /// The byte offset into the value.
    at: usize,
    affinity: Affinity,
    /// Whether the point is left of the caret, so that it is on the character
    /// before `at`.
    before: bool,
}

impl Document {
    /// A press on the element `node`, which has just been focused. In a text
    /// field, it commits an open composition and then places the caret or
    /// selects.
    pub(in crate::interact) fn press_focused(
        &mut self,
        state: &mut Interaction,
        node: NodeId,
        press: Press,
        context: &Context,
    ) {
        // A browser keeps the selection of its input method until
        // `compositionend`.
        if cfg!(target_arch = "wasm32") && self.composing(node) {
            return;
        }
        self.end_composition(state, Some(context));
        if self.editable(state, node) {
            self.press_field(state, node, press);
        }
        // Any button places the caret, but only the primary one drags.
        if press.button != Button::Primary {
            state.field.press = None;
        }
    }

    fn press_field(&mut self, state: &mut Interaction, node: NodeId, press: Press) {
        let clicks = press.clicks;
        let extends = state.modifiers.shift;
        let Some(place) = self.caret_place_at(node, press.x, press.y) else {
            return;
        };
        let at = place.at;
        let value = self.dom().value(node).unwrap_or_default();
        let password = self.password(node);
        let Some(editor) = self.dom_mut().editor_mut(node) else {
            return;
        };
        editor.history.close();
        editor.goal_x = None;
        editor.clamp(&value);
        let (start, end) = editor.selection();
        // The character under the point decides, not the nearest place for a
        // caret.
        let pressed = if place.before && at > start {
            at - 1
        } else {
            at
        };
        let in_selection = (start..end).contains(&pressed);
        let effect = if in_selection && !extends && clicks <= 2 {
            if clicks == 1 {
                PressEffect::PlaceCaretAtRelease
            } else {
                PressEffect::KeepSelection
            }
        } else if clicks <= 1 {
            if extends {
                editor.caret = at;
            } else {
                editor.collapse(at);
            }
            editor.affinity = place.affinity;
            PressEffect::Select
        } else {
            let unit = if clicks == 2 {
                Unit::Word
            } else {
                Unit::Paragraph
            };
            let first = unit.span_at(&value, at, password);
            (editor.anchor, editor.caret) = first;
            editor.affinity = Affinity::Upstream;
            PressEffect::SelectUnits { unit, first }
        };
        if effect.selects() {
            editor.clamp(&value);
            self.restart_blink(state, node);
            // A selected word or paragraph does not scroll the field.
            self.caret_stale = clicks <= 1;
        }
        state.field.press = Some(FieldPress {
            field: node,
            effect,
            scrolled_at: state.now,
        });
    }

    /// The pointer moved to `(x, y)`, which drags if a press is held in a text
    /// field.
    pub(in crate::interact) fn drag_field(
        &mut self,
        state: &mut Interaction,
        x: f32,
        y: f32,
        context: &Context,
    ) {
        let Some(press) = state.field.press.as_mut() else {
            return;
        };
        if press.effect == PressEffect::PlaceCaretAtRelease {
            press.effect = PressEffect::KeepSelection;
        }
        let press = *press;
        if !self.editable(state, press.field) {
            return;
        }
        self.end_composition(state, Some(context));
        self.drag_selection(press, x, y, state.now);
    }

    /// Extends the selection of the drag that `press` began to the point
    /// `(x, y)`.
    ///
    /// Recorded from Chromium: the field does not scroll to the caret here.
    /// [`autoscroll`](Self::autoscroll) scrolls it.
    fn drag_selection(&mut self, press: FieldPress, x: f32, y: f32, now: Duration) {
        if !press.effect.selects() {
            return;
        }
        let Some(CaretPlace { at, affinity, .. }) = self.caret_place_at(press.field, x, y) else {
            return;
        };
        let value = self.dom().value(press.field).unwrap_or_default();
        let password = self.password(press.field);
        let Some(editor) = self.dom_mut().editor_mut(press.field) else {
            return;
        };
        editor.clamp(&value);
        if let PressEffect::SelectUnits { unit, first } = press.effect {
            let (start, end) = first;
            let (under_start, under_end) = unit.span_at(&value, at, password);
            let (anchor, caret) = if under_start < start {
                (end, under_start)
            } else if under_end > end {
                (start, under_end)
            } else if editor.caret < editor.anchor {
                // Back inside of the first unit, the last direction stays.
                (end, start)
            } else {
                (start, end)
            };
            if (editor.anchor, editor.caret) != (anchor, caret) {
                (editor.anchor, editor.caret) = (anchor, caret);
                editor.clamp(&value);
                editor.moved_at = now;
            }
        } else if editor.caret != at || editor.affinity != affinity {
            editor.caret = at;
            editor.affinity = affinity;
            editor.moved_at = now;
        }
    }

    /// Ends `press` at `(x, y)`.
    pub(in crate::interact) fn release_field(
        &mut self,
        state: &Interaction,
        press: FieldPress,
        x: f32,
        y: f32,
    ) {
        let FieldPress { field, effect, .. } = press;
        if effect != PressEffect::PlaceCaretAtRelease
            || !self.editable(state, field)
            || self.composing(field)
        {
            return;
        }
        let Some(place) = self.caret_place_at(field, x, y) else {
            return;
        };
        let value = self.dom().value(field).unwrap_or_default();
        if let Some(editor) = self.dom_mut().editor_mut(field) {
            editor.collapse(place.at);
            editor.affinity = place.affinity;
            editor.clamp(&value);
        }
        self.caret_moved(state, field);
    }

    /// Scrolls the field of a drag that holds the pointer outside of it, once
    /// per [`AUTOSCROLL`]: a single line by a grapheme, a `textarea` to the
    /// line under the pointer.
    pub(crate) fn autoscroll(&mut self) {
        let state = self.interaction();
        let (Some(press), Some((x, y))) = (state.field.press, state.pointer.position) else {
            return;
        };
        let field = press.field;
        let now = state.now;
        if !press.effect.selects()
            || !self.editable(state, field)
            || self.composing(field)
            || now.saturating_sub(press.scrolled_at) < AUTOSCROLL
        {
            return;
        }
        let Some(Some(rect)) = self.transformed_boxes(&[field]).pop() else {
            return;
        };
        if self.multiline(field) {
            let inside_x = (rect.x..=rect.x + rect.width).contains(&x);
            let inside_y = (rect.y..=rect.y + rect.height).contains(&y);
            if inside_x && inside_y {
                return;
            }
            // The last scroll brought another line under a pointer that stays
            // still.
            self.drag_selection(press, x, y, now);
        } else {
            let how = if x < rect.x {
                Move::Left(By::Grapheme)
            } else if x > rect.x + rect.width {
                Move::Right(By::Grapheme)
            } else {
                return;
            };
            let value = self.dom().value(field).unwrap_or_default();
            let password = self.password(field);
            if let Some(editor) = self.dom_mut().editor_mut(field) {
                editor.extend(&value, how, password);
                editor.moved_at = now;
            }
        }
        if let Some(press) = self.interaction_mut().field.press.as_mut() {
            press.scrolled_at = now;
        }
        self.caret_stale = true;
    }

    /// The place for a caret in the text field `node` that is nearest to the
    /// point `(x, y)`, in CSS px of the viewport.
    fn caret_place_at(&self, node: NodeId, x: f32, y: f32) -> Option<CaretPlace> {
        let root = self.field_root(node)?;
        let shown_field = self.transformed_boxes(&[node]).pop()??;
        let field = self.boxes.get(self.boxes.box_of(node)?).rect?;
        let text = self.boxes.get(root).rect?;
        let (scroll_x, scroll_y) = self.scroll_offset(node).unwrap_or_default();
        let text_x = x - shown_field.x - (text.x - field.x) + scroll_x;
        let text_y = y - shown_field.y - (text.y - field.y) + scroll_y;
        let inline = self.boxes.inline(root)?;
        let (shown, affinity) = inline.index_at(text_x, text_y);
        // At the start of a line, there is no character before the caret.
        let before = inline.caret(shown, affinity, 1.0).is_some_and(|caret| {
            text_x < caret.x && inline.line_edge(shown, affinity, false).0 != shown
        });
        let value = self.dom().value(node).unwrap_or_default();
        Some(CaretPlace {
            at: self.value_index(node, &value, shown),
            affinity,
            before,
        })
    }
}
