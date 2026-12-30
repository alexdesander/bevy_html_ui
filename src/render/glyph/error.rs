//! Why a glyph cannot be prepared.

use std::{error::Error, fmt};

use skrifa::{color::PaintError, outline::DrawError};

use super::{
    format::{MAX_COORDINATE, MAX_CURVES, MAX_CURVES_PER_BAND},
    outline::MAX_QUADRATICS_PER_CUBIC,
};

/// Why a glyph could not be prepared or a blob was refused.
///
/// The caller draws the tofu box instead.
#[derive(Clone, Debug)]
pub(crate) enum GlyphError {
    /// A control point was NaN or infinite.
    NotFinite,
    /// A control point was more than [`MAX_COORDINATE`] em from the origin.
    OutOfRange,
    /// The glyph has more than [`MAX_CURVES`] curves.
    TooManyCurves,
    /// A cubic curve needs more than [`MAX_QUADRATICS_PER_CUBIC`] quadratic
    /// curves.
    TooManyQuadratics,
    /// A band would hold more than [`MAX_CURVES_PER_BAND`] curves.
    TooManyCurvesInBand,
    /// The font could not draw the glyph.
    Font(DrawError),
    /// The font has no outline table at all, as a font of only bitmaps.
    NoOutlines,
    /// A hinting size of zero pixels per em was asked for.
    InvalidSize,
    /// The font could not paint the color glyph, or its paint graph is
    /// deeper or larger than skrifa allows.
    Paint(PaintError),
    /// A blob breaks the format. The text names the broken rule.
    InvalidBlob(&'static str),
    /// The glyph data has no room left for word offsets that fit in a `u32`.
    DataFull,
    /// The color bitmap of the glyph cannot be used. The text says why.
    Bitmap(&'static str),
    /// The atlas has no room for the glyph's color bitmap.
    AtlasFull,
}

impl fmt::Display for GlyphError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NotFinite => write!(formatter, "a control point is not finite"),
            Self::OutOfRange => write!(
                formatter,
                "a control point is more than {MAX_COORDINATE} em from the origin"
            ),
            Self::TooManyCurves => write!(formatter, "the glyph has more than {MAX_CURVES} curves"),
            Self::TooManyQuadratics => write!(
                formatter,
                "a cubic curve needs more than {MAX_QUADRATICS_PER_CUBIC} quadratic curves"
            ),
            Self::TooManyCurvesInBand => write!(
                formatter,
                "a band would hold more than {MAX_CURVES_PER_BAND} curves"
            ),
            Self::Font(error) => write!(formatter, "the font cannot draw the glyph: {error}"),
            Self::NoOutlines => write!(formatter, "the font has no outlines"),
            Self::InvalidSize => write!(formatter, "the hinting size is zero pixels per em"),
            Self::Paint(error) => write!(formatter, "the font cannot paint the glyph: {error}"),
            Self::InvalidBlob(rule) => write!(formatter, "invalid glyph blob: {rule}"),
            Self::DataFull => write!(formatter, "the glyph data is full"),
            Self::Bitmap(reason) => write!(formatter, "the color bitmap cannot be used: {reason}"),
            Self::AtlasFull => write!(formatter, "the atlas is full"),
        }
    }
}

impl Error for GlyphError {}
