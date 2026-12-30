//! Paints images: those of backgrounds, of borders and of replaced elements.

use super::{Builder, Target};
use crate::{
    Owner, Rect,
    css::values::{BoxArea, Image, ImageRendering, RepeatStyle},
    image::UsedImage,
    layout::BoxId,
    paint::{
        Item, Paint, Radii,
        background::Placed,
        border_image::{self, Source, SourceKind},
        geometry::{ALL_SIDES, inset, intersection, snap},
        gradient,
        painted_box::{PaintedBox, PaintedKind, border_widths},
    },
    style::ComputedStyle,
};

impl Builder<'_> {
    /// Paints the image of the replaced element of the box `id`, if it is
    /// loaded.
    pub(super) fn replaced(&mut self, id: BoxId) {
        let Some((node, rect, style)) = self.scene.visible_box(id) else {
            return;
        };
        let Some(image) = self.images.shown(node.node(), style) else {
            return;
        };
        let painted = self.painted_box(id, style, rect);
        let placed = image
            .state
            .size()
            .and_then(|size| painted.place_content(style, size));
        let Some(placed) = placed else {
            return;
        };
        let target = Target {
            node,
            clip: self.scene.parts.box_clip(id),
        };
        let item = self.placed_image(target, file(image, style), placed);
        self.push(item);
    }

    /// Paints the background of `style`, which is that of `node`, over the
    /// whole canvas. Its images are placed as those of the root element, but
    /// the transform of the root element does not move them.
    pub(super) fn canvas(&mut self, node: Owner, style: &ComputedStyle) {
        let (width, height) = self.list.size;
        let canvas = Rect {
            x: 0.0,
            y: 0.0,
            width: width as f32,
            height: height as f32,
        };
        let root = self.scene.boxes.root();
        let root_box = root.map(|root| self.scene.boxes.get(root));
        let root_style = root.and_then(|root| self.scene.style(root));
        let painted = PaintedBox {
            kind: PaintedKind::Canvas,
            whole: canvas,
            rect: canvas,
            bounds: canvas,
            radii: Radii::default(),
            edges: ALL_SIDES,
            origin: root_box.and_then(|root| root.rect).unwrap_or(canvas),
            borders: root_style.map_or([0.0; 4], |style| border_widths(style, self.scale)),
            paddings: root_box.map_or([0.0; 4], |root| self.to_pixels(root.layout.padding)),
            has_border_image: false,
            scale: self.scale,
        };
        self.background(Target { node, clip: None }, style, &painted);
    }

    /// Paints the color and the images of the background of `style`.
    pub(super) fn background(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        painted: &PaintedBox,
    ) {
        if is_plain(style) {
            self.fill(
                target,
                painted.bounds,
                painted.radii,
                style.background_color,
            );
            return;
        }
        // The first layer is on top. A layer that hides everything below it
        // ends the search, as the color would show through at the edges of
        // round corners.
        let count = style.rare.background_image.len();
        let mut images = std::mem::take(&mut self.layers);
        let mut hides_color = false;
        for index in 0..count {
            let Some((paint, placed)) = self.layer_image(style, painted, index) else {
                continue;
            };
            hides_color = paint.is_opaque() && covers_lower_layers(style, index);
            images.push(self.placed_image(target, paint, placed));
            if hides_color {
                break;
            }
        }
        if !hides_color {
            let shape = painted.clipped_to(*style.rare.background_clip.layer(count - 1));
            self.fill(target, shape.rect, shape.radii, style.background_color);
        }
        for image in images.drain(..).rev() {
            self.push(image);
        }
        self.layers = images;
    }

    /// The image of the background layer `index` of `style` and where it goes.
    /// `None` if the layer shows nothing.
    fn layer_image(
        &mut self,
        style: &ComputedStyle,
        painted: &PaintedBox,
        index: usize,
    ) -> Option<(Paint, Placed)> {
        match style.rare.background_image.layer(index) {
            Image::None => None,
            Image::Gradient(gradient) => {
                let placed = painted.place_background(style, index, None)?;
                let paint = gradient::resolve(gradient, placed.size, style.color, self.scale);
                if paint.is_none() {
                    // The work to resolve its stops counts all the same.
                    self.add_weight(gradient.stops.len());
                }
                Some((paint?, placed))
            }
            Image::Url { source, .. } => {
                let image = self.images.get(source)?;
                let size = image.state.size()?;
                let placed = painted.place_background(style, index, Some(size))?;
                Some((file(image, style), placed))
            }
        }
    }

    fn placed_image(&self, target: Target, paint: Paint, placed: Placed) -> Item {
        Item::Image {
            node: target.node,
            rect: placed.rect,
            radii: placed.radii,
            paint,
            tiling: placed.tiling,
            source: None,
            clip: target.clip,
            transform: self.space,
        }
    }

    /// Whether a border image paints instead of the border of `style`. If it is
    /// a file, it does so once the file is loaded.
    pub(super) fn has_border_image(&self, style: &ComputedStyle) -> bool {
        match &style.rare.border_image_source {
            Image::None => false,
            Image::Gradient(_) => true,
            Image::Url { source, .. } => self
                .images
                .get(source)
                .is_some_and(|image| image.state.size().is_some()),
        }
    }

    /// Paints the border image of `style` around `painted`.
    pub(super) fn border_image(
        &mut self,
        target: Target,
        style: &ComputedStyle,
        painted: &PaintedBox,
    ) {
        let borders = painted.borders;
        let area = border_image::covered_area(style, painted.whole, borders, self.scale);
        if area.width <= 0.0 || area.height <= 0.0 {
            return;
        }
        let Some((paint, source)) = self.border_image_source(style, area) else {
            return;
        };
        // On a line, only a part of the area shows.
        let shown = if painted.whole == painted.rect {
            area
        } else {
            let outsets = border_image::outsets(style, borders, self.scale);
            let outward = painted.own_sides(outsets).map(|outset| -outset);
            snap(inset(painted.bounds, outward), 1.0)
        };
        for piece in border_image::pieces(style, &source, area, borders, self.scale) {
            let rect = intersection(piece.rect, shown);
            if rect.width <= 0.0 || rect.height <= 0.0 {
                continue;
            }
            let paint = match &paint {
                Paint::Gradient(gradient) => {
                    border_image::gradient_part(gradient, piece.source, piece.tiling.tile)
                }
                paint => Some(paint.clone()),
            };
            let Some(paint) = paint else {
                continue;
            };
            self.push(Item::Image {
                node: target.node,
                rect,
                radii: Radii::default(),
                paint,
                tiling: piece.tiling,
                source: (source.kind == SourceKind::File).then_some(piece.source),
                clip: target.clip,
                transform: self.space,
            });
        }
    }

    /// The image of the border image of `style`, which covers `area`.
    fn border_image_source(
        &mut self,
        style: &ComputedStyle,
        area: Rect,
    ) -> Option<(Paint, Source)> {
        match &style.rare.border_image_source {
            Image::None => None,
            Image::Gradient(gradient) => {
                // The stops count even if none of the nine areas paints.
                self.add_weight(gradient.stops.len());
                let size = (area.width, area.height);
                let paint = gradient::resolve(gradient, size, style.color, self.scale)?;
                let source = Source {
                    kind: SourceKind::Gradient,
                    size: [area.width, area.height],
                };
                Some((paint, source))
            }
            Image::Url { source, .. } => {
                let image = self.images.get(source)?;
                let (width, height) = image.state.size()?;
                let source = Source {
                    kind: SourceKind::File,
                    size: [width as f32, height as f32],
                };
                Some((file(image, style), source))
            }
        }
    }
}

/// The file of `image`, as an element of `style` paints it.
fn file(image: &UsedImage, style: &ComputedStyle) -> Paint {
    Paint::Image {
        id: image.id,
        pixelated: style.image_rendering != ImageRendering::Auto,
    }
}

/// Whether the background of `style` is only a color that fills the border box.
pub(super) fn is_plain(style: &ComputedStyle) -> bool {
    matches!(style.rare.background_image[..], [Image::None])
        && style.rare.background_clip[..] == [BoxArea::BorderBox]
}

/// Whether the tiles of the background layer `index` cover all that the layers
/// below it and the color paint.
fn covers_lower_layers(style: &ComputedStyle, index: usize) -> bool {
    let repeat = *style.rare.background_repeat.layer(index);
    let has_no_gaps = |repeat| matches!(repeat, RepeatStyle::Repeat | RepeatStyle::Round);
    let reach = |index: usize| match style.rare.background_clip.layer(index) {
        BoxArea::BorderBox => 2,
        BoxArea::PaddingBox => 1,
        BoxArea::ContentBox => 0,
    };
    let count = style.rare.background_image.len();
    has_no_gaps(repeat.x)
        && has_no_gaps(repeat.y)
        && (index..count).all(|below| reach(below) <= reach(index))
}
