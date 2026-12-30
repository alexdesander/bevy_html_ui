//! The keyframes of an animation, by property.

use super::{timing::decimal, value::unresolved_value};
use crate::{
    css::{DeclarationBlock, Declared, KeyframesRule, PropertyId, PropertyValue, motion::Easing},
    style::ComputedStyle,
};

/// The keyframes of one property, in the order of their offsets. Each offset
/// comes once, and the first is 0 and the last is 1.
#[derive(Clone, Debug)]
pub(super) struct Track<T> {
    pub(super) property: PropertyId,
    frames: Vec<Frame<T>>,
}

#[derive(Clone, Debug)]
pub(super) struct Frame<T> {
    /// From 0 to 1.
    offset: f64,
    /// The easing function from here to the next keyframe.
    easing: Easing,
    /// If it is none, the value under the animation.
    pub(super) value: Option<T>,
}

/// The two keyframes around a progress.
pub(super) struct Interval<'t, T> {
    pub(super) from: &'t Frame<T>,
    pub(super) to: &'t Frame<T>,
    /// The progress between them, with the easing function applied. It can be
    /// below 0 or above 1.
    pub(super) eased: f64,
}

impl<T> Track<T> {
    /// The keyframes around `progress`. `before` is the before flag of the
    /// easing function.
    pub(super) fn interval(&self, progress: f64, before: bool) -> Interval<'_, T> {
        let frames = &self.frames;
        let last_start = frames.len().saturating_sub(2);
        let start = frames
            .partition_point(|frame| frame.offset <= progress)
            .saturating_sub(1)
            .min(last_start);
        let from = &frames[start];
        let to = &frames[(start + 1).min(frames.len() - 1)];
        let length = to.offset - from.offset;
        let local = if length > 0.0 {
            (progress - from.offset) / length
        } else {
            1.0
        };
        Interval {
            from,
            to,
            eased: from.easing.at(local, before),
        }
    }

    /// Sets the value at `offset`, which is not before the last keyframe. It
    /// replaces a value that is already there.
    fn set(&mut self, offset: f64, easing: &Easing, value: T) {
        let frame = Frame {
            offset,
            easing: easing.clone(),
            value: Some(value),
        };
        match self.frames.last_mut() {
            Some(last) if last.offset == offset => *last = frame,
            _ => self.frames.push(frame),
        }
    }

    /// Adds keyframes with the value under the animation at 0 and at 1 if
    /// there are none.
    fn complete(&mut self, easing: &Easing) {
        let underlying = |offset: f64| Frame {
            offset,
            easing: easing.clone(),
            value: None,
        };
        if self.frames.first().is_none_or(|frame| frame.offset != 0.0) {
            self.frames.insert(0, underlying(0.0));
        }
        if self.frames.last().is_none_or(|frame| frame.offset != 1.0) {
            self.frames.push(underlying(1.0));
        }
    }
}

/// The keyframes of a `@keyframes` rule, computed on one element.
#[derive(Clone, Default, Debug)]
pub(super) struct Tracks {
    /// The track of `color` comes first, because `currentcolor` in the others
    /// follows it.
    pub(super) longhands: Vec<Track<PropertyValue>>,
    /// The tracks of custom properties, whose values stay unparsed.
    pub(super) custom: Vec<Track<Declared>>,
}

impl Tracks {
    /// The tracks of `rule` for an animation with the easing function
    /// `easing`. A keyframe can inherit the function `inherited_easing` of
    /// the element's parent instead.
    ///
    /// `style_of` computes the style that the declarations of a keyframe give
    /// the element.
    pub(super) fn new(
        rule: &KeyframesRule,
        easing: &Easing,
        inherited_easing: &Easing,
        mut style_of: impl FnMut(&DeclarationBlock) -> ComputedStyle,
    ) -> Tracks {
        let mut entries: Vec<(f64, usize)> = Vec::new();
        for (index, frame) in rule.frames.iter().enumerate() {
            entries.extend(frame.offsets.iter().map(|&offset| (decimal(offset), index)));
        }
        // The sort is stable, so of two keyframes with one offset the later
        // one wins.
        entries.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut styles: Vec<Option<ComputedStyle>> = vec![None; rule.frames.len()];
        let mut tracks = Tracks::default();
        for (offset, index) in entries {
            let frame = &rule.frames[index];
            let frame_easing = match &frame.easing {
                _ if frame.inherits_easing => inherited_easing,
                Some(easing) => easing,
                None => easing,
            };
            for declaration in &frame.declarations.declarations {
                let property = &declaration.property;
                if let PropertyId::Custom(_) = property {
                    let track = track_of(&mut tracks.custom, property);
                    track.set(offset, frame_easing, declaration.value.clone());
                } else {
                    let style = styles[index].get_or_insert_with(|| style_of(&frame.declarations));
                    let track = track_of(&mut tracks.longhands, property);
                    track.set(offset, frame_easing, unresolved_value(style, property));
                }
            }
        }
        for track in &mut tracks.longhands {
            track.complete(easing);
        }
        for track in &mut tracks.custom {
            track.complete(easing);
        }
        let longhands = &mut tracks.longhands;
        longhands.sort_by_key(|track| track.property != PropertyId::Color);
        tracks
    }
}

/// The track of `property` in `tracks`, which is added if there is none.
fn track_of<'t, T>(tracks: &'t mut Vec<Track<T>>, property: &PropertyId) -> &'t mut Track<T> {
    let found = tracks.iter().position(|track| track.property == *property);
    let index = found.unwrap_or_else(|| {
        tracks.push(Track {
            property: property.clone(),
            frames: Vec::new(),
        });
        tracks.len() - 1
    });
    &mut tracks[index]
}
