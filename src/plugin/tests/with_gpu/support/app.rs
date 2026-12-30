use super::{Target, passes, target_image};
#[cfg(feature = "fluent")]
use crate::translation::{Languages, TranslationPlugin};
use crate::{HtmlUiPlugin, UiDocumentReady, plugin::tests::support::Folder};
use bevy::{
    app::{PluginGroupBuilder, PluginsState},
    asset::AssetPlugin,
    camera::RenderTarget,
    core_pipeline::tonemapping::Tonemapping,
    log::LogPlugin,
    prelude::{App, Camera2d, ClearColor, Color, DefaultPlugins, Msaa, PluginGroup, Update},
    time::TimeUpdateStrategy,
    window::{ExitCondition, RequestRedraw, WindowPlugin},
    winit::WinitPlugin,
};
use bevy_ecs::prelude::*;
use bevy_render::{
    RenderPlugin, error_handler::RenderErrorHandler, pipelined_rendering::PipelinedRenderingPlugin,
};
use glam::UVec2;
use std::time::{Duration, Instant};

/// How long a test waits for files, the GPU or a condition.
pub(crate) const PATIENCE: Duration = Duration::from_secs(15);

/// The documents that were announced with [`UiDocumentReady`], in that order.
///
/// It is filled in `Update`, so an announcement is here a frame later.
#[derive(Resource, Default)]
pub(crate) struct Ready(pub(crate) Vec<Entity>);

/// Builds an app that draws with Bevy's default plugins and this one, but without
/// a window. A 2D camera draws into the [`Target`], over [`BLUE`](super::BLUE).
///
/// Each frame takes 16 ms. An error of the renderer fails the test.
pub(crate) struct AppBuilder<'a> {
    folder: &'a Folder,
    width: u32,
    height: u32,
    plugin: HtmlUiPlugin,
    watch: bool,
    pipelined: bool,
    #[cfg(feature = "fluent")]
    translations: Option<(TranslationPlugin, bool)>,
    more_plugins: fn(PluginGroupBuilder) -> PluginGroupBuilder,
}

impl<'a> AppBuilder<'a> {
    /// An app with the assets of `folder`, whose picture has `width` by `height` pixels.
    pub(crate) fn new(folder: &'a Folder, width: u32, height: u32) -> Self {
        Self {
            folder,
            width,
            height,
            plugin: HtmlUiPlugin::default(),
            watch: false,
            pipelined: false,
            #[cfg(feature = "fluent")]
            translations: None,
            more_plugins: |plugins| plugins,
        }
    }

    /// Sets the settings of the UI.
    pub(crate) fn plugin(self, plugin: HtmlUiPlugin) -> Self {
        Self { plugin, ..self }
    }

    /// Reloads files when they change.
    pub(crate) fn watch(self) -> Self {
        Self {
            watch: true,
            ..self
        }
    }

    /// Runs the render app on a thread of its own, as Bevy does by default. The
    /// test cannot look into it then, but only take screenshots.
    pub(crate) fn pipelined(self) -> Self {
        Self {
            pipelined: true,
            ..self
        }
    }

    /// Adds the translations, before the plugin of the UI or after it.
    #[cfg(feature = "fluent")]
    pub(crate) fn translations(self, plugin: TranslationPlugin, before_the_ui: bool) -> Self {
        Self {
            translations: Some((plugin, before_the_ui)),
            ..self
        }
    }

    /// Changes the plugins of Bevy.
    #[cfg(feature = "picking")]
    pub(crate) fn plugins(self, more: fn(PluginGroupBuilder) -> PluginGroupBuilder) -> Self {
        Self {
            more_plugins: more,
            ..self
        }
    }

    /// Builds the app and runs its first frame.
    pub(crate) fn build(self) -> App {
        let mut app = App::new();
        app.add_plugins(self.bevy_plugins());
        #[cfg(feature = "fluent")]
        if let Some((translations, true)) = &self.translations {
            app.add_plugins(translations.clone());
        }
        app.add_plugins(self.plugin);
        #[cfg(feature = "fluent")]
        if let Some((translations, false)) = self.translations {
            app.add_plugins(translations);
        }
        app.insert_resource(RenderErrorHandler(|error, _, _| panic!("{error:?}")))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                16,
            )))
            .insert_resource(ClearColor(Color::srgb(0., 0., 1.)))
            .init_resource::<Ready>()
            .add_systems(
                Update,
                |mut reader: MessageReader<UiDocumentReady>, mut ready: ResMut<Ready>| {
                    ready.0.extend(reader.read().map(|message| message.entity))
                },
            );
        while app.plugins_state() == PluginsState::Adding {
            bevy::tasks::tick_global_task_pools_on_main_thread();
        }
        app.finish();
        app.cleanup();
        spawn_target(&mut app, self.width, self.height);
        run(&mut app);
        app
    }

    fn bevy_plugins(&self) -> PluginGroupBuilder {
        let mut plugins = DefaultPlugins.build();
        if !self.pipelined {
            plugins = plugins.disable::<PipelinedRenderingPlugin>();
        }
        (self.more_plugins)(plugins)
            .disable::<WinitPlugin>()
            .disable::<LogPlugin>()
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..Default::default()
            })
            .set(AssetPlugin {
                file_path: self.folder.0.to_string_lossy().into_owned(),
                watch_for_changes_override: Some(self.watch),
                ..Default::default()
            })
            .set(RenderPlugin {
                synchronous_pipeline_compilation: true,
                ..Default::default()
            })
    }
}

/// Creates the [`Target`] and a camera that draws into it.
fn spawn_target(app: &mut App, width: u32, height: u32) {
    let handle = target_image(app, width, height);
    let camera = app
        .world_mut()
        .spawn((
            Camera2d,
            RenderTarget::Image(handle.clone().into()),
            Msaa::Off,
            Tonemapping::None,
        ))
        .id();
    app.insert_resource(Target {
        handle,
        size: UVec2::new(width, height),
        scale: 1.,
        camera,
    });
}

/// Builds an app with the defaults of [`AppBuilder`].
pub(crate) fn ui_app(folder: &Folder, width: u32, height: u32) -> App {
    AppBuilder::new(folder, width, height).build()
}

/// A plugin with `languages`, which starts in English.
#[cfg(feature = "fluent")]
pub(crate) fn in_english(languages: Languages) -> TranslationPlugin {
    TranslationPlugin {
        languages: Some(languages),
        language: Some("en".into()),
        ..Default::default()
    }
}

/// Runs a frame.
pub(crate) fn run(app: &mut App) {
    app.update();
}

/// Runs frames until `done`, and none if it is already.
pub(crate) fn run_until(app: &mut App, done: impl Fn(&World) -> bool) {
    run_while(app, |app| !done(app.world()));
}

/// Runs frames while `waits`. It can look into the render app too.
pub(crate) fn run_while(app: &mut App, waits: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while waits(app) {
        assert!(start.elapsed() < PATIENCE, "passes {:?}", passes(app));
        run(app);
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A function that counts the requests for another frame since its last call.
pub(crate) fn redraw_requests(app: &App) -> impl FnMut(&App) -> usize + use<> {
    let messages = app.world().resource::<Messages<RequestRedraw>>();
    let mut cursor = messages.get_cursor_current();
    move |app| cursor.read(app.world().resource()).count()
}
