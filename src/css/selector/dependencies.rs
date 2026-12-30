//! What a selector depends on, so that a change of an element can find the
//! elements to style again without matching every selector.

use std::iter;

use super::{Combinator, Component, PseudoElement, Selector};
use crate::{Dom, ElementState, NodeId, dom::bit_set};

bit_set! {
    /// What a match of a selector depends on besides the tags, ids and classes
    /// of the element and its ancestors.
    pub SelectorFeatures {
        /// A `+` or `~` combinator, which depends on earlier siblings.
        SIBLINGS = 0;
        /// A pseudo-class that counts siblings or children, such as
        /// `:first-child`, `:nth-of-type()` or `:empty`.
        STRUCTURAL = 1;
        /// A pseudo-class that reads [`ElementState`], such as `:hover`.
        STATE = 2;
        /// An attribute selector.
        ATTRIBUTES = 3;
        /// `:empty`, which also reads text. It comes with
        /// [`STRUCTURAL`](Self::STRUCTURAL).
        EMPTY = 4;
    }
}

/// Where a compound is in its selector, seen from the element that the selector
/// styles.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CompoundPosition {
    /// The compound of the styled element. A change of a flag that it tests
    /// restyles the element itself.
    Subject,
    /// A compound reached through a descendant or child combinator. A change
    /// restyles descendants.
    Ancestor,
    /// A compound reached through a sibling combinator. A change restyles later
    /// siblings and their descendants.
    Sibling,
}

/// The state flags that a selector tests, by the position of the compound that
/// tests them. [`Selector::state_positions`] finds them.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct StatePositions([ElementState; 3]);

impl StatePositions {
    /// The flags at `position`.
    #[inline]
    pub(crate) fn at(self, position: CompoundPosition) -> ElementState {
        self.0[position as usize]
    }

    fn add(&mut self, position: CompoundPosition, flags: ElementState) {
        self.0[position as usize] |= flags;
    }

    /// Adds the flags of `other`, each at its position.
    pub(crate) fn merge(&mut self, other: Self) {
        for (flags, more) in self.0.iter_mut().zip(other.0) {
            *flags |= more;
        }
    }

    /// The flags at any position.
    fn all(self) -> ElementState {
        let [subject, ancestor, sibling] = self.0;
        subject | ancestor | sibling
    }
}

/// Where a rule index files a selector, from [`Selector::bucket`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Bucket<'a> {
    Id(&'a str),
    Class(&'a str),
    Type(&'a str),
    Universal,
}

impl Component {
    /// The state flags that the component itself tests.
    fn state_flags(&self) -> ElementState {
        match self {
            Component::State(flags) => *flags,
            Component::FocusWithin => ElementState::FOCUS_WITHIN,
            Component::Enabled => ElementState::DISABLED,
            Component::ReadOnly => ElementState::READ_WRITE,
            _ => ElementState::empty(),
        }
    }

    /// The selectors that the component holds: those of `:not()`, `:is()` and
    /// `:where()`.
    fn nested(&self) -> &[Selector] {
        match self {
            Component::Not(list) | Component::Is(list) => list.selectors(),
            _ => &[],
        }
    }
}

impl Selector {
    /// Calls `attribute` with the name, in lowercase, of each attribute that
    /// the selector tests, also inside `:not()`, `:is()` and `:where()`.
    pub(crate) fn dependencies(&self, attribute: &mut dyn FnMut(&str)) {
        for component in &self.components {
            if let Component::Attribute(selector) = component {
                attribute(&selector.name);
            }
            for selector in component.nested() {
                selector.dependencies(attribute);
            }
        }
    }

    /// The compounds from the rightmost one on, each with its position.
    fn compounds(&self) -> impl Iterator<Item = (CompoundPosition, &[Component])> {
        let mut position = CompoundPosition::Subject;
        let mut rest = Some(&self.components[..]);
        iter::from_fn(move || {
            let components = rest?;
            let combinator = components
                .iter()
                .enumerate()
                .find_map(|(index, component)| match component {
                    Component::Combinator(combinator) => Some((index, *combinator)),
                    _ => None,
                });
            let Some((end, combinator)) = combinator else {
                rest = None;
                return Some((position, components));
            };
            let compound = (position, &components[..end]);
            position = match combinator {
                Combinator::Descendant | Combinator::Child => CompoundPosition::Ancestor,
                Combinator::NextSibling | Combinator::LaterSibling => CompoundPosition::Sibling,
            };
            rest = Some(&components[end + 1..]);
            Some(compound)
        })
    }

    /// The compound of the element that the selector styles.
    fn subject(&self) -> impl Iterator<Item = &Component> {
        self.components
            .iter()
            .take_while(|component| !matches!(component, Component::Combinator(_)))
    }

    /// The state flags that the selector tests, by position.
    pub(crate) fn state_positions(&self) -> StatePositions {
        let mut found = StatePositions::default();
        // `:hover` and `:active` of a part of a control are those of its
        // element.
        if self.pseudo.is_some_and(PseudoElement::is_control_part) {
            found.add(CompoundPosition::Subject, self.part_states);
        }
        for (position, compound) in self.compounds() {
            for component in compound {
                found.add(position, component.state_flags());
                for selector in component.nested() {
                    let nested = selector.state_positions();
                    if position == CompoundPosition::Subject {
                        found.merge(nested);
                    } else {
                        // The nested positions are relative to this compound,
                        // so seen from the subject they may be either.
                        found.add(CompoundPosition::Ancestor, nested.all());
                        found.add(CompoundPosition::Sibling, nested.all());
                    }
                }
            }
        }
        found
    }

    /// Whether the selector may start or stop matching when the flags `flags`
    /// of the element `changed` change, because of a compound at `position`.
    ///
    /// This is so if a compound at `position`, which must not be
    /// [`CompoundPosition::Subject`], tests one of the flags, and its
    /// type, id and classes match `changed`. For a flag tested inside `:not()`
    /// or `:is()` of a compound other than the subject's, it is always assumed.
    pub(crate) fn may_follow_state_of(
        &self,
        dom: &Dom,
        changed: NodeId,
        flags: ElementState,
        position: CompoundPosition,
    ) -> bool {
        let tests = |component: &Component| component.state_flags().intersects(flags);
        let nested_tests = |component: &Component| {
            let mut nested = component.nested().iter();
            nested.any(|selector| selector.state_positions().all().intersects(flags))
        };
        let fits = |component: &Component| match component {
            Component::Type(tag) => dom.tag(changed) == Some(tag.as_str()),
            Component::Id(id) => dom.id(changed) == Some(id.as_str()),
            Component::Class(class) => dom.has_class(changed, class),
            _ => true,
        };
        for (at, compound) in self.compounds() {
            if at != CompoundPosition::Subject && compound.iter().any(nested_tests) {
                return true;
            }
            if at == position && compound.iter().any(tests) && compound.iter().all(fits) {
                return true;
            }
        }
        // The compounds inside `:not()` and `:is()` of the subject are at
        // positions relative to the subject too.
        self.subject()
            .flat_map(Component::nested)
            .any(|selector| selector.may_follow_state_of(dom, changed, flags, position))
    }

    /// What an element must have to match: the id of the rightmost compound, or
    /// else one of its classes, or else its type.
    pub(crate) fn bucket(&self) -> Bucket<'_> {
        let mut bucket = Bucket::Universal;
        for component in self.subject() {
            bucket = match (component, bucket) {
                (Component::Id(id), _) => return Bucket::Id(id),
                (Component::Class(class), Bucket::Universal | Bucket::Type(_)) => {
                    Bucket::Class(class)
                }
                (Component::Type(tag), Bucket::Universal) => Bucket::Type(tag),
                (_, bucket) => bucket,
            };
        }
        bucket
    }
}
