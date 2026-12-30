//! Range sliders under the pointer and the keys, as recorded from Chromium.
//!
//! **Pointer.** A press of the primary button holds the thumb. A press beside
//! the thumb first moves its center to the pointer. While it is held, the
//! center follows the pointer along the track, wherever the pointer goes. The
//! value snaps to the `step`, except with `step="any"`. A slider whose thumb is
//! not displayed does not follow.
//!
//! | When | Events at the slider |
//! | --- | --- |
//! | the value changes | `input`; at a press, before focus moves |
//! | the pointer moves | `pointermove`, and hover stays |
//! | the release | `pointerup`, then `change` if the value differs from that at the press, then `click` |
//!
//! **Keys.** Home and End go to the minimum and the maximum. PageUp and
//! PageDown change the value by a tenth of the range, but at least by a step.
//! Each change sends `input` and `change` after the `keydown`. None of these
//! keys scroll while a slider has focus.
//!
//! **Navigation.** `Nav::Left` and `Nav::Right` step the value down and up.
//! This rule is not Chromium's.
//!
//! **Parts.** The track is `:hover` while the pointer is on the slider, and the
//! thumb while it is on the thumb. The held part is `:active`; a held thumb
//! makes its track active too.

use super::{
    Context, EventInfo, EventKind, EventSource, Interaction, Key, KeyInput, keyboard::key_info,
    navigate::Step, parts::PointedParts,
};
use crate::{
    ControlKind, Document, NodeId,
    controls::RangeStep,
    layout::{SliderHit, SliderPart},
};

/// A press of the primary button on a range slider, until its release.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct SliderPress {
    pub(super) node: NodeId,
    part: SliderHit,
    /// The value of the slider before the press.
    value: String,
}

impl Document {
    /// Whether `node` is a range slider that is not disabled.
    pub(super) fn is_slider(&self, node: NodeId) -> bool {
        self.dom().control_kind(node) == Some(ControlKind::Range) && !self.disabled(node)
    }

    /// A press of the primary button at `(x, y)` on `target`. Returns whether
    /// it holds a slider.
    pub(super) fn press_slider(
        &mut self,
        state: &mut Interaction,
        target: NodeId,
        (x, y): (f32, f32),
        info: &EventInfo,
        context: &Context,
    ) -> bool {
        if !self.is_slider(target) {
            return false;
        }
        let Some((slider, (x, y))) = self.slider_at(target, x, y) else {
            return false;
        };
        if !slider.thumb_shown {
            return false;
        }
        let part = slider.hit(x, y);
        state.slider.press = Some(SliderPress {
            node: target,
            part,
            value: self.dom().value(target).unwrap_or_default(),
        });
        if part != SliderHit::Thumb {
            let step = RangeStep::At(slider.fraction_at(x));
            self.change_slider(state, target, step, info, context);
        }
        true
    }

    /// The pointer moved to `(x, y)` while a slider is held.
    pub(super) fn drag_slider(
        &mut self,
        state: &mut Interaction,
        (x, y): (f32, f32),
        info: EventInfo,
        context: &Context,
    ) {
        let Some(node) = state.slider.press.as_ref().map(|press| press.node) else {
            return;
        };
        if !self.dom().contains(node) {
            return;
        }
        self.dispatch(state, EventKind::PointerMove, node, info.clone(), context);
        // The slider may have been disabled since the press.
        if !self.disabled(node)
            && let Some((slider, (x, _))) = self.slider_at(node, x, y)
        {
            let step = RangeStep::At(slider.fraction_at(x));
            self.change_slider(state, node, step, &info, context);
        }
    }

    /// Sends what follows the `pointerup` that ended `press`.
    pub(super) fn release_slider(
        &mut self,
        state: &mut Interaction,
        press: SliderPress,
        info: EventInfo,
        context: &Context,
    ) {
        let node = press.node;
        if !self.dom().contains(node) || self.disabled(node) {
            return;
        }
        // The `type` may have changed since the press. HTML sends `change` only
        // while the input is a range.
        if self.is_slider(node) && self.dom().value(node).as_ref() != Some(&press.value) {
            self.dispatch(state, EventKind::Change, node, info.clone(), context);
        }
        self.dispatch(state, EventKind::Click, node, info, context);
    }

    /// Lets the slider `focused` take `key`, after its `keydown`. Returns
    /// whether it did.
    pub(super) fn slider_key(
        &mut self,
        state: &mut Interaction,
        focused: Option<NodeId>,
        key: &KeyInput,
        context: &Context,
    ) -> bool {
        let Some(node) = focused.filter(|&node| self.is_slider(node)) else {
            return false;
        };
        if !key.pressed || key.modifiers.makes_shortcut() {
            return false;
        }
        let step = match key.key {
            Key::Home => RangeStep::Min,
            Key::End => RangeStep::Max,
            Key::PageUp => RangeStep::PageUp,
            Key::PageDown => RangeStep::PageDown,
            _ => return false,
        };
        let info = key_info(state, key);
        self.commit_slider(state, node, step, info, context);
        true
    }

    /// Steps the focused slider `node` for a navigation action.
    pub(super) fn step_slider(
        &mut self,
        state: &mut Interaction,
        node: NodeId,
        step: Step,
        context: &Context,
    ) {
        let step = match step {
            Step::Previous => RangeStep::Down,
            Step::Next => RangeStep::Up,
        };
        let info = EventInfo::without_pointer(state, EventSource::Navigation);
        self.commit_slider(state, node, step, info, context);
    }

    /// Changes the slider `node` by a `step` that is complete at once, so
    /// `change` follows `input`.
    fn commit_slider(
        &mut self,
        state: &mut Interaction,
        node: NodeId,
        step: RangeStep,
        info: EventInfo,
        context: &Context,
    ) {
        if self.change_slider(state, node, step, &info, context) {
            self.dispatch(state, EventKind::Change, node, info, context);
        }
    }

    /// Changes the value of the slider `node` by `step`, with `input`. Returns
    /// whether the value changed.
    fn change_slider(
        &mut self,
        state: &mut Interaction,
        node: NodeId,
        step: RangeStep,
        info: &EventInfo,
        context: &Context,
    ) -> bool {
        let dom = self.dom();
        let Some(value) = dom.range_step(node, step) else {
            return false;
        };
        if dom.value(node).as_ref() == Some(&value) {
            return false;
        }
        self.dom_mut().set_value(node, &value);
        self.dispatch(state, EventKind::Input, node, info.clone(), context);
        true
    }

    /// Sets which part of a slider is hovered and which is active.
    pub(super) fn sync_slider_parts(&mut self, state: &mut Interaction) {
        let hover = match (state.pointer.position, state.hover.chain.first()) {
            (Some((x, y)), Some(&node)) => self
                .slider_at(node, x, y)
                .map(|(slider, (x, y))| (node, slider.hit(x, y))),
            _ => None,
        };
        let press = state.slider.press.as_ref();
        let pointed = PointedParts {
            hover,
            active: press.map(|press| (press.node, press.part)),
        };
        let elements = pointed.elements();
        for &node in &state.slider.marked {
            if !elements.contains(&node) {
                self.set_slider_part(node, SliderPart::default());
            }
        }
        for &node in &elements {
            let (hover, active) = pointed.of(node);
            self.set_slider_part(node, SliderPart { hover, active });
        }
        state.slider.marked = elements;
    }
}
