//! A random document with everything that random changes to it need.

use super::{random_dom::*, random_sheets::Sheets, *};
use crate::{ImageId, ImageState};

/// What a random sequence did so far. A failure prints it.
pub(super) struct Log {
    seed: u64,
    changes: Vec<String>,
}

impl Log {
    pub(super) fn new(seed: u64) -> Log {
        Log {
            seed,
            changes: Vec::new(),
        }
    }

    pub(super) fn add(&mut self, change: String) {
        self.changes.push(change);
    }

    /// `error` with the seed and the changes before it.
    pub(super) fn failure(&self, error: String) -> String {
        format!(
            "seed {}, after\n  {}\n{error}",
            self.seed,
            self.changes.join("\n  ")
        )
    }
}

/// A random document under random changes.
pub(super) struct RandomRun {
    pub(super) random: Random,
    pub(super) document: Document,
    pub(super) fonts: TestFonts,
    /// The sheets that the document has.
    pub(super) sheets: Vec<SheetEntry>,
    /// The sheets that it may get.
    sets: Sheets,
    /// An element outside the tree, where nodes wait to come back.
    pub(super) holder: NodeId,
    pub(super) log: Log,
}

impl RandomRun {
    /// The document that `random` gives, updated once. `extra` is one more
    /// sheet for it. A failure names `seed`.
    pub(super) fn new(seed: u64, mut random: Random, extra: Option<SheetEntry>) -> RandomRun {
        let mut fonts = TestFonts::ahem();
        let sets = Sheets::new();
        let mut sheets = sets.pick(&mut random);
        sheets.extend(extra);
        let mut dom = random_dom(&mut random);
        let holder = dom.create_element("div").unwrap();
        let mut document = Document::new(dom);
        document.set_sheets(sheets.clone());
        document.set_viewport(VIEWPORTS[random.below(VIEWPORTS.len())]);
        document.update(&mut fonts.env());
        RandomRun {
            random,
            document,
            fonts,
            sheets,
            sets,
            holder,
            log: Log::new(seed),
        }
    }

    /// Updates the document as [`checked_update`] does.
    pub(super) fn checked_update(&mut self) -> Result<(), String> {
        checked_update(&mut self.document, &mut self.fonts).map_err(|error| self.log.failure(error))
    }

    /// Updates the document as [`checked_update`] does and compares it with a
    /// new one.
    pub(super) fn compared_update(&mut self) -> Result<(), String> {
        self.checked_update()?;
        compare(&self.document, &self.sheets, &mut self.fonts)
            .map_err(|error| self.log.failure(error))
    }

    /// Gives each image a random state, or leaves it.
    pub(super) fn change_image_states(&mut self, random: &mut Random) {
        let used: Vec<ImageId> = self.document.images().map(|image| image.id).collect();
        for id in used {
            let state = match random.below(6) {
                0 => ImageState::Failed,
                1 => ImageState::Loading,
                2 => ImageState::Loaded {
                    width: random.below(30) as u32,
                    height: random.below(30) as u32,
                },
                _ => continue,
            };
            self.document.set_image(id, state);
            self.log.add(format!("{id:?} is {state:?}"));
        }
    }

    /// Runs a part of an update, or mostly nothing.
    pub(super) fn update_partly(&mut self) {
        match self.random.below(8) {
            0 => {
                self.document.update_styles();
                self.log.add(String::from("update styles"));
            }
            1 => {
                self.document.update_layout(&mut self.fonts.env());
                self.log.add(String::from("update layout"));
            }
            _ => {}
        }
    }

    /// Sets one to three random texts.
    pub(super) fn change_texts(&mut self) {
        let dom = self.document.dom_mut();
        for _ in 0..1 + self.random.below(3) {
            let texts: Vec<NodeId> = dom
                .descendants(dom.root())
                .filter(|&node| dom.text(node).is_some())
                .collect();
            let Some(&text) = texts.get(self.random.below(texts.len())) else {
                return;
            };
            let content = self.random.pick(TEXTS);
            dom.set_text(text, content).unwrap();
            self.log.add(format!("set text of {text:?} to {content:?}"));
        }
    }

    /// Makes one random change to the document, its sheets or the fonts.
    pub(super) fn mutate(&mut self) {
        let nodes = body_nodes(self.document.dom());
        let elements = elements(self.document.dom(), self.holder);
        let change = if self.random.below(16) == 0 {
            self.scroll(&nodes, &elements)
        } else {
            match self.random.below(30) {
                19 | 20 => {
                    let viewport = VIEWPORTS[self.random.below(VIEWPORTS.len())];
                    self.document.set_viewport(viewport);
                    Some(format!("viewport {viewport:?}"))
                }
                21 | 22 => {
                    self.sheets = self.sets.pick(&mut self.random);
                    self.document.set_sheets(self.sheets.clone());
                    Some(format!("{} sheets", self.sheets.len()))
                }
                23 => {
                    self.fonts.generation += 1;
                    Some(String::from("new font generation"))
                }
                kind => TreeChange {
                    random: &mut self.random,
                    dom: self.document.dom_mut(),
                    holder: self.holder,
                    nodes,
                    elements,
                }
                .make(kind),
            }
        };
        self.log
            .add(change.unwrap_or_else(|| String::from("nothing to change")));
    }

    /// Scrolls from Rust, sometimes a node that is no scroll container.
    fn scroll(&mut self, nodes: &[NodeId], elements: &[NodeId]) -> Option<String> {
        let document = &mut self.document;
        let random = &mut self.random;
        let mut scrollers: Vec<NodeId> = elements
            .iter()
            .chain(nodes)
            .copied()
            .filter(|&node| document.scroll_range(node).is_some())
            .collect();
        scrollers.extend(document.scroller());
        let &node = scrollers
            .get(random.below(scrollers.len()))
            .or(nodes.first())?;
        let offsets = [0.0, 3.0, 7.5, 40.0, -5.0, 1e30, f32::INFINITY, f32::NAN];
        let mut offset = || offsets[random.below(offsets.len())];
        let (x, y) = (offset(), offset());
        match random.below(3) {
            0 => document.scroll_by(node, x, y),
            1 => document.scroll_into_view(node),
            _ => document.scroll_to(node, x, y),
        }
        Some(format!("scroll {node:?} to or by {x} {y}, or into view"))
    }
}

/// One random change to a tree.
struct TreeChange<'a> {
    random: &'a mut Random,
    dom: &'a mut Dom,
    holder: NodeId,
    /// The nodes in the body.
    nodes: Vec<NodeId>,
    /// The elements that may change, see [`elements`].
    elements: Vec<NodeId>,
}

impl TreeChange<'_> {
    /// Makes the change `kind`, a number below 30, and returns what it did.
    /// `None` if the tree has nothing to change this way.
    fn make(mut self, kind: usize) -> Option<String> {
        match kind {
            0..=2 => Some(insert(self.random, self.dom)),
            3 | 4 => self.move_node(),
            5 | 6 => {
                let node = self.any_node()?;
                self.dom.remove(node);
                Some(format!("remove {node:?}"))
            }
            7..=9 => self.set_text(),
            10..=12 => {
                let node = self.any_element()?;
                let class = self.random.pick(CLASSES);
                Some(toggle_class(self.dom, node, class))
            }
            13 => self.change_attribute(),
            14..=16 => self.change_style(),
            17 | 18 => self.toggle_state(),
            24 => {
                let node = self.any_node()?;
                let result = self.dom.append_child(self.holder, node);
                Some(format!("take {node:?} out of the tree: {result:?}"))
            }
            25 | 26 => self.bring_back(),
            27 => self.set_text_content(),
            _ => self.toggle_root_class(),
        }
    }

    fn any_node(&mut self) -> Option<NodeId> {
        let index = self.random.below(self.nodes.len());
        self.nodes.get(index).copied()
    }

    fn any_element(&mut self) -> Option<NodeId> {
        let index = self.random.below(self.elements.len());
        self.elements.get(index).copied()
    }

    fn move_node(&mut self) -> Option<String> {
        let node = self.any_node()?;
        let (parent, before) = place(self.random, self.dom);
        let result = self.dom.insert_before(parent, node, before);
        Some(format!(
            "move {node:?} into {parent:?} before {before:?}: {result:?}"
        ))
    }

    /// Puts a node that waits in the holder back into the tree.
    fn bring_back(&mut self) -> Option<String> {
        let dom = &mut *self.dom;
        let waiting: Vec<NodeId> = dom.descendants(self.holder).collect();
        let &node = waiting.get(self.random.below(waiting.len()))?;
        let parents = containers(dom);
        let parent = parents[self.random.below(parents.len())];
        let result = dom.insert_before(parent, node, dom.first_child(parent));
        Some(format!("bring {node:?} back into {parent:?}: {result:?}"))
    }

    fn set_text(&mut self) -> Option<String> {
        let dom = &mut *self.dom;
        let texts: Vec<NodeId> = self
            .nodes
            .iter()
            .copied()
            .filter(|&node| dom.text(node).is_some())
            .collect();
        let &text = texts.get(self.random.below(texts.len()))?;
        let content = self.random.pick(TEXTS);
        dom.set_text(text, content).unwrap();
        Some(format!("set text of {text:?} to {content:?}"))
    }

    fn set_text_content(&mut self) -> Option<String> {
        // The root element keeps its head and body.
        let node = self
            .any_element()
            .filter(|&node| Some(node) != self.dom.document_element())?;
        let content = self.random.pick(TEXTS);
        let result = self.dom.set_text_content(node, content);
        Some(format!(
            "set text content of {node:?} to {content:?}: {result:?}"
        ))
    }

    fn change_attribute(&mut self) -> Option<String> {
        let node = self.any_element()?;
        let name = self.random.pick(&["data-x", "title", "id"]);
        if self.random.below(3) == 0 {
            self.dom.remove_attribute(node, name).unwrap();
            return Some(format!("remove {name} of {node:?}"));
        }
        let value = self.random.pick(&["1", "2", "k"]);
        self.dom.set_attribute(node, name, value).unwrap();
        Some(format!("set {name} of {node:?} to {value}"))
    }

    fn change_style(&mut self) -> Option<String> {
        let node = self.any_element()?;
        let (property, values) = STYLES[self.random.below(STYLES.len())];
        if self.random.below(4) == 0 {
            self.dom.remove_style_property(node, property).unwrap();
            return Some(format!("remove style {property} of {node:?}"));
        }
        let value = self.random.pick(values);
        Some(set_style(self.dom, node, property, value))
    }

    fn toggle_state(&mut self) -> Option<String> {
        let node = self.any_element()?;
        let state = [
            ElementState::HOVER,
            ElementState::FOCUS,
            ElementState::FOCUS_WITHIN,
        ][self.random.below(3)];
        let on = !self.dom.state(node).contains(state);
        self.dom.set_owned_state(node, state, on).unwrap();
        Some(format!("set state {state:?} of {node:?} to {on}"))
    }

    /// Changes what the root element or the body decide for the whole
    /// document: the font size that `rem` reads, the canvas and the root box.
    fn toggle_root_class(&mut self) -> Option<String> {
        let node = [self.dom.document_element(), self.dom.body()][self.random.below(2)]?;
        let class = self.random.pick(&[
            "big", "big", "c2", "flex", "none", "abs", "ws", "ul", "grad", "inh", "scr", "scrs",
        ]);
        Some(toggle_class(self.dom, node, class))
    }
}
