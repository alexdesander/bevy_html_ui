//! Animations and the clocks they run on.

use super::support::*;
use crate::UiClock;
use bevy::{
    app::App,
    time::{Time, Virtual},
};

#[test]
fn an_animating_document_is_drawn_every_frame_and_once_its_motion_ended_not_again() {
    let folder = Folder::new("animating");
    folder.write(
        "page.css",
        format!(
            "{BASE} @keyframes fade {{ from {{ background: rgb(255, 0, 0) }} \
             to {{ background: rgb(0, 0, 0) }} }} \
             div {{ height: 4px; background: rgb(0, 255, 0); transition: width 1s; \
             animation: fade 160ms linear }}"
        ),
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 8, 8);
    let entity = show_page(&mut app);
    let mut frames = 0;
    while instance(&app, entity).is_animating() {
        let (drawn, composited) = passes(&app);
        run(&mut app);
        assert_eq!(passes(&app), (drawn + 1, composited + 1));
        frames += 1;
        assert!(frames < 30, "still animating");
    }
    assert!(frames >= 9, "{frames}");
    assert_eq!(picture(&app).at(1, 1), GREEN);
    let (drawn, composited) = passes(&app);
    let work = *instance(&app, entity).work();
    for _ in 0..10 {
        run(&mut app);
    }
    assert_eq!(passes(&app), (drawn, composited + 10));
    assert_eq!(*instance(&app, entity).work(), work);
}

#[test]
fn animations_run_at_the_speeds_of_the_virtual_time_and_of_the_document_also_while_hidden() {
    let folder = Folder::new("speeds");
    // One pixel per frame of 16 ms.
    folder.write(
        "page.css",
        "@keyframes grow { to { width: 64px } } \
         body { margin: 0 } div { width: 0; height: 4px; background: red; \
         animation: grow 1024ms linear forwards }",
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 64, 4);
    let entity = show_page(&mut app);
    let width = |app: &App| {
        let image = picture(app);
        (0..64).filter(|x| image.at(*x, 1) == RED).count()
    };
    let mut expected = width(&app);
    let mut frames = |app: &mut App, count: usize, step: usize| {
        for _ in 0..count {
            run(app);
        }
        expected += count * step;
        expected
    };
    let clock = |app: &mut App, speed: f32, paused: bool| {
        app.world_mut()
            .entity_mut(entity)
            .insert(UiClock { speed, paused });
    };
    let after = frames(&mut app, 4, 1);
    assert_eq!(width(&app), after);
    clock(&mut app, 2., false);
    let after = frames(&mut app, 4, 2);
    assert_eq!(width(&app), after);
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_relative_speed(2.);
    let after = frames(&mut app, 3, 4);
    assert_eq!(width(&app), after);
    for speed in [f32::NAN, -1., 0.] {
        clock(&mut app, speed, false);
        let after = frames(&mut app, 2, 0);
        assert_eq!(width(&app), after, "{speed}");
    }
    clock(&mut app, 1., false);
    let drawn = passes(&app).0;
    document_mut(&mut app, entity).visible = false;
    frames(&mut app, 5, 2);
    assert_eq!((width(&app), passes(&app).0), (0, drawn));
    document_mut(&mut app, entity).visible = true;
    let after = frames(&mut app, 1, 2);
    assert_eq!(width(&app), after);
}

#[test]
fn reactive_redraws_follow_the_virtual_and_document_clocks() {
    let folder = Folder::new("clocks");
    folder.write("page.css","@keyframes pulse { from { background: red } to { background: lime } } html { animation: pulse 2s infinite }");
    folder.write("page.html", page(""));
    let mut app = ui_app(&folder, 16, 16);
    let entity = show_page(&mut app);
    run(&mut app);
    let mut requests = redraw_requests(&app);
    let mut frame = |app: &mut App| {
        run(app);
        requests(app)
    };
    assert_eq!(frame(&mut app), 1);
    let color = picture(&app).at(0, 0);
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    frame(&mut app);
    assert_eq!(frame(&mut app), 0);
    assert_eq!(picture(&app).at(0, 0), color);
    app.world_mut().entity_mut(entity).insert(UiClock {
        paused: true,
        ..Default::default()
    });
    app.world_mut().resource_mut::<Time<Virtual>>().unpause();
    assert_eq!(frame(&mut app), 0);
    assert_eq!(picture(&app).at(0, 0), color);
    app.world_mut().entity_mut(entity).remove::<UiClock>();
    assert_eq!(frame(&mut app), 1);
    assert_ne!(picture(&app).at(0, 0), color);
}
