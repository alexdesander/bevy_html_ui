//! A conversation in speech bubbles, with replies to choose from.
//!
//! Letters appear one by one and words can wave or slam in. Click or press
//! Enter to go on, and choose replies with the mouse, Tab or the number keys.
//! The document is `examples/assets/dialogue/dialogue.html`, and the
//! conversation is the function `line` at the end of this file.

use bevy::{core_pipeline::tonemapping::Tonemapping, prelude::*};
use bevy_html_ui::{HtmlUiPlugin, OwnedValue, UiAction, UiDocument, UiSources};

/// What the document shows, as `talk`.
#[derive(Resource, Reflect, Default)]
struct Talk {
    /// The line that Moss says. Empty for a moment before each line, which
    /// ends the bubble, so that the next one plays its animations again.
    words: Vec<Word>,
    replies: Vec<String>,
    /// Whether the whole line has appeared.
    said: bool,
}

#[derive(Reflect)]
struct Word {
    /// `plain`, `loud` or `wavy`.
    tone: String,
    letters: Vec<Letter>,
}

#[derive(Reflect)]
struct Letter {
    text: String,
    /// When it appears, in seconds after the bubble.
    at: f32,
}

/// Where the heads are in the window, as `heads`.
#[derive(Resource, Reflect, Default)]
struct Heads {
    moss: Vec2,
    pip: Vec2,
}

/// The state of the conversation that the document does not see.
#[derive(Resource)]
struct Script {
    line: &'static str,
    /// The time since the line began. Below zero, it has yet to begin.
    clock: f32,
    /// When all letters are there.
    end: f32,
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            file_path: "examples/assets".into(),
            ..default()
        }))
        .add_plugins(HtmlUiPlugin::default())
        .insert_resource(ClearColor(Color::srgb_u8(178, 190, 240)))
        .init_resource::<Talk>()
        .init_resource::<Heads>()
        .insert_resource(Script {
            line: "hello",
            clock: -1.0,
            end: 0.0,
        })
        .add_systems(Startup, (spawn_island, spawn_ui))
        .add_systems(
            Update,
            (
                (choose, speak).chain(),
                (dress_moss, start_idling, drift, nod),
                find_heads,
            )
                .chain(),
        )
        .run();
}

fn spawn_ui(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        UiDocument::new(assets.load("dialogue/dialogue.html")),
        UiSources::new()
            .resource::<Talk>("talk")
            .resource::<Heads>("heads"),
    ));
}

/// Goes on with the conversation when the player asks for it.
fn choose(
    mut actions: MessageReader<UiAction>,
    keys: Res<ButtonInput<KeyCode>>,
    mut talk: ResMut<Talk>,
    mut script: ResMut<Script>,
    mut robots: Query<(&Robot, &mut AnimationPlayer)>,
    clips: Res<Clips>,
) {
    let mut go_on = false;
    let mut choice = None;
    for UiAction { action, .. } in actions.read() {
        match (action.name.as_str(), action.args.as_slice()) {
            ("next", []) => go_on = true,
            ("reply", [OwnedValue::Number(index)]) => choice = Some(index.value() as usize),
            _ => {}
        }
    }
    let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3];
    if let Some(index) = digits.iter().position(|&key| keys.just_pressed(key)) {
        choice = Some(index);
    }
    go_on |= keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]);

    if script.clock < 0.0 {
        return;
    }
    let (_, replies) = line(script.line);
    if !talk.said {
        if go_on {
            script.clock = script.end;
        }
        return;
    }
    let next = match (replies, choice) {
        ([(_, next)], _) if go_on || choice == Some(0) => next,
        (_, Some(index)) if index < replies.len() => replies[index].1,
        _ => return,
    };
    *talk = Talk::default();
    script.line = next;
    script.clock = -0.35;
    for (robot, mut player) in &mut robots {
        if *robot == Robot::Pip {
            player.start(clips.jump);
        }
    }
}

/// Begins the line when it is time, and ends it when all letters are there.
fn speak(time: Res<Time>, mut talk: ResMut<Talk>, mut script: ResMut<Script>) {
    let before = script.clock;
    script.clock += time.delta_secs();
    if before < 0.0 && script.clock >= 0.0 {
        let (text, _) = line(script.line);
        (talk.words, script.end) = spell(text);
    } else if before >= 0.0 && script.clock >= script.end && !talk.said {
        talk.said = true;
        let (_, replies) = line(script.line);
        talk.replies = replies.iter().map(|(text, _)| (*text).into()).collect();
    }
}

/// The words of `text` with the time at which each letter appears, and the
/// time after the last one. `*word*` is loud and `~word~` wavy.
fn spell(text: &str) -> (Vec<Word>, f32) {
    let mut at = 0.15;
    let mut tone = "plain";
    let mut words = Vec::new();
    for word in text.split(' ') {
        let mut letters = Vec::new();
        let mut closing = false;
        for letter in word.chars() {
            let mark = match letter {
                '*' => "loud",
                '~' => "wavy",
                _ => {
                    letters.push(Letter {
                        text: letter.into(),
                        at,
                    });
                    // A breath after a sentence.
                    at += match letter {
                        '.' | '!' | '?' | '…' => 0.28,
                        ',' => 0.16,
                        _ => 0.032,
                    };
                    continue;
                }
            };
            closing = tone == mark;
            if !closing {
                tone = mark;
            }
        }
        words.push(Word {
            tone: tone.into(),
            letters,
        });
        if closing {
            tone = "plain";
        }
    }
    (words, at)
}

// The island.

#[derive(Component, Clone, Copy, PartialEq)]
enum Robot {
    /// The player, on the left.
    Pip,
    Moss,
}

#[derive(Component)]
struct Cloud;

/// The animations of the robots.
#[derive(Resource)]
struct Clips {
    graph: Handle<AnimationGraph>,
    idle: AnimationNodeIndex,
    jump: AnimationNodeIndex,
}

fn spawn_island(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let path = |name: &str| format!("models/islands/{name}.glb");
    let model =
        |name: &str| WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(path(name))));
    let clip = |index| assets.load(GltfAssetLabel::Animation(index).from_asset(path("character")));
    let (graph, nodes) = AnimationGraph::from_clips([clip(1), clip(3)]);
    commands.insert_resource(Clips {
        graph: graphs.add(graph),
        idle: nodes[0],
        jump: nodes[1],
    });

    let looking = |x: f32, z: f32, angle: f32| {
        Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(angle))
    };
    commands.spawn((Robot::Pip, model("character"), looking(-0.75, 0.3, 1.05)));
    commands.spawn((Robot::Moss, model("character"), looking(0.75, 0.0, -0.75)));

    // The top of an island is at zero.
    let island = |x: f32, y: f32, z: f32| Transform::from_xyz(x, y - 0.5, z);
    commands.spawn((model("platform-grass-large-round"), island(0.0, 0.0, 0.0)));
    commands.spawn((
        model("platform-grass-large-round"),
        island(-5.5, -1.4, -6.0),
    ));
    commands.spawn((model("platform-medium"), island(3.9, 0.3, -5.0)));
    commands.spawn((model("platform-medium"), island(8.0, 1.2, -9.0)));
    commands.spawn((
        model("flag"),
        looking(1.35, -0.55, 0.6).with_scale(Vec3::splat(1.15)),
    ));
    commands.spawn((
        model("coin"),
        Transform::from_xyz(3.7, 0.55, -5.0).with_scale(Vec3::splat(1.8)),
    ));
    for (name, x, z, angle) in [
        ("grass", -1.55, -0.55, 0.0),
        ("grass-small", -1.25, 1.0, 1.0),
        ("grass", 0.15, -1.3, 2.0),
        ("grass-small", 1.75, 0.5, 0.5),
        ("grass-small", 0.2, 1.25, 2.4),
        ("grass", -5.0, -5.2, 0.0),
    ] {
        let height = if x < -4.0 { -1.4 } else { 0.0 };
        commands.spawn((
            model(name),
            looking(x, z, angle).with_translation(Vec3::new(x, height, z)),
        ));
    }
    for (x, y, z, size) in [
        (-3.4, 0.9, -4.0, 1.0),
        (1.4, 1.5, -7.0, 1.5),
        (-7.5, 2.6, -11.0, 2.2),
        (5.5, -1.6, -3.5, 1.3),
        (-3.2, -1.7, -1.0, 0.9),
    ] {
        commands.spawn((
            Cloud,
            model("cloud"),
            Transform::from_xyz(x, y, z)
                .with_scale(Vec3::splat(size))
                .with_rotation(Quat::from_rotation_y(x)),
        ));
    }

    commands.spawn((
        Camera3d::default(),
        Tonemapping::Linear,
        Projection::Perspective(PerspectiveProjection {
            fov: 0.52,
            ..default()
        }),
        Transform::from_xyz(0.0, 1.55, 5.6).looking_at(Vec3::new(0.0, 0.62, 0.0), Vec3::Y),
        DistanceFog {
            color: Color::srgb_u8(178, 190, 240),
            falloff: FogFalloff::Linear {
                start: 7.0,
                end: 22.0,
            },
            ..default()
        },
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 6_000.0,
            color: Color::srgb(1.0, 0.95, 0.88),
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(-0.5, -1.0, -0.6), Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.86, 0.86, 1.0),
        brightness: 620.0,
        ..default()
    });
}

/// Both robots are the same model, so Moss gets another texture.
fn dress_moss(
    meshes: Query<(Entity, &mut MeshMaterial3d<StandardMaterial>), Added<Mesh3d>>,
    parents: Query<&ChildOf>,
    robots: Query<&Robot>,
    assets: Res<AssetServer>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, mut material) in meshes {
        let robot = parents
            .iter_ancestors(entity)
            .find_map(|e| robots.get(e).ok());
        if robot == Some(&Robot::Moss)
            && let Some(purple) = materials.get(&material.0)
        {
            let orange = StandardMaterial {
                base_color_texture: Some(
                    assets.load("models/islands/Textures/colormap-orange.png"),
                ),
                ..purple.clone()
            };
            material.0 = materials.add(orange);
        }
    }
}

/// Lets a robot idle as soon as its model is there, and again after a jump.
fn start_idling(
    mut commands: Commands,
    clips: Res<Clips>,
    mut players: Query<(Entity, &mut AnimationPlayer, Has<AnimationGraphHandle>)>,
    parents: Query<&ChildOf>,
    robots: Query<&Robot>,
) {
    for (entity, mut player, ready) in &mut players {
        if !ready {
            commands.entity(entity).insert((
                AnimationGraphHandle(clips.graph.clone()),
                AnimationTransitions::new(),
            ));
            let robot = parents
                .iter_ancestors(entity)
                .find_map(|e| robots.get(e).ok());
            if let Some(&robot) = robot {
                commands.entity(entity).insert(robot);
            }
            player.play(clips.idle).repeat();
        } else if player
            .animation(clips.jump)
            .is_some_and(|jump| jump.is_finished())
        {
            player.stop(clips.jump);
        }
    }
}

fn drift(time: Res<Time>, mut clouds: Query<&mut Transform, With<Cloud>>) {
    for mut cloud in &mut clouds {
        let phase = cloud.scale.x * 9.0;
        cloud.translation.y += (time.elapsed_secs() * 0.6 + phase).sin() * 0.05 * time.delta_secs();
        cloud.translation.x += 0.03 * time.delta_secs();
    }
}

/// Moss bounces while speaking.
fn nod(
    time: Res<Time>,
    script: Res<Script>,
    talk: Res<Talk>,
    mut robots: Query<(&Robot, &mut Transform), With<WorldAssetRoot>>,
) {
    let speaking = script.clock > 0.0 && !talk.said;
    for (robot, mut transform) in &mut robots {
        if *robot == Robot::Moss {
            let squash = if speaking {
                0.05 * (time.elapsed_secs() * 17.0).sin()
            } else {
                0.0
            };
            transform.scale = Vec3::new(1.0 - squash, 1.0 + squash, 1.0 - squash);
        }
    }
}

fn find_heads(
    camera: Single<(&Camera, &GlobalTransform)>,
    robots: Query<(&Robot, &Transform), With<WorldAssetRoot>>,
    mut heads: ResMut<Heads>,
) {
    let (camera, eye) = *camera;
    for (robot, transform) in &robots {
        let head = transform.translation + Vec3::Y * 0.92;
        let Ok(point) = camera.world_to_viewport(eye, head) else {
            continue;
        };
        let shown = match robot {
            Robot::Pip => heads.pip,
            Robot::Moss => heads.moss,
        };
        if shown.distance(point) > 0.1 {
            match robot {
                Robot::Pip => heads.pip = point,
                Robot::Moss => heads.moss = point,
            }
        }
    }
}

// The conversation.

/// What Moss says, and Pip's replies with the line that each leads to. A
/// single reply without a text only goes on.
type Line = (&'static str, &'static [(&'static str, &'static str)]);

fn line(id: &str) -> Line {
    match id {
        "hello" => (
            "Oh! A *visitor!* Are you here for the ~noon~ ~cloud?~",
            &[
                ("The noon… cloud?", "cloud"),
                ("Just looking around.", "look"),
            ],
        ),
        "cloud" => (
            "It stops right by the flag. You *jump,* it catches you. ~Mostly.~",
            &[("Mostly?!", "mostly"), ("I think I'll walk.", "walk")],
        ),
        "mostly" => (
            "It only ever missed *once.* We named the island below after him.",
            &[
                ("What is it called?", "kevin"),
                ("I'll walk. Definitely.", "walk"),
            ],
        ),
        "kevin" => ("~Kevin.~", &[("", "again")]),
        "walk" => (
            "Walk? Friend, this island is *five* steps wide.",
            &[
                ("Then the cloud it is.", "mostly"),
                ("I like small walks.", "look"),
            ],
        ),
        "look" => (
            "Look all you like, the view is free! The grass is *two* *coins.*",
            &[
                ("Two coins? For grass?", "grass"),
                ("About that cloud…", "cloud"),
            ],
        ),
        "grass" => ("It's ~very~ good grass.", &[("", "again")]),
        _ => (
            "Anyway! Did you come for the ~noon~ ~cloud?~",
            &[
                ("The noon… cloud?", "cloud"),
                ("Just looking around.", "look"),
            ],
        ),
    }
}
