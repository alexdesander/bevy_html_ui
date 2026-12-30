//! The buffer of blobs that the text shader reads.

use super::{
    GlyphError, OutlineBuilder,
    outline::polygons,
    validate::{OutlineValidator, bitmap_length, paint_length},
};

/// The buffer of glyph blobs that the text shader reads.
///
/// It only grows, so an offset handed out stays valid. Word 0 is zero, and an
/// offset of 0 means "no blob". Two outline blobs are there from the start:
/// the unit square `[0, 1]²` and the tofu box.
///
/// Every blob is validated before it is appended, because the shader trusts
/// the offsets inside of a blob.
#[derive(Clone, Debug)]
pub(crate) struct GlyphData {
    words: Vec<u32>,
    /// Where each blob ends, the zero word first.
    ends: Vec<u32>,
    unit_square: u32,
    tofu: u32,
    validator: OutlineValidator,
}

impl Default for GlyphData {
    fn default() -> Self {
        Self::new()
    }
}

impl GlyphData {
    /// Creates the buffer with its zero word and the two reserved blobs.
    pub(crate) fn new() -> Self {
        let mut data = Self {
            words: vec![0],
            ends: vec![1],
            unit_square: 0,
            tofu: 0,
            validator: OutlineValidator::default(),
        };
        let mut builder = OutlineBuilder::new();
        data.unit_square = reserved_blob(
            &mut builder,
            &mut data,
            &[&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]],
        );
        // Counter-clockwise outside, clockwise hole.
        data.tofu = reserved_blob(
            &mut builder,
            &mut data,
            &[
                &[[0.1, 0.0], [0.6, 0.0], [0.6, 0.7], [0.1, 0.7]],
                &[[0.15, 0.05], [0.15, 0.65], [0.55, 0.65], [0.55, 0.05]],
            ],
        );
        data
    }

    /// All words, the zero word first.
    pub(crate) fn words(&self) -> &[u32] {
        &self.words
    }

    /// The words of as many whole blobs as fit in `limit` words.
    ///
    /// A blob that is cut off could make the shader read past the end of its
    /// texture.
    pub(crate) fn fitting_words(&self, limit: usize) -> &[u32] {
        if self.words.len() <= limit {
            return self.words();
        }
        let count = self.ends.partition_point(|&end| end as usize <= limit);
        &self.words[..self.ends[..count].last().copied().unwrap_or(0) as usize]
    }

    /// The words from `offset` to the end: the blob there and every blob
    /// after it.
    ///
    /// # Panics
    /// If `offset` is beyond the last word.
    pub(crate) fn blob(&self, offset: u32) -> &[u32] {
        &self.words[offset as usize..]
    }

    /// The offset of the unit square `[0, 1]²`, which draws rectangles.
    pub(crate) fn unit_square(&self) -> u32 {
        self.unit_square
    }

    /// The offset of the tofu box: a hollow rectangle for glyphs that are
    /// missing or could not be prepared.
    pub(crate) fn tofu(&self) -> u32 {
        self.tofu
    }

    /// Validates an outline blob, appends it and returns its word offset.
    ///
    /// # Errors
    /// If the blob breaks the format or does not end with the word of its
    /// last list entry, or if the offsets would no longer fit in a `u32`.
    pub(crate) fn push(&mut self, blob: &[u32]) -> Result<u32, GlyphError> {
        let length = self.validator.length(blob)?;
        self.append(blob, length, "the blob has words after its last list entry")
    }

    /// Validates a paint blob, appends it and returns its word offset.
    ///
    /// # Errors
    /// If the blob breaks the format or has words after its last stop, or if
    /// the offsets would no longer fit in a `u32`.
    pub(crate) fn push_paint(&mut self, blob: &[u32]) -> Result<u32, GlyphError> {
        let length = paint_length(blob)?;
        self.append(blob, length, "the paint blob has words after its last stop")
    }

    /// Validates a bitmap blob, appends it and returns its word offset.
    ///
    /// # Errors
    /// If the blob breaks the format or has too many words, or if the offsets
    /// would no longer fit in a `u32`.
    pub(crate) fn push_bitmap(&mut self, blob: &[u32]) -> Result<u32, GlyphError> {
        let length = bitmap_length(blob)?;
        self.append(blob, length, "the bitmap blob has words after its last")
    }

    /// Appends a valid blob of `length` words. More words than that break
    /// `rule`.
    fn append(
        &mut self,
        blob: &[u32],
        length: usize,
        rule: &'static str,
    ) -> Result<u32, GlyphError> {
        if length != blob.len() {
            return Err(GlyphError::InvalidBlob(rule));
        }
        let offset = u32::try_from(self.words.len()).map_err(|_| GlyphError::DataFull)?;
        let end = u32::try_from(self.words.len() + blob.len()).map_err(|_| GlyphError::DataFull)?;
        self.ends.push(end);
        self.words.extend_from_slice(blob);
        Ok(offset)
    }
}

/// Appends a glyph made of closed polygons, given by their corners in em.
fn reserved_blob(
    builder: &mut OutlineBuilder,
    data: &mut GlyphData,
    contours: &[&[[f32; 2]]],
) -> u32 {
    polygons(builder, contours);
    builder
        .finish(data)
        .ok()
        .flatten()
        .expect("the reserved glyphs are valid")
}
