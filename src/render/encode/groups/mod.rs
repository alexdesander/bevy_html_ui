//! The groups of a display list, which fade together.
//!
//! The display list decides for each group how it fades:
//!
//! - *One by one*: each item in the group fades by itself. That looks right
//!   only if the items do not overlap, or if there are too many groups for
//!   pictures.
//! - *As a picture*: the group is drawn into a texture, and a quad with
//!   [`QuadInstance::GROUP`] shows the texture faded.
//!
//! There is one texture for each level of nesting. A texture holds the
//! pictures of many groups beside each other, and [`passes`] plans which goes
//! where. The quads of a picture are at the end of
//! [`Encoded::quads`](super::Encoded::quads), after those of the document.

mod bounds;
mod passes;

pub(crate) use passes::{GroupPass, Segment};

use super::{
    Batch, Encoded, FadedItem, QuadInstance,
    data::push_group,
    edges::{Edges, NOTHING, union},
    records::Shape,
    starts::ItemStart,
};
use crate::{paint::DisplayList, render::text::GlyphCache};
use bounds::{pixel_area, shown_bounds};
use passes::plan_passes;

/// A group that is a picture and shows something, or the document itself.
struct Group {
    /// What it draws, in order.
    batches: Vec<Batch>,
    /// The quads in `batches` that show other groups, in order.
    children: Vec<Child>,
    /// The x, y, width and height of what it shows, in pixels of the document.
    area: [u32; 4],
}

/// A quad that shows the picture of a group.
#[derive(Clone, Copy)]
struct Child {
    quad: u32,
    /// The index of the group in [`Groups::groups`].
    group: usize,
    /// The index of the opacity of the group in the display list.
    opacity: u32,
}

/// Follows the groups while the items of a display list are encoded.
///
/// While a picture is open, [`Encoded::quads`] and [`Encoded::batches`] are
/// its own. Those of what is around it wait in [`Outside`].
pub(super) struct Groups {
    /// The open groups, innermost last.
    open: Vec<Open>,
    /// How much shows of an item in the innermost group, because of the groups
    /// that fade one by one inside of the innermost picture.
    fade: f32,
    /// What the innermost open picture, or else the document, holds so far.
    canvas: Canvas,
    /// The pictures that ended. Their batches count quads from the start of
    /// `quads`.
    groups: Vec<Group>,
    /// The quads of the pictures that ended.
    quads: Vec<QuadInstance>,
    /// The items that fade one by one in the pictures that ended.
    faded: Vec<FadedItem>,
}

/// An open group.
enum Open {
    /// One that fades its items one by one.
    Fading {
        /// The value of [`Groups::fade`] outside of it.
        outside: f32,
    },
    Picture(Outside),
}

/// What is outside of an open picture.
struct Outside {
    fade: f32,
    quads: Vec<QuadInstance>,
    batches: Vec<Batch>,
    canvas: Canvas,
    /// The index of the opacity of the picture in the display list.
    opacity: u32,
    /// How much of the picture shows.
    shown: f32,
}

/// What a picture holds, beside its quads and batches.
struct Canvas {
    children: Vec<Child>,
    /// The items that fade one by one.
    faded: Vec<FadedItem>,
    /// What it shows, in pixels of the document.
    bounds: Edges,
}

impl Canvas {
    fn new() -> Self {
        Self {
            children: Vec::new(),
            faded: Vec::new(),
            bounds: NOTHING,
        }
    }
}

impl Groups {
    pub(super) fn new() -> Self {
        Self {
            open: Vec::new(),
            fade: 1.0,
            canvas: Canvas::new(),
            groups: Vec::new(),
            quads: Vec::new(),
            faded: Vec::new(),
        }
    }

    /// How much shows of the next item by itself.
    pub(super) fn fade(&self) -> f32 {
        self.fade
    }

    /// Begins a group that fades its items one by one. `opacity` is the index
    /// of its opacity in `list`.
    pub(super) fn begin_fading(&mut self, opacity: u32, list: &DisplayList) {
        self.open.push(Open::Fading { outside: self.fade });
        self.fade *= list.opacities[opacity as usize];
    }

    /// Begins a group that is a picture. `opacity` is the index of its opacity
    /// in `list`.
    pub(super) fn begin_picture(
        &mut self,
        encoded: &mut Encoded,
        opacity: u32,
        list: &DisplayList,
    ) {
        self.open.push(Open::Picture(Outside {
            fade: std::mem::replace(&mut self.fade, 1.0),
            quads: std::mem::take(&mut encoded.quads),
            batches: std::mem::take(&mut encoded.batches),
            canvas: std::mem::replace(&mut self.canvas, Canvas::new()),
            opacity,
            shown: list.opacities[opacity as usize],
        }));
    }

    /// Ends the innermost group.
    pub(super) fn end(&mut self, encoded: &mut Encoded) {
        match self.open.pop() {
            Some(Open::Fading { outside }) => self.fade = outside,
            Some(Open::Picture(outside)) => self.end_picture(encoded, outside),
            None => {}
        }
    }

    /// Ends a picture. If it shows something, a quad for it goes into what is
    /// around it.
    fn end_picture(&mut self, encoded: &mut Encoded, outside: Outside) {
        self.fade = outside.fade;
        let quads = std::mem::replace(&mut encoded.quads, outside.quads);
        let batches = std::mem::replace(&mut encoded.batches, outside.batches);
        let canvas = std::mem::replace(&mut self.canvas, outside.canvas);
        let Some(area) = pixel_area(canvas.bounds, encoded.size) else {
            return;
        };
        self.canvas.children.push(Child {
            quad: encoded.quads.len() as u32,
            group: self.groups.len(),
            opacity: outside.opacity,
        });
        self.keep_picture(quads, batches, canvas, area);

        let [x, y, width, height] = area;
        let rect = [x, y, x + width, y + height].map(|edge| edge as f32);
        self.canvas.bounds = union(self.canvas.bounds, rect);
        let shape = Shape {
            rect,
            radii_x: [0.0; 4],
            radii_y: [0.0; 4],
        };
        let shown = outside.shown * outside.fade;
        let mut quad = QuadInstance::fill(shape, [shown; 4], None, None);
        quad.flags = QuadInstance::GROUP;
        quad.data = push_group(&mut encoded.data);
        encoded.push_quad(quad);
    }

    /// Adds a picture to those that ended.
    fn keep_picture(
        &mut self,
        quads: Vec<QuadInstance>,
        batches: Vec<Batch>,
        canvas: Canvas,
        area: [u32; 4],
    ) {
        let first = self.quads.len() as u32;
        self.quads.extend(quads);
        self.faded
            .extend(canvas.faded.into_iter().map(|item| moved(item, first)));
        let mut group = Group {
            batches,
            children: canvas.children,
            area,
        };
        group.move_quads(first);
        self.groups.push(group);
    }

    /// Adds the item with the index `index` in `list` to the open groups. Its
    /// output starts at `start` and was encoded last.
    pub(super) fn add(
        &mut self,
        encoded: &mut Encoded,
        index: usize,
        start: &ItemStart,
        list: &DisplayList,
        glyphs: &GlyphCache,
    ) {
        if self.open.is_empty() {
            return;
        }
        if self.fade < 1.0 {
            self.fade_item(encoded, index, start);
        }
        let shown = shown_bounds(
            &list.items[index],
            list,
            &encoded.quads[start.quads as usize..],
            &encoded.glyphs[start.glyphs as usize..],
            glyphs.data().words(),
        );
        if let Some(shown) = shown {
            self.canvas.bounds = union(self.canvas.bounds, shown);
        }
    }

    /// Fades an item by itself.
    fn fade_item(&mut self, encoded: &mut Encoded, index: usize, start: &ItemStart) {
        self.canvas.faded.push(FadedItem {
            item: index as u32,
            quads: start.quads..encoded.quads.len() as u32,
            glyphs: start.glyphs..encoded.glyphs.len() as u32,
        });
        let quads = encoded.quads[start.quads as usize..].iter_mut();
        let glyphs = encoded.glyphs[start.glyphs as usize..].iter_mut();
        let colors = quads
            .map(|quad| &mut quad.color)
            .chain(glyphs.map(|glyph| &mut glyph.color));
        for color in colors {
            *color = color.map(|part| part * self.fade);
        }
    }

    /// Ends the display list, which has `opacities` opacities. The quads of
    /// the pictures go after those of the document, and the passes that draw
    /// everything are planned.
    pub(super) fn finish(mut self, encoded: &mut Encoded, opacities: usize) {
        encoded.group_quads = vec![u32::MAX; opacities];
        encoded.faded = self.canvas.faded;
        // Without a quad for a picture in the document, no picture is drawn.
        if self.canvas.children.is_empty() {
            return;
        }
        let first = encoded.quads.len() as u32;
        encoded.quads.append(&mut self.quads);
        encoded
            .faded
            .extend(self.faded.into_iter().map(|item| moved(item, first)));
        encoded.faded.sort_unstable_by_key(|item| item.item);
        for group in &mut self.groups {
            group.move_quads(first);
        }
        let (width, height) = encoded.size;
        self.groups.push(Group {
            batches: encoded.batches.clone(),
            children: self.canvas.children,
            area: [0, 0, width, height],
        });
        for child in self.groups.iter().flat_map(|group| &group.children) {
            if let Some(quad) = encoded.group_quads.get_mut(child.opacity as usize) {
                *quad = child.quad;
            }
        }
        plan_passes(encoded, &self.groups);
    }
}

impl Group {
    /// Corrects the indices of its quads, after `first` quads were put before
    /// them.
    fn move_quads(&mut self, first: u32) {
        for batch in &mut self.batches {
            if let Batch::Quads { range, .. } = batch {
                *range = range.start + first..range.end + first;
            }
        }
        for child in &mut self.children {
            child.quad += first;
        }
    }
}

/// The item after `first` quads were put before its own.
fn moved(item: FadedItem, first: u32) -> FadedItem {
    FadedItem {
        quads: item.quads.start + first..item.quads.end + first,
        ..item
    }
}
