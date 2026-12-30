//! The debug overlay: it highlights the element under the window pointer, also
//! on a world panel, and describes it on a card.
//!
//! The overlay is a screen document of its own, from `overlay.html` and
//! `overlay.css`.
//!
//! | File | What it holds |
//! | --- | --- |
//! | this one | [`UiDebug`], the shortcuts, creating the overlay |
//! | `inspection` | the system that finds the element and updates the overlay |
//! | `card` | the list of matching rules, as many as fit |
//! | `dimensions` | the text about the box model |

mod card;
mod dimensions;
mod inspection;

pub(super) use inspection::inspect;

use super::{DocumentSource, HtmlUiSystems, UiDocument, UiInstance, input::Spot, instance};
use crate::{NodeId, dump};
use bevy::{
    app::{App, Last},
    asset::Assets,
};
use bevy_ecs::prelude::*;
use tracing::info;

/// The target of the log messages, whichever file they come from.
const LOG_TARGET: &str = module_path!();

/// The UI's debug overlay.
///
/// The game can switch it even when the keyboard shortcuts of
/// [`HtmlUiPlugin::debug_overlay`](super::HtmlUiPlugin::debug_overlay) are
/// off.
#[derive(Resource, Default)]
pub struct UiDebug {
    /// Highlight the element under the window pointer and show its box model and
    /// matching rules. Off by default.
    pub enabled: bool,
}

/// Marks the document of the overlay. It gets no input, and it is on top of all
/// others.
#[derive(Component)]
pub(super) struct Overlay;

pub(super) fn add_debug(app: &mut App) {
    app.init_resource::<UiDebug>().add_systems(
        Last,
        (
            spawn
                .before(instance::build_instances)
                .run_if(|debug: Res<UiDebug>| debug.enabled),
            inspect
                .after(instance::tick)
                .before(instance::update)
                .run_if(|debug: Res<UiDebug>| debug.enabled || debug.is_changed()),
        )
            .in_set(HtmlUiSystems::Update),
    );
}

/// Does what F12 does, or with `shift` what Shift+F12 does.
///
/// F12 switches the overlay. Shift+F12 logs the boxes of the document under the
/// pointer, and the styles and rules of the element there, if the overlay is on.
pub(super) fn shortcut(world: &mut World, pointer: Option<Spot>, shift: bool) {
    let enabled = world.resource::<UiDebug>().enabled;
    if !shift {
        world.resource_mut::<UiDebug>().enabled = !enabled;
    } else if enabled
        && let Some(Spot {
            document: entity,
            point,
        }) = pointer
        && let Some(document) = world.get::<UiInstance>(entity)
        && let Some(node) = document.hit_test(point.x, point.y)
    {
        info!(
            "UI {entity}\n{}{}{}",
            dump::boxes(document),
            dump::element_styles(document, node, None),
            matching_rules(document, node)
        );
    }
}

fn matching_rules(document: &UiInstance, node: NodeId) -> String {
    let matched = document.count_matched_rules(node, None);
    dump::format_rules(&matched.rules, matched.total, |index| {
        document.sheet_path(index)
    })
}

/// Creates the overlay, if there is none.
fn spawn(
    mut commands: Commands,
    overlays: Query<(), (With<Overlay>, With<UiDocument>)>,
    mut sources: ResMut<Assets<DocumentSource>>,
) {
    if !overlays.is_empty() {
        return;
    }
    let html = include_str!("overlay.html").replace("/* css */", include_str!("overlay.css"));
    let source =
        DocumentSource::parse("overlay.html".as_ref(), &html).expect("valid embedded overlay");
    commands.spawn((
        Overlay,
        UiDocument {
            order: i32::MAX,
            ..UiDocument::new(sources.add(source))
        },
    ));
}
