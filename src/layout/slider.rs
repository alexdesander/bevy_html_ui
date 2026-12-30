//! Range sliders: where the track and the thumb are, how tall the slider is,
//! and which of its parts is hovered or pressed.
//!
//! All of this is recorded from Chromium:
//!
//! - **Slider**: its natural width is 129 px, and its natural height is the
//!   outer height of its track.
//! - **Track**: a `border-box` block, as wide as the content box of the slider
//!   less its margins, and centered in its height. Its `auto` height holds the
//!   outer height of the thumb.
//! - **Thumb**: a `border-box` block at the top of the content box of the
//!   track, after its margins. An `auto` size is 16 px, unless the thumb has
//!   `appearance: none`. Then an `auto` width fills the track. The thumb moves
//!   along the track by the share of its value in the range.
//! - **`display: none`**: a track that is not displayed hides its thumb as well
//!   and leaves the slider no natural height. A thumb that is not displayed
//!   takes no room in its track, and the pointer never hits it.
//! - **Percentage heights**: one of the track counts as `auto` for the natural
//!   height, and resolves against the content box once the slider has its size.
//!   One of the thumb resolves against the content box of the track if the
//!   height of the track does not depend on the thumb, and counts as `auto`
//!   otherwise.
//!
//! The styles of the parts are `None` for a slider with its default look, whose
//! parts are laid out as unstyled ones.

use super::style::{layout_unit, margin, padding, used};
use crate::{
    ElementState, Rect,
    css::{
        PseudoElement,
        values::{BoxSizing, Display, LengthPercentage, LengthPercentageAuto},
    },
    style::ComputedStyle,
};

/// The natural width of a slider: the default length of a track in Chromium.
pub(crate) const TRACK_LENGTH: f32 = 129.0;

/// The width and height of a thumb whose size is `auto` and that keeps its look.
const THUMB: f32 = 16.0;

/// The part of a slider at a point.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SliderHit {
    /// The track, or anywhere else on the slider but the thumb.
    Track,
    /// The thumb.
    Thumb,
}

/// Which part of a slider is hovered, and which is active.
///
/// `:hover` and `:active` match these after `::-webkit-slider-runnable-track`
/// and `::-webkit-slider-thumb`.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct SliderPart {
    /// The part under the pointer.
    pub hover: Option<SliderHit>,
    /// The part pressed.
    pub active: Option<SliderHit>,
}

impl SliderPart {
    /// The states of the part `pseudo`. The track has those of the thumb too,
    /// since it holds it.
    pub(crate) fn states(self, pseudo: PseudoElement) -> ElementState {
        let of = |hit: Option<SliderHit>| match pseudo {
            PseudoElement::SliderTrack => hit.is_some(),
            PseudoElement::SliderThumb => hit == Some(SliderHit::Thumb),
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

/// Where the parts of a slider are, in the space of its content box.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Slider {
    /// The border box of the track.
    pub(crate) track: Rect,
    /// The border box of the thumb at the value of the slider.
    pub(crate) thumb: Rect,
    /// Where the left edge of the thumb is at the minimum.
    start: f32,
    /// How far the thumb moves from the minimum to the maximum.
    pub(crate) travel: f32,
    /// Whether the thumb is displayed. Without one, the slider does not follow
    /// the pointer (recorded from Chromium).
    pub(crate) thumb_shown: bool,
}

impl Slider {
    /// The parts of a slider whose border box is `rect`, with the borders and
    /// paddings of `layout`. See [`of`](Self::of) for the rest.
    pub(crate) fn in_box(
        rect: Rect,
        layout: &taffy::Layout,
        track: Option<&ComputedStyle>,
        thumb: Option<&ComputedStyle>,
        position: f32,
    ) -> Slider {
        let (border, padding) = (layout.border, layout.padding);
        let content = Rect {
            x: rect.x + border.left + padding.left,
            y: rect.y + border.top + padding.top,
            width: (rect.width - border.left - border.right - padding.left - padding.right)
                .max(0.0),
            height: (rect.height - border.top - border.bottom - padding.top - padding.bottom)
                .max(0.0),
        };
        Slider::of(content, track, thumb, position)
    }

    /// The parts of a slider whose content box is `content`.
    ///
    /// `track` and `thumb` are the styles of the parts, and `position` is the
    /// share of the value in the range, from 0 to 1.
    pub(crate) fn of(
        content: Rect,
        track: Option<&ComputedStyle>,
        thumb: Option<&ComputedStyle>,
        position: f32,
    ) -> Slider {
        let basis = Some(content.width);
        let track_height = TrackHeight::of(track, thumb, Some(content.height));
        let track_sides = Sides::of(track, basis);
        let free = content.height - track_height.outer();
        let track_rect = Rect {
            x: content.x + track_sides.margin_left,
            y: content.y + layout_unit(free / 2.0) + track_height.margin_top,
            width: (content.width - track_sides.margin_left - track_sides.margin_right).max(0.0),
            height: track_height.height,
        };
        let inner_x = track_rect.x + track_sides.frame_left;
        let inner_y = track_rect.y
            + track.map_or(0.0, |style| {
                style.border_top_width + padding(&style.padding_top, basis)
            });
        let inner_width =
            (track_rect.width - track_sides.frame_left - track_sides.frame_right).max(0.0);

        let thumb_height = ThumbHeight::of(thumb, track_height.content);
        let thumb_sides = Sides::of(thumb, basis);
        let thumb_width = thumb_width(thumb, &thumb_sides, inner_width);
        let travel = (inner_width - thumb_width).max(0.0);
        let start = inner_x + thumb_sides.margin_left;
        let position = if position.is_finite() {
            position.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb_rect = Rect {
            x: start + layout_unit(travel * position),
            y: inner_y + thumb_height.margin_top,
            width: thumb_width,
            height: thumb_height.height,
        };
        Slider {
            track: track_rect,
            thumb: thumb_rect,
            start,
            travel,
            thumb_shown: thumb.is_none_or(|style| style.display != Display::None),
        }
    }

    /// The part at the point `(x, y)`, which is on the slider. All of the slider
    /// but its thumb counts as the track.
    pub(crate) fn hit(&self, x: f32, y: f32) -> SliderHit {
        if self.thumb_shown && self.thumb.contains(x, y) {
            SliderHit::Thumb
        } else {
            SliderHit::Track
        }
    }

    /// The share of the range, from 0 to 1, that puts the center of the thumb at
    /// `x`, or as near to it as the thumb gets. Chromium places the thumb under
    /// the pointer this way.
    pub(crate) fn fraction_at(&self, x: f32) -> f64 {
        if self.travel <= 0.0 || !x.is_finite() {
            return 0.0;
        }
        let offset = (x - self.thumb.width / 2.0 - self.start).clamp(0.0, self.travel);
        f64::from(layout_unit(offset)) / f64::from(self.travel)
    }
}

/// The natural height of a slider with the part styles `track` and `thumb`: the
/// outer height of its track.
pub(crate) fn natural_height(track: Option<&ComputedStyle>, thumb: Option<&ComputedStyle>) -> f32 {
    if track.is_some_and(|track| track.display == Display::None) {
        return 0.0;
    }
    TrackHeight::of(track, thumb, None).outer().max(0.0)
}

/// The size of a track along y.
struct TrackHeight {
    /// The height of its border box.
    height: f32,
    margin_top: f32,
    margin_bottom: f32,
    /// The height of its content box, if that does not depend on the thumb.
    /// Percentage heights of the thumb resolve against it.
    content: Option<f32>,
}

impl TrackHeight {
    /// The height of a track of the style `track` that holds a thumb of the
    /// style `thumb`. A percentage height resolves against `basis`.
    fn of(
        track: Option<&ComputedStyle>,
        thumb: Option<&ComputedStyle>,
        basis: Option<f32>,
    ) -> Self {
        let thumb_height = || ThumbHeight::of(thumb, None).outer().max(0.0);
        let Some(style) = track else {
            return Self {
                height: thumb_height(),
                margin_top: 0.0,
                margin_bottom: 0.0,
                content: None,
            };
        };
        let frame = vertical_frame(style);
        let definite = match &style.height {
            LengthPercentageAuto::LengthPercentage(LengthPercentage::Percentage(_)) => {
                basis.is_some()
            }
            LengthPercentageAuto::LengthPercentage(_) => true,
            _ => false,
        };
        let auto = if definite {
            frame
        } else {
            thumb_height() + frame
        };
        let height = part_size(&style.height, style, frame, auto, basis);
        Self {
            height,
            margin_top: margin(&style.margin_top, None),
            margin_bottom: margin(&style.margin_bottom, None),
            content: definite.then_some(height - frame),
        }
    }

    /// The height with the margins.
    fn outer(&self) -> f32 {
        self.height + self.margin_top + self.margin_bottom
    }
}

/// The size of a thumb along y, which is 0 if it is not displayed.
struct ThumbHeight {
    /// The height of its border box.
    height: f32,
    margin_top: f32,
    margin_bottom: f32,
}

impl ThumbHeight {
    /// The height of a thumb of the style `thumb`. A percentage height resolves
    /// against `basis`.
    fn of(thumb: Option<&ComputedStyle>, basis: Option<f32>) -> Self {
        let without_margins = |height: f32| Self {
            height,
            margin_top: 0.0,
            margin_bottom: 0.0,
        };
        let Some(style) = thumb else {
            return without_margins(THUMB);
        };
        if style.display == Display::None {
            return without_margins(0.0);
        }
        let frame = vertical_frame(style);
        let auto = if style.rare.appearance.is_auto() {
            THUMB
        } else {
            frame
        };
        Self {
            height: part_size(&style.height, style, frame, auto, basis),
            margin_top: margin(&style.margin_top, None),
            margin_bottom: margin(&style.margin_bottom, None),
        }
    }

    /// The height with the margins.
    fn outer(&self) -> f32 {
        self.height + self.margin_top + self.margin_bottom
    }
}

/// The margins of a part along x, and its borders with their paddings. All are
/// 0 for an unstyled part.
#[derive(Default)]
struct Sides {
    margin_left: f32,
    margin_right: f32,
    frame_left: f32,
    frame_right: f32,
}

impl Sides {
    /// The sides of a part of `style`, with percentages of `basis`.
    fn of(style: Option<&ComputedStyle>, basis: Option<f32>) -> Self {
        style.map_or_else(Self::default, |style| Self {
            margin_left: margin(&style.margin_left, basis),
            margin_right: margin(&style.margin_right, basis),
            frame_left: style.border_left_width + padding(&style.padding_left, basis),
            frame_right: style.border_right_width + padding(&style.padding_right, basis),
        })
    }
}

/// The width of the border box of a thumb in a track whose content box is
/// `available` wide.
fn thumb_width(thumb: Option<&ComputedStyle>, sides: &Sides, available: f32) -> f32 {
    let Some(style) = thumb else {
        return THUMB;
    };
    let frame = sides.frame_left + sides.frame_right;
    let auto = if style.rare.appearance.is_auto() {
        THUMB
    } else {
        available - sides.margin_left - sides.margin_right
    };
    part_size(&style.width, style, frame, auto, Some(available))
}

/// The borders and paddings of a part along y. Percentages count as 0.
fn vertical_frame(style: &ComputedStyle) -> f32 {
    style.border_top_width
        + style.border_bottom_width
        + padding(&style.padding_top, None)
        + padding(&style.padding_bottom, None)
}

/// The size of the border box of a part along one axis.
///
/// `value` is its computed size on that axis, `frame` its borders and paddings,
/// and `auto` its size if `value` is `auto`. A percentage resolves against
/// `basis`, and counts as `auto` without one.
fn part_size(
    value: &LengthPercentageAuto,
    style: &ComputedStyle,
    frame: f32,
    auto: f32,
    basis: Option<f32>,
) -> f32 {
    let size = match value {
        LengthPercentageAuto::LengthPercentage(value)
            if basis.is_some() || !matches!(value, LengthPercentage::Percentage(_)) =>
        {
            let size = used(value, basis);
            if style.box_sizing == BoxSizing::ContentBox {
                size + frame
            } else {
                size
            }
        }
        _ => auto,
    };
    if size.is_finite() {
        size.max(frame)
    } else {
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content(width: f32, height: f32) -> Rect {
        Rect {
            x: 10.0,
            y: 20.0,
            width,
            height,
        }
    }

    #[test]
    fn unstyled_parts_center_a_sixteen_pixel_thumb_on_the_track_and_move_it_by_the_value() {
        assert_eq!(natural_height(None, None), 16.0);
        let slider = Slider::of(content(200.0, 30.0), None, None, 0.25);
        let track = Rect {
            y: 27.0,
            ..content(200.0, 16.0)
        };
        assert_eq!(slider.track, track);
        assert_eq!(
            slider.thumb,
            Rect {
                x: 56.0,
                y: 27.0,
                width: 16.0,
                height: 16.0
            }
        );
        assert_eq!(slider.hit(60.0, 30.0), SliderHit::Thumb);
        assert_eq!(slider.hit(20.0, 30.0), SliderHit::Track);
        // The thumb's center under the pointer, as far as it goes.
        assert_eq!(slider.fraction_at(18.0 + 46.0), 0.25);
        assert_eq!(slider.fraction_at(-1e30), 0.0);
        assert_eq!(slider.fraction_at(1e30), 1.0);
        assert_eq!(slider.fraction_at(f32::NAN), 0.0);
    }

    #[test]
    fn a_thumb_that_is_not_displayed_takes_no_room_and_no_hit() {
        let mut thumb = ComputedStyle::initial().clone();
        thumb.display = Display::None;
        assert_eq!(natural_height(None, Some(&thumb)), 0.0);
        let slider = Slider::of(content(200.0, 16.0), None, Some(&thumb), 0.5);
        assert!(!slider.thumb_shown);
        let center = slider.thumb.x + slider.thumb.width / 2.0;
        assert_eq!(slider.hit(center, 28.0), SliderHit::Track);
    }

    #[test]
    fn a_track_narrower_than_its_thumb_leaves_it_no_travel_and_no_number_that_is_not_finite() {
        let slider = Slider::of(content(10.0, 16.0), None, None, f32::NAN);
        assert_eq!(slider.travel, 0.0);
        assert_eq!(slider.thumb.x, 10.0);
        assert_eq!(slider.fraction_at(15.0), 0.0);
    }
}
