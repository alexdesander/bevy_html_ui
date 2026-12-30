//! A UI for games, written in a strict subset of HTML and CSS.
//!
#![cfg_attr(
    feature = "plugin",
    doc = "
In a Bevy app, add [`HtmlUiPlugin`] and spawn a [`UiDocument`]:

```no_run
use bevy::prelude::*;
use bevy_html_ui::{HtmlUiPlugin, UiDocument};

App::new()
    .add_plugins((DefaultPlugins, HtmlUiPlugin::default()))
    .add_systems(Startup, |mut commands: Commands, assets: Res<AssetServer>| {
        commands.spawn(Camera2d);
        commands.spawn(UiDocument::new(assets.load(\"menu.html\")));
    })
    .run();
```

- [`UiInstance`] is the live document of the entity.
- [`UiSources`] binds a document to resources and components.
- [`UiAction`] and [`UiEvent`] are the messages that a document sends.
- [`translation`] shows texts in the language of the player.

# Without the plugin
"
)]
//! A [`Document`] works without an app and without a GPU. It turns HTML and CSS
//! into a list of things to paint:
//!
//! ```
//! use bevy_html_ui::{Document, Viewport, html};
//!
//! let source = "<!DOCTYPE html>\n<html><head></head><body><p>Hello</p></body></html>";
//! let mut document = Document::new(html::parse(source).unwrap().dom);
//! document.set_viewport(Viewport { width: 800.0, height: 600.0, scale: 1.0 });
//! assert!(document.update_styles().is_empty());
//! ```
//!
//! | Step | Start at |
//! | --- | --- |
//! | Parse | [`html::parse`], [`css::Stylesheet::parse`] |
//! | Change the tree | [`Dom`] |
//! | Bind data | [`bind`], [`Document::update_bindings`] |
//! | Style, lay out and paint | [`Document::update`], [`Document::display_list`], [`paint`] |
//! | Give input, get events and actions | [`interact`], [`Document::handle`] |
//! | Read and set form controls | [`controls`], [`Dom::value`] |
//! | Print a document as text | [`dump`] |
//!
//! Documents are untrusted input. Nothing here panics on any HTML, CSS or
//! input, and [`limits`] bounds the work of every step. Problems in a document
//! come back as [`Diagnostic`] values.

#![warn(missing_docs)]

// The modules that others use by path.
pub mod bind;
pub mod controls;
pub mod css;
pub mod dump;
pub mod html;
pub mod interact;
pub mod limits;
pub mod paint;
pub mod style;
pub mod translation;

// The modules whose public items are re-exported below.
mod diagnostic;
mod document;
mod dom;
#[cfg(feature = "fluent")]
mod fluent_bundle;
mod image;
pub(crate) mod layout;
#[cfg(feature = "plugin")]
pub(crate) mod plugin;
#[cfg(feature = "plugin")]
pub(crate) mod render;
mod revision;

#[cfg(any(test, feature = "__testing"))]
pub(crate) mod benchmarks;
#[cfg(test)]
mod docs_tests;
#[cfg(test)]
pub(crate) mod test_support;

pub use bind::{
    EvalError, EvalErrorKind, Expression, ExpressionError, Formatters, Number, OwnedValue, Scope,
    Sources, Template, Value, Write, WriteError, WriteErrorKind,
};
pub use controls::ControlKind;
pub use css::{Cursor, PointerEvents, PseudoElement, Specificity};
pub use diagnostic::{Diagnostic, Location};
pub use document::{
    BoxFragment, BoxModel, Clock, Document, FontEnv, MatchedDeclaration, MatchedRule, Parallel,
    Viewport, Work,
};
pub(crate) use dom::Dirt;
pub use dom::{Dom, DomError, ElementState, NodeId, NodeKind};
pub use image::{ImageBase, ImageId, ImageSource, ImageState, UsedImage};
pub use interact::{
    Action, Button, Clipboard, Event, EventInfo, EventKind, EventSource, Handled, ImeField, Input,
    InputMode, Key, KeyInput, MemoryClipboard, Modifiers, MotionInfo, Nav, ScrollBehavior,
    nav_for_key,
};
pub use layout::{Axis, Rect, ScrollbarHit, ScrollbarPart, SliderHit, SliderPart};
/// The text layout crate. A [`FontEnv`] holds its font and layout contexts.
pub use parley;
pub use style::{Owner, StyleDiagnostic, StyleOrigin};

#[cfg(feature = "plugin")]
pub use plugin::{
    DocumentSource, Font, Fonts, HtmlUiPlugin, HtmlUiSystems, PanelHit, SheetSource, UiAction,
    UiCapture, UiClipboard, UiClock, UiCursor, UiDebug, UiDocument, UiDocumentReady, UiEvent,
    UiFormatters, UiInject, UiInput, UiInstance, UiKeyFocus, UiNavigate, UiPanelCursor,
    UiPanelProjection, UiPointer, UiSources, UiTexture, UiTextureEncoding, UiTextures, UiWheel,
    panel_hit, panel_projection, ui_has_keyboard, ui_has_pointer,
};

// The tools for the browser tests, and the benchmarks in the browser.
#[doc(hidden)]
#[cfg(any(all(test, feature = "plugin"), feature = "__testing"))]
pub use render::testing;

// The shared test code in `tests/ui_common` names the crate as its users do.
#[cfg(any(all(test, feature = "plugin"), feature = "__testing"))]
extern crate self as bevy_html_ui;

/// The pages of the documentation with Rust code, which is compiled as
/// doctests.
#[cfg(all(doctest, feature = "plugin"))]
mod pages {
    #[doc = include_str!("../README.md")]
    struct Readme;
    #[doc = include_str!("../docs/guide/animation.md")]
    struct Animation;
    #[doc = include_str!("../docs/guide/bindings.md")]
    struct Bindings;
    #[doc = include_str!("../docs/guide/documents.md")]
    struct Documents;
    #[cfg(feature = "fluent")]
    #[doc = include_str!("../docs/guide/fonts-and-translation.md")]
    struct FontsAndTranslation;
    #[doc = include_str!("../docs/guide/headless.md")]
    struct Headless;
    #[doc = include_str!("../docs/guide/images.md")]
    struct Images;
    #[doc = include_str!("../docs/guide/input.md")]
    struct Input;
    #[doc = include_str!("../docs/guide/world-panels.md")]
    struct WorldPanels;
}
