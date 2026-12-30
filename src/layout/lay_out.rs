//! One layout of the document, from changed content to placed boxes.

#[cfg(test)]
use std::cell::Cell;
use std::collections::HashSet;

use taffy::{AvailableSpace, Size, compute_root_layout};

use super::{
    BoxId, BoxTree, Shaped, Shapers,
    style::{extent, scrolls},
    tree::LayoutTree,
    viewport::viewport_overflow,
};
use crate::{
    Dom, FontEnv, Viewport, css::values::Overflow, limits::MAX_LAYOUT_STEPS, style::Styles,
};

/// The work that one layout did.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct LayoutWork {
    /// Boxes whose layout was computed rather than taken from taffy's cache.
    pub(crate) laid_out: u64,
    /// Inline roots whose text was shaped.
    pub(crate) shaped: u64,
    /// Inline roots whose lines were broken.
    pub(crate) broken: u64,
}

/// How often one layout may lay the boxes out again because `overflow: auto`
/// shows or hides scrollbars. The same number again is allowed for hiding the
/// scrollbars of an earlier layout.
const MAX_BAR_ROUNDS: usize = 4;

/// How many boxes one layout may compute: [`MAX_LAYOUT_STEPS`], or less in a
/// test that sets it lower.
pub(super) fn layout_budget() -> u64 {
    #[cfg(test)]
    if let Some(budget) = super::tests::LAYOUT_BUDGET.with(Cell::get) {
        return budget;
    }
    MAX_LAYOUT_STEPS
}

impl BoxTree {
    /// Brings the layout up to date with the document:
    ///
    /// 1. Shapes the text that changed. Text in `shaped`, from boxes that are
    ///    gone, is taken again where it fits.
    /// 2. Lays out changed boxes alone where nothing around them can change.
    /// 3. If that was not enough, lays out all boxes in `viewport`, the initial
    ///    containing block, and places them in document coordinates.
    /// 4. Lays out open pickers.
    pub(crate) fn lay_out(
        &mut self,
        dom: &Dom,
        styles: &Styles,
        viewport: Viewport,
        fonts: &mut FontEnv,
        shaped: Shaped,
        shapers: Option<&mut Shapers>,
    ) -> LayoutWork {
        let (reshaped, shaped) = self.shape_pending(dom, styles, viewport, fonts, shaped, shapers);
        let mut work = LayoutWork {
            shaped,
            ..LayoutWork::default()
        };
        if !self.controls.is_empty() {
            self.measure_controls(styles, fonts);
        }
        #[cfg(test)]
        crate::document::phase("shaping");
        self.relayout_changed(reshaped, styles, &mut work);
        self.bound_changes();
        #[cfg(test)]
        crate::document::phase("layout");
        if !std::mem::take(&mut self.layout_dirty) {
            // A new picker alone leaves the document where it was.
            if std::mem::take(&mut self.top_layer_dirty) {
                self.lay_out_top_layer(styles, &mut work, None);
            }
            return work;
        }
        self.viewport = viewport_overflow(dom, styles);
        self.viewport_size = (extent(viewport.width), extent(viewport.height));
        let Some(root) = self.root() else {
            self.content_size = self.viewport_size;
            return work;
        };
        self.lay_out_document(root, dom, styles, viewport, &mut work);
        self.top_layer_dirty = false;
        self.lay_out_top_layer(styles, &mut work, None);
        work
    }

    /// Lays out and places the boxes from `root` down, until the scrollbars
    /// of `overflow: auto` have settled.
    ///
    /// They settle from no scrollbars, as in a new document: content that
    /// fits only without a scrollbar must not keep the one it had. So boxes
    /// that were laid out with the scrollbars of an earlier layout are first
    /// laid out again without them.
    fn lay_out_document(
        &mut self,
        root: BoxId,
        dom: &Dom,
        styles: &Styles,
        viewport: Viewport,
        work: &mut LayoutWork,
    ) {
        self.viewport_bars = [false; 2];
        let mut settled = HashSet::new();
        let mut resets = 0;
        let mut rounds = 0;
        while rounds < MAX_BAR_ROUNDS {
            // Set again below only where scrollbars changed.
            self.layout_dirty = false;
            let [across, down] = self.viewport_gutters(dom, styles);
            let size = (
                extent(viewport.width - down),
                extent(viewport.height - across),
            );
            self.content_size = size;
            let with_bars = self.run_layout(styles, work, |tree| {
                let space = Size {
                    width: AvailableSpace::Definite(size.0),
                    height: AvailableSpace::Definite(size.1),
                };
                compute_root_layout(tree, root.into(), space);
                tree.restore_atomics(root);
                std::mem::take(&mut tree.with_bars)
            });
            #[cfg(test)]
            crate::document::phase("layout");
            self.place(root, styles, size.0);
            self.bound_changes();
            #[cfg(test)]
            crate::document::phase("placing");
            if resets < MAX_BAR_ROUNDS && self.reset_bars(with_bars, &mut settled) {
                resets += 1;
                continue;
            }
            rounds += 1;
            if !self.settle_bars(styles, size, &mut settled) {
                break;
            }
        }
    }

    /// Runs a part of layout on the boxes, adds what it did to `work`, and
    /// brings back the placed lines of the inline roots it measured.
    pub(super) fn run_layout<R>(
        &mut self,
        styles: &Styles,
        work: &mut LayoutWork,
        run: impl FnOnce(&mut LayoutTree<'_>) -> R,
    ) -> R {
        let mut tree = LayoutTree::new(self, styles);
        let result = run(&mut tree);
        work.laid_out += tree.laid_out;
        work.broken += tree.broken;
        let measured = std::mem::take(&mut tree.measured);
        for id in measured {
            // Measuring for another width may have broken the lines otherwise.
            if let Some(inline) = &mut self.get_mut(id).inline
                && inline.restore()
            {
                work.broken += 1;
                self.changed.roots.push(id);
            }
        }
        result
    }

    /// Hides the scrollbars of the boxes `with_bars` that are not in
    /// `settled` yet, and adds them to it. Returns whether there were any.
    fn reset_bars(&mut self, with_bars: Vec<BoxId>, settled: &mut HashSet<BoxId>) -> bool {
        let mut any = false;
        for id in with_bars {
            if settled.insert(id) {
                self.get_mut(id).bars = [false; 2];
                self.invalidate(id);
                any = true;
            }
        }
        any
    }

    /// Shows the scrollbar of each axis with `overflow: auto` whose content
    /// overflows, and hides those of the others. Returns whether any changed.
    ///
    /// The boxes with other scrollbars than before must be laid out again,
    /// and are added to `settled`. `size` is that of the viewport less its
    /// own scrollbars.
    fn settle_bars(
        &mut self,
        styles: &Styles,
        size: (f32, f32),
        settled: &mut HashSet<BoxId>,
    ) -> bool {
        let mut changed = Vec::new();
        for index in 0..self.boxes.len() {
            let id = BoxId::from_index(index).expect("a box of the tree");
            if let Some(bars) = self.auto_bars(id, styles)
                && bars != self.get(id).bars
            {
                changed.push((id, bars));
            }
        }
        let mut any = !changed.is_empty();
        for (id, bars) in changed {
            self.get_mut(id).bars = bars;
            settled.insert(id);
            self.invalidate(id);
        }
        if let Some((_, overflow)) = self.viewport {
            let (width, height) = self.content_size;
            let overflows = [width > size.0, height > size.1];
            let bars = [0, 1].map(|axis| overflow[axis] == Overflow::Auto && overflows[axis]);
            if bars != self.viewport_bars {
                self.viewport_bars = bars;
                self.layout_dirty = true;
                any = true;
            }
        }
        any
    }

    /// Which axes of the box `id` need a scrollbar, if it is a scroll
    /// container with `overflow: auto`. The viewport and the pickers of the
    /// top layer settle theirs on their own.
    fn auto_bars(&self, id: BoxId, styles: &Styles) -> Option<[bool; 2]> {
        let layout_box = self.get(id);
        let style = styles.of(layout_box.node?)?;
        let auto = [style.overflow_x, style.overflow_y].map(|axis| axis == Overflow::Auto);
        if auto == [false; 2]
            || !scrolls(style, layout_box.kind)
            || self.is_top_layer(id)
            || self
                .viewport
                .is_some_and(|(node, _)| layout_box.node == Some(node.into()))
        {
            return None;
        }
        let layout = &layout_box.layout;
        let overflows = [layout.scroll_width() > 0.0, layout.scroll_height() > 0.0];
        Some([0, 1].map(|axis| auto[axis] && overflows[axis]))
    }
}
