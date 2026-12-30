//! Changes show in the frame they are made in, on the screen and in screenshots.

use super::support::*;
use crate::{UiDocument, UiInstance, plugin::render_app::composite};
use bevy::{
    app::{App, PostUpdate, Update},
    prelude::{ClearColor, Color},
    transform::TransformSystems,
};
use bevy_ecs::prelude::*;
use bevy_render::{
    Render, RenderApp,
    view::screenshot::{Screenshot, ScreenshotCaptured},
};

#[test]
fn the_overlay_is_reused_and_both_update_stages_show_in_that_frame() {
    let folder = Folder::new("order");
    folder.write(
        "page.css",
        "body{margin:0}div{width:8px;height:8px;background:red}",
    );
    folder.write("page.html", page("<div id='box'></div>"));
    let mut app = ui_app(&folder, 16, 8);
    let source = load(&mut app, "page.html");
    show(&mut app, UiDocument::new(source.clone()));
    let top = show(&mut app, UiDocument::new(source));
    let work = |app: &App| {
        let ui = render(app);
        (ui.draws, ui.uploads, ui.compositor.overlays)
    };
    assert_eq!(work(&app), (2, 2, 1));
    run(&mut app);
    assert_eq!(work(&app), (2, 2, 1));
    assert_eq!(picture(&app).at(5, 5), RED);
    app.add_systems(Update, move |mut docs: Query<&mut UiInstance>| {
        let mut doc = docs.get_mut(top).unwrap();
        let id = doc.dom().element_by_id("box").unwrap();
        doc.dom_mut()
            .set_style_property(id, "background", "lime")
            .unwrap();
    });
    run(&mut app);
    assert_eq!(picture(&app).at(5, 5), GREEN);
    assert_eq!(work(&app), (3, 3, 2));
    app.add_systems(
        PostUpdate,
        (move |mut docs: Query<&mut UiInstance>| {
            let mut doc = docs.get_mut(top).unwrap();
            let id = doc.dom().element_by_id("box").unwrap();
            doc.dom_mut()
                .set_style_property(id, "width", "16px")
                .unwrap();
        })
        .after(TransformSystems::Propagate),
    );
    run(&mut app);
    assert_eq!(picture(&app).at(13, 5), GREEN);
    assert_eq!(work(&app), (4, 4, 3));
}

#[test]
fn both_update_stages_show_with_the_cameras_of_their_frame_in_pipelined_rendering() {
    /// The red of the clear color and of both boxes, which grows each frame.
    #[derive(Resource, Default)]
    struct Frame(u8);

    let folder = Folder::new("pipelined");
    folder.write(
        "page.css",
        "body{margin:0}div{position:absolute;width:4px;height:8px}#b{left:4px}",
    );
    folder.write("page.html", page("<div id='a'></div><div id='b'></div>"));
    let mut app = AppBuilder::new(&folder, 16, 8).pipelined().build();
    show_page(&mut app);
    let paint = |id: &'static str| {
        move |frame: Res<Frame>, mut documents: Query<&mut UiInstance>| {
            let mut document = documents.single_mut().unwrap();
            let node = document.dom().element_by_id(id).unwrap();
            let color = format!("rgb({}, 0, 0)", frame.0);
            document
                .dom_mut()
                .set_style_property(node, "background", &color)
                .unwrap();
        }
    };
    app.init_resource::<Frame>()
        .init_resource::<Screenshots>()
        .add_systems(
            Update,
            (
                |mut frame: ResMut<Frame>,
                 mut clear: ResMut<ClearColor>,
                 target: Res<Target>,
                 mut commands: Commands| {
                    frame.0 += 10;
                    clear.0 = Color::srgb_u8(frame.0, 0, 0);
                    take_screenshot(&mut commands, &target);
                },
                paint("a"),
            )
                .chain(),
        )
        .add_systems(PostUpdate, paint("b").after(TransformSystems::Propagate));
    let captured = run_and_collect_screenshots(&mut app);
    assert!(captured.len() > 10, "{}", captured.len());
    let mut last = 0;
    for image in captured {
        // A row goes through both boxes and what the camera cleared.
        let [a, b, camera] = [2, 6, 12].map(|x| image[x * 4]);
        assert!(
            camera > last && a.abs_diff(camera) <= 1 && b.abs_diff(camera) <= 1,
            "{a} {b} {camera} after {last}"
        );
        last = camera;
    }
}

#[test]
fn screenshot_includes_the_overlay_in_both_preparation_orders() {
    #[derive(Resource, Default)]
    struct Captured(Option<Vec<u8>>);
    let folder = Folder::new("screenshots");
    folder.write("page.css", "html{background:rgba(200,100,50,0.5)}");
    folder.write("page.html", page(""));
    for before in [true, false] {
        let mut app = ui_app(&folder, 64, 32);
        show_page(&mut app);
        let schedule = app.sub_app_mut(RenderApp).get_schedule_mut(Render).unwrap();
        let screenshot = schedule
            .systems()
            .unwrap()
            .find(|(_, s)| s.name().contains("prepare_screenshots"))
            .unwrap()
            .1
            .default_system_sets()[0];
        if before {
            schedule.add_systems((|| {}).after(screenshot).before(composite::prepare));
        } else {
            schedule.add_systems((|| {}).before(screenshot).after(composite::prepare));
        }
        app.init_resource::<Captured>();
        let target = app.world().resource::<Target>().handle.clone();
        app.world_mut().spawn(Screenshot::image(target)).observe(
            |event: On<ScreenshotCaptured>, mut captured: ResMut<Captured>| {
                captured.0 = event.image.data.clone();
            },
        );
        run_until(&mut app, |world| world.resource::<Captured>().0.is_some());
        let bytes = app.world().resource::<Captured>().0.as_ref().unwrap();
        assert!(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| near(*pixel, [100, 50, 152, 255]))
        );
        assert_eq!(render(&app).compositor.copied, !before);
    }
}
