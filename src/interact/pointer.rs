//! What the pointer does: moves, presses, releases and the wheel.
//!
//! The events are those that Chromium dispatches for a mouse:
//!
//! - A move, a press or a release at a new place first sends the boundary
//!   events that `hover` describes. The wheel sends them after `wheel`.
//! - A release of the primary button sends `click` to the nearest common
//!   ancestor of the pressed and the released element, and then `dblclick` if
//!   it was the second click in a row. A disabled element gets neither.
//!
//! A press on a scrollbar or a range slider holds the pointer until the
//! release: hover stays as it is, and moves go to the held part.

use super::{Button, Context, EventInfo, EventKind, EventSource, Handled, Interaction};
use crate::{Document, NodeId};

/// An input of the pointer, apart from its position.
#[derive(Clone, Copy)]
pub(super) enum PointerInput {
    Move,
    Press { button: Button, clicks: u8 },
    Release { button: Button },
    Wheel { dx: f32, dy: f32 },
}

/// A press of a button at `(x, y)`.
#[derive(Clone, Copy)]
pub(super) struct Press {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) button: Button,
    /// The presses in a row, 2 for the second of a double click.
    pub(super) clicks: u8,
}

/// A press of the primary button that its release may turn into a click.
#[derive(Clone, Copy)]
pub(super) struct ClickPress {
    pub(super) target: NodeId,
    /// The presses in a row, 2 for the second of a double click.
    pub(super) clicks: u8,
}

/// The information of a pointer event at `(x, y)`.
fn pointer_info(state: &Interaction, (x, y): (f32, f32), button: Option<Button>) -> EventInfo {
    EventInfo {
        button,
        x,
        y,
        ..EventInfo::without_pointer(state, EventSource::Pointer)
    }
}

impl Document {
    /// Handles an input of the pointer at the finite position `(x, y)`.
    pub(super) fn handle_pointer(
        &mut self,
        state: &mut Interaction,
        (x, y): (f32, f32),
        input: PointerInput,
        context: &Context,
    ) -> Handled {
        let mut hit = self.hit_test(x, y);
        // As in Chromium, `wheel` goes to what the scroll brought under the
        // pointer.
        if let PointerInput::Wheel { dx, dy } = input
            && self.has_pointer(state, hit)
            && self.wheel_scroll(hit, dx, dy)
        {
            hit = self.hit_test(x, y);
        }
        if !self.has_pointer(state, hit) {
            self.leave(state, context);
            return Handled::MISS;
        }
        state.pointer.position = Some((x, y));
        match input {
            PointerInput::Move => self.pointer_moved(state, (x, y), hit, context),
            PointerInput::Press { button, clicks } => {
                self.move_hover(state, hit, context);
                if let Some(target) = hit {
                    let press = Press {
                        x,
                        y,
                        button,
                        clicks,
                    };
                    self.press(state, target, press, context);
                }
                self.sync_parts(state);
            }
            PointerInput::Release { button } => {
                self.pointer_released(state, (x, y), button, hit, context);
            }
            PointerInput::Wheel { dx, dy } => {
                if let Some(target) = hit {
                    let info = EventInfo {
                        dx,
                        dy,
                        ..pointer_info(state, (x, y), None)
                    };
                    self.dispatch(state, EventKind::Wheel, target, info, context);
                }
                self.move_hover(state, hit, context);
                self.sync_parts(state);
            }
        }
        Handled {
            hit: true,
            cursor: self.cursor_at(x, y),
            key_used: false,
        }
    }

    /// Whether the pointer belongs to this document with `hit` under it.
    pub(super) fn has_pointer(&self, state: &Interaction, hit: Option<NodeId>) -> bool {
        if !state.pointer.held.is_empty() {
            return true;
        }
        let Some(hit) = hit else {
            return false;
        };
        let dom = self.dom();
        !state.pass_through
            || self.viewport_scrolls()
            || (Some(hit) != dom.document_element() && Some(hit) != dom.body())
    }

    /// Whether the viewport can scroll: `html` or `body` sets `overflow` to
    /// `auto` or `scroll`, and there is content past the viewport.
    fn viewport_scrolls(&self) -> bool {
        self.scroller()
            .and_then(|root| self.scroll_range(root))
            .is_some_and(|(x, y)| x > 0.0 || y > 0.0)
    }

    fn pointer_moved(
        &mut self,
        state: &mut Interaction,
        (x, y): (f32, f32),
        hit: Option<NodeId>,
        context: &Context,
    ) {
        // A held scrollbar sends no events. A held slider sends its own.
        if state.scrollbar.press.is_some() {
            self.drag_scrollbar(state, x, y);
            return;
        }
        let info = pointer_info(state, (x, y), None);
        if state.slider.press.is_some() {
            self.drag_slider(state, (x, y), info, context);
            self.sync_slider_parts(state);
            return;
        }
        self.move_hover(state, hit, context);
        self.drag_field(state, x, y, context);
        if let Some(target) = hit {
            self.dispatch(state, EventKind::PointerMove, target, info, context);
        }
        self.sync_parts(state);
    }

    fn press(&mut self, state: &mut Interaction, target: NodeId, press: Press, context: &Context) {
        let Press { x, y, button, .. } = press;
        let primary = button == Button::Primary;
        let info = pointer_info(state, (x, y), Some(button));
        self.dispatch(state, EventKind::PointerDown, target, info.clone(), context);

        // Recorded from Chromium: the `input` of a slider comes before focus
        // moves.
        let on_slider = primary
            && state.scrollbar.press.is_none()
            && state.slider.press.is_none()
            && self.press_slider(state, target, (x, y), &info, context);
        let opened = if primary && !on_slider {
            self.press_select(state, target, &info, context)
        } else {
            None
        };

        let caret_stale = self.caret_stale;
        let focusable = self.focus_pressed(state, target, opened, &info, context);
        let bar = self.scrollbar_at(x, y);
        if let Some(node) = focusable {
            if bar.is_some() && self.dom().editor(node).is_some() {
                // A press on the scrollbar of a text field focuses the field,
                // but must not scroll it back to the caret.
                self.caret_stale = caret_stale;
            } else {
                self.press_focused(state, node, press, context);
            }
        }

        // A press takes `:active` over from a navigation action.
        if state.active.button.is_none() {
            let chain = self.chain(Some(target));
            self.set_active(state, chain);
            state.active.button = Some(button);
        }
        if !state.pointer.held.contains(&button) {
            state.pointer.held.push(button);
        }
        if !primary {
            return;
        }
        // The release of a slider sends its own click.
        if !on_slider {
            state.pointer.press = Some(ClickPress {
                target,
                clicks: press.clicks,
            });
        }
        // As in Chromium, a press on a scrollbar makes no click.
        if state.scrollbar.press.is_none()
            && let Some(bar) = bar
            && self.press_scrollbar(state, bar, x, y)
        {
            state.pointer.press = None;
        }
    }

    /// Focuses what a press on `target` focuses, and returns it: the option of
    /// the picker that the press `opened`, or else the nearest focusable
    /// element. Without one, focus is cleared.
    fn focus_pressed(
        &mut self,
        state: &mut Interaction,
        target: NodeId,
        opened: Option<NodeId>,
        info: &EventInfo,
        context: &Context,
    ) -> Option<NodeId> {
        let focusable = opened.or_else(|| {
            self.chain(Some(target))
                .into_iter()
                .find(|&node| self.is_focusable(node))
        });
        // Recorded from Chromium: a text field matches `:focus-visible` also
        // after a press, because it takes keys.
        let is_field = focusable.is_some_and(|node| self.dom().editor(node).is_some());
        if opened.is_none() {
            state.focus.from_pointer = !is_field;
        }
        self.focus_and_dispatch(state, focusable, is_field, info, context);
        focusable
    }

    fn pointer_released(
        &mut self,
        state: &mut Interaction,
        (x, y): (f32, f32),
        button: Button,
        hit: Option<NodeId>,
        context: &Context,
    ) {
        let info = pointer_info(state, (x, y), Some(button));
        let primary = button == Button::Primary;
        // The release of a held part goes to its element, and hover follows
        // after it.
        let held = if primary {
            self.held_element(state)
        } else {
            None
        };
        if held.is_none() {
            self.move_hover(state, hit, context);
        }
        state.pointer.held.retain(|&held| held != button);
        let (mut slider, mut click) = (None, None);
        if primary {
            state.scrollbar.press = None;
            if let Some(press) = state.field.press.take() {
                self.release_field(state, press, x, y);
            }
            slider = state.slider.press.take();
            click = state.pointer.press.take();
        }
        if let Some(target) = held.or(hit) {
            self.dispatch(state, EventKind::PointerUp, target, info.clone(), context);
        }
        if state.active.button == Some(button) {
            self.end_active(state);
        }
        if let Some(press) = slider {
            self.release_slider(state, press, info.clone(), context);
        }
        if let (Some(press), Some(target)) = (click, hit) {
            self.release_click(state, press, target, info, context);
        }
        if held.is_some() {
            self.move_hover(state, hit, context);
        }
        self.sync_parts(state);
    }

    /// The element whose scrollbar or slider is held, if it still exists.
    fn held_element(&self, state: &Interaction) -> Option<NodeId> {
        let scrollbar = state.scrollbar.press.as_ref().map(|press| press.node);
        let slider = state.slider.press.as_ref().map(|press| press.node);
        scrollbar
            .or(slider)
            .filter(|&node| self.dom().contains(node))
    }

    /// Clicks after `press` was released on `target`.
    fn release_click(
        &mut self,
        state: &mut Interaction,
        press: ClickPress,
        target: NodeId,
        info: EventInfo,
        context: &Context,
    ) {
        let Some(common) = self.common_ancestor(press.target, target) else {
            return;
        };
        if self.disabled(press.target) || self.disabled(target) {
            return;
        }
        self.click(state, common, info.clone(), context);
        if press.clicks == 2 {
            self.dispatch(state, EventKind::DblClick, common, info, context);
        }
    }
}
