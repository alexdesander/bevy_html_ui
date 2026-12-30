//! The value of a property as animations and transitions take it.

use crate::{
    css::{PropertyId, PropertyValue, values::Color},
    style::{ComputedStyle, computed::resolve_color},
};

/// The value of `property` in `style` that an animation without a keyframe at
/// one end starts from or goes to.
///
/// This is what [`ComputedStyle::get`] gives, with these exceptions, which
/// interpolate better or follow another value: `transform` stays a list of
/// functions, a `line-height` number stays a number, and `caret-color` and
/// `accent-color` stay `auto` or `currentcolor`.
pub(super) fn animated_value(style: &ComputedStyle, property: &PropertyId) -> PropertyValue {
    match property {
        PropertyId::Transform => PropertyValue::Transform(style.rare.transform.clone()),
        PropertyId::LineHeight => PropertyValue::LineHeight(style.line_height.clone()),
        PropertyId::CaretColor => PropertyValue::CaretColor(style.caret_color),
        PropertyId::AccentColor if style.accent_follows_color() => {
            PropertyValue::AccentColor(Some(Color::CurrentColor))
        }
        property => style.get(property),
    }
}

/// [`animated_value`], with every color that is `currentcolor` as the
/// keyword. It is resolved at each sample, with [`resolved`].
pub(super) fn unresolved_value(style: &ComputedStyle, property: &PropertyId) -> PropertyValue {
    if style.is_current_color(property) {
        PropertyValue::Color(Color::CurrentColor)
    } else {
        animated_value(style, property)
    }
}

/// `value` with `current` for `currentcolor`.
pub(super) fn resolved(value: &PropertyValue, current: Color) -> PropertyValue {
    match value {
        PropertyValue::Color(color) => PropertyValue::Color(resolve_color(*color, current)),
        value => value.clone(),
    }
}
