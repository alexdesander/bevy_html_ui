//! `border` and its sides, `border-radius` and `border-image`.

use cssparser::Parser;

use super::{Shorthand, fill, initial};
use crate::css::{
    parsing::{Fail, four_sides, optional, slash},
    properties::{
        PropertyId, PropertyValue,
        border::{
            border_image_outset, border_image_repeat, border_image_slice, border_image_source,
            border_image_width, border_style, line_width,
        },
        paint,
    },
    values::{Accept, CornerRadius, parse_length_percentage},
};

/// `border`: one line for all four sides. It also resets `border-image`.
pub(super) fn border(input: &mut Parser) -> Result<Vec<PropertyValue>, Fail> {
    let [width, style, color] = line(input)?;
    let image = Shorthand::BorderImage.longhands().iter().cloned();
    Ok([
        vec![width; 4],
        vec![style; 4],
        vec![color; 4],
        image.map(initial).collect(),
    ]
    .concat())
}

/// `border-top` and the other sides.
pub(super) fn side(input: &mut Parser) -> Result<Vec<PropertyValue>, Fail> {
    line(input).map(Vec::from)
}

/// A width, a style and a color in any order. Each is optional, but one must
/// be there. A missing one gets its longhand's initial value.
fn line(input: &mut Parser) -> Result<[PropertyValue; 3], Fail> {
    let (mut width, mut style, mut color) = (None, None, None);
    while fill(&mut width, input, line_width)?
        || fill(&mut style, input, border_style)?
        || fill(&mut color, input, paint::color)?
    {}
    if width.is_none() && style.is_none() && color.is_none() {
        return Err(Fail::Invalid);
    }
    Ok([
        width.unwrap_or_else(|| initial(PropertyId::BorderTopWidth)),
        style.unwrap_or_else(|| initial(PropertyId::BorderTopStyle)),
        color.unwrap_or_else(|| initial(PropertyId::BorderTopColor)),
    ])
}

/// One to four horizontal radii, then optionally `/` and one to four vertical
/// ones, which default to the horizontal ones.
pub(super) fn border_radius(input: &mut Parser) -> Result<Vec<PropertyValue>, Fail> {
    let radius = |input: &mut Parser| parse_length_percentage(input, Accept::NON_NEGATIVE);
    let horizontal = four_sides(input, radius)?;
    let vertical = if slash(input) {
        four_sides(input, radius)?
    } else {
        horizontal.clone()
    };
    Ok(horizontal
        .into_iter()
        .zip(vertical)
        .map(|(horizontal, vertical)| {
            PropertyValue::CornerRadius(CornerRadius {
                horizontal,
                vertical,
            })
        })
        .collect())
}

/// An image, a slice and a repetition in any order. Each is optional, but one
/// must be there. The slice may bring a width and an outset.
pub(super) fn border_image(input: &mut Parser) -> Result<Vec<PropertyValue>, Fail> {
    let (mut source, mut slice, mut repeat) = (None, None, None);
    let (mut width, mut outset) = (None, None);
    loop {
        if fill(&mut source, input, border_image_source)? {
            continue;
        }
        if fill(&mut slice, input, border_image_slice)? {
            (width, outset) = width_and_outset(input)?;
            continue;
        }
        if !fill(&mut repeat, input, border_image_repeat)? {
            break;
        }
    }
    if source.is_none() && slice.is_none() && repeat.is_none() {
        return Err(Fail::Invalid);
    }
    Ok(vec![
        source.unwrap_or_else(|| initial(PropertyId::BorderImageSource)),
        slice.unwrap_or_else(|| initial(PropertyId::BorderImageSlice)),
        width.unwrap_or_else(|| initial(PropertyId::BorderImageWidth)),
        outset.unwrap_or_else(|| initial(PropertyId::BorderImageOutset)),
        repeat.unwrap_or_else(|| initial(PropertyId::BorderImageRepeat)),
    ])
}

/// What may follow the slice: `/ width`, `/ width / outset` or `/ / outset`.
fn width_and_outset(
    input: &mut Parser,
) -> Result<(Option<PropertyValue>, Option<PropertyValue>), Fail> {
    if !slash(input) {
        return Ok((None, None));
    }
    let width = optional(input, border_image_width)?;
    if slash(input) {
        return Ok((width, Some(border_image_outset(input)?)));
    }
    if width.is_none() {
        return Err(Fail::Invalid);
    }
    Ok((width, None))
}
