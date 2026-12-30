//! Scrolling: the offsets of scroll containers, how far they scroll, and
//! smooth scrolls.
//!
//! The offsets are kept in the box tree, across layouts. An update after a
//! scroll moves transforms in the display list and does no other work.

use super::Document;
use crate::{
    ControlKind, NodeId, Rect, ScrollBehavior,
    css::{
        PseudoElement,
        values::{Overflow, ScrollBehavior::Smooth as SmoothInCss},
    },
    interact::Glide,
    layout::{self, BoxKind, LayoutBox, extent},
    style::ComputedStyle,
};

impl Document {
    /// The element whose scroll offset is that of the viewport, as of the last
    /// [`update_layout`](Self::update_layout): the root element if the
    /// viewport scrolls, as `scrollingElement` gives it.
    ///
    /// The viewport scrolls only if `html` or `body` sets `overflow`,
    /// `overflow-x` or `overflow-y` to `auto` or `scroll`, which Chromium
    /// propagates to the viewport. In a browser it also scrolls without that.
    /// Here, content past the viewport is clipped then.
    pub fn scroller(&self) -> Option<NodeId> {
        self.boxes.viewport.and(self.dom.document_element())
    }

    /// How far the scroll container `node` scrolls along x and y, in CSS px,
    /// as of the last [`update_layout`](Self::update_layout). `None` for an
    /// element that is no scroll container.
    ///
    /// | Element | What scrolls |
    /// | --- | --- |
    /// | with `overflow: auto` or `scroll` | the content past the padding box without the scrollbars, along these axes |
    /// | [`scroller`](Self::scroller) | the content past the viewport without its scrollbars |
    /// | single-line input | its line past the content box, along x |
    /// | textarea | as above, also with `overflow: hidden` |
    /// | select with an open picker | the content of the picker |
    ///
    /// Other elements with `overflow: hidden` clip their content and do not
    /// scroll.
    pub fn scroll_range(&self, node: NodeId) -> Option<(f32, f32)> {
        if !self.dom.owns(node) {
            return None;
        }
        if self.scroller() == Some(node) {
            return self.viewport_scroll_range();
        }
        // An open picker scrolls as its select.
        let (layout_box, style) = match self.boxes.picker_box(node) {
            Some(picker) => (
                self.boxes.get(picker),
                self.styles
                    .get(node, Some(PseudoElement::Picker))
                    .filter(|style| layout::scrolls(style, BoxKind::Block))?,
            ),
            None => (
                self.boxes.get(self.boxes.box_of(node)?),
                self.styles.get(node, None)?,
            ),
        };
        let kind = self.dom.control_kind(node);
        if kind.is_some_and(ControlKind::is_single_line) {
            let line = self.boxes.inline(self.field_root(node)?)?;
            let width = content_width(&layout_box.layout);
            return Some((extent((line.line_width() - width).max(0.0)), 0.0));
        }
        let is_textarea = self.multiline(node);
        // The viewport took the `overflow` of this element.
        let is_viewport = self.boxes.viewport.is_some_and(|(taken, _)| taken == node);
        if is_viewport || (!is_textarea && !layout::scrolls(style, layout_box.kind)) {
            return None;
        }
        Some(box_scroll_range(layout_box, style, is_textarea))
    }

    fn viewport_scroll_range(&self) -> Option<(f32, f32)> {
        let (_, [overflow_x, overflow_y]) = self.boxes.viewport?;
        let [across, down] = self.boxes.viewport_gutters(&self.dom, &self.styles);
        let (width, height) = self.boxes.content_size;
        let range = |overflow: Overflow, content: f32, visible: f32| {
            if scrolls_by_user(overflow) {
                extent(content - extent(visible))
            } else {
                0.0
            }
        };
        Some((
            range(overflow_x, width, self.viewport.width - down),
            range(overflow_y, height, self.viewport.height - across),
        ))
    }

    /// The scroll offset of the scroll container `node` along x and y, in CSS
    /// px. It is within [`scroll_range`](Self::scroll_range), and `None` where
    /// that is.
    pub fn scroll_offset(&self, node: NodeId) -> Option<(f32, f32)> {
        self.scroll_range(node)?;
        let offset = self.boxes.scroll_offsets.get(&node);
        Some(offset.copied().unwrap_or_default())
    }

    /// The area in which the scroll container `node` shows its content, at the
    /// scroll offset zero, in CSS px from the document's origin.
    ///
    /// This is the padding box without the scrollbars, or the viewport without
    /// its scrollbars. For a select with an open picker it is that of the
    /// picker.
    pub(crate) fn scrollport(&self, node: NodeId) -> Option<Rect> {
        if self.scroller() == Some(node) {
            let [across, down] = self.boxes.viewport_gutters(&self.dom, &self.styles);
            return Some(Rect {
                x: 0.0,
                y: 0.0,
                width: self.viewport.width - down,
                height: self.viewport.height - across,
            });
        }
        let id = match self.boxes.picker_box(node) {
            Some(picker) => picker,
            None => self.boxes.box_of(node)?,
        };
        let layout_box = self.boxes.get(id);
        let rect = layout_box.rect?;
        let layout = &layout_box.layout;
        let (border, bars) = (layout.border, layout.scrollbar_size);
        Some(Rect {
            x: rect.x + border.left,
            y: rect.y + border.top,
            width: (rect.width - border.left - border.right - bars.width).max(0.0),
            height: (rect.height - border.top - border.bottom - bars.height).max(0.0),
        })
    }

    /// Scrolls the scroll container `node` to `(x, y)` in CSS px, as
    /// [`scroll_to_with`](Self::scroll_to_with) does with
    /// [`ScrollBehavior::Auto`].
    pub fn scroll_to(&mut self, node: NodeId, x: f32, y: f32) {
        self.scroll_to_with(node, x, y, ScrollBehavior::Auto);
    }

    /// Scrolls the scroll container `node` to `(x, y)` in CSS px, clamped to
    /// its [`scroll_range`](Self::scroll_range). Does nothing for an element
    /// that is no scroll container.
    ///
    /// An axis that is NaN stays as it is, or ends where the glide under way
    /// ends. A change sends a `scroll` event at the element.
    ///
    /// The scroll is instant, unless `behavior` is
    /// [`ScrollBehavior::Smooth`], or `Auto` for an element whose
    /// `scroll-behavior` is `smooth`. Such a scroll glides:
    ///
    /// - It starts where the element is, and follows an ease-out cubic curve
    ///   on the real clock of [`set_clock`](Self::set_clock). Each
    ///   [`update`](Self::update) moves the element along.
    /// - It takes 150 ms up to a distance of 120 px, and 300 ms from 1,120 px.
    /// - It replaces a glide of the same element. An instant scroll stops one.
    ///
    /// Scrolling is cheap: the next [`update`](Self::update) moves the
    /// transform of the content. It styles, lays out and paints nothing.
    pub fn scroll_to_with(&mut self, node: NodeId, x: f32, y: f32, behavior: ScrollBehavior) {
        let (Some((width, height)), Some(old)) =
            (self.scroll_range(node), self.scroll_offset(node))
        else {
            return;
        };
        let is_smooth = self.is_smooth(node, behavior);
        let stays_at = if is_smooth {
            self.scroll_target(node).unwrap_or(old)
        } else {
            old
        };
        let clamp = |value: f32, stays_at: f32, range: f32| {
            if value.is_nan() {
                stays_at
            } else {
                value.clamp(0.0, range)
            }
        };
        let to = (clamp(x, stays_at.0, width), clamp(y, stays_at.1, height));
        let under_way = self.glides.iter().position(|&(own, _)| own == node);
        if is_smooth && to != old {
            let glide = Glide::new(old, to, self.clock.real);
            match under_way {
                Some(at) => self.glides[at].1 = glide,
                None => self.glides.push((node, glide)),
            }
            return;
        }
        if let Some(at) = under_way {
            self.glides.remove(at);
        }
        self.set_scroll_offset(node, old, to);
    }

    /// Scrolls the scroll container `node` by `(dx, dy)` in CSS px, as
    /// [`scroll_to`](Self::scroll_to) does.
    pub fn scroll_by(&mut self, node: NodeId, dx: f32, dy: f32) {
        self.scroll_by_with(node, dx, dy, ScrollBehavior::Auto);
    }

    /// Scrolls the scroll container `node` by `(dx, dy)` in CSS px, as
    /// [`scroll_to_with`](Self::scroll_to_with) does.
    ///
    /// A smooth scroll goes that far past the end of the glide under way, so
    /// that several steps in a row add up.
    pub fn scroll_by_with(&mut self, node: NodeId, dx: f32, dy: f32, behavior: ScrollBehavior) {
        if let Some((x, y)) = self.scroll_from(node, behavior) {
            self.scroll_to_with(node, x + dx, y + dy, behavior);
        }
    }

    /// Scrolls the element `node` into view, as
    /// [`scroll_into_view_with`](Self::scroll_into_view_with) does with
    /// [`ScrollBehavior::Auto`].
    pub fn scroll_into_view(&mut self, node: NodeId) {
        self.scroll_into_view_with(node, ScrollBehavior::Auto);
    }

    /// Scrolls the scroll containers around the element `node` as little as
    /// brings its border box into view, as of the last
    /// [`update_layout`](Self::update_layout). This is `scrollIntoView` with
    /// `block` and `inline` set to `nearest`.
    ///
    /// The scroll containers are those that the containing blocks of the
    /// element are in. The innermost one scrolls first, and the viewport last.
    /// Each scrolls as [`scroll_to_with`](Self::scroll_to_with) does with
    /// `behavior`. A smooth scroll goes on from the end of the glide under way.
    pub fn scroll_into_view_with(&mut self, node: NodeId, behavior: ScrollBehavior) {
        let Some(mut target) = self.border_box(node) else {
            return;
        };
        for scroller in self.scroll_chain(node) {
            let Some(old) = self.scroll_from(scroller, behavior) else {
                continue;
            };
            let Some(port) = self.scrollport(scroller) else {
                continue;
            };
            let x = nearest_offset(target.x, target.width, port.x, port.width, old.0);
            let y = nearest_offset(target.y, target.height, port.y, port.height, old.1);
            self.scroll_to_with(scroller, x, y, behavior);
            // The scroll moves the element for the outer containers.
            let new = self.scroll_target(scroller).unwrap_or(old);
            target.x -= new.0;
            target.y -= new.1;
        }
    }

    /// Sets whether the scrolls of the user glide as
    /// [`ScrollBehavior::Smooth`] does. They are instant by default, but glide
    /// by default in Chromium on a desktop.
    ///
    /// This is for the wheel, the scroll keys, presses on a scrollbar's track
    /// and focus moved by navigation. Drags of a thumb never glide.
    pub fn set_smooth_scrolling(&mut self, on: bool) {
        self.smooth_scrolling = on;
    }

    /// How the scrolls of the user move.
    pub(crate) fn user_scroll(&self) -> ScrollBehavior {
        if self.smooth_scrolling {
            ScrollBehavior::Smooth
        } else {
            ScrollBehavior::Instant
        }
    }

    /// Whether a scroll of `node` with `behavior` glides.
    fn is_smooth(&self, node: NodeId, behavior: ScrollBehavior) -> bool {
        match behavior {
            ScrollBehavior::Auto => self
                .style(node)
                .is_some_and(|style| style.rare.scroll_behavior == SmoothInCss),
            ScrollBehavior::Instant => false,
            ScrollBehavior::Smooth => true,
        }
    }

    /// Where the scroll container `node` comes to rest: where its glide ends,
    /// or without one its [`scroll_offset`](Self::scroll_offset).
    pub(crate) fn scroll_target(&self, node: NodeId) -> Option<(f32, f32)> {
        let offset = self.scroll_offset(node)?;
        let Some((_, glide)) = self.glides.iter().find(|&&(own, _)| own == node) else {
            return Some(offset);
        };
        // The range may have shrunk since the glide started.
        let (width, height) = self.scroll_range(node)?;
        Some((glide.to.0.min(width), glide.to.1.min(height)))
    }

    /// Where a relative scroll of `node` with `behavior` starts: at the end of
    /// the glide under way if it glides too, or else where the element is.
    pub(crate) fn scroll_from(&self, node: NodeId, behavior: ScrollBehavior) -> Option<(f32, f32)> {
        if self.is_smooth(node, behavior) {
            self.scroll_target(node)
        } else {
            self.scroll_offset(node)
        }
    }

    /// Moves each glide to where it is at the real clock's time. Drops those
    /// that ended and those whose element does not scroll any more.
    pub(super) fn advance_glides(&mut self) {
        if self.glides.is_empty() {
            return;
        }
        let now = self.clock.real;
        for (node, glide) in std::mem::take(&mut self.glides) {
            let (Some((width, height)), Some(old)) =
                (self.scroll_range(node), self.scroll_offset(node))
            else {
                continue;
            };
            let ((x, y), is_done) = glide.at(now);
            self.set_scroll_offset(node, old, (x.clamp(0.0, width), y.clamp(0.0, height)));
            if !is_done {
                self.glides.push((node, glide));
            }
        }
    }

    /// Changes the scroll offset of `node` from `old` to `new`.
    fn set_scroll_offset(&mut self, node: NodeId, old: (f32, f32), new: (f32, f32)) {
        if new == old {
            return;
        }
        if new == (0.0, 0.0) {
            self.boxes.scroll_offsets.remove(&node);
        } else {
            self.boxes.scroll_offsets.insert(node, new);
        }
        self.scroll_stale = true;
        // Recorded: a scroll of a picker sends no `scroll` event at its select.
        if !self.scrolled.contains(&node) && self.boxes.picker_box(node).is_none() {
            self.scrolled.push(node);
        }
    }

    /// Clamps the scroll offsets to the ranges of a new layout, and drops
    /// those of elements that do not scroll any more.
    pub(super) fn clamp_scroll_offsets(&mut self) {
        let offsets: Vec<(NodeId, (f32, f32))> = self
            .boxes
            .scroll_offsets
            .iter()
            .map(|(&node, &offset)| (node, offset))
            .collect();
        for (node, old) in offsets {
            match self.scroll_range(node) {
                Some((width, height)) => {
                    let new = (old.0.min(width), old.1.min(height));
                    self.set_scroll_offset(node, old, new);
                }
                None => {
                    self.boxes.scroll_offsets.remove(&node);
                    self.scroll_stale = true;
                }
            }
        }
    }

    /// Takes the scroll containers whose offset changed since the last call,
    /// each once, in the order in which they first changed.
    pub(crate) fn take_scrolled(&mut self) -> Vec<NodeId> {
        std::mem::take(&mut self.scrolled)
    }
}

/// Whether the user can scroll along an axis with `overflow`.
fn scrolls_by_user(overflow: Overflow) -> bool {
    matches!(overflow, Overflow::Auto | Overflow::Scroll)
}

/// How far a scroll container of the style `style` scrolls along x and y. A
/// textarea scrolls with `overflow: hidden` too.
fn box_scroll_range(
    layout_box: &LayoutBox,
    style: &ComputedStyle,
    is_textarea: bool,
) -> (f32, f32) {
    let range = |overflow: Overflow, hidden_length: f32| {
        if scrolls_by_user(overflow) || (is_textarea && overflow == Overflow::Hidden) {
            extent(hidden_length)
        } else {
            0.0
        }
    };
    let layout = &layout_box.layout;
    (
        range(style.overflow_x, layout.scroll_width()),
        range(style.overflow_y, layout.scroll_height()),
    )
}

/// The scroll offset nearest to `offset` that shows a target along one axis.
///
/// The target goes from `start` over `size`, and the area that shows it from
/// `port_start` over `port_size`, both at the offset zero. A target that is
/// larger than the area is aligned to the edge that is nearer.
pub(super) fn nearest_offset(
    start: f32,
    size: f32,
    port_start: f32,
    port_size: f32,
    offset: f32,
) -> f32 {
    let port_start = port_start + offset;
    let end = start + size;
    let port_end = port_start + port_size;
    let is_larger = size > port_size;
    let (is_before, is_after) = (start < port_start, end > port_end);
    if is_before && is_after {
        offset
    } else if (is_before && !is_larger) || (is_after && is_larger) {
        offset + start - port_start
    } else if is_before || is_after {
        offset + end - port_end
    } else {
        offset
    }
}

/// The width of the content box of a box laid out as `layout`.
pub(super) fn content_width(layout: &taffy::Layout) -> f32 {
    let around =
        layout.border.left + layout.border.right + layout.padding.left + layout.padding.right;
    (layout.size.width - around).max(0.0)
}
