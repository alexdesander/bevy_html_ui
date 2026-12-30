//! The queue of input steps, and the system that fills it from the window.

use super::{UiPointer, UiWheel, text_input, text_input::TextMessage};
use bevy::{
    input::{
        ButtonState,
        keyboard::KeyboardInput,
        mouse::{MouseButton, MouseScrollUnit, MouseWheel},
        touch::{TouchInput, TouchPhase},
    },
    window::{PrimaryWindow, Window, WindowEvent},
};
use bevy_ecs::prelude::*;
use glam::Vec2;

/// The steps of this frame, in the order in which they arrived.
#[derive(Default, Resource)]
pub(in crate::plugin) struct InputQueue(pub Vec<Step>);

/// One step of input. Positions are in logical pixels of the window.
pub(in crate::plugin) enum Step {
    Move(Vec2),
    /// The mouse left the window.
    Leave,
    Button(MouseButton, ButtonState),
    Wheel(UiWheel),
    Touch(TouchInput),
    /// The window got focus or lost it.
    Focus(bool),
    Key(KeyboardInput),
    /// A key from the hidden text field of the browser.
    #[cfg(target_arch = "wasm32")]
    DomKey(crate::KeyInput),
    Text(TextMessage),
}

/// Queues the input of the primary window, and updates [`UiPointer`].
///
/// If there is no primary window, input of every window counts.
pub(super) fn collect(
    mut events: MessageReader<WindowEvent>,
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    pointer: ResMut<UiPointer>,
    mut finger: Local<Option<u64>>,
    mut queue: ResMut<InputQueue>,
    settings: Res<text_input::Settings>,
    #[cfg(target_arch = "wasm32")] web: NonSend<crate::plugin::web::Bridge>,
) {
    #[cfg(target_arch = "wasm32")]
    web.drain(&mut queue);
    let mut collector = Collector {
        window: windows.single().ok(),
        pointer,
        finger: &mut finger,
        takes_text: settings.active.is_some(),
    };
    // The finger lifted in the last frame.
    if collector.pointer.touch.is_some() && collector.finger.is_none() {
        *collector.pointer = collector.mouse();
    }
    for event in events.read() {
        if let Some(step) = collector.step(event) {
            queue.0.push(step);
        }
    }
}

struct Collector<'a> {
    /// The primary window.
    window: Option<(Entity, &'a Window)>,
    pointer: ResMut<'a, UiPointer>,
    /// The finger that has the pointer. Others are ignored until it lifts.
    finger: &'a mut Option<u64>,
    /// Whether an input method writes into a document.
    takes_text: bool,
}

impl Collector<'_> {
    fn is_ours(&self, window: Entity) -> bool {
        self.window.is_none_or(|(primary, _)| primary == window)
    }

    /// The pointer at the position of the mouse.
    fn mouse(&self) -> UiPointer {
        UiPointer {
            position: self.window.and_then(|(_, window)| window.cursor_position()),
            touch: None,
        }
    }

    fn step(&mut self, event: &WindowEvent) -> Option<Step> {
        match event {
            WindowEvent::TouchInput(touch) if self.is_ours(touch.window) => self.touch(*touch),
            WindowEvent::WindowFocused(focus) if self.is_ours(focus.window) => {
                Some(self.focus(focus.focused))
            }
            WindowEvent::KeyboardInput(key) if self.is_ours(key.window) => {
                Some(Step::Key(key.clone()))
            }
            WindowEvent::Ime(ime) if self.takes_text => {
                let (window, message) = text_input::native(ime)?;
                self.is_ours(window).then_some(Step::Text(message))
            }
            // A finger takes the place of the mouse.
            _ if self.pointer.touch.is_some() => None,
            _ => self.mouse_step(event),
        }
    }

    fn mouse_step(&mut self, event: &WindowEvent) -> Option<Step> {
        match event {
            WindowEvent::CursorMoved(moved)
                if self.is_ours(moved.window) && moved.position.is_finite() =>
            {
                *self.pointer = UiPointer {
                    position: Some(moved.position),
                    touch: None,
                };
                Some(Step::Move(moved.position))
            }
            WindowEvent::CursorLeft(left) if self.is_ours(left.window) => {
                *self.pointer = UiPointer::default();
                Some(Step::Leave)
            }
            WindowEvent::MouseButtonInput(input) if self.is_ours(input.window) => {
                Some(Step::Button(input.button, input.state))
            }
            WindowEvent::MouseWheel(wheel) if self.is_ours(wheel.window) => wheel_step(wheel),
            _ => None,
        }
    }

    fn touch(&mut self, mut touch: TouchInput) -> Option<Step> {
        if touch.phase == TouchPhase::Started && self.finger.is_none() && touch.position.is_finite()
        {
            *self.finger = Some(touch.id);
        }
        if *self.finger != Some(touch.id) {
            return None;
        }
        if !touch.position.is_finite() {
            touch.phase = TouchPhase::Canceled;
            touch.position = self.pointer.position.unwrap_or_default();
        }
        *self.pointer = UiPointer {
            position: Some(touch.position),
            touch: Some(touch.id),
        };
        if matches!(touch.phase, TouchPhase::Ended | TouchPhase::Canceled) {
            *self.finger = None;
        }
        Some(Step::Touch(touch))
    }

    fn focus(&mut self, focused: bool) -> Step {
        if !focused {
            *self.finger = None;
            *self.pointer = UiPointer::default();
        } else if self.pointer.position.is_none() {
            *self.pointer = self.mouse();
        }
        Step::Focus(focused)
    }
}

/// `None` for a delta that is not finite.
fn wheel_step(wheel: &MouseWheel) -> Option<Step> {
    // Bevy's wheel is positive to the left and up.
    let delta = -Vec2::new(wheel.x, wheel.y);
    if !delta.is_finite() {
        return None;
    }
    Some(Step::Wheel(match wheel.unit {
        MouseScrollUnit::Line => UiWheel::Lines(delta),
        MouseScrollUnit::Pixel => UiWheel::Pixels(delta),
    }))
}
