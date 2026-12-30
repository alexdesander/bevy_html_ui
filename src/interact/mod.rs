//! Interaction: what an input does to a [`Document`](crate::Document).
//!
//! [`Document::handle`](crate::Document::handle) takes one [`Input`] and works
//! on the layout of the last update. It changes the state of elements, such as
//! `:hover`, focus and the values of controls, and queues [`Event`]s and
//! [`Action`]s for the owner.
//!
//! # From an input to its events
//!
//! 1. `handle` takes the `Interaction` state out of the document, dispatches
//!    the events that waited, and calls the method for the kind of input.
//! 2. That method finds the target and does what the input does there. Most of
//!    the rules are recorded from Chromium.
//! 3. `dispatch` queues each event, and the actions of the elements on its
//!    path.
//!
//! Changes from Rust and from updates also cause events, such as `scroll` or
//! `transitionend`. They wait until the next input or binding update.
//!
//! An element that is disabled, or inside a disabled one, is hovered and gets
//! events like any other, but no clicks, and it sends no actions.
//!
//! # Files
//!
//! | File | What it holds |
//! | --- | --- |
//! | **What goes in and out** | |
//! | `input` | inputs, keys, buttons, and which key makes which navigation action |
//! | `event` | events and actions |
//! | `clipboard` | the clipboard that the owner passes in |
//! | `output` | the queues of events, actions and diagnostics |
//! | **The way of an input** | |
//! | `handle` | the entry points, and the choice of the method for an input |
//! | `state` | what is remembered between inputs |
//! | `dispatch` | sending an event and its actions |
//! | `ancestors` | the element chain that events, hover and focus follow |
//! | **The pointer** | |
//! | `pointer` | moves, presses, releases, the wheel |
//! | `hover`, `active` | the elements that match `:hover` and `:active` |
//! | `click` | what a click does to checkboxes, radios and labels |
//! | **The keyboard and navigation** | |
//! | `keyboard` | who takes a key |
//! | `navigate` | the navigation actions |
//! | `focus` | which element has focus |
//! | `tab_order`, `spatial` | where focus goes by Tab and by direction |
//! | **Scrolling** | |
//! | `scroll` | the wheel and the scroll keys |
//! | `scrollbar` | thumbs and tracks |
//! | `glide` | smooth scrolling |
//! | **Controls** | |
//! | `field` | text fields |
//! | `select` | selects and their pickers |
//! | `slider` | ranges |
//! | `parts` | hovered and active parts of scrollbars and sliders |

mod active;
mod ancestors;
mod click;
mod clipboard;
mod dispatch;
mod event;
mod field;
mod focus;
mod glide;
mod handle;
mod hover;
mod input;
mod keyboard;
mod navigate;
mod output;
mod parts;
mod pointer;
mod scroll;
mod scrollbar;
mod select;
mod slider;
mod spatial;
mod state;
mod tab_order;
#[cfg(test)]
mod tests;

pub use clipboard::{Clipboard, MemoryClipboard};
pub use event::{Action, Event, EventInfo, EventKind, EventSource, MotionInfo};
pub(crate) use field::CARET_BLINK;
pub use field::{ImeField, InputMode};
pub(crate) use glide::Glide;
pub use glide::ScrollBehavior;
pub use input::{Button, Handled, Input, Key, KeyInput, Modifiers, Nav, nav_for_key};
pub(crate) use state::Interaction;

use dispatch::Context;
