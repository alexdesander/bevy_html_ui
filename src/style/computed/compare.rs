//! How two styles differ, which decides what a change of style redoes.

use super::ComputedStyle;

impl ComputedStyle {
    /// This style with everything that only paint reads taken from `other`,
    /// and with what [`with_unread_of`](Self::with_unread_of) takes.
    ///
    /// The result equals `other` if nothing that layout reads differs.
    pub(in crate::style) fn with_paint_of(&self, other: &ComputedStyle) -> ComputedStyle {
        let mut style = self.with_unread_of(other);
        style.background_color = other.background_color;
        style.rare = other.rare.clone();
        style.color = other.color;
        style.border_top_color = other.border_top_color;
        style.border_right_color = other.border_right_color;
        style.border_bottom_color = other.border_bottom_color;
        style.border_left_color = other.border_left_color;
        style.border_top_style = other.border_top_style;
        style.border_right_style = other.border_right_style;
        style.border_bottom_style = other.border_bottom_style;
        style.border_left_style = other.border_left_style;
        style.border_top_left_radius = other.border_top_left_radius.clone();
        style.border_top_right_radius = other.border_top_right_radius.clone();
        style.border_bottom_right_radius = other.border_bottom_right_radius.clone();
        style.border_bottom_left_radius = other.border_bottom_left_radius.clone();
        style.image_rendering = other.image_rendering;
        style.visibility = other.visibility;
        style.accent_color = other.accent_color;
        style.caret_color = other.caret_color;
        style.z_index = other.z_index;
        style.text_decoration_line = other.text_decoration_line;
        style
    }

    /// This style with everything that neither layout nor paint reads taken
    /// from `other`.
    ///
    /// These are the custom properties, which act only through the
    /// properties that use them, what only hit testing reads, and how a child
    /// inherits colors and transforms.
    pub(in crate::style) fn with_unread_of(&self, other: &ComputedStyle) -> ComputedStyle {
        let mut style = self.clone();
        style.pointer_events = other.pointer_events;
        style.cursor = other.cursor;
        style.custom = other.custom.clone();
        style.current_color = other.current_color;
        style.inherits_transform = other.inherits_transform;
        style
    }

    /// Whether this style differs from `other`, and only in `transform`,
    /// `transform-origin` and `opacity`.
    ///
    /// The style of another element follows these only if it inherits them
    /// explicitly.
    pub(in crate::style) fn differs_only_in_transform(&self, other: &ComputedStyle) -> bool {
        let (new, old) = (&self.rare, &other.rare);
        if new.transform == old.transform
            && new.transform_origin == old.transform_origin
            && new.opacity == old.opacity
        {
            return false;
        }
        self.same_except_rare(other) && new.0.same_except_transform(&old.0)
    }

    /// Whether this style names other image files than `other`, or the same
    /// ones in another order or from another place in the sources.
    pub(crate) fn names_other_files(&self, other: &ComputedStyle) -> bool {
        !self.image_files().eq(other.image_files())
    }
}
