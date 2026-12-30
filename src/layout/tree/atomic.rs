//! The size of an atomic inline: an `inline-block`, `inline-flex` or inline
//! replaced element.

use taffy::{
    AvailableSpace, LayoutInput, LayoutOutput, LayoutPartialTree, Line, RequestedAxis, RunMode,
    Size, SizingMode,
};

use super::LayoutTree;
use crate::{
    css::values::LengthPercentageAuto,
    layout::{
        BoxId, BoxKind,
        inline::{Constraint, EdgeSize},
        style::margin,
    },
};

/// What the size of an atomic inline depends on in one run of layout.
#[derive(PartialEq, Eq, Hash)]
pub(super) struct AtomicKey {
    id: BoxId,
    constraint: ConstraintKey,
    /// The bits of the height of its containing block, if definite.
    height: Option<u32>,
}

/// A [`Constraint`] in a map key.
#[derive(PartialEq, Eq, Hash)]
enum ConstraintKey {
    MinContent,
    MaxContent,
    /// The bits of the width.
    Width(u32),
}

impl From<Constraint> for ConstraintKey {
    fn from(constraint: Constraint) -> ConstraintKey {
        match constraint {
            Constraint::MinContent => ConstraintKey::MinContent,
            Constraint::MaxContent => ConstraintKey::MaxContent,
            Constraint::Width(width) => ConstraintKey::Width(width.to_bits()),
        }
    }
}

impl LayoutTree<'_> {
    /// The margin box of the atomic inline `child` in a line of `constraint`.
    /// Its containing block is `height` tall, if that is definite.
    pub(super) fn atomic_size(
        &mut self,
        child: BoxId,
        constraint: Constraint,
        height: Option<f32>,
    ) -> EdgeSize {
        let key = AtomicKey {
            id: child,
            constraint: constraint.into(),
            height: height.map(f32::to_bits),
        };
        if let Some(&size) = self.atomic_sizes.get(&key) {
            return size;
        }
        let (output, _) = self.lay_out_atomic(child, constraint, height);
        let style = self.style(child);
        let basis = constraint.basis();
        let left = margin(&style.margin_left, basis);
        let right = margin(&style.margin_right, basis);
        let top = margin(&style.margin_top, basis);
        let bottom = margin(&style.margin_bottom, basis);
        let baseline = self.atomic_baseline(child, output.size.height, basis);
        let size = EdgeSize {
            width: left + output.size.width + right,
            height: top + output.size.height + bottom,
            baseline: baseline.map(|baseline| top + baseline),
        };
        self.atomic_sizes.insert(key, size);
        size
    }

    /// Lays out the atomic inline `child`; the parameters are those of
    /// [`atomic_size`](Self::atomic_size). Returns also the input it was laid
    /// out with.
    ///
    /// With `width: auto` it shrinks to fit its content, unless it is replaced.
    pub(super) fn lay_out_atomic(
        &mut self,
        child: BoxId,
        constraint: Constraint,
        height: Option<f32>,
    ) -> (LayoutOutput, LayoutInput) {
        let style = self.style(child);
        let basis = constraint.basis();
        let left = margin(&style.margin_left, basis);
        let right = margin(&style.margin_right, basis);
        let available = match constraint {
            Constraint::Width(width) => AvailableSpace::Definite((width - left - right).max(0.0)),
            Constraint::MinContent => AvailableSpace::MinContent,
            Constraint::MaxContent => AvailableSpace::MaxContent,
        };
        let parent_size = Size {
            width: basis,
            height,
        };
        let replaced = self.boxes.get(child).kind == BoxKind::Replaced;
        let width = (style.width == LengthPercentageAuto::Auto && !replaced)
            .then(|| self.shrink_to_fit(child, parent_size, available));
        let input = LayoutInput {
            run_mode: RunMode::PerformLayout,
            axis: RequestedAxis::Both,
            known_dimensions: Size {
                width,
                height: None,
            },
            ..atomic_input(parent_size, available)
        };
        (self.compute_child_layout(child.into(), input), input)
    }

    /// The width of the atomic inline `child` with `width: auto` in `available`
    /// space: its max-content width if that fits, but at least its min-content
    /// width.
    fn shrink_to_fit(
        &mut self,
        child: BoxId,
        parent_size: Size<Option<f32>>,
        available: AvailableSpace,
    ) -> f32 {
        let mut measure = |available: AvailableSpace| {
            let input = atomic_input(parent_size, available);
            self.compute_child_layout(child.into(), input).size.width
        };
        match available {
            // taffy keeps both measures within the minimum and maximum width,
            // so a width between them is too.
            AvailableSpace::Definite(space) => {
                let min = measure(AvailableSpace::MinContent);
                let max = measure(AvailableSpace::MaxContent);
                max.min(space).max(min)
            }
            space => measure(space),
        }
    }

    /// Lays out the atomic inlines from `root` down as they were last placed,
    /// where they were laid out otherwise since.
    ///
    /// Sizing one for another line width lays out its content. If the cache
    /// then answers for the inline root, nothing places it again. Outer ones
    /// come first, as laying out one lays out those in it.
    pub(in crate::layout) fn restore_atomics(&mut self, root: BoxId) {
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let layout_box = self.boxes.get_mut(id);
            if layout_box.kind == BoxKind::Atomic
                && let Some(input) = layout_box.placed_input
                && layout_box.cache.get(&input).is_none()
            {
                self.compute_child_layout(id.into(), input);
            }
            stack.extend(self.boxes.get(id).children.iter().rev());
        }
    }
}

/// The input that asks an atomic inline for its width in `available` space.
fn atomic_input(parent_size: Size<Option<f32>>, available: AvailableSpace) -> LayoutInput {
    LayoutInput {
        run_mode: RunMode::ComputeSize,
        sizing_mode: SizingMode::InherentSize,
        axis: RequestedAxis::Horizontal,
        known_dimensions: Size::NONE,
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
        parent_size,
        available_space: Size {
            width: available,
            height: AvailableSpace::MaxContent,
        },
        vertical_margins_are_collapsible: Line::FALSE,
    }
}
