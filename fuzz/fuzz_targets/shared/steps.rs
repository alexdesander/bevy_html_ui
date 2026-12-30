//! How an input is read as a style sheet and a sequence of steps.

use std::borrow::Cow;

/// The largest input, in bytes.
const MAX_INPUT: usize = 4 << 10;

/// The style sheet of an input, and the bytes of its steps for [`steps`].
/// `None` if the input is larger than [`MAX_INPUT`].
///
/// The bytes up to the first zero byte are the sheet's CSS, as UTF-8 with
/// invalid sequences replaced. The bytes after it are the steps.
pub fn sheet_and_steps(bytes: &[u8]) -> Option<(Cow<'_, str>, &[u8])> {
    if bytes.len() > MAX_INPUT {
        return None;
    }
    let split = bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len());
    let css = String::from_utf8_lossy(&bytes[..split]);
    Some((css, bytes.get(split + 1..).unwrap_or_default()))
}

/// The steps in `bytes`, each of four bytes, and at most `max` of them.
pub fn steps(bytes: &[u8], max: usize) -> impl Iterator<Item = [usize; 4]> {
    let (steps, _) = bytes.as_chunks::<4>();
    steps.iter().take(max).map(|step| step.map(usize::from))
}
