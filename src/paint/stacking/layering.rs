//! Which boxes and inline elements stack on their own, and how.

use super::Scene;
use crate::{
    Owner,
    css::values::{Display, Position, ZIndex},
    layout::{BoxId, BoxKind},
    style::ComputedStyle,
};

/// Something that paints as a whole: a box, or an inline element that has a
/// layer of its own in its inline root.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Unit {
    Box(BoxId),
    /// The inline root and the span of the element.
    Span(BoxId, u32),
}

impl Unit {
    /// The unit that the two numbers of a [`Step`](super::Step) name.
    fn of_step(id: BoxId, span: u32) -> Unit {
        match span {
            0 => Unit::Box(id),
            span => Unit::Span(id, span),
        }
    }
}

/// How a unit takes part in stacking.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Layering {
    /// It paints in the normal flow of the unit around it.
    Flow,
    /// It is positioned with `z-index: auto`. It paints after the normal flow
    /// of its context, but makes no context.
    Auto,
    /// It makes a stacking context with this `z-index`.
    Context(i32),
}

/// An element whose parts fade together.
pub(in crate::paint) struct Group {
    pub(in crate::paint) node: Owner,
    /// How much of it shows, from 0 to 1.
    pub(in crate::paint) opacity: f32,
}

impl Scene<'_> {
    /// The element of `unit`. `None` for an anonymous box.
    pub(super) fn node(&self, unit: Unit) -> Option<Owner> {
        match unit {
            Unit::Box(id) => self.boxes.get(id).node,
            Unit::Span(root, span) => self.boxes.inline(root)?.span_node(span),
        }
    }

    /// How `unit` takes part in stacking.
    pub(super) fn layering(&self, unit: Unit) -> Layering {
        match unit {
            Unit::Box(id) => self.parts.layerings[id.index()],
            Unit::Span(..) => self.style_layering(unit),
        }
    }

    /// Whether the box `id` paints in the normal flow of the unit around it.
    pub(super) fn is_in_flow(&self, id: BoxId) -> bool {
        self.layering(Unit::Box(id)) == Layering::Flow
    }

    /// How `unit` takes part in stacking, found from its style.
    pub(super) fn style_layering(&self, unit: Unit) -> Layering {
        // `transform` does not apply to inline elements.
        let (is_flex_item, can_transform) = match unit {
            Unit::Box(id) => {
                if Some(id) == self.boxes.root() || self.boxes.is_top_layer(id) {
                    return Layering::Context(0);
                }
                (self.is_flex_item(id), true)
            }
            Unit::Span(..) => (false, false),
        };
        let Some(style) = self.node(unit).and_then(|node| self.styles.of(node)) else {
            return Layering::Flow;
        };
        let is_positioned = style.position != Position::Static;
        let is_transformed = can_transform && style.is_transformed();
        match style.z_index {
            ZIndex::Integer(z) if is_positioned || is_flex_item => Layering::Context(z),
            _ if is_transformed || self.opacity(unit, style) < 1.0 => Layering::Context(0),
            ZIndex::Auto if is_positioned => Layering::Auto,
            _ => Layering::Flow,
        }
    }

    /// How much shows of `unit`, whose style is `style`: its `opacity`, and for
    /// a block also that of the inline elements it splits.
    fn opacity(&self, unit: Unit, style: &ComputedStyle) -> f32 {
        let split = match unit {
            Unit::Box(id) => self.boxes.split_by(id),
            Unit::Span(..) => None,
        };
        let split = split.and_then(|index| self.parts.split_opacities.get(index as usize));
        style.rare.opacity * split.copied().unwrap_or(1.0)
    }

    /// The element that fades in the group of the box `id`, or of the inline
    /// element of `span` in the inline root `id`. The two are the numbers of a
    /// [`Step::BeginGroup`](super::Step::BeginGroup).
    pub(in crate::paint) fn group(&self, id: BoxId, span: u32) -> Option<Group> {
        let unit = Unit::of_step(id, span);
        let node = self.node(unit)?;
        Some(Group {
            node,
            opacity: self.opacity(unit, self.styles.of(node)?),
        })
    }

    /// Whether the children of the box `id` are flex items.
    pub(super) fn is_flex_container(&self, id: BoxId) -> bool {
        match self.boxes.get(id).kind {
            BoxKind::Flex => true,
            BoxKind::Atomic => self
                .style(id)
                .is_some_and(|style| style.display == Display::InlineFlex),
            _ => false,
        }
    }

    fn is_flex_item(&self, id: BoxId) -> bool {
        let layout_box = self.boxes.get(id);
        !layout_box.out_of_flow
            && layout_box
                .parent
                .is_some_and(|parent| self.is_flex_container(parent))
    }

    /// Whether the box `id` paints as a unit in the normal flow: whether it is
    /// an atomic inline or a flex item.
    pub(super) fn is_atomic(&self, id: BoxId) -> bool {
        self.boxes.get(id).kind == BoxKind::Atomic || self.is_flex_item(id)
    }
}
