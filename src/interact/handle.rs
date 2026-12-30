//! The entry points of input: [`Document::handle`] and, once per frame,
//! [`Document::dispatch_frame_events`].

use super::{Clipboard, Context, Handled, Input, Interaction, pointer::PointerInput};
use crate::{
    Document,
    bind::{Formatters, Sources},
};

impl Document {
    /// Handles one input against the layout of the last update.
    ///
    /// The events and actions it causes wait in
    /// [`take_events`](Self::take_events) and
    /// [`take_actions`](Self::take_actions). The arguments of actions are
    /// evaluated with `sources` and `formatters`. Text fields copy to and paste
    /// from `clipboard`.
    ///
    /// A pointer with a position that is not finite counts as outside of the
    /// document.
    pub fn handle(
        &mut self,
        input: Input,
        sources: &dyn Sources,
        formatters: &Formatters,
        clipboard: &mut dyn Clipboard,
    ) -> Handled {
        self.drop_detached_active();
        let context = Context {
            sources,
            formatters,
        };
        self.with_interaction(|document, state| {
            state.output.begin_input();
            for report in document.compile_actions() {
                state.output.report(report.location, &report.message);
            }
            // `scroll` events wait for the frame, as in Chromium.
            document.dispatch_pending(state, Vec::new(), &context);
            let moves_hover = matches!(
                input,
                Input::PointerMove { .. } | Input::PointerDown { .. } | Input::PointerUp { .. }
            );
            if std::mem::take(&mut state.hover_stale) && !moves_hover {
                document.recompute_hover(state, &context);
            }
            let handled = document.handle_input(state, input, &context, clipboard);
            document.dispatch_pending(state, Vec::new(), &context);
            handled
        })
    }

    /// Does what waits for the frame: dispatches the events of updates and of
    /// changes from Rust, and `scroll` events. Then it computes hover again if
    /// the elements under the pointer may have changed.
    pub(crate) fn dispatch_frame_events(&mut self, sources: &dyn Sources, formatters: &Formatters) {
        let scrolled = self.take_scrolled();
        let state = self.interaction();
        if scrolled.is_empty() && !state.has_pending() && !state.hover_stale {
            return;
        }
        let context = Context {
            sources,
            formatters,
        };
        self.with_interaction(|document, state| {
            state.output.begin_input();
            document.dispatch_pending(state, scrolled, &context);
            if std::mem::take(&mut state.hover_stale) {
                document.recompute_hover(state, &context);
            }
        });
    }

    /// Hands `input` to the method for its kind.
    fn handle_input(
        &mut self,
        state: &mut Interaction,
        input: Input,
        context: &Context,
        clipboard: &mut dyn Clipboard,
    ) -> Handled {
        if let Some(focused) = input.window_focus() {
            state.window_blurred = !focused;
        }
        if let Some((x, y)) = input.position()
            && !(x.is_finite() && y.is_finite())
        {
            self.leave(state, context);
            return Handled::MISS;
        }
        match input {
            Input::PointerMove { x, y } => {
                return self.handle_pointer(state, (x, y), PointerInput::Move, context);
            }
            Input::PointerDown {
                x,
                y,
                button,
                clicks,
            } => {
                let press = PointerInput::Press { button, clicks };
                return self.handle_pointer(state, (x, y), press, context);
            }
            Input::PointerUp { x, y, button } => {
                let release = PointerInput::Release { button };
                return self.handle_pointer(state, (x, y), release, context);
            }
            Input::Wheel { x, y, dx, dy } => {
                let finite = |delta: f32| if delta.is_finite() { delta } else { 0.0 };
                let wheel = PointerInput::Wheel {
                    dx: finite(dx),
                    dy: finite(dy),
                };
                return self.handle_pointer(state, (x, y), wheel, context);
            }
            Input::Key(key) => {
                let key_used = self.handle_key(state, &key, context, clipboard);
                return Handled {
                    key_used,
                    ..Handled::MISS
                };
            }
            Input::PointerLeave => self.leave(state, context),
            Input::Blur => self.window_lost_focus(state, context),
            Input::Focus => {
                if let Some(node) = state.focus.node {
                    self.restart_blink(state, node);
                }
            }
            Input::Navigate(nav) => self.navigate(state, nav, context),
            Input::Text(text) => self.type_text(state, &text, context),
            Input::Preedit { text, cursor } => self.preedit(state, text, cursor, context),
            Input::Commit(text) => self.commit_composition(state, text, context),
            Input::DeleteSurrounding { before, after } => {
                self.delete_surrounding(state, before, after, context);
            }
            Input::ImeDisabled => self.end_composition(state, Some(context)),
        }
        Handled::MISS
    }

    /// Ends hover and everything that is held. The focused element keeps its
    /// focus.
    fn window_lost_focus(&mut self, state: &mut Interaction, context: &Context) {
        self.end_composition(state, Some(context));
        state.scrollbar.press = None;
        state.slider.press = None;
        state.field.press = None;
        self.leave(state, context);
        self.end_active(state);
        state.pointer.held.clear();
    }
}
