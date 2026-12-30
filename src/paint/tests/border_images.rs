//! Border images.

use super::*;

#[test]
fn a_border_image_replaces_the_border_by_at_most_nine_areas_and_falls_back_to_it() {
    let areas = |value: &str| {
        let css = format!(
            "div {{ width: 20px; height: 10px; border: 5px solid; border-image: {value} }}"
        );
        let document = painted(&css, "<div></div>");
        (
            lines(&document, "image").len(),
            lines(&document, "border").len(),
        )
    };
    let gradient = "linear-gradient(red, blue)";
    for (value, expected) in [
        (format!("{gradient} 5"), (8, 0)),
        (format!("{gradient} 5 fill"), (9, 0)),
        (format!("{gradient} 5 fill / 1px round"), (9, 0)),
        // The slices overlap, so only the corners are left.
        (format!("{gradient} 60%"), (4, 0)),
        (format!("{gradient} 0"), (0, 0)),
        (format!("{gradient} 5 0"), (2, 0)),
        (
            "linear-gradient(transparent, transparent) 5".to_owned(),
            (0, 0),
        ),
        ("none 5".to_owned(), (0, 1)),
        // A file that is not loaded.
        ("url(a.png) 5".to_owned(), (0, 1)),
    ] {
        assert_eq!(areas(&value), expected, "{value}");
    }
}

#[test]
fn a_border_image_of_a_file_names_the_part_each_tile_shows_and_reduces_widths_that_do_not_fit() {
    let mut document = painted(
        "div { width: 10px; height: 10px; border: 5px solid; \
         border-image: url(a.png) 8 / 30px 10px round }",
        "<div></div>",
    );
    let id = document.images().next().unwrap().id;
    let size = crate::ImageState::Loaded {
        width: 32,
        height: 24,
    };
    document.set_image(id, size);
    document.paint();
    // The heights are 60 of 20 pixels, so each width is a third of what it
    // is, rounded down; nothing is left for the sides.
    assert_eq!(
        lines(&document, "image"),
        [
            "image div 0 0 3 10 tile 0 0 3 10 spacing 0 0 repeat false false file \"a.png\" source 0 0 8 8",
            "image div 3 0 14 10 tile 3 0 14 10 spacing 0 0 repeat false false file \"a.png\" source 8 0 16 8",
            "image div 17 0 3 10 tile 17 0 3 10 spacing 0 0 repeat false false file \"a.png\" source 24 0 8 8",
            "image div 0 10 3 10 tile 0 10 3 10 spacing 0 0 repeat false false file \"a.png\" source 0 16 8 8",
            "image div 3 10 14 10 tile 3 10 14 10 spacing 0 0 repeat false false file \"a.png\" source 8 16 16 8",
            "image div 17 10 3 10 tile 17 10 3 10 spacing 0 0 repeat false false file \"a.png\" source 24 16 8 8",
        ]
    );
    document.set_image(id, crate::ImageState::Failed);
    document.paint();
    assert_eq!(lines(&document, "image"), Vec::<String>::new());
    assert_eq!(lines(&document, "border").len(), 1);
}

#[test]
fn a_background_is_also_under_a_border_image_but_not_under_an_opaque_border_in_its_place() {
    let css = "div { width: 20px; height: 10px; border: 5px solid; \
               border-image: url(a.png) 8; background: linear-gradient(red, blue), lime }";
    let mut document = painted(css, "<div></div>");
    let id = document.images().next().unwrap().id;
    let mut check = |state: Option<crate::ImageState>, background: &str| {
        if let Some(state) = state {
            document.set_image(id, state);
            document.paint();
        }
        let images = lines(&document, "image");
        assert!(images[0].starts_with(background), "{state:?}: {images:?}");
    };
    check(None, "image div 5 5 20 10 ");
    let size = crate::ImageState::Loaded {
        width: 32,
        height: 24,
    };
    check(Some(size), "image div 0 0 30 20 ");
    check(Some(crate::ImageState::Failed), "image div 5 5 20 10 ");

    let css = "div { width: 20px; height: 10px; border: 5px solid; \
               border-image: linear-gradient(transparent, transparent) 5; \
               background: linear-gradient(red, blue), lime }";
    let document = painted(css, "<div></div>");
    let images = lines(&document, "image");
    assert!(images[0].starts_with("image div 0 0 30 20 "), "{images:?}");
    assert_eq!(lines(&document, "fill"), Vec::<String>::new());
}

#[test]
fn tiles_of_a_border_image_of_a_file_show_whole_pixels_and_start_where_their_slice_does() {
    let mut document = painted(
        "div { width: 40px; height: 4px; border: 4px solid; \
         border-image: url(a.png) 10% / 4px round stretch }",
        "<div></div>",
    );
    let id = document.images().next().unwrap().id;
    let size = crate::ImageState::Loaded {
        width: 25,
        height: 40,
    };
    document.set_image(id, size);
    document.paint();
    // 2.5 to 22.5 of the image's 25 pixels, in pixels of the document.
    let images = lines(&document, "image");
    assert_eq!(
        images[1],
        "image div 4 0 40 4 tile 3.5 0 21 4 spacing 0 0 repeat true false file \"a.png\" source 2 0 21 4"
    );
    // Stretched ones show what is sliced.
    assert!(images[3].ends_with("source 0 4 2.5 32"), "{}", images[3]);
}

#[test]
fn extreme_shadows_and_border_images_paint_finite_numbers() {
    let values = ["0", "1e38px", "1e-38px", "calc(1e38px * 1e38)", "3px"];
    let check = |css: &str, scale: f32| {
        let css = format!(
            "body {{ margin: 0 }} div {{ width: 20px; height: 10px; border: 3px solid; {css} }}"
        );
        let mut document = painted_at(&css, "<div></div><span><div></div></span>", scale);
        let ids: Vec<_> = document.images().map(|image| image.id).collect();
        for id in ids {
            let size = crate::ImageState::Loaded {
                width: u32::MAX,
                height: 1,
            };
            document.set_image(id, size);
        }
        document.paint();
        let dump = dump::display_list(&document);
        assert!(
            !dump.contains("NaN") && !dump.contains("inf"),
            "{css}: {dump}"
        );
    };
    for a in values {
        for b in values {
            for scale in [1.0, 2.5] {
                check(
                    &format!(
                        "box-shadow: {a} {b} {b} {a}, inset {b} {a} {a} {b}; border-radius: {a}"
                    ),
                    scale,
                );
                for image in [
                    "url(a.png)",
                    "linear-gradient(red, blue)",
                    "radial-gradient(red, blue)",
                ] {
                    for repeat in ["round", "space", "repeat", "stretch"] {
                        check(
                            &format!("border-image: {image} 1e38 1e-38 fill / {a} / {b} {repeat}"),
                            scale,
                        );
                        check(
                            &format!(
                                "border-image: {image} 1e-38% 3 fill / 1e38 {a} / 1e38 {b} {repeat}"
                            ),
                            scale,
                        );
                    }
                }
            }
        }
    }
}
