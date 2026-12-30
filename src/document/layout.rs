//! Layout: [`Document::update_layout`] brings the boxes up to date with the
//! styles, and lays out what changed.

use std::collections::HashSet;

use smol_str::SmolStr;

#[cfg(test)]
use super::phase;
use super::{Document, FontEnv, box_changes::BoxUpdate};
use crate::{
    NodeId, Owner,
    layout::{BoxTree, LayoutWork, Refresh, Shaped},
    limits::{MAX_BOX_DEPTH, MAX_INLINE_SPANS, MAX_LAYOUT_STEPS, MAX_NODES},
    style::{
        ComputedStyle, StyleDiagnostic,
        invalidate::{Changes, Damage},
    },
};

/// What layout read of a [`FontEnv`]. Other settings make all text out of
/// date.
pub(super) struct FontSettings {
    generation: u64,
    /// The generation of the language settings.
    languages: u64,
    default_family: SmolStr,
}

impl FontSettings {
    fn of(fonts: &FontEnv) -> FontSettings {
        FontSettings {
            generation: fonts.generation,
            languages: fonts.languages.generation(),
            default_family: fonts.default_family.into(),
        }
    }

    fn are_those_of(&self, fonts: &FontEnv) -> bool {
        self.generation == fonts.generation
            && self.languages == fonts.languages.generation()
            && self.default_family == fonts.default_family
    }
}

/// What changed since the last layout.
pub(super) struct Pending {
    /// What the styling passes found changed.
    pub(super) changes: Changes,
    fonts: bool,
    viewport: bool,
    /// Whether an `<img>` may show an image of another size.
    image_sizes: bool,
}

impl Pending {
    fn is_empty(&self) -> bool {
        !self.fonts && !self.viewport && !self.image_sizes && self.changes.is_empty()
    }

    /// Whether elements or texts came, went, moved or got another kind of box.
    fn changes_boxes(&self) -> bool {
        let changes = &self.changes;
        changes
            .damaged
            .iter()
            .any(|&(_, damage)| damage == Damage::Boxes)
            || !changes.children.is_empty()
            || !changes.moved.is_empty()
    }

    /// Whether the document keeps its boxes, their painting order, clips,
    /// spaces and groups. Then only the steps that paint the changed boxes
    /// are painted again.
    fn keeps_painting(&self) -> bool {
        !self.fonts
            && !self.viewport
            && !self.image_sizes
            && !self.changes_boxes()
            && !self.changes.decorations
            && !self.changes.restacked
    }

    /// The elements whose old boxes, if they have any, are out of place. They
    /// get new boxes where they are.
    fn stale_owners(&self) -> HashSet<Owner> {
        let damaged = self.changes.damaged.iter();
        damaged
            .filter(|(_, damage)| *damage == Damage::Boxes)
            .map(|&(owner, _)| owner)
            .chain(self.changes.moved.iter().copied().map(Owner::from))
            .collect()
    }
}

impl Document {
    /// Computes the styles as [`update_styles`](Self::update_styles) does,
    /// and lays the document out again where that is needed: if the styles,
    /// the tree, the viewport, the fonts or the language settings changed.
    ///
    /// The viewport is the initial containing block. `fonts` shapes the text,
    /// except for text that was shaped before from the same content and fonts.
    ///
    /// Returns the diagnostics of styling and layout, each once. Those of
    /// layout have the origin [`StyleOrigin::Document`](crate::StyleOrigin::Document).
    /// They say
    ///
    /// - that elements are nested deeper than [`MAX_BOX_DEPTH`] and get no
    ///   box,
    /// - that inline content has more than [`MAX_INLINE_SPANS`] elements and
    ///   texts,
    /// - that layout ran out of [`MAX_LAYOUT_STEPS`].
    pub fn update_layout(&mut self, fonts: &mut FontEnv) -> Vec<StyleDiagnostic> {
        let mut diagnostics = self.update_styles();
        #[cfg(test)]
        phase("styles");
        let mut pending = self.take_pending(fonts);
        self.leave_tables_to_paint(&mut pending);
        if pending.is_empty() {
            return diagnostics;
        }

        let stale = pending.stale_owners();
        let update = self.box_update(&pending.changes, &stale);
        if !pending.keeps_painting() || !update.keeps_boxes() {
            self.kept = None;
        }
        let is_whole = matches!(update, BoxUpdate::Whole);
        let mut shaped = match update {
            BoxUpdate::Whole => {
                let shaped = self.build_boxes();
                self.work.boxed += self.boxes.built;
                shaped
            }
            BoxUpdate::Refill(nodes) => self.refill_boxes(&nodes, &stale, &pending.changes),
        };
        let earlier_picker = self.select_with_picker();
        // The boxes of a picker follow every change of what they hold.
        let may_change_picker = pending.changes_boxes() || !pending.changes.texts.is_empty();
        if is_whole
            || pending.changes.top_layer
            || (may_change_picker && !self.boxes.top_layer.is_empty())
        {
            self.sync_top_layer(&mut shaped);
        }
        #[cfg(test)]
        phase("boxes");

        if pending.fonts {
            self.boxes.refresh_all(Refresh::Relayout);
        }
        if pending.viewport {
            self.boxes.layout_dirty = true;
        }
        self.lay_out_boxes(fonts, shaped, pending.image_sizes);
        if self.boxes.out_of_steps && !is_whole {
            self.lay_out_anew(fonts, pending.image_sizes);
        }
        self.paint_stale = true;
        self.place_transformed_picker();
        self.reveal_option_of_new_picker(earlier_picker);
        if pending.fonts {
            self.laid_out_with = Some(FontSettings::of(fonts));
        }
        self.clamp_scroll_offsets();
        self.report_layout_limits(&mut diagnostics);
        diagnostics
    }

    /// Takes what changed since the last layout, which used the settings of
    /// `laid_out_with`.
    fn take_pending(&mut self, fonts: &FontEnv) -> Pending {
        let knows_fonts = self
            .laid_out_with
            .as_ref()
            .is_some_and(|settings| settings.are_those_of(fonts));
        Pending {
            changes: std::mem::take(&mut self.changes),
            fonts: !knows_fonts,
            viewport: std::mem::take(&mut self.viewport_changed),
            image_sizes: std::mem::take(&mut self.image_sizes_changed),
        }
    }

    /// Leaves new transforms and opacities to the next paint if nothing else
    /// changed. They need no layout, and paint only changes its tables. With
    /// other changes, they count as damage of the painting order.
    fn leave_tables_to_paint(&mut self, pending: &mut Pending) {
        let tables = std::mem::take(&mut pending.changes.tables);
        if tables.is_empty() {
            return;
        }
        if !pending.is_empty() {
            let damaged = tables.into_iter().map(|owner| (owner, Damage::Paint));
            pending.changes.damaged.extend(damaged);
            pending.changes.restacked = true;
            return;
        }
        self.changed_tables.extend(tables);
        // The list would grow without a bound if the document is styled many
        // times without a paint.
        if self.changed_tables.len() > MAX_NODES {
            self.changed_tables = Vec::new();
            self.discard_painting();
        }
    }

    /// Builds all boxes anew, except for those of open pickers. Returns the
    /// shaped text of the old ones.
    fn build_boxes(&mut self) -> Shaped {
        let offsets = std::mem::take(&mut self.boxes.scroll_offsets);
        let shaped = std::mem::take(&mut self.boxes).into_shaped();
        self.boxes = BoxTree::build(&self.dom, &self.styles);
        self.boxes.scroll_offsets = offsets;
        shaped
    }

    /// Fills the boxes of the elements `nodes` again, and marks the other boxes
    /// that `changes` affect. Returns the shaped text of the boxes that are
    /// gone.
    fn refill_boxes(
        &mut self,
        nodes: &[NodeId],
        stale: &HashSet<Owner>,
        changes: &Changes,
    ) -> Shaped {
        let built = self.boxes.built;
        // The text below a moved element takes the decorations of its new
        // ancestors, so its boxes are built anew too.
        let moved: HashSet<NodeId> = changes.moved.iter().copied().collect();
        let dom = &self.dom;
        let can_keep = |owner: Owner| {
            !stale.contains(&owner)
                && std::iter::successors(owner.parent(dom), |up| up.parent(dom))
                    .all(|up| !moved.contains(&up.node()))
        };
        let shaped = self.boxes.rebuild(dom, &self.styles, nodes, &can_keep);
        self.apply_damage(changes);
        self.work.boxed += self.boxes.built - built;
        shaped
    }

    /// Builds the boxes of the top layer anew for the open picker, if there is
    /// one.
    fn sync_top_layer(&mut self, shaped: &mut Shaped) {
        let open = self.dom.open_select();
        let built = self.boxes.built;
        self.boxes
            .sync_top_layer(&self.dom, &self.styles, open, shaped);
        self.work.boxed += self.boxes.built - built;
    }

    /// Runs one layout. `image_sizes` says whether `<img>`s may show images of
    /// other sizes than at the last one.
    fn lay_out_boxes(&mut self, fonts: &mut FontEnv, shaped: Shaped, image_sizes: bool) {
        let images = &self.images;
        self.boxes
            .set_image_sizes(&self.styles, image_sizes, |node, style| {
                images.shown(node, style)?.state.size()
            });
        let work = self.boxes.lay_out(
            &self.dom,
            &self.styles,
            self.viewport,
            fonts,
            shaped,
            self.shapers.as_mut(),
        );
        self.count_layout(work);
    }

    /// Lays out all boxes anew after a layout that ran out of steps. The boxes
    /// that it did not reach would keep the state of an earlier layout, which
    /// a new document does not have.
    fn lay_out_anew(&mut self, fonts: &mut FontEnv, image_sizes: bool) {
        self.kept = None;
        let mut shaped = self.build_boxes();
        self.sync_top_layer(&mut shaped);
        self.work.boxed += self.boxes.built;
        self.lay_out_boxes(fonts, shaped, image_sizes);
    }

    fn count_layout(&mut self, work: LayoutWork) {
        self.work.laid_out += work.laid_out;
        self.work.shaped += work.shaped;
        self.work.broken += work.broken;
    }

    /// The select whose picker has boxes.
    fn select_with_picker(&self) -> Option<NodeId> {
        self.boxes.top_layer.first().map(|&(select, _)| select)
    }

    /// Places the open picker again if its select or an element around that is
    /// transformed. The picker goes under the bounding box of the transformed
    /// select.
    fn place_transformed_picker(&mut self) {
        let Some(select) = self.select_with_picker() else {
            return;
        };
        let boxes = &self.boxes;
        let is_transformed =
            std::iter::successors(boxes.box_of(select), |&id| boxes.get(id).parent)
                .filter_map(|id| boxes.get(id).node)
                .any(|owner| {
                    self.styles
                        .of(owner)
                        .is_some_and(ComputedStyle::is_transformed)
                });
        if !is_transformed {
            return;
        }
        let anchor = self.transformed_boxes(&[select])[0];
        if anchor.is_some() {
            let mut work = LayoutWork::default();
            self.boxes
                .lay_out_top_layer(&self.styles, &mut work, anchor);
            self.count_layout(work);
        }
    }

    /// Scrolls a picker that opened since `earlier_picker` to its highlighted
    /// option.
    fn reveal_option_of_new_picker(&mut self, earlier_picker: Option<NodeId>) {
        let picker = self.select_with_picker();
        if picker.is_some()
            && picker != earlier_picker
            && let Some(option) = self.focused()
        {
            self.reveal_option(option);
        }
    }

    /// Reports what the last layout left out.
    fn report_layout_limits(&mut self, diagnostics: &mut Vec<StyleDiagnostic>) {
        if self.boxes.too_deep {
            let message = format!(
                "elements nested deeper than {MAX_BOX_DEPTH} levels (inline-block and inline-flex boxes counting as two) get no box"
            );
            self.report(message, diagnostics);
        }
        if self.boxes.out_of_steps {
            let message = format!(
                "layout computed {MAX_LAYOUT_STEPS} boxes: the remaining boxes get zero size"
            );
            self.report(message, diagnostics);
        }
        let mut inline_roots = self.boxes.boxes.iter().filter_map(|b| b.inline.as_ref());
        if inline_roots.any(|inline| inline.crowded) {
            let message = format!(
                "inline content with more than {MAX_INLINE_SPANS} elements and texts lays out the rest in the style around it, without boxes of their own"
            );
            self.report(message, diagnostics);
        }
    }
}
