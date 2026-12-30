//! What a document sends: [`Event`]s and markup [`Action`]s.

use smol_str::SmolStr;

use super::{Button, Interaction, KeyInput, Modifiers};
use crate::{NodeId, OwnedValue, css::PseudoElement};

/// An event dispatched to an element.
#[derive(Clone, PartialEq, Debug)]
pub struct Event {
    /// What happened.
    pub kind: EventKind,
    /// The element it was dispatched to.
    pub target: NodeId,
    /// What it carries.
    pub info: EventInfo,
}

/// The kind of an [`Event`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum EventKind {
    /// `pointerdown`
    PointerDown,
    /// `pointerup`
    PointerUp,
    /// `pointermove`
    PointerMove,
    /// `pointerover`
    PointerOver,
    /// `pointerout`
    PointerOut,
    /// `pointerenter`, which does not bubble.
    PointerEnter,
    /// `pointerleave`, which does not bubble.
    PointerLeave,
    /// `click`
    Click,
    /// `dblclick`
    DblClick,
    /// `wheel`
    Wheel,
    /// `keydown`
    KeyDown,
    /// `keyup`
    KeyUp,
    /// `focus`, which does not bubble.
    Focus,
    /// `blur`, which does not bubble.
    Blur,
    /// `focusin`
    FocusIn,
    /// `focusout`
    FocusOut,
    /// `scroll`, which does not bubble on an element.
    Scroll,
    /// `cancel`, from [`Nav::Cancel`](super::Nav::Cancel).
    Cancel,
    /// `transitionrun`
    TransitionRun,
    /// `transitionstart`
    TransitionStart,
    /// `transitionend`
    TransitionEnd,
    /// `transitioncancel`
    TransitionCancel,
    /// `animationstart`
    AnimationStart,
    /// `animationiteration`
    AnimationIteration,
    /// `animationend`
    AnimationEnd,
    /// `animationcancel`
    AnimationCancel,
    /// `compositionstart`
    CompositionStart,
    /// `compositionupdate`
    CompositionUpdate,
    /// `compositionend`
    CompositionEnd,
    /// `input`: the user changed the value or the checkedness of a control.
    Input,
    /// `change`: the user committed a change of the value or the checkedness of
    /// a control.
    Change,
}

impl EventKind {
    /// The type of the event, such as `pointerdown`. An action names it in
    /// `data-on-<type>`.
    pub fn name(self) -> &'static str {
        match self {
            EventKind::PointerDown => "pointerdown",
            EventKind::PointerUp => "pointerup",
            EventKind::PointerMove => "pointermove",
            EventKind::PointerOver => "pointerover",
            EventKind::PointerOut => "pointerout",
            EventKind::PointerEnter => "pointerenter",
            EventKind::PointerLeave => "pointerleave",
            EventKind::Click => "click",
            EventKind::DblClick => "dblclick",
            EventKind::Wheel => "wheel",
            EventKind::KeyDown => "keydown",
            EventKind::KeyUp => "keyup",
            EventKind::Focus => "focus",
            EventKind::Blur => "blur",
            EventKind::FocusIn => "focusin",
            EventKind::FocusOut => "focusout",
            EventKind::Scroll => "scroll",
            EventKind::Cancel => "cancel",
            EventKind::TransitionRun => "transitionrun",
            EventKind::TransitionStart => "transitionstart",
            EventKind::TransitionEnd => "transitionend",
            EventKind::TransitionCancel => "transitioncancel",
            EventKind::AnimationStart => "animationstart",
            EventKind::AnimationIteration => "animationiteration",
            EventKind::AnimationEnd => "animationend",
            EventKind::AnimationCancel => "animationcancel",
            EventKind::CompositionStart => "compositionstart",
            EventKind::CompositionUpdate => "compositionupdate",
            EventKind::CompositionEnd => "compositionend",
            EventKind::Input => "input",
            EventKind::Change => "change",
        }
    }

    /// Whether the event bubbles from its target up to the root element.
    pub fn bubbles(self) -> bool {
        !matches!(
            self,
            EventKind::PointerEnter
                | EventKind::PointerLeave
                | EventKind::Focus
                | EventKind::Blur
                | EventKind::Scroll
        )
    }
}

/// What an event carries.
#[derive(Clone, PartialEq, Debug)]
pub struct EventInfo {
    /// The text of a composition event, or the text that an `input` event
    /// inserted.
    pub data: Option<SmolStr>,
    /// Whether a composition was open at a key or `input` event.
    pub composing: bool,
    /// The button that was pressed or released, for those events.
    pub button: Option<Button>,
    /// The key, for key events.
    pub key: Option<KeyInput>,
    /// The pointer's distance from the left of the viewport, in CSS px. 0 for
    /// an event without a pointer.
    pub x: f32,
    /// The pointer's distance from the top of the viewport, in CSS px. 0 for an
    /// event without a pointer.
    pub y: f32,
    /// How far a `wheel` event scrolls to the right, in CSS px.
    pub dx: f32,
    /// How far a `wheel` event scrolls down, in CSS px.
    pub dy: f32,
    /// The modifier keys that were held.
    pub modifiers: Modifiers,
    /// Where it came from.
    pub source: EventSource,
    /// The details of a transition or animation event.
    pub motion: Option<MotionInfo>,
}

impl EventInfo {
    /// The information of an event that has no pointer, button or key.
    pub(super) fn without_pointer(state: &Interaction, source: EventSource) -> EventInfo {
        EventInfo {
            data: None,
            composing: false,
            button: None,
            key: None,
            x: 0.0,
            y: 0.0,
            dx: 0.0,
            dy: 0.0,
            modifiers: state.modifiers,
            source,
            motion: None,
        }
    }
}

/// Where an event came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventSource {
    /// The pointer or the wheel.
    Pointer,
    /// The keyboard.
    Keyboard,
    /// A navigation action.
    Navigation,
    /// Rust.
    Script,
}

/// The details of a transition or animation event.
#[derive(Clone, PartialEq, Debug)]
pub struct MotionInfo {
    /// The property of the transition, or the name of the animation.
    pub name: String,
    /// How long the transition or animation ran, in seconds, as the
    /// `elapsedTime` of the DOM event.
    pub elapsed: f32,
    /// The pseudo-element that is animated, if it is one.
    pub pseudo: Option<PseudoElement>,
}

/// A markup action that an event sent, declared as `data-on-<event>`.
#[derive(Debug, PartialEq)]
pub struct Action {
    /// The action's name.
    pub name: String,
    /// Its arguments, evaluated when the event was dispatched. One that failed
    /// is null.
    pub args: Vec<OwnedValue>,
    /// The element the event was dispatched to.
    pub target: NodeId,
    /// The element that declares the action.
    pub element: NodeId,
    /// What the event carries.
    pub event: EventInfo,
    /// The event's kind.
    pub kind: EventKind,
}
