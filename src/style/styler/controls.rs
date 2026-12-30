//! What form controls and `<img>`s add to their declarations: the box models
//! of customizable selects, the default look, and values from attributes.

use std::sync::LazyLock;

use super::cascade::Longhands;
use crate::{
    ControlKind, Dom, ElementState, Location, NodeId,
    controls::{Progress, palette, progress},
    css::{
        DeclarationBlock, Declared, PropertyId, PropertyValue, PseudoElement, parse_declarations,
        values::{Appearance, Length, LengthPercentage},
    },
    style::{ComputedStyle, Styles, img::dimension},
};

/// The box model of a select with `appearance: base-select`, as Chromium's
/// customizable select gives it (recorded).
///
/// It is below every author declaration. Chromium's `min-height` and
/// `min-width` are `calc-size(auto, max(size, 24px, 1lh))` and
/// `calc-size(auto, max(size, 24px))`. The `1lh` is left out because the line
/// of the label already makes the select that high.
static BASE_SELECT: LazyLock<DeclarationBlock> = LazyLock::new(|| {
    parse_declarations(
        "display: inline-flex; box-sizing: border-box; padding: 0.25em 0.5em; \
         border: 1px solid currentcolor; border-radius: 0.5em; gap: 0.5em; \
         align-items: normal; background-color: transparent; white-space: normal; \
         user-select: none; cursor: auto; color: inherit; font-family: inherit; \
         font-size: inherit; font-weight: inherit; font-style: inherit; \
         line-height: inherit; letter-spacing: inherit; word-spacing: inherit; \
         text-align: inherit; min-height: 24px; min-width: 24px",
        Location::START,
    )
    .0
});

/// The box model of an option of such a select, as Chromium gives it
/// (recorded).
///
/// It is below every author declaration. The color is that of the picker,
/// Chromium's `CanvasText`.
static BASE_SELECT_OPTION: LazyLock<DeclarationBlock> = LazyLock::new(|| {
    parse_declarations(
        "display: flex; align-items: center; gap: 0.5em; padding: 0 0.5em; \
         min-height: 24px; color: black",
        Location::START,
    )
    .0
});

/// The width of a select's `::picker-icon`, in em.
///
/// Chromium's icon is a glyph of a fallback font. Its box, recorded at font
/// sizes from 7 to 40 px, is this wide in whole 64ths of a px, except that at
/// 40 px it is one 64th wider.
pub(crate) const PICKER_ICON_WIDTH: f32 = 0.65948;

/// The properties that drop the default look of a button, text field or
/// select if an author declaration sets them, as in Chromium (recorded).
///
/// `background-repeat` does not. `box-shadow` does so only for fields and
/// selects, and by its value.
const DROPS_LOOK: [PropertyId; 28] = [
    PropertyId::BackgroundColor,
    PropertyId::BackgroundImage,
    PropertyId::BackgroundPositionX,
    PropertyId::BackgroundPositionY,
    PropertyId::BackgroundSize,
    PropertyId::BackgroundOrigin,
    PropertyId::BackgroundClip,
    PropertyId::BorderImageSource,
    PropertyId::BorderImageSlice,
    PropertyId::BorderImageWidth,
    PropertyId::BorderImageOutset,
    PropertyId::BorderImageRepeat,
    PropertyId::BorderTopWidth,
    PropertyId::BorderRightWidth,
    PropertyId::BorderBottomWidth,
    PropertyId::BorderLeftWidth,
    PropertyId::BorderTopStyle,
    PropertyId::BorderRightStyle,
    PropertyId::BorderBottomStyle,
    PropertyId::BorderLeftStyle,
    PropertyId::BorderTopColor,
    PropertyId::BorderRightColor,
    PropertyId::BorderBottomColor,
    PropertyId::BorderLeftColor,
    PropertyId::BorderTopLeftRadius,
    PropertyId::BorderTopRightRadius,
    PropertyId::BorderBottomRightRadius,
    PropertyId::BorderBottomLeftRadius,
];

/// Adds the box model of a customizable select to the declarations of the
/// element `node`, if it is such a select or an option of one.
pub(super) fn add_base_select(
    longhands: &mut Longhands<'_>,
    dom: &Dom,
    styles: &Styles,
    node: NodeId,
) {
    match dom.control_kind(node) {
        Some(ControlKind::Select) if declares_base_select(longhands) => {
            longhands.override_user_agent(&BASE_SELECT);
        }
        Some(ControlKind::Option) => {
            let select = dom.parent(node).and_then(|select| styles.get(select, None));
            if select.is_some_and(|select| select.rare.appearance == Appearance::BaseSelect) {
                longhands.override_user_agent(&BASE_SELECT_OPTION);
            }
        }
        _ => {}
    }
}

fn declares_base_select(longhands: &Longhands<'_>) -> bool {
    longhands
        .get(&PropertyId::Appearance)
        .is_some_and(|winner| {
            matches!(
                winner.value,
                Declared::Value(PropertyValue::Appearance(Appearance::BaseSelect))
            )
        })
}

/// The width of the control part `pseudo` of the element `node` where it
/// comes from the control and not from a declaration. `font_size` is that of
/// the part, in px.
pub(super) fn part_width(
    dom: &Dom,
    node: NodeId,
    pseudo: PseudoElement,
    longhands: &Longhands<'_>,
    font_size: f32,
) -> Option<LengthPercentage> {
    match pseudo {
        // Chromium sets it in the `style` attribute of the part, so it wins
        // over every declaration.
        PseudoElement::ProgressValue => {
            let Progress { value, max } = progress(dom, node);
            let indeterminate = dom.state(node).contains(ElementState::INDETERMINATE);
            let filled = if indeterminate {
                0.0
            } else {
                (value / max) as f32
            };
            Some(LengthPercentage::Percentage(filled))
        }
        PseudoElement::PickerIcon if !longhands.is_set_by_author(&PropertyId::Width) => {
            let width = (PICKER_ICON_WIDTH * font_size * 64.0).round() / 64.0;
            Some(LengthPercentage::Length(Length::Px(width)))
        }
        _ => None,
    }
}

/// Decides whether the element `node` shows its default look, if it is a
/// form control, and stores what it shows in `style`.
pub(super) fn apply_control_look(
    style: &mut ComputedStyle,
    dom: &Dom,
    node: NodeId,
    longhands: &Longhands<'_>,
) {
    let Some(mut look) = dom.control_look(node) else {
        return;
    };
    let is_plain = || {
        let mut properties = DROPS_LOOK.iter();
        !properties.any(|property| longhands.is_set_by_author(property))
    };
    look.default_look = style.rare.appearance.is_auto()
        && match look.kind {
            ControlKind::Option | ControlKind::Label => false,
            ControlKind::Button => is_plain(),
            ControlKind::Text
            | ControlKind::Textarea
            | ControlKind::Password
            | ControlKind::Select => is_plain() && style.rare.box_shadow.is_empty(),
            _ => true,
        };
    if !look.default_look {
        // Only the default look shows these flags. Clearing them keeps the
        // styles equal when a flag changes.
        look.hover = false;
        look.active = false;
        look.focus_visible = false;
    }
    let shows_text = matches!(
        look.kind,
        ControlKind::Button
            | ControlKind::Text
            | ControlKind::Textarea
            | ControlKind::Password
            | ControlKind::Select
    );
    if look.default_look && shows_text && !longhands.is_set_by_author(&PropertyId::Color) {
        style.color = palette::text(look.disabled);
    }
    if look.kind == ControlKind::Textarea {
        // Recorded from Chromium: `visible` computes to `auto` on a textarea.
        style.replace_visible_overflow();
    }
    style.set_control(look);
}

/// The `width` and `height` that the attributes of the `<img>` `node` give,
/// where no declaration sets them.
pub(super) fn img_sizes(
    dom: &Dom,
    node: NodeId,
    longhands: &Longhands<'_>,
) -> impl Iterator<Item = (PropertyId, LengthPercentage)> {
    [(PropertyId::Width, "width"), (PropertyId::Height, "height")]
        .into_iter()
        .filter(|(property, _)| longhands.get(property).is_none())
        .filter_map(move |(property, name)| {
            let size = dimension(dom.attribute(node, name)?)?;
            Some((property, size))
        })
}
