//! Which field owns the input method, and the area that it is told.

use super::{
    super::support::*, CSS, FIELDS, ImeArea, active, caret, fields, owner, preedit, press,
    text_target,
};
use crate::{InputMode, UiPanelProjection, Viewport, plugin::instance::Screen};
use bevy::{
    app::App,
    input::keyboard::{Key, KeyCode},
    window::{PrimaryWindow, Window},
};
use glam::{Mat4, Vec2, Vec3};

#[test]
fn only_editable_fields_own_input_and_passwords_keep_it_off() {
    let mut app = app(true);
    let entity = spawn(
        &mut app,
        0,
        "",
        "<input id=a autofocus><input id=p type=password><input id=r readonly><input id=d disabled><button id=b>go</button>",
    );
    let window = app
        .world_mut()
        .spawn((
            Window {
                ime_position: Vec2::splat(27.),
                ..Default::default()
            },
            PrimaryWindow,
        ))
        .id();
    window_focus(&mut app, false);
    frame(&mut app);
    assert!(!app.world().get::<Window>(window).unwrap().ime_enabled);
    window_focus(&mut app, true);
    frame(&mut app);
    for id in ["a", "p", "r", "b", "d"] {
        let node = element(&app, entity, id);
        let mut instance = instance_mut(&mut app, entity);
        instance.blur();
        assert_eq!(instance.focus(node), id != "d");
        frames(&mut app, 2);
        let window = app.world().get::<Window>(window).unwrap();
        assert_eq!(owner(&app), matches!(id, "a" | "p").then_some(entity));
        assert_eq!(window.ime_enabled, id == "a");
        if !matches!(id, "a" | "p") {
            assert_eq!(window.ime_position, Vec2::splat(27.));
        }
    }
}

#[test]
fn inputmode_and_document_scale_update_the_active_request() {
    let (mut app, entity) = fields();
    let node = element(&app, entity, "a");
    let id = active(&app);
    for (mode, purpose) in [
        ("text", InputMode::Text),
        ("search", InputMode::Search),
        ("none", InputMode::None),
        ("invalid", InputMode::Text),
        ("decimal", InputMode::Decimal),
        ("numeric", InputMode::Numeric),
        ("tel", InputMode::Tel),
        ("email", InputMode::Email),
        ("url", InputMode::Url),
    ] {
        instance_mut(&mut app, entity)
            .dom_mut()
            .set_attribute(node, "inputmode", mode)
            .unwrap();
        frame(&mut app);
        assert_eq!(text_target(&app).field.mode, purpose);
        assert_eq!(active(&app), id);
    }
    for scale in [1., 2.] {
        instance_mut(&mut app, entity).set_viewport(Viewport { scale, ..VIEWPORT });
        frame(&mut app);
        assert_eq!(
            caret(&app),
            ImeArea {
                position: Vec2::new(0., 8.) * scale,
                size: Vec2::new(1., 16.) * scale,
            }
        );
    }
}

#[test]
fn the_area_follows_the_caret_while_the_input_stays_the_same() {
    let (mut app, entity) = fields();
    let node = element(&app, entity, "a");
    let id = active(&app);
    let area = |app: &App| {
        let area = caret(app);
        (area.position.x, area.position.y, area.size.x, area.size.y)
    };
    press(&mut app, KeyCode::KeyX, Key::Character("x".into()));
    frame(&mut app);
    assert_eq!(area(&app), (16., 8., 1., 16.));
    // The IME's caret inside the composition, then the composition's end
    // where it hides the caret.
    for (cursor, x) in [(Some((1, 1)), 32.), (None, 64.)] {
        preedit(&mut app, "abc", cursor);
        frame(&mut app);
        assert_eq!(area(&app), (x, 8., 1., 16.));
    }
    let mut instance = instance_mut(&mut app, entity);
    instance
        .dom_mut()
        .set_attribute(node, "style", "margin: 30px 0 0 20px")
        .unwrap();
    frame(&mut app);
    assert_eq!(area(&app), (84., 38., 1., 16.));
    assert_eq!(active(&app), id);
    assert_eq!(value(&app, entity, "a").as_deref(), Some("xabc"));
}

#[test]
fn the_window_gets_the_carets_bottom_again_each_time_the_ime_turns_on() {
    let mut app = app(true);
    spawn(&mut app, 0, CSS, FIELDS);
    let former = Vec2::new(73., 29.);
    let mut window = Window {
        ime_position: former,
        ..Default::default()
    };
    window.resolution.set_scale_factor(2.);
    let window = app.world_mut().spawn((window, PrimaryWindow)).id();
    app.world_mut().resource_mut::<Screen>().scale = 2.;
    for (focused, expected) in [
        // The caret is 16 CSS px high, from y = 8. In the logical pixels of the
        // window it is half as large.
        (true, (true, Vec2::new(0., 12. - 5.))),
        (false, (false, former)),
        (true, (true, Vec2::new(0., 12. - 5.))),
    ] {
        window_focus(&mut app, focused);
        frames(&mut app, 2);
        let window = app.world().get::<Window>(window).unwrap();
        assert_eq!((window.ime_enabled, window.ime_position), expected);
    }
}

#[test]
fn a_panel_projects_all_corners_and_falls_back_to_pointer_last_area_or_center() {
    let mut app = app(true);
    let entity = panel(&mut app, CSS, FIELDS);
    window_focus(&mut app, true);
    frame(&mut app);
    let area = |app: &App| caret(app);
    assert_eq!(
        area(&app),
        ImeArea {
            position: Vec2::new(200., 150.),
            size: Vec2::ONE
        }
    );
    let mut projection = Mat4::from_scale(Vec3::new(-0.25, 0.125, 1.));
    projection.w_axis.w = 4.;
    projection.y_axis.x = 0.125;
    app.world_mut()
        .entity_mut(entity)
        .insert(UiPanelProjection(projection));
    frame(&mut app);
    let projected = ImeArea {
        position: Vec2::new(237.5, 37.5),
        size: Vec2::new(112.5, 75.),
    };
    assert_eq!(area(&app), projected);
    for matrix in [-projection, Mat4::ZERO, Mat4::NAN] {
        app.world_mut()
            .entity_mut(entity)
            .insert(UiPanelProjection(matrix));
        frame(&mut app);
        assert_eq!(area(&app), projected);
    }
    move_to(&mut app, 37., 54.);
    frame(&mut app);
    let pointer = ImeArea {
        position: Vec2::new(37., 54.),
        size: Vec2::ONE,
    };
    assert_eq!(area(&app), pointer);
    leave_window(&mut app);
    frame(&mut app);
    assert_eq!(area(&app), pointer);
}

#[test]
fn a_panels_projection_takes_css_pixels_at_any_document_scale() {
    let mut app = app(true);
    let entity = panel(&mut app, CSS, FIELDS);
    instance_mut(&mut app, entity).set_viewport(Viewport {
        width: 200.,
        height: 150.,
        scale: 2.,
    });
    // The document's 200 by 150 CSS px over the whole picture.
    let projection = Mat4::from_translation(Vec3::new(-1., 1., 0.))
        * Mat4::from_scale(Vec3::new(2. / 200., -2. / 150., 1.));
    app.world_mut()
        .entity_mut(entity)
        .insert(UiPanelProjection(projection));
    window_focus(&mut app, true);
    frame(&mut app);
    let area = caret(&app);
    assert!(
        area.position.abs_diff_eq(Vec2::new(0., 16.), 0.001),
        "{area:?}"
    );
    assert!(area.size.abs_diff_eq(Vec2::new(2., 32.), 0.001), "{area:?}");
}
