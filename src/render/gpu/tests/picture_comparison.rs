//! The comparison of pictures: what passes, what does not, and how it reports
//! a difference.

use std::{fs, path::Path};

use crate::render::testing::{ui_common::*, *};

/// A picture of one color.
fn plain(width: u32, height: u32, color: [u8; 4]) -> Rgba {
    Rgba {
        width,
        height,
        rgba: color.repeat((width * height) as usize),
    }
}

#[test]
fn a_picture_shifted_by_one_pixel_does_not_pass() {
    let view = PictureView::of(&cases_dir().join("pictures-boxes"))
        .unwrap()
        .unwrap();
    let picture = recorded(&cases_dir().join("pictures-boxes/fills.html"), &view).unwrap();
    assert!(compare("same", &picture, &picture).is_small());
    let width = picture.width as usize;
    for (by, axis) in [(1, "right"), (width, "down")] {
        let mut shifted = pixels(&picture).to_vec();
        shifted.rotate_right(by);
        let shifted = Rgba {
            rgba: shifted.concat(),
            ..picture
        };
        assert!(!compare(axis, &picture, &shifted).is_small(), "{axis}");
    }
}

#[test]
fn only_pixels_that_are_off_by_more_than_the_tolerance_count_as_different() {
    let gray = [100, 100, 100, 255];
    let chromium = plain(10, 10, gray);
    let off = |pixels: &[(usize, [u8; 4])]| {
        let mut ours = plain(10, 10, gray);
        for &(at, color) in pixels {
            ours.rgba[at * 4..][..4].copy_from_slice(&color);
        }
        compare("case", &chromium, &ours)
    };
    let near = off(&[(3, [108, 92, 100, 255])]);
    assert_eq!((near.percent, near.difference), (0.0, 8));
    let far = off(&[(12, [100, 109, 100, 255]), (57, [100, 100, 10, 255])]);
    assert_eq!((far.percent, far.difference), (2.0, 90));
    assert_eq!(
        far.message,
        "case: 2 of 100 pixels differ (2.000 %, at most 0.5 %), the worst at 7 5 by 90 (at most 96): chromium [100, 100, 100], ours [100, 100, 10]"
    );
}

#[test]
fn half_a_percent_of_differing_pixels_pass_and_one_more_does_not() {
    let gray = [100, 100, 100, 255];
    let chromium = plain(40, 25, gray);
    let off = |count: usize, value: u8| {
        let mut ours = plain(40, 25, gray);
        for pixel in ours.rgba.as_chunks_mut::<4>().0.iter_mut().take(count) {
            pixel[2] = value;
        }
        compare("case", &chromium, &ours)
    };
    assert!(off(5, 196).is_small());
    assert!(!off(6, 196).is_small());
    assert!(!off(1, 197).is_small());
    assert!(off(1000, 108).is_small());
    // A darker pixel counts as a brighter one.
    assert!(off(5, 4).is_small());
    assert!(!off(5, 3).is_small());
}

#[test]
fn the_first_of_the_worst_pixels_is_named_by_its_column_and_row() {
    let mut ours = plain(20, 3, [0, 0, 0, 255]);
    for (at, value) in [(5, 10), (2 * 20 + 7, 50), (2 * 20 + 9, 50)] {
        ours.rgba[at * 4] = value;
    }
    let picture = compare("case", &plain(20, 3, [0, 0, 0, 255]), &ours);
    assert!(
        picture
            .message
            .contains("3 of 60 pixels differ (5.000 %, at most 0.5 %), the worst at 7 2 by 50 "),
        "{}",
        picture.message
    );
}

#[test]
fn a_missing_and_a_differently_sized_picture_fail_the_comparison_by_name() {
    let group = cases_dir().join("pictures-boxes");
    let mut view = PictureView::of(&group).unwrap().unwrap();
    let missing = recorded(&group.join("no-such-case.html"), &view).unwrap_err();
    assert!(
        missing.starts_with("pictures-boxes/no-such-case.png: ")
            && missing.ends_with("; record it"),
        "{missing}"
    );
    view.pixels = (100, 200);
    assert_eq!(
        recorded(&group.join("fills.html"), &view).unwrap_err(),
        "pictures-boxes/fills.png: the picture is 200x200, its group's are 100x200; record it"
    );
}

#[test]
fn the_pictures_of_a_difference_are_the_expected_the_actual_and_how_far_they_are_off() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("bevy-html-ui-pictures-{}", std::process::id()));
    let chromium = plain(3, 2, [100, 100, 100, 255]);
    let mut ours = plain(3, 2, [100, 100, 100, 255]);
    ours.rgba[4..8].copy_from_slice(&[100, 90, 103, 255]);
    ours.rgba[20..24].copy_from_slice(&[0, 100, 100, 255]);
    write_pictures(&dir, "group/a-case.html", &chromium, &ours);
    let read = |what: &str| {
        let file = fs::read(dir.join(format!("group-a-case-{what}.png")))
            .unwrap_or_else(|error| panic!("{what}: {error}"));
        decode_png(&file, 16).unwrap()
    };
    let written = ["expected", "actual", "difference"].map(read);
    let files = fs::read_dir(&dir).unwrap().count();
    fs::remove_dir_all(&dir).unwrap();
    let gray = |value: u8| [value, value, value, 255];
    let difference = [gray(0), gray(40), gray(0), gray(0), gray(0), gray(255)].concat();
    assert_eq!(written[0], chromium);
    assert_eq!(written[1], ours);
    assert_eq!((written[2].width, written[2].height), (3, 2));
    assert_eq!(written[2].rgba, difference);
    assert_eq!(files, 3);
}
