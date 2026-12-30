//! The update of a document in each frame: styles, layout, and what the renderer
//! gets.

use super::{Screen, UiClock, UiDocument, UiInstance, images::ImageStores, panel::Panel};
use crate::{
    FontEnv, Fonts, StyleOrigin, Viewport,
    limits::MAX_PANEL_SIZE,
    plugin::{
        HtmlUiPlugin,
        assets::{DocumentSource, located},
    },
    render::{
        encode::{encode, patch},
        text::GlyphCache,
    },
    revision::next_revision,
};
use bevy::{
    asset::{AssetServer, Assets},
    image::Image,
    time::{Time, Virtual},
    window::RequestRedraw,
};
use bevy_ecs::{prelude::*, system::SystemParam};
use bevy_render::renderer::RenderDevice;
use glam::UVec2;
use tracing::warn;

/// How many frames are requested to draw a changed picture.
///
/// The render app reports a draw one frame later. The limit lets the app sleep
/// if it cannot draw at all.
const MAX_REDRAWS: u8 = 2;

/// What documents are drawn into.
#[derive(SystemParam)]
pub(in crate::plugin) struct Targets<'w> {
    screen: Res<'w, Screen>,
    device: Res<'w, RenderDevice>,
    /// The images of the panels.
    images: Res<'w, Assets<Image>>,
}

/// What is needed to lay out and draw text.
#[derive(SystemParam)]
pub(in crate::plugin) struct TextTools<'w, 's> {
    fonts: ResMut<'w, Fonts>,
    layout: Local<'s, parley::LayoutContext<u32>>,
    glyphs: ResMut<'w, GlyphCache>,
    settings: Res<'w, HtmlUiPlugin>,
}

/// Updates every document and requests another frame where one is needed.
pub(in crate::plugin) fn update(
    sources: Res<Assets<DocumentSource>>,
    images: ImageStores,
    targets: Targets,
    mut text: TextTools,
    time: Res<Time<Virtual>>,
    mut instances: Query<(&UiDocument, Option<&UiClock>, &mut UiInstance)>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let time_runs = time.effective_speed_f64() > 0.0;
    for (document, clock, mut instance) in &mut instances {
        let instance = instance.bypass_change_detection();
        let scale = document.scale_factor(targets.screen.scale);
        let size = targets.size(document, instance, scale);
        if instance.built.is_none() {
            continue;
        }
        let Some(source) = sources.get(&document.source) else {
            continue;
        };
        instance.fit(size, scale);
        instance.update_document(source, &images, &mut text);
        // This is asked in every frame, because changes until then can bring more
        // images. After the first encoding it goes on in any case: the extraction
        // of this frame may find that the document was drawn, and then what is
        // encoded here is shown.
        if instance.waiting_for_images() && instance.state.revision == 0 {
            continue;
        }
        instance.encode_changes(&mut text);
        let animates = time_runs && clock.is_none_or(UiClock::runs);
        if document.visible && instance.wants_frame(animates) {
            redraw.write(RequestRedraw);
        }
    }
}

impl Targets<'_> {
    /// The size of `document` in pixels. A panel also gets an image of this size.
    fn size(&self, document: &UiDocument, instance: &mut UiInstance, scale: f32) -> UVec2 {
        let Some(requested) = document.size else {
            instance.panel = None;
            return self.screen.size;
        };
        let limit = MAX_PANEL_SIZE.min(self.device.limits().max_texture_dimension_2d);
        let size = requested.clamp(UVec2::ONE, UVec2::splat(limit));
        let panel = instance
            .panel
            .get_or_insert_with(|| Panel::new(&self.images));
        let clamped = size != requested;
        if clamped && !panel.clamped {
            let message = format!("panel size {requested} clamped to {size}");
            warn!("{message}");
            #[cfg(test)]
            instance.logged.push(message);
        }
        panel.clamped = clamped;
        panel.resize(size, scale, document.visible, &self.images);
        size
    }
}

impl UiInstance {
    /// Gives the document the viewport of a picture of `size` pixels.
    fn fit(&mut self, size: UVec2, scale: f32) {
        if self.state.size != size {
            self.state.size = size;
            self.state.generation = next_revision();
            self.state.drawn = None;
            self.state.shows = false;
            self.state.redraws = 0;
        }
        let old = self.document.viewport();
        self.document.set_viewport(Viewport {
            width: size.x as f32 / scale,
            height: size.y as f32 / scale,
            scale,
        });
        // A new viewport can change the styles of a hidden document, whose time
        // waits. The transitions of this change must start on time.
        if self.document.viewport() != old
            && let Some(clock) = self.clock
        {
            self.document.set_clock(clock);
        }
    }

    /// Updates styles, images, layout and display list, and logs what is wrong
    /// with the styles.
    fn update_document(
        &mut self,
        source: &DocumentSource,
        images: &ImageStores,
        text: &mut TextTools,
    ) {
        // The styles say which images there are, and the layout needs their sizes.
        let mut diagnostics = self.document.update_styles();
        self.update_images(&source.path, images);
        let generation = text.fonts.generation();
        let (fonts, _, default_family, languages) = text.fonts.parts();
        diagnostics.extend(self.document.update(&mut FontEnv {
            fonts,
            default_family,
            languages,
            layout: &mut text.layout,
            generation,
        }));
        for diagnostic in diagnostics {
            let path = match diagnostic.origin {
                StyleOrigin::Sheet(index) => self.sheet_path(index),
                _ => None,
            };
            let path = path.unwrap_or(&source.path);
            warn!("{}", located(path, &diagnostic.diagnostic));
        }
    }

    /// Brings `encoded` up to date with the display list.
    fn encode_changes(&mut self, text: &mut TextTools) {
        // A list for another size has another revision too.
        let revision = self.document.display_list().revision;
        if self
            .encoded
            .as_ref()
            .is_some_and(|encoded| encoded.revision == revision)
        {
            return;
        }
        let hinting = text.settings.hinting && text.settings.pixel_snap;
        let glyphs = &mut *text.glyphs;
        let patched = self
            .encoded
            .as_mut()
            .is_some_and(|encoded| patch(encoded, &self.document, glyphs, hinting, &Some));
        if !patched {
            self.encoded = Some(encode(&self.document, glyphs, hinting, &Some));
        }
        self.state.revision = next_revision();
        self.encoded_version = self.state.revision;
        self.state.redraws = 0;
        self.note_shown_textures();
    }

    /// Whether the app must run another frame for this document, also when it
    /// sleeps between events. `animates` says whether the document's time
    /// advances.
    fn wants_frame(&mut self, animates: bool) -> bool {
        let state = &mut self.state;
        let undrawn = state.drawn != Some(state.revision) && state.redraws < MAX_REDRAWS;
        if undrawn {
            state.redraws += 1;
        }
        // For the blinking caret, which a window without focus does not show. In a
        // browser a timer wakes the app for it.
        let caret = !cfg!(target_arch = "wasm32")
            && self.caret_field().is_some()
            && !self.interaction().window_blurred;
        undrawn || self.needs_frame(animates) || caret
    }
}

/// Keeps the app awake while a visible document loads files. Bevy does not wake
/// an app that sleeps between events when a file arrives.
pub(in crate::plugin) fn await_files(
    server: Res<AssetServer>,
    sources: Res<Assets<DocumentSource>>,
    instances: Query<(&UiDocument, &UiInstance)>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let loading = instances.iter().any(|(document, instance)| {
        let source = document.source.id();
        document.visible
            && (server.recursive_dependency_load_state(source).is_loading()
                // A failed sheet hides that others still load.
                || (instance.built.is_none() && sources.contains(source))
                || instance.images.iter().any(|image| image.loading))
    });
    if loading {
        redraw.write(RequestRedraw);
    }
}
