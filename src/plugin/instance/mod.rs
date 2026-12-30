//! [`UiDocument`], which shows a document on the screen or on a world panel, and
//! its [`UiInstance`], which holds the live [`Document`].
//!
//! The systems keep every instance up to date with its files, the window and the
//! fonts. They run in [`HtmlUiSystems::Update`](super::HtmlUiSystems::Update),
//! in the order of the table in [`plugin`](super).
//!
//! | File | What it holds |
//! | --- | --- |
//! | this one | [`UiInstance`] |
//! | `document` | [`UiDocument`], and the order of documents from top to bottom |
//! | `panel` | the image of a world panel |
//! | `build` | making the tree from the HTML file, and again after a reload |
//! | `sheets` | the stylesheets of a document |
//! | `bind` | the bindings, and [`UiDocumentReady`] |
//! | `screen` | size and scale of the window |
//! | `clock` | [`UiClock`], and the time of each document |
//! | `update` | styles, layout, encoding, and asking for the next frame |
//! | `images` | the images of a document, from files and from [`UiTextures`](super::UiTextures) |
//! | `dispatch` | events that arose outside of the input |
//! | `access` | using a document together with its sources |
//! | `pool` | running parts of an update on Bevy's compute threads |

mod access;
mod bind;
mod build;
mod clock;
mod dispatch;
mod document;
mod images;
mod panel;
mod pool;
mod screen;
mod sheets;
#[cfg(test)]
mod tests;
mod update;

pub(super) use access::{log_diagnostics, with_document};
pub use bind::UiDocumentReady;
pub(super) use bind::bind;
pub(super) use build::{build_instances, release_replaced, set_translators};
pub use clock::UiClock;
pub(super) use clock::tick;
pub(super) use dispatch::dispatch;
pub use document::UiDocument;
pub(super) use document::documents_from_top;
pub(crate) use pool::Pool;
pub(super) use screen::{Screen, update_screen};
pub(super) use update::{await_files, update};

use super::{assets::DocumentSource, input::HeldMotion};
use crate::{Clock, Document, Dom, ImageSource, render::encode::Encoded, revision::next_revision};
use bevy::{
    asset::{AssetId, Handle},
    image::Image,
};
use bevy_ecs::prelude::*;
use glam::{UVec2, Vec2};
use images::{FailureKind, InstanceImage};
use panel::Panel;
use sheets::SheetFile;
use std::{
    collections::HashSet,
    ops::{Deref, DerefMut},
    path::{Path, PathBuf},
    sync::Arc,
};

/// The live document of a [`UiDocument`].
///
/// It dereferences to the [`Document`], whose tree
/// [`dom_mut`](Document::dom_mut) changes. A change made in
/// [`Update`](bevy::app::Update) shows in the same frame.
///
/// # Loading
///
/// The document is empty until the source and all its stylesheets are loaded.
///
/// A reload of the HTML file builds it again from the source, which drops the
/// changes made to it. A [`UiDocumentReady`] tells when. The old picture stays
/// until the new document can be drawn. A reload of a stylesheet keeps the tree.
///
/// # Bindings
///
/// The bindings read the [`UiSources`](super::UiSources) on the same entity. They
/// are applied when the document is built, before [`UiDocumentReady`], and in
/// every frame before its update, for the sources that changed.
///
/// # Time
///
/// Animations and transitions run on a time of the document. It starts at 0 when
/// the document is first built, and a rebuild after a reload keeps it. In each
/// frame it advances by [`Time::delta`](bevy::time::Time::delta), times the speed
/// of a [`UiClock`] on the entity.
///
/// The time also runs while the document is hidden. Its animations are then
/// sampled only when a change styles it anyway, and its motion events wait. Once
/// it is shown, it catches up in one step.
#[derive(Component)]
pub struct UiInstance {
    document: Document,
    /// Grows with each new instance. Of documents with the same order, the one
    /// with the higher serial is on top.
    serial: u64,

    // From its files.
    /// The source it was built from, and the version of the source.
    built: Option<(AssetId<DocumentSource>, u64)>,
    /// The stylesheet files that are set on the document.
    sheets: Vec<SheetFile>,
    /// The file of each sheet in the cascade, for diagnostics.
    sheet_paths: Vec<PathBuf>,
    /// Whether stylesheets were set since the last [`tick`].
    sheets_set: bool,
    /// Whether its source has bindings.
    binds: bool,
    /// Whether it was built, and its [`UiDocumentReady`] is not written yet.
    unannounced: bool,

    // Its images.
    /// The images of the document, by ascending id.
    images: Vec<InstanceImage>,
    /// The [`Document::images_revision`] at which `images` was listed.
    images_revision: Option<u64>,
    /// The failures that were logged.
    reported: HashSet<(Arc<ImageSource>, FailureKind)>,

    // Its picture.
    pub(super) state: InstanceState,
    /// What the renderer gets. `None` until the document can be drawn.
    pub(super) encoded: Option<Encoded>,
    /// The `state.revision` at which `encoded` was last made or patched.
    pub(super) encoded_version: u64,
    /// The image of a world panel.
    panel: Option<Panel>,

    /// The time that the document was last given.
    pub(super) clock: Option<Clock>,
    /// The motion events and actions that wait until it is shown.
    pub(super) held: HeldMotion,
    /// The warnings logged for it.
    #[cfg(test)]
    pub(super) logged: Vec<String>,
}

/// How far the picture of an instance is.
///
/// The render app reads it while Bevy extracts, and writes what it drew.
pub(super) struct InstanceState {
    /// Another number for each new tree, size or GPU device. What the renderer
    /// drew for another generation does not count.
    pub(super) generation: u64,
    /// A new number whenever the picture must be drawn again. 0 until the
    /// document is encoded for the first time.
    pub(super) revision: u64,
    /// The `revision` that was drawn last.
    pub(super) drawn: Option<u64>,
    /// Whether the last frame showed it.
    pub(super) shows: bool,
    /// Whether it was never drawn. It then waits for its images, and gets no
    /// input.
    pub(super) first_show: bool,
    /// The size of the picture in pixels.
    pub(super) size: UVec2,
    /// How many frames were asked for to draw `revision`.
    redraws: u8,
}

impl Default for InstanceState {
    fn default() -> Self {
        Self {
            generation: next_revision(),
            revision: 0,
            drawn: None,
            shows: false,
            first_show: true,
            size: UVec2::ZERO,
            redraws: 0,
        }
    }
}

impl Default for UiInstance {
    /// An empty instance with the next serial. Bevy makes it when a
    /// [`UiDocument`] is spawned, as a required component.
    fn default() -> Self {
        Self::with_serial(next_revision())
    }
}

impl UiInstance {
    /// The file of a matching rule from
    /// [`StyleOrigin::Sheet`](crate::StyleOrigin::Sheet). For a rule from a
    /// `<style>` this is the HTML file. An unknown index has no path.
    pub fn sheet_path(&self, index: usize) -> Option<&Path> {
        self.sheet_paths.get(index).map(PathBuf::as_path)
    }

    /// The current layout size in CSS px.
    pub fn viewport_size(&self) -> Vec2 {
        let viewport = self.viewport();
        Vec2::new(viewport.width, viewport.height)
    }

    /// The image of a world panel, or `None` for a screen document.
    ///
    /// It exists from the spawn on, and is transparent until the panel is first
    /// drawn. It is another image after a change of size or scale, so update the
    /// material then.
    ///
    /// Its colors are sRGB, premultiplied in linear light, with all mip levels.
    pub fn panel_texture(&self) -> Option<Handle<Image>> {
        self.panel.as_ref().map(|panel| panel.handle.clone())
    }

    /// The id of the panel's image, and its size in texels.
    pub(super) fn panel_image(&self) -> Option<(AssetId<Image>, UVec2)> {
        self.panel
            .as_ref()
            .map(|panel| (panel.handle.id(), panel.size))
    }

    /// Has it encoded and drawn again as a whole, for a new device.
    pub(super) fn invalidate(&mut self) {
        self.encoded = None;
        self.state = InstanceState {
            // One that was shown does not wait for images again.
            first_show: self.state.first_show,
            ..Default::default()
        };
    }

    /// An instance with nothing in it.
    fn with_serial(serial: u64) -> Self {
        Self {
            document: Document::new(Dom::new()),
            serial,
            built: None,
            sheets: Vec::new(),
            sheet_paths: Vec::new(),
            sheets_set: false,
            binds: false,
            unannounced: false,
            images: Vec::new(),
            images_revision: None,
            reported: HashSet::new(),
            state: InstanceState::default(),
            encoded: None,
            encoded_version: 0,
            panel: None,
            clock: None,
            held: HeldMotion::default(),
            #[cfg(test)]
            logged: Vec::new(),
        }
    }
}

impl Deref for UiInstance {
    type Target = Document;

    fn deref(&self) -> &Document {
        &self.document
    }
}

impl DerefMut for UiInstance {
    fn deref_mut(&mut self) -> &mut Document {
        &mut self.document
    }
}
