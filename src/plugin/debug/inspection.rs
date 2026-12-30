//! The system that keeps the overlay on the element under the pointer.

use super::{
    LOG_TARGET, Overlay, UiDebug,
    card::{Card, Rules},
    dimensions::dimensions,
};
use crate::{
    Fonts, NodeId, Viewport, Work, dump,
    plugin::{UiDocument, UiInstance, UiPointer, input::window_pointer, instance::Screen},
};
use bevy_ecs::prelude::*;
use tracing::warn;

/// What the overlay shows.
#[derive(Default)]
pub(in crate::plugin) struct Inspection {
    /// The document of the overlay.
    overlay: Option<Entity>,
    /// The document whose element is highlighted.
    highlighted: Option<Entity>,
    /// Whether the warning about missing fonts was logged.
    warned: bool,
    card: Option<Card>,
    /// What the texts and `card` were made of.
    inspected: Option<Inspected>,
}

/// An inspected element, with what tells whether its texts are up to date.
#[derive(PartialEq)]
struct Inspected {
    entity: Entity,
    node: NodeId,
    /// What the document had done.
    work: Work,
    viewport: Viewport,
}

/// The texts about an element.
struct Texts {
    name: String,
    boxes: String,
    rules: Rules,
}

/// Highlights the element under the window pointer and describes it on the
/// overlay. Removes both when the overlay was switched off.
pub(in crate::plugin) fn inspect(world: &mut World, mut state: Local<Inspection>) {
    let enabled = world.resource::<UiDebug>().enabled;
    if !enabled && state.overlay.is_none() {
        return;
    }
    let hit = if enabled { hovered(world) } else { None };
    state.drop_old_highlight(world, hit.map(|(entity, _)| entity));
    // The game may have despawned all its screen documents.
    state.overlay = state
        .overlay
        .filter(|&entity| world.get::<UiDocument>(entity).is_some());
    if !enabled {
        state.remove(world);
        return;
    }
    state.warn_without_fonts(world);
    let Some(overlay) = state.find_overlay(world) else {
        return;
    };
    let mut document = world.get_mut::<UiDocument>(overlay).unwrap();
    if document.visible != hit.is_some() {
        document.visible = hit.is_some();
    }
    if let Some((entity, node)) = hit {
        let texts = state.examine(world, entity, node);
        state.show(world, overlay, texts);
    }
}

/// The element under the window pointer, and the entity of its document.
fn hovered(world: &World) -> Option<(Entity, NodeId)> {
    let (entity, point) = window_pointer(world)?;
    let document = world.get::<UiInstance>(entity)?;
    Some((entity, document.hit_test(point.x, point.y)?))
}

impl Inspection {
    /// Takes the highlight from the document that has it, unless that is
    /// `hovered`, which gets the highlight next.
    fn drop_old_highlight(&mut self, world: &mut World, hovered: Option<Entity>) {
        if let Some(old) = self.highlighted
            && hovered != Some(old)
            && let Some(mut document) = world.get_mut::<UiInstance>(old)
        {
            document.bypass_change_detection().set_debug_highlight(None);
        }
        self.highlighted = hovered;
    }

    /// Despawns the overlay.
    fn remove(&mut self, world: &mut World) {
        self.card = None;
        self.inspected = None;
        if let Some(entity) = self.overlay.take() {
            world.despawn(entity);
        }
    }

    fn warn_without_fonts(&mut self, world: &World) {
        if !self.warned && world.resource::<Fonts>().is_empty() {
            warn!(target: LOG_TARGET, "UI debug overlay needs a loaded font to show text");
            self.warned = true;
        }
    }

    /// The document of the overlay. It can be a new one.
    fn find_overlay(&mut self, world: &mut World) -> Option<Entity> {
        if self.overlay.is_none() {
            // A new overlay has no texts yet.
            self.inspected = None;
            self.overlay = world
                .query_filtered::<Entity, (With<Overlay>, With<UiDocument>)>()
                .single(world)
                .ok();
        }
        self.overlay
    }

    /// Highlights `node` in the document on `entity`.
    ///
    /// Returns the texts about it, or `None` if those on the overlay are up to
    /// date.
    fn examine(&mut self, world: &mut World, entity: Entity, node: NodeId) -> Option<Texts> {
        let mut instance = world.get_mut::<UiInstance>(entity).unwrap();
        let document = instance.bypass_change_detection();
        document.set_debug_highlight(Some((node, None)));
        let inspected = Inspected {
            entity,
            node,
            work: *document.work(),
            viewport: document.viewport(),
        };
        let stale = document.dom().is_dirty()
            || self.inspected.as_ref() != Some(&inspected)
            || self.card.is_none();
        self.inspected = Some(inspected);
        stale.then(|| Texts {
            name: dump::element_with_classes(document.dom(), node),
            boxes: dimensions(document, node),
            rules: Rules::of(document, node),
        })
    }

    /// Puts `texts` on the overlay, if there are new ones, and moves it to the
    /// corner that is away from the pointer.
    fn show(&mut self, world: &mut World, overlay: Entity, texts: Option<Texts>) {
        // The pointer of the window counts, also over a panel: a point on a panel
        // says nothing about the place on the screen.
        let screen = world.resource::<Screen>();
        let size = screen.size.as_vec2();
        let scale = screen.scale.max(f32::EPSILON);
        let viewport = Viewport {
            width: size.x / scale,
            height: size.y / scale,
            scale,
        };
        let fonts = world.resource::<Fonts>().generation();
        let position = world.resource::<UiPointer>().position.unwrap_or_default() * scale;

        let mut instance = world.get_mut::<UiInstance>(overlay).unwrap();
        let dom = instance.bypass_change_detection().dom_mut();
        let panel = dom.element_by_id("panel").unwrap();
        dom.toggle_class(panel, "right", position.x < size.x * 0.5)
            .unwrap();
        dom.toggle_class(panel, "bottom", position.y < size.y * 0.5)
            .unwrap();
        let rules = texts.map(|texts| {
            for (id, text) in [("name", texts.name), ("boxes", texts.boxes)] {
                dom.set_text_content(dom.element_by_id(id).unwrap(), &text)
                    .unwrap();
            }
            texts.rules
        });

        let last = self.card.take();
        let up_to_date = !dom.is_dirty()
            && last.as_ref().is_some_and(|last| {
                (last.viewport, last.fonts) == (viewport, fonts)
                    && rules.as_ref().is_none_or(|rules| last.rules == *rules)
            });
        let card = Card {
            rules: rules
                .or(last.map(|last| last.rules))
                .expect("rules are matched while there is no card"),
            viewport,
            fonts,
        };
        if !up_to_date {
            card.show(world, overlay);
        }
        self.card = Some(card);
    }
}
