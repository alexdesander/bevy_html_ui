//! Which elements a change of the tree makes style again.

use std::collections::{HashMap, HashSet};

use super::Changes;
use crate::{
    Dirt, Dom, ElementState, NodeId,
    css::{CompoundPosition, SelectorFeatures},
    style::{
        Styles,
        img::{ATTRIBUTES, is_img},
        index::{Candidate, RuleIndex},
    },
};

/// The elements to style again, each with whether its whole subtree is too.
pub(crate) type Marks = HashMap<NodeId, bool>;

/// The nodes of `dom` that changed themselves, each with what changed. They
/// are found from the document node down, along [`Dirt::DESCENDANT`].
pub(crate) fn dirty_nodes(dom: &Dom) -> Vec<(NodeId, Dirt)> {
    let mut found = Vec::new();
    let mut stack = vec![dom.root()];
    while let Some(node) = stack.pop() {
        let dirt = dom.dirt(node);
        if dirt.intersects(
            Dirt::TEXT
                | Dirt::ATTRIBUTE
                | Dirt::CLASS
                | Dirt::STATE
                | Dirt::CHILDREN
                | Dirt::STYLE
                | Dirt::CONTROL,
        ) {
            found.push((node, dirt));
        }
        if dirt.contains(Dirt::DESCENDANT) {
            stack.extend(dom.children(node));
        }
    }
    found
}

/// The elements that the changes `dirty` of `dom` make style again, given the
/// selectors of `index` and the styles before the change. Notes in `changes`
/// the nodes whose children or text changed.
///
/// | Change | Styled again |
/// | --- | --- |
/// | class, id, or an attribute that a selector tests | the element with its subtree, and its later siblings if a selector has a sibling combinator |
/// | state flags | the elements with a selector that tests one of these flags, on the element itself or on an ancestor or sibling that can match |
/// | `style` or `lang` attribute, form control, `src` and size of an `<img>` | the element alone |
/// | children | the new children with their subtrees; the whole subtree of the node if a selector has a structural pseudo-class; all children if one has a sibling combinator |
/// | text | as for the children of its parent, but only if a selector has `:empty` |
///
/// `:focus-within` needs no rule of its own: it tests a flag that the
/// ancestors of the focused element have.
pub(crate) fn marks(
    dom: &Dom,
    dirty: &[(NodeId, Dirt)],
    index: &RuleIndex,
    styles: &Styles,
    changes: &mut Changes,
) -> Marks {
    let tested = nodes_with_tested_attribute(dom, index);
    let own = nodes_with_own_attribute(dom);
    let mut marker = Marker {
        dom,
        index,
        styles,
        marks: Marks::new(),
        candidates: Vec::new(),
    };
    for &(node, dirt) in dirty {
        if dirt.contains(Dirt::TEXT) {
            changes.texts.push(node);
            marker.text_changed(node);
            continue;
        }
        let has_tested_attribute = dirt.contains(Dirt::ATTRIBUTE)
            && tested.as_ref().is_none_or(|nodes| nodes.contains(&node));
        let may_match_others = dirt.contains(Dirt::CLASS) || has_tested_attribute;
        if may_match_others {
            marker.mark_with_later_siblings(node);
        }
        if dirt.contains(Dirt::STATE) {
            let flags = dom.changed_state(node);
            if !may_match_others {
                marker.state_changed(node, flags);
            }
            marker.look_changed(node, flags);
        }
        if dirt.intersects(Dirt::STYLE | Dirt::CONTROL) || own.contains(&node) {
            marker.mark(node, false);
        }
        if dirt.contains(Dirt::CHILDREN) {
            changes.children.push(node);
            marker.children_changed(node, &mut changes.moved);
        }
    }
    marker.marks
}

/// The nodes with a changed attribute that a selector tests, or none if any
/// attribute may have changed.
fn nodes_with_tested_attribute(dom: &Dom, index: &RuleIndex) -> Option<HashSet<NodeId>> {
    let changed = dom.changed_attributes()?.iter();
    let tested = changed.filter(|(_, name)| name == "id" || index.attributes.contains(name));
    Some(tested.map(|&(node, _)| node).collect())
}

/// The nodes with a changed attribute that sets something on the element
/// itself.
fn nodes_with_own_attribute(dom: &Dom) -> HashSet<NodeId> {
    let changed = dom.changed_attributes().unwrap_or_default().iter();
    let own = changed.filter(|(node, name)| {
        name == "lang" || is_img(dom, *node) && ATTRIBUTES.contains(&name.as_str())
    });
    own.map(|&(node, _)| node).collect()
}

/// Collects the marks, one change at a time.
struct Marker<'m> {
    dom: &'m Dom,
    index: &'m RuleIndex,
    styles: &'m Styles,
    marks: Marks,
    /// A buffer for [`RuleIndex::tests_state`].
    candidates: Vec<Candidate>,
}

impl Marker<'_> {
    fn selectors_have(&self, feature: SelectorFeatures) -> bool {
        self.index.features.contains(feature)
    }

    /// Marks the element `node`, with its subtree if `subtree` is set. The
    /// document node stands for the root element with its subtree. Other
    /// nodes are ignored.
    fn mark(&mut self, node: NodeId, subtree: bool) {
        if node == self.dom.root() {
            if let Some(element) = self.dom.document_element() {
                self.marks.insert(element, true);
            }
        } else if self.dom.tag(node).is_some() {
            *self.marks.entry(node).or_insert(false) |= subtree;
        }
    }

    /// Marks the element `node` with its subtree, and so its later siblings if
    /// a selector has a sibling combinator.
    fn mark_with_later_siblings(&mut self, node: NodeId) {
        self.mark(node, true);
        if self.selectors_have(SelectorFeatures::SIBLINGS) {
            let mut next = self.dom.next_sibling(node);
            while let Some(sibling) = next {
                self.mark(sibling, true);
                next = self.dom.next_sibling(sibling);
            }
        }
    }

    fn text_changed(&mut self, text: NodeId) {
        // Only `:empty` reads text.
        if self.selectors_have(SelectorFeatures::EMPTY)
            && let Some(parent) = self.dom.parent(text)
        {
            self.mark_with_later_siblings(parent);
        }
    }

    /// Marks the elements whose selectors test one of `flags`, which changed
    /// on the element `node`.
    fn state_changed(&mut self, node: NodeId, flags: ElementState) {
        if !self.selectors_have(SelectorFeatures::STATE) || flags.is_empty() {
            return;
        }
        let (dom, index) = (self.dom, self.index);
        self.mark_if_tested(node, node, flags, CompoundPosition::Subject);
        if index
            .states
            .at(CompoundPosition::Ancestor)
            .intersects(flags)
        {
            for below in dom.descendants(node) {
                self.mark_if_tested(below, node, flags, CompoundPosition::Ancestor);
            }
        }
        if index.states.at(CompoundPosition::Sibling).intersects(flags) {
            let mut next = dom.next_sibling(node);
            while let Some(sibling) = next {
                for below in std::iter::once(sibling).chain(dom.descendants(sibling)) {
                    self.mark_if_tested(below, node, flags, CompoundPosition::Sibling);
                }
                next = dom.next_sibling(sibling);
            }
        }
    }

    /// Marks the element `node` if one of its selectors tests one of `flags`
    /// of the element `changed` at `position`.
    fn mark_if_tested(
        &mut self,
        node: NodeId,
        changed: NodeId,
        flags: ElementState,
        position: CompoundPosition,
    ) {
        if self.dom.tag(node).is_some()
            && self.index.tests_state(
                self.dom,
                node,
                changed,
                flags,
                position,
                &mut self.candidates,
            )
        {
            self.mark(node, false);
        }
    }

    /// Marks the control `node` if its default look shows one of `flags`,
    /// which changed.
    fn look_changed(&mut self, node: NodeId, flags: ElementState) {
        let shown = ElementState::HOVER | ElementState::ACTIVE | ElementState::FOCUS_VISIBLE;
        let style = self.styles.of(node);
        let control = style.and_then(|style| style.rare.control.as_ref());
        if flags.intersects(shown) && control.is_some_and(|look| look.default_look) {
            self.mark(node, false);
        }
    }

    /// Marks what the changed list of children of `node` affects, and adds
    /// the children that are new under it to `moved`.
    fn children_changed(&mut self, node: NodeId, moved: &mut Vec<NodeId>) {
        if self.selectors_have(SelectorFeatures::STRUCTURAL) {
            // The siblings are affected too, as in `:empty + p`.
            self.mark_with_later_siblings(node);
        }
        let dom = self.dom;
        for child in dom.children(node) {
            let is_new =
                dom.tag(child).is_some() && self.styles.parent_of(child) != Some(Some(node));
            if is_new {
                moved.push(child);
            }
            if is_new || self.selectors_have(SelectorFeatures::SIBLINGS) {
                self.mark(child, true);
            }
        }
    }
}
