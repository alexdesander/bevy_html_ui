//! The binary format of blobs: what [`GlyphData`](super::GlyphData) holds and
//! the shaders read.
//!
//! A blob is a run of `u32` words. Numbers with a fraction are `f32` bits.
//! Offsets inside of a blob count words from its first word. There are three
//! kinds of blobs, and bit 0 of the first word tells an outline from a bitmap.
//! Paint blobs are only named by the layers of color glyphs.
//!
//! The constants of this file are repeated in `shaders/slug.wgsl` and
//! `shaders/text.wgsl`, and a test compares them.
//!
//! # Outline blobs
//!
//! The outline of a glyph as quadratic Bezier curves, sorted into bands.
//!
//! | Words | Content |
//! | --- | --- |
//! | 0 | Bit 0 clear, the number of horizontal bands − 1 at [`HORIZONTAL_BANDS_SHIFT`], the number of vertical bands − 1 at [`VERTICAL_BANDS_SHIFT`] |
//! | 1 | Em per unit, a power of two from [`FINEST_EM_PER_UNIT`] to [`COARSEST_EM_PER_UNIT`] |
//! | 2..6 | Bounding box in em, y up: min.x, min.y, max.x, max.y |
//! | 6..10 | Band transform: scale.x, scale.y, offset.x, offset.y |
//! | 10.. | Band headers, one word each: the horizontal bands, then the vertical ones |
//! | | Point area: one word per point, x as `i16` in the low half and y as `i16` in the high half, in units |
//! | | Band lists: 16-bit entries, two per word, the low half first |
//!
//! *Points.* A contour of `n` curves is `2n + 1` consecutive point words.
//! Curve `k` is words `2k`, `2k + 1` and `2k + 2` of it: start, control point
//! and end. So consecutive curves share a point, and the last word of a
//! contour equals its first.
//!
//! *Bands.* The bounding box is cut into bands of equal thickness along each
//! axis. A sample at `em` is in the horizontal band
//! `clamp(int(em.y * scale.y + offset.y), 0, count − 1)`, and in the vertical
//! band that x gives in the same way.
//!
//! *Band headers.* The number of curves that the band lists is in the bits of
//! [`BAND_COUNT_MASK`]. The index of its first list entry is at
//! [`BAND_OFFSET_SHIFT`]. Entry `i` is a half of word `i / 2` of the blob.
//!
//! *List entries.* An entry names a curve by the offset of its first point
//! word in the point area. A curve can start at an even or an odd offset,
//! because contours have an odd number of words. Horizontal bands list their
//! curves by descending max x, vertical bands by descending max y. Lines
//! parallel to the ray of a band are left out.
//!
//! # Bitmap blobs
//!
//! Where the image of a glyph is in the atlas.
//!
//! | Words | Content |
//! | --- | --- |
//! | 0 | [`BITMAP`], and the atlas page at [`BITMAP_PAGE_SHIFT`] |
//! | 1 | Zero |
//! | 2..6 | The rectangle that the image covers in em, y up: min.x, min.y, max.x, max.y |
//! | 6..10 | Scale.x, scale.y, offset.x, offset.y from em to normalized atlas coordinates: `uv = em * scale + offset`. Scale.y is negative, because images are stored top row first |
//!
//! # Paint blobs
//!
//! A gradient, which the shader evaluates at the em coordinate of the outline
//! that it fills.
//!
//! | Words | Content |
//! | --- | --- |
//! | 0 | The kind in bits 0 to 3, the extend mode at [`PAINT_EXTEND_SHIFT`], the number of stops, 2 to [`MAX_STOPS`], at [`PAINT_STOPS_SHIFT`] |
//! | 1..7 | The affine from em space to gradient space, by rows: `g.x = w1 em.x + w2 em.y + w3`, `g.y = w4 em.x + w5 em.y + w6` |
//! | 7..11 | Parameters of the kind, in gradient space |
//! | 11 | A bit mask of the stops that take the color of the text |
//! | 12.. | [`PAINT_STOP_WORDS`] words per stop: its offset, then linear red, green, blue and straight alpha, all in `[0, 1]`. The offsets ascend. A stop with the color of the text has only its alpha |
//!
//! | Kind | Parameters | Position `t` in the gradient |
//! | --- | --- | --- |
//! | [`PAINT_LINEAR`] | all zero | `g.x` |
//! | [`PAINT_RADIAL`] | the center x and y of the end circle, the start radius, the end radius | of the circle through the sample. The start circle is centered on the origin |
//! | [`PAINT_SWEEP`] | the start angle, 1 / (end − start), 0, 0, in turns from the x axis toward the y axis | of the angle around the origin |
//!
//! Colors are interpolated in linear light with premultiplied alpha, as the
//! CPAL chapter of the OpenType specification requires for COLR gradients.

/// The largest absolute coordinate, in em, of a point of a font's outline.
pub(crate) const MAX_COORDINATE: f32 = 32.0;

/// The largest absolute coordinate, in em, of a quantized point.
///
/// It is larger than [`MAX_COORDINATE`], because the control point of a
/// quadratic curve that replaces a cubic one can be up to twice as far out.
const MAX_QUANTIZED_COORDINATE: f32 = 2.0 * MAX_COORDINATE;

/// The finest em per unit, used for every glyph that fits in ±4 em.
pub(crate) const FINEST_EM_PER_UNIT: f32 = 1.0 / 8192.0;

/// The coarsest em per unit.
pub(crate) const COARSEST_EM_PER_UNIT: f32 = 1.0 / 256.0;

const _: () = assert!(
    MAX_QUANTIZED_COORDINATE / COARSEST_EM_PER_UNIT <= i16::MAX as f32,
    "the coarsest em per unit must hold every quantized control point"
);

/// The most curves a glyph may have.
pub(crate) const MAX_CURVES: usize = 16_384;

/// The most bands per axis.
pub(crate) const MAX_BANDS: usize = 32;

/// The most curves a band may list.
pub(crate) const MAX_CURVES_PER_BAND: usize = 1_024;

// A contour of n curves has 2n + 1 point words, so the point area has at
// most three words per curve. Every entry and every entry index must fit.
const _: () = assert!(
    3 * MAX_CURVES <= 1 << 16,
    "a 16-bit list entry must address every point word"
);
const _: () = assert!(
    2 * (HEADER_WORDS + 2 * MAX_BANDS + 3 * MAX_CURVES) + 2 * MAX_BANDS * MAX_CURVES_PER_BAND
        <= (u32::MAX >> BAND_OFFSET_SHIFT) as usize,
    "a band header must index every list entry"
);

/// The number of words before the band headers of an outline blob.
pub(crate) const HEADER_WORDS: usize = 10;

/// Where the first word of an outline blob holds the number of horizontal
/// bands − 1, in eight bits.
pub(crate) const HORIZONTAL_BANDS_SHIFT: u32 = 8;

/// Where the first word of an outline blob holds the number of vertical
/// bands − 1, in eight bits.
pub(crate) const VERTICAL_BANDS_SHIFT: u32 = 16;

/// Where a band header holds the index of its first list entry.
pub(crate) const BAND_OFFSET_SHIFT: u32 = 12;

/// The bits of a band header that hold the number of its curves.
pub(crate) const BAND_COUNT_MASK: u32 = (1 << BAND_OFFSET_SHIFT) - 1;

/// Bit 0 of the first word: set for a bitmap blob, clear for an outline.
pub(crate) const BITMAP: u32 = 1;

/// Where the first word of a bitmap blob holds its atlas page.
pub(crate) const BITMAP_PAGE_SHIFT: u32 = 8;

/// The number of words of a bitmap blob.
pub(crate) const BITMAP_BLOB_WORDS: usize = 10;

/// The most stops of a gradient.
pub(crate) const MAX_STOPS: usize = 32;

/// The number of words before the stops of a paint blob.
pub(crate) const PAINT_HEADER_WORDS: usize = 12;

/// The number of words per stop of a paint blob.
pub(crate) const PAINT_STOP_WORDS: usize = 5;

/// The word of a paint blob that masks the stops with the text's color.
pub(super) const PAINT_MASK_WORD: usize = 11;

/// Where the first word of a paint blob holds its extend mode, in four bits.
pub(crate) const PAINT_EXTEND_SHIFT: u32 = 4;

/// Where the first word of a paint blob holds its number of stops, in eight
/// bits.
pub(crate) const PAINT_STOPS_SHIFT: u32 = 8;

/// The paint kind of a linear gradient.
pub(crate) const PAINT_LINEAR: u32 = 1;

/// The paint kind of a radial gradient.
pub(crate) const PAINT_RADIAL: u32 = 2;

/// The paint kind of a sweep gradient.
pub(crate) const PAINT_SWEEP: u32 = 3;

/// The extend mode that continues a gradient with its end colors.
pub(crate) const EXTEND_PAD: u32 = 0;

/// The extend mode that repeats a gradient.
pub(crate) const EXTEND_REPEAT: u32 = 1;

/// The extend mode that repeats a gradient, every other time backwards.
pub(crate) const EXTEND_REFLECT: u32 = 2;

/// The bounding box of an outline or bitmap blob in em: min.x, min.y, max.x,
/// max.y.
///
/// # Panics
/// If the blob is shorter than six words.
pub(crate) fn bounds(blob: &[u32]) -> [f32; 4] {
    [2, 3, 4, 5].map(|word| f32::from_bits(blob[word]))
}

/// Packs a point in units into a point word.
pub(super) fn pack(point: [i16; 2]) -> u32 {
    u32::from(point[0] as u16) | (u32::from(point[1] as u16) << 16)
}

/// Unpacks a point word into a point in units.
pub(super) fn unpack(word: u32) -> [i16; 2] {
    [word as u16 as i16, (word >> 16) as u16 as i16]
}

/// The axes that bands are indexed by, 0 for x and 1 for y, in the order of
/// the band headers. Horizontal bands are indexed by y.
pub(super) const HEADER_AXES: [usize; 2] = [1, 0];

/// The number of bands per axis that the first word of an outline blob gives:
/// vertical bands (by x), then horizontal bands (by y).
pub(super) fn band_counts(flags: u32) -> [usize; 2] {
    [VERTICAL_BANDS_SHIFT, HORIZONTAL_BANDS_SHIFT]
        .map(|shift| ((flags >> shift) & 0xFF) as usize + 1)
}

/// The first word of an outline blob with these numbers of bands, the inverse
/// of [`band_counts`].
pub(super) fn band_flags(counts: [usize; 2]) -> u32 {
    ((counts[1] as u32 - 1) << HORIZONTAL_BANDS_SHIFT)
        | ((counts[0] as u32 - 1) << VERTICAL_BANDS_SHIFT)
}

/// Where the point area of an outline blob with these numbers of bands
/// starts: right after its band headers.
pub(super) fn points_start(counts: [usize; 2]) -> usize {
    HEADER_WORDS + counts[0] + counts[1]
}

/// What a band header says: where the list of the band is.
#[derive(Clone, Copy)]
pub(super) struct BandList {
    /// The number of its entries.
    pub(super) count: usize,
    /// The index of its first entry.
    pub(super) first: usize,
}

impl BandList {
    pub(super) fn from_header(header: u32) -> Self {
        Self {
            count: (header & BAND_COUNT_MASK) as usize,
            first: (header >> BAND_OFFSET_SHIFT) as usize,
        }
    }

    pub(super) fn header(self) -> u32 {
        self.count as u32 | ((self.first as u32) << BAND_OFFSET_SHIFT)
    }

    /// The index after its last entry.
    pub(super) fn end(self) -> usize {
        self.first + self.count
    }
}

/// The list entry at `index`, counted from the first word of the blob.
pub(super) fn entry(blob: &[u32], index: usize) -> u32 {
    blob[index / 2] >> (index % 2 * 16) & 0xFFFF
}

/// The entries of the band with the header `header`.
pub(super) fn list(blob: &[u32], header: u32) -> impl Iterator<Item = u32> + Clone + '_ {
    let list = BandList::from_header(header);
    (list.first..list.end()).map(|index| entry(blob, index))
}

/// What the first word of a paint blob says.
#[derive(Clone, Copy)]
pub(super) struct PaintHeader {
    pub(super) kind: u32,
    pub(super) extend: u32,
    /// The number of stops.
    pub(super) stops: usize,
}

impl PaintHeader {
    pub(super) fn from_word(word: u32) -> Self {
        Self {
            kind: word & 0xF,
            extend: (word >> PAINT_EXTEND_SHIFT) & 0xF,
            stops: ((word >> PAINT_STOPS_SHIFT) & 0xFF) as usize,
        }
    }

    pub(super) fn word(self) -> u32 {
        self.kind | self.extend << PAINT_EXTEND_SHIFT | (self.stops as u32) << PAINT_STOPS_SHIFT
    }
}
