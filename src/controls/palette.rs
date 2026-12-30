//! The colors of the default look of controls. Surfaces are dark and neutral,
//! and text is light. The accent color marks what is checked or filled, and
//! the focus.

use crate::css::values::Color;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgba { r, g, b, a: 255 }
}

/// The surface of a button, field, box or track.
pub(crate) const SURFACE: Color = rgb(0x2b, 0x2d, 0x31);
/// A surface under the pointer, which is lighter.
pub(crate) const SURFACE_HOVER: Color = rgb(0x36, 0x39, 0x3f);
/// A surface while it is pressed, which is darker.
pub(crate) const SURFACE_ACTIVE: Color = rgb(0x22, 0x23, 0x27);
/// The border of a surface.
pub(crate) const BORDER: Color = rgb(0x4a, 0x4d, 0x55);
/// Text and marks.
pub(crate) const TEXT: Color = rgb(0xe6, 0xe6, 0xe6);
/// Text and marks of a disabled control, with less contrast.
pub(crate) const TEXT_DISABLED: Color = rgb(0x7d, 0x7f, 0x85);
/// The accent color where `accent-color` sets none.
pub(crate) const ACCENT: Color = rgb(0x4c, 0x8d, 0xff);
/// A mark on a fill in the accent color.
pub(crate) const ON_ACCENT: Color = rgb(0xff, 0xff, 0xff);
/// The background of selected text where `::selection` sets none.
pub(crate) const SELECTION: Color = ACCENT;
/// Selected text where `::selection` sets no color.
pub(crate) const SELECTION_TEXT: Color = ON_ACCENT;

/// The text color of a control in its default look.
pub(crate) fn text(disabled: bool) -> Color {
    if disabled { TEXT_DISABLED } else { TEXT }
}

/// The surface of a control. A disabled one does not react to the pointer.
pub(crate) fn surface(hover: bool, active: bool, disabled: bool) -> Color {
    match (disabled, active, hover) {
        (true, ..) => SURFACE,
        (false, true, _) => SURFACE_ACTIVE,
        (false, false, true) => SURFACE_HOVER,
        (false, false, false) => SURFACE,
    }
}
