//! Painting: how [`Document::update`] brings the display list up to date.
//!
//! From the cheapest to the most expensive:
//!
//! 1. A blink of the caret changes the color of one item (see `caret`).
//! 2. A scroll, and an animation of transforms and opacities, change the
//!    tables beside the items.
//! 3. A change of some boxes paints their steps again.
//! 4. Everything else builds the list whole.
//!
//! The first three need [`paint::Kept`], which remembers what the list was
//! painted from.

use super::Document;
#[cfg(test)]
use super::phase;
use crate::{
    layout::{BoxId, InlineLayout, LayoutChanges},
    limits::{MAX_GROUP_DEPTH, MAX_GROUPS, MAX_PAINT_ITEMS},
    paint::{self, DisplayList, InlineKey, ListChange, Splice, TextRuns},
    style::StyleDiagnostic,
};

impl Document {
    /// The display list, as of the last [`update`](Self::update).
    pub fn display_list(&self) -> &DisplayList {
        &self.display_list
    }

    /// The display list of the boxes as they are, built whole.
    #[cfg(test)]
    pub(crate) fn whole_display_list(&self) -> DisplayList {
        let (mut list, kept) = self.build_list();
        list.set_highlight(self.highlight_items(&kept));
        list
    }

    /// The content and lines of the inline root whose text `key` names.
    pub(crate) fn inline(&self, key: InlineKey) -> Option<&InlineLayout> {
        self.boxes.inline(key.root)
    }

    /// The glyph runs of the text of the inline root `root`, as of the last
    /// [`update`](Self::update).
    ///
    /// They are placed in pixels from `origin`, the origin of the root's text
    /// items, and sorted into the layers that these items name.
    /// [`TextRuns::of`] gives the runs of one item. With `snaps`, the runs are
    /// put on whole pixels ([`DisplayList::snaps`]).
    ///
    /// One call walks the runs of the root once, for all its items. They have
    /// the same origin and transform.
    pub(crate) fn text_runs(&self, root: BoxId, origin: (f32, f32), snaps: bool) -> TextRuns<'_> {
        let inline = self.boxes.inline(root);
        let selected = self
            .boxes
            .selection
            .filter(|highlight| highlight.root == root)
            .zip(inline)
            .map(|(highlight, inline)| {
                let rects = inline.selection_rects(highlight.start, highlight.end);
                (rects, highlight.color)
            });
        let runs = inline.into_iter().flat_map(InlineLayout::text_runs);
        TextRuns::new(runs, origin, self.viewport.scale, snaps, selected)
    }

    /// Makes the next update build the display list whole.
    pub(super) fn discard_painting(&mut self) {
        self.kept = None;
        self.paint_stale = true;
    }

    /// Moves the content of the scroll containers whose offset changed, in the
    /// transforms of the display list. `has_blinked` says whether the caret
    /// blinked in the same update.
    pub(super) fn follow_scrolls(&mut self, has_blinked: bool) {
        if !std::mem::take(&mut self.scroll_stale) {
            return;
        }
        if self.paint_stale {
            // What is kept has the old offsets, so the list is built whole.
            self.kept = None;
            return;
        }
        let Some(kept) = &mut self.kept else {
            self.paint_stale = true;
            return;
        };
        let list = &mut self.display_list;
        let old = list.revision;
        let blink = if has_blinked {
            list.change.take()
        } else {
            None
        };
        let Some(has_changed) = kept.rescroll(list, &self.boxes, self.viewport.scale) else {
            self.discard_painting();
            return;
        };
        list.revision = old.wrapping_add(u64::from(has_changed));
        // One change says what both the scroll and the blink did.
        if let Some(blink) = blink {
            match &mut list.change {
                Some(change) if has_changed => {
                    change.from = blink.from;
                    change.splices = blink.splices;
                }
                change => *change = Some(blink),
            }
        }
        self.work.scrolled += 1;
        self.interaction.hover_stale |= self.interaction.pointer().is_some();
    }

    /// Puts new transforms and opacities into the tables of the display list.
    /// `from` is the revision of the list before this update.
    pub(super) fn follow_changed_tables(&mut self, from: u64) {
        if self.changed_tables.is_empty() {
            return;
        }
        let owners = std::mem::take(&mut self.changed_tables);
        if self.paint_stale {
            // Painting some steps again would keep the old tables, so the list
            // is built whole.
            self.kept = None;
            return;
        }
        let Some(kept) = &mut self.kept else {
            self.paint_stale = true;
            return;
        };
        let list = &mut self.display_list;
        let scale = self.viewport.scale;
        let changes = kept.retable(
            list,
            &self.dom,
            &self.boxes,
            &self.styles,
            scale,
            &owners,
            from,
        );
        let Some((has_changed, has_moved)) = changes else {
            self.discard_painting();
            return;
        };
        let has_changed = has_changed || list.revision != from;
        list.revision = from.wrapping_add(u64::from(has_changed));
        // Boxes may have moved under a still pointer.
        self.interaction.hover_stale |= has_moved && self.interaction.pointer().is_some();
    }

    /// Asks for a repaint of the indeterminate progresses if the scene time
    /// moved on.
    pub(super) fn follow_sweeps(&mut self) {
        let moved = self
            .sweeps
            .moved(self.clock.scene, &self.boxes, &self.styles);
        self.boxes.changed.boxes.extend(moved);
        self.paint_stale |= !moved.is_empty();
    }

    /// Paints what changed since the last paint, or everything if that is not
    /// possible, and adds what was left out to `diagnostics`.
    pub(super) fn paint_changes(&mut self, diagnostics: &mut Vec<StyleDiagnostic>) {
        self.highlight_stale |= self.debug_highlight.is_some();
        let changed = std::mem::take(&mut self.boxes.changed);
        if !self.repaint(&changed) {
            self.paint_whole();
        }
        self.report_paint_limits(diagnostics);
        self.find_caret_item();
        self.sweeps.painted_at = self.clock.scene;
        self.work.painted += 1;
        self.work_at_paint = self.work;
        self.paint_stale = false;
        self.interaction.hover_stale |= self.interaction.pointer().is_some();
        #[cfg(test)]
        phase("paint");
    }

    /// Paints the steps of `changed` again. Returns false if the list must be
    /// built whole.
    fn repaint(&mut self, changed: &LayoutChanges) -> bool {
        let Some(kept) = &mut self.kept else {
            return false;
        };
        // If nothing was laid out, nothing moved, and the hit grid stays.
        let work = self.work - self.work_at_paint;
        let has_moved = work.laid_out + work.shaped + work.broken + work.boxed > 0;
        let grid = (!has_moved).then(|| kept.take_grid());
        let old = self.display_list.revision;
        let repainted = paint::repaint(
            &mut self.display_list,
            kept,
            &self.dom,
            &self.boxes,
            &self.styles,
            &self.images,
            self.viewport.scale,
            changed,
            self.clock.scene,
        );
        let Some(has_changed) = repainted else {
            return false;
        };
        if let Some(grid) = grid {
            kept.keep_grid(grid);
        }
        self.display_list.revision = old.wrapping_add(u64::from(has_changed));
        self.sweeps
            .update(&changed.boxes, &self.boxes, &self.styles);
        true
    }

    /// Builds the display list whole. Its revision stays if the content is the
    /// same.
    fn paint_whole(&mut self) {
        let old = self.display_list.revision;
        let (mut list, kept) = self.build_list();
        self.sweeps.find(&self.boxes, &self.styles);
        if self.debug_highlight.is_some() {
            list.set_highlight(self.highlight_items(&kept));
        }
        self.highlight_stale = false;
        list.revision = if list.same_content(&self.display_list) {
            old
        } else {
            old.wrapping_add(1)
        };
        self.display_list = list;
        self.kept = Some(kept);
    }

    /// The display list of the boxes as they are, without the debug highlight,
    /// and what it was painted from.
    fn build_list(&self) -> (DisplayList, paint::Kept) {
        paint::build(
            &self.dom,
            &self.boxes,
            &self.styles,
            &self.images,
            self.viewport,
            self.clock.scene,
        )
    }

    /// Reports what the display list left out.
    fn report_paint_limits(&mut self, diagnostics: &mut Vec<StyleDiagnostic>) {
        if self.display_list.cut {
            let message = format!(
                "the document paints more than {MAX_PAINT_ITEMS} items: the last ones are left out"
            );
            self.report(message, diagnostics);
        }
        if self.display_list.flattened {
            let message = format!(
                "the document fades more than {MAX_GROUPS} groups, or nests more than {MAX_GROUP_DEPTH}: what the others hold fades one by one"
            );
            self.report(message, diagnostics);
        }
    }

    /// Calls `walk` with the scene that the display list was painted from, and
    /// its scale.
    ///
    /// While an update is pending, the scene is built from the last layout
    /// instead, because new scroll offsets show at once. A new viewport shows
    /// only after the next update.
    pub(super) fn with_scene<T>(&self, walk: impl FnOnce(&paint::KeptScene, f32) -> T) -> T {
        let (dom, boxes, styles) = (&self.dom, &self.boxes, &self.styles);
        let scale = self.viewport.scale;
        let is_updated = !self.paint_stale
            && !self.viewport_changed
            && !self.scroll_stale
            && self.changed_tables.is_empty();
        if is_updated && let Some(kept) = &self.kept {
            let mut scene = paint::KeptScene::new(dom, boxes, styles, kept.scene());
            scene.grid = Some(kept.grid(&scene, scale));
            return walk(&scene, scale);
        }
        let parts = paint::Scene::new(dom, boxes, styles, scale).into_parts();
        walk(&paint::KeptScene::new(dom, boxes, styles, &parts), scale)
    }
}

/// The change of a display list of revision `from` in which only the items of
/// `splices` differ.
pub(super) fn change_of_items(from: u64, splices: Vec<Splice>) -> ListChange {
    ListChange {
        from,
        splices,
        texts: Vec::new(),
        transforms: false,
        opacities: false,
        appended: None,
    }
}
