//! The pictures of picture groups: every case has one of the right size, and
//! the checks for that find what is wrong.

use crate::{
    scratch::Scratch,
    ui_common::{PICTURES, PictureView, cases_dir, groups, picture_problems},
};

#[test]
fn every_picture_case_has_a_picture_of_its_groups_size_and_every_picture_a_case() {
    let problems = picture_problems(&cases_dir());
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
    let views: Vec<PictureView> = groups()
        .into_iter()
        .filter_map(|group| PictureView::of(&cases_dir().join(group)).unwrap())
        .collect();
    assert!(
        views.iter().any(|view| view.viewport.scale == 2.0),
        "no picture group at scale 2"
    );
}

/// The start of a PNG file, up to the size that it names.
fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend(width.to_be_bytes());
    png.extend(height.to_be_bytes());
    png
}

#[test]
fn a_missing_an_orphaned_and_a_differently_sized_picture_are_problems_that_name_it() {
    let dir = Scratch::new("pictures");
    for group in ["bad", "good", "plain"] {
        dir.create_dir(group);
    }
    dir.write("bad/pictures", b"20x10@x\n");
    dir.write("good/pictures", b"20x10@2\n");
    for case in ["fine", "missing", "small", "text"] {
        dir.write(&format!("good/{case}.html"), b"");
    }
    dir.write("good/fine.png", png_header(40, 20));
    dir.write("good/small.png", png_header(20, 10));
    dir.write("good/text.png", b"not a picture");
    dir.write("good/orphan.png", png_header(40, 20));
    dir.write("plain/case.html", b"");
    dir.write("plain/case.png", png_header(40, 20));
    let problems = picture_problems(dir.root());
    let expected = [
        (
            "bad/pictures",
            "`20x10@x` is not `<width>x<height>` or `<width>x<height>@<scale>` with a whole number of pixels, at most 4096 a side",
        ),
        (
            "good/missing.png",
            "no picture; record it (see tests/ui/README.md)",
        ),
        (
            "good/small.png",
            "the picture is 20x10, its group's are 40x20; record it",
        ),
        ("good/text.png", "not a PNG file; record it"),
        ("good/orphan.png", "there is no .html case for it"),
        ("plain/case.png", "its group has no `pictures` file"),
    ]
    .map(|(file, problem)| format!("{}: {problem}", dir.path(file).display()));
    assert_eq!(problems, expected);
}

#[test]
fn a_pictures_file_names_a_viewport_with_whole_pixels() {
    let dir = Scratch::new("views");
    assert_eq!(PictureView::of(dir.root()), Ok(None));
    let view = |line: &str| {
        dir.write(PICTURES, line);
        PictureView::of(dir.root())
    };
    let sizes: Vec<_> = ["200x100\n", "200x100@2", "10x20@1.5"]
        .into_iter()
        .map(|line| {
            let view = view(line).unwrap().unwrap();
            (view.viewport.width, view.viewport.scale, view.pixels)
        })
        .collect();
    let bad = [
        "",
        "200",
        "200x",
        "0x10",
        "-1x10",
        "10x10@0",
        "10x10@-1",
        "10x10@inf",
        "10x10@nan",
        "15x10@1.5",
        "10x10\n20x20",
        "10x10@1@2",
        "x10",
        "1 x 1",
        "1x2049@2",
    ]
    .map(|line| view(line).is_err());
    assert_eq!(
        sizes,
        [
            (200.0, 1.0, (200, 100)),
            (200.0, 2.0, (400, 200)),
            (10.0, 1.5, (15, 30)),
        ]
    );
    assert_eq!(bad, [true; 15]);
}

#[test]
fn a_pictures_file_may_name_any_scale_at_which_both_sides_are_whole_pixels() {
    let dir = Scratch::new("scales");
    let pixels = ["100x100@1.2", "200x100@1.15", "200x100@1.1", "100x50@1.1"].map(|line| {
        dir.write(PICTURES, line);
        PictureView::of(dir.root()).map(|view| view.unwrap().pixels)
    });
    assert_eq!(
        pixels,
        [
            Ok((120, 120)),
            Ok((230, 115)),
            Ok((220, 110)),
            Ok((110, 55)),
        ]
    );
}

#[test]
fn a_pictures_file_is_accepted_exactly_if_both_sides_are_whole_pixels_at_most_4096() {
    let dir = Scratch::new("sides");
    let pixels = |line: &str| {
        dir.write(PICTURES, line);
        PictureView::of(dir.root())
            .ok()
            .map(|view| view.unwrap().pixels)
    };
    let mut wrong = Vec::new();
    for hundredths in 1..=400 {
        for side in [1, 7, 100, 250, 1025, 4096, 4097] {
            let whole = side * hundredths % 100 == 0 && side * hundredths <= 409_600;
            let expected = whole.then_some((side * hundredths / 100, hundredths));
            let scale = f64::from(hundredths) / 100.0;
            let mut check = |line: String, expected| {
                let actual = pixels(&line);
                if actual != expected {
                    wrong.push(format!("{line}: {actual:?}, not {expected:?}"));
                }
            };
            check(format!("{side}x100@{scale}"), expected);
            check(
                format!("100x{side}@{scale}"),
                expected.map(|(side, whole)| (whole, side)),
            );
        }
    }
    // Nearly whole is not whole.
    for line in ["1000x1000@1.00001", "1000x1000@0.99999", "1x1@1.0000001"] {
        if let Some(pixels) = pixels(line) {
            wrong.push(format!("{line}: {pixels:?}"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_pictures_file_that_names_too_large_a_picture_is_a_problem_that_names_the_limit() {
    let dir = Scratch::new("limit");
    dir.create_dir("group");
    dir.write("group/pictures", "4097x10");
    let problems = picture_problems(dir.root());
    let name = dir.path("group/pictures").display().to_string();
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].contains(&name) && problems[0].contains("4096"),
        "{}",
        problems[0]
    );
}

#[test]
fn a_pictures_file_that_cannot_be_read_is_one_problem_and_the_other_groups_are_still_checked() {
    let dir = Scratch::new("unread");
    dir.create_dir("a/pictures");
    dir.create_dir("b");
    dir.write("b/pictures", "20x10");
    dir.write("b/case.html", "");
    let problems = picture_problems(dir.root());
    let name = |file: &str| format!("{}: ", dir.path(file).display());
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].starts_with(&name("a/pictures")), "{problems:?}");
    assert!(problems[1].starts_with(&name("b/case.png")), "{problems:?}");
}

#[test]
fn a_pictures_file_that_is_no_text_is_a_problem_that_names_it() {
    let dir = Scratch::new("no-text");
    dir.create_dir("group");
    dir.write("group/pictures", b"200x200@\xff");
    let problems = picture_problems(dir.root());
    let name = dir.path("group/pictures").display().to_string();
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains(&name), "{}", problems[0]);
}

#[test]
fn a_picture_that_ends_within_its_header_or_starts_with_another_chunk_is_not_a_png_file() {
    let dir = Scratch::new("headers");
    dir.create_dir("group");
    let write = |file: &str, content: &[u8]| dir.write(&format!("group/{file}"), content);
    write("pictures", b"20x10");
    write("case.html", b"");
    let header = png_header(20, 10);
    let other_chunk = [&header[..12], b"IDAT", &header[16..]].concat();
    let problems = [&header[..0], &header[..18], &header[..22], &other_chunk].map(|png| {
        write("case.png", png);
        picture_problems(dir.root())
    });
    write("case.png", &header);
    let whole = picture_problems(dir.root());
    let problem = format!(
        "{}: not a PNG file; record it",
        dir.path("group/case.png").display()
    );
    assert_eq!(problems, [(); 4].map(|_| vec![problem.clone()]));
    assert_eq!(whole, Vec::<String>::new());
}
