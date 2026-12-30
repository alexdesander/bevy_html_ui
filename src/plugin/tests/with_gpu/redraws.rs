//! What draws a document again, and when the app asks for another frame.

use super::support::*;
use crate::{UiDocument, UiInstance};
use bevy::{
    app::{App, Update},
    input::{ButtonState, mouse::MouseScrollUnit},
    prelude::Camera,
    time::{Time, Virtual},
    window::WindowFocused,
    winit::WinitSettings,
};
use bevy_ecs::prelude::*;
use glam::Vec2;

#[test]
fn an_unchanged_document_is_not_drawn_again_but_a_text_changed_from_a_system_is_drawn_once() {
    let folder = Folder::new("idle");
    folder.write(
        "page.css",
        format!("{BASE} p {{ margin: 0; color: rgb(255, 255, 0) }}"),
    );
    folder.write("page.html", page("<p id=\"score\">X</p>"));
    let mut app = ui_app(&folder, 40, 10);

    /// The score text to set, once.
    #[derive(Resource, Default)]
    struct Score(Option<&'static str>);
    app.init_resource::<Score>().add_systems(
        Update,
        |mut score: ResMut<Score>, mut instances: Query<&mut UiInstance>| {
            let Some(text) = score.0.take() else { return };
            for mut instance in &mut instances {
                let node = instance.dom().element_by_id("score").unwrap();
                instance.dom_mut().set_text_content(node, text).unwrap();
            }
        },
    );
    let entity = show_page(&mut app);
    assert_eq!(picture(&app).at(15, 5), BLUE);
    let (drawn, composited) = passes(&app);
    let work = *instance(&app, entity).work();
    for _ in 0..10 {
        run(&mut app);
    }
    assert_eq!(passes(&app), (drawn, composited + 10));
    assert_eq!(*instance(&app, entity).work(), work);
    assert_eq!(picture(&app).at(5, 5), YELLOW);

    app.world_mut().resource_mut::<Score>().0 = Some("XX");
    run(&mut app);
    assert_eq!(passes(&app), (drawn + 1, composited + 11));
    assert_eq!(picture(&app).at(15, 5), YELLOW);
    let changed = instance(&app, entity).work();
    assert_eq!(changed.shaped, work.shaped + 1);
    assert_eq!(changed.styled, work.styled);
    run(&mut app);
    assert_eq!(passes(&app).0, drawn + 1);
}

#[test]
fn a_focused_text_field_is_drawn_again_only_when_its_caret_blinks_by_the_time() {
    let folder = Folder::new("blink");
    folder.write(
        "page.css",
        format!("{BASE} input {{ width: 30px; height: 8px; border: 0; padding: 0 }}"),
    );
    folder.write("page.html", page("<input id=\"name\"><p>x</p>"));
    let mut app = ui_app(&folder, 40, 20);
    let entity = show_page(&mut app);
    // The frames among the next ones that draw. A frame takes 16 ms, and the caret
    // turns on or off every 500 ms.
    let draws_in = |app: &mut App, frames: u32| {
        let mut at = Vec::new();
        for frame in 0..frames {
            let drawn = passes(app).0;
            run(app);
            if passes(app).0 != drawn {
                at.push(frame);
            }
        }
        at
    };
    assert_eq!(draws_in(&mut app, 100), Vec::<u32>::new());

    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    let field = element(&app, entity, "name");
    assert!(instance_mut(&mut app, entity).focus(field));
    run(&mut app);
    let work = *instance(&app, entity).work();
    let at = draws_in(&mut app, 100);
    // In 1.6 s the caret changes three times, 31 or 32 frames apart.
    assert_eq!(at.len(), 3, "{at:?}");
    for pair in at.windows(2) {
        assert!((31..=32).contains(&(pair[1] - pair[0])), "{at:?}");
    }
    let blinked = *instance(&app, entity).work() - work;
    assert_eq!((blinked.styled, blinked.laid_out), (0, 0));
    assert_eq!(blinked.blinked, 3);

    // The blur takes the caret away, and nothing is drawn after that.
    instance_mut(&mut app, entity).blur();
    assert!(draws_in(&mut app, 100).len() <= 1);
    assert_eq!(draws_in(&mut app, 100), Vec::<u32>::new());
}

#[cfg(feature = "fluent")]
#[test]
fn every_frame_until_a_document_and_its_language_show_requests_the_next() {
    use crate::{
        DocumentSource,
        translation::{LanguageSpec, Languages, Translations},
    };
    use std::time::{Duration, Instant};

    let folder = Folder::new("asleep");
    folder.write("a.png", png_file(4, 4, RED));
    folder.write("page.css", "@import \"more.css\"; @import \"missing.css\";");
    folder.write(
        "more.css",
        format!("{BASE} div {{ height: 8px; background: url(a.png) }}"),
    );
    folder.write("page.html", page("<div></div>"));
    folder.create_dir("locales/en");
    folder.write("locales/en/main.ftl", "score = Score");
    let languages = Languages::new(LanguageSpec::new("en", "English")).file("main.ftl");
    let mut app = AppBuilder::new(&folder, 8, 8)
        .translations(in_english(languages), false)
        .build();
    let mut requests = redraw_requests(&app);
    let mut requested = |app: &mut App| {
        run(app);
        requests(app) > 0
    };
    let start = Instant::now();
    while !app.world().resource::<Translations>().ready() {
        let asked = requested(&mut app);
        assert!(asked || app.world().resource::<Translations>().ready());
        assert!(start.elapsed() < PATIENCE);
        std::thread::sleep(Duration::from_millis(1));
    }
    let source = asset::<DocumentSource>(&app, "page.html");
    let entity = app.world_mut().spawn(UiDocument::new(source)).id();
    while !instance(&app, entity).state.shows {
        assert!(requested(&mut app), "asleep before it shows");
        assert!(start.elapsed() < PATIENCE);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(picture(&app).at(1, 1), RED);
    for _ in 0..3 {
        run(&mut app);
    }
    requested(&mut app);
    assert!(!requested(&mut app), "awake for nothing");
}

#[test]
fn an_unavailable_output_retries_the_latest_revision_and_limits_redraw_requests() {
    let folder = Folder::new("no-output");
    folder.write("page.html", page("<div></div>"));
    folder.write(
        "page.css",
        format!("{BASE} div{{width:8px;height:8px;background:red}}"),
    );
    let mut app = ui_app(&folder, 32, 32);
    let camera = app.world().resource::<Target>().camera;
    app.world_mut().get_mut::<Camera>(camera).unwrap().is_active = false;
    let source = load(&mut app, "page.html");
    let mut requests = redraw_requests(&app);
    let entity = app.world_mut().spawn(UiDocument::new(source)).id();
    for frame in 0..5 {
        run(&mut app);
        assert_eq!(requests(&app), usize::from(frame < 2));
        assert!(instance(&app, entity).state.first_show);
        assert_eq!(passes(&app), (0, 0));
    }
    assert_eq!(render(&app).uploads, 1);
    set_style(&mut app, entity, "background", "lime");
    run(&mut app);
    assert_eq!(render(&app).uploads, 2);
    app.world_mut().get_mut::<Camera>(camera).unwrap().is_active = true;
    run(&mut app);
    assert_eq!(picture(&app).at(5, 5), GREEN);
    run(&mut app);
    assert!(instance(&app, entity).state.shows);
    assert_eq!(render(&app).uploads, 2);
    let mut target = app.world_mut().remove_resource::<Target>().unwrap();
    run(&mut app);
    assert!(!instance(&app, entity).state.shows);
    target.scale = 2.;
    app.insert_resource(target);
    run(&mut app);
    assert_eq!(picture(&app).at(13, 13), GREEN);
}

#[test]
fn reactive_input_wakes_transitions_glides_and_the_caret_after_idle() {
    let folder = Folder::new("reactive-input");
    folder.write(
        "page.css",
        format!(
            "{BASE} html {{overflow:auto}} body {{height:600px}}
             button,input {{display:block;width:60px;height:20px;padding:0;border:0}}
             button {{background:red;transition:background-color 120ms}}
             button:focus {{background:lime}}"
        ),
    );
    folder.write("page.html", page("<button id=b>go</button><input id=a>"));
    let mut app = ui_app(&folder, 160, 80);
    app.insert_resource(WinitSettings::desktop_app());
    let entity = show_page(&mut app);
    let mut requests = redraw_requests(&app);
    // Runs a frame, and says whether it asked for another one.
    let mut next = |app: &mut App| {
        run(app);
        requests(app) > 0
    };
    let idle = |app: &mut App, next: &mut dyn FnMut(&mut App) -> bool| {
        assert!((0..40).any(|_| !next(app)));
    };
    idle(&mut app, &mut next);
    assert!(!next(&mut app));
    let click = |app: &mut App, y| {
        point(app, Vec2::new(4., y));
        left_button(app, ButtonState::Pressed);
        left_button(app, ButtonState::Released);
    };
    click(&mut app, 5.);
    for _ in 0..6 {
        assert!(next(&mut app));
    }
    let doc = instance(&app, entity);
    assert_eq!(doc.focused(), doc.dom().element_by_id("b"));
    idle(&mut app, &mut next);
    let window = Entity::PLACEHOLDER;
    send(&mut app, mouse_wheel(window, MouseScrollUnit::Pixel, -10.));
    for _ in 0..6 {
        assert!(next(&mut app));
    }
    idle(&mut app, &mut next);
    let doc = instance(&app, entity);
    assert_eq!(doc.scroll_offset(doc.scroller().unwrap()).unwrap().1, 10.);
    click(&mut app, 16.);
    let before = instance(&app, entity).work().blinked;
    for _ in 0..38 {
        assert!(next(&mut app));
    }
    assert!(instance(&app, entity).work().blinked > before);
    // Without the focus of the window the caret is off, and the app sleeps.
    let focused = false;
    send(&mut app, WindowFocused { window, focused });
    idle(&mut app, &mut next);
}
