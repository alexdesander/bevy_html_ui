//! Compares every picture case of `tests/ui` with what Chromium drew.

use std::{fs, io::ErrorKind, path::Path};

use super::{Drawing, Image};
use crate::{
    Document,
    render::testing::{replay, ui_common::*, *},
};

/// A document texture over white. The colors are premultiplied and encoded, so
/// they are blended as encoded values.
fn over_white(image: &Image) -> Rgba {
    let mut rgba = image.texels.clone();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let white = 255 - pixel[3];
        *pixel = pixel.map(|value| value.saturating_add(white));
    }
    Rgba {
        width: image.width,
        height: image.height,
        rgba,
    }
}

/// Uploads the image files that `document` uses.
fn add_images(drawing: &mut Drawing, document: &Document) {
    for image in document.images() {
        if let Some(file) = image_file(&image.source) {
            drawing.add_image(&image.source.url, &file);
        }
    }
}

#[test]
fn every_picture_case_looks_as_it_does_in_chromium() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ui-pictures");
    if let Err(error) = fs::remove_dir_all(&dir) {
        assert_eq!(error.kind(), ErrorKind::NotFound, "{error}");
    }
    let mut fonts = AhemFonts::new();
    let (mut pictures, mut failures) = (Vec::new(), Vec::new());
    for group in groups() {
        let Some(view) = PictureView::of(&cases_dir().join(&group)).unwrap() else {
            continue;
        };
        for case in cases(&group) {
            let name = case_name(&case);
            let expected = match recorded(&case, &view) {
                Ok(expected) => expected,
                Err(failure) => {
                    failures.push(failure);
                    continue;
                }
            };
            let mut document = match styled_document_in(&case, view.viewport) {
                Ok(document) => document,
                Err(failure) => {
                    failures.push(failure);
                    continue;
                }
            };
            document.update(&mut fonts.env());
            if let Err(failure) = replay(
                &name,
                &sidecar(&case, "input").unwrap(),
                &mut document,
                &mut fonts.env(),
            ) {
                failures.push(failure);
                continue;
            }
            add_images(&mut drawing, &document);
            let encoded = drawing.encode(&document);
            let actual = over_white(&drawing.draw(&encoded));
            assert_eq!((actual.width, actual.height), view.pixels, "{name}");
            let picture = compare(&name, &expected, &actual);
            if !picture.is_small() {
                write_pictures(&dir, &name, &expected, &actual);
            }
            pictures.push(picture);
        }
    }
    drawing.finish();
    if let Err(failure) = check_pictures(&pictures, &exceptions()) {
        failures.push(failure);
    }
    assert!(!pictures.is_empty(), "no picture cases");
    assert!(
        failures.is_empty(),
        "\n{}\n\nThe pictures that differ are in {}. One that bevy_html_ui keeps needs a line `picture <case> <max percent>/<max difference> — <reason>` in tests/ui/exceptions.txt (see tests/ui/README.md).",
        failures.join("\n"),
        dir.display()
    );
}

#[test]
fn no_case_passes_drawn_one_pixel_off_not_even_with_its_exception() {
    let Some(mut drawing) = Drawing::new() else {
        return;
    };
    let mut fonts = AhemFonts::new();
    let mut drawn = Vec::new();
    for group in groups() {
        let Some(view) = PictureView::of(&cases_dir().join(&group)).unwrap() else {
            continue;
        };
        for case in cases(&group) {
            let mut document = styled_document_in(&case, view.viewport).unwrap();
            document.update(&mut fonts.env());
            add_images(&mut drawing, &document);
            let encoded = drawing.encode(&document);
            let actual = over_white(&drawing.draw(&encoded));
            drawn.push((case_name(&case), recorded(&case, &view).unwrap(), actual));
        }
    }
    drawing.finish();
    assert!(!drawn.is_empty());
    let mut unnoticed = Vec::new();
    for by in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
        let pictures: Vec<PictureDifference> = drawn
            .iter()
            .map(|(case, chromium, ours)| compare(case, chromium, &shifted(ours, by)))
            .collect();
        let failures = check_pictures(&pictures, &exceptions()).unwrap_err();
        unnoticed.extend(
            pictures
                .iter()
                .filter(|picture| !failures.contains(&picture.message))
                .map(|picture| format!("{by:?}: {}", picture.message)),
        );
    }
    assert!(unnoticed.is_empty(), "\n{}", unnoticed.join("\n"));
}

/// Moves the content of `image` by `by` pixels. What leaves at one edge comes
/// back at the other.
fn shifted(image: &Rgba, by: [isize; 2]) -> Rgba {
    let (width, height) = (image.width as isize, image.height as isize);
    let at = |x: isize, y: isize| {
        pixels(image)[(y.rem_euclid(height) * width + x.rem_euclid(width)) as usize]
    };
    let rgba = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| at(x - by[0], y - by[1]))
        .collect();
    Rgba { rgba, ..*image }
}

#[test]
fn a_transparent_pixel_is_white_and_a_half_transparent_one_blends_with_it() {
    let image = Image {
        width: 2,
        height: 1,
        texels: vec![0, 0, 0, 0, 100, 0, 50, 128],
    };
    assert_eq!(
        over_white(&image).rgba,
        [255, 255, 255, 255, 227, 127, 177, 255]
    );
}
