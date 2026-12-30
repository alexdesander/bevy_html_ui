//! Two documents in a 3D world: a screen on a stand, and the plates of the
//! truck next to it.
//!
//! Click on the screen as on any other UI: type a plate, choose a paint, and
//! drag the ranges. The documents are in `examples/assets/garage`.

use std::f32::consts::PI;

use bevy::{core_pipeline::tonemapping::Tonemapping, prelude::*};
use bevy_html_ui::{
    HtmlUiPlugin, HtmlUiSystems, UiAction, UiDocument, UiInstance, UiPanelCursor, UiPointer,
    UiSources, panel_hit, panel_projection,
};

/// The truck, which both documents show as `truck`.
#[derive(Resource, Reflect)]
struct Truck {
    plate: String,
    /// One of [`PAINTS`].
    paint: String,
    /// In percent.
    height: f32,
    wheels: f32,
}

const PAINTS: [&str; 4] = ["yellow", "red", "green", "purple"];

/// A document on a rectangle of this size, in the world.
#[derive(Component)]
struct Panel(Vec2);

/// The panel that takes input.
#[derive(Component)]
struct Screen;

/// A plate, on a bumper of the truck.
#[derive(Component)]
struct Plate;

const SCREEN_SIZE: Vec2 = Vec2::new(2.3, 2.0);
const PLATE_SIZE: Vec2 = Vec2::new(0.79, 0.22);

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            file_path: "examples/assets".into(),
            ..default()
        }))
        .add_plugins(HtmlUiPlugin::default())
        .insert_resource(ClearColor(Color::srgb_u8(168, 214, 232)))
        .insert_resource(Truck {
            plate: "BEVY 20".into(),
            paint: "yellow".into(),
            height: 20.0,
            wheels: 100.0,
        })
        .add_systems(Startup, (spawn_garage, spawn_panels, show_panels).chain())
        .add_systems(PreUpdate, point_at_screen.in_set(HtmlUiSystems::Inject))
        .add_systems(
            Update,
            (
                surprise,
                (paint_truck, lift_truck, lift_plates, turn, look_around),
            )
                .chain(),
        )
        .run();
}

// The panels.

fn spawn_panels(
    mut commands: Commands,
    assets: Res<AssetServer>,
    table: Single<Entity, With<Turntable>>,
) {
    // Each document is drawn with two pixels per CSS pixel, so that it is
    // sharp from close up.
    let panel = |path, size: Vec2, pixels: UVec2| {
        (
            Panel(size),
            UiDocument {
                scale: Some(2.0),
                ..UiDocument::panel(assets.load(path), pixels * 2)
            },
            UiSources::new().resource::<Truck>("truck"),
        )
    };
    commands.spawn((
        Screen,
        panel("garage/screen.html", SCREEN_SIZE, UVec2::new(460, 400)),
        Transform::from_xyz(2.6, 1.5, 0.75).with_rotation(Quat::from_rotation_y(-0.42)),
    ));
    commands.spawn((
        panel("garage/plate.html", PLATE_SIZE, UVec2::new(288, 80)),
        Plate,
        Transform::from_xyz(0.0, 0.0, 1.47),
        ChildOf(*table),
    ));
}

/// Puts the picture of each document onto a rectangle.
fn show_panels(
    mut commands: Commands,
    panels: Query<(Entity, &Panel, &UiInstance, Has<Screen>)>,
    table: Single<Entity, With<Turntable>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, panel, document, is_screen) in &panels {
        let picture = (
            Mesh3d(meshes.add(Rectangle::from_size(panel.0))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color_texture: document.panel_texture(),
                alpha_mode: AlphaMode::Premultiplied,
                unlit: true,
                ..default()
            })),
        );
        if !is_screen {
            // The same picture again, at the back of the truck.
            commands.spawn((
                picture.clone(),
                Plate,
                Transform::from_xyz(0.0, 0.0, -1.47).with_rotation(Quat::from_rotation_y(PI)),
                ChildOf(*table),
            ));
        }
        commands.entity(entity).insert(picture);
    }
}

/// Tells the UI which point of the screen the pointer is at, and where the
/// screen is in the window, which places the window of an input method.
fn point_at_screen(
    mut commands: Commands,
    pointer: Res<UiPointer>,
    view: Single<(&Camera, &GlobalTransform)>,
    screen: Single<(Entity, &GlobalTransform, &UiInstance), With<Screen>>,
    mut cursor: ResMut<UiPanelCursor>,
) {
    let (camera, eye) = *view;
    let (entity, transform, document) = *screen;
    let size = document.viewport_size();
    let clip = camera.clip_from_view() * eye.to_matrix().inverse();
    commands
        .entity(entity)
        .insert(panel_projection(clip, transform, SCREEN_SIZE, size));
    cursor.0 = pointer
        .position
        .and_then(|position| camera.viewport_to_world(eye, position).ok())
        .and_then(|ray| panel_hit(ray.origin, *ray.direction, transform, SCREEN_SIZE, size))
        .filter(|hit| hit.front && hit.inside)
        .map(|hit| (entity, hit.position));
}

/// Handles the action `surprise`: other settings than the current ones.
fn surprise(mut actions: MessageReader<UiAction>, mut truck: ResMut<Truck>, time: Res<Time>) {
    for UiAction { action, .. } in actions.read() {
        if action.name == "surprise" {
            let seed = time.elapsed().subsec_nanos() as usize;
            let paint = PAINTS.iter().position(|paint| *paint == truck.paint);
            let next = (paint.unwrap_or(0) + 1 + seed % 3) % PAINTS.len();
            truck.paint = PAINTS[next].into();
            truck.height = (seed / 7 % 101) as f32;
            truck.wheels = (80 + seed / 11 % 71) as f32;
        }
    }
}

// The garage.

/// What the truck stands on, and how fast it turns.
#[derive(Component)]
struct Turntable(f32);

/// The model of the truck in one of [`PAINTS`].
#[derive(Component)]
struct Paint(&'static str);

fn spawn_garage(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let model = |name: &str| {
        let path = format!("models/race/{name}.glb");
        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(path)))
    };
    let mut paint = |red, green, blue| {
        materials.add(StandardMaterial {
            base_color: Color::srgb_u8(red, green, blue),
            perceptual_roughness: 0.9,
            ..default()
        })
    };
    let dark = paint(47, 46, 58);
    let light = paint(196, 194, 208);
    let grass = paint(40, 134, 98);

    // All four trucks are there, and one of them is visible.
    let table = commands
        .spawn((Turntable(0.5), Transform::default(), Visibility::default()))
        .with_children(|table| {
            for paint in PAINTS {
                table.spawn((Paint(paint), model(&format!("vehicle-truck-{paint}"))));
            }
        })
        .id();
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(1.9, 0.14))),
        MeshMaterial3d(light),
        Transform::from_xyz(0.0, 0.07, 0.0),
    ));
    commands
        .entity(table)
        .insert(Transform::from_xyz(0.0, 0.14, 0.0).with_rotation(Quat::from_rotation_y(-1.7)));

    // The stand of the screen.
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(
            SCREEN_SIZE.x + 0.16,
            SCREEN_SIZE.y + 0.16,
            0.16,
        ))),
        MeshMaterial3d(dark.clone()),
        Transform::from_xyz(2.6, 1.5, 0.75).with_rotation(Quat::from_rotation_y(-0.42))
            * Transform::from_xyz(0.0, 0.0, -0.09),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(0.09, 1.0))),
        MeshMaterial3d(dark),
        Transform::from_xyz(2.63, 0.3, 0.66),
    ));

    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(80.0, 80.0))),
        MeshMaterial3d(grass),
        Transform::from_xyz(0.0, -0.01, 0.0),
    ));
    for (name, x, z) in [
        ("decoration-tents", -0.5, -7.6),
        ("decoration-forest", -10.5, -7.6),
        ("decoration-forest", 9.5, -7.6),
        ("decoration-forest", -0.5, -17.6),
        ("decoration-forest", -10.5, -17.6),
        ("decoration-forest", 9.5, -17.6),
    ] {
        commands.spawn((model(name), Transform::from_xyz(x, 0.0, z)));
    }
    commands.spawn((
        Camera3d::default(),
        Tonemapping::Linear,
        Projection::Perspective(PerspectiveProjection {
            fov: 0.6,
            ..default()
        }),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 7_000.0,
            color: Color::srgb(1.0, 0.95, 0.86),
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(-0.7, -1.0, -0.5), Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.8, 0.88, 1.0),
        brightness: 560.0,
        ..default()
    });
}

impl Truck {
    /// How high the body is above the turntable.
    fn clearance(&self) -> f32 {
        0.3 * self.wheels / 100.0 + 0.3 * self.height / 100.0
    }
}

/// Shows the model in the chosen paint.
fn paint_truck(
    truck: Res<Truck>,
    mut models: Query<(&Paint, &mut Visibility)>,
    mut table: Single<&mut Turntable>,
    mut last_paint: Local<String>,
) {
    for (paint, mut visibility) in &mut models {
        visibility.set_if_neq(if paint.0 == truck.paint {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if *last_paint != truck.paint {
        // A new paint is worth a look from all sides.
        table.0 = if last_paint.is_empty() { 0.5 } else { 7.0 };
        last_paint.clone_from(&truck.paint);
    }
}

/// Moves the parts of the models to where the settings want them.
fn lift_truck(
    time: Res<Time>,
    truck: Res<Truck>,
    // The meshes in the parts have the same names as the parts.
    mut parts: Query<(&Name, &mut Transform), Without<Mesh3d>>,
) {
    let ease = 1.0 - (-12.0 * time.delta_secs()).exp();
    for (name, mut part) in &mut parts {
        if name.starts_with("wheel-") {
            let size = Vec3::splat(truck.wheels / 100.0);
            part.scale = part.scale.lerp(size, ease);
            part.translation.y = 0.3 * part.scale.y;
        } else if name.as_str() == "body" {
            part.translation.y += (truck.clearance() - part.translation.y) * ease;
        }
    }
}

fn lift_plates(time: Res<Time>, truck: Res<Truck>, mut plates: Query<&mut Transform, With<Plate>>) {
    let ease = 1.0 - (-12.0 * time.delta_secs()).exp();
    for mut plate in &mut plates {
        plate.translation.y += (truck.clearance() + 0.16 - plate.translation.y) * ease;
    }
}

fn turn(time: Res<Time>, table: Single<(&mut Turntable, &mut Transform)>) {
    let (mut table, mut transform) = table.into_inner();
    table.0 += (0.5 - table.0) * (1.8 * time.delta_secs()).min(1.0);
    transform.rotate_y(table.0 * time.delta_secs());
}

/// Moves the camera a little with the pointer.
fn look_around(
    time: Res<Time>,
    pointer: Res<UiPointer>,
    window: Single<&Window>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut lean: Local<Vec2>,
) {
    let goal = pointer
        .position
        .map_or(Vec2::ZERO, |position| position / window.size() - 0.5);
    *lean = lean.lerp(goal, (3.0 * time.delta_secs()).min(1.0));
    let eye = Vec3::new(1.1 + lean.x * 1.6, 2.4 - lean.y * 0.8, 7.0);
    **camera = Transform::from_translation(eye).looking_at(Vec3::new(1.15, 1.2, 0.0), Vec3::Y);
}
