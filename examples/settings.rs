//! A settings screen over a running race. Every setting takes effect at once.
//!
//! Escape opens and closes it. Boost, hop and change the view with the keys
//! that the screen shows, and bind other keys to them. The document is
//! `examples/assets/settings/settings.html`, and all of its texts come from
//! the table at the end of this file.

use std::{f32::consts::PI, sync::Arc};

use bevy::{
    core_pipeline::tonemapping::Tonemapping, input::common_conditions::input_pressed, prelude::*,
    window::PrimaryWindow,
};
use bevy_html_ui::{
    HtmlUiPlugin, OwnedValue, UiAction, UiDocument, UiSources,
    translation::{Args, TranslateError, Translator, UiTranslator},
};

/// What the document shows and changes, as `settings`. The controls write into
/// it by themselves.
#[derive(Resource, Reflect)]
struct Settings {
    /// In degrees.
    field_of_view: f32,
    smooth_edges: bool,
    shadows: bool,
    speedometer: bool,
    language: String,
    /// In percent.
    ui_scale: f32,
    keys: Vec<Binding>,
}

#[derive(Reflect)]
struct Binding {
    /// The id of the text that names it.
    action: String,
    key: KeyCode,
    /// The name of `key`.
    label: String,
    /// Whether the next key becomes its key.
    waiting: bool,
}

// The indices of `Settings::keys`.
const BOOST: usize = 0;
const HOP: usize = 1;
const VIEW: usize = 2;

impl Default for Settings {
    fn default() -> Self {
        let binding = |(action, key): (&str, KeyCode)| Binding {
            action: action.into(),
            key,
            label: key_label(key),
            waiting: false,
        };
        Settings {
            field_of_view: 45.0,
            smooth_edges: true,
            shadows: true,
            speedometer: true,
            language: "en".into(),
            ui_scale: 100.0,
            keys: [
                ("boost", KeyCode::ShiftLeft),
                ("hop", KeyCode::Space),
                ("view", KeyCode::KeyV),
            ]
            .map(binding)
            .into(),
        }
    }
}

/// The rest of what the document shows, as `race`.
#[derive(Resource, Reflect, PartialEq, Clone)]
struct Race {
    paused: bool,
    speed: u32,
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            file_path: "examples/assets".into(),
            ..default()
        }))
        .add_plugins(HtmlUiPlugin::default())
        .insert_resource(ClearColor(GRASS))
        .init_resource::<Settings>()
        .insert_resource(Race {
            paused: true,
            speed: 0,
        })
        .add_systems(Startup, (spawn_track, spawn_ui))
        .add_systems(
            Update,
            (
                (bind_key, act).chain(),
                apply_settings.run_if(resource_changed::<Settings>),
                // Not during a drag, which would pull the slider away from
                // under the pointer.
                scale_ui.run_if(not(input_pressed(MouseButton::Left))),
                (drive, follow).chain(),
            )
                .chain(),
        )
        .run();
}

fn spawn_ui(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        UiDocument::new(assets.load("settings/settings.html")),
        UiSources::new()
            .resource::<Settings>("settings")
            .resource::<Race>("race"),
    ));
}

/// Handles the `data-on-*` actions of the document.
fn act(
    mut actions: MessageReader<UiAction>,
    mut settings: ResMut<Settings>,
    mut race: ResMut<Race>,
) {
    for UiAction { action, .. } in actions.read() {
        match (action.name.as_str(), action.args.as_slice()) {
            ("pause", []) => race.paused = !race.paused,
            ("reset", []) => *settings = Settings::default(),
            ("rebind", [OwnedValue::Number(index)]) => {
                settings.keys[index.value() as usize].waiting = true;
            }
            _ => {}
        }
    }
}

/// Gives the next key to the binding that waits for one. Escape keeps the old
/// key.
fn bind_key(
    keys: Res<ButtonInput<KeyCode>>,
    mut actions: MessageReader<UiAction>,
    mut settings: ResMut<Settings>,
) {
    let Some(waiting) = settings.keys.iter().position(|binding| binding.waiting) else {
        return;
    };
    let Some(&key) = keys.get_just_pressed().next() else {
        return;
    };
    // The same key was also input for the document.
    actions.clear();
    settings.keys[waiting].waiting = false;
    if key == KeyCode::Escape {
        return;
    }
    // If another action has the key, the two swap.
    let old = settings.keys[waiting].key;
    for (index, binding) in settings.keys.iter_mut().enumerate() {
        if index == waiting {
            binding.key = key;
        } else if binding.key == key {
            binding.key = old;
        }
        binding.label = key_label(binding.key);
    }
}

/// What is printed on a key, such as `V` for `KeyV`.
fn key_label(key: KeyCode) -> String {
    let name = format!("{key:?}");
    let short = ["Key", "Digit", "Arrow"]
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix));
    match short {
        Some(short) => short.into(),
        None => name.replace("Left", " L").replace("Right", " R"),
    }
}

fn apply_settings(
    mut commands: Commands,
    settings: Res<Settings>,
    camera: Single<(Entity, &mut Projection), With<Camera3d>>,
    mut sun: Single<&mut DirectionalLight>,
) {
    let (camera, mut projection) = camera.into_inner();
    if let Projection::Perspective(perspective) = &mut *projection {
        perspective.fov = settings.field_of_view.to_radians();
    }
    commands.entity(camera).insert(if settings.smooth_edges {
        Msaa::Sample4
    } else {
        Msaa::Off
    });
    sun.shadow_maps_enabled = settings.shadows;
    commands.insert_resource(UiTranslator(Arc::new(Phrases {
        language: LANGUAGES
            .iter()
            .position(|language| *language == settings.language)
            .unwrap_or(0),
    })));
}

fn scale_ui(
    settings: Res<Settings>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut document: Single<&mut UiDocument>,
) {
    let scale = Some(window.scale_factor() * settings.ui_scale / 100.0);
    if document.scale != scale {
        document.scale = scale;
    }
}

// The race.

const GRASS: Color = Color::srgb_u8(54, 160, 118);
/// The length of a side of a track tile.
const TILE: f32 = 10.0;
/// The tiles of the circuit from the finish on. `L` turns left.
const CIRCUIT: &str = "FSLSLSSLSL";

#[derive(Component, Default)]
struct Truck {
    /// How far it has driven.
    distance: f32,
    /// In units per second.
    speed: f32,
    height: f32,
    climb: f32,
}

/// Whether the camera is behind the truck instead of above it.
#[derive(Component, Default)]
struct Chasing(bool);

fn spawn_track(mut commands: Commands, assets: Res<AssetServer>) {
    let model = |name: &str| {
        let path = format!("models/race/{name}.glb");
        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(path)))
    };

    // The pose is where the road enters a tile.
    let mut pose = Transform::from_xyz(0.0, 0.0, TILE / 2.0);
    let mut road = Vec::new();
    for tile in CIRCUIT.chars() {
        let center = pose * Transform::from_xyz(0.0, 0.0, -TILE / 2.0);
        let name = match tile {
            'F' => "track-finish",
            'L' => "track-corner",
            _ => "track-straight",
        };
        commands.spawn((model(name), center));
        road.push(center.translation.round());
        pose = pose * drive_tile(tile, tile_length(tile));
    }
    // Trees and tents around it.
    for x in -6..=3_i32 {
        for z in -6..=4 {
            let place = Vec3::new(x as f32, 0.0, z as f32) * TILE;
            if !road.contains(&place) {
                let name = match (x * 7 + z * 3).rem_euclid(5) {
                    0 => "decoration-tents",
                    1 => "decoration-empty",
                    _ => "decoration-forest",
                };
                commands.spawn((model(name), Transform::from_translation(place)));
            }
        }
    }

    commands
        .spawn((
            Truck::default(),
            Transform::default(),
            Visibility::default(),
        ))
        // The model looks backwards.
        .with_child((
            model("vehicle-truck-yellow"),
            Transform::from_rotation(Quat::from_rotation_y(PI)),
        ));
    commands.spawn((Camera3d::default(), Tonemapping::Linear, Chasing::default()));
    commands.spawn((
        DirectionalLight {
            illuminance: 7_500.0,
            color: Color::srgb(1.0, 0.95, 0.86),
            ..default()
        },
        Transform::default().looking_to(Vec3::new(-0.6, -1.0, -0.35), Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.8, 0.88, 1.0),
        brightness: 520.0,
        ..default()
    });
}

fn tile_length(tile: char) -> f32 {
    if tile == 'L' { TILE * PI / 4.0 } else { TILE }
}

/// The way from the start of a tile to `distance` on it.
fn drive_tile(tile: char, distance: f32) -> Transform {
    if tile == 'L' {
        let radius = TILE / 2.0;
        let angle = distance / radius;
        Transform::from_xyz(radius * (angle.cos() - 1.0), 0.0, -radius * angle.sin())
            .with_rotation(Quat::from_rotation_y(angle))
    } else {
        Transform::from_xyz(0.0, 0.0, -distance)
    }
}

/// Where the road is after `distance`, and which way it goes there.
fn road_at(distance: f32) -> Transform {
    let mut left = distance % CIRCUIT.chars().map(tile_length).sum::<f32>();
    let mut pose = Transform::from_xyz(0.0, 0.0, TILE / 2.0);
    for tile in CIRCUIT.chars() {
        let length = tile_length(tile);
        if left < length {
            return pose * drive_tile(tile, left);
        }
        left -= length;
        pose = pose * drive_tile(tile, length);
    }
    pose
}

fn drive(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<Settings>,
    mut race: ResMut<Race>,
    mut truck: Single<(&mut Truck, &mut Transform)>,
    mut camera: Single<&mut Chasing>,
) {
    let (truck, transform) = &mut *truck;
    let seconds = time.delta_secs();
    let rebinding = settings.keys.iter().any(|binding| binding.waiting);
    let boosting = !rebinding && keys.pressed(settings.keys[BOOST].key);
    let top_speed = if boosting { 17.0 } else { 8.0 };
    truck.speed += (top_speed - truck.speed) * (2.0 * seconds).min(1.0);
    truck.distance += truck.speed * seconds;

    truck.climb -= 22.0 * seconds;
    truck.height = (truck.height + truck.climb * seconds).max(0.0);
    if truck.height == 0.0 {
        truck.climb = 0.0;
        if !rebinding && keys.just_pressed(settings.keys[HOP].key) {
            truck.climb = 7.0;
        }
    }
    if !rebinding && keys.just_pressed(settings.keys[VIEW].key) {
        camera.0 = !camera.0;
    }

    **transform = road_at(truck.distance)
        * Transform::from_xyz(0.0, 0.3 + truck.height, 0.0)
            .with_rotation(Quat::from_rotation_x(truck.climb * 0.04));
    let speed = (truck.speed * 6.0).round() as u32;
    if race.speed != speed {
        race.speed = speed;
    }
}

fn follow(
    time: Res<Time>,
    race: Res<Race>,
    truck: Single<(&Truck, &Transform)>,
    camera: Single<(&Chasing, &mut Transform), Without<Truck>>,
    mut shift: Local<f32>,
) {
    let (chasing, mut eye) = camera.into_inner();
    let (truck, truck_at) = *truck;
    let ground = truck_at.translation.with_y(0.0);
    let ease = 1.0 - (-6.0 * time.delta_secs()).exp();
    let offset = if chasing.0 {
        truck_at.rotation * Vec3::new(0.0, 4.0, 8.5)
    } else {
        Vec3::new(9.0, 13.0, 13.0)
    };
    let mut goal = Transform::from_translation(ground + offset);
    goal.look_at(ground + Vec3::Y, Vec3::Y);
    // Beside the open menu, the truck stays in sight.
    *shift += (if race.paused { 1.0 } else { 0.0 } - *shift) * ease;
    goal.translation += goal.rotation * Vec3::X * -0.24 * offset.length() * *shift;

    let first = truck.distance < 0.5;
    eye.translation = if first {
        goal.translation
    } else {
        eye.translation.lerp(goal.translation, ease)
    };
    eye.rotation = if first {
        goal.rotation
    } else {
        eye.rotation.slerp(goal.rotation, ease)
    };
}

// The texts.

const LANGUAGES: [&str; 3] = ["en", "de", "fr"];

/// The id of each text, and the text in each of [`LANGUAGES`].
const PHRASES: &[(&str, [&str; 3])] = &[
    ("settings", ["Settings", "Einstellungen", "Réglages"]),
    ("picture", ["Picture", "Bild", "Image"]),
    ("fov", ["Field of view", "Sichtfeld", "Champ de vision"]),
    ("smooth", ["Smooth edges", "Kantenglättung", "Bords lisses"]),
    ("shadows", ["Shadows", "Schatten", "Ombres"]),
    ("interface", ["Interface", "Oberfläche", "Interface"]),
    ("language", ["Language", "Sprache", "Langue"]),
    ("scale", ["Size", "Größe", "Taille"]),
    ("speedometer", ["Speedometer", "Tacho", "Compteur"]),
    ("keys", ["Keys", "Tasten", "Touches"]),
    ("boost", ["Boost", "Turbo", "Turbo"]),
    ("hop", ["Hop", "Hüpfen", "Saut"]),
    ("view", ["View", "Ansicht", "Vue"]),
    ("press", ["Press a key", "Taste drücken", "Appuyez"]),
    ("reset", ["Reset", "Zurücksetzen", "Réinitialiser"]),
    ("resume", ["Back to the race", "Weiterfahren", "Reprendre"]),
];

/// Gives `t()` its texts. For real translation files, see the feature
/// `fluent`.
struct Phrases {
    /// The index in [`LANGUAGES`].
    language: usize,
}

impl Translator for Phrases {
    fn revision(&self) -> u64 {
        // Another language is another translator, so this one never changes.
        0
    }

    fn translate(&self, id: &str, _: &Args) -> Result<String, TranslateError> {
        PHRASES
            .iter()
            .find(|(name, _)| *name == id)
            .map(|(_, texts)| texts[self.language].into())
            .ok_or_else(|| TranslateError::new(format!("there is no text `{id}`")))
    }
}
