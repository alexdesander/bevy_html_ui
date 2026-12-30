//! Turns the parsed bindings of a document into definitions.
//!
//! The parser lists where the bindings are, in document order. The compiler
//! goes over that list one node at a time. A `data-for` or `data-if` opens a
//! block, which the following nodes belong to as long as they are inside of
//! the element.
//!
//! | File | What it compiles |
//! | --- | --- |
//! | `template` | `data-for` and `data-if` |
//! | `binding` | the bindings of texts and attributes |
//! | `syntax` | the forms of `data-for` and of actions, as text |
//! | `admission` | what an expression reads, within the limits |

mod admission;
mod binding;
mod syntax;
mod template;

use std::collections::{HashMap, HashSet};

use smol_str::SmolStr;

use super::{
    BindingLocations,
    definition::{
        ActionDef, ArgumentDef, BindingDef, BlockDef, ControlProperty, DOCUMENT, RadioDef, Role,
        TargetDef, first_location,
    },
    source_table::SourceTable,
};
use crate::{Dom, Location, NodeId, bind::ExpressionError, diagnostic::Diagnostics};
use admission::{Admission, Wanted};

/// An element of [`BindingLocations`].
type BindingLocation = (NodeId, Option<SmolStr>, Vec<Location>);

/// What the markup of a document declares.
pub(super) struct Compiled {
    /// The document's block, then each other one after the block it is in.
    pub(super) blocks: Vec<BlockDef>,
    pub(super) sources: SourceTable,
    /// The nodes that the indices in the document's block stand for.
    pub(super) document_nodes: Vec<NodeId>,
    /// The elements of the templates in the document's block. They are still
    /// in the tree.
    pub(super) template_elements: Vec<NodeId>,
    /// The events that actions are declared for.
    pub(super) events: HashSet<SmolStr>,
    /// Whether any binding is two-way.
    pub(super) two_way: bool,
}

/// Compiles the bindings of `dom` at `locations`. `dom` holds the document as
/// it was parsed.
pub(super) fn compile(
    dom: &Dom,
    locations: &BindingLocations,
    diagnostics: &mut Diagnostics,
) -> Compiled {
    let mut compiler = Compiler {
        dom,
        diagnostics,
        body: dom.body(),
        admission: Admission::new(),
        blocks: vec![BlockDef::default()],
        origins: vec![BlockOrigin::default()],
        open: Vec::new(),
        document_nodes: Vec::new(),
        events: HashSet::new(),
        two_way: false,
    };
    for attributes in locations.chunk_by(|a, b| a.0 == b.0) {
        compiler.node(attributes[0].0, attributes);
    }
    compiler.place_templates();
    compiler.collect_template_sources();
    compiler.finish()
}

struct Compiler<'c> {
    dom: &'c Dom,
    diagnostics: &'c mut Diagnostics,
    body: Option<NodeId>,
    admission: Admission,
    blocks: Vec<BlockDef>,
    /// Where each of the `blocks` comes from.
    origins: Vec<BlockOrigin>,
    /// The blocks around the current node, innermost last, without the
    /// document's.
    open: Vec<usize>,
    document_nodes: Vec<NodeId>,
    events: HashSet<SmolStr>,
    two_way: bool,
}

/// What the compiler has to know about a block besides its definition.
#[derive(Default)]
struct BlockOrigin {
    /// The index of each node. The document's block has only the nodes that
    /// a definition names, and other blocks have all of their subtree.
    node_indices: HashMap<NodeId, usize>,
    /// The template that makes copies of the block. `None` for the
    /// document's block.
    template: Option<TemplatePlace>,
}

/// Where a template is.
#[derive(Clone, Copy)]
struct TemplatePlace {
    /// The block it is in.
    block: usize,
    /// Its index in that block.
    index: usize,
    element: NodeId,
}

impl Compiler<'_> {
    /// Reports that the binding `text`, which starts at `start`, does not
    /// parse.
    fn report_binding(&mut self, text: &str, start: Location, error: &ExpressionError) {
        let message = format!("the binding does not parse: {}", error.message);
        self.diagnostics
            .push(location_in(text, start, error.offset), &message);
    }

    /// Compiles everything that `node` declares.
    fn node(&mut self, node: NodeId, attributes: &[BindingLocation]) {
        if !self.dom.contains(node) {
            return;
        }
        let mut block = self.enclosing_block(node);
        let for_at = location_of(attributes, "data-for");
        let if_at = location_of(attributes, "data-if");
        if let Some(at) = for_at.or(if_at) {
            if Some(node) == self.body {
                self.diagnostics
                    .push(at, "`data-for` and `data-if` do not apply to `<body>`");
            } else if let Some(inner) = self.template(node, block, for_at, if_at) {
                self.open.push(inner);
                block = inner;
            }
        }
        if self.blocks[block].never_copied {
            return;
        }
        let mut bindings = Vec::new();
        let mut actions = Vec::new();
        for (_, name, locations) in attributes {
            let name = name.as_deref();
            if matches!(name, Some("data-for" | "data-if")) {
                continue;
            }
            if let Some(attribute) = name
                && let Some(event) = attribute.strip_prefix("data-on-")
            {
                actions.extend(self.action(node, attribute, event, first_location(locations)));
            } else {
                bindings.extend(self.binding(node, block, name, locations));
            }
        }
        if bindings.is_empty() && actions.is_empty() {
            return;
        }
        let index = self.node_index(block, node);
        for action in &mut actions {
            action.node = index;
        }
        self.blocks[block].actions.extend(actions);
        if !bindings.is_empty() {
            self.target(node, block, index, bindings);
        }
    }

    /// The innermost block that `node` is in.
    fn enclosing_block(&mut self, node: NodeId) -> usize {
        while let Some(&block) = self.open.last() {
            if self.origins[block].node_indices.contains_key(&node) {
                return block;
            }
            self.open.pop();
        }
        DOCUMENT
    }

    /// The index of `node` in `block`.
    fn node_index(&mut self, block: usize, node: NodeId) -> usize {
        let indices = &mut self.origins[block].node_indices;
        if block != DOCUMENT {
            return indices.get(&node).copied().unwrap_or(0);
        }
        *indices.entry(node).or_insert_with(|| {
            self.document_nodes.push(node);
            self.document_nodes.len() - 1
        })
    }

    /// The action that `attribute` of `node` declares for `event`. Its node
    /// is not set yet.
    fn action(
        &mut self,
        node: NodeId,
        attribute: &str,
        event: &str,
        at: Location,
    ) -> Option<ActionDef> {
        if event.is_empty() {
            return None;
        }
        // An action counts as a binding, but its arguments are read only when
        // the event fires.
        self.admission
            .admit(&[Wanted::nothing()], at, self.diagnostics)?;
        let text = self.dom.attribute(node, attribute).unwrap_or("");
        let mut report = |error: &ExpressionError| {
            let message = format!("the action does not parse: {}", error.message);
            self.diagnostics
                .push(location_in(text, at, error.offset), &message);
        };
        let action = match syntax::parse_action(text) {
            Ok(action) => action,
            Err(error) => {
                report(&error);
                return None;
            }
        };
        let arguments = action.arguments.into_iter().map(|argument| ArgumentDef {
            expression: argument.expression.inspect_err(&mut report).ok(),
            location: location_in(text, at, argument.offset),
        });
        let action = ActionDef {
            node: 0,
            event: event.into(),
            name: action.name.to_owned(),
            arguments: arguments.collect(),
        };
        self.events.insert(action.event.clone());
        Some(action)
    }

    /// Adds the target with `bindings` for `node`, which has the index
    /// `index` in `block`.
    fn target(&mut self, node: NodeId, block: usize, index: usize, bindings: Vec<BindingDef>) {
        let unless_bound = |role: Role, name: &str| {
            if bindings.iter().any(|binding| binding.role == role) {
                return None;
            }
            self.dom.attribute(node, name).map(str::to_owned)
        };
        let class = unless_bound(Role::ClassBase, "class");
        let style = unless_bound(Role::StyleBase, "style");
        let mut sources = Vec::new();
        for &source in bindings.iter().flat_map(|binding| &binding.reads.sources) {
            push_new(&mut sources, source);
        }
        if let Some(binding) = bindings
            .iter()
            .position(|binding| binding.role == Role::TwoWay(ControlProperty::Radio))
        {
            let target = self.blocks[block].targets.len();
            self.radio(block, RadioDef::Radio { target, binding });
        }
        self.blocks[block].targets.push(TargetDef {
            node: index,
            bindings,
            sources,
            class,
            style,
        });
    }

    /// Adds `radio` to `block`, and the templates around it to their blocks.
    fn radio(&mut self, block: usize, radio: RadioDef) {
        self.blocks[block].radios.push(radio);
        for &inner in self.open.iter().rev() {
            // The first radio in a block put its template at the right place
            // in the order of the document.
            if self.blocks[inner].radios.len() > 1 {
                break;
            }
            if let Some(place) = self.origins[inner].template {
                self.blocks[place.block]
                    .radios
                    .push(RadioDef::Template(place.index));
            }
        }
    }

    fn finish(mut self) -> Compiled {
        let document = &self.blocks[DOCUMENT];
        for target in &document.targets {
            self.admission.sources.add_user(&target.sources);
        }
        for template in &document.templates {
            self.admission.sources.add_user(&template.sources);
        }
        let templates = self.origins.iter().filter_map(|origin| origin.template);
        Compiled {
            template_elements: templates
                .filter(|template| template.block == DOCUMENT)
                .map(|template| template.element)
                .collect(),
            blocks: self.blocks,
            sources: self.admission.sources,
            document_nodes: self.document_nodes,
            events: self.events,
            two_way: self.two_way,
        }
    }
}

/// Where the text of `name` starts among the `attributes` of a node.
fn location_of(attributes: &[BindingLocation], name: &str) -> Option<Location> {
    let (_, _, locations) = attributes
        .iter()
        .find(|(_, own, _)| own.as_deref() == Some(name))?;
    Some(first_location(locations))
}

/// Adds `item` unless `list` has it.
fn push_new(list: &mut Vec<usize>, item: usize) {
    if !list.contains(&item) {
        list.push(item);
    }
}

/// The location that is `offset` bytes after the start of `text`, which
/// starts at `start`.
///
/// The source can hold character references where `text` has the characters,
/// so this can be off by some columns. If a line break lies in between, it is
/// `start`.
fn location_in(text: &str, start: Location, offset: usize) -> Location {
    let before = text.get(..offset).unwrap_or("");
    if before.contains(['\n', '\r']) {
        return start;
    }
    let columns = u32::try_from(before.chars().count()).unwrap_or(u32::MAX);
    Location {
        line: start.line,
        column: start.column.saturating_add(columns),
    }
}
