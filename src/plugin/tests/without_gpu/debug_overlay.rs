//! The debug overlay: its shortcuts, what it inspects, and its texts.

use super::support::*;
use crate::{
    EventKind, HtmlUiPlugin, Modifiers, NodeId, UiDebug, UiDocument, UiInput, UiPanelCursor, dump,
    plugin::{debug::Overlay, instance::Screen},
    test_support::log::Log,
};
use bevy::{
    app::App,
    input::keyboard::{Key, KeyCode},
    window::WindowEvent,
};
use bevy_ecs::prelude::*;
use glam::{UVec2, Vec2};
use std::path::Path;
use tracing::Level;

/// An app whose debug overlay is off. `shortcuts` says whether F12 turns it on.
fn debug_app(shortcuts: bool) -> App {
    let mut app = app(true);
    app.world_mut().resource_mut::<HtmlUiPlugin>().debug_overlay = shortcuts;

    app
}

/// Turns the debug overlay on or off, as the game does.
fn enable_overlay(app: &mut App, enabled: bool) {
    app.world_mut().resource_mut::<UiDebug>().enabled = enabled;
}

/// The document of the debug overlay.
fn overlay(app: &mut App) -> Option<Entity> {
    let world = app.world_mut();
    let mut overlays = world.query_filtered::<Entity, With<Overlay>>();
    overlays.iter(world).next()
}

/// The element of a document that the debug overlay highlights.
fn highlighted(app: &App, entity: Entity) -> Option<NodeId> {
    instance(app, entity)
        .debug_highlight()
        .map(|(node, _)| node)
}

#[test]
fn debug_shortcuts_leave_the_keys_for_the_game_and_focused_document_and_off_is_idle() {
    let mut app = debug_app(true);
    let screen = spawn(&mut app, i32::MAX, BUTTON, OK);
    click(&mut app, 10., 10.);
    let button = element(&app, screen, "ok");
    let work = |app: &App| *instance(app, screen).work();
    let idle = work(&app);
    frame(&mut app);
    assert_eq!(work(&app), idle);
    assert_eq!(overlay(&mut app), None);
    assert_eq!(highlighted(&app, screen), None);

    let mut game = app.world().resource::<Messages<WindowEvent>>().get_cursor();
    for (shift, enabled) in [(false, true), (true, true), (false, false)] {
        seen(&mut app);
        text_key(
            &mut app,
            KeyCode::F12,
            Key::F12,
            None,
            Modifiers {
                shift,
                ..Default::default()
            },
        );
        frame(&mut app);
        assert!(
            seen(&mut app)
                .events
                .contains(&(screen, EventKind::KeyDown, button))
        );
        assert!(
            game.read(app.world().resource())
                .any(|e| matches!(e, WindowEvent::KeyboardInput(k) if k.key_code == KeyCode::F12))
        );
        assert_eq!(app.world().resource::<UiDebug>().enabled, enabled);
        if enabled {
            let entity = overlay(&mut app).unwrap();
            instance_mut(&mut app, entity).mark_shown();
            assert_eq!(highlighted(&app, screen), Some(button));
            assert_eq!(key_focus(&app), Some(screen));
        }
    }
    assert_eq!(overlay(&mut app), None);
    assert_eq!(highlighted(&app, screen), None);
    let idle = work(&app);
    frame(&mut app);
    assert_eq!(work(&app), idle);
}

#[test]
fn debug_overlay_inspects_the_owner_of_a_pseudo_element_or_scrollbar() {
    let mut app = debug_app(false);
    let screen = spawn(
        &mut app,
        0,
        "body { margin: 0 } #list { overflow: auto; width: 100px; height: 50px }
         #item { height: 200px; width: 10px }
         #item::before { content: ''; display: block; width: 60px; height: 20px }",
        "<div id=list><div id=item></div></div>",
    );
    enable_overlay(&mut app, true);
    move_to(&mut app, 40., 10.);
    frame(&mut app);
    assert_eq!(
        highlighted(&app, screen),
        Some(element(&app, screen, "item"))
    );
    let live = instance(&app, screen);
    assert!(live.scrollbar_at(98., 10.).is_some());
    move_to(&mut app, 98., 10.);
    frame(&mut app);
    assert_eq!(
        highlighted(&app, screen),
        Some(element(&app, screen, "list"))
    );
}

#[test]
fn debug_overlay_follows_the_window_between_screen_panel_and_game_only() {
    let mut app = debug_app(false);
    let screen = spawn(&mut app, 0, BUTTON, OK);
    let panel = panel(&mut app, BUTTON, OK);
    declare(&mut app, panel, 10., 10.);
    move_to(&mut app, 10., 10.);
    key(&mut app, KeyCode::F12, Key::F12);
    frame(&mut app);
    assert!(!app.world().resource::<UiDebug>().enabled);
    enable_overlay(&mut app, true);
    frame(&mut app);
    let info = overlay(&mut app).unwrap();
    let corner = |app: &App| {
        let dom = instance(app, info).dom();
        let card = dom.element_by_id("panel").unwrap();
        (dom.has_class(card, "right"), dom.has_class(card, "bottom"))
    };
    assert_eq!(corner(&app), (true, true));
    assert_eq!(highlighted(&app, screen), Some(element(&app, screen, "ok")));
    assert_eq!(highlighted(&app, panel), None);

    instance_mut(&mut app, info).mark_shown();
    move_to(&mut app, 350., 260.);
    inject(&mut app, screen, UiInput::PointerMove(Vec2::splat(10.)));
    frame(&mut app);
    assert_eq!(corner(&app), (false, false));
    assert_eq!(highlighted(&app, screen), None);
    assert_eq!(highlighted(&app, panel), Some(element(&app, panel, "ok")));
    assert_eq!(highlighted(&app, info), None);
    app.world_mut().resource_mut::<UiPanelCursor>().0 = None;
    frame(&mut app);
    assert_eq!(highlighted(&app, panel), None);
    assert!(!app.world().get::<UiDocument>(info).unwrap().visible);
}

#[test]
fn debug_overlay_names_the_element_and_sheet_and_limits_the_rules() {
    let mut app = debug_app(false);
    app.world_mut().resource_mut::<Screen>().size = UVec2::new(1920, 1080);
    let html = format!(
        "<!DOCTYPE html><html><head><style>body {{ margin: 0 }}
#box {{ width: 70px; height: 20px; padding: 1px 2px 3px 4px; border: 2px solid; margin: 5px }}
{}</style></head><body><div id=box class='one two'></div></body></html>",
        ".one { color: red !important }\n".repeat(13)
    );
    let source = add_source(&mut app, "test.html", &html);
    let entity = app.world_mut().spawn(UiDocument::new(source)).id();
    build(&mut app, entity);
    let mut live = instance_mut(&mut app, entity);
    live.mark_shown();
    assert_eq!(live.sheet_path(0), Some(Path::new("test.html")));
    assert_eq!(live.sheet_path(1), None);
    let total = live
        .matched_rules(live.dom().element_by_id("box").unwrap(), None)
        .len();
    enable_overlay(&mut app, true);
    move_to(&mut app, 12., 12.);
    frame(&mut app);
    let entity = overlay(&mut app).unwrap();
    let dom = instance(&app, entity).dom();
    let text = |id| dom.text_content(dom.element_by_id(id).unwrap());
    assert_eq!(text("name"), "div#box.one.two");
    assert_eq!(
        text("boxes"),
        "Content  70 × 20 px\nPadding  1  2  3  4\nBorder  2  2  2  2\nMargin  5  5  5  5\n"
    );
    let rules = text("rules");
    assert!(rules.starts_with("#box (1,0,0) test.html:2:1\n"), "{rules}");
    assert_eq!(rules.matches("color: red !important;").count(), 11);
    assert!(rules.ends_with(&format!("and {} more\n", total - 12)));
}

#[test]
fn debug_overlay_rounds_content_and_each_side_to_hundredths() {
    let mut app = debug_app(false);
    spawn(
        &mut app,
        0,
        "body { margin: 0 } #box { width: 53.296875px; height: 25.1875px;
         padding: 1.125px 2.296875px 3px 4.1875px; border: 1px solid;
         margin: 5.1875px 0 -2.296875px 1.5px }",
        "<div id=box></div>",
    );
    enable_overlay(&mut app, true);
    move_to(&mut app, 12., 12.);
    frame(&mut app);
    let info = overlay(&mut app).unwrap();
    let dom = instance(&app, info).dom();
    assert_eq!(
        dom.text_content(dom.element_by_id("boxes").unwrap()),
        "Content  53.3 × 25.19 px\nPadding  1.12  2.3  3  4.19\nBorder  1  1  1  1\nMargin  5.19  0  -2.3  1.5\n"
    );
}

#[test]
fn debug_shift_f12_logs_boxes_computed_styles_and_full_located_rules() {
    let mut app = debug_app(true);
    let html = format!(
        "<!DOCTYPE html><html><head><style>body {{ margin: 0 }}\n  #ok {{ width: 80px; height: 40px }}
         {}</style></head><body>{OK}</body></html>",
        "button { color: red }\n".repeat(13)
    );
    let source = add_source(&mut app, "menu.html", &html);
    let entity = app.world_mut().spawn(UiDocument::new(source)).id();
    build(&mut app, entity);
    instance_mut(&mut app, entity).mark_shown();
    enable_overlay(&mut app, true);
    move_to(&mut app, 10., 10.);
    frame(&mut app);
    text_key(
        &mut app,
        KeyCode::F12,
        Key::F12,
        None,
        Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    let log = Log::new(|metadata| metadata.target().ends_with("plugin::debug"));
    log.collect(|| frame(&mut app));
    let log = log.messages().concat();
    let document = instance(&app, entity);
    let button = element(&app, entity, "ok");
    let boxes = dump::boxes(document);
    let styles = dump::element_styles(document, button, None);
    assert!(
        log.starts_with(&format!("UI {entity}\n{boxes}{styles}")),
        "{log}"
    );
    assert!(log.contains("#ok (1,0,0) menu.html:2:3\n"));
    assert_eq!(log.matches("  | color: red;").count(), 13);
    assert!(log.contains("button (0,0,1) default sheet\n"));
    assert!(log.contains("  | letter-spacing: normal;"));
}

#[test]
fn debug_overlay_warns_once_without_fonts_and_comes_back_after_the_game_despawns_it() {
    let mut app = debug_app(false);
    let screen = spawn(&mut app, 0, BUTTON, OK);
    move_to(&mut app, 10., 10.);
    let warnings = Log::new(|metadata| {
        metadata.target().ends_with("plugin::debug") && *metadata.level() == Level::WARN
    });
    warnings.collect(|| {
        for enabled in [true, true, false, true] {
            enable_overlay(&mut app, enabled);
            frame(&mut app);
        }
        // A game that despawns every document while the overlay is on.
        let first = overlay(&mut app).unwrap();
        app.world_mut().despawn(first);
        frame(&mut app);
    });
    assert_eq!(warnings.len(), 1);
    let again = overlay(&mut app).unwrap();
    let dom = instance(&app, again).dom();
    assert_eq!(
        dom.text_content(dom.element_by_id("name").unwrap()),
        "button#ok"
    );
    assert_eq!(highlighted(&app, screen), Some(element(&app, screen, "ok")));
}
