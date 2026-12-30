//! Whether the UI has the pointer and the keyboard.

use super::{Router, focus::has_focused_element, shown::is_on_screen};
use bevy_ecs::prelude::*;

/// Whether the UI has the pointer and the keyboard. Game systems should then
/// leave their input alone, for example with the run conditions
/// [`ui_has_pointer`] and [`ui_has_keyboard`].
///
/// The UI has the pointer while it is over a document that has something there,
/// or while a press on a document holds it. For a finger this includes the frame
/// in which it lifts. The UI has the keyboard while an element has focus in the
/// document with key focus.
///
/// [`HtmlUiSystems::Input`](crate::HtmlUiSystems::Input) updates this. After
/// [`HtmlUiSystems::Update`](crate::HtmlUiSystems::Update) the pointer is
/// updated again for the next frame, because the document under a still pointer
/// may have changed.
#[derive(Resource, Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct UiCapture {
    /// The UI has the pointer.
    pub pointer: bool,
    /// A screen document has the pointer.
    pub screen_pointer: bool,
    /// The UI has the keyboard.
    pub keyboard: bool,
}

/// A run condition: the UI has the pointer.
///
/// `not(ui_has_pointer())` runs a system while the game has it.
pub fn ui_has_pointer() -> impl FnMut(Option<Res<UiCapture>>) -> bool + Clone {
    |capture| capture.is_some_and(|capture| capture.pointer)
}

/// A run condition: the UI has the keyboard.
pub fn ui_has_keyboard() -> impl FnMut(Option<Res<UiCapture>>) -> bool + Clone {
    |capture| capture.is_some_and(|capture| capture.keyboard)
}

impl Router<'_> {
    pub(super) fn update_keyboard_capture(&mut self) {
        let key = self.state.key;
        let keyboard = key.is_some_and(|entity| has_focused_element(self.world, entity));
        self.world.resource_mut::<UiCapture>().keyboard = keyboard;
    }

    pub(super) fn update_pointer_capture(&mut self) {
        // After the finger lifted, a press outside of all documents can come in the
        // same frame. The game then has the pointer.
        let lifted = self.state.lifted.filter(|_| !self.state.outside);
        let holder = self.state.holder().or(lifted);
        let on_screen = holder.is_some_and(|entity| is_on_screen(self.world, entity));
        let mut capture = self.world.resource_mut::<UiCapture>();
        capture.pointer = holder.is_some();
        capture.screen_pointer = on_screen;
    }
}
