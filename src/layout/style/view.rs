//! taffy's style traits on the computed style of a box.

use taffy::{
    AlignContent, AlignItems, AlignmentSafety, BlockContainerStyle, BlockItemStyle,
    ContainingBlockClaims, CoreStyle, Dimension, FlexboxContainerStyle, FlexboxItemStyle,
    OofItemStyle, Point, Rect, Size,
};

use super::{
    calc::{Slot, handle},
    gutter,
    used::{borders, paddings, px},
};
use crate::{
    ControlKind,
    css::values::{
        self, BoxSizing, FlexDirection, FlexWrap, Gap, JustifyContent, LengthPercentage,
        LengthPercentageAuto, LengthPercentageNone, Overflow, Position,
    },
    layout::{BoxId, BoxKind},
    style::ComputedStyle,
};

/// The computed style of a box, with what else taffy asks about it.
#[derive(Clone, Copy)]
pub(in crate::layout) struct StyleView<'a> {
    pub(in crate::layout) style: &'a ComputedStyle,
    pub(in crate::layout) id: BoxId,
    pub(in crate::layout) kind: BoxKind,
    /// Whether it is the box of the root element.
    pub(in crate::layout) root: bool,
    /// Whether each axis with `overflow: auto` shows a scrollbar.
    pub(in crate::layout) bars: [bool; 2],
    /// Whether the viewport takes the `overflow` of its element. That of the
    /// box itself is then `visible`.
    pub(in crate::layout) viewport: bool,
    /// The room for a scrollbar, in CSS px. taffy takes one number for both
    /// axes. It is that of the vertical scrollbar where one may show.
    pub(in crate::layout) gutter: f32,
    /// For a text field or select, the width and height of its content box
    /// where these are `auto`. As in Chromium, that holds also for a block or
    /// a flex item.
    pub(in crate::layout) control: Option<(f32, f32)>,
    /// What form control it is the box of, if any.
    pub(in crate::layout) form: Option<Form>,
}

/// A form control that a box belongs to.
#[derive(Clone, Copy)]
pub(in crate::layout) struct Form {
    pub(in crate::layout) kind: ControlKind,
    /// Whether it is a block in flow whose `auto` width fits its content, as
    /// Chromium has it for controls.
    pub(in crate::layout) fits_content: bool,
}

impl StyleView<'_> {
    fn is_control(&self, kind: ControlKind) -> bool {
        self.form.is_some_and(|form| form.kind == kind)
    }

    fn fits_content(&self) -> bool {
        self.form.is_some_and(|form| form.fits_content)
    }

    /// The size of a text field or select where its size is `auto`, in the
    /// terms of its `box-sizing`. Percentages of its paddings count as 0.
    fn control_size(&self) -> Option<Size<f32>> {
        let (width, height) = self.control?;
        let style = self.style;
        let around = match style.box_sizing {
            BoxSizing::BorderBox => paddings(style, Some(0.0)) + borders(style),
            BoxSizing::ContentBox => Rect::zero(),
        };
        // Recorded from Chromium: a textarea has room for a vertical scrollbar
        // that may show and for a horizontal one that always does. Both are as
        // thick as without `::-webkit-scrollbar`.
        let (mut down, mut across) = (0.0, 0.0);
        if self.is_control(ControlKind::Textarea) {
            if matches!(style.overflow_y, Overflow::Auto | Overflow::Scroll) {
                down = gutter(style);
            }
            if style.overflow_x == Overflow::Scroll {
                across = gutter(style);
            }
        }
        Some(Size {
            width: width + down + around.left + around.right,
            height: height + across + around.top + around.bottom,
        })
    }

    fn length_percentage(&self, value: &LengthPercentage, slot: Slot) -> taffy::LengthPercentage {
        match value {
            LengthPercentage::Length(length) => taffy::LengthPercentage::length(px(*length)),
            LengthPercentage::Percentage(_) | LengthPercentage::Calc(_) => {
                taffy::LengthPercentage::calc(handle(self.id, slot))
            }
        }
    }

    fn auto(&self, value: &LengthPercentageAuto, slot: Slot) -> taffy::LengthPercentageAuto {
        match value {
            LengthPercentageAuto::Auto => taffy::LengthPercentageAuto::auto(),
            LengthPercentageAuto::LengthPercentage(value) => {
                self.length_percentage(value, slot).into()
            }
        }
    }

    fn dimension(&self, value: &LengthPercentageAuto, slot: Slot) -> Dimension {
        self.auto(value, slot).into()
    }

    fn none(&self, value: &LengthPercentageNone, slot: Slot) -> taffy::LengthPercentageAuto {
        match value {
            // taffy reads an `auto` maximum as no maximum.
            LengthPercentageNone::None => taffy::LengthPercentageAuto::auto(),
            LengthPercentageNone::LengthPercentage(value) => {
                self.length_percentage(value, slot).into()
            }
        }
    }

    fn gap(&self, value: &Gap, slot: Slot) -> taffy::LengthPercentage {
        match value {
            Gap::Normal => taffy::LengthPercentage::length(0.0),
            Gap::LengthPercentage(value) => self.length_percentage(value, slot),
        }
    }
}

impl CoreStyle for StyleView<'_> {
    type CustomIdent = String;

    fn is_block(&self) -> bool {
        // As in Chromium, a block-level form control is a formatting context
        // of its own, so its margins do not collapse with others.
        matches!(self.kind, BoxKind::Block | BoxKind::InlineRoot) && !self.fits_content()
    }

    fn is_compressible_replaced(&self) -> bool {
        self.kind == BoxKind::Replaced
    }

    fn is_replaced(&self) -> bool {
        self.kind == BoxKind::Replaced
    }

    fn box_sizing(&self) -> taffy::BoxSizing {
        match self.style.box_sizing {
            BoxSizing::ContentBox => taffy::BoxSizing::ContentBox,
            BoxSizing::BorderBox => taffy::BoxSizing::BorderBox,
        }
    }

    fn overflow(&self) -> Point<taffy::Overflow> {
        let replaced = self.kind == BoxKind::Replaced;
        let axis = |value: Overflow, bar: bool| match value {
            Overflow::Auto | Overflow::Scroll if self.viewport => taffy::Overflow::Visible,
            Overflow::Auto | Overflow::Scroll if replaced => taffy::Overflow::Hidden,
            value => overflow(value, bar),
        };
        Point {
            x: axis(self.style.overflow_x, self.bars[0]),
            y: axis(self.style.overflow_y, self.bars[1]),
        }
    }

    fn scrollbar_width(&self) -> f32 {
        self.gutter
    }

    fn position(&self) -> taffy::Position {
        match self.style.position {
            Position::Static => taffy::Position::Static,
            Position::Relative => taffy::Position::Relative,
            Position::Absolute => taffy::Position::Absolute,
            Position::Fixed => taffy::Position::Fixed,
        }
    }

    fn is_containing_block(&self) -> ContainingBlockClaims {
        let transformed = self.style.is_transformed();
        ContainingBlockClaims {
            absolute: transformed || self.style.position != Position::Static,
            fixed: transformed,
        }
    }

    fn inset(&self) -> Rect<taffy::LengthPercentageAuto> {
        Rect {
            left: self.auto(&self.style.left, Slot::Left),
            right: self.auto(&self.style.right, Slot::Right),
            top: self.auto(&self.style.top, Slot::Top),
            bottom: self.auto(&self.style.bottom, Slot::Bottom),
        }
    }

    fn size(&self) -> Size<Dimension> {
        let style = self.style;
        let auto_width = style.width == LengthPercentageAuto::Auto;
        let in_flow = matches!(style.position, Position::Static | Position::Relative);
        // taffy stretches a root over the viewport only if it is a block, and
        // then ignores its minimum and maximum width.
        let width = if self.root && in_flow && auto_width {
            Dimension::calc(handle(self.id, Slot::RootWidth))
        } else {
            self.dimension(&style.width, Slot::Width)
        };
        let mut size = Size {
            width,
            height: self.dimension(&style.height, Slot::Height),
        };
        if let Some(control) = self.control_size() {
            if auto_width {
                size.width = Dimension::length(control.width);
            }
            if style.height == LengthPercentageAuto::Auto {
                size.height = Dimension::length(control.height);
            }
        } else if auto_width && self.fits_content() {
            size.width = Dimension::fit_content();
        }
        size
    }

    fn min_size(&self) -> Size<taffy::LengthPercentageAuto> {
        Size {
            width: self.auto(&self.style.min_width, Slot::MinWidth),
            height: self.auto(&self.style.min_height, Slot::MinHeight),
        }
    }

    fn max_size(&self) -> Size<taffy::LengthPercentageAuto> {
        Size {
            width: self.none(&self.style.max_width, Slot::MaxWidth),
            height: self.none(&self.style.max_height, Slot::MaxHeight),
        }
    }

    fn margin(&self) -> Rect<taffy::LengthPercentageAuto> {
        Rect {
            left: self.auto(&self.style.margin_left, Slot::MarginLeft),
            right: self.auto(&self.style.margin_right, Slot::MarginRight),
            top: self.auto(&self.style.margin_top, Slot::MarginTop),
            bottom: self.auto(&self.style.margin_bottom, Slot::MarginBottom),
        }
    }

    fn padding(&self) -> Rect<taffy::LengthPercentage> {
        Rect {
            left: self.length_percentage(&self.style.padding_left, Slot::PaddingLeft),
            right: self.length_percentage(&self.style.padding_right, Slot::PaddingRight),
            top: self.length_percentage(&self.style.padding_top, Slot::PaddingTop),
            bottom: self.length_percentage(&self.style.padding_bottom, Slot::PaddingBottom),
        }
    }

    fn border(&self) -> Rect<taffy::LengthPercentage> {
        borders(self.style).map(taffy::LengthPercentage::length)
    }
}

impl BlockContainerStyle for StyleView<'_> {
    fn align_content(&self) -> AlignContent {
        let value = match self.style.align_content {
            // A button centers its content.
            values::AlignContent::Normal if self.is_control(ControlKind::Button) => {
                values::AlignContent::Center
            }
            value => value,
        };
        // In Chromium, content that overflows a block starts at its top, both
        // blocks and lines.
        AlignContent {
            safety: AlignmentSafety::Safe,
            ..align_content(value)
        }
    }
}

impl BlockItemStyle for StyleView<'_> {
    fn align_self(&self) -> Option<AlignItems> {
        align_self(self.style.align_self)
    }

    fn align_content(&self) -> AlignContent {
        // Only the `align-content` of a block container makes the box a new
        // formatting context.
        match self.kind {
            BoxKind::Block | BoxKind::InlineRoot => align_content(self.style.align_content),
            BoxKind::Flex | BoxKind::Atomic | BoxKind::Replaced => AlignContent::NORMAL,
        }
    }
}

impl OofItemStyle for StyleView<'_> {
    fn align_self(&self) -> Option<AlignItems> {
        align_self(self.style.align_self)
    }
}

impl FlexboxContainerStyle for StyleView<'_> {
    fn flex_direction(&self) -> taffy::FlexDirection {
        match self.style.flex_direction {
            FlexDirection::Row => taffy::FlexDirection::Row,
            FlexDirection::RowReverse => taffy::FlexDirection::RowReverse,
            FlexDirection::Column => taffy::FlexDirection::Column,
            FlexDirection::ColumnReverse => taffy::FlexDirection::ColumnReverse,
        }
    }

    fn flex_wrap(&self) -> taffy::FlexWrap {
        match self.style.flex_wrap {
            FlexWrap::Nowrap => taffy::FlexWrap::NoWrap,
            FlexWrap::Wrap => taffy::FlexWrap::Wrap,
            FlexWrap::WrapReverse => taffy::FlexWrap::WrapReverse,
        }
    }

    fn gap(&self) -> Size<taffy::LengthPercentage> {
        Size {
            width: self.gap(&self.style.column_gap, Slot::ColumnGap),
            height: self.gap(&self.style.row_gap, Slot::RowGap),
        }
    }

    fn align_content(&self) -> AlignContent {
        align_content(self.style.align_content)
    }

    fn align_items(&self) -> AlignItems {
        align_items(self.style.align_items)
    }

    fn justify_content(&self) -> AlignContent {
        justify_content(self.style.justify_content)
    }
}

impl FlexboxItemStyle for StyleView<'_> {
    fn flex_basis(&self) -> Dimension {
        self.dimension(&self.style.flex_basis, Slot::FlexBasis)
    }

    fn flex_grow(&self) -> f32 {
        self.style.flex_grow
    }

    fn flex_shrink(&self) -> f32 {
        self.style.flex_shrink
    }

    fn align_self(&self) -> Option<AlignItems> {
        align_self(self.style.align_self)
    }
}

/// `value` as taffy reads it. Space for a scrollbar is reserved with `scroll`,
/// and with `auto` if it shows one (`bar`).
fn overflow(value: Overflow, bar: bool) -> taffy::Overflow {
    match value {
        Overflow::Visible => taffy::Overflow::Visible,
        Overflow::Hidden => taffy::Overflow::Hidden,
        Overflow::Clip => taffy::Overflow::Clip,
        Overflow::Auto if !bar => taffy::Overflow::Hidden,
        Overflow::Auto | Overflow::Scroll => taffy::Overflow::Scroll,
    }
}

fn align_items(value: values::AlignItems) -> AlignItems {
    use values::AlignItems as A;
    match value {
        A::Normal => AlignItems::NORMAL,
        A::Stretch => AlignItems::STRETCH,
        A::Start => AlignItems::START,
        A::End => AlignItems::END,
        A::FlexStart => AlignItems::FLEX_START,
        A::FlexEnd => AlignItems::FLEX_END,
        A::Center => AlignItems::CENTER,
        A::Baseline => AlignItems::BASELINE,
    }
}

fn align_self(value: values::AlignSelf) -> Option<AlignItems> {
    use values::AlignSelf as A;
    Some(match value {
        A::Auto => return None,
        A::Normal => AlignItems::NORMAL,
        A::Stretch => AlignItems::STRETCH,
        A::Start => AlignItems::START,
        A::End => AlignItems::END,
        A::FlexStart => AlignItems::FLEX_START,
        A::FlexEnd => AlignItems::FLEX_END,
        A::Center => AlignItems::CENTER,
        A::Baseline => AlignItems::BASELINE,
    })
}

fn align_content(value: values::AlignContent) -> AlignContent {
    use values::AlignContent as A;
    match value {
        A::Normal => AlignContent::NORMAL,
        A::Start => AlignContent::START,
        A::End => AlignContent::END,
        A::FlexStart => AlignContent::FLEX_START,
        A::FlexEnd => AlignContent::FLEX_END,
        A::Center => AlignContent::CENTER,
        A::Stretch => AlignContent::STRETCH,
        A::SpaceBetween => AlignContent::SPACE_BETWEEN,
        A::SpaceAround => AlignContent::SPACE_AROUND,
        A::SpaceEvenly => AlignContent::SPACE_EVENLY,
    }
}

fn justify_content(value: JustifyContent) -> AlignContent {
    use JustifyContent as J;
    match value {
        J::Normal => AlignContent::NORMAL,
        J::Start => AlignContent::START,
        J::End => AlignContent::END,
        J::FlexStart => AlignContent::FLEX_START,
        J::FlexEnd => AlignContent::FLEX_END,
        J::Center => AlignContent::CENTER,
        J::Stretch => AlignContent::STRETCH,
        J::SpaceBetween => AlignContent::SPACE_BETWEEN,
        J::SpaceAround => AlignContent::SPACE_AROUND,
        J::SpaceEvenly => AlignContent::SPACE_EVENLY,
    }
}
