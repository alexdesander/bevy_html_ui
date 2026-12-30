//! The editing keys of a text field, and the moves of its caret.
//!
//! | Key | Single line | `textarea` |
//! | --- | --- | --- |
//! | ArrowLeft, ArrowRight | move by a grapheme, with Control by a word | same |
//! | ArrowUp, ArrowDown | leave the field | move by a visual line |
//! | Home, End | go to the ends of the value | go to the ends of the line, with Control of the value |
//! | Backspace, Delete | delete a grapheme, with Control a word | same |
//! | Enter | commits | inserts a line break |
//!
//! With Shift, a move extends the selection. In the first or last line of a
//! `textarea`, ArrowUp or ArrowDown leaves the field, or with Shift extends the
//! selection to the start or the end of the value.
//!
//! A field leaves a key alone by not using it. The key then makes its
//! navigation action, which moves focus.

use parley::Affinity;

use super::{commands::Command, edit::edit_info};
use crate::{
    Dirt, Document, NodeId,
    controls::editor::{By, Edit, Group, Move, adjacent_paragraph, paragraph_bounds},
    interact::{Clipboard, Context, Interaction, Key, KeyInput, navigate::Step},
};

/// How a move of the caret changes the selection.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Selecting {
    /// The selection collapses to the caret.
    No,
    /// The selection extends to the caret.
    Extend,
}

/// An end of a line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LineEdge {
    Start,
    End,
}

/// Which way to go from a line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Vertical {
    Up,
    Down,
}

impl Document {
    /// Lets the focused text field take `key`. Returns whether it did. For a
    /// release it only tells that.
    pub(in crate::interact) fn field_key(
        &mut self,
        state: &mut Interaction,
        key: &KeyInput,
        context: &Context,
        clipboard: &mut dyn Clipboard,
    ) -> bool {
        let Some(node) = self.editable_field(state) else {
            return false;
        };
        let command = Command::of(key);
        let used = command.is_some() || is_editing_key(&key.key, self.multiline(node));
        if !used || !key.pressed {
            return used;
        }
        if let Some(command) = command {
            self.field_command(state, node, command, context, clipboard);
            return true;
        }
        self.editing_key(state, node, key, context)
    }

    /// Does what the pressed editing key `key` does in the focused text field
    /// `node`. Returns false if the key leaves the field.
    fn editing_key(
        &mut self,
        state: &mut Interaction,
        node: NodeId,
        key: &KeyInput,
        context: &Context,
    ) -> bool {
        let modifiers = key.modifiers;
        let by = if modifiers.ctrl {
            By::Word
        } else {
            By::Grapheme
        };
        let selecting = if modifiers.shift {
            Selecting::Extend
        } else {
            Selecting::No
        };
        // A delete by word is an undo step of its own.
        let group = |by_grapheme| match by {
            By::Grapheme => by_grapheme,
            By::Word => Group::Alone,
        };
        let line_keys = self.multiline(node) && !modifiers.ctrl;
        match key.key {
            Key::ArrowUp => return self.move_vertically(state, node, Vertical::Up, selecting),
            Key::ArrowDown => return self.move_vertically(state, node, Vertical::Down, selecting),
            Key::Home if line_keys => {
                self.move_to_line_edge(state, node, LineEdge::Start, selecting);
            }
            Key::End if line_keys => {
                self.move_to_line_edge(state, node, LineEdge::End, selecting);
            }
            Key::Home => self.move_caret(state, node, Move::Home, selecting, None),
            Key::End => self.move_caret(state, node, Move::End, selecting, None),
            Key::ArrowLeft => self.move_caret(state, node, Move::Left(by), selecting, None),
            Key::ArrowRight => self.move_caret(state, node, Move::Right(by), selecting, None),
            Key::Backspace => {
                self.edit_field(state, node, Edit::Back(by), group(Group::Back), context);
            }
            Key::Delete => {
                let group = group(Group::Forward);
                self.edit_field(state, node, Edit::Forward(by), group, context);
            }
            Key::Enter => self.enter(state, node, context),
            // What the key types comes as text.
            _ => {}
        }
        true
    }

    /// Inserts a line break into a `textarea`, or commits a single line.
    fn enter(&mut self, state: &mut Interaction, node: NodeId, context: &Context) {
        if self.multiline(node) {
            let line_break = Edit::Multiline("\n");
            self.edit_field(state, node, line_break, Group::Typing, context);
        } else if let Some(change) = self.commit_field(node) {
            let info = edit_info(state, None);
            self.dispatch(state, change, node, info, context);
        }
    }

    /// Moves the caret of the `textarea` `node` to the next visual line.
    /// Returns false if there is none and the key leaves the field.
    fn move_vertically(
        &mut self,
        state: &Interaction,
        node: NodeId,
        direction: Vertical,
        selecting: Selecting,
    ) -> bool {
        let mut goal_x = None;
        let how = match self.adjacent_line(node, direction, &mut goal_x) {
            Some((at, affinity)) => Move::To(at, affinity),
            None if selecting == Selecting::No => return false,
            None => match direction {
                Vertical::Up => Move::Home,
                Vertical::Down => Move::End,
            },
        };
        self.move_caret(state, node, how, selecting, goal_x);
        true
    }

    /// The place in the line above or below the caret of `node` that is nearest
    /// to `goal_x`, which this sets to the horizontal position to keep.
    fn adjacent_line(
        &self,
        node: NodeId,
        direction: Vertical,
        goal_x: &mut Option<f32>,
    ) -> Option<(usize, Affinity)> {
        let down = direction == Vertical::Down;
        let editor = self.dom().editor(node)?;
        if self.is_unshaped(node) {
            let value = self.dom().value(node)?;
            let caret = editor.clamped(&value).caret;
            return adjacent_paragraph(&value, caret, down).map(|at| (at, Affinity::Downstream));
        }
        if self.shows_placeholder(node) {
            return None;
        }
        let inline = self.boxes.inline(self.field_root(node)?)?;
        let caret = inline.caret(editor.caret, editor.affinity, 1.)?;
        *goal_x = editor.goal_x;
        inline.adjacent_line(caret, goal_x, down)
    }

    /// Moves the caret of the `textarea` `node` to an end of its visual line.
    fn move_to_line_edge(
        &mut self,
        state: &Interaction,
        node: NodeId,
        edge: LineEdge,
        selecting: Selecting,
    ) {
        let Some((at, affinity)) = self.line_edge(node, edge) else {
            return;
        };
        // After Shift+End at a soft wrap, the next one goes on from the start
        // of the next line.
        let affinity = match selecting {
            Selecting::No => affinity,
            Selecting::Extend => Affinity::Downstream,
        };
        self.move_caret(state, node, Move::To(at, affinity), selecting, None);
    }

    /// Where the visual line with the caret of `node` starts or ends.
    fn line_edge(&self, node: NodeId, edge: LineEdge) -> Option<(usize, Affinity)> {
        let editor = self.dom().editor(node)?;
        if self.is_unshaped(node) {
            let value = self.dom().value(node)?;
            let (start, end) = paragraph_bounds(&value, editor.clamped(&value).caret);
            let at = match edge {
                LineEdge::Start => start,
                LineEdge::End => end,
            };
            return Some((at, Affinity::Downstream));
        }
        let inline = self.boxes.inline(self.field_root(node)?)?;
        let to_end = edge == LineEdge::End;
        Some(inline.line_edge(editor.caret, editor.affinity, to_end))
    }

    /// Whether the value of `node` changed since the last layout. Only its line
    /// breaks then tell where lines are.
    fn is_unshaped(&self, node: NodeId) -> bool {
        self.dom().dirt(node).contains(Dirt::CONTROL)
    }

    /// Moves the caret of the text field `node`. `goal_x` is the horizontal
    /// position that a vertical move keeps.
    fn move_caret(
        &mut self,
        state: &Interaction,
        node: NodeId,
        how: Move,
        selecting: Selecting,
        goal_x: Option<f32>,
    ) {
        let value = self.dom().value(node).unwrap_or_default();
        let password = self.password(node);
        let Some(editor) = self.dom_mut().editor_mut(node) else {
            return;
        };
        let (before, kept_x) = ((editor.caret, editor.anchor), editor.goal_x);
        match selecting {
            Selecting::No => editor.move_caret(&value, how, password),
            Selecting::Extend => editor.extend(&value, how, password),
        }
        if before == (editor.caret, editor.anchor) {
            // Recorded from Chromium: a key that moves nothing, such as End at
            // the end of the line, keeps the horizontal position.
            editor.goal_x = goal_x.or(kept_x);
        } else {
            editor.goal_x = goal_x;
            self.caret_moved(state, node);
        }
    }

    /// Moves the caret of the focused text field by a grapheme for `Nav::Left`
    /// or `Nav::Right`. Returns whether a text field is focused.
    pub(in crate::interact) fn step_caret(&mut self, state: &Interaction, step: Step) -> bool {
        let Some(node) = self.editable_field(state) else {
            return false;
        };
        let how = match step {
            Step::Previous => Move::Left(By::Grapheme),
            Step::Next => Move::Right(By::Grapheme),
        };
        self.move_caret(state, node, how, Selecting::No, None);
        true
    }
}

/// Whether a text field uses `key`, if the caret does not leave the field.
fn is_editing_key(key: &Key, multiline: bool) -> bool {
    match key {
        Key::Character(_)
        | Key::Space
        | Key::Enter
        | Key::ArrowLeft
        | Key::ArrowRight
        | Key::Home
        | Key::End
        | Key::Backspace
        | Key::Delete => true,
        Key::ArrowUp | Key::ArrowDown => multiline,
        _ => false,
    }
}
