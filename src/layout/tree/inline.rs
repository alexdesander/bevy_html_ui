//! The layout of an inline root.
//!
//! taffy asks for its size at different widths, and lays it out once it knows
//! the width. Each time, the inline boxes in the content get their sizes and
//! the lines are broken. When it is laid out, its atomic inlines and
//! absolutely positioned boxes are placed too.

use taffy::{
    AlignContentKeyword, AvailableSpace, AxisStaticEdge, AxisStaticPosition, BlockContainerStyle,
    ContainingBlockClaims, CoreStyle, Direction, LayoutContainingBlock, LayoutInput, LayoutOutput,
    LayoutPartialTree, NodeId, OofCandidate, OofCandidates, OofPositioningArea, Point,
    RequestedAxis, RunMode, Size, compute_block_align_content_offset, compute_leaf_layout,
    compute_oof_layout, compute_oof_layout_for_area,
};

use super::LayoutTree;
use crate::{
    css::values::{LengthPercentage, LengthPercentageAuto},
    layout::{
        BoxId, InlineLayout,
        inline::{Constraint, Edge, EdgeSize, Measure, PlacedBox, PlacedIn},
        replaced::{Side, is_percentage, is_percentage_maximum},
        style::{
            StyleView, borders, decode, margin, padding, paddings, relative_offset, resolve_calc,
            style_of,
        },
    },
    style::ComputedStyle,
};

/// The out-of-flow boxes in an inline root, by what positions them.
#[derive(Default)]
struct OutOfFlow {
    /// The ones that a box around the content positions.
    outside: OofCandidates,
    /// The ones that an inline element positions, each after the span of that
    /// element.
    inside: Vec<(u32, OofCandidate)>,
}

impl OutOfFlow {
    /// Adds `candidate`. `positioned` is the span of the nearest relatively
    /// positioned element around it, which positions absolute boxes but not
    /// fixed ones.
    fn add(&mut self, candidate: OofCandidate, positioned: Option<u32>) {
        match positioned {
            Some(span) if candidate.position == taffy::Position::Absolute => {
                self.inside.push((span, candidate));
            }
            _ => self.outside.push(candidate),
        }
    }
}

impl<'a> LayoutTree<'a> {
    /// Lays out the inline root `node`. Its content is as wide as the box
    /// gets, and as tall as the lines broken for that width.
    pub(super) fn compute_inline(&mut self, node: NodeId, inputs: LayoutInput) -> LayoutOutput {
        let id = BoxId::from(node);
        let view = self.view(node);
        let style: &'a ComputedStyle = view.style;
        let around = around_content(&view, inputs.parent_size.width);
        let height = self.atomics_height(id, &inputs, around.top + around.bottom);
        if let Some(inline) = &mut self.boxes.get_mut(id).inline {
            inline.set_height(height);
        }
        let resolve = move |value: *const (), basis: f32| match decode(value) {
            Some((_, slot)) => resolve_calc(style, slot, basis),
            None => 0.0,
        };
        let mut measured = Measure::default();
        let mut output = compute_leaf_layout(inputs, &view, resolve, |_, available| {
            measured = self.measure_in(id, &inputs, available.width);
            Size {
                width: measured.width,
                height: measured.height,
            }
        });
        // `align-content` moves all lines together, as taffy moves the blocks
        // in a block container. Lines that overflow stay at the top.
        let align = BlockContainerStyle::align_content(&view);
        let down = if align.keyword == AlignContentKeyword::Normal {
            0.0
        } else {
            let free = output.size.height - around.top - around.bottom - measured.height;
            compute_block_align_content_offset(align, free)
        };
        let top = around.top + down;
        output.scrollable_overflow_rect.bottom += down;
        output.baselines.first = measured.first_baseline.map(|baseline| baseline + top);
        output.baselines.last = measured.last_baseline.map(|baseline| baseline + top);
        if inputs.run_mode == RunMode::PerformLayout {
            self.boxes.get_mut(id).performed = Some(inputs);
            let content_height = output.size.height - around.top - around.bottom;
            let container = PlacedIn {
                constraint: Constraint::width(output.size.width - around.left - around.right),
                height: self.containing_height(id, &inputs, content_height),
                offset: (around.left, top),
            };
            let hoisted = self.place_inline(id, container, &mut output);
            compute_oof_layout(self, node, &mut output);
            self.add_hoisted_children(node, &hoisted);
        }
        output
    }

    /// The height that percentages of the atomic inlines in the root `id`
    /// refer to, if it is definite and there are such percentages.
    ///
    /// The root is laid out with `inputs`, and has `around` above and below
    /// its content.
    fn atomics_height(&self, id: BoxId, inputs: &LayoutInput, around: f32) -> Option<f32> {
        let layout_box = self.boxes.get(id);
        let asked = layout_box.children.iter().any(|&child| {
            let style = self.style(child);
            !self.boxes.get(child).out_of_flow
                && (is_percentage(&style.height)
                    || is_percentage(&style.min_height)
                    || is_percentage_maximum(&style.max_height))
        });
        if !asked {
            return None;
        }
        let basis = inputs.parent_size.height;
        if layout_box.node.is_none() {
            return basis;
        }
        match inputs.known_dimensions.height {
            Some(height) => Some((height - around).max(0.0)),
            None => Side::height(self.style(id), basis, around).size(),
        }
    }

    /// The height of the containing block of the content of the root `id`, if
    /// it is definite. The content is `content_height` tall.
    ///
    /// The containing block is the block container: the parent of an anonymous
    /// root, or the root itself.
    fn containing_height(
        &self,
        id: BoxId,
        inputs: &LayoutInput,
        content_height: f32,
    ) -> Option<f32> {
        if self.boxes.get(id).node.is_none() {
            return inputs.parent_size.height;
        }
        let definite = inputs.known_dimensions.height.is_some()
            || match &self.style(id).height {
                LengthPercentageAuto::Auto => false,
                LengthPercentageAuto::LengthPercentage(LengthPercentage::Length(_)) => true,
                LengthPercentageAuto::LengthPercentage(_) => inputs.parent_size.height.is_some(),
            };
        definite.then_some(content_height)
    }

    /// The measure of the root `id` in `available` space, for `inputs`.
    fn measure_in(
        &mut self,
        id: BoxId,
        inputs: &LayoutInput,
        available: AvailableSpace,
    ) -> Measure {
        let mut constraint = match available {
            AvailableSpace::Definite(width) => Constraint::width(width),
            AvailableSpace::MinContent => Constraint::MinContent,
            AvailableSpace::MaxContent => Constraint::MaxContent,
        };
        // A root that chooses its width takes that of its widest content, if
        // there is room for it. Percentages then refer to that width.
        let mut least = 0.0;
        if let Constraint::Width(width) = constraint
            && inputs.known_dimensions.width.is_none()
        {
            let widest = self.measure_inline(id, Constraint::MaxContent, false).width;
            least = width.min(widest);
            constraint = Constraint::width(least);
        }
        // An intrinsic width alone needs no lines.
        let lines =
            inputs.axis != RequestedAxis::Horizontal || matches!(constraint, Constraint::Width(_));
        let mut measure = self.measure_inline(id, constraint, lines);
        measure.width = measure.width.max(least);
        measure
    }

    /// The measure of the root `id` at `constraint`. Without `lines`, only its
    /// width counts.
    fn measure_inline(&mut self, id: BoxId, constraint: Constraint, lines: bool) -> Measure {
        let Some(mut inline) = self.boxes.get_mut(id).inline.take() else {
            return Measure::default();
        };
        self.measured.push(id);
        let measure = if let Some(measure) = inline.measured(constraint) {
            measure
        } else if lines || inline.has_tabs() {
            // Where tabs end depends on where the lines put them.
            self.break_lines(&mut inline, constraint)
        } else {
            Measure {
                width: self.size_edges(&mut inline, constraint),
                ..Measure::default()
            }
        };
        self.boxes.get_mut(id).inline = Some(inline);
        measure
    }

    /// Breaks the lines of `inline` for `constraint`, unless they are broken
    /// for it, and returns their measure.
    ///
    /// A measure kept from before is not enough: the lines may have been broken
    /// for something else since.
    fn break_lines(&mut self, inline: &mut InlineLayout, constraint: Constraint) -> Measure {
        if inline.is_broken_for(constraint)
            && let Some(measure) = inline.measured(constraint)
        {
            return measure;
        }
        let width = self.size_edges(inline, constraint);
        let align = style_of(self.styles, inline.style_node).text_align;
        if inline.break_lines(constraint, width, align) {
            self.broken += 1;
        }
        let mut measure = inline.measure_lines();
        if !matches!(constraint, Constraint::Width(_)) {
            // Tabs may have changed it.
            measure.width = inline.intrinsic(constraint);
        }
        inline.keep(constraint, measure);
        measure
    }

    /// Gives the inline boxes of `inline` their sizes at `constraint`. Returns
    /// the width to break its lines at.
    fn size_edges(&mut self, inline: &mut InlineLayout, constraint: Constraint) -> f32 {
        let sizes = self.edge_sizes(inline, constraint);
        inline.set_sizes(&sizes);
        match constraint {
            Constraint::Width(width) => width,
            _ => inline.intrinsic(constraint),
        }
    }

    /// The sizes of the inline boxes of `inline` at `constraint`.
    fn edge_sizes(&mut self, inline: &InlineLayout, constraint: Constraint) -> Vec<EdgeSize> {
        let basis = constraint.basis();
        let mut sizes = Vec::with_capacity(inline.edges().len());
        for (index, &edge) in inline.edges().iter().enumerate() {
            sizes.push(match edge {
                Edge::Start(span) => {
                    let (starts, _) = inline.span_sides(span);
                    let style = style_of(self.styles, inline.span_node(span));
                    EdgeSize::of_width(if starts {
                        margin(&style.margin_left, basis)
                            + style.border_left_width
                            + padding(&style.padding_left, basis)
                    } else {
                        0.0
                    })
                }
                Edge::End(span) => {
                    let (_, ends) = inline.span_sides(span);
                    let style = style_of(self.styles, inline.span_node(span));
                    EdgeSize::of_width(if ends {
                        margin(&style.margin_right, basis)
                            + style.border_right_width
                            + padding(&style.padding_right, basis)
                    } else {
                        0.0
                    })
                }
                Edge::Atomic { id, .. } => self.atomic_size(id, constraint, inline.height()),
                Edge::Absolute { .. } => EdgeSize::default(),
                // Breaking the lines sets it.
                Edge::Tab(_) => inline.size(index),
            });
        }
        sizes
    }

    /// Breaks the lines of the root `id` to fill `container`, and places what
    /// is in them.
    ///
    /// The absolutely positioned boxes inside relatively positioned inline
    /// elements are laid out here and returned. The other ones go into
    /// `output` with their static positions, for the boxes around the root.
    fn place_inline(
        &mut self,
        id: BoxId,
        container: PlacedIn,
        output: &mut LayoutOutput,
    ) -> Vec<NodeId> {
        let Some(mut inline) = self.boxes.get_mut(id).inline.take() else {
            return Vec::new();
        };
        let measure = self.break_lines(&mut inline, container.constraint);
        let mut placement = inline.place(self.styles, container);
        let mut out_of_flow = OutOfFlow::default();
        for placed in std::mem::take(&mut placement.boxes) {
            match inline.edges()[placed.edge] {
                Edge::Atomic { id, span, .. } => {
                    let mut candidates = self.place_atomic(id, &inline, container, &placed);
                    match inline.positioned(span) {
                        Some(span) => {
                            for &candidate in candidates.iter() {
                                out_of_flow.add(candidate, Some(span));
                            }
                        }
                        None => out_of_flow.outside.append(&mut candidates),
                    }
                }
                Edge::Absolute { id, span, .. } => {
                    let candidate = self.absolute_candidate(id, container.offset, &placed);
                    out_of_flow.add(candidate, inline.positioned(span));
                }
                Edge::Start(_) | Edge::End(_) | Edge::Tab(_) => {}
            }
        }
        let align = style_of(self.styles, inline.style_node).text_align;
        let from_border_box = |baseline: f32| baseline + container.offset.1;
        let baselines = (
            measure.first_baseline.map(from_border_box),
            measure.last_baseline.map(from_border_box),
        );
        inline.set_placed(container, align, placement, baselines);
        self.boxes.get_mut(id).inline = Some(inline);
        self.boxes.changed.roots.push(id);
        let hoisted = self.lay_out_inside(id, &mut out_of_flow, output);
        let border = borders(self.style(id));
        output.oof_candidates = out_of_flow.outside;
        output.oof_positioning_area = Some(OofPositioningArea {
            size: Size {
                width: output.size.width - border.left - border.right,
                height: output.size.height - border.top - border.bottom,
            },
            offset: Point {
                x: border.left,
                y: border.top,
            },
        });
        hoisted
    }

    /// Lays out the atomic inline `child` where the lines of `inline` placed
    /// it. Returns the out-of-flow boxes in it that something around it
    /// positions.
    fn place_atomic(
        &mut self,
        child: BoxId,
        inline: &InlineLayout,
        container: PlacedIn,
        placed: &PlacedBox,
    ) -> OofCandidates {
        let PlacedIn {
            constraint,
            height,
            offset,
        } = container;
        let basis = constraint.basis().unwrap_or(0.0);
        let (output, input) = self.lay_out_atomic(child, constraint, inline.height());
        self.boxes.get_mut(child).placed_input = Some(input);
        let style = self.style(child);
        let (right, down) = relative_offset(style, basis, height);
        let location = Point {
            x: offset.0 + placed.x + margin(&style.margin_left, Some(basis)) + right,
            y: offset.1 + placed.y + margin(&style.margin_top, Some(basis)) + down,
        };
        let layout = taffy::Layout {
            order: placed.edge as u32,
            location,
            size: output.size,
            scrollable_overflow_rect: output.scrollable_overflow_rect,
            padding: paddings(style, Some(basis)),
            border: borders(style),
            ..taffy::Layout::new()
        };
        self.set_unrounded_layout(child.into(), &layout);
        let mut candidates = output.oof_candidates;
        candidates.translate(location);
        candidates
    }

    /// The absolutely positioned box `child` with its static position, which
    /// the lines placed relative to the content box at `offset`.
    fn absolute_candidate(
        &self,
        child: BoxId,
        offset: (f32, f32),
        placed: &PlacedBox,
    ) -> OofCandidate {
        let at = |value: f32| AxisStaticPosition::from_edge(value, AxisStaticEdge::Start);
        OofCandidate {
            node: child.into(),
            order: placed.edge as u32,
            position: self.view(child.into()).position(),
            static_position: Point {
                x: at(offset.0 + placed.x),
                y: at(offset.1 + placed.y),
            },
        }
    }

    /// Lays out the boxes of `out_of_flow` that inline elements of the root
    /// `id` position, and returns them. The ones left over go to the boxes
    /// outside.
    fn lay_out_inside(
        &mut self,
        id: BoxId,
        out_of_flow: &mut OutOfFlow,
        output: &mut LayoutOutput,
    ) -> Vec<NodeId> {
        let OutOfFlow { outside, inside } = out_of_flow;
        inside.sort_by_key(|&(span, _)| span);
        let mut hoisted = Vec::new();
        for group in inside.chunk_by(|a, b| a.0 == b.0) {
            let candidates: Vec<OofCandidate> =
                group.iter().map(|&(_, candidate)| candidate).collect();
            let inline = self.boxes.inline(id);
            let area = inline.and_then(|inline| inline.padding_area(group[0].0, self.styles));
            // Without a font, an element has no box on any line. The box
            // around it then takes over.
            let Some(area) = area else {
                for candidate in candidates {
                    outside.push(candidate);
                }
                continue;
            };
            let area = OofPositioningArea {
                size: Size {
                    width: area.width,
                    height: area.height,
                },
                offset: Point {
                    x: area.x,
                    y: area.y,
                },
            };
            let claims = ContainingBlockClaims {
                absolute: true,
                fixed: false,
            };
            let direction = Direction::Ltr;
            let mut result =
                compute_oof_layout_for_area(self, id.into(), &candidates, area, direction, claims);
            hoisted.append(&mut result.hoisted);
            outside.append(&mut result.unclaimed);
            output.scrollable_overflow_rect = output
                .scrollable_overflow_rect
                .union(result.scrollable_overflow_rect);
        }
        hoisted
    }
}

/// The space around the content of a box, in CSS px: its padding, its border
/// and, as in taffy, its scrollbars. Percentages refer to `basis`.
fn around_content(view: &StyleView<'_>, basis: Option<f32>) -> taffy::Rect<f32> {
    let mut around = paddings(view.style, basis) + borders(view.style);
    let overflow = view.overflow();
    let bar = |axis: taffy::Overflow| match axis {
        taffy::Overflow::Scroll => view.scrollbar_width(),
        _ => 0.0,
    };
    around.right += bar(overflow.y);
    around.bottom += bar(overflow.x);
    around
}
