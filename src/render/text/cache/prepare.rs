//! Decides what draws a glyph and prepares it.
//!
//! 1. The first source that has the glyph wins: its COLR layers, then its
//!    color bitmap, then its outline.
//! 2. A color bitmap that cannot be used falls through to the outline. A COLR
//!    glyph or an outline that cannot be prepared draws the tofu box.
//! 3. A glyph without ink (an empty outline, no outline table, no layers)
//!    draws nothing. But glyph 0, and a glyph whose bitmap could not be used,
//!    draw the tofu box.

use std::error::Error;

use skrifa::{
    FontRef, GlyphId,
    instance::NormalizedCoord,
    outline::{GlyphStyles, HintingInstance},
};

use super::{CachedGlyph, FontHinting, GlyphCache, GlyphKey, warning::Warning};
use crate::render::glyph::{
    GlyphError, SYNTHETIC_BOLD, glyph_styles, hinting_instance, prepare_bitmap, prepare_color,
    prepare_outline, uses_own_hints,
};

/// A glyph that was prepared.
pub(super) struct Prepared {
    /// What draws it, or `None` if it has no ink.
    pub(super) glyph: Option<CachedGlyph>,
    /// Whether it is an outline that was made bold.
    pub(super) emboldened: bool,
}

impl Prepared {
    /// A glyph that is not made bold.
    fn plain(glyph: Option<CachedGlyph>) -> Self {
        Self {
            glyph,
            emboldened: false,
        }
    }
}

impl GlyphCache {
    /// Prepares what draws a glyph.
    ///
    /// Color layers, bitmaps and the tofu box are never made bold or hinted.
    /// An outline that cannot be hinted is drawn unhinted.
    pub(super) fn prepare(&mut self, key: GlyphKey) -> Prepared {
        #[cfg(test)]
        {
            self.stats.prepared += 1;
        }
        let tofu = Prepared::plain(Some(CachedGlyph::Outline(self.data.tofu())));
        let mut bitmap_failed = false;
        match self.first_source(key, &mut bitmap_failed) {
            Ok(Prepared { glyph: None, .. }) if key.glyph == 0 || bitmap_failed => tofu,
            Ok(prepared) => prepared,
            Err(reason) => {
                self.warn_once(key.font, Warning::Box, key.glyph, &reason);
                tofu
            }
        }
    }

    /// What the first source that has the glyph gives.
    ///
    /// Sets `bitmap_failed` if there is a bitmap that could not be used.
    ///
    /// # Errors
    /// If the glyph must draw the tofu box.
    fn first_source(
        &mut self,
        key: GlyphKey,
        bitmap_failed: &mut bool,
    ) -> Result<Prepared, Box<dyn Error>> {
        // A handle of its own, so that warnings can be noted meanwhile.
        let font_data = self.fonts[key.font as usize].font.clone();
        let font = FontRef::from_index(font_data.data.data(), font_data.index)?;
        self.scratch_coords.clear();
        self.scratch_coords.extend(
            self.coord_values[key.coords as usize]
                .iter()
                .map(|&bits| NormalizedCoord::from_bits(bits)),
        );

        if let Some(color) = self.prepare_layers(key, &font)? {
            return Ok(color);
        }
        let glyph = GlyphId::new(key.glyph);
        match prepare_bitmap(&font, glyph, &mut self.atlas, &mut self.data) {
            Ok(Some(offset)) => return Ok(Prepared::plain(Some(CachedGlyph::Bitmap(offset)))),
            Ok(None) => {}
            Err(error) => {
                *bitmap_failed = true;
                self.warn_bitmap(key.font, key.glyph, &error);
            }
        }
        Ok(self.prepare_outline(key, &font)?)
    }

    /// Prepares the layers of a color glyph. `None` if the glyph is none.
    fn prepare_layers(
        &mut self,
        key: GlyphKey,
        font: &FontRef,
    ) -> Result<Option<Prepared>, GlyphError> {
        let start = self.layers.len();
        let clips = self
            .clip_outlines
            .entry((key.font, key.coords))
            .or_default();
        let color = prepare_color(
            font,
            GlyphId::new(key.glyph),
            &self.scratch_coords,
            clips,
            &mut self.builder,
            &mut self.data,
            &mut self.layers,
        )?;
        let Some(color) = color else {
            return Ok(None);
        };
        if let Some(reason) = color.approximation {
            self.warn_once(key.font, Warning::Approximate, key.glyph, &reason);
        }
        let count = (self.layers.len() - start) as u32;
        let layers = CachedGlyph::Layers {
            start: start as u32,
            count,
        };
        Ok(Some(Prepared::plain((count > 0).then_some(layers))))
    }

    /// Prepares the outline of a glyph, hinted if `key` says so and it is
    /// possible.
    fn prepare_outline(&mut self, key: GlyphKey, font: &FontRef) -> Result<Prepared, GlyphError> {
        if key.ppem != 0 {
            self.create_instance(key, font);
        }
        let hinting = self
            .instances
            .get(&(key.font, key.coords, key.ppem))
            .and_then(Option::as_ref);
        let embolden = if key.bold { SYNTHETIC_BOLD } else { 0.0 };
        let mut prepare = |hinting: Option<&HintingInstance>| {
            prepare_outline(
                font,
                GlyphId::new(key.glyph),
                &self.scratch_coords,
                hinting,
                embolden,
                &mut self.builder,
                &mut self.data,
            )
        };
        let mut outline = prepare(hinting);
        if hinting.is_some()
            && let Err(reason) = outline
        {
            outline = prepare(None);
            // A glyph that cannot be drawn at all only draws the box.
            if outline.is_ok() {
                self.warn_once(key.font, Warning::Hinting, key.glyph, &reason);
            }
        }
        match outline {
            Ok(Some(outline)) => Ok(Prepared {
                glyph: Some(CachedGlyph::Outline(outline.offset)),
                emboldened: outline.emboldened,
            }),
            Ok(None) | Err(GlyphError::NoOutlines) => Ok(Prepared::plain(None)),
            Err(error) => Err(error),
        }
    }

    /// Creates the hinting instance for `key` the first time, by the hints
    /// that suit the font.
    ///
    /// Failing to create it is logged for the glyph of `key`. A font without
    /// outlines has no instance, which is no fault of its hinting.
    fn create_instance(&mut self, key: GlyphKey, font: &FontRef) {
        let instance_key = (key.font, key.coords, key.ppem);
        if self.instances.contains_key(&instance_key) {
            return;
        }
        let cached = &mut self.fonts[key.font as usize];
        let hinting = cached.hinting.get_or_insert_with(|| {
            let hinting = FontHinting::of(font);
            #[cfg(test)]
            {
                self.stats.styles += u64::from(hinting.styles().is_some());
            }
            hinting
        });
        #[cfg(test)]
        {
            self.stats.instances += 1;
        }
        let styles = hinting.styles();
        let instance = match hinting_instance(font, key.ppem, &self.scratch_coords, styles) {
            Ok(instance) => Some(instance),
            Err(GlyphError::NoOutlines) => None,
            Err(reason) => {
                self.warn_once(key.font, Warning::Hinting, key.glyph, &reason);
                None
            }
        };
        self.instances.insert(instance_key, instance);
    }
}

impl FontHinting {
    /// What suits a font. For a font without outlines it makes no difference.
    fn of(font: &FontRef) -> Self {
        if uses_own_hints(font) {
            return Self::Own;
        }
        glyph_styles(font).map_or(Self::Own, Self::Auto)
    }

    /// The styles to hint with, or `None` for the font's own hints.
    fn styles(&self) -> Option<&GlyphStyles> {
        match self {
            Self::Own => None,
            Self::Auto(styles) => Some(styles),
        }
    }
}
