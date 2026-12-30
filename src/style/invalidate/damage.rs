//! How much a new style changes for layout and paint.

use crate::{
    controls::ControlLook,
    css::values::Position,
    style::{BarStyles, ComputedStyle},
};

/// What a new style changes, from the least work to the most.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Damage {
    /// Nothing that layout or paint reads.
    None,
    /// Only what paint reads, such as colors, backgrounds, border styles,
    /// radii, visibility, `z-index`, decorations, or the value of a transform.
    Paint,
    /// Geometry: the boxes stay and are laid out again.
    Layout,
    /// What generates boxes: `display`, `position`, `order`, `white-space`.
    Boxes,
}

/// The damage of replacing the style `old` by the different style `new`.
pub(super) fn damage(old: &ComputedStyle, new: &ComputedStyle) -> Damage {
    let changes_control_boxes = match (&old.rare.control, &new.rare.control) {
        (Some(old_look), Some(new_look)) => {
            old_look.lays_out_differently(new_look) || old.rare.appearance != new.rare.appearance
        }
        _ => false,
    };
    if changes_control_boxes
        || old.display != new.display
        || old.position != new.position
        || old.order != new.order
        || old.white_space != new.white_space
        || old.was_inline != new.was_inline
    {
        return Damage::Boxes;
    }
    // A transformed box is the containing block of the positioned boxes in it.
    if old.is_transformed() != new.is_transformed()
        || old.with_paint_of(new) != *new
        || old.attribute_ratio() != new.attribute_ratio()
    {
        return Damage::Layout;
    }
    if old.with_unread_of(new) == *new {
        return Damage::None;
    }
    Damage::Paint
}

/// The damage of replacing the style of a `::before` or `::after`. It is none
/// while the pseudo-element does not exist.
pub(super) fn pseudo_damage(old: Option<&ComputedStyle>, new: Option<&ComputedStyle>) -> Damage {
    let generates = |style: &&ComputedStyle| style.generates();
    match (old.filter(generates), new.filter(generates)) {
        (None, None) => Damage::None,
        (Some(old), Some(new)) if old == new => Damage::None,
        (Some(old), Some(new)) => {
            // White space may generate no box, so only a text that surely
            // renders before and after keeps the boxes.
            let has_line = |style: &ComputedStyle| style.generated_text().is_some_and(renders);
            let text_damage = if old.rare.content == new.rare.content {
                Damage::None
            } else if has_line(old) && has_line(new) {
                Damage::Layout
            } else {
                Damage::Boxes
            };
            damage(old, new).max(text_damage)
        }
        _ => Damage::Boxes,
    }
}

/// The damage of replacing the styles of scrollbar parts by different ones.
/// Only the room that the scrollbars take is laid out.
pub(super) fn bar_damage(old: Option<&BarStyles>, new: Option<&BarStyles>) -> Damage {
    let room = |bars: Option<&BarStyles>| {
        bars.map(|bars| {
            bars.axes
                .each_ref()
                .map(|[bar, ..]| (bar.display, bar.width.clone(), bar.height.clone()))
        })
    };
    if room(old) == room(new) {
        Damage::Paint
    } else {
        Damage::Layout
    }
}

/// Whether `text` renders whatever its `white-space` is: it holds more than
/// white space.
pub(crate) fn renders(text: &str) -> bool {
    text.chars().any(|char| !char.is_whitespace())
}

/// Whether `new` differs from `old` only in the text that a text field shows.
pub(super) fn only_field_text_differs(old: &ComputedStyle, new: &ComputedStyle) -> bool {
    let (Some(old_look), Some(new_look)) = (&old.rare.control, &new.rare.control) else {
        return false;
    };
    if !old_look.kind.is_text() {
        return false;
    }
    let with_old_text = ControlLook {
        text: old_look.text.clone(),
        ..new_look.clone()
    };
    if with_old_text != *old_look {
        return false;
    }
    let mut with_new_look = old.clone();
    with_new_look.set_control(new_look.clone());
    with_new_look == *new
}

/// Whether the text decorations that reach the text below the element change
/// with the style `new` in place of `old`.
pub(super) fn changes_decorations(old: &ComputedStyle, new: &ComputedStyle) -> bool {
    let has_line = |style: &ComputedStyle| {
        let lines = style.text_decoration_line;
        lines.underline || lines.line_through
    };
    // Decorations from outside do not reach into such a box.
    let stops_decorations = |style: &ComputedStyle| {
        style.is_atomic_inline() || matches!(style.position, Position::Absolute | Position::Fixed)
    };
    old.text_decoration_line != new.text_decoration_line
        || (has_line(old) && old.color != new.color)
        || stops_decorations(old) != stops_decorations(new)
}

/// Whether a box with the style `new` may paint in another order, clip, space
/// or group than with `old`, or may be hidden where it was not.
pub(super) fn may_restack(old: &ComputedStyle, new: &ComputedStyle) -> bool {
    old.display != new.display
        || old.position != new.position
        || old.z_index != new.z_index
        || old.overflow_x != new.overflow_x
        || old.overflow_y != new.overflow_y
        || old.visibility != new.visibility
        || old.rare.opacity != new.rare.opacity
        || old.rare.transform != new.rare.transform
        || old.rare.transform_origin != new.rare.transform_origin
}

/// Whether only the tables of transforms and opacities change with `new` in
/// place of `old`, so that the same items paint in the same order, spaces and
/// groups.
///
/// This holds if the styles differ only in a transform, an opacity and what
/// neither layout nor paint reads, and if the box stays transformed or not
/// and its opacity stays below 1 or not. `only_transform` is the result of
/// [`ComputedStyle::differs_only_in_transform`].
pub(super) fn only_tables_change(
    old: &ComputedStyle,
    new: &ComputedStyle,
    only_transform: bool,
) -> bool {
    let (from, to) = (old.rare.opacity, new.rare.opacity);
    old.is_transformed() == new.is_transformed()
        && (from == to || (from < 1.0 && to < 1.0))
        && (only_transform || new.differs_only_in_transform(&old.with_unread_of(new)))
}
