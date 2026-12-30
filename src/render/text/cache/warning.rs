//! Warnings about faults of fonts, each kind once per font.

use std::fmt::Display;

use parley::FontData;
use skrifa::{FontRef, MetadataProvider, string::StringId};
use tracing::warn;

use super::GlyphCache;
use crate::render::glyph::GlyphError;

/// A fault of a glyph, which is reported once per font.
#[derive(Clone, Copy, Debug)]
pub(super) enum Warning {
    /// The glyph cannot be prepared and draws the tofu box.
    Box,
    /// A color glyph is drawn approximately.
    Approximate,
    /// A color bitmap cannot be used, so the glyph is drawn by its outline.
    Bitmap,
    /// The glyph cannot be hinted, so its unhinted outline is drawn.
    Hinting,
}

/// A set of [`Warning`]s, one bit each.
#[derive(Default)]
pub(super) struct WarnedKinds(u8);

impl WarnedKinds {
    /// Adds a kind and returns whether it is new.
    fn insert(&mut self, kind: Warning) -> bool {
        let bit = 1 << kind as u8;
        let is_new = self.0 & bit == 0;
        self.0 |= bit;
        is_new
    }
}

impl GlyphCache {
    /// Logs `kind` for `glyph` of `font` with `reason`, unless it was logged
    /// for the font before.
    pub(super) fn warn_once(&mut self, font: u32, kind: Warning, glyph: u32, reason: &dyn Display) {
        let cached = &mut self.fonts[font as usize];
        if !cached.warned.insert(kind) {
            return;
        }
        #[cfg(test)]
        {
            self.stats.warnings[kind as usize] += 1;
        }
        let family = family_name(&cached.font);
        match kind {
            Warning::Box => warn!("glyph {glyph} of font {family:?} draws as a box: {reason}"),
            Warning::Approximate => {
                warn!("glyph {glyph} of font {family:?} is drawn approximately: {reason}")
            }
            Warning::Bitmap => warn!(
                "glyph {glyph} of font {family:?} is drawn without its color bitmap: {reason}"
            ),
            Warning::Hinting => {
                warn!("glyph {glyph} of font {family:?} is drawn unhinted: {reason}")
            }
        }
    }

    /// Logs that the color bitmap of a glyph cannot be used.
    ///
    /// A full atlas is no fault of the font, so that is logged once overall.
    pub(super) fn warn_bitmap(&mut self, font: u32, glyph: u32, error: &GlyphError) {
        if !matches!(error, GlyphError::AtlasFull) {
            self.warn_once(font, Warning::Bitmap, glyph, error);
        } else if !self.warned_atlas_full {
            self.warned_atlas_full = true;
            warn!("the atlas is full: further color bitmaps are drawn by their outlines");
        }
    }
}

/// The family name that a font gives itself, for messages.
fn family_name(font: &FontData) -> String {
    FontRef::from_index(font.data.data(), font.index)
        .ok()
        .and_then(|font| {
            font.localized_strings(StringId::FAMILY_NAME)
                .english_or_first()
                .map(|name| name.to_string())
        })
        .unwrap_or_else(|| "without a name".into())
}
