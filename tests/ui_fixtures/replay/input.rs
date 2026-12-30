//! Playing a step: as input, as a change from Rust, or on the clock.

use std::time::Duration;

use bevy_html_ui::{
    Button, Clock, ControlKind, Document, Handled, Input, Key, KeyInput, Modifiers, NodeId,
    ScrollBehavior, nav_for_key,
};

use super::{NoSources, Replay};
use crate::{
    nodes::find,
    ui_common::{self, InputStep, KeyName, MouseButton, typed_key},
};

impl Replay<'_> {
    /// Gives the document one input and updates it.
    fn handle(&mut self, input: Input) -> Handled {
        let handled =
            self.document
                .handle(input, &NoSources, &self.formatters, &mut self.clipboard);
        self.update();
        handled
    }

    pub(super) fn play(&mut self, step: &InputStep) -> Result<(), String> {
        match step {
            InputStep::Move { x, y } => {
                self.handle(Input::PointerMove { x: *x, y: *y });
            }
            InputStep::Down {
                x,
                y,
                button,
                count,
            } => {
                self.press([*x, *y], *button, *count);
            }
            InputStep::Up { x, y, button } => {
                self.release([*x, *y], *button);
            }
            InputStep::Click { x, y, count } => {
                self.press([*x, *y], MouseButton::Left, *count);
                self.release([*x, *y], MouseButton::Left);
            }
            InputStep::Wheel { x, y, dx, dy } => {
                self.handle(Input::Wheel {
                    x: *x,
                    y: *y,
                    dx: *dx,
                    dy: *dy,
                });
            }
            InputStep::Leave => {
                self.handle(Input::PointerLeave);
            }
            InputStep::Key(key) => self.press_and_release(*key),
            InputStep::KeyDown(key) => self.key_with_navigation(*key, true),
            InputStep::KeyUp(key) => self.key_with_navigation(*key, false),
            InputStep::Type(text) => self.type_text(text),
            InputStep::Compose(text, cursor) => self.compose(text, *cursor),
            InputStep::ComposeCancel => {
                self.handle(Input::Preedit {
                    text: "".into(),
                    cursor: None,
                });
            }
            InputStep::Commit(text) => {
                self.handle(Input::Commit(text.into()));
            }
            InputStep::Wait(ms) => {
                self.clock += Duration::from_secs_f64(f64::from(*ms) / 1000.0);
                self.document.set_clock(Clock {
                    scene: self.clock,
                    real: self.clock,
                });
                self.update();
            }
            script => {
                self.run_script(script)?;
                // The update notices, for example, that focus was lost with
                // its element.
                self.update();
            }
        }
        Ok(())
    }

    fn press(&mut self, [x, y]: [f32; 2], button: MouseButton, count: u32) {
        self.handle(Input::PointerDown {
            x,
            y,
            button: pointer_button(button),
            clicks: u8::try_from(count).unwrap_or(u8::MAX),
        });
    }

    fn release(&mut self, [x, y]: [f32; 2], button: MouseButton) {
        self.handle(Input::PointerUp {
            x,
            y,
            button: pointer_button(button),
        });
    }

    /// Presses and releases a key as the plugin does: a key also types its
    /// text, and it navigates unless a text field used it.
    fn press_and_release(&mut self, key: ui_common::Key) {
        for pressed in [true, false] {
            let input = key_input(key, pressed);
            let navigation = navigation(&self.document, key, &input);
            let handled = self.handle(Input::Key(input));
            let typed = match key.name {
                KeyName::Char(char) => Some(char),
                KeyName::Space => Some(' '),
                _ => None,
            };
            // A key with Alt types its text, as in the plugin. One with Ctrl
            // does not, as the recorder sends none.
            if let Some(char) = typed.filter(|_| pressed && !key.ctrl) {
                self.handle(Input::Text(char.to_string().into()));
            }
            if let Some(navigation) = navigation.filter(|_| !handled.key_used) {
                self.handle(navigation);
            }
        }
    }

    fn key_with_navigation(&mut self, key: ui_common::Key, pressed: bool) {
        let input = key_input(key, pressed);
        let navigation = navigation(&self.document, key, &input);
        self.handle(Input::Key(input));
        if let Some(navigation) = navigation {
            self.handle(navigation);
        }
    }

    fn type_text(&mut self, text: &str) {
        for char in text.chars() {
            let key = typed_key(char);
            self.handle(Input::Key(key_input(key, true)));
            self.handle(Input::Text(char.to_string().into()));
            self.handle(Input::Key(key_input(key, false)));
        }
    }

    /// Sets the composition. `cursor` counts characters, and its default is
    /// the end.
    fn compose(&mut self, text: &str, cursor: Option<(usize, usize)>) {
        let byte = |count| {
            text.char_indices()
                .nth(count)
                .map_or(text.len(), |(at, _)| at)
        };
        let cursor = cursor.map_or((text.len(), text.len()), |(start, end)| {
            (byte(start), byte(end))
        });
        self.handle(Input::Preedit {
            text: text.into(),
            cursor: Some(cursor),
        });
    }

    /// Does from Rust what the script of the step does in Chromium.
    fn run_script(&mut self, step: &InputStep) -> Result<(), String> {
        match step {
            InputStep::Focus(selector) => {
                let node = self.find(selector)?;
                self.document.focus(node);
            }
            InputStep::Scroll { selector, x, y } => {
                let node = self.find(selector)?;
                self.document
                    .scroll_to_with(node, *x, *y, ScrollBehavior::Instant);
            }
            InputStep::Remove(selector) => {
                let node = self.find(selector)?;
                self.document.dom_mut().remove(node);
            }
            InputStep::Hide(selector) => self.set_style(selector, "display", "none")?,
            InputStep::Show(selector) => self.set_style(selector, "display", "")?,
            InputStep::Style {
                selector,
                property,
                value,
            } => self.set_style(selector, property, value)?,
            InputStep::Class {
                selector,
                add,
                remove,
            } => {
                let node = self.find(selector)?;
                let added = add.iter().map(|class| (class, true));
                let removed = remove.iter().map(|class| (class, false));
                for (class, on) in added.chain(removed) {
                    self.document
                        .dom_mut()
                        .toggle_class(node, class, on)
                        .map_err(|error| format!("{}: `{class}`: {error}", self.name))?;
                }
            }
            InputStep::Select {
                selector,
                start,
                end,
            } => {
                let node = self.find(selector)?;
                self.document
                    .set_selection_range(node, *start as usize, *end as usize);
            }
            InputStep::Value { selector, text } => {
                let node = self.find(selector)?;
                self.document.dom_mut().set_value(node, text);
            }
            InputStep::Check { selector, checked } => {
                let node = self.find(selector)?;
                self.document.dom_mut().set_checked(node, *checked);
            }
            input => {
                return Err(format!(
                    "{}: `{input}` is not a step of a script",
                    self.name
                ));
            }
        }
        Ok(())
    }

    fn find(&self, selector: &str) -> Result<NodeId, String> {
        find(&self.name, &self.document, selector)
    }

    /// Sets a property of the `style` attribute. An empty value removes it.
    fn set_style(&mut self, selector: &str, property: &str, value: &str) -> Result<(), String> {
        let node = self.find(selector)?;
        let dom = self.document.dom_mut();
        let name = &self.name;
        if value.is_empty() {
            dom.remove_style_property(node, property)
                .map_err(|error| format!("{name}: {error}"))
        } else {
            dom.set_style_property(node, property, value)
                .map_err(|error| format!("{name}: {error:?}"))
        }
    }
}

fn pointer_button(button: MouseButton) -> Button {
    match button {
        MouseButton::Left => Button::Primary,
        MouseButton::Right => Button::Secondary,
        MouseButton::Middle => Button::Middle,
    }
}

fn key_input(recorded: ui_common::Key, pressed: bool) -> KeyInput {
    let key = match recorded.name {
        KeyName::Char(char) => Key::Character(char.to_string().into()),
        KeyName::Tab => Key::Tab,
        KeyName::Enter => Key::Enter,
        KeyName::Space => Key::Space,
        KeyName::Escape => Key::Escape,
        KeyName::ArrowUp => Key::ArrowUp,
        KeyName::ArrowDown => Key::ArrowDown,
        KeyName::ArrowLeft => Key::ArrowLeft,
        KeyName::ArrowRight => Key::ArrowRight,
        KeyName::PageUp => Key::PageUp,
        KeyName::PageDown => Key::PageDown,
        KeyName::Home => Key::Home,
        KeyName::End => Key::End,
        KeyName::Backspace => Key::Backspace,
        KeyName::Delete => Key::Delete,
        KeyName::Insert => Key::Other("Insert".into()),
    };
    let code = match recorded.name {
        KeyName::Char(char) => format!("Key{}", char.to_ascii_uppercase()),
        named => named.name(),
    };
    KeyInput {
        key,
        code: code.into(),
        pressed,
        repeat: false,
        modifiers: Modifiers {
            shift: recorded.shift,
            ctrl: recorded.ctrl,
            alt: recorded.alt,
            ..Modifiers::default()
        },
    }
}

/// The navigation that the plugin's default bindings make of a key, for the
/// keys where it does what Chromium does.
///
/// These are Tab, the arrows, and Space on a checkbox or an unchecked radio
/// button. This crate activates elements by key differently from Chromium on
/// purpose. On a checked radio button, for example, Space sends a `click`
/// here and none in Chromium.
fn navigation(document: &Document, key: ui_common::Key, input: &KeyInput) -> Option<Input> {
    let dom = document.dom();
    let space_clicks = document
        .focused()
        .is_some_and(|node| match dom.control_kind(node) {
            Some(ControlKind::Checkbox) => true,
            Some(ControlKind::Radio) => !dom.checked(node),
            _ => false,
        });
    let navigates = match key.name {
        KeyName::Tab
        | KeyName::ArrowUp
        | KeyName::ArrowDown
        | KeyName::ArrowLeft
        | KeyName::ArrowRight => true,
        KeyName::Space => space_clicks,
        _ => false,
    };
    nav_for_key(input)
        .filter(|_| navigates)
        .map(Input::Navigate)
}
