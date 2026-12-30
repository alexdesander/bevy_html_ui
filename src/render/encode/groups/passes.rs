//! Plans the passes that draw the pictures of groups.
//!
//! A picture has to be drawn before the pass that shows it. So the texture of
//! the deepest level is drawn first, and the document last. If the pictures
//! that a pass shows do not all fit into the texture of the next level, the
//! pass stops there. The texture is then drawn again with the other pictures,
//! and a further pass goes on where the first one stopped.

use super::{Child, Group};
use crate::render::encode::{Batch, Encoded};

/// What is drawn in one go into the texture of one level.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct GroupPass {
    /// The level: 0 is the texture of the document, and each further one that
    /// of the groups one level deeper.
    pub(crate) depth: usize,
    /// Whether the texture is transparent at first. Otherwise it keeps what an
    /// earlier pass drew.
    pub(crate) clear: bool,
    pub(crate) segments: Vec<Segment>,
}

/// The part of a pass that draws one group, or the document.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Segment {
    /// The part of the texture to draw in, as x, y, width and height.
    pub(crate) area: [u32; 4],
    /// What to add to the place of a pixel in the texture to get its place in
    /// the document.
    pub(crate) origin: [f32; 2],
    pub(crate) batches: Vec<Batch>,
}

/// Plans all passes. The last of `groups` is the document. The words of the
/// quads that show groups are filled in, and [`Encoded::surfaces`] is set.
pub(super) fn plan_passes(encoded: &mut Encoded, groups: &[Group]) {
    let document = PlacedGroup {
        group: groups.len() - 1,
        at: (0, 0),
    };
    plan_texture(encoded, groups, 0, &[document]);
}

/// A group and where its picture is in the texture of its level.
#[derive(Clone, Copy)]
struct PlacedGroup {
    /// The index of the group.
    group: usize,
    at: (u32, u32),
}

/// Plans the passes that draw `contents` into the texture of the level
/// `depth`, together with the passes for the deeper levels that they need.
fn plan_texture(encoded: &mut Encoded, groups: &[Group], depth: usize, contents: &[PlacedGroup]) {
    if depth > 0 {
        reserve_surface(encoded, groups, depth, contents);
    }
    let mut planner = Planner {
        shelf: Shelf::new(encoded.size),
        encoded,
        groups,
        depth,
        clear: true,
        children: Vec::new(),
        segments: Vec::new(),
    };
    for &placed in contents {
        planner.draw(placed);
    }
    planner.finish_pass();
}

/// Makes the texture of the level `depth` large enough for `contents`.
fn reserve_surface(
    encoded: &mut Encoded,
    groups: &[Group],
    depth: usize,
    contents: &[PlacedGroup],
) {
    if encoded.surfaces.len() < depth {
        encoded.surfaces.resize(depth, (0, 0));
    }
    let (width, height) = &mut encoded.surfaces[depth - 1];
    for &PlacedGroup { group, at: (x, y) } in contents {
        let [_, _, group_width, group_height] = groups[group].area;
        *width = (*width).max(x + group_width);
        *height = (*height).max(y + group_height);
    }
}

/// Plans the passes for one texture.
struct Planner<'a> {
    encoded: &'a mut Encoded,
    groups: &'a [Group],
    depth: usize,
    /// Whether the next pass is the first one, which clears the texture.
    clear: bool,
    /// The free room in the texture of the next level.
    shelf: Shelf,
    /// The groups that the pass shows so far. They are in the texture of the
    /// next level.
    children: Vec<PlacedGroup>,
    /// The segments of the pass so far.
    segments: Vec<Segment>,
}

impl Planner<'_> {
    /// Draws a group into the texture.
    fn draw(&mut self, PlacedGroup { group, at: (x, y) }: PlacedGroup) {
        let groups = self.groups;
        let group = &groups[group];
        let [left, top, width, height] = group.area;
        let segment = |batches| Segment {
            area: [x, y, width, height],
            origin: [left as f32 - x as f32, top as f32 - y as f32],
            batches,
        };
        let mut batches = Vec::new();
        let mut children = group.children.iter().copied().peekable();
        for batch in &group.batches {
            let Batch::Quads { range, image } = batch else {
                batches.push(batch.clone());
                continue;
            };
            let mut start = range.start;
            while let Some(child) = children.next_if(|child| child.quad < range.end) {
                if self.place(child) {
                    continue;
                }
                // The pass ends before this child.
                if start < child.quad {
                    batches.push(Batch::Quads {
                        range: start..child.quad,
                        image: *image,
                    });
                    start = child.quad;
                }
                self.segments.push(segment(std::mem::take(&mut batches)));
                self.finish_pass();
                self.shelf = Shelf::new(self.encoded.size);
                // No group is larger than the document, so it fits now.
                self.place(child);
            }
            batches.push(Batch::Quads {
                range: start..range.end,
                image: *image,
            });
        }
        self.segments.push(segment(batches));
    }

    /// Finds room for the picture of `child` in the texture of the next level.
    /// Returns whether there was some.
    fn place(&mut self, child: Child) -> bool {
        let [_, _, width, height] = self.groups[child.group].area;
        let Some(at) = self.shelf.place(width, height) else {
            return false;
        };
        let words = self.encoded.quads[child.quad as usize].data as usize;
        self.encoded.data[words..words + 2].copy_from_slice(&[at.0, at.1]);
        self.children.push(PlacedGroup {
            group: child.group,
            at,
        });
        true
    }

    /// Adds the pass with the segments so far, after the passes that draw the
    /// groups it shows.
    fn finish_pass(&mut self) {
        if !self.children.is_empty() {
            plan_texture(self.encoded, self.groups, self.depth + 1, &self.children);
            self.children.clear();
        }
        self.encoded.passes.push(GroupPass {
            depth: self.depth,
            clear: std::mem::replace(&mut self.clear, false),
            segments: std::mem::take(&mut self.segments),
        });
    }
}

/// Finds places for pictures in a texture: in rows from the top, each as high
/// as the highest picture in it.
struct Shelf {
    /// The width and height of the texture.
    size: (u32, u32),
    /// Where the next picture goes.
    next: (u32, u32),
    /// How high the current row is so far.
    row_height: u32,
}

impl Shelf {
    fn new(size: (u32, u32)) -> Self {
        Self {
            size,
            next: (0, 0),
            row_height: 0,
        }
    }

    /// The top left of a free place, or `None` if there is no room.
    fn place(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        if width > self.size.0 - self.next.0 {
            self.next = (0, self.next.1 + self.row_height);
            self.row_height = 0;
        }
        let (x, y) = self.next;
        if width > self.size.0 || height > self.size.1 - y {
            return None;
        }
        self.next.0 += width;
        self.row_height = self.row_height.max(height);
        Some((x, y))
    }
}
