//! The plugin: documents in a Bevy app, from their files to the window.
//!
//! | Module | What it holds |
//! | --- | --- |
//! | `assets` | loading HTML files, stylesheets, fonts and images |
//! | `fonts` | [`Fonts`]: the fonts that text is set in |
//! | `sources` | [`UiSources`] and [`UiFormatters`]: what bindings read and write |
//! | `textures` | [`UiTextures`]: the game's images in documents |
//! | `instance` | [`UiDocument`] and [`UiInstance`]: a live document, and its update |
//! | `panel` | rays against world panels |
//! | `input` | from the window's messages to documents, and back to events |
//! | `web` | text input in a browser |
//! | `debug` | [`UiDebug`]: the overlay for the element under the pointer |
//! | `render_app` | drawing documents and blending them over the cameras' output |
//!
//! # A frame
//!
//! The systems run in this order. Those in *italics* run only under a condition.
//!
//! | Schedule | System | File | What it does |
//! | --- | --- | --- | --- |
//! | `PreUpdate` | `set_translators` | `instance/build` | gives documents another translator |
//! | | `collect` | `input/queue` | queues the input of the window |
//! | | [`HtmlUiSystems::Inject`] | the game | says what is under the pointer |
//! | | *`input`*, in [`HtmlUiSystems::Input`] | `input/run` | hands the input to the documents |
//! | | *`hits`* | `input/picking` | reports the documents to Bevy's picking |
//! | `Update` | | the game | reads events, changes documents |
//! | `PostUpdate` | `maintain` | `input/text_input/window` | keeps the input method on |
//! | `Last`, in [`HtmlUiSystems::Update`] | *`spawn`* | `debug` | creates the overlay |
//! | | *`register_fonts`* | `assets/font` | hands loaded fonts to [`Fonts`] |
//! | | `track` | `textures` | finds changed textures of the game |
//! | | `release_replaced` | `instance/build` | ends the input to documents that are rebuilt |
//! | | `build_instances` | `instance/build` | builds documents from their files |
//! | | `bind` | `instance/bind` | applies bindings, announces new documents |
//! | | `update_screen` | `instance/screen` | reads size and scale of the window |
//! | | `tick` | `instance/clock` | advances the time of each document |
//! | | *`inspect`* | `debug/inspection` | updates the overlay |
//! | | `update` | `instance/update` | styles, layout, display list, encoding |
//! | | `await_files` | `instance/update` | keeps the app awake while files load |
//! | | `dispatch` | `instance/dispatch` | sends the events of the update |
//! | `Last`, after it | *`follow_update`* | `input/follow_update` | looks again at what is under the pointer |
//! | | `apply_cursor` | `input/cursor` | sets the cursor of the window |
//! | | `update`, `apply` | `input/text_input` | moves the input method to the caret |
//! | | `sync` | `web/sync` | moves the browser's hidden text field |
//!
//! `spawn` may run at any time before `build_instances`. `set_translators` and
//! `collect` have no order between them. Then the render app takes over, with the
//! systems listed in `render_app`.

pub(crate) mod assets;
mod debug;
pub(crate) mod fonts;
pub(crate) mod input;
pub(crate) mod instance;
mod panel;
pub(crate) mod render_app;
mod sources;
pub(crate) mod textures;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use assets::{DocumentSource, Font, SheetSource};
pub use debug::UiDebug;
pub use fonts::Fonts;
pub use input::{
    UiAction, UiCapture, UiClipboard, UiCursor, UiEvent, UiInject, UiInput, UiKeyFocus, UiNavigate,
    UiPanelCursor, UiPointer, UiWheel, ui_has_keyboard, ui_has_pointer,
};
pub use instance::{UiClock, UiDocument, UiDocumentReady, UiInstance};
pub use panel::{PanelHit, UiPanelProjection, panel_hit, panel_projection};
pub use sources::{UiFormatters, UiSources};
pub use textures::{UiTexture, UiTextureEncoding, UiTextures};

use crate::{render::text::GlyphCache, translation::TranslationSystems};
use bevy::{
    app::{App, Last, Plugin, PreUpdate},
    asset::{AssetApp, AssetServer},
    window::RequestRedraw,
};
use bevy_ecs::prelude::*;
use bevy_render::RenderApp;

/// Loads, updates and draws HTML documents on the screen and on world panels.
/// Add it after Bevy's default plugins.
#[derive(Resource, Clone, Copy, Debug)]
pub struct HtmlUiPlugin {
    /// Let Tab, Shift+Tab, the arrows, Enter, Space and Escape navigate the
    /// document with key focus. Without it only [`UiNavigate`] and
    /// [`UiInput::Navigate`] do.
    pub keyboard_navigation: bool,
    /// Glide when the user scrolls. Scrolls from Rust follow their
    /// [`ScrollBehavior`](crate::ScrollBehavior) in any case.
    pub smooth_scrolling: bool,
    /// Let F12 toggle [`UiDebug`], and let Shift+F12 log the inspected element.
    /// On by default in debug builds.
    pub debug_overlay: bool,
    /// Hint the outlines of small text. This needs `pixel_snap` too.
    pub hinting: bool,
    /// Allow hinting. Baselines are on whole pixels in any case.
    pub pixel_snap: bool,
}

impl Default for HtmlUiPlugin {
    fn default() -> Self {
        Self {
            keyboard_navigation: true,
            smooth_scrolling: true,
            debug_overlay: cfg!(debug_assertions),
            hinting: true,
            pixel_snap: true,
        }
    }
}

/// Ordering points in the main app.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HtmlUiSystems {
    /// In `PreUpdate`, before `Input`: the game sets [`UiPanelCursor`] here.
    Inject,
    /// In `PreUpdate`: documents get their input.
    Input,
    /// In `Last`, after the game's updates and the propagation of transforms:
    /// documents are updated.
    Update,
}

impl Plugin for HtmlUiPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<AssetServer>() || app.get_sub_app(RenderApp).is_none() {
            tracing::warn!("HtmlUiPlugin needs AssetPlugin and RenderPlugin added before it");
            return;
        }
        assets::register(app);
        app.insert_resource(*self)
            .init_resource::<textures::UiTextures>()
            .init_resource::<Fonts>()
            .init_resource::<GlyphCache>()
            .add_message::<UiDocumentReady>()
            .add_message::<RequestRedraw>()
            .add_systems(
                PreUpdate,
                instance::set_translators
                    .after(TranslationSystems::Apply)
                    .before(HtmlUiSystems::Input),
            )
            .add_systems(
                Last,
                (
                    assets::register_fonts.run_if(assets::fonts_pending),
                    textures::track,
                    instance::release_replaced,
                    instance::build_instances,
                    instance::bind,
                    instance::update_screen,
                    instance::tick,
                    instance::update,
                    instance::await_files,
                    instance::dispatch,
                )
                    .chain()
                    .in_set(HtmlUiSystems::Update),
            );
        input::add_input(app);
        #[cfg(target_arch = "wasm32")]
        web::install(app);
        debug::add_debug(app);
        render_app::install(app.sub_app_mut(RenderApp));
    }

    /// Adds the loader of images, which needs the limits of the GPU.
    fn finish(&self, app: &mut App) {
        if app.world().contains_resource::<HtmlUiPlugin>()
            && let Some(device) = app
                .world()
                .get_resource::<bevy_render::renderer::RenderDevice>()
        {
            app.register_asset_loader(assets::ImageLoader(
                device.limits().max_texture_dimension_2d,
            ));
        }
    }
}
