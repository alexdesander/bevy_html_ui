//! [`UiDocument`], the component that shows a document.

use super::{UiInstance, panel::Panel};
use crate::plugin::{DocumentSource, debug::Overlay};
use bevy::{
    asset::{Assets, Handle},
    image::Image,
};
use bevy_ecs::{lifecycle::HookContext, prelude::*, world::DeferredWorld};
use glam::UVec2;
use std::cmp::Reverse;

/// Shows a document on the screen or on a world panel. Spawn it with the
/// [`Handle`] of a [`DocumentSource`].
///
/// Once the HTML file and all its stylesheets are loaded, its [`UiInstance`]
/// holds the live document, which the game reads and changes. It is drawn once
/// the images that its elements use are loaded or failed. An image that comes
/// into use later appears when it is loaded.
///
/// The layout uses the size of the panel or window in pixels, divided by the
/// scale, and follows a new size in the same frame. The picture is drawn again
/// only when what it shows changed.
#[derive(Component, Clone, Debug)]
#[require(UiInstance)]
#[component(on_insert = attach_panel, on_remove = detach_panel)]
pub struct UiDocument {
    /// The document it shows.
    pub source: Handle<DocumentSource>,
    /// The size of a world panel in texels, or `None` for a screen document.
    ///
    /// Each side is clamped to 1 through
    /// [`MAX_PANEL_SIZE`](crate::limits::MAX_PANEL_SIZE) and the limit of the GPU.
    pub size: Option<UVec2>,
    /// Its place among the screen documents: a higher order is on top. Panels
    /// ignore it.
    ///
    /// Of documents with the same order, the one that was spawned later is on
    /// top.
    pub order: i32,
    /// How many pixels make one CSS px.
    ///
    /// `None` follows the scale factor of the window, or is 1 for panels and
    /// without a window. A value that is not a finite number above zero counts as
    /// `None`. Other values are clamped to 1/16 through 16.
    pub scale: Option<f32>,
    /// Whether it is drawn. A hidden document is still kept up to date.
    pub visible: bool,
}

impl UiDocument {
    /// A screen document of `source`, of order 0, at the window's scale, shown.
    pub fn new(source: Handle<DocumentSource>) -> Self {
        Self {
            source,
            size: None,
            order: 0,
            scale: None,
            visible: true,
        }
    }

    /// A world panel at one texel per CSS px.
    pub fn panel(source: Handle<DocumentSource>, size: UVec2) -> Self {
        Self {
            size: Some(size),
            ..Self::new(source)
        }
    }

    /// Whether it is a world panel rather than a screen document.
    pub fn is_panel(&self) -> bool {
        self.size.is_some()
    }

    /// The pixels per CSS px, if the window has the scale factor `window`.
    pub(in crate::plugin) fn scale_factor(&self, window: f32) -> f32 {
        document_scale(self.scale, if self.is_panel() { 1.0 } else { window })
    }
}

/// `scale` clamped to its limits, or `default` if it is not a finite number above
/// zero.
pub(super) fn document_scale(scale: Option<f32>, default: f32) -> f32 {
    scale
        .filter(|scale| scale.is_finite() && *scale > 0.0)
        .map_or(default, |scale| scale.clamp(1.0 / 16.0, 16.0))
}

/// Gives a panel its image, so that the game can use it right after the spawn.
fn attach_panel(mut world: DeferredWorld, context: HookContext) {
    let is_panel = world.get::<UiDocument>(context.entity).unwrap().is_panel();
    let instance = world.get::<UiInstance>(context.entity).unwrap();
    if is_panel == instance.panel.is_some() {
        return;
    }
    let images = world.get_resource::<Assets<Image>>().filter(|_| is_panel);
    let panel = images.map(Panel::new);
    world.get_mut::<UiInstance>(context.entity).unwrap().panel = panel;
}

/// Drops the image of a panel, because the [`UiInstance`] can stay on the entity.
fn detach_panel(mut world: DeferredWorld, context: HookContext) {
    if let Some(mut instance) = world.get_mut::<UiInstance>(context.entity) {
        instance.panel = None;
    }
}

/// The visible documents from the top to the bottom: the debug overlay, then the
/// others by their order. Panels count as order 0.
pub(in crate::plugin) fn documents_from_top(world: &mut World) -> Vec<Entity> {
    let mut documents: Vec<_> = world
        .query::<(Entity, &UiDocument, &UiInstance)>()
        .iter(world)
        .filter(|(_, document, _)| document.visible)
        .map(|(entity, document, instance)| {
            let is_overlay = world.get::<Overlay>(entity).is_some();
            let order = if document.is_panel() {
                0
            } else {
                document.order
            };
            (Reverse((is_overlay, order, instance.serial)), entity)
        })
        .collect();
    documents.sort_unstable();
    documents.into_iter().map(|(_, entity)| entity).collect()
}
