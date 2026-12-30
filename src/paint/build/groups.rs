//! The groups of a display list: which of them fade as one picture, and which
//! of them fade their items one by one.

use super::Builder;
use crate::{
    layout::BoxId,
    limits::{MAX_GROUP_DEPTH, MAX_GROUPS},
    paint::{Item, kept::PaintedGroup, stacking::Group},
};

/// A group whose items are being painted.
pub(super) struct OpenGroup {
    /// Where it starts in the items.
    start: usize,
    /// How many items and groups it holds. What is in those groups does not
    /// count.
    parts: usize,
    /// Whether some of its items are text, whose glyphs can overlap.
    has_text: bool,
}

impl OpenGroup {
    fn new(start: usize) -> Self {
        Self {
            start,
            parts: 0,
            has_text: false,
        }
    }

    /// Counts an item or a group in it.
    pub(super) fn add(&mut self, is_text: bool) {
        self.parts += 1;
        self.has_text |= is_text;
    }

    /// Ends the group at the end of `items` and decides whether it is a
    /// picture. Returns `false` if it is not in the list: an empty one is
    /// removed.
    fn close(self, items: &mut Vec<Item>) -> bool {
        // The list was full before its start was added.
        if self.start >= items.len() {
            return false;
        }
        if self.parts == 0 {
            items.truncate(self.start);
            return false;
        }
        if let Item::BeginGroup { picture, .. } = &mut items[self.start] {
            // A single part that does not overlap itself can fade by itself.
            *picture = self.parts > 1 || self.has_text;
        }
        items.push(Item::EndGroup);
        true
    }
}

impl Builder<'_> {
    /// Starts the group of the box `id`, or of the inline element of `span` in
    /// the inline root `id`.
    pub(super) fn begin_group(&mut self, id: BoxId, span: u32) {
        let group = self.scene.group(id, span);
        let mut painted = PaintedGroup {
            id,
            span,
            opacity: group.as_ref().map(|group| group.opacity),
            index: None,
        };
        // Anything smaller does not show.
        let shows = |group: &Group| group.opacity >= f32::MIN_POSITIVE;
        let Some(group) = group.filter(|group| self.hidden == 0 && shows(group)) else {
            self.groups.push(painted);
            self.hidden += 1;
            return;
        };
        let index = self.list.opacities.len() as u32;
        self.list.opacities.push(group.opacity);
        painted.index = Some(index);
        self.groups.push(painted);
        // The end counts here already, so that a start never lacks its end.
        self.add_weight(2);
        self.open_groups.push(OpenGroup::new(self.list.items.len()));
        if !self.list.cut {
            self.list.items.push(Item::BeginGroup {
                node: group.node,
                opacity: index,
                picture: true,
            });
        }
    }

    /// Ends the group that began last.
    pub(super) fn end_group(&mut self) {
        if self.hidden > 0 {
            self.hidden -= 1;
            return;
        }
        let Some(group) = self.open_groups.pop() else {
            return;
        };
        if group.close(&mut self.list.items)
            && let Some(outer) = self.open_groups.last_mut()
        {
            outer.add(false);
        }
    }
}

/// Makes the groups of `items` beyond [`MAX_GROUPS`] and [`MAX_GROUP_DEPTH`]
/// fade their items one by one. Returns whether there are any.
pub(super) fn limit_pictures(items: &mut [Item]) -> bool {
    let mut flattened = false;
    let mut count = 0;
    let mut depth = 0;
    // For each open group, whether it is a picture.
    let mut open = Vec::new();
    for item in items {
        match item {
            Item::BeginGroup { picture, .. } => {
                if *picture && (count == MAX_GROUPS || depth == MAX_GROUP_DEPTH) {
                    *picture = false;
                    flattened = true;
                }
                count += usize::from(*picture);
                depth += usize::from(*picture);
                open.push(*picture);
            }
            Item::EndGroup => depth -= usize::from(open.pop().unwrap_or(false)),
            _ => {}
        }
    }
    flattened
}
