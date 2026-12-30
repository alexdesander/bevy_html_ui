//! Color arithmetic that color glyphs, bitmaps and the atlas share: the sRGB
//! transfer function and clamping.

use std::sync::LazyLock;

/// The linear light of every sRGB-encoded byte.
static SRGB_TO_LINEAR: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|value| srgb_decode(value as f32 / 255.0)));

/// The sRGB transfer function, from encoded to linear.
fn srgb_decode(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// An sRGB-encoded byte as linear light.
pub(crate) fn srgb_to_linear(value: u8) -> f32 {
    SRGB_TO_LINEAR[value as usize]
}

/// Linear light as an sRGB-encoded byte, clamped to `[0, 1]`.
pub(super) fn linear_to_srgb(value: f32) -> u8 {
    let value = value.clamp(0.0, 1.0);
    let encoded = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

/// Clamps to `[0, 1]`, and NaN to 0, as the shader's `saturate` does.
pub(super) fn saturate(value: f32) -> f32 {
    if value > 0.0 { value.min(1.0) } else { 0.0 }
}
