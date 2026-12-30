//! The hidden text fields beside the canvas: a `<textarea>`, and an
//! `<input type="password">` for passwords. At most one of them is in the page.

use crate::{
    InputMode,
    plugin::input::{Step, TextMessage, TextTarget},
};
use bevy::input::keyboard::KeyCode;
use bevy_winit::{EventLoopProxy, WinitUserEvent};
use std::cell::{Cell, RefCell};
use wasm_bindgen::prelude::*;
use web_sys::{EventTarget, HtmlCanvasElement, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

/// The hidden fields, and what the events of the page leave for the next frame.
///
/// The methods for events are in `events` and `keys`. A `password` parameter says
/// which of the two fields is meant.
pub(super) struct Fields {
    pub(super) canvas: HtmlCanvasElement,
    pub(super) document: web_sys::Document,
    pub(super) text: HtmlTextAreaElement,
    pub(super) password: HtmlInputElement,
    pub(super) proxy: EventLoopProxy<WinitUserEvent>,

    /// The steps since the last frame.
    pub(super) pending: RefCell<Vec<Step>>,
    /// The key events that were copied to the canvas, as the key and whether it
    /// was pressed. winit will report them too.
    pub(super) copies: RefCell<Vec<(KeyCode, bool)>>,
    /// Whether a composition is under way.
    pub(super) composing: Cell<bool>,
    /// The selection that the document knows, in UTF-16 units. During a
    /// composition it starts where the composition does.
    pub(super) known_selection: Cell<(usize, usize)>,

    /// The first finger, while it is down.
    pub(super) finger: Cell<Option<u64>>,
    /// What lifting the finger would focus.
    pub(super) tap: Cell<Option<Tap>>,
    /// The tap of a finger that lifted, until its `touchend`.
    pub(super) lifted: Cell<Option<Tap>>,
    /// The `tabindex` of the canvas, while it is taken away.
    tab_index: Cell<Option<String>>,
}

/// A tap that focuses a text field.
#[derive(Clone, Copy)]
pub(super) struct Tap {
    pub(super) password: bool,
    pub(super) mode: InputMode,
}

impl Fields {
    pub(super) fn new(
        canvas: HtmlCanvasElement,
        proxy: EventLoopProxy<WinitUserEvent>,
    ) -> Result<Self, JsValue> {
        let document = canvas.owner_document().ok_or(JsValue::NULL)?;
        let text: HtmlTextAreaElement = document.create_element("textarea")?.dyn_into()?;
        let password: HtmlInputElement = document.create_element("input")?.dyn_into()?;
        password.set_type("password");
        for field in [&*text, &*password] {
            hide(field)?;
        }
        Ok(Self {
            canvas,
            document,
            text,
            password,
            proxy,
            pending: Default::default(),
            copies: Default::default(),
            composing: Cell::new(false),
            known_selection: Cell::new((0, 0)),
            finger: Cell::new(None),
            tap: Cell::new(None),
            lifted: Cell::new(None),
            tab_index: Cell::new(None),
        })
    }

    /// Has the app run a frame.
    pub(super) fn wake(&self) {
        let _ = self.proxy.send_event(WinitUserEvent::WakeUp);
    }

    pub(super) fn push(&self, message: TextMessage) {
        self.pending.borrow_mut().push(Step::Text(message));
    }

    pub(super) fn field(&self, password: bool) -> &HtmlElement {
        if password { &self.password } else { &self.text }
    }

    /// Whether `target` is one of the hidden fields.
    pub(super) fn owns(&self, target: &EventTarget) -> bool {
        target == self.text.as_ref() || target == self.password.as_ref()
    }

    /// Whether one of the hidden fields has the page's focus.
    pub(super) fn has_focus(&self) -> bool {
        self.document
            .active_element()
            .is_some_and(|el| self.owns(&el))
    }

    /// Puts a field into the page and gives it focus. `mode` says which keyboard a
    /// phone shows.
    pub(super) fn focus(&self, password: bool, mode: InputMode) {
        let field = self.field(password);
        if !field.is_connected() {
            let _ = self.canvas.after_with_node_1(field);
        }
        let mode = mode_name(mode);
        if field.get_attribute("inputmode").as_deref() != Some(mode) {
            let _ = field.set_attribute("inputmode", mode);
        }
        let _ = field.focus();
        self.field(!password).remove();
        if !password && !self.password.value().is_empty() {
            self.password.set_value("");
        }
    }

    /// Gives focus to the canvas, if a hidden field has it.
    pub(super) fn release_focus(&self) {
        if self.has_focus() {
            let _ = self.canvas.focus();
        }
    }

    /// Takes both fields out of the page.
    pub(super) fn remove(&self) {
        self.release_focus();
        if self.password.is_connected() {
            self.password.set_value("");
            self.password.remove();
        }
        if self.text.is_connected() {
            self.text.remove();
        }
    }

    /// Takes the `tabindex` from the canvas, so that it cannot get focus.
    pub(super) fn take_tab_index(&self) {
        if let Some(index) = self.canvas.get_attribute("tabindex") {
            self.tab_index.set(Some(index));
            let _ = self.canvas.remove_attribute("tabindex");
        }
    }

    pub(super) fn restore_tab_index(&self) {
        if let Some(index) = self.tab_index.take() {
            let _ = self.canvas.set_attribute("tabindex", &index);
        }
    }

    /// The selection of a field, in UTF-16 units.
    pub(super) fn selection(&self, password: bool) -> Option<(usize, usize)> {
        let (start, end) = if password {
            (
                self.password.selection_start(),
                self.password.selection_end(),
            )
        } else {
            (self.text.selection_start(), self.text.selection_end())
        };
        Some((start.ok()?? as usize, end.ok()?? as usize))
    }

    /// Notes the selection of a field, without telling the document.
    pub(super) fn note_selection(&self, password: bool) {
        if let Some(selection) = self.selection(password) {
            self.known_selection.set(selection);
        }
    }

    /// Sends the selection of a field, if the browser moved it. Returns whether it
    /// did.
    pub(super) fn send_selection(&self, password: bool) -> bool {
        let known = self.known_selection.get();
        self.note_selection(password);
        let (start, end) = self.known_selection.get();
        let moved = (start, end) != known;
        if moved {
            self.push(TextMessage::SetSelection(start, end));
        }
        moved
    }

    /// Gives a field the text and selection of the document. What is equal is not
    /// set, because setting it would move the caret.
    pub(super) fn copy_target(&self, password: bool, target: &TextTarget) {
        if password {
            if self.password.value() != target.value {
                self.password.set_value(&target.value);
            }
        } else if self.text.value() != target.value {
            self.text.set_value(&target.value);
        }
        if self.selection(password) != Some(target.selection) {
            let (start, end) = target.selection;
            let _ = if password {
                self.password.set_selection_range(start as u32, end as u32)
            } else {
                self.text.set_selection_range(start as u32, end as u32)
            };
        }
        self.note_selection(password);
    }
}

/// Makes a field invisible, and turns off what a browser does to text by itself.
///
/// The font size keeps iOS from zooming in when the field gets focus.
fn hide(field: &HtmlElement) -> Result<(), JsValue> {
    field.set_tab_index(-1);
    field.set_attribute("autocomplete", "off")?;
    field.set_attribute("autocapitalize", "off")?;
    field.set_attribute("autocorrect", "off")?;
    field.set_attribute("spellcheck", "false")?;
    field.set_attribute(
        "style",
        "position:fixed;opacity:0;pointer-events:none;width:1px;height:1px;\
         padding:0;border:0;font-size:16px;overflow:hidden",
    )
}

/// The value of the `inputmode` attribute.
fn mode_name(mode: InputMode) -> &'static str {
    match mode {
        InputMode::Text => "text",
        InputMode::None => "none",
        InputMode::Decimal => "decimal",
        InputMode::Numeric => "numeric",
        InputMode::Tel => "tel",
        InputMode::Search => "search",
        InputMode::Email => "email",
        InputMode::Url => "url",
    }
}
