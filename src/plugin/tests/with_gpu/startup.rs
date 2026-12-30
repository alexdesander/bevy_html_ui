//! Apps without a renderer, a surface or a window, and one with a real window.

use super::support::*;
use crate::{
    Font, HtmlUiPlugin, UiDocument, UiFormatters, UiInstance, test_support::log::warnings,
};
use bevy::{
    app::{App, Startup, Update},
    asset::{AssetPlugin, AssetServer, Assets},
    log::LogPlugin,
    prelude::{Camera2d, ClearColor, Color, DefaultPlugins, MinimalPlugins, PluginGroup},
    window::{PrimaryWindow, Window},
    winit::WinitPlugin,
};
use bevy_ecs::prelude::*;
use bevy_render::{
    RenderPlugin,
    settings::{RenderCreation, WgpuSettings},
    view::screenshot::{Screenshot, save_to_disk},
};

#[test]
fn minimal_app_warns_once_and_runs() {
    let count = warnings(|| {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, HtmlUiPlugin::default()));
        app.update();
        assert!(!app.world().contains_resource::<UiFormatters>());
    });
    assert_eq!(count, 1);
}

#[test]
fn an_app_without_a_graphics_backend_warns_once_and_runs() {
    let count = warnings(|| {
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .build()
                .disable::<WinitPlugin>()
                .disable::<LogPlugin>()
                .set(RenderPlugin {
                    render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                        backends: None,
                        ..Default::default()
                    })),
                    ..Default::default()
                }),
        );
        app.add_plugins(HtmlUiPlugin::default());
        app.finish();
        app.cleanup();
        app.update();
        assert!(!app.world().contains_resource::<HtmlUiPlugin>());
    });
    assert_eq!(count, 1);
}

#[test]
fn a_window_without_a_surface_lays_its_documents_out_and_one_that_closes_breaks_nothing() {
    let folder = Folder::new("no-surface");
    folder.write("page.css", format!("{BASE} div {{ height: 50vh }}"));
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    app.world_mut().remove_resource::<Target>();
    let entity = show_page(&mut app);
    assert_eq!(instance(&app, entity).viewport_size().to_array(), [0., 0.]);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.world_mut().spawn(Camera2d);
    for (width, height, scale) in [(800, 600, 1.), (300, 200, 2.), (0, 0, 2.), (64, 32, 0.5)] {
        let mut window = app.world_mut().get_mut::<Window>(window).unwrap();
        window.resolution.set_scale_factor(scale);
        window.resolution.set_physical_resolution(width, height);
        run(&mut app);
        let size = [width as f32 / scale, height as f32 / scale];
        let live = instance(&app, entity);
        assert_eq!(live.viewport_size().to_array(), size);
        assert_eq!(live.content_size(), (size[0], size[1]));
        run(&mut app);
        assert!(!instance(&app, entity).state.shows);
    }
    app.world_mut().despawn(window);
    run(&mut app);
    run(&mut app);
    assert_eq!(instance(&app, entity).viewport_size().to_array(), [0., 0.]);
    assert_eq!(passes(&app), (0, 0));
}

#[test]
#[ignore = "requires a private Wayland display and UI_TEST_FONT pointing at a Latin TTF"]
fn windowed_screen_document() {
    let folder = Folder::new("window");
    let file = std::env::var_os("UI_TEST_FONT").unwrap();
    folder.write("display.ttf", std::fs::read(file).unwrap());
    folder.write(
        "page.html",
        page(
            r#"
        <section>
            <div class="tag">ORBITAL SURVEY &nbsp; / &nbsp; 07</div>
            <h1>Kepler Basin</h1>
            <div class="subtitle">Mapping the outer ridge</div>
            <div class="track"><div class="fill"></div></div>
            <div class="row"><span>Survey progress</span><span class="value">72 %</span></div>
        </section>"#,
        ),
    );
    folder.write(
        "page.css",
        r#"
        @font-face { font-family: Display; src: url(display.ttf) }
        body { margin: 0; height: 100vh; display: flex; align-items: center;
            justify-content: center; color: white; font: 24px Display }
        section { background: #102037; border: 2px solid #37546b; padding: 56px;
            border-radius: 32px; width: 580px; box-shadow: 0 20px 60px #06182880 }
        .tag { color: #ffba79; font-size: 19px; letter-spacing: 3px }
        h1 { margin: 24px 0 4px; font: 72px Display }
        .subtitle { color: #b7cadd; font-size: 28px }
        .track { margin: 50px 0 18px; background: #263f56; border-radius: 8px }
        .fill { height: 14px; width: 72%; background: #6de5cc; border-radius: 8px }
        .row { display: flex; justify-content: space-between }
        .value { color: #6de5cc }
    "#,
    );
    std::fs::create_dir_all("target/shots").unwrap();
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WinitPlugin {
                    run_on_any_thread: true,
                })
                .set(AssetPlugin {
                    file_path: folder.0.to_string_lossy().into_owned(),
                    watch_for_changes_override: Some(false),
                    ..Default::default()
                }),
        )
        .add_plugins(HtmlUiPlugin::default())
        .insert_resource(ClearColor(Color::srgb(0.10, 0.22, 0.30)))
        .add_systems(
            Startup,
            |mut commands: Commands, assets: Res<AssetServer>| {
                commands.spawn(Camera2d);
                commands.spawn(UiDocument::new(assets.load("page.html")));
            },
        )
        .add_systems(
            Update,
            |mut commands: Commands,
             documents: Query<&UiInstance>,
             fonts: Res<Assets<Font>>,
             mut saved: Local<bool>| {
                if !*saved && !fonts.is_empty() && documents.iter().any(|d| d.state.shows) {
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk("target/shots/m3-bevy.png"));
                    *saved = true;
                }
            },
        )
        .run();
}
