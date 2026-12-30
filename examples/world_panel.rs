//! Two panels in a 3D world: a form, and a flight plan that recedes into the
//! distance.
//!
//! Type a call sign and choose a destination with the mouse. The flight plan
//! shows both.

use bevy::{core_pipeline::tonemapping::Tonemapping, prelude::*};
use bevy_html_ui::{
    HtmlUiPlugin, HtmlUiSystems, OwnedValue, UiAction, UiDocument, UiInstance, UiPanelCursor,
    UiPointer, UiSources, panel_hit, panel_projection,
};

/// The size of a panel in the world.
const SIZE: Vec2 = Vec2::new(2.4, 2.7);

/// What both documents show, as `route`.
#[derive(Resource, Default, Reflect)]
struct Route {
    call_sign: String,
    destination: String,
}

/// The panel that moves.
#[derive(Component)]
struct Departing;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            file_path: "examples/assets".into(),
            ..default()
        }))
        .add_plugins(HtmlUiPlugin::default())
        .insert_resource(ClearColor(Color::srgb_u8(13, 23, 45)))
        .init_resource::<Route>()
        .add_systems(Startup, (spawn_panels, show_panels).chain())
        .add_systems(PreUpdate, point_at_panels.in_set(HtmlUiSystems::Inject))
        .add_systems(Update, (fly_away, plot_route))
        .run();
}

fn spawn_panels(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((Camera3d::default(), Tonemapping::Linear));
    let panel = |path| {
        (
            UiDocument {
                scale: Some(2.),
                ..UiDocument::panel(assets.load(path), UVec2::new(896, 1008))
            },
            UiSources::new().resource::<Route>("route"),
        )
    };
    commands.spawn((panel("ui/world.html"), Transform::from_xyz(-1.4, 0., -4.5)));
    commands.spawn((panel("ui/flight.html"), Departing, Transform::default()));
}

/// Puts the texture of each panel onto a rectangle.
fn show_panels(
    mut commands: Commands,
    panels: Query<(Entity, &UiInstance)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = meshes.add(Rectangle::from_size(SIZE));
    for (entity, panel) in &panels {
        commands.entity(entity).insert((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color_texture: panel.panel_texture(),
                alpha_mode: AlphaMode::Premultiplied,
                unlit: true,
                ..default()
            })),
        ));
    }
}

fn fly_away(time: Res<Time>, mut panel: Single<&mut Transform, With<Departing>>) {
    let distance = 4.8 + 6. * (0.7 - (time.elapsed_secs() * 0.42).cos()).max(0.);
    **panel = Transform::from_xyz(1.55, 0., -distance)
        .with_rotation(Quat::from_rotation_y(-0.55) * Quat::from_rotation_x(0.12));
}

/// Handles the action `plot(place)` of both documents.
fn plot_route(mut actions: MessageReader<UiAction>, mut route: ResMut<Route>) {
    for UiAction { action, .. } in actions.read() {
        if action.name == "plot"
            && let [OwnedValue::String(place)] = action.args.as_slice()
        {
            route.destination.clone_from(place);
        }
    }
}

/// Tells the UI which point of a panel the pointer is at, and where each panel
/// is on the screen, which places the window of an input method.
fn point_at_panels(
    mut commands: Commands,
    pointer: Res<UiPointer>,
    view: Single<(&Camera, &GlobalTransform)>,
    panels: Query<(Entity, &GlobalTransform, &UiInstance)>,
    mut cursor: ResMut<UiPanelCursor>,
) {
    let (camera, eye) = *view;
    let clip = camera.clip_from_view() * eye.to_matrix().inverse();
    let ray = pointer
        .position
        .and_then(|p| camera.viewport_to_world(eye, p).ok());
    cursor.0 = None;
    for (entity, transform, panel) in &panels {
        let viewport = panel.viewport_size();
        commands
            .entity(entity)
            .insert(panel_projection(clip, transform, SIZE, viewport));
        if let Some(ray) = ray
            && let Some(hit) = panel_hit(ray.origin, *ray.direction, transform, SIZE, viewport)
            && hit.front
            && hit.inside
        {
            cursor.0 = Some((entity, hit.position));
        }
    }
}
