//! [`Owner`]: what a box, a piece of inline content or a paint item belongs
//! to. Together, the owners form a tree like that of the nodes, with the
//! pseudo-elements and the generated texts in it.

use std::fmt;

use crate::{
    ControlKind, Dom, NodeId, NodeKind,
    css::{PseudoElement, values::Appearance},
    limits::MAX_NODES,
    style::{ComputedStyle, Styles, is_img},
};

/// A node of a [`Dom`], a pseudo-element of an element, or the generated text
/// in a pseudo-element.
// The part is in the bits of the index from `PART_SHIFT` on. This keeps an
// owner small, and every paint item and inline item holds one.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Owner(NodeId);

/// The first bit of the part. The bits below it hold the index of the node.
const PART_SHIFT: u32 = 24;
const _: () = assert!(MAX_NODES < 1 << PART_SHIFT);

/// Which part of its node an [`Owner`] is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    /// The node itself.
    Node,
    /// A pseudo-element of the element.
    Pseudo(PseudoElement),
    /// The text that a pseudo-element of the element holds.
    Text(PseudoElement),
    /// The text that a text field or a select shows.
    Value,
    /// The underlines below the composing text of a text field.
    Composition,
}

/// What an [`Owner`] is to the boxes around it.
pub(crate) enum OwnerKind<'a> {
    Element,
    Text(&'a str),
}

impl From<NodeId> for Owner {
    fn from(node: NodeId) -> Owner {
        Owner::new(node, Part::Node)
    }
}

impl fmt::Debug for Owner {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{:?} of {:?}", self.part(), self.node())
    }
}

impl Owner {
    fn new(node: NodeId, part: Part) -> Owner {
        let bits = match part {
            Part::Node => 0,
            Part::Pseudo(PseudoElement::Before) => 1,
            Part::Pseudo(PseudoElement::After) => 2,
            Part::Text(PseudoElement::Before) => 3,
            Part::Text(PseudoElement::After) => 4,
            // The box of a scrollbar belongs to its track, because a hit on
            // either is a hit on the track. Scrollbar parts hold no text.
            Part::Pseudo(PseudoElement::Scrollbar | PseudoElement::ScrollbarTrack)
            | Part::Text(PseudoElement::Scrollbar | PseudoElement::ScrollbarTrack) => 5,
            Part::Pseudo(PseudoElement::ScrollbarThumb)
            | Part::Text(PseudoElement::ScrollbarThumb) => 6,
            Part::Pseudo(PseudoElement::ScrollbarCorner)
            | Part::Text(PseudoElement::ScrollbarCorner) => 7,
            // Control parts hold no text.
            Part::Pseudo(PseudoElement::ProgressBar) | Part::Text(PseudoElement::ProgressBar) => 8,
            Part::Pseudo(PseudoElement::ProgressValue)
            | Part::Text(PseudoElement::ProgressValue) => 9,
            Part::Value => 10,
            Part::Pseudo(PseudoElement::Placeholder) => 11,
            Part::Text(PseudoElement::Placeholder) => 12,
            Part::Pseudo(PseudoElement::SliderTrack) | Part::Text(PseudoElement::SliderTrack) => 13,
            Part::Pseudo(PseudoElement::SliderThumb) | Part::Text(PseudoElement::SliderThumb) => 14,
            // The selection holds no text of its own.
            Part::Pseudo(PseudoElement::Selection) | Part::Text(PseudoElement::Selection) => 15,
            Part::Pseudo(PseudoElement::Picker) | Part::Text(PseudoElement::Picker) => 16,
            Part::Pseudo(PseudoElement::PickerIcon) => 17,
            Part::Text(PseudoElement::PickerIcon) => 18,
            Part::Pseudo(PseudoElement::Checkmark) => 19,
            Part::Text(PseudoElement::Checkmark) => 20,
            Part::Composition => 21,
        };
        Owner(node.with_index(node.index() as u32 | bits << PART_SHIFT))
    }

    fn part(self) -> Part {
        match self.0.index() >> PART_SHIFT {
            0 => Part::Node,
            1 => Part::Pseudo(PseudoElement::Before),
            2 => Part::Pseudo(PseudoElement::After),
            3 => Part::Text(PseudoElement::Before),
            4 => Part::Text(PseudoElement::After),
            5 => Part::Pseudo(PseudoElement::ScrollbarTrack),
            6 => Part::Pseudo(PseudoElement::ScrollbarThumb),
            7 => Part::Pseudo(PseudoElement::ScrollbarCorner),
            8 => Part::Pseudo(PseudoElement::ProgressBar),
            9 => Part::Pseudo(PseudoElement::ProgressValue),
            11 => Part::Pseudo(PseudoElement::Placeholder),
            12 => Part::Text(PseudoElement::Placeholder),
            13 => Part::Pseudo(PseudoElement::SliderTrack),
            14 => Part::Pseudo(PseudoElement::SliderThumb),
            15 => Part::Pseudo(PseudoElement::Selection),
            16 => Part::Pseudo(PseudoElement::Picker),
            17 => Part::Pseudo(PseudoElement::PickerIcon),
            18 => Part::Text(PseudoElement::PickerIcon),
            19 => Part::Pseudo(PseudoElement::Checkmark),
            20 => Part::Text(PseudoElement::Checkmark),
            21 => Part::Composition,
            _ => Part::Value,
        }
    }

    /// The node, or the element that the pseudo-element belongs to.
    pub fn node(self) -> NodeId {
        self.0
            .with_index(self.0.index() as u32 & ((1 << PART_SHIFT) - 1))
    }

    /// The pseudo-element it is or is in, if any.
    pub fn pseudo(self) -> Option<PseudoElement> {
        match self.part() {
            Part::Node | Part::Value | Part::Composition => None,
            Part::Pseudo(pseudo) | Part::Text(pseudo) => Some(pseudo),
        }
    }

    /// The text that the text field or select `node` shows.
    pub(crate) fn value_of(node: NodeId) -> Owner {
        Owner::new(node, Part::Value)
    }

    /// The underlines below the composing text of the text field `node`.
    pub(crate) fn composition_of(node: NodeId) -> Owner {
        Owner::new(node, Part::Composition)
    }

    /// The pseudo-element `pseudo` of the element `node`.
    pub(crate) fn pseudo_of(node: NodeId, pseudo: PseudoElement) -> Owner {
        Owner::new(node, Part::Pseudo(pseudo))
    }

    /// The element or pseudo-element whose style it has, as [`Styles::get`]
    /// takes it. It is none for generated text.
    pub(crate) fn styled(self) -> Option<(NodeId, Option<PseudoElement>)> {
        (!matches!(self.part(), Part::Text(_) | Part::Value | Part::Composition))
            .then_some((self.node(), self.pseudo()))
    }

    /// A key to sort owners by. It differs between any two owners of a tree.
    pub(crate) fn key(self) -> (usize, u32) {
        (self.0.index(), self.0.generation())
    }

    /// The owner around it.
    pub(crate) fn parent(self, dom: &Dom) -> Option<Owner> {
        match self.part() {
            Part::Node => dom.parent(self.node()).map(Owner::from),
            Part::Pseudo(PseudoElement::ProgressValue) => {
                Some(Owner::pseudo_of(self.node(), PseudoElement::ProgressBar))
            }
            Part::Pseudo(PseudoElement::SliderThumb) => {
                Some(Owner::pseudo_of(self.node(), PseudoElement::SliderTrack))
            }
            Part::Pseudo(_) | Part::Value | Part::Composition => Some(self.node().into()),
            Part::Text(pseudo) => Some(Owner::pseudo_of(self.node(), pseudo)),
        }
    }

    /// The element or pseudo-element that it is, or that it is a text of.
    pub(crate) fn element(self, dom: &Dom) -> Option<Owner> {
        match self.part() {
            Part::Node if dom.tag(self.node()).is_none() => self.parent(dom),
            Part::Text(pseudo) => Some(Owner::pseudo_of(self.node(), pseudo)),
            Part::Value | Part::Composition => Some(self.node().into()),
            _ => Some(self),
        }
    }

    /// What it is, unless it is a node that makes no boxes.
    pub(crate) fn kind<'a>(self, dom: &'a Dom, styles: &'a Styles) -> Option<OwnerKind<'a>> {
        match self.part() {
            Part::Node => match dom.kind(self.node())? {
                NodeKind::Text(text) => Some(OwnerKind::Text(text)),
                NodeKind::Element { .. } => Some(OwnerKind::Element),
                _ => None,
            },
            Part::Pseudo(_) => Some(OwnerKind::Element),
            Part::Composition => None,
            Part::Text(_) | Part::Value => self.text(dom, styles).map(OwnerKind::Text),
        }
    }

    /// The text it is, if it is one.
    pub(crate) fn text<'a>(self, dom: &'a Dom, styles: &'a Styles) -> Option<&'a str> {
        match self.part() {
            Part::Node => dom.text(self.node()),
            Part::Pseudo(_) | Part::Composition => None,
            // A placeholder holds the text that its field shows.
            Part::Text(PseudoElement::Placeholder) | Part::Value => {
                styles.get(self.node(), None)?.control_text()
            }
            Part::Text(pseudo) => styles.get(self.node(), Some(pseudo))?.generated_text(),
        }
    }

    /// Its tag, if it is an element of the tree.
    pub(crate) fn tag(self, dom: &Dom) -> Option<&str> {
        match self.part() {
            Part::Node => dom.tag(self.node()),
            _ => None,
        }
    }

    /// Whether it is an `<img>`.
    pub(crate) fn is_img(self, dom: &Dom) -> bool {
        self.part() == Part::Node && is_img(dom, self.node())
    }

    /// The pseudo-element `pseudo` of the element, if its style generates a
    /// box.
    fn generated(self, styles: &Styles, pseudo: PseudoElement) -> Option<Owner> {
        styles
            .generates(self.node(), pseudo)
            .then_some(Owner::pseudo_of(self.node(), pseudo))
    }

    /// The first of what its boxes hold.
    pub(crate) fn first_child(self, dom: &Dom, styles: &Styles) -> Option<Owner> {
        match self.part() {
            Part::Node => match dom.control_kind(self.node()) {
                // An option in an open picker shows its checkmark first.
                Some(ControlKind::Option)
                    if styles
                        .get(self.node(), Some(PseudoElement::Checkmark))
                        .is_some_and(ComputedStyle::generates) =>
                {
                    Some(Owner::pseudo_of(self.node(), PseudoElement::Checkmark))
                }
                None | Some(ControlKind::Button | ControlKind::Option | ControlKind::Label) => self
                    .generated(styles, PseudoElement::Before)
                    .or_else(|| self.after_before(dom, styles)),
                Some(kind) => self.control_child(kind, styles),
            },
            // The picker holds the select's options.
            Part::Pseudo(PseudoElement::Picker) => dom.first_child(self.node()).map(Owner::from),
            Part::Pseudo(PseudoElement::ProgressBar) => {
                Some(Owner::pseudo_of(self.node(), PseudoElement::ProgressValue))
            }
            // A slider's parts are laid out and painted by the slider's own
            // code, not as boxes.
            Part::Pseudo(
                PseudoElement::ProgressValue
                | PseudoElement::SliderTrack
                | PseudoElement::SliderThumb,
            ) => None,
            Part::Pseudo(pseudo) => Some(Owner::new(self.node(), Part::Text(pseudo))),
            Part::Text(_) | Part::Value | Part::Composition => None,
        }
    }

    /// The first of what the boxes of a form control of the kind `kind` hold.
    ///
    /// - A text field or a select holds the text that it shows.
    /// - A progress bar without its default look holds its bar.
    /// - A checkbox or radio without its default look holds its `::before` or
    ///   `::after`.
    fn control_child(self, kind: ControlKind, styles: &Styles) -> Option<Owner> {
        let node = self.node();
        let appearance = styles.get(node, None)?.rare.appearance;
        match kind {
            ControlKind::Text | ControlKind::Textarea | ControlKind::Password => {
                let placeholder = PseudoElement::Placeholder;
                Some(match styles.get(node, Some(placeholder)) {
                    Some(_) => Owner::pseudo_of(node, placeholder),
                    None => Owner::value_of(node),
                })
            }
            ControlKind::Select => Some(Owner::value_of(node)),
            ControlKind::Progress if appearance == Appearance::None => {
                let bar = PseudoElement::ProgressBar;
                styles
                    .get(node, Some(bar))
                    .map(|_| Owner::pseudo_of(node, bar))
            }
            ControlKind::Checkbox | ControlKind::Radio if appearance == Appearance::None => self
                .generated(styles, PseudoElement::Before)
                .or_else(|| self.generated(styles, PseudoElement::After)),
            _ => None,
        }
    }

    /// What comes after the `::before` of the element: its first child, or
    /// else its `::after`.
    fn after_before(self, dom: &Dom, styles: &Styles) -> Option<Owner> {
        match dom.first_child(self.node()) {
            Some(child) => Some(child.into()),
            None => self.generated(styles, PseudoElement::After),
        }
    }

    /// The next of what the boxes of its parent hold.
    pub(crate) fn next_sibling(self, dom: &Dom, styles: &Styles) -> Option<Owner> {
        match self.part() {
            Part::Node => match dom.next_sibling(self.node()) {
                Some(next) => Some(next.into()),
                // The last child of a select ends its picker.
                None if dom.parent(self.node()).is_some_and(|parent| {
                    dom.control_kind(parent) == Some(ControlKind::Select)
                }) =>
                {
                    None
                }
                None if styles.has_pseudo() => {
                    Owner::from(dom.parent(self.node())?).generated(styles, PseudoElement::After)
                }
                None => None,
            },
            Part::Pseudo(PseudoElement::Checkmark) => Owner::from(self.node())
                .generated(styles, PseudoElement::Before)
                .or_else(|| Owner::from(self.node()).after_before(dom, styles)),
            Part::Pseudo(PseudoElement::Before) => match dom.control_kind(self.node()) {
                // A checkbox or radio holds no children between them.
                Some(ControlKind::Checkbox | ControlKind::Radio) => {
                    Owner::from(self.node()).generated(styles, PseudoElement::After)
                }
                _ => Owner::from(self.node()).after_before(dom, styles),
            },
            // A select with `appearance: base-select` shows its icon after
            // its label.
            Part::Value => styles
                .get(self.node(), Some(PseudoElement::PickerIcon))
                .map(|_| Owner::pseudo_of(self.node(), PseudoElement::PickerIcon)),
            Part::Pseudo(_) | Part::Text(_) | Part::Composition => None,
        }
    }

    /// What its boxes hold, from first to last.
    pub(crate) fn children<'a>(
        self,
        dom: &'a Dom,
        styles: &'a Styles,
    ) -> impl Iterator<Item = Owner> + 'a {
        std::iter::successors(self.first_child(dom, styles), move |child| {
            child.next_sibling(dom, styles)
        })
    }
}
