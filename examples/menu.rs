//! The title menu of a game, with pages that fade into each other.
//!
//! Use the mouse, or Tab, Enter and Escape. Turn on night sailing in the
//! settings, then set sail. The document is `examples/assets/ui/menu.html`.

use bevy::prelude::*;
use bevy_html_ui::{HtmlUiPlugin, Nav, UiAction, UiDocument, UiNavigate, UiSources};

#[derive(Reflect, Default)]
enum Page {
    #[default]
    Title,
    Settings,
    Confirm,
    Voyage,
}

/// What the document shows and changes, as `menu`. Its checkboxes write into
/// the two flags.
#[derive(Resource, Reflect, Default)]
struct Menu {
    page: Page,
    night: bool,
    hide_hints: bool,
}

impl Menu {
    /// Turns to the page that `action` leads to. Returns whether there is one.
    fn turn_page(&mut self, action: &str) -> bool {
        self.page = match (&self.page, action) {
            (Page::Title, "settings") => Page::Settings,
            (Page::Title, "depart") => Page::Confirm,
            (Page::Confirm, "sail") => Page::Voyage,
            (Page::Settings | Page::Confirm | Page::Voyage, "back") => Page::Title,
            _ => return false,
        };
        true
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            file_path: "examples/assets".into(),
            ..default()
        }))
        .add_plugins(HtmlUiPlugin::default())
        .init_resource::<Menu>()
        .add_systems(Startup, setup)
        .add_systems(Update, turn_pages)
        .run();
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(Camera2d);
    commands.spawn((
        UiDocument::new(assets.load("ui/menu.html")),
        UiSources::new().resource::<Menu>("menu"),
    ));
}

/// Handles the `data-on-*` actions of the document.
fn turn_pages(
    mut actions: MessageReader<UiAction>,
    mut menu: ResMut<Menu>,
    mut navigation: MessageWriter<UiNavigate>,
) {
    for UiAction { action, .. } in actions.read() {
        if menu.turn_page(&action.name) {
            // The old page is disabled while it fades out, so this focuses the
            // first control of the new one.
            navigation.write(UiNavigate(Nav::Next));
        }
    }
}
