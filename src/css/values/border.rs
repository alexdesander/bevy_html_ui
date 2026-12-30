//! The style of borders and the radii of their corners.

use super::{keywords::keywords, length::LengthPercentage};

keywords!(
    /// `border-*-style`.
    BorderStyle {
        None = "none",
        Solid = "solid",
    }
    unsupported ["hidden", "dotted", "dashed", "double", "groove", "ridge", "inset", "outset"]
);

/// The radius of one corner: `border-top-left-radius` and the others.
#[derive(Clone, PartialEq, Debug)]
pub struct CornerRadius {
    /// The radius along the horizontal side. Percentages are of the width.
    pub horizontal: LengthPercentage,
    /// The radius along the vertical side. Percentages are of the height.
    pub vertical: LengthPercentage,
}

impl CornerRadius {
    /// No radius.
    pub(crate) const SQUARE: CornerRadius = CornerRadius {
        horizontal: LengthPercentage::ZERO,
        vertical: LengthPercentage::ZERO,
    };

    pub(crate) fn write_css(&self, out: &mut String) {
        self.horizontal.write_css(out);
        if self.vertical != self.horizontal {
            out.push(' ');
            self.vertical.write_css(out);
        }
    }
}
