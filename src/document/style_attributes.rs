//! The parsed `style` attributes of a document's elements.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use crate::{
    Dirt, Dom, Location, NodeId,
    css::{DeclarationBlock, parse_declarations},
    style::{Report, StyleOrigin, index::mentions_viewport_units},
};

/// The parsed `style` attributes, by element.
///
/// An attribute is parsed again only if its text changed.
pub(super) struct StyleAttributes {
    parsed: HashMap<NodeId, StyleAttribute>,
    /// The elements whose attribute may hold a viewport unit.
    with_viewport_units: HashSet<NodeId>,
    /// Where the attributes start in the source that the document was parsed
    /// from. An entry goes once its attribute is parsed or changed.
    locations: HashMap<NodeId, Location>,
}

/// A `style` attribute as written and parsed.
pub(super) struct StyleAttribute {
    pub(super) text: Arc<str>,
    pub(super) block: DeclarationBlock,
}

impl StyleAttributes {
    /// No parsed attributes yet. They start at `locations` in the source.
    pub(super) fn new(locations: Vec<(NodeId, Location)>) -> StyleAttributes {
        StyleAttributes {
            parsed: HashMap::new(),
            with_viewport_units: HashSet::new(),
            locations: locations.into_iter().collect(),
        }
    }

    /// The attribute of `node`.
    pub(super) fn get(&self, node: NodeId) -> Option<&StyleAttribute> {
        self.parsed.get(&node)
    }

    /// The declarations of the attribute of `node`.
    pub(super) fn declarations(&self, node: NodeId) -> Option<&DeclarationBlock> {
        self.get(node).map(|attribute| &attribute.block)
    }

    /// Whether an attribute may hold a viewport unit.
    pub(super) fn mention_viewport_units(&self) -> bool {
        !self.with_viewport_units.is_empty()
    }

    /// How many attributes are kept, and how many of them may hold a viewport
    /// unit.
    #[cfg(test)]
    pub(super) fn sizes(&self) -> (usize, usize) {
        (self.parsed.len(), self.with_viewport_units.len())
    }

    /// Forgets the attribute of `node`, which left the tree.
    pub(super) fn remove(&mut self, node: NodeId) {
        self.parsed.remove(&node);
        self.with_viewport_units.remove(&node);
        self.locations.remove(&node);
    }

    /// Parses the attributes of all elements of `dom`, except those whose text
    /// did not change.
    ///
    /// `dirty` lists what changed. A changed attribute is not where the source
    /// has it any more.
    pub(super) fn parse_all(
        &mut self,
        dom: &Dom,
        dirty: &[(NodeId, Dirt)],
        report: &mut Report<'_>,
    ) {
        for (node, dirt) in dirty {
            if dirt.contains(Dirt::STYLE) {
                self.locations.remove(node);
            }
        }
        let mut old = std::mem::take(&mut self.parsed);
        self.with_viewport_units.clear();
        for node in dom.descendants(dom.root()) {
            if let Some(text) = dom.attribute(node, "style") {
                self.parse(node, text, old.remove(&node), report);
            }
        }
    }

    /// Brings the attributes up to date after a change, with the same result
    /// as [`parse_all`](Self::parse_all).
    ///
    /// `dirty` lists what changed, and `moved` the elements that came into the
    /// tree, with their subtrees.
    pub(super) fn update(
        &mut self,
        dom: &Dom,
        dirty: &[(NodeId, Dirt)],
        moved: &[NodeId],
        report: &mut Report<'_>,
    ) {
        let changed = dirty
            .iter()
            .filter(|(_, dirt)| dirt.contains(Dirt::STYLE))
            .map(|&(node, _)| node);
        let came = moved
            .iter()
            .flat_map(|&node| std::iter::once(node).chain(dom.descendants(node)));
        for node in changed.chain(came) {
            let old = self.parsed.remove(&node);
            match dom.attribute(node, "style") {
                Some(text) => self.parse(node, text, old, report),
                None => {
                    self.with_viewport_units.remove(&node);
                }
            }
        }
    }

    /// Stores the attribute `text` of `node`. `old` is the attribute it had,
    /// which stays if its text is the same.
    ///
    /// The diagnostics of an attribute that is parsed for the first time are
    /// located in the source, those of a changed one from 1:1.
    fn parse(
        &mut self,
        node: NodeId,
        text: &str,
        old: Option<StyleAttribute>,
        report: &mut Report<'_>,
    ) {
        let attribute = match old {
            Some(old) if *old.text == *text => old,
            _ => {
                let location = self.locations.remove(&node).unwrap_or(Location::START);
                let (block, diagnostics) = parse_declarations(text, location);
                for diagnostic in diagnostics {
                    let origin = StyleOrigin::StyleAttribute(node);
                    report(origin, diagnostic.location, diagnostic.message);
                }
                StyleAttribute {
                    text: Arc::from(text),
                    block,
                }
            }
        };
        if mentions_viewport_units(&attribute.text) {
            self.with_viewport_units.insert(node);
        } else {
            self.with_viewport_units.remove(&node);
        }
        self.parsed.insert(node, attribute);
    }
}
