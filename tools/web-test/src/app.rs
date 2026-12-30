//! The game that `browser_app` drives: a form, and a button that counts.

use bevy::{
    input::{keyboard::KeyboardInput, mouse::MouseButtonInput},
    prelude::*,
    window::WindowFocused,
    winit::WinitSettings,
};
use bevy_html_ui::{
    Fonts, HtmlUiPlugin, PointerEvents, UiAction, UiDocument, UiDocumentReady, UiInstance,
    UiSources, limits::MAX_EXPRESSION_DEPTH,
};
use bevy_render::renderer::RenderAdapterInfo;
use serde_json::json;
use wasm_bindgen::prelude::*;

#[derive(Default, Resource, Reflect)]
struct Form {
    name: String,
    note: String,
    password: String,
}

/// Starts the game on the canvas that the CSS selector `canvas` matches.
#[wasm_bindgen]
pub fn app(canvas: String) {
    console_error_panic_hook::set_once();
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                canvas: Some(canvas),
                resolution: (480, 360).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(HtmlUiPlugin::default())
        .insert_resource(WinitSettings::desktop_app())
        .init_resource::<Form>()
        .init_resource::<Seen>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (game_keys, count_input, observe, check_document).chain(),
        )
        .run();
}

/// Checks the backend and the languages that the browser gives, and opens the
/// form.
fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut fonts: ResMut<Fonts>,
    gpu: Res<RenderAdapterInfo>,
) {
    assert_eq!(
        gpu.backend,
        if cfg!(feature = "webgpu") {
            wgpu::Backend::BrowserWebGpu
        } else {
            wgpu::Backend::Gl
        }
    );
    let preferred = bevy_html_ui::translation::os_languages();
    let browser = web_sys::window().unwrap().navigator().languages();
    assert_eq!(preferred.len() as u32, browser.length());
    for (tag, raw) in preferred.iter().zip(browser.iter()) {
        assert_eq!(tag.as_str(), raw.as_string().unwrap());
    }
    fonts.load(font_test_data::AHEM).unwrap();
    commands.spawn(Camera2d);
    commands.spawn((
        UiDocument::new(assets.load("form.html")),
        UiSources::new().resource::<Form>("form"),
    ));
}

/// What a game can do while a field has focus.
fn game_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut form: ResMut<Form>,
    mut docs: Query<&mut UiDocument>,
) {
    if keys.just_pressed(KeyCode::F8) {
        for mut doc in &mut docs {
            doc.visible = !doc.visible;
        }
    }
    if keys.just_pressed(KeyCode::F9) {
        *form = default();
    }
}

/// How often the game saw each kind of input.
#[derive(Default, Resource)]
struct Seen {
    clicks: usize,
    /// How often the window lost focus.
    losses: usize,
    presses: usize,
    releases: usize,
}

fn count_input(
    mut actions: MessageReader<UiAction>,
    mut focus: MessageReader<WindowFocused>,
    mut keys: MessageReader<KeyboardInput>,
    mut mouse: MessageReader<MouseButtonInput>,
    mut seen: ResMut<Seen>,
) {
    seen.clicks += actions.read().filter(|a| a.action.name == "hit").count();
    seen.losses += focus.read().filter(|f| !f.focused).count();
    seen.presses += keys.read().filter(|k| k.state.is_pressed()).count();
    seen.releases += mouse.read().filter(|m| !m.state.is_pressed()).count();
}

/// Publishes the state of the game to the page, as a global variable with the
/// name of the canvas's selector.
fn observe(
    buttons: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window>,
    docs: Query<&UiInstance>,
    form: Res<Form>,
    seen: Res<Seen>,
) {
    let Ok(doc) = docs.single() else { return };
    let Some(list) = doc.dom().element_by_id("list") else {
        return;
    };
    let window = windows.single().unwrap();
    let state = json!({
        "clicks":seen.clicks, "losses":seen.losses, "presses": seen.presses,
        "releases":seen.releases,
        "down": buttons.pressed(KeyCode::KeyA), "focused":window.focused,
        "name":form.name, "note":form.note, "password":form.password,
        "composing":doc.ime_field().is_some_and(|field| field.composing),
        "selection":doc.focused().and_then(|node|doc.dom().selection_range(node)),
        "scroll":doc.scroll_offset(list).map(|p|p.1),
        "blinks":doc.work().blinked,
    });
    js_sys::Reflect::set(
        &js_sys::global(),
        &window.canvas.as_ref().unwrap().into(),
        &js_sys::JSON::parse(&state.to_string()).unwrap(),
    )
    .unwrap();
}

/// Checks the parts of the document that are at the limits of depth, which
/// `browser_app::form` adds.
fn check_document(mut ready: MessageReader<UiDocumentReady>, docs: Query<&UiInstance>) {
    for event in ready.read() {
        let doc = docs.get(event.entity).unwrap();
        let dom = doc.dom();
        let deep = dom.element_by_id("deep").unwrap();
        assert_eq!(doc.style(deep).unwrap().pointer_events, PointerEvents::None);
        assert_eq!(
            dom.attribute(deep, "title").unwrap(),
            MAX_EXPRESSION_DEPTH.to_string()
        );
        let last = dom.element_by_id("box").unwrap();
        assert_eq!(doc.border_box(last).unwrap().width, 13.);
        assert!(doc.border_box(dom.first_child(last).unwrap()).is_none());
    }
}
