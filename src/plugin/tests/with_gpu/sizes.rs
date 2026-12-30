//! The size and the scale of the window and of documents.

use super::support::*;
use crate::{
    Viewport,
    render::gpu::tests::{Image, inside},
};
use bevy::app::App;
use glam::UVec2;

#[test]
fn a_new_size_or_scale_lays_the_document_out_and_draws_it_again_in_that_frame() {
    let folder = Folder::new("resize");
    folder.write(
        "page.css",
        format!(
            "{BASE} div {{ position: absolute; right: 0; top: 0; width: 10px; height: 5px; \
             background: rgb(255, 0, 0) }}"
        ),
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 32, 16);
    let entity = show_page(&mut app);
    let viewport = |app: &App| instance(app, entity).viewport();
    // Without a window, the scale is 1.
    assert_eq!(
        viewport(&app),
        Viewport {
            width: 32.0,
            height: 16.0,
            scale: 1.0
        }
    );
    let box_of = |image: &Image| {
        let red_texels: Vec<(u32, u32)> = (0..image.height)
            .flat_map(|y| (0..image.width).map(move |x| (x, y)))
            .filter(|&(x, y)| image.at(x, y) == RED)
            .collect();
        let first = red_texels.first().copied().unwrap_or_default();
        let last = red_texels.last().copied().unwrap_or_default();
        (first, last, red_texels.len())
    };
    assert_eq!(box_of(&picture(&app)), ((22, 0), (31, 4), 50));

    // The window grows.
    let drawn = passes(&app).0;
    resize(&mut app, 48, 20);
    run(&mut app);
    assert_eq!(passes(&app).0, drawn + 1);
    let texture = render(&app).texture(entity).unwrap();
    assert_eq!((texture.width(), texture.height()), (48, 20));
    assert_eq!(box_of(&picture(&app)), ((38, 0), (47, 4), 50));

    // At scale 2 there are half as many CSS px, each of two pixels.
    document_mut(&mut app, entity).scale = Some(2.0);
    run(&mut app);
    assert_eq!(passes(&app).0, drawn + 2);
    assert_eq!(viewport(&app).width, 24.0);
    assert_eq!(box_of(&picture(&app)), ((28, 0), (47, 9), 200));

    // NaN counts as no scale.
    document_mut(&mut app, entity).scale = Some(f32::NAN);
    run(&mut app);
    assert_eq!(viewport(&app).scale, 1.0);
}

#[test]
fn a_document_laid_out_for_another_size_than_the_picture_lies_in_its_corner_for_that_frame() {
    let folder = Folder::new("corner");
    folder.write(
        "page.css",
        format!("{BASE} html {{ background: rgb(0, 255, 0) }}"),
    );
    folder.write("page.html", page(""));
    let mut app = ui_app(&folder, 16, 8);

    let entity = show_page(&mut app);
    assert!(picture(&app).wrong(|_, _| GREEN).is_empty());
    let size = |app: &App| {
        let texture = render(app).texture(entity).unwrap();
        (texture.width(), texture.height())
    };

    // A larger picture shows through beside the document.
    let old = app.world().resource::<Target>().size;
    resize(&mut app, 24, 12);
    app.world_mut().resource_mut::<Target>().size = old;
    run(&mut app);
    app.world_mut().resource_mut::<Target>().size = UVec2::new(24, 12);
    assert_eq!(size(&app), (16, 8));
    let wrong = picture(&app).wrong(|x, y| {
        if inside(x, y, [0, 0, 16, 8]) {
            GREEN
        } else {
            BLUE
        }
    });
    assert!(wrong.is_empty(), "{wrong:?}");
    run(&mut app);
    assert_eq!(size(&app), (24, 12));
    assert!(picture(&app).wrong(|_, _| GREEN).is_empty());

    // A smaller one shows the document's corner.
    let old = app.world().resource::<Target>().size;
    resize(&mut app, 8, 4);
    app.world_mut().resource_mut::<Target>().size = old;
    run(&mut app);
    app.world_mut().resource_mut::<Target>().size = UVec2::new(8, 4);
    assert_eq!(size(&app), (24, 12));
    assert!(picture(&app).wrong(|_, _| GREEN).is_empty());
    run(&mut app);
    assert_eq!(size(&app), (8, 4));
    assert!(picture(&app).wrong(|_, _| GREEN).is_empty());
}

#[test]
fn a_scale_that_is_no_number_above_zero_follows_the_window_and_an_extreme_one_breaks_nothing() {
    let folder = Folder::new("scales");
    folder.write(
        "page.css",
        format!("{BASE} div {{ width: 10px; height: 5px; background: rgb(255, 0, 0) }}"),
    );
    folder.write("page.html", page("<div></div><p>XX</p>"));
    let mut app = ui_app(&folder, 32, 16);
    let entity = show_page(&mut app);
    let at_scale_1 = Viewport {
        width: 32.0,
        height: 16.0,
        scale: 1.0,
    };
    for scale in [0.0, -0.0, -1.0, f32::NEG_INFINITY, f32::INFINITY, f32::NAN] {
        document_mut(&mut app, entity).scale = Some(scale);
        run(&mut app);
        assert_eq!(instance(&app, entity).viewport(), at_scale_1, "{scale}");
        assert_eq!(picture(&app).at(1, 1), RED, "{scale}");
    }
    // At these scales the viewport or the boxes overflow.
    for scale in [f32::MIN_POSITIVE, 1e-30, 1e30, f32::MAX] {
        document_mut(&mut app, entity).scale = Some(scale);
        for _ in 0..3 {
            run(&mut app);
        }
    }
    document_mut(&mut app, entity).scale = Some(1.0);
    run(&mut app);
    let image = picture(&app);
    assert_eq!([image.at(9, 4), image.at(10, 4)], [RED, BLUE]);
}

#[test]
fn a_scale_past_a_sixteenth_or_sixteen_lays_the_document_out_at_that_end() {
    let folder = Folder::new("scale-ends");
    folder.write(
        "page.css",
        format!("{BASE} div {{ width: 1px; height: 1px; background: rgb(255, 0, 0) }}"),
    );
    folder.write("page.html", page("<div></div>"));
    let mut app = ui_app(&folder, 32, 16);
    let entity = show_page(&mut app);
    for (scale, end) in [
        (f32::MIN_POSITIVE, 1.0 / 16.0),
        (1e-30, 1.0 / 16.0),
        (1e30, 16.0),
        (f32::MAX, 16.0),
    ] {
        document_mut(&mut app, entity).scale = Some(scale);
        run(&mut app);
        let viewport = Viewport {
            width: 32.0 / end,
            height: 16.0 / end,
            scale: end,
        };
        assert_eq!(instance(&app, entity).viewport(), viewport, "{scale}");
    }
    // The document was drawn at the last scale, 16: the box of 1px covers 16 pixels.
    let image = picture(&app);
    assert_eq!([image.at(15, 15), image.at(16, 15)], [RED, BLUE]);
}
