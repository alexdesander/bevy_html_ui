use crate::{
    EventKind, Fonts, HtmlUiPlugin, HtmlUiSystems, NodeId, OwnedValue, UiAction, UiDocumentReady,
    UiEvent, UiInstance,
    plugin::{
        assets, debug,
        input::add_input,
        instance::{self, Screen},
    },
    test_support::LayOut,
    ui_has_keyboard, ui_has_pointer,
};
use bevy::{
    app::{App, Last, Update},
    asset::AssetPlugin,
    prelude::MinimalPlugins,
    time::TimeUpdateStrategy,
};
use bevy_ecs::prelude::*;
use glam::UVec2;
use std::time::Duration;

/// What systems of the game read in `Update`.
#[derive(Resource, Default)]
pub(crate) struct Seen {
    pub(crate) events: Vec<(Entity, EventKind, NodeId)>,
    /// The actions with their arguments. An argument that is no number is NaN.
    pub(crate) actions: Vec<(Entity, String, Vec<f64>)>,
    /// The events of animations and transitions, with the name and the elapsed
    /// time that they carry.
    pub(crate) motions: Vec<(Entity, EventKind, String, f32)>,
    /// For each action, the event that caused it, and the name of its animation.
    pub(crate) action_motions: Vec<(EventKind, Option<String>)>,
    /// How often a system with the condition [`ui_has_pointer`] ran.
    pub(crate) pointer_runs: u32,
    /// How often a system with the condition [`ui_has_keyboard`] ran.
    pub(crate) keyboard_runs: u32,
}

/// What `Update` saw since the last call.
pub(crate) fn seen(app: &mut App) -> Seen {
    std::mem::take(&mut *app.world_mut().resource_mut::<Seen>())
}

/// An app as [`app_with`] builds it, whose scrolls by the user jump.
pub(crate) fn app(keyboard_navigation: bool) -> App {
    app_with(keyboard_navigation, false)
}

/// Builds an app with the input of the UI, for a screen of 400 by 300 px. Each
/// frame takes 16 ms.
///
/// It has no window and no renderer. Documents are laid out with Ahem, by a
/// system in the place of the one that draws them.
pub(crate) fn app_with(keyboard_navigation: bool, smooth_scrolling: bool) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            watch_for_changes_override: Some(false),
            ..Default::default()
        },
    ));
    assets::register(&mut app);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        16,
    )))
    .insert_resource(HtmlUiPlugin {
        keyboard_navigation,
        smooth_scrolling,
        debug_overlay: false,
        ..Default::default()
    })
    .insert_resource(Screen {
        size: UVec2::new(400, 300),
        scale: 1.,
        target: None,
    })
    .init_resource::<Fonts>()
    .add_message::<UiDocumentReady>()
    .init_resource::<Seen>()
    .add_systems(
        Update,
        (
            see,
            (|mut seen: ResMut<Seen>| seen.pointer_runs += 1).run_if(ui_has_pointer()),
            (|mut seen: ResMut<Seen>| seen.keyboard_runs += 1).run_if(ui_has_keyboard()),
        ),
    )
    .add_systems(
        Last,
        (
            instance::release_replaced,
            instance::build_instances,
            instance::bind,
            instance::tick,
            // The debug overlay runs before the plugin's own update too.
            paint.after(debug::inspect),
            instance::dispatch,
        )
            .chain()
            .in_set(HtmlUiSystems::Update),
    );

    add_input(&mut app);
    debug::add_debug(&mut app);
    app.finish();
    app.cleanup();
    app
}

/// Records the events and the actions of a frame in [`Seen`].
fn see(
    mut events: MessageReader<UiEvent>,
    mut actions: MessageReader<UiAction>,
    mut seen: ResMut<Seen>,
) {
    for UiEvent { document, event } in events.read() {
        seen.events.push((*document, event.kind, event.target));
        if let Some(motion) = &event.info.motion {
            let name = motion.name.clone();
            seen.motions
                .push((*document, event.kind, name, motion.elapsed));
        }
    }
    for UiAction { document, action } in actions.read() {
        let number = |arg: &OwnedValue| match arg {
            OwnedValue::Number(number) => number.value(),
            _ => f64::NAN,
        };
        let args = action.args.iter().map(number).collect();
        seen.actions.push((*document, action.name.clone(), args));
        let motion = action.event.motion.as_ref();
        let name = motion.map(|motion| motion.name.clone());
        seen.action_motions.push((action.kind, name));
    }
}

/// Updates every document, in the place of the plugin's `update`.
fn paint(mut instances: Query<&mut UiInstance>) {
    for mut instance in &mut instances {
        instance.paint();
    }
}

/// Runs a frame.
pub(crate) fn frame(app: &mut App) {
    app.update();
}

/// Runs `count` frames.
pub(crate) fn frames(app: &mut App, count: usize) {
    for _ in 0..count {
        frame(app);
    }
}
