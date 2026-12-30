//! Styling: [`Document::update_styles`] computes the styles that a change
//! affects, and what it leaves for layout and paint to redo.

use std::collections::HashSet;

use super::{Document, diagnostics::Collector};
use crate::{
    Dirt, Dom, NodeId,
    css::{PseudoElement, SheetEntry},
    limits::{MAX_ANIMATIONS, MAX_GENERATED_TEXT, MAX_IMAGES, MAX_KEYFRAMES_RULES, MAX_NODES},
    style::{
        ComputedStyle, StyleDiagnostic, Styler, Styles,
        index::RuleIndex,
        invalidate::{self, Changes, Damage, Marks, Restyler},
    },
};

impl Document {
    /// Sets the author stylesheets, in cascade order, as
    /// [`expand_sheets`](crate::css::expand_sheets) gives them.
    ///
    /// Diagnostics that were returned before are returned again if the new
    /// sheets have them too.
    pub fn set_sheets(&mut self, sheets: Vec<SheetEntry>) {
        self.sheets = Some(sheets);
        self.reported.clear();
    }

    /// The computed style of the element `node`, as of the last
    /// [`update_styles`](Self::update_styles).
    pub fn style(&self, node: NodeId) -> Option<&ComputedStyle> {
        // `styles` does not check which tree a node is of.
        if !self.dom.owns(node) {
            return None;
        }
        self.styles.get(node, None)
    }

    /// The computed style of the pseudo-element `pseudo` of the element
    /// `node`, as of the last [`update_styles`](Self::update_styles).
    ///
    /// `None` unless a rule gives the pseudo-element `content`, because it has
    /// no box then.
    pub fn pseudo_style(&self, node: NodeId, pseudo: PseudoElement) -> Option<&ComputedStyle> {
        if !self.dom.owns(node) {
            return None;
        }
        self.styles.get(node, Some(pseudo))
    }

    /// Computes the styles that the changes since the last call affect, and
    /// does nothing if there are none.
    ///
    /// Every element is styled again after new sheets, a new scale, a new
    /// size that viewport units or `@media` queries read, and after more than
    /// [`MAX_NODES`] nodes were removed or moved.
    ///
    /// Returns the diagnostics that were not returned before, at most
    /// [`MAX_DIAGNOSTICS`](crate::limits::MAX_DIAGNOSTICS). If there were
    /// more, the last one says so. A document that returned a few times that
    /// many also says so, and then leaves new ones out until the sheets are
    /// set again.
    pub fn update_styles(&mut self) -> Vec<StyleDiagnostic> {
        let has_new_sheets = self.index_new_sheets();
        self.drop_unlisted_styles();
        self.follow_new_viewport_size();
        let samples_motions = self.start_motion_pass();
        if !self.needs_styling(samples_motions) {
            return Vec::new();
        }
        self.follow_changed_tree();

        let mut collector = Collector::new(std::mem::take(&mut self.reported));
        if has_new_sheets {
            self.report_left_out_keyframes(&mut collector);
        }
        self.drop_gone_nodes();
        self.restyle(samples_motions, &mut collector);
        self.cut_generated_text(&mut collector);
        self.list_images(&mut collector);
        self.bound_changes();
        self.dom.clear_dirt();
        self.queue_motion_events();
        self.interaction.changes_cleared();
        let (diagnostics, reported) = collector.finish();
        self.reported = reported;
        diagnostics
    }

    /// Indexes the rules of new sheets. Returns whether there were any.
    fn index_new_sheets(&mut self) -> bool {
        let Some(sheets) = self.sheets.take() else {
            return false;
        };
        self.index = RuleIndex::new(&sheets);
        self.restyle_all = true;
        true
    }

    /// Drops all styles if the tree no longer lists which nodes were freed or
    /// moved. Without an old style, every element is styled and boxed as a new
    /// one.
    fn drop_unlisted_styles(&mut self) {
        if !self.dom.unlisted() {
            return;
        }
        self.styles = Styles::default();
        self.styles.other_files = true;
        self.restyle_all = true;
        let dom = &self.dom;
        self.motions.retain(|owner| dom.is_connected(owner.node()));
    }

    /// Decides again which `@media` conditions apply if the viewport has a new
    /// size.
    fn follow_new_viewport_size(&mut self) {
        if !std::mem::take(&mut self.viewport_resized) {
            return;
        }
        let has_flipped = self.index.activate(&self.viewport);
        // The index comes last, because it reads all its declarations to
        // answer.
        self.restyle_all = self.restyle_all
            || has_flipped
            || self.attributes.mention_viewport_units()
            || self.index.viewport_units();
    }

    /// Sets the animations to the scene time. Returns whether some run and the
    /// time is a new one, so that they must be sampled.
    fn start_motion_pass(&mut self) -> bool {
        let samples = self.clock.scene != self.sampled_at && self.motions.is_animating();
        self.sampled_at = self.clock.scene;
        self.motions.now = self.clock.scene.as_secs_f64();
        self.motions.generation += 1;
        self.motions.entered.clear();
        self.motions.unanimated.clear();
        samples
    }

    fn needs_styling(&self, samples_motions: bool) -> bool {
        self.restyle_all
            || self.dom.is_dirty()
            || self.styles.other_files
            || !self.parts_changed.is_empty()
            || samples_motions
    }

    /// Brings what refers to elements up to date with the changed tree.
    fn follow_changed_tree(&mut self) {
        // The focused element may not be focusable any more.
        self.interaction.restyled = true;
        self.interaction.tree_changed(&self.dom);
        self.drop_detached_active();
        self.note_changed_textarea();
        if self
            .debug_highlight
            .is_some_and(|(node, _)| !self.dom.is_connected(node))
        {
            self.set_debug_highlight(None);
        }
    }

    /// Asks for the caret to be revealed if the focused textarea has another
    /// value than it shows. Rust and bindings can change the value without an
    /// editing key.
    fn note_changed_textarea(&mut self) {
        if self.caret_stale {
            return;
        }
        let Some(field) = self.focused() else {
            return;
        };
        if !self.multiline(field) || !self.dom.dirt(field).contains(Dirt::CONTROL) {
            return;
        }
        let has_placeholder = self
            .pseudo_style(field, PseudoElement::Placeholder)
            .is_some();
        let shown = if has_placeholder {
            Some("")
        } else {
            self.style(field).and_then(ComputedStyle::control_text)
        };
        self.caret_stale = self.dom.value(field).as_deref() != shown;
    }

    fn report_left_out_keyframes(&self, collector: &mut Collector) {
        if let Some((origin, location)) = self.index.keyframes_left_out {
            let message = format!(
                "a document takes at most {MAX_KEYFRAMES_RULES} `@keyframes` rules: \
                 the rest is left out"
            );
            collector.report()(origin, location, message);
        }
    }

    /// Forgets what is kept for the nodes that were removed or moved out of
    /// the tree.
    fn drop_gone_nodes(&mut self) {
        let dom = &self.dom;
        for &node in dom.removed() {
            // The scrollbars of the viewport may have the style of this one,
            // if it was the body.
            if self.styles.bars(node).is_some()
                && let Some(html) = dom.document_element()
            {
                self.parts_changed.push(html);
            }
            self.styles.remove(node);
            self.attributes.remove(node);
            self.scrollbar_parts.remove(&node);
            self.motions.remove(node);
            self.slider_parts.remove(&node);
        }
        // A subtree out of the tree gets no dirt. If it comes back, it is
        // styled as a new one.
        for &node in dom.moved() {
            if dom.contains(node) && !dom.is_connected(node) {
                for gone in std::iter::once(node).chain(dom.descendants(node)) {
                    self.styles.remove(gone);
                    self.attributes.remove(gone);
                    self.motions.remove(gone);
                }
            }
        }
    }

    /// Styles the elements that a change affects, or all of them if that is
    /// asked for or the last pass ran out of steps.
    fn restyle(&mut self, samples_motions: bool, collector: &mut Collector) {
        let is_full = self.restyle_all || self.out_of_steps;
        if is_full {
            self.index.activate(&self.viewport);
        }
        let mut marks = self.mark_changes(is_full, collector);
        let mut resampled = HashSet::new();
        if is_full {
            marks = whole_document(&self.dom);
        } else if samples_motions {
            resampled = self.mark_animated(&mut marks);
        }

        let dom = &self.dom;
        let root = dom.document_element();
        let attribute = |node: NodeId| self.attributes.declarations(node);
        let new_styler = |styles: &Styles| {
            let mut styler = Styler::new(
                dom,
                &self.index,
                &attribute,
                &self.viewport,
                &self.source_locations,
                styles,
            );
            styler.parts = Some(&self.scrollbar_parts);
            styler.sliders = Some(&self.slider_parts);
            styler
        };
        let mut styler = new_styler(&self.styles);
        Restyler {
            dom,
            root,
            styles: &mut self.styles,
            styler: &mut styler,
            marks,
            motions: &mut self.motions,
            resample: &resampled,
            report: &mut collector.report(),
            changes: &mut self.changes,
        }
        .run();
        if styler.exhausted() && !is_full {
            // A new document would run out of steps too, but at another
            // element. So every element is styled again.
            self.work.styled += styler.styled;
            styler = new_styler(&self.styles);
            Restyler {
                dom,
                root,
                styles: &mut self.styles,
                styler: &mut styler,
                marks: whole_document(dom),
                motions: &mut self.motions,
                resample: &HashSet::new(),
                report: &mut collector.report(),
                changes: &mut self.changes,
            }
            .run();
        }

        self.work.styled += styler.styled;
        self.work.animated += std::mem::take(&mut self.motions.sampled);
        if std::mem::take(&mut self.motions.left_out) {
            collector.add_about_document(format!(
                "a document runs at most {MAX_ANIMATIONS} animations at once, transitions included: the others do not start"
            ));
        }
        self.restyle_all = false;
        self.motions.loaded = true;
        self.out_of_steps = styler.exhausted();
        styler.finish(&mut collector.report());
    }

    /// Lists the elements that the changes of the tree and of scrollbar and
    /// slider parts make style again, and brings the `style` attributes up to
    /// date.
    fn mark_changes(&mut self, is_full: bool, collector: &mut Collector) -> Marks {
        let dom = &self.dom;
        let dirty = invalidate::dirty_nodes(dom);
        // Moves of earlier passes may still wait for a layout.
        let earlier_moves = self.changes.moved.len();
        let mut marks =
            invalidate::marks(dom, &dirty, &self.index, &self.styles, &mut self.changes);
        for node in self.parts_changed.drain(..) {
            if dom.is_connected(node) && dom.tag(node).is_some() {
                marks.entry(node).or_insert(false);
            }
        }
        let mut report = collector.report();
        if is_full {
            self.attributes.parse_all(dom, &dirty, &mut report);
        } else {
            let moved = &self.changes.moved[earlier_moves..];
            self.attributes.update(dom, &dirty, moved, &mut report);
        }
        marks
    }

    /// Marks the elements that are animated. Returns those that did not change
    /// themselves, so that they need no cascade.
    fn mark_animated(&self, marks: &mut Marks) -> HashSet<NodeId> {
        let mut resampled = HashSet::new();
        for node in self.motions.live_nodes() {
            if !marks.contains_key(&node) && self.dom.tag(node).is_some() {
                marks.insert(node, false);
                resampled.insert(node);
            }
        }
        resampled
    }

    /// Cuts the text of the pseudo-elements after [`MAX_GENERATED_TEXT`].
    fn cut_generated_text(&mut self, collector: &mut Collector) {
        let cut = self.styles.cut_generated_text(&self.dom);
        if cut.is_empty() {
            return;
        }
        // The next change decides again which text is left out.
        self.out_of_steps = true;
        let damaged = cut.into_iter().map(|owner| (owner, Damage::Boxes));
        self.changes.damaged.extend(damaged);
        collector.add_about_document(format!(
            "the pseudo-elements of the document generate more than {MAX_GENERATED_TEXT} bytes of text: the last ones are left out"
        ));
    }

    /// Lists the images again if a style names other files than before.
    fn list_images(&mut self, collector: &mut Collector) {
        if !std::mem::take(&mut self.styles.other_files) {
            return;
        }
        self.image_sizes_changed = true;
        let changed = std::mem::take(&mut self.styles.other_sources);
        if self.images.update(&self.dom, &self.styles, changed) {
            collector.add_about_document(format!(
                "the document uses more than {MAX_IMAGES} images: the last ones paint nothing"
            ));
        }
    }

    /// Replaces a long list of changes by one at the root, which boxes
    /// everything again. Without this, the list would grow without a bound if
    /// the document is styled many times without a layout.
    fn bound_changes(&mut self) {
        if self.changes.len() > MAX_NODES {
            self.changes = Changes {
                children: vec![self.dom.root()],
                ..Changes::default()
            };
        }
    }
}

/// Marks every element.
fn whole_document(dom: &Dom) -> Marks {
    dom.document_element()
        .into_iter()
        .map(|root| (root, true))
        .collect()
}
