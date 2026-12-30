//! Checks blobs before they get into the buffer that the shader reads.
//!
//! The shader trusts the offsets and counts inside of a blob. A valid blob
//! keeps its reads inside of the blob and its loops finite.
//! [`GlyphData`](super::GlyphData) validates every blob that it appends, so a
//! mistake in the code that writes blobs, or a hostile font, cannot get any
//! further. The rules follow from the format, which the module `format`
//! describes.
//!
//! Each check returns the length of the blob in words, or
//! [`GlyphError::InvalidBlob`] with the first rule that the blob breaks.

mod bitmap;
#[cfg(test)]
mod oracle;
mod outline;
mod paint;
#[cfg(test)]
mod tests;

pub(super) use bitmap::bitmap_length;
#[cfg(test)]
pub(super) use oracle::{listed_curves, validate_oracle};
pub(super) use outline::OutlineValidator;
pub(super) use paint::paint_length;

use super::GlyphError;

/// Checks a blob with the [`BITMAP`](super::BITMAP) bit as a bitmap blob, and
/// any other as an outline blob.
///
/// # Errors
/// [`GlyphError::InvalidBlob`] with the first rule that the blob breaks.
#[cfg(test)]
pub(super) fn validate(blob: &[u32]) -> Result<(), GlyphError> {
    if is_bitmap(blob) {
        bitmap_length(blob)?;
    } else {
        OutlineValidator::default().length(blob)?;
    }
    Ok(())
}

#[cfg(test)]
fn is_bitmap(blob: &[u32]) -> bool {
    blob.first().is_some_and(|flags| flags & super::BITMAP != 0)
}

/// The error for a blob that breaks `rule`.
fn invalid<T>(rule: &'static str) -> Result<T, GlyphError> {
    Err(GlyphError::InvalidBlob(rule))
}

/// Whether a box has finite bounds and an extent along an axis.
fn is_ordered(min: f32, max: f32) -> bool {
    min.is_finite() && max.is_finite() && min < max
}
