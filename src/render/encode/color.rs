//! Colors of the display list, which are sRGB bytes with straight alpha, as
//! the shaders take them.

use crate::render::glyph::srgb_to_linear;

/// The color as premultiplied sRGB-encoded RGBA. The texture of a document
/// holds colors in this form, because browsers blend encoded values.
#[inline]
pub(super) fn encoded_color([red, green, blue, alpha]: [u8; 4]) -> [f32; 4] {
    let unit = |byte: u8| f32::from(byte) / 255.0;
    let alpha = unit(alpha);
    [
        unit(red) * alpha,
        unit(green) * alpha,
        unit(blue) * alpha,
        alpha,
    ]
}

/// The color as premultiplied linear RGBA. The layers of color glyphs take the
/// color of the text in this form.
#[inline]
pub(super) fn linear_color([red, green, blue, alpha]: [u8; 4]) -> [f32; 4] {
    let alpha = f32::from(alpha) / 255.0;
    let [red, green, blue] = [red, green, blue].map(|byte| srgb_to_linear(byte) * alpha);
    [red, green, blue, alpha]
}
