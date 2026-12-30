//! Scrollbars: where their track, thumb and corner are, and which part of them
//! is hovered or pressed.
//!
//! They follow Chromium's classic scrollbars:
//!
//! - **Thickness**: 15 px, 10 px with `scrollbar-width: thin`, and 0 with
//!   `none`. `::-webkit-scrollbar` overrides it: its `width` is the thickness
//!   of the vertical scrollbar and its `height` that of the horizontal one, in
//!   whole px. There, `auto` is 15 px and a percentage is 0. `display: none`
//!   hides both scrollbars.
//! - **Track**: the whole length of the scrollbar, less the corner where both
//!   meet.
//! - **Thumb**: as long as the track times the visible share of the content,
//!   rounded. It is at least 17 px long, or longer if its `min-height` or
//!   `min-width` says so. There is no thumb if it does not fit or if nothing
//!   scrolls.
//! - **Position of the thumb**: the scroll offset over the scroll range, times
//!   the free length of the track, in whole px. A thumb that is scrolled at all
//!   is at least 1 px off the start.
//!
//! Pairs of scrollbars are always in the order of [`Axis`]: the horizontal one,
//! then the vertical one.

use super::{
    BoxTree, scrolls,
    style::{extent, gutter, used},
};
use crate::{
    Dom, ElementState, NodeId, Rect,
    css::{
        PseudoElement,
        values::{Display, LengthPercentageAuto, Overflow},
    },
    style::{ComputedStyle, Styles},
};

/// The direction a scrollbar scrolls along.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Axis {
    /// Along x: the scrollbar at the bottom.
    Horizontal,
    /// Along y: the scrollbar at the right.
    Vertical,
}

impl Axis {
    /// 0 for the horizontal axis, 1 for the vertical one.
    pub fn index(self) -> usize {
        match self {
            Axis::Horizontal => 0,
            Axis::Vertical => 1,
        }
    }
}

/// A part of the scrollbars of a scroll container.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ScrollbarHit {
    /// The thumb of the scrollbar along `axis`.
    Thumb {
        /// The scrollbar's.
        axis: Axis,
    },
    /// The track of the scrollbar along `axis`.
    Track {
        /// The scrollbar's.
        axis: Axis,
        /// Whether it is the part before the thumb, toward the start, else
        /// the part after it.
        before: bool,
    },
    /// The corner between the two scrollbars.
    Corner,
}

/// Which part of the scrollbars of a scroll container is hovered, and which is
/// active.
///
/// `:hover` and `:active` match these after `::-webkit-scrollbar`, `-track`,
/// `-thumb` and `-corner`.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct ScrollbarPart {
    /// The part under the pointer.
    pub hover: Option<ScrollbarHit>,
    /// The part pressed or dragged.
    pub active: Option<ScrollbarHit>,
}

impl ScrollbarPart {
    /// The states of the part `pseudo` of the scrollbar along `axis`, which is
    /// `None` for the corner. The scrollbar as a whole has the states of its
    /// track and thumb.
    pub(crate) fn states(self, axis: Option<Axis>, pseudo: PseudoElement) -> ElementState {
        let of = |hit: Option<ScrollbarHit>| match (hit, pseudo) {
            (Some(ScrollbarHit::Corner), PseudoElement::ScrollbarCorner) => true,
            (Some(ScrollbarHit::Thumb { axis: on }), PseudoElement::ScrollbarThumb)
            | (Some(ScrollbarHit::Track { axis: on, .. }), PseudoElement::ScrollbarTrack)
            | (
                Some(ScrollbarHit::Thumb { axis: on } | ScrollbarHit::Track { axis: on, .. }),
                PseudoElement::Scrollbar,
            ) => Some(on) == axis,
            _ => false,
        };
        let mut states = ElementState::empty();
        if of(self.hover) {
            states |= ElementState::HOVER;
        }
        if of(self.active) {
            states |= ElementState::ACTIVE;
        }
        states
    }
}

/// A length in the style of a scrollbar part in whole px, as in Chromium.
/// `auto` is `auto_px`, and a percentage counts as 0.
fn whole_px(value: &LengthPercentageAuto, auto_px: f32) -> f32 {
    match value {
        LengthPercentageAuto::Auto => auto_px,
        LengthPercentageAuto::LengthPercentage(value) => extent(used(value, Some(0.0))).trunc(),
    }
}

/// How thick the scrollbars of the scroll container `node` of `style` are, in
/// CSS px.
pub(crate) fn thickness(styles: &Styles, node: NodeId, style: &ComputedStyle) -> [f32; 2] {
    let default = gutter(style);
    let Some(bar) = styles.get(node, Some(PseudoElement::Scrollbar)) else {
        return [default; 2];
    };
    if bar.display == Display::None {
        return [0.0; 2];
    }
    [
        whole_px(&bar.height, default),
        whole_px(&bar.width, default),
    ]
}

/// The thumb of a scrollbar: how long it is, and how it moves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Thumb {
    /// Its length along the track, in whole px.
    pub(crate) length: f32,
    /// How far it moves along the track, in px.
    pub(crate) travel: f32,
    /// The scroll range, over which it moves that far.
    pub(crate) range: f32,
}

impl Thumb {
    /// How far it is from the start of the track at the scroll offset
    /// `offset`, in whole px.
    pub(crate) fn position(&self, offset: f32) -> f32 {
        if self.range <= 0.0 {
            return 0.0;
        }
        let position = offset.max(0.0) * self.travel / self.range;
        if !position.is_finite() {
            return 0.0;
        }
        if position > 0.0 && position < 1.0 {
            1.0
        } else {
            position.trunc().min(self.travel)
        }
    }
}

/// One scrollbar of a scroll container.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Bar {
    /// The rectangle of the scrollbar, which its track fills, in the space of
    /// the box.
    pub(crate) track: Rect,
    /// Its thumb, if one shows.
    pub(crate) thumb: Option<Thumb>,
}

impl Bar {
    /// The rectangle of the thumb at the scroll offset `offset`, if one shows.
    /// `axis` is that of this scrollbar.
    pub(crate) fn thumb_rect(&self, axis: Axis, offset: f32) -> Option<Rect> {
        let thumb = self.thumb?;
        let mut rect = self.track;
        match axis {
            Axis::Horizontal => {
                rect.x += thumb.position(offset);
                rect.width = thumb.length;
            }
            Axis::Vertical => {
                rect.y += thumb.position(offset);
                rect.height = thumb.length;
            }
        }
        Some(rect)
    }
}

/// The scrollbars of a scroll container.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Bars {
    /// The scrollbar of each axis, if it shows.
    pub(crate) bars: [Option<Bar>; 2],
    /// The corner between them, if both show.
    pub(crate) corner: Option<Rect>,
}

impl Bars {
    /// The part at the point `(x, y)` in the space of the box, which is
    /// scrolled by `offset`.
    pub(crate) fn hit(&self, x: f32, y: f32, offset: (f32, f32)) -> Option<ScrollbarHit> {
        let inside = |rect: Rect| rect.contains(x, y);
        if self.corner.is_some_and(inside) {
            return Some(ScrollbarHit::Corner);
        }
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let Some(bar) = self.bars[axis.index()].filter(|bar| inside(bar.track)) else {
                continue;
            };
            let along = [offset.0, offset.1][axis.index()];
            if let Some(thumb) = bar.thumb_rect(axis, along) {
                if inside(thumb) {
                    return Some(ScrollbarHit::Thumb { axis });
                }
                let before = match axis {
                    Axis::Horizontal => x < thumb.x,
                    Axis::Vertical => y < thumb.y,
                };
                return Some(ScrollbarHit::Track { axis, before });
            }
            return Some(ScrollbarHit::Track {
                axis,
                before: false,
            });
        }
        None
    }
}

/// The least length of a thumb, in px. Recorded from Chromium, for scrollbars
/// of any thickness and length.
const MIN_THUMB: f32 = 17.0;

/// The least length of the thumb along `axis` of the scroll container `node`:
/// [`MIN_THUMB`], or its `min-width` or `min-height` if that is more.
fn minimum_thumb(styles: &Styles, node: NodeId, axis: Axis) -> f32 {
    let Some(bars) = styles.bars(node) else {
        return MIN_THUMB;
    };
    let thumb = &bars.axes[axis.index()][2];
    let min = match axis {
        Axis::Horizontal => &thumb.min_width,
        Axis::Vertical => &thumb.min_height,
    };
    whole_px(min, 0.0).max(MIN_THUMB)
}

/// The scrollbars of the element `node`, if it is a scroll container that
/// shows any. For a select with an open picker, those of the picker. The
/// viewport has its own function, [`viewport_bars`].
pub(crate) fn bars(boxes: &BoxTree, styles: &Styles, node: NodeId) -> Option<Bars> {
    if boxes.viewport.is_some_and(|(viewport, _)| viewport == node) {
        return None;
    }
    let (style, layout_box) = match boxes.picker_box(node) {
        Some(picker) => (
            styles.get(node, Some(PseudoElement::Picker))?,
            boxes.get(picker),
        ),
        None => (styles.get(node, None)?, boxes.get(boxes.box_of(node)?)),
    };
    if !scrolls(style, layout_box.kind) {
        return None;
    }
    let rect = layout_box.rect?;
    let layout = &layout_box.layout;
    let (border, room) = (layout.border, layout.scrollbar_size);
    let (across, down) = (extent(room.height), extent(room.width));
    if across <= 0.0 && down <= 0.0 {
        return None;
    }
    let area = Rect {
        x: rect.x + border.left,
        y: rect.y + border.top,
        width: extent(rect.width - border.left - border.right - down),
        height: extent(rect.height - border.top - border.bottom - across),
    };
    let range = |overflow: Overflow, range: f32| match overflow {
        Overflow::Auto | Overflow::Scroll => extent(range),
        _ => 0.0,
    };
    let ranges = [
        range(style.overflow_x, layout.scroll_width()),
        range(style.overflow_y, layout.scroll_height()),
    ];
    Some(place(styles, node, area, [across, down], ranges))
}

/// The scrollbars of the viewport, in the space of the viewport, if it shows
/// any. They take the styles of the scrollbar parts of the root element.
pub(crate) fn viewport_bars(boxes: &BoxTree, dom: &Dom, styles: &Styles) -> Option<Bars> {
    let (_, overflow) = boxes.viewport?;
    let html = dom.document_element()?;
    let [across, down] = boxes.viewport_gutters(dom, styles).map(extent);
    if across <= 0.0 && down <= 0.0 {
        return None;
    }
    let (width, height) = boxes.viewport_size;
    let area = Rect {
        x: 0.0,
        y: 0.0,
        width: extent(width - down),
        height: extent(height - across),
    };
    let (content_width, content_height) = boxes.content_size;
    let range = |overflow: Overflow, content: f32, visible: f32| match overflow {
        Overflow::Auto | Overflow::Scroll => extent(content - visible),
        _ => 0.0,
    };
    let ranges = [
        range(overflow[0], content_width, area.width),
        range(overflow[1], content_height, area.height),
    ];
    Some(place(styles, html, area, [across, down], ranges))
}

/// The scrollbars around `area`, the part of the scroll container `node` that
/// shows its content.
///
/// `thickness` is how thick each scrollbar is, or 0 if it does not show, and
/// `ranges` how far each scrolls.
fn place(styles: &Styles, node: NodeId, area: Rect, thickness: [f32; 2], ranges: [f32; 2]) -> Bars {
    let [across, down] = thickness;
    let bottom = Rect {
        y: area.y + area.height,
        height: across,
        ..area
    };
    let right = Rect {
        x: area.x + area.width,
        width: down,
        ..area
    };
    let bar = |axis: Axis, track: Rect, length: f32| {
        let minimum = || minimum_thumb(styles, node, axis);
        Bar {
            track,
            thumb: place_thumb(length.round(), ranges[axis.index()].round(), minimum),
        }
    };
    Bars {
        bars: [
            (across > 0.0).then(|| bar(Axis::Horizontal, bottom, area.width)),
            (down > 0.0).then(|| bar(Axis::Vertical, right, area.height)),
        ],
        corner: (across > 0.0 && down > 0.0).then_some(Rect {
            x: right.x,
            y: bottom.y,
            width: down,
            height: across,
        }),
    }
}

/// The thumb in a track of `length`, which is also the visible length of the
/// content, for a scroll range of `range`. `minimum` gives its least length.
fn place_thumb(length: f32, range: f32, minimum: impl FnOnce() -> f32) -> Option<Thumb> {
    if range <= 0.0 {
        return None;
    }
    let visible_share = length / (length + range);
    let thumb = (visible_share * length).round().max(minimum());
    (thumb > 0.0 && thumb <= length).then_some(Thumb {
        length: thumb,
        travel: length - thumb,
        range,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thumb_moves_in_whole_px_and_at_least_one_off_its_start() {
        let thumb = Thumb {
            length: 50.0,
            travel: 100.0,
            range: 300.0,
        };
        assert_eq!(thumb.position(0.0), 0.0);
        assert_eq!(thumb.position(1.0), 1.0);
        assert_eq!(thumb.position(10.0), 3.0);
        assert_eq!(thumb.position(300.0), 100.0);
        assert_eq!(thumb.position(f32::NAN), 0.0);
        assert_eq!(thumb.position(-5.0), 0.0);
    }

    #[test]
    fn a_part_is_hovered_or_active_on_its_own_scrollbar_only() {
        let thumb = ScrollbarHit::Thumb {
            axis: Axis::Vertical,
        };
        let parts = ScrollbarPart {
            hover: Some(thumb),
            active: None,
        };
        let vertical = Some(Axis::Vertical);
        let horizontal = Some(Axis::Horizontal);
        assert_eq!(
            parts.states(vertical, PseudoElement::ScrollbarThumb),
            ElementState::HOVER
        );
        assert_eq!(
            parts.states(vertical, PseudoElement::Scrollbar),
            ElementState::HOVER
        );
        assert!(
            parts
                .states(vertical, PseudoElement::ScrollbarTrack)
                .is_empty()
        );
        assert!(
            parts
                .states(horizontal, PseudoElement::ScrollbarThumb)
                .is_empty()
        );
        assert!(
            parts
                .states(None, PseudoElement::ScrollbarCorner)
                .is_empty()
        );
        let corner = ScrollbarPart {
            hover: None,
            active: Some(ScrollbarHit::Corner),
        };
        assert_eq!(
            corner.states(None, PseudoElement::ScrollbarCorner),
            ElementState::ACTIVE
        );
    }
}
