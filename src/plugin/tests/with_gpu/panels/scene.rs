//! Panels on meshes in the game's scene.

use super::super::support::*;
use crate::{UiDocument, UiInstance, UiTexture, UiTextures};
use bevy::{
    app::{App, Update},
    asset::{Assets, Handle},
    camera::{ClearColorConfig, RenderTarget},
    core_pipeline::tonemapping::Tonemapping,
    image::Image,
    prelude::{
        Camera, Camera2d, Camera3d, Color, Mesh, Mesh3d, MeshMaterial3d, Msaa, Rectangle,
        StandardMaterial, Transform,
    },
};
use bevy_ecs::prelude::*;
use glam::UVec2;

/// Replaces the camera by a 3D one that looks at a square with `texture`. Returns
/// the material of the square.
fn show_on_mesh(app: &mut App, texture: Handle<Image>) -> Handle<StandardMaterial> {
    let target = app.world().resource::<Target>();
    let (camera, handle) = (target.camera, target.handle.clone());
    let world = app.world_mut();
    world.despawn(camera);
    world.spawn((
        Camera3d::default(),
        RenderTarget::Image(handle.into()),
        Transform::from_xyz(0., 0., 2.),
        Msaa::Off,
        Tonemapping::None,
    ));
    let material = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color_texture: Some(texture),
            unlit: true,
            ..Default::default()
        });
    let mesh = world
        .resource_mut::<Assets<Mesh>>()
        .add(Rectangle::new(1., 1.));
    world.spawn((Mesh3d(mesh), MeshMaterial3d(material.clone())));
    material
}

#[test]
fn a_game_pass_after_draw_samples_the_new_panel_in_the_same_frame() {
    let folder = Folder::new("panel-pass");
    folder.write(
        "page.css",
        "body {margin:0} div {height:100vh; background:red}",
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 32, 32);
    let source = load(&mut app, "page.html");

    let entity = app
        .world_mut()
        .spawn(UiDocument::panel(source, UVec2::splat(8)))
        .id();
    let first = instance(&app, entity).panel_texture().unwrap();
    let material = show_on_mesh(&mut app, first.clone());
    run(&mut app);
    assert_eq!(picture(&app).at(16, 16), RED);
    app.add_systems(
        Update,
        move |mut instances: Query<(&UiDocument, &mut UiInstance)>| {
            let (doc, mut instance) = instances.get_mut(entity).unwrap();
            let color = if doc.size == Some(UVec2::splat(8)) {
                "lime"
            } else {
                "red"
            };
            let dom = instance.dom_mut();
            let first = dom.first_child(dom.body().unwrap()).unwrap();
            dom.set_style_property(first, "background", color).unwrap();
        },
    );
    run(&mut app);
    assert_eq!(first, instance(&app, entity).panel_texture().unwrap());
    assert_eq!(picture(&app).at(16, 16), GREEN);
    document_mut(&mut app, entity).size = Some(UVec2::splat(16));
    run(&mut app);
    let next = instance(&app, entity).panel_texture().unwrap();
    assert_ne!(first, next);
    assert_eq!(picture(&app).at(16, 16), GREEN);
    app.world_mut()
        .resource_mut::<Assets<StandardMaterial>>()
        .get_mut(&material)
        .unwrap()
        .base_color_texture = Some(next);
    run(&mut app);
    assert_eq!(picture(&app).at(16, 16), RED);
}

#[test]
fn a_mesh_shows_what_its_panel_became_while_the_device_was_lost() {
    let folder = Folder::new("panel-loss");
    folder.write("page.css", "body {margin:0} div {height:100vh}");
    folder.write("page.html", page("<div style=\"background: red\"></div>"));
    let mut app = ui_app(&folder, 32, 32);
    recover_from_losses(&mut app);
    let source = load(&mut app, "page.html");
    let entity = app
        .world_mut()
        .spawn(UiDocument::panel(source, UVec2::splat(8)))
        .id();
    let texture = instance(&app, entity).panel_texture().unwrap();
    show_on_mesh(&mut app, texture.clone());
    run(&mut app);
    assert_eq!(picture(&app).at(16, 16), RED);

    let old = lose_device(&app);
    // Changed while there is no device to draw it.
    set_style(&mut app, entity, "background", "lime");
    run_while(&mut app, |app| {
        render(app).device_tick == old || render(app).draws == 0
    });
    for _ in 0..3 {
        run(&mut app);
    }
    assert_eq!(instance(&app, entity).panel_texture(), Some(texture));
    assert_eq!(render(&app).draws, 1);
    assert_eq!(picture(&app).at(16, 16), GREEN);
}

#[test]
fn a_panel_on_a_mesh_and_a_cameras_texture_show_their_own_frame_in_pipelined_rendering() {
    /// The red of the panel and of what the camera draws, which grows each frame.
    #[derive(Resource, Default)]
    struct Frame(u8);

    /// The camera that draws into the texture `t`.
    #[derive(Component)]
    struct Filmed;

    let folder = Folder::new("panel-pipelined");
    folder.write(
        "page.css",
        "body {margin:0} div {height:100vh} img {display:block}",
    );
    folder.write("page.html", page("<div></div>"));
    folder.write("over.html", page("<img src=\"texture:t\">"));
    let mut app = AppBuilder::new(&folder, 16, 16).pipelined().build();
    let (source, over) = (load(&mut app, "page.html"), load(&mut app, "over.html"));
    let film = target_image(&mut app, 4, 16);
    app.world_mut()
        .resource_mut::<UiTextures>()
        .set("t", UiTexture::new(film.clone()));
    app.world_mut().spawn((
        Filmed,
        Camera2d,
        RenderTarget::Image(film.into()),
        Msaa::Off,
        Tonemapping::None,
    ));
    let entity = app
        .world_mut()
        .spawn(UiDocument::panel(source, UVec2::splat(8)))
        .id();
    let texture = instance(&app, entity).panel_texture().unwrap();
    show_on_mesh(&mut app, texture);
    show(&mut app, UiDocument::new(over));
    app.init_resource::<Frame>()
        .init_resource::<Screenshots>()
        .add_systems(
            Update,
            move |mut frame: ResMut<Frame>,
                  target: Res<Target>,
                  mut panels: Query<&mut UiInstance>,
                  mut camera: Single<&mut Camera, With<Filmed>>,
                  mut commands: Commands| {
                frame.0 += 10;
                camera.clear_color = ClearColorConfig::Custom(Color::srgb_u8(frame.0, 0, 0));
                let mut panel = panels.get_mut(entity).unwrap();
                let dom = panel.dom_mut();
                let div = dom.first_child(dom.body().unwrap()).unwrap();
                let color = format!("rgb({}, 0, 0)", frame.0);
                dom.set_style_property(div, "background", &color).unwrap();
                take_screenshot(&mut commands, &target);
            },
        );
    let captured = run_and_collect_screenshots(&mut app);
    assert!(captured.len() > 10, "{}", captured.len());
    let mut last = 0;
    for image in captured {
        // The screen document's texture at the left, the mesh in the middle.
        let [film, panel] = [1, 8].map(|x| image[(8 * 16 + x) * 4]);
        assert!(
            film > last && panel.abs_diff(film) <= 1,
            "{film} {panel} after {last}"
        );
        last = film;
    }
}
