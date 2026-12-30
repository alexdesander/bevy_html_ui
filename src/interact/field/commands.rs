//! The commands of a text field that come from key chords: select all, the
//! clipboard, undo and redo.
//!
//! | Chord | Command |
//! | --- | --- |
//! | Control+A | select all |
//! | Control+C, Control+Insert | copy |
//! | Control+X, Shift+Delete | cut |
//! | Control+V, Shift+Insert | paste |
//! | Control+Z | undo |
//! | Control+Shift+Z, Control+Y | redo |
//!
//! A password field copies and cuts nothing.

use super::edit::edit_info;
use crate::{
    Document, Location, NodeId,
    controls::editor::{By, Edit, Group},
    interact::{Clipboard, Context, Interaction, Key, KeyInput},
    limits::MAX_CLIPBOARD_TEXT,
};

/// A command of a text field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Command {
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
}

impl Command {
    /// The command that `key` makes.
    pub(super) fn of(key: &KeyInput) -> Option<Command> {
        let modifiers = key.modifiers;
        let (ctrl, shift) = (modifiers.ctrl, modifiers.shift);
        match &key.key {
            Key::Character(_) if ctrl && !modifiers.alt && !modifiers.meta => {
                match shortcut_letter(key)? {
                    'a' => Some(Command::SelectAll),
                    'c' => Some(Command::Copy),
                    'x' => Some(Command::Cut),
                    'v' => Some(Command::Paste),
                    'z' if shift => Some(Command::Redo),
                    'z' => Some(Command::Undo),
                    'y' => Some(Command::Redo),
                    _ => None,
                }
            }
            Key::Other(name) if name == "Insert" && ctrl => Some(Command::Copy),
            Key::Other(name) if name == "Insert" && shift => Some(Command::Paste),
            Key::Delete if shift && !ctrl => Some(Command::Cut),
            _ => None,
        }
    }
}

/// The letter of a shortcut, in lowercase. It is the typed character if that is
/// ASCII, or else the letter of the physical key, so that shortcuts also work
/// in other scripts.
fn shortcut_letter(key: &KeyInput) -> Option<char> {
    let Key::Character(text) = &key.key else {
        return None;
    };
    let name = if text.is_ascii() {
        text.as_str()
    } else {
        key.code.strip_prefix("Key")?
    };
    match name.as_bytes() {
        [letter] => Some(letter.to_ascii_lowercase() as char),
        _ => None,
    }
}

impl Document {
    /// Runs `command` in the focused text field `node`.
    pub(super) fn field_command(
        &mut self,
        state: &mut Interaction,
        node: NodeId,
        command: Command,
        context: &Context,
        clipboard: &mut dyn Clipboard,
    ) {
        let edits = !matches!(command, Command::SelectAll | Command::Copy);
        if edits && self.readonly(node) {
            return;
        }
        match command {
            Command::SelectAll => {
                let value = self.dom().value(node).unwrap_or_default();
                if let Some(editor) = self.dom_mut().editor_mut(node) {
                    editor.select_all(&value);
                }
                self.restart_blink(state, node);
            }
            Command::Copy => {
                if let Some(text) = self.selected_text(node) {
                    clipboard.write_text(&text);
                }
            }
            Command::Cut => {
                if let Some(text) = self.selected_text(node) {
                    clipboard.write_text(&text);
                    let edit = Edit::Back(By::Grapheme);
                    self.edit_field(state, node, edit, Group::Alone, context);
                }
            }
            Command::Paste => {
                if let Some(text) = clipboard.read_text() {
                    self.paste(state, node, text, context);
                }
            }
            Command::Undo | Command::Redo => {
                let value = self.dom().value(node).unwrap_or_default();
                let Some(editor) = self.dom_mut().editor_mut(node) else {
                    return;
                };
                let new = if command == Command::Undo {
                    editor.undo(&value)
                } else {
                    editor.redo(&value)
                };
                if let Some(new) = new {
                    let info = edit_info(state, None);
                    self.set_field_value(state, node, new, info, context);
                }
            }
        }
    }

    /// The selected text of the text field `node`, if it may leave the field.
    fn selected_text(&self, node: NodeId) -> Option<String> {
        if self.password(node) {
            return None;
        }
        let value = self.dom().value(node)?;
        let (start, end) = self.dom().editor(node)?.clamped(&value).selection();
        (start != end).then(|| value[start..end].to_owned())
    }

    fn paste(
        &mut self,
        state: &mut Interaction,
        node: NodeId,
        mut text: String,
        context: &Context,
    ) {
        if text.len() > MAX_CLIPBOARD_TEXT {
            text.truncate(text.floor_char_boundary(MAX_CLIPBOARD_TEXT));
            let message =
                format!("pasted text longer than {MAX_CLIPBOARD_TEXT} bytes: the rest is left out");
            state.report(Location::START, &message);
            // The field may cut the text further. One report is enough.
            state.field.cut_reported = true;
        }
        let edit = self.insertion(node, &text);
        self.edit_field(state, node, edit, Group::Alone, context);
    }
}
