//! Documents over what the cameras draw.

use super::support::*;
use crate::{UiDocument, test_support::Random};
use bevy::{
    app::App,
    asset::Handle,
    camera::{CameraOutputMode, ClearColorConfig, CompositingSpace, Hdr, RenderTarget, Viewport},
    core_pipeline::tonemapping::Tonemapping,
    image::Image,
    prelude::{
        BackgroundColor, Camera, Camera2d, Camera3d, ClearColor, Color, Msaa, Node, UiTargetCamera,
        percent,
    },
};
use bevy_ecs::prelude::*;
use glam::UVec2;
use wgpu::BlendState;

#[test]
fn half_transparent_ui_blends_over_the_picture_in_srgb_space_with_and_without_multisampling() {
    let folder = Folder::new("camera");
    folder.write("page.css", "html {background:rgba(200,100,50,0.5)}");
    folder.write("page.html", page(""));
    let mut app = ui_app(&folder, 64, 32);
    show_page(&mut app);
    let mut camera = app.world().resource::<Target>().camera;
    for three in [false, true] {
        if three {
            app.world_mut().despawn(camera);
            let handle = app.world().resource::<Target>().handle.clone();
            camera = app
                .world_mut()
                .spawn((Camera3d::default(), RenderTarget::Image(handle.into())))
                .id();
        }
        for hdr in [false, true] {
            for msaa in [Msaa::Off, Msaa::Sample4] {
                for space in [CompositingSpace::Srgb, CompositingSpace::Oklab] {
                    let mut entity = app.world_mut().entity_mut(camera);
                    if hdr {
                        entity.insert(Hdr);
                    } else {
                        entity.remove::<Hdr>();
                    }
                    entity.insert((msaa, space, Tonemapping::None));
                    run(&mut app);
                    let color = picture(&app).at(5, 5);
                    assert!(
                        near(color, [100, 50, 152, 255]),
                        "{three} {hdr} {msaa:?} {space:?} {color:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_pictures_alpha_is_composited_under_the_documents() {
    let folder = Folder::new("alpha");
    folder.write(
        "page.css",
        format!(
            "{BASE} html {{ background: transparent }} \
             div {{ height: 2px; background: rgba(255, 0, 0, 0.5) }}"
        ),
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 4, 4);
    app.insert_resource(ClearColor(Color::srgba(0., 0., 1., 0.)));
    show_page(&mut app);
    let image = picture(&app);
    assert!(
        near(image.at(1, 0), [128, 0, 127, 128]),
        "{:?}",
        image.at(1, 0)
    );
    assert_eq!(image.at(1, 3), [0, 0, 255, 0]);
}

#[test]
fn stacked_and_split_cameras_cover_the_window_once() {
    let folder = Folder::new("cameras");
    folder.write("page.css", "html{background:rgba(200,100,50,0.5)}");
    folder.write("page.html", page(""));
    let mut app = ui_app(&folder, 64, 32);
    show_page(&mut app);
    let target = app.world().resource::<Target>();
    let first = target.camera;
    let handle = target.handle.clone();
    for (three, msaa) in [
        (true, Msaa::Sample4),
        (false, Msaa::Off),
        (false, Msaa::Sample4),
    ] {
        // The 2D pipeline shares depth across cameras on one target.
        let mut bottom = app.world_mut().entity_mut(first);
        bottom
            .remove::<Hdr>()
            .insert(if three { Msaa::Off } else { msaa })
            .get_mut::<Camera>()
            .unwrap()
            .viewport = None;
        let second = app
            .world_mut()
            .spawn((
                Camera {
                    order: 1,
                    clear_color: ClearColorConfig::Custom(Color::srgb(1., 0., 0.)),
                    output_mode: CameraOutputMode::Write {
                        blend_state: None,
                        clear_color: ClearColorConfig::None,
                    },
                    ..Default::default()
                },
                RenderTarget::Image(handle.clone().into()),
                Hdr,
                Tonemapping::None,
                msaa,
            ))
            .id();
        let mut top = app.world_mut().entity_mut(second);
        if three {
            top.insert(Camera3d::default());
        } else {
            top.insert(Camera2d);
        }
        run(&mut app);
        let color = picture(&app).at(1, 1);
        assert!(near(color, [227, 50, 25, 255]), "{color:?}");
        for (camera, x) in [(first, 0), (second, 32)] {
            app.world_mut().get_mut::<Camera>(camera).unwrap().viewport = Some(Viewport {
                physical_position: UVec2::new(x, 0),
                physical_size: UVec2::splat(32),
                ..Default::default()
            });
        }
        for (a, b) in [(false, true), (true, false), (true, true), (false, false)] {
            if !three && a == b {
                continue;
            }
            for (entity, hdr) in [(first, a), (second, b)] {
                let mut camera = app.world_mut().entity_mut(entity);
                if hdr {
                    camera.insert(Hdr);
                } else {
                    camera.remove::<Hdr>();
                }
            }
            run(&mut app);
            let image = picture(&app);
            for x in 0..64 {
                let color = image.at(x, 16);
                let expected = if x < 32 {
                    [100, 50, 152, 255]
                } else {
                    [227, 50, 25, 255]
                };
                assert!(near(color, expected), "HDR {a}/{b} at {x} got {color:?}");
            }
        }
        app.world_mut().despawn(second);
    }
    assert_eq!(passes(&app), (1, 12));
}

/// A camera of a random step.
#[derive(Debug)]
struct RandomCamera {
    camera: Camera,
    look: (Msaa, Tonemapping, CompositingSpace),
    three: bool,
    hdr: bool,
}

impl RandomCamera {
    /// Draws the settings of a camera. A 2D one uses `flat`, because the 2D
    /// pipeline shares the depth of all cameras on one target.
    fn new(random: &mut Random, order: isize, flat: Msaa) -> Self {
        let [r, g, b] = std::array::from_fn(|_| random.below(256) as u8);
        let color = Color::srgba_u8(r, g, b, [255, 255, 120][random.below(3)]);
        let viewport = (random.below(2) == 1).then(|| {
            let at = UVec2::new(random.below(24) as u32, random.below(8) as u32);
            let room = UVec2::new(32, 16) - at;
            Viewport {
                physical_position: at,
                physical_size: UVec2::new(
                    1 + random.below(room.x as usize) as u32,
                    1 + random.below(room.y as usize) as u32,
                ),
                ..Default::default()
            }
        });
        let output_mode = match random.below(6) {
            0 => CameraOutputMode::Skip,
            kind => CameraOutputMode::Write {
                blend_state: [
                    None,
                    Some(BlendState::ALPHA_BLENDING),
                    Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                ][kind % 3],
                clear_color: ClearColorConfig::Default,
            },
        };
        let three = random.below(2) == 1;
        let hdr = random.below(2) == 1;
        let look = (
            if three {
                [Msaa::Off, Msaa::Sample4][random.below(2)]
            } else {
                flat
            },
            [
                Tonemapping::None,
                Tonemapping::Reinhard,
                Tonemapping::AcesFitted,
            ][random.below(3)],
            // Oklab needs an HDR texture.
            [
                CompositingSpace::Srgb,
                CompositingSpace::Linear,
                CompositingSpace::Oklab,
            ][random.below(if hdr { 3 } else { 2 })],
        );
        let camera = Camera {
            order,
            viewport,
            output_mode,
            clear_color: ClearColorConfig::Custom(color),
            ..Default::default()
        };
        Self {
            camera,
            look,
            three,
            hdr,
        }
    }

    /// Whether the camera writes what it drew into the target.
    fn writes(&self) -> bool {
        !matches!(self.camera.output_mode, CameraOutputMode::Skip)
    }

    /// Spawns the camera on `target`.
    fn spawn(&self, app: &mut App, target: Handle<Image>) -> Entity {
        let place = RenderTarget::Image(target.into());
        let mut entity = app
            .world_mut()
            .spawn((self.camera.clone(), place, self.look));
        if self.three {
            entity.insert(Camera3d::default());
        } else {
            entity.insert(Camera2d);
        }
        if self.hdr {
            entity.insert(Hdr);
        }
        entity.id()
    }
}

#[test]
fn whatever_random_cameras_compose_is_the_picture_under_a_document() {
    let folder = Folder::new("random-cameras");
    folder.write(
        "page.css",
        "body{margin:0}div{width:16px;height:16px;background:rgba(200,100,50,0.5)}",
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 32, 16);
    let document = show_page(&mut app);
    let target = app.world().resource::<Target>();
    let handle = target.handle.clone();
    let camera = target.camera;
    app.world_mut().despawn(camera);
    let mut random = Random::new(11);
    let mut varied = 0;
    for step in 0..60 {
        let flat = [Msaa::Off, Msaa::Sample4][random.below(2)];
        let cameras: Vec<_> = (0..1 + random.below(3) as isize)
            .map(|order| RandomCamera::new(&mut random, order, flat))
            .collect();
        let writes = cameras.iter().any(RandomCamera::writes);
        let spawned: Vec<_> = cameras
            .iter()
            .map(|camera| camera.spawn(&mut app, handle.clone()))
            .collect();

        document_mut(&mut app, document).visible = false;
        run(&mut app);
        let scene = picture(&app);
        let composites = passes(&app).1;
        document_mut(&mut app, document).visible = true;
        run(&mut app);
        assert_eq!(passes(&app).1 - composites, usize::from(writes));
        let shown = picture(&app);
        for (x, y) in (0..16).flat_map(|y| (0..32).map(move |x| (x, y))) {
            let below = scene.at(x, y);
            let expected = if x < 16 && writes {
                under(below, [100, 50, 25, 128])
            } else {
                below
            };
            assert!(
                near(shown.at(x, y), expected),
                "step {step} at {x} {y}: {:?} over {below:?}\n{cameras:#?}",
                shown.at(x, y)
            );
        }
        let first = scene.at(0, 0);
        varied += usize::from(!scene.wrong(|_, _| first).is_empty());
        for camera in spawned {
            app.world_mut().despawn(camera);
        }
    }
    assert!(varied > 20, "{varied}");
    assert_eq!(passes(&app).0, 1, "the document is never drawn again");
}

#[test]
fn screen_documents_draw_above_bevy_ui() {
    let folder = Folder::new("bevy-ui");
    folder.write(
        "page.css",
        "body{margin:0} div{background:red;width:16px;height:16px}",
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 32, 32);
    let camera = app.world().resource::<Target>().camera;
    app.world_mut().spawn((
        UiTargetCamera(camera),
        Node {
            width: percent(100),
            height: percent(100),
            ..Default::default()
        },
        BackgroundColor(Color::srgb(0., 1., 0.)),
    ));
    let entity = show_page(&mut app);
    run_until_shown(&mut app, entity);
    let image = picture(&app);
    assert_eq!(image.at(6, 6), RED);
    assert_eq!(image.at(24, 24), GREEN);
}

#[test]
fn documents_share_the_textures_of_groups_which_follow_the_window_and_leave_out_hidden_ones() {
    let folder = Folder::new("groups");
    folder.write(
        "page.css",
        format!(
            "{BASE} div {{ height: 100vh; opacity: 0.5; color: rgb(0, 0, 255); \
             background: rgb(255, 0, 0); border: 0 solid; border-left-width: 2px }}"
        ),
    );
    folder.write("page.html", page("<div></div>"));
    folder.write(
        "small.css",
        format!("{BASE} p {{ margin: 0; opacity: 0.5 }}"),
    );
    folder.write("small.html", page_with(&["small.css"], "<p>x</p>"));
    let mut app = ui_app(&folder, 32, 16);
    let (large, small) = (load(&mut app, "page.html"), load(&mut app, "small.html"));
    let surfaces = |app: &App| render(app).groups.surfaces();
    let shown_small = show(&mut app, UiDocument::new(small));
    assert!(render(&app).texture(shown_small).is_some());
    let alone = surfaces(&app);
    assert!(
        alone[0].is_some_and(|(width, height)| width < 32 && height < 16),
        "{alone:?}"
    );

    // A hidden document needs no texture until it is shown.
    let hidden = UiDocument {
        visible: false,
        ..UiDocument::new(large)
    };
    let entity = show(&mut app, hidden);
    run(&mut app);
    assert!(instance(&app, entity).encoded.is_some());
    assert_eq!(surfaces(&app), alone);
    document_mut(&mut app, entity).visible = true;
    run(&mut app);
    assert_eq!(surfaces(&app), [Some((32, 16))]);
    let image = drawn(&app, entity);
    assert!(
        near(image.at(20, 8), [128, 0, 0, 128]),
        "{:?}",
        image.at(20, 8)
    );
    assert!(
        near(image.at(1, 8), [0, 0, 128, 128]),
        "{:?}",
        image.at(1, 8)
    );

    // Both follow the window in one frame, to a larger size and to a smaller one.
    for (width, height) in [(48, 20), (16, 12)] {
        resize(&mut app, width, height);
        run(&mut app);
        for entity in [entity, shown_small] {
            let texture = render(&app).texture(entity).unwrap();
            assert_eq!((texture.width(), texture.height()), (width, height));
        }
        let image = drawn(&app, entity);
        assert!(near(image.at(10, 8), [128, 0, 0, 128]), "{width}");
        let image = drawn(&app, shown_small);
        assert!(near(image.at(3, 3), [0, 0, 0, 128]), "{width}");
    }
    assert_eq!(surfaces(&app), [Some((48, 20))]);
    // While nothing is drawn, the textures go after 120 frames.
    for _ in 0..2 * 120 {
        run(&mut app);
    }
    assert_eq!(surfaces(&app), [None]);
    document_mut(&mut app, entity).scale = Some(2.0);
    run(&mut app);
    assert_eq!(surfaces(&app), [Some((16, 12))]);
}
