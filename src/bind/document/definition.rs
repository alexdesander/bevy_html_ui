//! What the markup of a document declares: blocks, and the bindings,
//! actions and templates in them. Compiled once, then only read.
//!
//! Definitions refer to each other and to nodes by index. [`BlockState`]
//! turns the index of a node into the node of the document or of a copy.
//!
//! [`BlockState`]: super::state::BlockState

use smol_str::SmolStr;

use crate::{
    Location,
    bind::{Expression, Template},
};

/// The index of the document's own block, which comes first.
pub(super) const DOCUMENT: usize = 0;

/// A part of the document that is bound as a unit: the document without its
/// templates, or the subtree of a template without the templates in it.
#[derive(Default)]
pub(super) struct BlockDef {
    /// The nodes with bindings.
    pub(super) targets: Vec<TargetDef>,
    pub(super) actions: Vec<ActionDef>,
    pub(super) templates: Vec<TemplateDef>,
    /// The loops around the block, outermost first.
    pub(super) loops: Vec<LoopDef>,
    /// Whether the block is inside of a `data-for` that does not parse. That
    /// makes no copies, so the bindings in it are not compiled.
    pub(super) never_copied: bool,
    /// The bound radios and the templates that hold some, in document order.
    pub(super) radios: Vec<RadioDef>,
}

/// The names that a `data-for` gives to an entry and its number.
#[derive(Clone)]
pub(super) struct LoopDef {
    pub(super) item: Box<str>,
    pub(super) index: Option<Box<str>>,
    /// Whether a two-way binding can write to the entries: whether the list
    /// is a path that can be written to.
    pub(super) writable: bool,
}

/// A bound radio, or a template with bound radios.
pub(super) enum RadioDef {
    /// The index of a target, and of the binding among those of the target.
    Radio { target: usize, binding: usize },
    /// The index of a template.
    Template(usize),
}

/// The bindings of one text node or one element.
pub(super) struct TargetDef {
    /// The index of the node in its block.
    pub(super) node: usize,
    pub(super) bindings: Vec<BindingDef>,
    /// The sources that the bindings read, each once.
    pub(super) sources: Vec<usize>,
    /// The `class` attribute as parsed, which `data-class-*` adds to. `None`
    /// if there is none, or if a binding gives the attribute.
    pub(super) class: Option<String>,
    /// The `style` attribute as parsed, in the same way.
    pub(super) style: Option<String>,
}

pub(super) struct BindingDef {
    pub(super) role: Role,
    pub(super) code: Code,
    /// Where each `{{` is in the HTML source, or where the value of the
    /// binding attribute starts.
    pub(super) locations: Vec<Location>,
    pub(super) reads: Reads,
}

impl BindingDef {
    pub(super) fn location(&self) -> Location {
        first_location(&self.locations)
    }

    /// Where the expression number `part` is.
    pub(super) fn part_location(&self, part: usize) -> Location {
        let location = self.locations.get(part).or(self.locations.last());
        location.copied().unwrap_or(Location::START)
    }
}

/// The first of the locations of a binding.
pub(super) fn first_location(locations: &[Location]) -> Location {
    locations.first().copied().unwrap_or(Location::START)
}

/// What a binding computes its value with.
pub(super) enum Code {
    Template(Template),
    Expression(Expression),
    /// It did not parse. The binding shows what a failing one shows.
    Broken,
}

/// What a binding sets.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Role {
    /// The text of a text node.
    Text,
    /// An attribute other than `class` and `style`: `{{...}}` in its value
    /// or `data-attr-<name>`.
    Attribute(SmolStr),
    /// The text that the classes are toggled on: `{{...}}` in `class` or
    /// `data-attr-class`.
    ClassBase,
    /// The text that the declarations are added to: `{{...}}` in `style`
    /// or `data-attr-style`.
    StyleBase,
    /// `data-class-<name>`.
    Class(SmolStr),
    /// `data-style-<property>`.
    Style(SmolStr),
    /// `data-show`.
    Show,
    /// `data-value` or `data-checked`, which also writes back.
    TwoWay(ControlProperty),
}

/// What a two-way binding shows in its control.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ControlProperty {
    /// `data-value`: the value of the control.
    Value,
    /// `data-checked` on a checkbox.
    Checkbox,
    /// `data-checked` on a radio, which is checked while the data is its
    /// own value.
    Radio,
}

/// What an expression reads. A change of any of it makes the value stale.
#[derive(Default)]
pub(super) struct Reads {
    /// Indices into the table of sources.
    pub(super) sources: Vec<usize>,
    /// Indices into the loops of the block, for the loops whose entry the
    /// expression names. Their number never changes for a copy.
    pub(super) loops: Vec<usize>,
}

/// A markup action: `data-on-<event>="name"` or `"name(expression, ...)"`.
pub(super) struct ActionDef {
    /// The index of the element in its block.
    pub(super) node: usize,
    pub(super) event: SmolStr,
    pub(super) name: String,
    pub(super) arguments: Vec<ArgumentDef>,
}

pub(super) struct ArgumentDef {
    /// `None` if it does not parse. The argument is then null.
    pub(super) expression: Option<Expression>,
    pub(super) location: Location,
}

/// An element with `data-for` or `data-if`. It is taken out of the document,
/// and copies of it are put in.
pub(super) struct TemplateDef {
    /// The index of its parent among the nodes of the block around it.
    pub(super) parent: usize,
    /// The next sibling that is no template, in the same way. Together with
    /// `parent` it is the place of the copies.
    pub(super) next: Option<usize>,
    /// The list of `data-for`, which reads the names around the element.
    pub(super) list: Option<TemplateExpression>,
    /// `data-if`, which reads the names inside of each copy.
    pub(super) condition: Option<TemplateExpression>,
    /// The element and what is in it, in tree order.
    pub(super) prototype: Vec<PrototypeNode>,
    /// The index of the block that every copy has.
    pub(super) block: usize,
    /// The sources that anything in the template reads, each once.
    pub(super) sources: Vec<usize>,
}

impl TemplateDef {
    /// Where `data-for` is, or else `data-if`.
    pub(super) fn location(&self) -> Location {
        let expression = self.list.as_ref().or(self.condition.as_ref());
        expression.map_or(Location::START, |expression| expression.location)
    }
}

/// The expression of a `data-for` or a `data-if`.
pub(super) struct TemplateExpression {
    /// `None` if it does not parse.
    pub(super) expression: Option<Expression>,
    pub(super) location: Location,
    pub(super) reads: Reads,
}

/// A node that every copy of a template gets.
pub(super) struct PrototypeNode {
    /// The index of the parent. `None` for the element of the template.
    pub(super) parent: Option<usize>,
    /// The index after the last node of its subtree.
    pub(super) end: usize,
    pub(super) data: PrototypeData,
    /// Whether it is the element of an inner template, which copies leave
    /// out with its subtree.
    pub(super) is_template: bool,
}

pub(super) enum PrototypeData {
    Element {
        tag: SmolStr,
        attributes: Vec<(SmolStr, String)>,
    },
    Text(String),
}
