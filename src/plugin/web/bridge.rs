//! The connection between the input systems and the page.

use super::fields::{Fields, Tap};
use crate::{
    ControlKind, Dom, NodeId,
    controls::editor::Editor,
    plugin::{
        UiInstance,
        input::{InputQueue, Step, TextMessage, text_input::Session},
    },
};
use bevy::input::keyboard::KeyboardInput;
use bevy_winit::{EventLoopProxy, WinitUserEvent};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::{Event, EventTarget, HtmlCanvasElement};

/// The hidden fields of the window's canvas. Empty while there is no canvas in
/// the page.
#[derive(Default)]
pub(in crate::plugin) struct Bridge(pub(super) Option<Mounted>);

impl Bridge {
    /// Moves the steps from the page to `queue`.
    pub(in crate::plugin) fn drain(&self, queue: &mut InputQueue) {
        let Some(mounted) = &self.0 else { return };
        let fields = &mounted.fields;
        let mut pending = fields.pending.borrow_mut();
        // The browser moves the cursor of a composition only after its event, so
        // it is read here. It counts in UTF-16 units.
        if fields.composing.get()
            && let Some(Step::Text(TextMessage::Preedit { text, cursor })) = pending.last_mut()
            && let Some((start, end)) = fields.selection(false)
        {
            let base = fields.known_selection.get().0;
            let mut range = Editor::default();
            range.select_range(text, start.saturating_sub(base), end.saturating_sub(base));
            *cursor = Some((range.anchor, range.caret));
        }
        queue.0.append(&mut pending);
    }

    /// Whether `key` is a copy of an event of a hidden field, which came as a step
    /// of its own.
    pub(in crate::plugin) fn copied(&self, key: &KeyboardInput) -> bool {
        let Some(mounted) = &self.0 else {
            return false;
        };
        let mut copies = mounted.fields.copies.borrow_mut();
        let copy = (key.key_code, key.state.is_pressed());
        let found = copies.iter().position(|&known| known == copy);
        // A listener of the page can keep earlier copies from winit. They do not
        // come any more.
        found.map(|index| copies.drain(..=index)).is_some()
    }

    /// Notes which text field a tap of the finger `id` would focus, if it lifted
    /// at this time. `hit` is the document under it and the point there, or `None`
    /// if it does not tap.
    pub(in crate::plugin) fn touch(&self, id: u64, hit: Option<(&UiInstance, glam::Vec2)>) {
        let Some(mounted) = &self.0 else { return };
        // The whole tap can be over before this frame. `sync` then sets the focus.
        if mounted.fields.finger.get() != Some(id) {
            return;
        }
        let tap = hit.and_then(|(instance, point)| tap_at(instance, point));
        mounted.fields.tap.set(tap);
    }
}

/// The text field that a tap at `point` focuses.
fn tap_at(instance: &UiInstance, point: glam::Vec2) -> Option<Tap> {
    let dom = instance.dom();
    let hit = instance.hit_test(point.x, point.y)?;
    let node = std::iter::successors(Some(hit), |&node| dom.parent(node))
        .find_map(|node| focused_by_tap(instance, dom, node))?;
    let takes_text = instance.is_focusable(node)
        && dom.editor(node).is_some()
        && dom.attribute(node, "readonly").is_none();
    takes_text.then(|| Tap {
        password: dom.control_kind(node) == Some(ControlKind::Password),
        mode: instance.input_mode(node),
    })
}

/// What gets focus from a tap on `node` itself: the control of a label, or the
/// element.
fn focused_by_tap(instance: &UiInstance, dom: &Dom, node: NodeId) -> Option<NodeId> {
    dom.labeled_control(node)
        .or_else(|| instance.is_focusable(node).then_some(node))
}

/// What was added to the page for a canvas. Dropping it removes everything.
pub(super) struct Mounted {
    pub(super) fields: Rc<Fields>,
    /// The text field of a document that the hidden field stands for.
    pub(super) session: Option<Session>,
    /// Listens to all events of the page.
    listener: Closure<dyn Fn(Event)>,
    /// Wakes the app when the caret must blink.
    wake: Closure<dyn Fn()>,
    timer: Option<i32>,
    /// What the page had set as the canvas's `touch-action`.
    touch_action: String,
}

impl Mounted {
    pub(super) fn new(
        canvas: HtmlCanvasElement,
        proxy: EventLoopProxy<WinitUserEvent>,
    ) -> Result<Self, JsValue> {
        // Fingers go to the documents, not to the browser's scrolling and zoom.
        let touch_action = canvas.style().get_property_value("touch-action")?;
        let fields = Rc::new(Fields::new(canvas, proxy)?);
        fields.canvas.style().set_property("touch-action", "none")?;
        let mounted = Self {
            listener: Closure::new({
                let fields = fields.clone();
                move |event: Event| fields.event(event)
            }),
            wake: Closure::new({
                let proxy = fields.proxy.clone();
                move || {
                    let _ = proxy.send_event(WinitUserEvent::WakeUp);
                }
            }),
            fields,
            session: None,
            timer: None,
            touch_action,
        };
        mounted.listen(true)?;
        Ok(mounted)
    }

    /// Adds the event listeners, or removes them.
    fn listen(&self, add: bool) -> Result<(), JsValue> {
        let fields = &self.fields;
        let callback = self.listener.as_ref().unchecked_ref();
        let listen = |target: &EventTarget, kind: &str, capture: bool| {
            if add {
                target.add_event_listener_with_callback_and_bool(kind, callback, capture)
            } else {
                target.remove_event_listener_with_callback_and_bool(kind, callback, capture)
            }
        };
        // Focus events do not bubble. The document sees them only on their way
        // down.
        for kind in ["focus", "blur", "pointerdown"] {
            listen(&fields.document, kind, true)?;
        }
        for kind in ["pointerdown", "pointerup", "pointercancel", "touchend"] {
            listen(&fields.canvas, kind, false)?;
        }
        for kind in [
            "keydown",
            "keyup",
            "beforeinput",
            "compositionend",
            "copy",
            "cut",
            "paste",
            "selectionchange",
        ] {
            listen(&fields.text, kind, false)?;
            listen(&fields.password, kind, false)?;
        }
        Ok(())
    }

    /// Wakes the app after `delay` milliseconds, or not at all. Replaces the last
    /// call.
    pub(super) fn schedule(&mut self, delay: Option<i32>) {
        let Some(window) = web_sys::window() else {
            return;
        };
        if let Some(timer) = self.timer.take() {
            window.clear_timeout_with_handle(timer);
        }
        if let Some(ms) = delay {
            self.timer = window
                .set_timeout_with_callback_and_timeout_and_arguments_0(
                    self.wake.as_ref().unchecked_ref(),
                    ms,
                )
                .ok();
        }
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        self.schedule(None);
        let _ = self.listen(false);
        self.fields.text.remove();
        self.fields.password.remove();
        let _ = self
            .fields
            .canvas
            .style()
            .set_property("touch-action", &self.touch_action);
    }
}
