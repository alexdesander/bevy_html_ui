//! The glyph cache, which prepares every glyph once.
//!
//! | File | What it does |
//! | --- | --- |
//! | `prepare` | decides what draws a glyph: color layers, a bitmap or an outline |
//! | `warning` | logs each kind of fault once per font |
//! | `word_map` | the hash map for keys of small integers |

mod prepare;
#[cfg(test)]
mod tests;
mod warning;
mod word_map;

use std::collections::HashMap;

use bevy_ecs::prelude::*;
use parley::FontData;
use skrifa::{
    instance::NormalizedCoord,
    outline::{GlyphStyles, HintingInstance},
};

use crate::render::glyph::{Atlas, ColorLayer, GlyphData, OutlineBuilder};
use warning::WarnedKinds;
use word_map::WordMap;

/// What identifies a prepared glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct GlyphKey {
    /// From [`GlyphCache::font`].
    font: u32,
    glyph: u32,
    /// From [`GlyphCache::coords`].
    coords: u32,
    /// Whether synthetic bold was asked for.
    bold: bool,
    /// The pixels per em at which the outline is hinted, or 0 for unhinted.
    ppem: u8,
}

/// What draws a glyph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CachedGlyph {
    /// The offset of an outline blob.
    Outline(u32),
    /// The layers of a color glyph, which [`GlyphCache::layers`] gives.
    Layers { start: u32, count: u32 },
    /// The offset of a bitmap blob.
    Bitmap(u32),
}

/// A font that the cache has seen.
struct CachedFont {
    /// Keeps the data alive, so that the id of its blob is never reused.
    font: FontData,
    /// The kinds of warnings that were logged for it.
    warned: WarnedKinds,
    /// How it is hinted, once that is known.
    hinting: Option<FontHinting>,
}

/// How the outlines of a font are hinted.
enum FontHinting {
    /// By its own hints.
    Own,
    /// By the autohinter, with these styles.
    Auto(GlyphStyles),
}

/// A glyph and what draws it. `None` draws nothing.
type RecentGlyph = (GlyphKey, Option<CachedGlyph>);

/// Every glyph prepared so far, with the [`GlyphData`] and [`Atlas`] that they
/// were prepared into, which the renderer uploads.
///
/// All of it only grows, so an offset handed out stays valid.
#[derive(Resource, Default)]
pub(crate) struct GlyphCache {
    data: GlyphData,
    atlas: Atlas,
    /// The layers of every color glyph.
    layers: Vec<ColorLayer>,

    fonts: Vec<CachedFont>,
    /// The index in `fonts` by blob id and index in the font collection.
    font_ids: WordMap<(u64, u32), u32>,
    /// Sets of normalized variation coordinates, as their bits.
    coord_values: Vec<Box<[i16]>>,
    /// The index in `coord_values` of each set.
    coord_ids: WordMap<Box<[i16]>, u32>,

    /// What draws each glyph. `None` draws nothing.
    glyphs: WordMap<GlyphKey, Option<CachedGlyph>>,
    /// The glyphs asked for last, which saves most lookups in `glyphs`.
    ///
    /// A glyph has one place for its plain and one for its bold form, side by
    /// side, so that they do not evict each other. It is an array of arrays
    /// because `Default` ends at 32 elements.
    recent: [[Option<RecentGlyph>; 32]; 8],

    /// Hinting instances by font, coordinates and pixels per em. `None` is one
    /// that cannot be created.
    instances: WordMap<(u32, u32, u8), Option<HintingInstance>>,
    /// The outlines of the layers of color glyphs by glyph id, for each font
    /// and coordinates.
    clip_outlines: WordMap<(u32, u32), HashMap<u32, Option<u32>>>,
    /// Whether it was logged that the atlas is full.
    warned_atlas_full: bool,

    // Scratch space.
    builder: OutlineBuilder,
    scratch_bits: Vec<i16>,
    scratch_coords: Vec<NormalizedCoord>,

    #[cfg(test)]
    pub(crate) stats: CacheStats,
}

/// How much work the cache did.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct CacheStats {
    /// The number of prepared glyphs.
    pub(crate) prepared: u64,
    /// The number of hinting instances created.
    pub(crate) instances: u64,
    /// For how many fonts the styles of the autohinter were made.
    pub(crate) styles: u64,
    /// How often each kind of warning was logged.
    pub(crate) warnings: [u64; 4],
}

impl GlyphCache {
    /// The glyph blobs that the text shader reads.
    pub(crate) fn data(&self) -> &GlyphData {
        &self.data
    }

    /// The atlas of bitmap glyphs, whose uploads the renderer drains.
    pub(crate) fn atlas_mut(&mut self) -> &mut Atlas {
        &mut self.atlas
    }

    /// The layers of a color glyph, from [`CachedGlyph::Layers`].
    pub(crate) fn layers(&self, start: u32, count: u32) -> &[ColorLayer] {
        &self.layers[start as usize..(start + count) as usize]
    }

    /// The index of `font`, which [`glyph`](Self::glyph) takes.
    pub(crate) fn font(&mut self, font: &FontData) -> u32 {
        let key = (font.data.id(), font.index);
        *self.font_ids.entry(key).or_insert_with(|| {
            self.fonts.push(CachedFont {
                font: font.clone(),
                warned: WarnedKinds::default(),
                hinting: None,
            });
            (self.fonts.len() - 1) as u32
        })
    }

    /// The index of a set of normalized variation coordinates, given as their
    /// bits, which [`glyph`](Self::glyph) takes.
    pub(crate) fn coords(&mut self, coords: impl IntoIterator<Item = i16>) -> u32 {
        self.scratch_bits.clear();
        self.scratch_bits.extend(coords);
        if let Some(&id) = self.coord_ids.get(self.scratch_bits.as_slice()) {
            return id;
        }
        let id = self.coord_values.len() as u32;
        let bits: Box<[i16]> = self.scratch_bits.as_slice().into();
        self.coord_values.push(bits.clone());
        self.coord_ids.insert(bits, id);
        id
    }

    /// What draws `glyph` of `font` at `coords`, or `None` if it draws
    /// nothing. The glyph is prepared the first time.
    ///
    /// An outline is made bold if `embolden`, and hinted at `ppem` pixels per
    /// em unless that is 0. Color layers and bitmaps are the same in every
    /// case, and are prepared once.
    #[inline]
    pub(crate) fn glyph(
        &mut self,
        font: u32,
        coords: u32,
        glyph: u32,
        embolden: bool,
        ppem: u8,
    ) -> Option<CachedGlyph> {
        let key = GlyphKey {
            font,
            glyph,
            coords,
            bold: embolden,
            ppem,
        };
        let recent = self.recent.as_flattened();
        let slot = (glyph as usize % (recent.len() / 2)) * 2 + usize::from(embolden);
        if let Some((known, cached)) = recent[slot]
            && known == key
        {
            return cached;
        }
        let cached = self.lookup(key);
        self.recent.as_flattened_mut()[slot] = Some((key, cached));
        cached
    }

    /// What draws a glyph, from `glyphs` or prepared.
    ///
    /// Only the outline of a glyph depends on `bold` and `ppem`. Everything
    /// else is stored as the plain, unhinted glyph, and found there for every
    /// request.
    fn lookup(&mut self, key: GlyphKey) -> Option<CachedGlyph> {
        let tofu = self.data.tofu();
        let is_outline = |cached: Option<CachedGlyph>| matches!(cached, Some(CachedGlyph::Outline(offset)) if offset != tofu);

        let plain = GlyphKey { bold: false, ..key };
        if let Some(&cached) = self.glyphs.get(&plain)
            && !(key.bold && is_outline(cached))
        {
            return cached;
        }
        if key.bold
            && let Some(&cached) = self.glyphs.get(&key)
        {
            return cached;
        }
        let unhinted = GlyphKey { ppem: 0, ..plain };
        if key.ppem != 0
            && let Some(&cached) = self.glyphs.get(&unhinted)
            && !is_outline(cached)
        {
            return cached;
        }

        let prepared = self.prepare(key);
        let mut cached = prepared.glyph;
        let plain = if is_outline(cached) { plain } else { unhinted };
        if !prepared.emboldened {
            // This is the plain glyph, which may be there already.
            cached = *self.glyphs.entry(plain).or_insert(cached);
        }
        if key.bold {
            let bold = GlyphKey {
                bold: true,
                ..plain
            };
            self.glyphs.insert(bold, cached);
        }
        cached
    }
}
