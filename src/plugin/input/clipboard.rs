//! The clipboard that text fields use.

use crate::{Clipboard, MemoryClipboard};
use bevy::clipboard::Clipboard as BevyClipboard;
use bevy_ecs::prelude::*;
use std::sync::{Mutex, PoisonError};

/// The clipboard for text fields.
///
/// By default this is the clipboard of Bevy, or one in memory if the app has no
/// window. To use your own, insert this resource before the first input.
#[derive(Resource, Default)]
pub struct UiClipboard(Option<Mutex<Box<dyn Clipboard + Send>>>);

impl UiClipboard {
    /// Use this clipboard for copy, cut and paste.
    pub fn new(clipboard: impl Clipboard + Send + 'static) -> Self {
        Self(Some(Mutex::new(Box::new(clipboard))))
    }
}

impl Clipboard for BevyClipboard {
    fn read_text(&mut self) -> Option<String> {
        #[cfg(target_arch = "wasm32")]
        if !available() {
            return None;
        }
        self.fetch_text().poll_result()?.ok()
    }

    fn write_text(&mut self, text: &str) {
        #[cfg(target_arch = "wasm32")]
        if !available() {
            return;
        }
        if let Err(error) = self.set_text(text) {
            tracing::warn!("Could not copy text: {error}");
        }
    }
}

/// Whether the browser has a clipboard. It has none on a page without HTTPS, and
/// Bevy does not check this.
#[cfg(target_arch = "wasm32")]
fn available() -> bool {
    web_sys::window().is_some_and(|w| !w.navigator().clipboard().is_undefined())
}

/// Calls `work` with the clipboard to use.
pub(super) fn with(world: &mut World, work: impl FnOnce(&mut World, &mut dyn Clipboard)) {
    world.resource_scope(|world, mut clipboard: Mut<UiClipboard>| {
        if clipboard.0.is_none() && !has_window(world) {
            *clipboard = UiClipboard::new(MemoryClipboard::default());
        }
        if let Some(custom) = &mut clipboard.0 {
            let custom = custom.get_mut().unwrap_or_else(PoisonError::into_inner);
            work(world, &mut **custom);
        } else {
            world.resource_scope(|world, mut system: Mut<BevyClipboard>| work(world, &mut *system));
        }
    })
}

fn has_window(world: &mut World) -> bool {
    world
        .query::<&bevy::window::PrimaryWindow>()
        .iter(world)
        .next()
        .is_some()
}
