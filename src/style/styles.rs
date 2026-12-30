//! The computed styles of a document, as the last styling pass left them.

use std::{collections::HashMap, sync::Arc};

use super::{ComputedStyle, Owner};
use crate::{Dom, ImageSource, NodeId, css::PseudoElement, limits::MAX_GENERATED_TEXT};

/// The computed styles of a document's elements and pseudo-elements.
///
/// The styles of elements are stored by node index, because layout and paint
/// read one per box. Those of pseudo-elements are in maps, because few
/// elements have them.
#[derive(Default)]
pub(crate) struct Styles {
    /// By node index.
    elements: Vec<Option<StyledElement>>,
    /// The styles of `::before` and `::after`.
    pseudo: HashMap<(NodeId, PseudoElement), ComputedStyle>,
    /// The styles of the parts of controls, such as `::-webkit-progress-bar`.
    parts: HashMap<(NodeId, PseudoElement), ComputedStyle>,
    /// By scroll container, the styles of its scrollbars, if they are styled.
    bars: HashMap<NodeId, Box<BarStyles>>,
    /// How many bytes of text the pseudo-elements generate.
    generated: usize,
    /// Whether the styles may name other image files than when this flag was
    /// last cleared.
    pub(crate) other_files: bool,
    /// The `<img>`s whose `src` names another image than their old style did,
    /// each with the old image, since this list was last taken.
    pub(crate) other_sources: Vec<(NodeId, Arc<ImageSource>)>,
}

/// The style of one element, and what it was computed for.
struct StyledElement {
    /// The generation of the node. A newer node can reuse the index.
    generation: u32,
    /// The parent the element had when it was styled.
    parent: Option<NodeId>,
    style: ComputedStyle,
}

impl StyledElement {
    fn is_of(&self, node: NodeId) -> bool {
        self.generation == node.generation()
    }
}

/// The styles of the scrollbar parts of one scroll container.
///
/// They exist only where a `::-webkit-scrollbar` rule matches, because
/// Chromium styles the parts only then.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct BarStyles {
    /// The styles of `::-webkit-scrollbar`, `-track` and `-thumb`, for the
    /// horizontal scrollbar and then for the vertical one.
    ///
    /// The two scrollbars differ because `:hover` and `:active` follow the
    /// parts of each one.
    pub(crate) axes: [[ComputedStyle; 3]; 2],
    /// The style of `::-webkit-scrollbar-corner`.
    pub(crate) corner: ComputedStyle,
}

impl BarStyles {
    /// The style of the part `pseudo` of the scrollbar along `axis`: 0 for
    /// the horizontal one, 1 for the vertical one.
    pub(crate) fn part(&self, axis: usize, pseudo: PseudoElement) -> Option<&ComputedStyle> {
        let index = match pseudo {
            PseudoElement::Scrollbar => 0,
            PseudoElement::ScrollbarTrack => 1,
            PseudoElement::ScrollbarThumb => 2,
            PseudoElement::ScrollbarCorner => return Some(&self.corner),
            _ => return None,
        };
        self.axes.get(axis).map(|styles| &styles[index])
    }

    fn all(&self) -> impl Iterator<Item = &ComputedStyle> {
        self.axes.iter().flatten().chain([&self.corner])
    }
}

/// Reading.
impl Styles {
    /// The style of the element `node`, or of its pseudo-element `pseudo`.
    ///
    /// For a scrollbar part, this is the part of the vertical scrollbar.
    #[inline]
    pub(crate) fn get(
        &self,
        node: NodeId,
        pseudo: Option<PseudoElement>,
    ) -> Option<&ComputedStyle> {
        match pseudo {
            None => self.element(node).map(|element| &element.style),
            Some(pseudo) if pseudo.is_scrollbar() => self.bars(node)?.part(1, pseudo),
            Some(pseudo) if pseudo.is_control_part() => self.parts.get(&(node, pseudo)),
            Some(pseudo) => self.pseudo.get(&(node, pseudo)),
        }
    }

    #[inline]
    fn element(&self, node: NodeId) -> Option<&StyledElement> {
        let element = self.elements.get(node.index())?.as_ref()?;
        element.is_of(node).then_some(element)
    }

    /// The style of `owner`, if it has one of its own.
    #[inline]
    pub(crate) fn of(&self, owner: impl Into<Owner>) -> Option<&ComputedStyle> {
        let (node, pseudo) = owner.into().styled()?;
        self.get(node, pseudo)
    }

    /// The styles of the element `node` and of all its pseudo-elements.
    pub(crate) fn with_pseudo(&self, node: NodeId) -> impl Iterator<Item = &ComputedStyle> {
        let pseudo = PseudoElement::GENERATED
            .into_iter()
            .filter(|_| self.has_pseudo())
            .filter_map(move |pseudo| self.get(node, Some(pseudo)));
        let bars = self.bars(node).into_iter().flat_map(BarStyles::all);
        let parts = PseudoElement::CONTROL_PARTS
            .into_iter()
            .filter(|_| !self.parts.is_empty())
            .filter_map(move |pseudo| self.parts.get(&(node, pseudo)));
        self.get(node, None)
            .into_iter()
            .chain(pseudo)
            .chain(bars)
            .chain(parts)
    }

    /// The parent that the element `node` was styled under, if it has a style.
    pub(crate) fn parent_of(&self, node: NodeId) -> Option<Option<NodeId>> {
        self.element(node).map(|element| element.parent)
    }

    /// The styles of the scrollbar parts of the element `node`, if it is a
    /// scroll container with styled scrollbars.
    #[inline]
    pub(crate) fn bars(&self, node: NodeId) -> Option<&BarStyles> {
        if self.bars.is_empty() {
            return None;
        }
        self.bars.get(&node).map(|bars| &**bars)
    }

    /// Whether a scroll container has styled scrollbars.
    #[inline]
    pub(crate) fn has_bars(&self) -> bool {
        !self.bars.is_empty()
    }

    /// Whether a `::before` or `::after` has a style.
    #[inline]
    pub(crate) fn has_pseudo(&self) -> bool {
        !self.pseudo.is_empty()
    }

    /// Whether the pseudo-element `pseudo` of the element `node` has boxes.
    #[inline]
    pub(crate) fn generates(&self, node: NodeId, pseudo: PseudoElement) -> bool {
        self.has_pseudo()
            && self
                .get(node, Some(pseudo))
                .is_some_and(ComputedStyle::generates)
    }

    /// The number of styles, with the scrollbar parts of an element counted
    /// as one.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.elements.iter().flatten().count()
            + self.pseudo.len()
            + self.bars.len()
            + self.parts.len()
    }
}

/// Storing. Each method returns the style that was there before.
impl Styles {
    /// Stores the style of the element `node`, which was styled under
    /// `parent`.
    pub(crate) fn insert(
        &mut self,
        node: NodeId,
        parent: Option<NodeId>,
        style: ComputedStyle,
    ) -> Option<ComputedStyle> {
        let index = node.index();
        if index >= self.elements.len() {
            self.elements.resize_with(index + 1, || None);
        }
        let slot = &mut self.elements[index];
        let old = slot.as_ref().filter(|element| element.is_of(node));
        let old = old.map(|element| &element.style);
        if let Some(source) = old.and_then(ComputedStyle::source)
            && style.source() != Some(source)
        {
            self.other_sources.push((node, source.clone()));
        }
        self.other_files |= brings_other_files(old, &style);
        slot.replace(StyledElement {
            generation: node.generation(),
            parent,
            style,
        })
        .filter(|element| element.is_of(node))
        .map(|element| element.style)
    }

    /// Stores the style of the `::before` or `::after` of the element `node`,
    /// or that it has none.
    pub(super) fn set_pseudo(
        &mut self,
        node: NodeId,
        pseudo: PseudoElement,
        style: Option<ComputedStyle>,
    ) -> Option<ComputedStyle> {
        let text_bytes = |style: &Option<ComputedStyle>| {
            let text = style.as_ref().and_then(ComputedStyle::generated_text);
            text.map_or(0, str::len)
        };
        let new_bytes = text_bytes(&style);
        let key = (node, pseudo);
        let old = match style {
            Some(style) => {
                self.other_files |= brings_other_files(self.pseudo.get(&key), &style);
                self.pseudo.insert(key, style)
            }
            None => {
                let old = self.pseudo.remove(&key);
                self.other_files |= old.as_ref().is_some_and(ComputedStyle::names_files);
                old
            }
        };
        // Add before subtracting: the sum holds the bytes of the old style.
        self.generated = self.generated + new_bytes - text_bytes(&old);
        old
    }

    /// Stores the style of the control part `pseudo` of the element `node`,
    /// or that it has none.
    pub(super) fn set_part(
        &mut self,
        node: NodeId,
        pseudo: PseudoElement,
        style: Option<ComputedStyle>,
    ) -> Option<ComputedStyle> {
        let key = (node, pseudo);
        let old = match style {
            Some(style) => {
                self.other_files |= brings_other_files(self.parts.get(&key), &style);
                self.parts.insert(key, style)
            }
            None => self.parts.remove(&key),
        };
        self.other_files |= old.as_ref().is_some_and(ComputedStyle::names_files);
        old
    }

    /// Stores the styles of the scrollbar parts of the element `node`, or
    /// that it has none.
    pub(super) fn set_bars(
        &mut self,
        node: NodeId,
        bars: Option<BarStyles>,
    ) -> Option<Box<BarStyles>> {
        let names_files = |bars: &BarStyles| bars.all().any(ComputedStyle::names_files);
        let old = match bars {
            Some(bars) => {
                self.other_files |= names_files(&bars)
                    || self.bars.get(&node).is_some_and(|old| {
                        let mut pairs = old.all().zip(bars.all());
                        pairs.any(|(old, new)| old.names_other_files(new))
                    });
                self.bars.insert(node, Box::new(bars))
            }
            None => self.bars.remove(&node),
        };
        self.other_files |= old.as_deref().is_some_and(names_files);
        old
    }

    /// Forgets all styles of the element `node`, which left the tree.
    pub(crate) fn remove(&mut self, node: NodeId) {
        if let Some(slot) = self.elements.get_mut(node.index())
            && let Some(element) = slot.take_if(|element| element.is_of(node))
        {
            self.other_files |= element.style.names_files();
        }
        if self.has_pseudo() {
            for pseudo in PseudoElement::GENERATED {
                self.set_pseudo(node, pseudo, None);
            }
        }
        if self.has_bars() {
            self.set_bars(node, None);
        }
        if !self.parts.is_empty() {
            for pseudo in PseudoElement::CONTROL_PARTS {
                self.set_part(node, pseudo, None);
            }
        }
    }

    /// Takes away the generated text past the first [`MAX_GENERATED_TEXT`]
    /// bytes, in tree order, and returns the pseudo-elements that lost their
    /// text.
    pub(crate) fn cut_generated_text(&mut self, dom: &Dom) -> Vec<Owner> {
        if self.generated <= MAX_GENERATED_TEXT {
            return Vec::new();
        }
        let mut cut = Vec::new();
        let mut total = 0;
        let mut stack = vec![Owner::from(dom.root())];
        while let Some(owner) = stack.pop() {
            let Some(pseudo) = owner.pseudo() else {
                // The children of an element are between its `::before` and
                // its `::after`.
                let node = owner.node();
                let first = stack.len();
                stack.push(Owner::pseudo_of(node, PseudoElement::Before));
                stack.extend(dom.children(node).map(Owner::from));
                stack.push(Owner::pseudo_of(node, PseudoElement::After));
                stack[first..].reverse();
                continue;
            };
            let Some(style) = self.pseudo.get_mut(&(owner.node(), pseudo)) else {
                continue;
            };
            let Some(bytes) = style.generated_text().map(str::len) else {
                continue;
            };
            if total + bytes <= MAX_GENERATED_TEXT {
                total += bytes;
                continue;
            }
            // Leave out everything after this one too, even if it would fit:
            // what stays is then the start of the whole text.
            total = MAX_GENERATED_TEXT;
            self.other_files |= style.names_files();
            style.generate_nothing();
            self.generated -= bytes;
            cut.push(owner);
        }
        cut
    }
}

/// Whether the style `new` names other image files than `old`, the style it
/// replaces, if there is one.
fn brings_other_files(old: Option<&ComputedStyle>, new: &ComputedStyle) -> bool {
    match old {
        Some(old) => old.names_other_files(new),
        None => new.names_files(),
    }
}
