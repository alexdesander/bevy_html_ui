//! The steps of an `.input` file as input to the page.

use serde_json::{Value, json};

use super::{FRAMES, Session, keys::key_event};
use crate::{
    page::in_script,
    shared::{InputStep, Key, MouseButton, typed_key},
};

impl Session {
    /// Gives the page the input of `step` and waits two frames.
    pub fn dispatch(&mut self, step: &InputStep) -> Result<(), String> {
        match step {
            InputStep::Move { x, y } => {
                self.mouse("mouseMoved", [*x, *y], self.held_button(), 0)?
            }
            // Outside of the page, where Chromium sends the pointer's leave
            // events.
            InputStep::Leave => self.mouse("mouseMoved", [-1.0, -1.0], self.held_button(), 0)?,
            InputStep::Down {
                x,
                y,
                button,
                count,
            } => {
                self.buttons |= bit(*button);
                self.mouse("mousePressed", [*x, *y], button.name(), *count)?;
            }
            InputStep::Up { x, y, button } => {
                self.buttons &= !bit(*button);
                self.mouse("mouseReleased", [*x, *y], button.name(), 1)?;
            }
            InputStep::Click { x, y, count } => {
                let held = self.buttons;
                self.buttons |= bit(MouseButton::Left);
                self.mouse("mousePressed", [*x, *y], "left", *count)?;
                self.buttons = held;
                self.mouse("mouseReleased", [*x, *y], "left", *count)?;
            }
            InputStep::Wheel { x, y, dx, dy } => self.turn_wheel([*x, *y], [*dx, *dy])?,

            InputStep::Key(key) => self.press_and_release(*key)?,
            InputStep::KeyDown(key) => self.send_key(*key, true)?,
            InputStep::KeyUp(key) => self.send_key(*key, false)?,
            InputStep::Type(text) => {
                for char in text.chars() {
                    self.press_and_release(typed_key(char))?;
                }
            }
            InputStep::Compose(text, cursor) => self.compose(text, *cursor)?,
            InputStep::ComposeCancel => self.compose("", None)?,
            InputStep::Commit(text) => {
                self.send("Input.insertText", json!({ "text": text }))?;
            }

            InputStep::Wait(ms) => self.advance_animations(*ms)?,

            InputStep::Focus(selector) => self.change(step, selector, "element.focus()")?,
            InputStep::Scroll { selector, x, y } => {
                self.change(step, selector, &format!("element.scrollTo({x}, {y})"))?;
            }
            InputStep::Remove(selector) => self.change(step, selector, "element.remove()")?,
            InputStep::Hide(selector) => {
                self.change(step, selector, "element.style.display = 'none'")?;
            }
            InputStep::Show(selector) => {
                self.change(step, selector, "element.style.removeProperty('display')")?;
            }
            InputStep::Class {
                selector,
                add,
                remove,
            } => {
                let (add, remove) = (string_list(add), string_list(remove));
                let change = format!(
                    "element.classList.add(...{add}), element.classList.remove(...{remove})"
                );
                self.change(step, selector, &change)?;
            }
            InputStep::Style {
                selector,
                property,
                value,
            } => self.change(step, selector, &style_change(property, value))?,
            InputStep::Select {
                selector,
                start,
                end,
            } => {
                let change = format!("element.setSelectionRange({start}, {end})");
                self.change(step, selector, &change)?;
            }
            InputStep::Value { selector, text } => {
                self.change(step, selector, &format!("element.value = {}", string(text)))?;
            }
            InputStep::Check { selector, checked } => {
                self.change(step, selector, &format!("element.checked = {checked}"))?;
            }
        }
        self.evaluate(FRAMES)?;
        Ok(())
    }

    /// Sends a mouse event of `kind` about `button`.
    fn mouse(&mut self, kind: &str, at: [f32; 2], button: &str, count: u32) -> Result<(), String> {
        let event = self.mouse_event(kind, at, button, count);
        self.send("Input.dispatchMouseEvent", event)?;
        Ok(())
    }

    fn turn_wheel(&mut self, at: [f32; 2], [dx, dy]: [f32; 2]) -> Result<(), String> {
        let mut event = self.mouse_event("mouseWheel", at, self.held_button(), 0);
        event["deltaX"] = dx.into();
        event["deltaY"] = dy.into();
        self.send("Input.dispatchMouseEvent", event)?;
        Ok(())
    }

    fn mouse_event(&self, kind: &str, [x, y]: [f32; 2], button: &str, count: u32) -> Value {
        json!({
            "type": kind, "x": x, "y": y, "button": button,
            "buttons": self.buttons, "clickCount": count,
        })
    }

    /// The button that a move or a turn of the wheel names: the first one held
    /// in the order of [`MouseButton::ALL`].
    fn held_button(&self) -> &'static str {
        MouseButton::ALL
            .into_iter()
            .find(|button| self.buttons & bit(*button) != 0)
            .map_or("none", MouseButton::name)
    }

    fn press_and_release(&mut self, key: Key) -> Result<(), String> {
        self.send_key(key, true)?;
        self.send_key(key, false)
    }

    fn send_key(&mut self, key: Key, down: bool) -> Result<(), String> {
        self.send("Input.dispatchKeyEvent", key_event(key, down))?;
        Ok(())
    }

    /// Sets the text of an input method's composition. `cursor` is a range in
    /// characters, or the end of the text. The protocol counts UTF-16 units.
    fn compose(&mut self, text: &str, cursor: Option<(usize, usize)>) -> Result<(), String> {
        let units = |count| text.chars().take(count).map(char::len_utf16).sum::<usize>();
        let end = text.encode_utf16().count();
        let (start, end) = cursor.map_or((end, end), |(start, end)| (units(start), units(end)));
        self.send(
            "Input.imeSetComposition",
            json!({ "text": text, "selectionStart": start, "selectionEnd": end }),
        )?;
        Ok(())
    }

    /// Adds `ms` to the time of each running animation and transition.
    ///
    /// The `Animation` domain finds them, because it also has those of the
    /// parts of controls in Chromium's own shadow trees, which
    /// `document.getAnimations()` leaves out.
    fn advance_animations(&mut self, ms: f32) -> Result<(), String> {
        // The domain learns of an animation when it starts, at a frame.
        self.evaluate(FRAMES)?;
        // First find all that run, then advance them: reading `playState`
        // updates the style, which must not see only some of them advanced.
        let mut running = Vec::new();
        for id in self.browser.connection.animations.clone() {
            let state = self.on_animation(&id, "function () { return this.playState; }", ms)?;
            if state.is_some_and(|state| state == "running") {
                running.push(id);
            }
        }
        for id in running {
            self.on_animation(&id, "function (ms) { this.currentTime += ms; }", ms)?;
        }
        Ok(())
    }

    /// Calls `function` with `ms` on the animation that the `Animation`
    /// domain names `id`, and returns its value.
    ///
    /// `None` if the id does not resolve, as that of a cancelled animation or
    /// of one of a document that is gone. Resolving an animation drops the
    /// object of the last one, so each call resolves its own.
    fn on_animation(&mut self, id: &str, function: &str, ms: f32) -> Result<Option<Value>, String> {
        let Ok(resolved) = self.send("Animation.resolveAnimation", json!({ "animationId": id }))
        else {
            return Ok(None);
        };
        let Some(object) = resolved["remoteObject"]["objectId"].as_str() else {
            return Ok(None);
        };
        let result = self.send(
            "Runtime.callFunctionOn",
            json!({
                "objectId": object,
                "functionDeclaration": function,
                "arguments": [{ "value": ms }],
                "returnByValue": true,
            }),
        )?;
        if let Some(details) = result.get("exceptionDetails") {
            return Err(format!("the page threw: {}", details["text"]));
        }
        Ok(Some(result["result"]["value"].clone()))
    }

    /// Runs the script `change` with the first element that `selector`
    /// matches as `element`. Fails if there is none.
    fn change(&mut self, step: &InputStep, selector: &str, change: &str) -> Result<(), String> {
        let selector = string(selector);
        let found = self.evaluate(&format!(
            "((element) => element !== null && ({change}, true))(document.querySelector({selector}))"
        ))?;
        if found != true {
            return Err(format!("`{step}`: no element matches the selector"));
        }
        Ok(())
    }
}

/// The button's bit in the protocol's `buttons`.
fn bit(button: MouseButton) -> u64 {
    match button {
        MouseButton::Left => 1,
        MouseButton::Right => 2,
        MouseButton::Middle => 4,
    }
}

/// The script that sets a property of `element.style`, or removes it if
/// `value` is empty.
fn style_change(property: &str, value: &str) -> String {
    let property = string(property);
    if value.is_empty() {
        return format!("element.style.removeProperty({property})");
    }
    let value = string(value);
    // An invalid value would change nothing without an error, and keep an
    // earlier value.
    format!(
        "CSS.supports({property}, {value}) && \
         (element.style.setProperty({property}, {value}), \
         element.style.getPropertyValue({property}) !== '') || \
         (() => {{ throw new Error('Chromium rejects the value'); }})()"
    )
}

/// `text` as a string of a script.
fn string(text: &str) -> String {
    in_script(&text.into())
}

fn string_list(texts: &[String]) -> String {
    in_script(&texts.into())
}
