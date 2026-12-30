//! The pointer over documents that are reloaded, resized or drawn again.

use super::support::*;
use crate::{
    ElementState, EventKind, UiCapture, UiDocument, UiEvent, UiInject, UiInput, UiPanelCursor,
    plugin::input::window_pointer,
};
use bevy::{
    app::App,
    input::{ButtonState, mouse::MouseButton},
    window::SystemCursorIcon,
    winit::WinitSettings,
};
use bevy_ecs::prelude::*;
use glam::{UVec2, Vec2};
use std::time::{Duration, Instant};

#[test]
fn a_reloaded_html_file_releases_the_old_trees_pointer_capture_and_key_focus_at_once() {
    let folder = Folder::new("input-reload");
    folder.write(
        "page.css",
        "body { margin: 0 } div { height: 8px; background: red }",
    );
    folder.write("page.html", page(r#"<div tabindex="0"></div>"#));
    let mut app = ui_app(&folder, 8, 8);

    let source = load(&mut app, "page.html");
    let entity = show(&mut app, UiDocument::new(source.clone()));
    let position = Vec2::splat(2.);
    run_until_shown(&mut app, entity);
    point(&mut app, position);
    left_button(&mut app, ButtonState::Pressed);
    run(&mut app);
    let old = instance(&app, entity).focused().unwrap();

    let held = UiCapture {
        pointer: true,
        screen_pointer: true,
        keyboard: true,
    };
    assert_eq!(capture(&app), held);
    assert_eq!(key_focus(&app), Some(entity));
    assert_eq!(window_pointer(app.world()), Some((entity, position)));

    // The file is reloaded while the button is held. The new tree starts without
    // the pointer, the capture and the key focus of the old one.
    folder.write("page.html", page(r#"<div tabindex="0" id="new"></div>"#));
    reload(&mut app, &source);
    assert_ne!(instance(&app, entity).dom().element_by_id("new"), None);
    assert_eq!(capture(&app), UiCapture::default());
    assert_eq!(key_focus(&app), None);
    let messages = app.world().resource::<Messages<UiEvent>>();
    assert!(messages.get_cursor().read(messages).any(|e| {
        e.document == entity && e.event.kind == EventKind::PointerLeave && e.event.target == old
    }));
    // The input of the next frame restores neither the press nor the key focus.
    run(&mut app);
    run_until_shown(&mut app, entity);
    assert!(!capture(&app).keyboard);
    assert_eq!(key_focus(&app), None);
    assert_eq!(instance(&app, entity).focused(), None);
}

#[test]
fn reactive_capture_follows_a_reloaded_screen_document_under_a_still_mouse() {
    let folder = Folder::new("reactive-capture");
    folder.write(
        "page.css",
        "body { margin: 0 } div { height: 8px; background: red }",
    );
    folder.write("page.html", page(""));
    let mut app = ui_app(&folder, 8, 8);
    app.insert_resource(WinitSettings::desktop_app());
    let source = load(&mut app, "page.html");
    let entity = show(&mut app, UiDocument::new(source.clone()));
    run_until_shown(&mut app, entity);
    point(&mut app, Vec2::splat(2.));
    run(&mut app);
    assert_eq!(capture(&app), UiCapture::default());

    folder.write("page.html", page("<div id=box></div>"));
    reload(&mut app, &source);
    run_until_shown(&mut app, entity);
    run(&mut app);
    let work = *instance(&app, entity).work();
    let mut requests = redraw_requests(&app);
    run(&mut app);
    assert!(capture(&app).pointer && capture(&app).screen_pointer);
    assert_eq!(*instance(&app, entity).work(), work);
    assert!(!has(&app, entity, "box", ElementState::HOVER));
    assert_eq!(requests(&app), 0);

    for visible in [false, true] {
        document_mut(&mut app, entity).visible = visible;
        run(&mut app);
        run(&mut app);
        assert_eq!(capture(&app).pointer, visible);
        assert_eq!(capture(&app).screen_pointer, visible);
    }
}

#[test]
fn a_still_pointer_takes_what_a_reloaded_html_file_puts_under_it() {
    let folder = Folder::new("input-reload-still");
    folder.write(
        "page.css",
        "body { margin: 0 } div { height: 8px; background: red; cursor: pointer }",
    );
    folder.write("page.html", page(""));
    let mut app = ui_app(&folder, 8, 8);
    let source = load(&mut app, "page.html");
    let entity = show(&mut app, UiDocument::new(source.clone()));
    let position = Vec2::splat(2.);
    run_until_shown(&mut app, entity);
    point(&mut app, position);
    run(&mut app);
    assert_eq!(window_pointer(app.world()), None);

    folder.write("page.html", page(r#"<div id="box"></div>"#));
    reload(&mut app, &source);
    run_until_shown(&mut app, entity);
    run(&mut app);
    assert_eq!(window_pointer(app.world()), Some((entity, position)));
    assert_eq!(cursor(&app), Some(Some(SystemCursorIcon::Pointer)));
}

#[test]
fn a_still_pointer_keeps_its_element_through_a_lost_device_and_follows_the_next_repaint() {
    let folder = Folder::new("input-loss");
    folder.write(
        "page.css",
        "body { margin: 0 } div { height: 8px; background: red }",
    );
    folder.write("page.html", page(r#"<div id="box"></div>"#));
    let mut app = ui_app(&folder, 8, 8);
    recover_from_losses(&mut app);
    let entity = show_page(&mut app);
    let position = Vec2::splat(2.);
    run_until_shown(&mut app, entity);
    point(&mut app, position);
    run(&mut app);
    let under = element(&app, entity, "box");
    let hovered = |app: &App| {
        instance(app, entity)
            .dom()
            .state(under)
            .contains(ElementState::HOVER)
    };
    assert!(hovered(&app));

    let lost = lose_device(&app);
    let start = Instant::now();
    while render(&app).device_tick == lost || render(&app).draws == 0 {
        run(&mut app);
        assert!(hovered(&app));
        assert_eq!(window_pointer(app.world()), Some((entity, position)));
        assert!(start.elapsed() < PATIENCE);
        std::thread::sleep(Duration::from_millis(5));
    }

    set_style(&mut app, entity, "margin-top", "4px");
    set_style(&mut app, entity, "pointer-events", "none");
    run(&mut app);
    assert_eq!(window_pointer(app.world()), None);
    run(&mut app);
    assert!(!hovered(&app));
    assert!(!capture(&app).pointer);
}

#[test]
fn a_screen_document_resized_under_a_still_pointer_keeps_the_pointer_and_its_hover() {
    let folder = Folder::new("input-resize");
    folder.write(
        "page.css",
        "body { margin: 0 } div { width: 8px; height: 8px; background: red }",
    );
    folder.write("page.html", page(r#"<div id="box"></div>"#));
    let mut app = ui_app(&folder, 16, 16);

    let entity = show_page(&mut app);
    let position = Vec2::splat(2.);
    run_until_shown(&mut app, entity);
    point(&mut app, position);
    run(&mut app);
    let hovered = |app: &App| has(app, entity, "box", ElementState::HOVER);
    assert!(hovered(&app));
    assert!(capture(&app).pointer);

    // The window grows; the pointer stays over the box.
    resize(&mut app, 24, 24);
    for _ in 0..3 {
        run(&mut app);
        assert_eq!(window_pointer(app.world()), Some((entity, position)));
        assert!(capture(&app).pointer);
        assert!(hovered(&app));
    }
}

#[test]
fn a_texture_replaced_by_a_resize_keeps_a_held_panel_press_and_raw_focus_away_from_key_focus() {
    let folder = Folder::new("input-texture-replaced");
    folder.write(
        "page.css",
        "body { margin: 0 } div { width: 8px; height: 8px; background: red }",
    );
    folder.write("page.html", page(r#"<div id="box" tabindex="0"></div>"#));
    let mut app = ui_app(&folder, 16, 16);

    let source = load(&mut app, "page.html");
    let screen = show(&mut app, UiDocument::new(source.clone()));
    let panel = show(&mut app, UiDocument::panel(source, UVec2::new(16, 16)));

    let state = |app: &App, entity| {
        let dom = instance(app, entity).dom();
        dom.state(dom.element_by_id("box").unwrap())
    };
    // The kinds of the events at the box of the panel, in the last two frames.
    let events = |app: &App| -> Vec<EventKind> {
        let target = element(app, panel, "box");
        let messages = app.world().resource::<Messages<UiEvent>>();
        messages
            .get_cursor()
            .read(messages)
            .filter(|e| e.document == panel && e.event.target == target)
            .map(|e| e.event.kind)
            .collect()
    };

    // Injected input never moves key focus, also when a resize replaces the
    // texture of the document.
    let raw_click = |app: &mut App, document| {
        let (position, button) = (Vec2::splat(2.), MouseButton::Left);
        for input in [
            UiInput::PointerDown { position, button },
            UiInput::PointerUp { position, button },
        ] {
            app.world_mut().write_message(UiInject { document, input });
        }
        run(app);
        assert!(focused(app, document).is_some());
        assert_eq!(key_focus(app), None);
    };
    run_until_shown(&mut app, panel);
    raw_click(&mut app, screen);
    resize(&mut app, 24, 24);
    for _ in 0..3 {
        run(&mut app);
        assert!(focused(&app, screen).is_some());
        assert_eq!(key_focus(&app), None);
    }
    raw_click(&mut app, panel);
    document_mut(&mut app, panel).size = Some(UVec2::new(20, 16));
    for _ in 0..3 {
        run(&mut app);
        assert!(focused(&app, panel).is_some());
        assert_eq!(key_focus(&app), None);
    }

    // A window press held on the declared panel through a resize and a new scale.
    let position = Vec2::splat(2.);
    app.world_mut().resource_mut::<UiPanelCursor>().0 = Some((panel, position));
    let press = |app: &mut App, state| {
        left_button(app, state);
        run(app);
    };
    point(&mut app, Vec2::splat(100.));
    press(&mut app, ButtonState::Pressed);
    let held = |app: &App| {
        assert_eq!(window_pointer(app.world()), Some((panel, position)));
        assert!(capture(app).pointer);
        assert!(!capture(app).screen_pointer);
        assert_eq!(key_focus(app), Some(panel));
        let state = state(app, panel);
        assert!(
            state.contains(ElementState::HOVER | ElementState::ACTIVE),
            "{state:?}"
        );
        let kinds = events(app);
        assert!(!kinds.contains(&EventKind::PointerLeave), "{kinds:?}");
    };
    held(&app);
    document_mut(&mut app, panel).size = Some(UVec2::new(24, 20));
    for _ in 0..2 {
        run(&mut app);
        held(&app);
    }
    document_mut(&mut app, panel).scale = Some(2.0);
    for _ in 0..2 {
        run(&mut app);
        held(&app);
    }
    assert_eq!(instance(&app, panel).viewport().width, 12.0);
    press(&mut app, ButtonState::Released);
    let kinds = events(&app);
    assert!(!kinds.contains(&EventKind::PointerLeave), "{kinds:?}");
    assert!(kinds.contains(&EventKind::Click), "{kinds:?}");
    assert!(state(&app, panel).contains(ElementState::HOVER));
}
