//! Picture groups: their viewports, and what can be wrong with their files.

use std::{fs, path::Path};

use bevy_html_ui::Viewport;

use super::{cases::entries, html_files};

/// Marker file of a picture group, for whose cases the recorder also takes a
/// screenshot, `<name>.png`.
///
/// Its one line is the viewport: `<width>x<height>`, or
/// `<width>x<height>@<scale>`.
pub const PICTURES: &str = "pictures";

/// The largest side of a picture, in pixels.
pub const MAX_PICTURE_SIZE: u32 = 4096;

/// The viewport of a picture group.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PictureView {
    pub viewport: Viewport,
    /// The width and height of its pictures.
    pub pixels: (u32, u32),
}

impl PictureView {
    /// The viewport that the [`PICTURES`] file of the group directory `dir`
    /// names. `None` if the group has no such file.
    pub fn of(dir: &Path) -> Result<Option<PictureView>, String> {
        let path = dir.join(PICTURES);
        if !path.exists() {
            return Ok(None);
        }
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        PictureView::parse(text.trim()).map(Some).ok_or_else(|| {
            format!(
                "{}: `{}` is not `<width>x<height>` or `<width>x<height>@<scale>` with a whole number of pixels, at most {MAX_PICTURE_SIZE} a side",
                path.display(),
                text.trim()
            )
        })
    }

    fn parse(line: &str) -> Option<PictureView> {
        let (size, scale) = line.split_once('@').unwrap_or((line, "1"));
        let (width, height) = size.split_once('x')?;
        let (width, height): (u32, u32) = (width.parse().ok()?, height.parse().ok()?);
        let scale: f64 = scale.parse().ok()?;
        let pixels = |side: u32| {
            let pixels = f64::from(side) * scale;
            // Most decimal scales are not exact in binary.
            ((pixels - pixels.round()).abs() < 1e-9
                && (1.0..=f64::from(MAX_PICTURE_SIZE)).contains(&pixels.round()))
            .then_some(pixels.round() as u32)
        };
        Some(PictureView {
            viewport: Viewport {
                width: width as f32,
                height: height as f32,
                scale: scale as f32,
            },
            pixels: (pixels(width)?, pixels(height)?),
        })
    }
}

/// The size that the header of a PNG file names. `None` if it is not a PNG.
pub fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    let header = png.strip_prefix(b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR")?;
    let (width, rest) = header.split_first_chunk()?;
    let (height, _) = rest.split_first_chunk()?;
    Some((u32::from_be_bytes(*width), u32::from_be_bytes(*height)))
}

/// A message for each problem with the pictures below the cases directory
/// `dir`: an unreadable [`PICTURES`] file, a case without a picture of its
/// group's size, and a picture that belongs to no picture case.
pub fn picture_problems(dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for group in entries(dir).into_iter().filter(|path| path.is_dir()) {
        let view = match PictureView::of(&group) {
            Ok(view) => view,
            Err(problem) => {
                problems.push(problem);
                continue;
            }
        };
        if let Some(view) = view {
            let cases = html_files(&group);
            problems.extend(cases.iter().filter_map(|case| picture_problem(case, view)));
        }
        let files = entries(&group);
        let is_picture_group = view.is_some();
        problems.extend(
            files
                .iter()
                .filter(|file| file.extension().is_some_and(|extension| extension == "png"))
                .filter_map(|picture| stray_picture(picture, is_picture_group)),
        );
    }
    problems
}

/// What is wrong with the picture of `case`, a case of a picture group.
fn picture_problem(case: &Path, view: PictureView) -> Option<String> {
    let picture = case.with_extension("png");
    let name = picture.display();
    let Ok(png) = fs::read(&picture) else {
        return Some(format!(
            "{name}: no picture; record it (see tests/ui/README.md)"
        ));
    };
    let Some(size) = png_size(&png) else {
        return Some(format!("{name}: not a PNG file; record it"));
    };
    (size != view.pixels).then(|| {
        format!(
            "{name}: the picture is {}x{}, its group's are {}x{}; record it",
            size.0, size.1, view.pixels.0, view.pixels.1
        )
    })
}

/// Why `picture` belongs to no picture case, if it does not.
fn stray_picture(picture: &Path, is_picture_group: bool) -> Option<String> {
    if !picture.with_extension("html").is_file() {
        Some(format!(
            "{}: there is no .html case for it",
            picture.display()
        ))
    } else if !is_picture_group {
        Some(format!(
            "{}: its group has no `{PICTURES}` file",
            picture.display()
        ))
    } else {
        None
    }
}

/// A message for each file in `images` that has the name of the picture of a
/// case below the cases directory `dir`. Chromium loads a case with both
/// files beside it, where one would replace the other.
pub fn image_problems(dir: &Path, images: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for group in entries(dir).into_iter().filter(|path| path.is_dir()) {
        for image in entries(images) {
            let name = image.file_name().unwrap_or_default();
            let case = group.join(name).with_extension("html");
            if case.is_file() {
                problems.push(format!(
                    "{}: named as the picture of {}; rename one of them",
                    image.display(),
                    case.display()
                ));
            }
        }
    }
    problems
}
