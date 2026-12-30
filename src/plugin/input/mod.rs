//! Input: from the messages of the window and the game to the documents, and
//! back to messages with events and actions.
//!
//! # From a message to a document
//!
//! 1. `collect` turns the messages of the window into [`Step`]s, in the order in
//!    which they arrived. In a browser, `web` adds more.
//! 2. In [`HtmlUiSystems::Inject`] the game says which panel is under the
//!    pointer, with [`UiPanelCursor`].
//! 3. `input` runs the steps. A [`Router`] finds the document that gets each step
//!    of the pointer. Keys go to the document with key focus. Then come the
//!    [`UiNavigate`] and [`UiInject`] messages of the game.
//! 4. `take_queues` writes what the documents sent as [`UiEvent`]s and
//!    [`UiAction`]s.
//!
//! After [`HtmlUiSystems::Update`], `follow_update` looks again at what is
//! under a still pointer, because the documents may have changed there.
//!
//! # Who has the pointer
//!
//! The *owner* is the document under the pointer. The topmost screen document
//! that has something there comes first, then the panel that the game declared. A
//! press *holds* the pointer: until all buttons are released, every step goes to
//! the same document, or to none if the press was outside of all documents.
//!
//! # Files
//!
//! | File | What it holds |
//! | --- | --- |
//! | **What the game uses** | |
//! | `messages` | the messages in both directions |
//! | `capture` | [`UiCapture`]: whether the UI has the pointer and the keyboard |
//! | `focus` | [`UiKeyFocus`]: which document gets keys |
//! | `cursor` | [`UiCursor`]: the cursor icon of the window |
//! | `clipboard` | [`UiClipboard`] |
//! | `pointer` | [`UiPointer`], [`UiPanelCursor`], steps of a pointer, click counts |
//! | **The way of a step** | |
//! | `queue` | the steps, and `collect` |
//! | `conditions` | whether there is anything to do in a frame |
//! | `run` | the `input` system: what it does before and after the steps |
//! | `steps` | what each step does |
//! | `router` | which document gets a step of the pointer |
//! | `touch` | fingers: taps and panning |
//! | `keyboard` | held modifiers, translation of keys |
//! | `inject` | input from the game to one document |
//! | `output` | the events and actions of the documents |
//! | **Around it** | |
//! | `state` | what is remembered between frames |
//! | `shown` | the documents that can get input |
//! | `follow_update` | what changes without input |
//! | `release` | ending the input to a document that is rebuilt |
//! | `text_input` | input methods, and the text field that gets their text |
//! | `picking` | hits for Bevy's picking |

mod capture;
mod clipboard;
mod conditions;
mod cursor;
mod focus;
mod follow_update;
mod inject;
mod keyboard;
mod messages;
mod output;
#[cfg(feature = "picking")]
mod picking;
mod pointer;
mod queue;
mod release;
mod router;
mod run;
mod shown;
mod state;
mod steps;
pub(super) mod text_input;
mod touch;

pub use capture::{UiCapture, ui_has_keyboard, ui_has_pointer};
pub use clipboard::UiClipboard;
pub use cursor::UiCursor;
#[cfg(test)]
pub(super) use cursor::cursor_icon;
pub use focus::UiKeyFocus;
pub use messages::{UiAction, UiEvent, UiInject, UiInput, UiNavigate, UiWheel};
pub(super) use output::{HeldMotion, take_queues};
pub(super) use pointer::Spot;
pub use pointer::{UiPanelCursor, UiPointer};
pub(super) use queue::{InputQueue, Step};
pub(super) use release::release;
pub(super) use router::window_pointer;
pub(super) use state::State;
pub(super) use text_input::{TextMessage, TextTarget};

use super::{HtmlUiSystems, UiFormatters, instance::Screen};
use crate::translation::TranslationSystems;
use bevy::{
    app::{App, Last, PostUpdate, PreUpdate},
    window::{CursorSystems, WindowEvent},
};
use bevy_ecs::prelude::*;
use router::Router;

/// The target of the log messages, whichever file they come from.
const LOG_TARGET: &str = module_path!();

pub(super) fn add_input(app: &mut App) {
    app.add_message::<WindowEvent>()
        .add_message::<UiEvent>()
        .add_message::<UiAction>()
        .add_message::<UiNavigate>()
        .add_message::<UiInject>()
        .init_resource::<UiPanelCursor>()
        .init_resource::<UiCapture>()
        .init_resource::<UiKeyFocus>()
        .init_resource::<UiCursor>()
        .init_resource::<UiPointer>()
        .init_resource::<UiFormatters>()
        .init_resource::<State>()
        .init_resource::<text_input::Settings>()
        .init_resource::<InputQueue>()
        .init_resource::<Screen>()
        .init_resource::<UiClipboard>()
        .init_resource::<bevy::clipboard::Clipboard>()
        .configure_sets(
            PreUpdate,
            (HtmlUiSystems::Inject, HtmlUiSystems::Input)
                .chain()
                .after(TranslationSystems::Apply),
        )
        .add_systems(PreUpdate, queue::collect.before(HtmlUiSystems::Inject))
        .add_systems(
            PreUpdate,
            run::input.in_set(HtmlUiSystems::Input).run_if(
                conditions::documents_changed
                    .or_eager(conditions::input_pending)
                    .or_eager(on_message::<UiInject>)
                    .or_eager(on_message::<UiNavigate>),
            ),
        )
        .add_systems(PostUpdate, text_input::maintain)
        .add_systems(
            Last,
            (
                follow_update::follow_update.run_if(conditions::documents_changed),
                cursor::apply_cursor.before(CursorSystems::Update),
                text_input::update,
                text_input::apply,
            )
                .chain()
                .after(HtmlUiSystems::Update),
        );
    #[cfg(feature = "picking")]
    picking::install(app);
}
