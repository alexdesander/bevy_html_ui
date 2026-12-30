//! What a style takes from the parent's style.

use std::sync::LazyLock;

use super::{
    ComputedStyle, Units,
    current_color::{ACCENT, bit_of},
};
use crate::css::{PropertyId, PropertyValue, values::Color};

/// The longhands that inherit.
static INHERITED: LazyLock<Vec<PropertyId>> = LazyLock::new(|| {
    PropertyId::LONGHANDS
        .iter()
        .filter(|property| property.inherited())
        .cloned()
        .collect()
});

impl ComputedStyle {
    /// The style of a child of `parent` before its own declarations: the
    /// inherited properties as in `parent`, the others initial.
    pub(in crate::style) fn inherit(parent: &ComputedStyle) -> ComputedStyle {
        let mut style = ComputedStyle::initial().clone();
        for property in INHERITED.iter() {
            style.copy(parent, property);
        }
        style.lang = parent.lang.clone();
        style.current_color = parent.current_color & ACCENT;
        style.custom = parent.custom.clone();
        style
    }

    /// Sets `property` to the value it has in `parent`, as the keyword
    /// `inherit` does.
    ///
    /// A color that is `currentcolor` in `parent` becomes this element's
    /// color.
    pub(in crate::style) fn inherit_property(
        &mut self,
        parent: &ComputedStyle,
        property: &PropertyId,
    ) {
        self.copy(parent, property);
        self.inherits_transform |= matches!(
            property,
            PropertyId::Transform | PropertyId::TransformOrigin | PropertyId::Opacity
        );
        if *property == PropertyId::AccentColor {
            self.set_current_color(ACCENT, parent.has_current_color(ACCENT));
        }
        if matches!(property, PropertyId::AccentColor | PropertyId::Color) {
            self.recolor_accent();
        }
        if let Some(bit) = bit_of(property) {
            self.set_current_color(bit, false);
            if parent.has_current_color(bit) {
                self.apply(
                    property,
                    &PropertyValue::Color(Color::CurrentColor),
                    parent,
                    &Units::of_computed_values(1.0),
                );
            }
        }
    }

    /// The style of a pseudo-element that no rule matches, of an element with
    /// this style.
    pub(crate) fn unmatched_pseudo(&self) -> ComputedStyle {
        let mut style = ComputedStyle::inherit(self);
        style.initial_borders();
        style.finish(self, false);
        style.finish_content(true);
        style
    }
}
