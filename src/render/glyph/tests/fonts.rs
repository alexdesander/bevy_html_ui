//! The test fonts and what they hold.

use kurbo::{BezPath, Shape};
use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    bitmap::BitmapData,
    instance::{LocationRef, NormalizedCoord, Size},
    outline::{DrawSettings, OutlinePen},
    raw::TableProvider,
};

use super::fixtures::SBIX_HAND;
use crate::render::glyph::{GlyphData, OutlineBuilder, prepare_outline};

/// The PNG of the sbix test font's hand.
pub(crate) fn hand_png() -> &'static [u8] {
    let font = FontRef::new(font_test_data::NOTO_HANDWRITING_SBIX).unwrap();
    let strike = font.bitmap_strikes().get(0).unwrap();
    match strike.get(GlyphId::new(SBIX_HAND)).unwrap().data {
        BitmapData::Png(bytes) => bytes,
        _ => unreachable!("the hand is a PNG"),
    }
}

/// A glyf font, a CFF font, a CFF2 variable font and a glyf variable font:
/// the name, the font, and the locations to test it at.
pub(crate) fn test_fonts() -> Vec<(&'static str, FontRef<'static>, Vec<Vec<NormalizedCoord>>)> {
    let three_locations = [-1.0, 0.0, 1.0]
        .map(|value| vec![NormalizedCoord::from_f32(value)])
        .to_vec();
    vec![
        (
            "glyf",
            FontRef::new(font_test_data::TINOS_SUBSET).unwrap(),
            vec![vec![]],
        ),
        (
            "cff",
            FontRef::new(font_test_data::NOTO_SANS_JP_CFF).unwrap(),
            vec![vec![]],
        ),
        (
            "cff2 variable",
            FontRef::new(font_test_data::CANTARELL_VF_TRIMMED).unwrap(),
            three_locations.clone(),
        ),
        (
            "glyf variable",
            FontRef::new(font_test_data::VAZIRMATN_VAR).unwrap(),
            three_locations,
        ),
    ]
}

/// Every glyph id of a font.
pub(crate) fn glyph_ids(font: &FontRef) -> impl Iterator<Item = GlyphId> {
    let count = font.maxp().unwrap().num_glyphs();
    (0..u32::from(count)).map(GlyphId::new)
}

/// A drawable glyph of a test font at one of its locations.
pub(crate) struct PreparedGlyph {
    /// The name of the font.
    pub(crate) name: &'static str,
    pub(crate) font: FontRef<'static>,
    pub(crate) glyph: GlyphId,
    pub(crate) coords: Vec<NormalizedCoord>,
    /// The offset of its outline blob.
    pub(crate) offset: u32,
}

/// Prepares every drawable glyph of every test font at every test location.
pub(crate) fn prepared_glyphs(data: &mut GlyphData) -> Vec<PreparedGlyph> {
    let mut builder = OutlineBuilder::new();
    let mut glyphs = Vec::new();
    for (name, font, locations) in test_fonts() {
        for coords in locations {
            for glyph in glyph_ids(&font) {
                let outline = prepare_outline(&font, glyph, &coords, None, 0.0, &mut builder, data);
                if let Some(outline) = outline.unwrap() {
                    glyphs.push(PreparedGlyph {
                        name,
                        font: font.clone(),
                        glyph,
                        coords: coords.clone(),
                        offset: outline.offset,
                    });
                }
            }
        }
    }
    glyphs
}

/// Records an outline in em with its cubic curves intact.
struct PathPen {
    path: BezPath,
    scale: f64,
}

impl OutlinePen for PathPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(self.point(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(self.point(x, y));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.path.quad_to(self.point(cx0, cy0), self.point(x, y));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (control0, control1) = (self.point(cx0, cy0), self.point(cx1, cy1));
        self.path.curve_to(control0, control1, self.point(x, y));
    }
    fn close(&mut self) {
        self.path.close_path();
    }
}

impl PathPen {
    fn point(&self, x: f32, y: f32) -> (f64, f64) {
        (f64::from(x) * self.scale, f64::from(y) * self.scale)
    }
}

/// The outline of a glyph as the font has it, in em, with its cubic curves
/// intact.
pub(crate) fn original_outline(
    font: &FontRef,
    glyph: GlyphId,
    coords: &[NormalizedCoord],
) -> BezPath {
    let units_per_em = font.head().unwrap().units_per_em();
    let mut pen = PathPen {
        path: BezPath::new(),
        scale: 1.0 / f64::from(units_per_em),
    };
    let outline = font.outline_glyphs().get(glyph).unwrap();
    let settings = DrawSettings::unhinted(Size::unscaled(), LocationRef::new(coords));
    outline.draw(settings, &mut pen).unwrap();
    pen.path
}

#[test]
fn the_test_fonts_cover_glyf_cff_cff2_and_variations() {
    let fonts = test_fonts();
    assert!(fonts[0].1.glyf().is_ok());
    assert!(fonts[1].1.cff().is_ok());
    assert!(fonts[2].1.cff2().is_ok());
    assert!(fonts[3].1.glyf().is_ok());
    for variable in &fonts[2..] {
        assert!(!variable.1.axes().is_empty());
    }
    for (_, font, _) in &fonts {
        assert!(glyph_ids(font).any(|glyph| original_outline(font, glyph, &[]).area() != 0.0));
    }
}
