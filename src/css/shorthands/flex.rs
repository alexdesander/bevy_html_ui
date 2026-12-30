//! `flex` and `flex-flow`.

use cssparser::Parser;

use super::{fill, initial};
use crate::css::{
    parsing::{Fail, keyword, optional},
    properties::{
        PropertyId, PropertyValue,
        layout::{flex_basis, flex_direction, flex_factor, flex_wrap},
    },
    values::{LengthPercentage, LengthPercentageAuto},
};

/// `none`, or a basis and `<grow> <shrink>?` in either order. Each of the two
/// is optional, but one must be there. A missing grow or shrink factor is 1,
/// and a missing basis is `0%`.
pub(super) fn flex(input: &mut Parser) -> Result<Vec<PropertyValue>, Fail> {
    if keyword(input, "none") {
        return Ok(vec![
            PropertyValue::Number(0.0),
            PropertyValue::Number(0.0),
            PropertyValue::LengthPercentageAuto(LengthPercentageAuto::Auto),
        ]);
    }
    let (mut grow, mut shrink, mut basis) = (None, None, None);
    loop {
        if fill(&mut grow, input, flex_factor)? {
            shrink = optional(input, flex_factor)?;
        } else if !fill(&mut basis, input, flex_basis)? {
            break;
        }
    }
    if grow.is_none() && basis.is_none() {
        return Err(Fail::Invalid);
    }
    let zero = LengthPercentageAuto::LengthPercentage(LengthPercentage::ZERO_PERCENT);
    Ok(vec![
        grow.unwrap_or(PropertyValue::Number(1.0)),
        shrink.unwrap_or(PropertyValue::Number(1.0)),
        basis.unwrap_or(PropertyValue::LengthPercentageAuto(zero)),
    ])
}

/// A direction and a wrap in either order. Each is optional, but one must be
/// there.
pub(super) fn flex_flow(input: &mut Parser) -> Result<Vec<PropertyValue>, Fail> {
    let (mut direction, mut wrap) = (None, None);
    while fill(&mut direction, input, flex_direction)? || fill(&mut wrap, input, flex_wrap)? {}
    if direction.is_none() && wrap.is_none() {
        return Err(Fail::Invalid);
    }
    Ok(vec![
        direction.unwrap_or_else(|| initial(PropertyId::FlexDirection)),
        wrap.unwrap_or_else(|| initial(PropertyId::FlexWrap)),
    ])
}
