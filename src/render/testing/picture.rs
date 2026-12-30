//! Compares pictures of this UI with those that Chromium drew.

use std::{fs, path::Path};

use super::{
    Rgba, decode_png,
    ui_common::{PictureBound, PictureDifference, PictureView, case_name},
};

/// A pixel counts as equal if no channel is off by more than this, of 255.
const TOLERANCE: u8 = 8;

/// The largest difference in red, green or blue.
pub fn distance(a: [u8; 4], b: [u8; 4]) -> u8 {
    (0..3)
        .map(|channel| a[channel].abs_diff(b[channel]))
        .max()
        .unwrap_or(0)
}

/// The pixels of a picture, row by row.
pub fn pixels(image: &Rgba) -> &[[u8; 4]] {
    image.rgba.as_chunks::<4>().0
}

/// Compares two pictures of the same size. The message of the result names
/// them `case`.
pub fn compare(case: &str, chromium: &Rgba, ours: &Rgba) -> PictureDifference {
    let (expected, actual) = (pixels(chromium), pixels(ours));
    let distances = || {
        expected
            .iter()
            .zip(actual)
            .map(|(expected, actual)| distance(*expected, *actual))
    };
    let differing = distances().filter(|&distance| distance > TOLERANCE).count();
    let percent = differing as f64 * 100.0 / expected.len() as f64;
    let difference = distances().max().unwrap_or(0);
    // The first of the pixels that are off the most.
    let worst = distances()
        .position(|distance| distance == difference)
        .unwrap_or(0);
    let PictureBound {
        percent: most,
        difference: farthest,
    } = PictureBound::DEFAULT;
    PictureDifference {
        case: case.to_owned(),
        percent,
        difference,
        message: format!(
            "{case}: {differing} of {} pixels differ ({percent:.3} %, at most {most} %), the worst at {} {} by {difference} (at most {farthest}): chromium {:?}, ours {:?}",
            expected.len(),
            worst % chromium.width as usize,
            worst / chromium.width as usize,
            &expected[worst][..3],
            &actual[worst][..3],
        ),
    }
}

/// Writes three PNG files named after `case` into `dir`: the picture of
/// Chromium, that of this UI, and how far each pixel is off. The last one is
/// in shades of gray, and white from a distance of 64 on.
pub fn write_pictures(dir: &Path, case: &str, chromium: &Rgba, ours: &Rgba) {
    let rgba = pixels(chromium)
        .iter()
        .zip(pixels(ours))
        .flat_map(|(expected, actual)| {
            let gray = distance(*expected, *actual).saturating_mul(4);
            [gray, gray, gray, 255]
        })
        .collect();
    let difference = Rgba { rgba, ..*chromium };
    let name = case.trim_end_matches(".html").replace('/', "-");
    fs::create_dir_all(dir).unwrap();
    for (what, picture) in [
        ("expected", chromium),
        ("actual", ours),
        ("difference", &difference),
    ] {
        let file = fs::File::create(dir.join(format!("{name}-{what}.png"))).unwrap();
        let mut encoder = png::Encoder::new(file, picture.width, picture.height);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&picture.rgba).unwrap();
        writer.finish().unwrap();
    }
}

/// The picture that Chromium drew of `case`. It has to be of the size that
/// `view` gives for the group.
pub fn recorded(case: &Path, view: &PictureView) -> Result<Rgba, String> {
    let path = case.with_extension("png");
    let name = case_name(&path);
    let file = fs::read(&path).map_err(|error| format!("{name}: {error}; record it"))?;
    let image =
        decode_png(&file, u32::from(u16::MAX)).map_err(|error| format!("{name}: {error}"))?;
    if (image.width, image.height) != view.pixels {
        return Err(format!(
            "{name}: the picture is {}x{}, its group's are {}x{}; record it",
            image.width, image.height, view.pixels.0, view.pixels.1
        ));
    }
    Ok(image)
}
