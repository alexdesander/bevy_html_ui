//! What each [`Step`] of a frame does.

#[cfg(feature = "picking")]
use super::state::Pick;
use super::{
    Router, Step, TextMessage, TextTarget,
    keyboard::{key_input, send_key},
    pointer::{PointerStep, Spot},
    run::WindowInput,
    shown::is_on_screen,
    text_input,
};
use crate::{
    Input, KeyInput,
    plugin::{HtmlUiPlugin, debug, instance::with_document},
};
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key as LogicalKey, KeyCode, KeyboardInput},
        mouse::MouseButton,
    },
    platform::time::Instant,
};
use glam::Vec2;

/// Runs the steps of one frame.
///
/// Of the moves only the last one goes to a document. The others only set the
/// position, for the presses between them.
pub(super) struct StepRunner<'r, 'a> {
    pub router: &'r mut Router<'a>,
    pub settings: HtmlUiPlugin,
    pub window: WindowInput,
    /// The panel that the game declared for this frame.
    pub declared: Option<Spot>,
    /// Whether a button was pressed or released in this frame.
    pub clicked: bool,
    /// Whether the last move waits until all steps ran.
    pub move_waits: bool,
}

impl StepRunner<'_, '_> {
    /// Runs all of `steps` and empties the list.
    pub(super) fn run_all(&mut self, steps: &mut Vec<Step>) {
        let last_move = steps.iter().rposition(|step| matches!(step, Step::Move(_)));
        for (index, step) in steps.drain(..).enumerate() {
            self.run(step, last_move == Some(index));
        }
        if self.move_waits {
            self.router
                .route(self.router.state.position, PointerStep::Move);
        }
    }

    fn run(&mut self, step: Step, is_last_move: bool) {
        match step {
            Step::Key(key) => self.key(&key),
            #[cfg(target_arch = "wasm32")]
            Step::DomKey(key) => self.send_key(key, None),
            Step::Text(message) => self.text(message),
            Step::Focus(focused) => self.window_focus(focused),
            // While the game has the cursor locked, it has the pointer.
            _ if self.window.cursor_locked => {}
            Step::Move(point) => self.pointer_move(point, is_last_move),
            Step::Leave => self.pointer_leave(),
            Step::Button(button, state) => self.button(button, state),
            Step::Wheel(delta) => self
                .router
                .route(self.position(), PointerStep::Wheel(delta)),
            Step::Touch(touch) => {
                self.move_waits = false;
                let position = touch.position * self.window.scale;
                self.router.finger(touch.id, touch.phase, position);
                if self.router.state.touch.is_none() {
                    // The next finger of this frame can still land on the panel.
                    self.router.state.panel = self.declared;
                }
            }
        }
    }

    fn key(&mut self, key: &KeyboardInput) {
        let modifiers = self.router.state.keys.update(key);
        if self.settings.debug_overlay
            && (key.key_code == KeyCode::F12 || key.logical_key == LogicalKey::F12)
            && key.state.is_pressed()
            && !key.repeat
        {
            debug::shortcut(self.router.world, self.router.state.owner, modifiers.shift);
        }
        #[cfg(target_arch = "wasm32")]
        if self
            .router
            .world
            .non_send::<crate::plugin::web::Bridge>()
            .copied(key)
        {
            // It came as a `DomKey` too.
            return;
        }
        if self.router.state.key.is_some() {
            self.send_key(key_input(key, modifiers), key.text.as_deref());
        }
    }

    /// Sends a key to the document with key focus.
    fn send_key(&mut self, key: KeyInput, text: Option<&str>) {
        let Some(entity) = self.router.state.key else {
            return;
        };
        let navigates = self.settings.keyboard_navigation;
        with_document(
            self.router.world,
            entity,
            |document, sources, formatters| {
                send_key(key, text, navigates, |input| {
                    document.handle(input, sources, formatters, self.router.clipboard)
                });
            },
        );
    }

    /// Sends text of the input method to the field that it was meant for.
    fn text(&mut self, message: TextMessage) {
        let state = &self.router.state;
        if state.blurred || state.lost_focus {
            return;
        }
        let Some(entity) = state.key else { return };
        let target = self.router.world.get_resource::<TextTarget>();
        let Some(field) = target
            .filter(|target| target.document == entity)
            .map(|target| target.field)
        else {
            return;
        };
        with_document(
            self.router.world,
            entity,
            |document, sources, formatters| {
                text_input::deliver(
                    document,
                    field,
                    message,
                    sources,
                    formatters,
                    self.router.clipboard,
                );
            },
        );
    }

    fn window_focus(&mut self, focused: bool) {
        for shown in self.router.shown {
            let input = if focused { Input::Focus } else { Input::Blur };
            self.router.send(shown.entity, input);
        }
        self.router.state.blurred = !focused;
        if !focused {
            self.router.state.lost_focus = true;
            self.router.state.keys.clear();
            self.router.state.clear_pointer();
            self.move_waits = false;
        }
    }

    fn pointer_move(&mut self, point: Vec2, is_last_move: bool) {
        let position = Some(point * self.window.scale);
        self.router.state.position = position;
        if !is_last_move {
            return;
        }
        // After a press in this frame the last move waits for the release. If that
        // comes in this frame too, the document gets it first, at this position.
        if self.clicked && !self.router.state.held.is_empty() {
            self.move_waits = true;
        } else {
            self.router.route(position, PointerStep::Move);
        }
    }

    fn pointer_leave(&mut self) {
        self.move_waits = false;
        self.router.state.position = None;
        // A press on a panel stays there: only the game knows where the pointer is
        // on the panel.
        let holds_panel = self
            .router
            .state
            .pressed
            .is_some_and(|pressed| !is_on_screen(self.router.world, pressed));
        if !holds_panel {
            self.router.leave();
        }
    }

    fn button(&mut self, button: MouseButton, state: ButtonState) {
        self.clicked = true;
        let position = self.position();
        let step = if state.is_pressed() {
            let place = position.unwrap_or_default();
            let clicks = self
                .router
                .state
                .clicks
                .press(button, place, Instant::now());
            PointerStep::Down { button, clicks }
        } else {
            #[cfg(feature = "picking")]
            if let Some(document) = self.router.state.pressed {
                let pick = Pick {
                    touch: None,
                    document,
                };
                self.router.state.released.push(pick);
            }
            PointerStep::Up(button)
        };
        self.router.route(position, step);
        // The panel that the press held may not be the declared one.
        if self.router.state.pressed.is_none() && self.router.state.panel != self.declared {
            self.router.leave();
            self.router.state.panel = self.declared;
            if self.declared.is_some() && !self.move_waits {
                self.router.route(position, PointerStep::Move);
            }
        }
    }

    /// Where the mouse is, in physical pixels.
    fn position(&self) -> Option<Vec2> {
        self.router.state.position.or(self.window.cursor)
    }
}
