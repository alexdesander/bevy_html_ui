//! Lost GPU devices.

use super::support::*;
use crate::UiDocument;
use bevy::{app::App, asset::Handle};
use bevy_ecs::prelude::*;
use bevy_render::error_handler::{RenderErrorHandler, RenderErrorPolicy};
use std::time::{Duration, Instant};

#[test]
fn recovery_recreates_idle_documents_and_bitmap_glyphs() {
    /// How many devices were lost.
    #[derive(Resource, Default)]
    struct Losses(usize);
    let folder = Folder::new("loss");
    folder.write("hand.ttf", font_test_data::NOTO_HANDWRITING_SBIX);
    folder.write("page.css","@font-face{font-family:Emoji;src:url(hand.ttf)}body{margin:0;font:64px Emoji}div{background:lime;height:4px}");
    folder.write("page.html", page("<div></div>"));
    folder.write("emoji.html", page("✍"));
    let mut app = ui_app(&folder, 96, 96);
    app.init_resource::<Losses>()
        .insert_resource(RenderErrorHandler(|_, main, _| {
            main.resource_mut::<Losses>().0 += 1;
            RenderErrorPolicy::Recover(Default::default())
        }));
    let idle = show_page(&mut app);
    let source = load(&mut app, "emoji.html");
    show(&mut app, UiDocument::new(source));
    // A document that was shown does not wait for an image that comes later.
    #[cfg(unix)]
    let _held = Held::new(&folder, "held.png");
    #[cfg(unix)]
    set_style(&mut app, idle, "background", "url(held.png) lime");
    run(&mut app);
    run(&mut app);
    let expected = picture(&app);
    assert_eq!(expected.at(1, 1), GREEN);
    assert!(
        expected
            .texels
            .as_chunks::<4>()
            .0
            .iter()
            .skip(96 * 4)
            .any(|p| *p != BLUE)
    );
    let original = lose_device(&app);
    let start = Instant::now();
    loop {
        run(&mut app);
        if render(&app).device_tick != original && render(&app).draws == 2 {
            break;
        }
        assert!(
            start.elapsed() < PATIENCE,
            "losses {}, {:?}",
            app.world().resource::<Losses>().0,
            passes(&app)
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(app.world().resource::<Losses>().0, 1);
    assert_eq!(picture(&app), expected);
}

#[test]
fn losses_in_a_row_while_documents_change_and_rendering_stands_still_leave_what_a_fresh_app_shows()
{
    let folder = Folder::new("losses");
    folder.write("a.png", png_file(4, 4, GREEN));
    folder.write(
        "page.css",
        format!(
            "{BASE} div {{ position: absolute; width: 8px; height: 8px }} \
             #image {{ background: url(a.png) }} #group {{ left: 8px; opacity: 0.5 }} \
             #group p {{ margin: 0; height: 8px; background: red }} #text {{ left: 16px }}"
        ),
    );
    folder.write(
        "page.html",
        page("<div id=image></div><div id=group><p>X</p><p>X</p></div><div id=text>X</div>"),
    );
    folder.write(
        "other.html",
        page("<div style=\"top: 8px; background: lime\"></div>"),
    );
    let build = || {
        let mut app = ui_app(&folder, 32, 32);
        let sources = ["page.html", "other.html"].map(|name| load(&mut app, name));
        let shown = show(&mut app, UiDocument::new(sources[0].clone()));
        let hidden = show(
            &mut app,
            UiDocument {
                visible: false,
                ..UiDocument::new(sources[1].clone())
            },
        );
        run_until_images(&mut app, shown);
        run(&mut app);
        (app, shown, hidden, sources)
    };
    // What changes while the device is lost, by round.
    let change = |app: &mut App, round: usize, shown, hidden, sources: &[Handle<_>; 2]| match round
    {
        0 => {
            set_style(app, shown, "left", "4px");
            document_mut(app, hidden).visible = true;
        }
        1 => {
            app.world_mut().resource_mut::<Target>().scale = 2.;
            app.world_mut().spawn(UiDocument {
                scale: Some(1.),
                ..UiDocument::new(sources[1].clone())
            });
        }
        _ => {
            document_mut(app, hidden).source = sources[0].clone();
            document_mut(app, hidden).scale = Some(0.5);
        }
    };
    let (mut app, shown, hidden, sources) = build();
    stop_after_losses(&mut app);
    let (mut fresh, first, second, fresh_sources) = build();
    for round in 0..3 {
        app.world_mut().resource_mut::<Stopped>().0 = true;
        let tick = lose_device(&app);
        for _ in 0..3 {
            run(&mut app);
        }
        assert_eq!(render(&app).device_tick, tick, "rendering stands still");
        change(&mut app, round, shown, hidden, &sources);
        for _ in 0..3 {
            run(&mut app);
        }
        app.world_mut().resource_mut::<Stopped>().0 = false;
        run_while(&mut app, |app| render(app).device_tick == tick);
        for _ in 0..3 {
            run(&mut app);
        }
        change(&mut fresh, round, first, second, &fresh_sources);
        if round == 1 {
            // Bevy misses images that are added while rendering stands still, so both
            // apps get a new target.
            resize(&mut app, 40, 24);
            resize(&mut fresh, 40, 24);
            run(&mut app);
        }
        run(&mut fresh);
        let reference = picture(&fresh);
        assert!(reference.texels.as_chunks::<4>().0.contains(&GREEN));
        let wrong = picture(&app).wrong(|x, y| reference.at(x, y));
        assert!(wrong.is_empty(), "round {round}: {:?}", wrong[0]);
        let work = (render(&app).draws, render(&app).uploads);
        run(&mut app);
        assert_eq!(
            (render(&app).draws, render(&app).uploads),
            work,
            "idle again"
        );
    }
}
