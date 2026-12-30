//! Sorts the content of a block container into blocks and runs of inline
//! content, before any boxes are made.

use crate::{
    Dom, Owner,
    css::values::{Display, Position, WhiteSpace},
    layout::boxes::SplitElement,
    style::{ComputedStyle, OwnerKind, Styles},
};

/// A piece of the content of a block container.
pub(super) enum Piece {
    /// A block-level element in flow, or an absolutely positioned one that is
    /// not in a run.
    Block(BlockPiece),
    /// A run of inline content that renders something.
    Inline(Vec<Pending>),
}

pub(super) struct BlockPiece {
    pub(super) node: Owner,
    pub(super) depth: usize,
    /// The index in the split chain of the innermost inline element that it
    /// splits or is in.
    pub(super) split: Option<u32>,
}

/// An item of inline content whose boxes do not exist yet.
#[derive(Clone, Copy)]
pub(super) enum Pending {
    /// The start of an inline element. False for a part of it that follows a
    /// block inside it.
    Open(Owner, bool),
    /// The end of an inline element. False for a part of it that a block
    /// inside it follows.
    Close(Owner, bool),
    Text(Owner),
    Br(Owner),
    /// An atomic inline, with its depth.
    Atomic(Owner, usize),
    /// An absolutely positioned element, with its depth and what is in
    /// [`BlockPiece::split`].
    Absolute(Owner, usize, Option<u32>),
}

/// The content of the block container `node`, whose children are at `depth`.
///
/// Blocks inside inline elements split those, as CSS 2 section 9.2.1.1 says.
/// The split elements are added to `chain`.
pub(super) fn block_content(
    dom: &Dom,
    styles: &Styles,
    node: Owner,
    depth: usize,
    chain: &mut Vec<SplitElement>,
) -> Vec<Piece> {
    let mut gatherer = Gatherer {
        dom,
        styles,
        node,
        depth,
        chain,
        pieces: Vec::new(),
        run: Vec::new(),
        renders: false,
        open: Vec::new(),
        next: vec![node.first_child(dom, styles)],
    };
    gatherer.gather();
    gatherer.close_run();
    gatherer.pieces
}

/// An inline element around the current position, with its index in the split
/// chain once a block splits it.
struct OpenElement {
    element: Owner,
    split: Option<u32>,
}

/// Goes through the content of a block container in tree order, down into its
/// inline elements.
struct Gatherer<'a> {
    dom: &'a Dom,
    styles: &'a Styles,
    node: Owner,
    /// The depth of the children of `node`.
    depth: usize,
    chain: &'a mut Vec<SplitElement>,
    pieces: Vec<Piece>,
    /// The run of inline content that the current position is in.
    run: Vec<Pending>,
    /// Whether the run renders something: text that is not all collapsible
    /// white space, an inline element, an atomic inline or a `<br>`.
    renders: bool,
    /// The inline elements around the current position, outermost first.
    open: Vec<OpenElement>,
    /// The next child to visit in `node` and in each of `open`.
    next: Vec<Option<Owner>>,
}

impl Gatherer<'_> {
    fn gather(&mut self) {
        while let Some(slot) = self.next.last_mut() {
            let Some(child) = *slot else {
                self.next.pop();
                if let Some(open) = self.open.pop() {
                    self.run.push(Pending::Close(open.element, true));
                }
                continue;
            };
            *slot = child.next_sibling(self.dom, self.styles);
            match child.kind(self.dom, self.styles) {
                Some(OwnerKind::Text(text)) => {
                    self.run.push(Pending::Text(child));
                    self.renders |= text_renders(text, self.white_space());
                }
                Some(OwnerKind::Element) => {
                    if let Some(style) = self.styles.of(child) {
                        self.element(child, style);
                    }
                }
                None => {}
            }
        }
    }

    /// The `white-space` at the current position.
    fn white_space(&self) -> WhiteSpace {
        let parent = self.open.last().map_or(self.node, |open| open.element);
        self.styles
            .of(parent)
            .map_or(WhiteSpace::Normal, |style| style.white_space)
    }

    fn element(&mut self, node: Owner, style: &ComputedStyle) {
        let depth = self.depth + self.open.len();
        if matches!(style.position, Position::Absolute | Position::Fixed) {
            if style.display != Display::None {
                let split = self.open.last().and_then(|open| open.split);
                self.run.push(Pending::Absolute(node, depth, split));
            }
            return;
        }
        match style.display {
            Display::None => {}
            Display::Inline if node.tag(self.dom) == Some("br") => {
                self.run.push(Pending::Br(node));
                self.renders = true;
            }
            Display::Inline if !node.is_img(self.dom) && !style.is_atomic_inline() => {
                self.run.push(Pending::Open(node, true));
                self.renders = true;
                self.open.push(OpenElement {
                    element: node,
                    split: None,
                });
                self.next.push(node.first_child(self.dom, self.styles));
            }
            Display::Inline | Display::InlineBlock | Display::InlineFlex => {
                self.run.push(Pending::Atomic(node, depth));
                self.renders = true;
            }
            Display::Block | Display::Flex => self.block(node, depth),
        }
    }

    /// Adds a block. The open inline elements end before it and go on after
    /// it.
    fn block(&mut self, node: Owner, depth: usize) {
        let split = self.split_open_elements();
        for open in self.open.iter().rev() {
            self.run.push(Pending::Close(open.element, false));
        }
        self.close_run();
        self.pieces
            .push(Piece::Block(BlockPiece { node, depth, split }));
        for open in &self.open {
            self.run.push(Pending::Open(open.element, false));
        }
    }

    /// Adds the open inline elements to the split chain. Returns the index of
    /// the innermost one.
    ///
    /// Each is added once, however many blocks it holds, so that the chain
    /// stays in proportion to the document.
    fn split_open_elements(&mut self) -> Option<u32> {
        let mut parent = None;
        for open in &mut self.open {
            let index = *open.split.get_or_insert_with(|| {
                self.chain.push(SplitElement {
                    element: open.element,
                    parent,
                });
                (self.chain.len() - 1) as u32
            });
            parent = Some(index);
        }
        parent
    }

    /// Ends the current run. Of a run that renders nothing, only the
    /// absolutely positioned elements remain, as blocks.
    fn close_run(&mut self) {
        let run = std::mem::take(&mut self.run);
        if std::mem::take(&mut self.renders) {
            self.pieces.push(Piece::Inline(run));
            return;
        }
        for item in run {
            if let Pending::Absolute(node, depth, split) = item {
                self.pieces
                    .push(Piece::Block(BlockPiece { node, depth, split }));
            }
        }
    }
}

/// The white space that `white-space` may collapse: spaces, tabs and line
/// breaks.
pub(super) fn is_white_space(char: char) -> bool {
    matches!(char, ' ' | '\t' | '\n' | '\r')
}

/// Whether a text renders anything. White space that collapses away does not.
fn text_renders(text: &str, white_space: WhiteSpace) -> bool {
    match white_space {
        WhiteSpace::Normal | WhiteSpace::Nowrap => !text.chars().all(is_white_space),
        // Line breaks are kept.
        WhiteSpace::PreLine => !text.chars().all(|char| matches!(char, ' ' | '\t')),
        WhiteSpace::Pre | WhiteSpace::PreWrap => !text.is_empty(),
    }
}
