//! Encodes the items of a display list, except for text and groups.

use super::{
    Encoded, QuadInstance,
    batch::image_of,
    color::encoded_color,
    data::{push_border, push_gradient, push_shadow, push_slice, push_tiling},
    edges::{edges, grown},
    records::Shape,
    tables::transform_at,
};
use crate::{
    Document, ImageId, Rect,
    paint::{DisplayList, Item, Paint, TextRuns},
    render::text::GlyphCache,
};

/// Encodes items one after the other.
pub(super) struct Encoder<'a> {
    /// The output. Its clips have to be there before the items are encoded.
    pub(super) encoded: Encoded,
    pub(super) document: &'a Document,
    /// The display list of `document`.
    pub(super) list: &'a DisplayList,
    pub(super) glyphs: &'a mut GlyphCache,
    pub(super) hinting: bool,
    pub(super) images: &'a dyn Fn(ImageId) -> Option<ImageId>,
    /// The sorted text runs of inline roots, by the index of the box. Several
    /// items can show the text of one root, and sorting it once is enough.
    pub(super) roots: Vec<Option<TextRuns<'a>>>,
}

impl<'a> Encoder<'a> {
    /// An encoder that has encoded nothing. The parameters are those of
    /// [`encode`](super::encode).
    pub(super) fn new(
        document: &'a Document,
        glyphs: &'a mut GlyphCache,
        hinting: bool,
        images: &'a dyn Fn(ImageId) -> Option<ImageId>,
    ) -> Self {
        let list = document.display_list();
        Self {
            encoded: Encoded {
                size: list.size,
                revision: list.revision,
                ..Encoded::default()
            },
            document,
            list,
            glyphs,
            hinting,
            images,
            roots: Vec::new(),
        }
    }

    /// Adds what `item` draws. The start and the end of a group draw nothing
    /// themselves.
    pub(super) fn item(&mut self, item: &Item) {
        match item {
            Item::Fill {
                rect,
                radii,
                color,
                clip,
                transform,
                ..
            } => {
                let shape = Shape::new(*rect, radii);
                let quad = QuadInstance::fill(shape, encoded_color(*color), *clip, *transform);
                self.encoded.push_quad(quad);
            }
            Item::Border {
                rect,
                radii,
                widths,
                colors,
                clip,
                transform,
                ..
            } => {
                let shape = Shape::new(*rect, radii);
                let mut quad = QuadInstance::fill(shape, [1.0; 4], *clip, *transform);
                let colors = colors.map(encoded_color);
                quad.data = push_border(&mut self.encoded.data, *widths, colors);
                quad.flags = QuadInstance::BORDER;
                self.encoded.push_quad(quad);
            }
            Item::Image { .. } => self.image(item),
            Item::Shadow { .. } => self.shadow(item),
            Item::Text { .. } => self.text(item),
            Item::BeginGroup { .. } | Item::EndGroup => {}
        }
    }

    /// Adds the quad of the tiles of a color, a gradient or an image. An image
    /// without a texture adds nothing.
    fn image(&mut self, item: &Item) {
        let Item::Image {
            rect,
            radii,
            paint,
            tiling,
            source,
            clip,
            transform,
            ..
        } = item
        else {
            return;
        };
        let image = image_of(item, self.images);
        if matches!(paint, Paint::Image { .. }) && image.is_none() {
            return;
        }
        let data = &mut self.encoded.data;
        let shape = Shape::new(*rect, radii);
        let mut quad = QuadInstance::fill(shape, [1.0; 4], *clip, *transform);
        quad.flags = QuadInstance::TILED;
        quad.data = push_tiling(data, tiling);
        match paint {
            Paint::Color(color) => quad.color = encoded_color(*color),
            Paint::Gradient(gradient) => quad.flags |= push_gradient(data, gradient),
            Paint::Image { pixelated, .. } => {
                quad.flags |= QuadInstance::FILE;
                if *pixelated {
                    quad.flags |= QuadInstance::PIXELATED;
                }
                if let Some(part) = source {
                    push_slice(data, *part);
                    quad.flags |= QuadInstance::SLICED;
                }
            }
        }
        self.encoded.push_image_quad(quad, image);
    }

    /// Adds the quad of a shadow. An outer shadow with sharp edges that does
    /// not touch its box is a plain fill, which is cheaper to draw.
    fn shadow(&mut self, item: &Item) {
        let Item::Shadow {
            rect,
            radii,
            shape: caster,
            blur,
            color,
            inset,
            clip,
            transform,
            ..
        } = item
        else {
            return;
        };
        let shape = Shape::new(caster.rect, &caster.radii);
        let mut quad = QuadInstance::fill(shape, encoded_color(*color), *clip, *transform);
        if *inset || *blur > 0.0 || overlap(caster.rect, *rect) {
            let transform = transform_at(self.list, *transform);
            let factors = transform.map_or([1.0; 2], |transform| transform.blur_factors());
            let blur = factors.map(|factor| blur * factor);
            let cut = Shape::new(*rect, radii);
            quad.data = push_shadow(&mut self.encoded.data, quad.rect, cut, blur);
            quad.flags = QuadInstance::SHADOW;
            if *inset {
                quad.flags |= QuadInstance::INSET;
                quad.rect = edges(*rect);
            } else {
                // The blur ends 3 standard deviations from the shape, and one
                // of them is half of the blur radius.
                quad.rect = grown(quad.rect, blur.map(|blur| blur * 1.5));
            }
        }
        self.encoded.push_quad(quad);
    }
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}
