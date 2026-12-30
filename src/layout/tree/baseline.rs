//! The baselines of atomic inlines, which line up with that of their line.

use super::LayoutTree;
use crate::{
    ControlKind,
    css::values::{Display, Overflow, VerticalAlign},
    layout::{
        BoxId, BoxKind,
        style::{atomic_is_flex, borders, layout_unit, paddings},
    },
};

impl LayoutTree<'_> {
    /// The baseline of the atomic inline `id`, which is laid out and `height`
    /// tall, from the top of its border box. `None` puts the bottom of its
    /// margin box on the baseline of the line. Percentages refer to `basis`.
    ///
    /// An `inline-flex` box has the first baseline in it. An `inline-block` box
    /// has that of its last line, but none if it clips its overflow. Form
    /// controls have the baselines of Chromium.
    pub(super) fn atomic_baseline(
        &self,
        id: BoxId,
        height: f32,
        basis: Option<f32>,
    ) -> Option<f32> {
        let style = self.style(id);
        let layout_box = self.boxes.get(id);
        let is_element = layout_box.node.is_some_and(|node| node.pseudo().is_none());
        let control = style.rare.control.as_ref().filter(|_| is_element);
        match control.map(|look| look.kind) {
            Some(ControlKind::Range) => return Some(height),
            Some(ControlKind::Checkbox | ControlKind::Radio)
                if layout_box.kind == BoxKind::Replaced =>
            {
                return Some(height);
            }
            Some(ControlKind::Button) => return self.first_baseline(id),
            // Chromium has `vertical-align: -0.2em` here, which this UI does
            // not support. The bottom of the box, which has no margin, is that
            // far below the baseline of the line.
            Some(ControlKind::Progress) if style.vertical_align == VerticalAlign::Baseline => {
                return Some(height - layout_unit(0.2 * style.font_size));
            }
            Some(ControlKind::Text | ControlKind::Password | ControlKind::Select) => {
                if let Some(control) = self.boxes.controls.get(&id) {
                    // The inner line is centered in the content box.
                    let line = &control.size;
                    let around = paddings(style, basis) + borders(style);
                    let content = height - around.top - around.bottom;
                    return Some(around.top + (content - line.height) / 2.0 + line.baseline);
                }
            }
            _ => {}
        }
        if style.display == Display::InlineFlex {
            return self.first_baseline(id);
        }
        if style.overflow_x != Overflow::Visible || style.overflow_y != Overflow::Visible {
            return None;
        }
        self.last_baseline(id)
    }

    /// The baseline of the first line in the box `id`, from the top of its
    /// border box.
    fn first_baseline(&self, id: BoxId) -> Option<f32> {
        let layout_box = self.boxes.get(id);
        if layout_box.kind == BoxKind::InlineRoot {
            return layout_box.inline.as_ref()?.placed.first_baseline;
        }
        layout_box.children.iter().find_map(|&child| {
            let child_box = self.boxes.get(child);
            if child_box.out_of_flow {
                return None;
            }
            // An image among flex items has no line. It stands on the baseline
            // with its bottom.
            let baseline = if child_box.kind == BoxKind::Replaced
                && self.boxes.flex_container(self.styles, child).is_some()
            {
                child_box.layout.size.height
            } else {
                self.first_baseline(child)?
            };
            Some(child_box.layout.location.y + baseline)
        })
    }

    /// The baseline of the last line in the box `id`, from the top of its
    /// border box. That of a flex container is its first.
    fn last_baseline(&self, id: BoxId) -> Option<f32> {
        let layout_box = self.boxes.get(id);
        match layout_box.kind {
            BoxKind::Replaced => None,
            BoxKind::InlineRoot => layout_box.inline.as_ref()?.placed.last_baseline,
            BoxKind::Flex => self.first_baseline(id),
            BoxKind::Atomic if atomic_is_flex(self.style(id)) => self.first_baseline(id),
            BoxKind::Block | BoxKind::Atomic => {
                layout_box.children.iter().rev().find_map(|&child| {
                    let child_box = self.boxes.get(child);
                    if child_box.out_of_flow {
                        return None;
                    }
                    Some(child_box.layout.location.y + self.last_baseline(child)?)
                })
            }
        }
    }
}
