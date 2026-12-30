//! How a file on disk and a new recording differ.

use crate::{image, shared::MAX_PICTURE_SIZE};

/// How the pixels of a picture on disk and of a new one differ.
pub fn picture_difference(old: &[u8], new: &[u8]) -> Option<String> {
    let decode = |png: &[u8]| image::decode_png(png, MAX_PICTURE_SIZE);
    let (old, new) = match (decode(old), decode(new)) {
        (Ok(old), Ok(new)) => (old, new),
        (Err(error), _) | (_, Err(error)) => {
            return Some(format!("the picture cannot be read: {error}"));
        }
    };
    if (old.width, old.height) != (new.width, new.height) {
        return Some(format!(
            "the picture is {}x{}, Chromium's is {}x{}",
            old.width, old.height, new.width, new.height
        ));
    }
    let width = new.width as usize;
    let (old, new) = (old.rgba.as_chunks::<4>().0, new.rgba.as_chunks::<4>().0);
    let mut pixels = old.iter().zip(new);
    let first = pixels.position(|(old, new)| old != new)?;
    let rest = pixels.filter(|(old, new)| old != new).count();
    Some(format!(
        "{} pixels of the picture differ, first at {} {}: picture {:?}, Chromium {:?}",
        rest + 1,
        first % width,
        first / width,
        old[first],
        new[first]
    ))
}

/// The first line where a fixture on disk and a new recording differ.
pub fn first_difference(old: &str, new: &str) -> Option<String> {
    if old.is_empty() {
        return Some("no fixture".into());
    }
    let mut old_lines = old.lines();
    let mut new_lines = new.lines();
    for number in 1.. {
        match (old_lines.next(), new_lines.next()) {
            (None, None) => break,
            (old, new) if old == new => {}
            (old, new) => {
                return Some(format!(
                    "line {number}: fixture `{}`, Chromium `{}`",
                    old.unwrap_or("(end)"),
                    new.unwrap_or("(end)")
                ));
            }
        }
    }
    None
}
