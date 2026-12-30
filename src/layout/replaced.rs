//! The size of a replaced element: an image, or a form control that paint
//! draws as a whole.
//!
//! It follows from the styles and from the size and ratio of what the element
//! shows, as CSS 2 sections 10.3.2, 10.4 and 10.6.2 say. [`content_size`] has
//! these rules. [`border_box`] adds what differs for a flex item.

use taffy::{AvailableSpace, LayoutInput, Size};

use super::style::{borders, layout_unit, paddings, used};
use crate::{
    css::values::{
        BoxSizing, FlexDirection, FlexWrap, LengthPercentage, LengthPercentageAuto,
        LengthPercentageNone as Maximum,
    },
    limits::MAX_LENGTH,
    style::ComputedStyle,
};

/// The size and ratio that a replaced element has on its own.
pub(super) struct Natural {
    width: f32,
    height: f32,
    /// The ratio, as a width and a height above 0.
    ratio: Option<(f32, f32)>,
}

impl Natural {
    /// Those of an image of `size` pixels. An image that is not loaded (`None`)
    /// has no size, but the ratio of its attributes, `attributes`.
    pub(super) fn new(size: Option<(u32, u32)>, attributes: Option<(f32, f32)>) -> Natural {
        let (width, height) = size.unwrap_or_default();
        let (width, height) = (
            (width as f32).min(MAX_LENGTH),
            (height as f32).min(MAX_LENGTH),
        );
        let own = (width > 0.0 && height > 0.0).then_some((width, height));
        Natural {
            width,
            height,
            ratio: own.or(attributes),
        }
    }

    /// Those of a form control: a size without a ratio.
    pub(super) fn fixed(width: f32, height: f32) -> Natural {
        Natural {
            width,
            height,
            ratio: None,
        }
    }

    /// The length along one axis for `length` along the other. `to` and `from`
    /// are the sides of the ratio along the two.
    fn transfer(length: f32, to: f32, from: f32) -> f32 {
        let length = f64::from(length) * f64::from(to) / f64::from(from);
        layout_unit(length.min(f64::from(MAX_LENGTH)) as f32)
    }

    fn height_of(&self, width: f32) -> Option<f32> {
        self.ratio.map(|(x, y)| Self::transfer(width, y, x))
    }

    fn width_of(&self, height: f32) -> Option<f32> {
        self.ratio.map(|(x, y)| Self::transfer(height, x, y))
    }
}

/// The preferred size of the content box along one axis, and its limits.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Side {
    preferred: Option<f32>,
    min: f32,
    max: f32,
}

impl Side {
    /// No preferred size and no limits.
    const FREE: Side = Side {
        preferred: None,
        min: 0.0,
        max: f32::INFINITY,
    };

    /// The size that taffy has chosen for the border box, if it has. `around`
    /// is the padding and border along the axis.
    fn known(border_box: Option<f32>, around: f32) -> Option<Side> {
        Some(Side {
            preferred: Some((border_box? - around).max(0.0)),
            ..Side::FREE
        })
    }

    /// What the width properties of `style` say. `around` is the padding and
    /// border along the axis. Percentages refer to `basis`, and count as `auto`
    /// if that is `None`.
    pub(super) fn width(style: &ComputedStyle, basis: Option<f32>, around: f32) -> Side {
        let sizes = [&style.width, &style.min_width];
        Side::of(style, sizes, &style.max_width, basis, around)
    }

    /// [`width`](Self::width) for the height properties.
    pub(super) fn height(style: &ComputedStyle, basis: Option<f32>, around: f32) -> Side {
        let sizes = [&style.height, &style.min_height];
        Side::of(style, sizes, &style.max_height, basis, around)
    }

    fn of(
        style: &ComputedStyle,
        [preferred, min]: [&LengthPercentageAuto; 2],
        max: &Maximum,
        basis: Option<f32>,
        around: f32,
    ) -> Side {
        let content = |value: &LengthPercentage| {
            if has_percentage(value) && basis.is_none() {
                return None;
            }
            let length = used(value, basis).max(0.0);
            Some(match style.box_sizing {
                BoxSizing::ContentBox => length,
                BoxSizing::BorderBox => (length - around).max(0.0),
            })
        };
        let auto = |value: &LengthPercentageAuto| match value {
            LengthPercentageAuto::LengthPercentage(value) => content(value),
            LengthPercentageAuto::Auto => None,
        };
        let max = match max {
            Maximum::LengthPercentage(value) => content(value),
            Maximum::None => None,
        };
        Side {
            preferred: auto(preferred),
            min: auto(min).unwrap_or(0.0),
            max: max.unwrap_or(f32::INFINITY),
        }
    }

    /// The preferred size within the limits, if there is one.
    pub(super) fn size(&self) -> Option<f32> {
        Some(self.clamp(self.preferred?))
    }

    /// `length` within the limits. The minimum wins over the maximum.
    fn clamp(&self, length: f32) -> f32 {
        length.min(self.max).max(self.min)
    }
}

/// The size of the content box, with the ratio kept where the limits allow
/// it.
fn content_size(natural: &Natural, width: Side, height: Side) -> (f32, f32) {
    match (width.size(), height.size()) {
        (Some(across), Some(down)) => (across, down),
        (Some(across), None) => {
            let down = natural.height_of(across).unwrap_or(natural.height);
            (across, height.clamp(down))
        }
        (None, Some(down)) => {
            let across = natural.width_of(down).unwrap_or(natural.width);
            (width.clamp(across), down)
        }
        (None, None) => {
            let mut across = natural.width;
            // The limits of the height, turned into widths by the ratio.
            if let Some(most) = natural.width_of(height.max) {
                across = across.min(most);
            }
            if let Some(least) = natural.width_of(height.min) {
                across = across.max(least);
            }
            let across = width.clamp(across);
            let down = natural.height_of(across).unwrap_or(natural.height);
            (across, height.clamp(down))
        }
    }
}

/// What a flex container is laid out with, as far as its replaced items need
/// it. taffy does not tell them.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct FlexInputs {
    /// The width of its border box, if that is given.
    width: Option<f32>,
    /// Whether it is asked for its min-content width.
    min_content: bool,
}

impl FlexInputs {
    pub(super) fn new(inputs: &LayoutInput) -> FlexInputs {
        let width = inputs.known_dimensions.width;
        FlexInputs {
            width,
            min_content: width.is_none()
                && inputs.available_space.width == AvailableSpace::MinContent,
        }
    }
}

/// The size of the border box of the replaced element of `style`.
///
/// taffy asks for it with `inputs`. If the element is a flex item, `container`
/// is the style of its flex container and what that is laid out with.
pub(super) fn border_box(
    style: &ComputedStyle,
    natural: &Natural,
    inputs: &LayoutInput,
    container: Option<(&ComputedStyle, &FlexInputs)>,
) -> Size<f32> {
    let known = inputs.known_dimensions;
    let around = around_content(style, inputs, container);
    let is_row = container.map(|(style, _)| {
        matches!(
            style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        )
    });
    // Whether it is asked for its min-content width.
    let narrowest = inputs.available_space.width == AvailableSpace::MinContent
        && (is_row != Some(true) || container.is_some_and(|(_, flex)| flex.min_content));
    // Percentages then refer to a width of 0. An element with a percentage
    // width gets as small as that says.
    let compressed =
        narrowest && (is_percentage(&style.width) || is_percentage_maximum(&style.max_width));
    let width_basis = inputs.parent_size.width.or(narrowest.then_some(0.0));
    let styled_width = Side::width(style, width_basis, around.width);
    let styled_height = Side::height(style, inputs.parent_size.height, around.height);
    let mut width = Side::known(known.width, around.width).unwrap_or(styled_width);
    let mut height = Side::known(known.height, around.height).unwrap_or(styled_height);
    // taffy itself applies the preferred size and the limits along the main
    // axis of a flex container. The size it asks for there is that of the
    // content without them.
    if let Some((container_style, _)) = container {
        let single_line = container_style.flex_wrap == FlexWrap::Nowrap;
        if is_row == Some(true) && known.width.is_none() {
            if !compressed {
                width = Side::FREE;
            }
            let stretched = single_line && inputs.parent_size.height.is_some();
            if styled_height.preferred.is_none() && !stretched {
                height = styled_height;
            }
        } else if is_row == Some(false) && known.height.is_none() {
            height = Side::FREE;
            let stretched = single_line && inputs.parent_size.width.is_some();
            if styled_width.preferred.is_none() && !stretched {
                width = styled_width;
            }
        } else if is_row == Some(false)
            && !matches!(inputs.available_space.width, AvailableSpace::Definite(_))
        {
            // The intrinsic width of a column does not depend on how its items
            // grow.
            height = styled_height;
        }
    }
    let (content_width, content_height) = content_size(natural, width, height);
    Size {
        width: known.width.unwrap_or(content_width + around.width),
        height: known.height.unwrap_or(content_height + around.height),
    }
}

/// The padding and border of the element, summed along each axis. The
/// parameters are those of [`border_box`].
fn around_content(
    style: &ComputedStyle,
    inputs: &LayoutInput,
    container: Option<(&ComputedStyle, &FlexInputs)>,
) -> Size<f32> {
    // taffy does not pass on the size of a flex container along its main axis,
    // to which the paddings refer.
    let basis = inputs.parent_size.width.or_else(|| {
        let (style, flex) = container?;
        let mut width = flex.width? - style.border_left_width - style.border_right_width;
        for padding in [&style.padding_left, &style.padding_right] {
            width -= (!has_percentage(padding)).then(|| used(padding, None))?;
        }
        Some(width.max(0.0))
    });
    (paddings(style, basis) + borders(style)).sum_axes()
}

/// Whether a length has a percentage.
fn has_percentage(value: &LengthPercentage) -> bool {
    !matches!(value, LengthPercentage::Length(_))
}

/// Whether a size has a percentage.
pub(super) fn is_percentage(value: &LengthPercentageAuto) -> bool {
    matches!(value, LengthPercentageAuto::LengthPercentage(value) if has_percentage(value))
}

/// Whether a maximum has a percentage.
pub(super) fn is_percentage_maximum(value: &Maximum) -> bool {
    matches!(value, Maximum::LengthPercentage(value) if has_percentage(value))
}

/// Whether the size of the replaced element of `style` may depend on its
/// natural size. That of a flex item (`flex_item`) always may, through its
/// automatic minimum size.
pub(super) fn depends_on_natural(style: &ComputedStyle, flex_item: bool) -> bool {
    let follows =
        |value: &LengthPercentageAuto| *value == LengthPercentageAuto::Auto || is_percentage(value);
    flex_item || follows(&style.width) || follows(&style.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A side with a preferred size, a minimum and a maximum, none if negative.
    fn side([preferred, min, max]: [f32; 3]) -> Side {
        let given = |length: f32| (length >= 0.0).then_some(length);
        Side {
            preferred: given(preferred),
            min: min.max(0.0),
            max: given(max).unwrap_or(f32::INFINITY),
        }
    }

    #[test]
    fn a_size_between_limits_keeps_the_ratio_where_they_allow_it() {
        let image = Natural::new(Some((64, 48)), Some((1.0, 1.0)));
        const NONE: [f32; 3] = [-1.0; 3];
        for (width, height, expected) in [
            (NONE, NONE, (64.0, 48.0)),
            ([100.0, -1.0, -1.0], NONE, (100.0, 75.0)),
            (NONE, [96.0, -1.0, -1.0], (128.0, 96.0)),
            ([10.0, -1.0, -1.0], [90.0, -1.0, -1.0], (10.0, 90.0)),
            // One side of the table of CSS 2 section 10.4 after the other.
            ([-1.0, -1.0, 32.0], NONE, (32.0, 24.0)),
            ([-1.0, 100.0, -1.0], NONE, (100.0, 75.0)),
            (NONE, [-1.0, -1.0, 24.0], (32.0, 24.0)),
            (NONE, [-1.0, 96.0, -1.0], (128.0, 96.0)),
            ([-1.0, -1.0, 32.0], [-1.0, -1.0, 12.0], (16.0, 12.0)),
            ([-1.0, -1.0, 16.0], [-1.0, -1.0, 24.0], (16.0, 12.0)),
            ([-1.0, 80.0, -1.0], [-1.0, 96.0, -1.0], (128.0, 96.0)),
            ([-1.0, 200.0, -1.0], [-1.0, 96.0, -1.0], (200.0, 150.0)),
            ([-1.0, 100.0, -1.0], [-1.0, -1.0, 24.0], (100.0, 24.0)),
            ([-1.0, -1.0, 32.0], [-1.0, 96.0, -1.0], (32.0, 96.0)),
            // The minimum wins.
            ([-1.0, 90.0, 80.0], NONE, (90.0, 67.5)),
            ([100.0, -1.0, 80.0], NONE, (80.0, 60.0)),
            ([100.0, -1.0, -1.0], [-1.0, -1.0, 30.0], (100.0, 30.0)),
            (NONE, [0.0, -1.0, -1.0], (0.0, 0.0)),
            ([33.3, -1.0, -1.0], NONE, (33.3, 24.96875)),
        ] {
            let size = content_size(&image, side(width), side(height));
            assert_eq!(size, expected, "{width:?} {height:?}");
        }
    }

    #[test]
    fn an_image_that_is_not_there_has_no_size_and_the_ratio_of_its_attributes() {
        let size = |attributes, width, height| {
            content_size(&Natural::new(None, attributes), side(width), side(height))
        };
        let (none, fifty) = ([-1.0; 3], [50.0, -1.0, -1.0]);
        assert_eq!(size(None, none, none), (0.0, 0.0));
        assert_eq!(size(None, fifty, none), (50.0, 0.0));
        let ratio = Some((100.0, 20.0));
        assert_eq!(size(ratio, none, none), (0.0, 0.0));
        assert_eq!(size(ratio, fifty, none), (50.0, 10.0));
        assert_eq!(size(ratio, none, fifty), (250.0, 50.0));
        assert_eq!(size(ratio, none, [-1.0, 10.0, -1.0]), (50.0, 10.0));
        // Nothing is ever infinite.
        let steep = Some((f32::MAX, f32::MIN_POSITIVE));
        assert_eq!(size(steep, none, fifty), (MAX_LENGTH, 50.0));
        assert_eq!(size(steep, fifty, none), (50.0, 0.0));
    }
}
