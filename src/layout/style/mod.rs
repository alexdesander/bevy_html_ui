//! Computed styles as layout reads them.
//!
//! - `view.rs`: a style as taffy reads it. Nothing is copied into a
//!   `taffy::Style`.
//! - `calc.rs`: how percentages and `calc()` go through taffy.
//! - `used.rs`: lengths in px.

mod calc;
mod used;
mod view;

pub(super) use calc::{decode, resolve_calc};
pub(crate) use used::{borders, extent, layout_unit, paddings};
pub(super) use used::{margin, padding, relative_offset, root_margin_shift, used};
pub(super) use view::{Form, StyleView};

use super::BoxKind;
use crate::{
    Owner,
    css::values::{Display, Overflow, ScrollbarWidth},
    style::{ComputedStyle, Styles},
};

/// The computed style of the element `node`, or the initial values for an
/// anonymous box.
pub(super) fn style_of(styles: &Styles, node: impl Into<Option<Owner>>) -> &ComputedStyle {
    node.into()
        .and_then(|node| styles.of(node))
        .unwrap_or_else(|| ComputedStyle::initial())
}

/// Whether an atomic inline of `style` is a flex container inside.
pub(super) fn atomic_is_flex(style: &ComputedStyle) -> bool {
    style.display == Display::InlineFlex
}

/// Whether a box of `kind` with `style` is a scroll container. The `overflow`
/// of a replaced element only clips.
pub(crate) fn scrolls(style: &ComputedStyle, kind: BoxKind) -> bool {
    kind != BoxKind::Replaced
        && [style.overflow_x, style.overflow_y]
            .iter()
            .any(|&overflow| matches!(overflow, Overflow::Auto | Overflow::Scroll))
}

/// The thickness of the scrollbars of a box of `style`, in CSS px, as those of
/// Chromium. See [`thickness`](super::scrollbar::thickness) for boxes with
/// `::-webkit-scrollbar`.
pub(super) fn gutter(style: &ComputedStyle) -> f32 {
    match style.scrollbar_width {
        ScrollbarWidth::Auto => 15.0,
        ScrollbarWidth::Thin => 10.0,
        ScrollbarWidth::None => 0.0,
    }
}
