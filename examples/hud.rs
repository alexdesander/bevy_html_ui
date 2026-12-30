//! A HUD over a moving fleet: bars, abilities that charge, a label at each ship
//! and a minimap.
//!
//! There is nothing to click. Watch the labels follow their ships, which the
//! main camera sees, and the minimap, which a second camera draws into a
//! texture. Then change `examples/assets/ui/hud.html` or `hud.css`.

use bevy::{camera::RenderTarget, prelude::*, render::render_resource::TextureFormat};
use bevy_html_ui::{HtmlUiPlugin, UiDocument, UiSources, UiTexture, UiTextures};

/// What the document shows, as `hud`.
#[derive(Resource, Reflect)]
struct Hud {
    health: f32,
    mana: f32,
    abilities: Vec<Ability>,
    ships: Vec<Ship>,
}

#[derive(Reflect)]
struct Ship {
    name: String,
    /// The position of the label in the window.
    left: f32,
    top: f32,
    score: u32,
}

#[derive(Reflect)]
struct Ability {
    name: String,
    /// How many seconds it takes to charge.
    period: f32,
    /// How many seconds are left.
    seconds: f32,
    /// In percent.
    charge: f32,
}

impl Default for Hud {
    fn default() -> Self {
        let ability = |(name, period): (&str, f32)| Ability {
            name: name.into(),
            period,
            seconds: period,
            charge: 0.0,
        };
        let ship = |name: &str| Ship {
            name: name.into(),
            left: 0.0,
            top: 0.0,
            score: 0,
        };
        Hud {
            health: 100.0,
            mana: 100.0,
            abilities: [("Gust", 4.0), ("Shield", 7.0), ("Surge", 12.0)]
                .map(ability)
                .into(),
            ships: ["Kestrel", "Swift", "Petrel"].map(ship).into(),
        }
    }
}

/// The sprite of the ship at this index of [`Hud::ships`].
#[derive(Component)]
struct Marker(usize);

#[derive(Component)]
struct MainCamera;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            file_path: "examples/assets".into(),
            ..default()
        }))
        .add_plugins(HtmlUiPlugin::default())
        .insert_resource(ClearColor(Color::srgb_u8(17, 47, 61)))
        .init_resource::<Hud>()
        .add_systems(Startup, (spawn_cameras, spawn_sea, spawn_hud))
        .add_systems(Update, (update_bars, move_ships))
        .run();
}

fn spawn_hud(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        UiDocument::new(assets.load("ui/hud.html")),
        UiSources::new().resource::<Hud>("hud"),
    ));
}

fn spawn_cameras(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut textures: ResMut<UiTextures>,
) {
    commands.spawn((Camera2d, MainCamera));

    // The minimap: a camera that draws into a texture, which the document
    // shows as `texture:map`.
    let map = images.add(Image::new_target_texture(
        320,
        320,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    textures.set("map", UiTexture::new(map.clone()));
    commands.spawn((
        Camera2d,
        Camera {
            order: -1,
            clear_color: Color::srgb_u8(12, 35, 48).into(),
            ..default()
        },
        Projection::Orthographic(OrthographicProjection {
            scale: 2.5,
            ..OrthographicProjection::default_2d()
        }),
        RenderTarget::Image(map.into()),
    ));
}

/// A grid, and the ships on it.
fn spawn_sea(mut commands: Commands) {
    let grid = Color::srgb_u8(29, 66, 79);
    for line in -16..=16 {
        let offset = line as f32 * 64.;
        commands.spawn((
            Sprite::from_color(grid, Vec2::new(1., 2048.)),
            Transform::from_xyz(offset, 0., -1.),
        ));
        commands.spawn((
            Sprite::from_color(grid, Vec2::new(2048., 1.)),
            Transform::from_xyz(0., offset, -1.),
        ));
    }
    for i in 0..3 {
        commands.spawn((
            Marker(i),
            Sprite::from_color(Color::srgb_u8(255, 202, 121), Vec2::splat(21.)),
            Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            children![(
                Sprite::from_color(grid, Vec2::splat(11.)),
                Transform::from_xyz(0., 0., 1.)
            )],
        ));
    }
}

fn update_bars(time: Res<Time>, mut hud: ResMut<Hud>) {
    let t = time.elapsed_secs();
    hud.health = 68.0 + 30.0 * (t * 0.7).sin();
    hud.mana = 55.0 + 43.0 * (t * 1.2).cos();
    for ability in &mut hud.abilities {
        ability.seconds = ability.period - t % ability.period;
        ability.charge = 100.0 * (1.0 - ability.seconds / ability.period);
    }
}

/// Moves each ship in a circle, and its label with it.
fn move_ships(
    time: Res<Time>,
    mut hud: ResMut<Hud>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut markers: Query<(&Marker, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    let (camera, eye) = *camera;
    for (marker, mut transform) in &mut markers {
        let ship = &mut hud.ships[marker.0];
        let i = marker.0 as f32;
        let angle = t * 0.6 + i * 2.0;
        transform.translation =
            Vec3::new(210. * (i - 1.) + 64. * angle.cos(), 105. * angle.sin(), 0.);
        if let Ok(point) = camera.world_to_viewport(eye, transform.translation) {
            ship.left = point.x;
            ship.top = point.y;
        }
        ship.score = ((t + 20.) * (8. - i)) as u32;
    }
}
