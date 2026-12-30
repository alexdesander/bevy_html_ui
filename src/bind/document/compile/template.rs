//! Compiles `data-for` and `data-if`.

use std::collections::{HashMap, HashSet};

use super::{BlockOrigin, Compiler, TemplatePlace, admission::Wanted, push_new, syntax};
use crate::{
    Dom, Location, NodeId, NodeKind,
    bind::{
        Expression,
        document::definition::{
            BlockDef, LoopDef, PrototypeData, PrototypeNode, TemplateDef, TemplateExpression,
        },
    },
};

/// The expression of an attribute, `None` if it does not parse, and where the
/// attribute's value starts.
type ParsedAt = (Option<Expression>, Location);

impl Compiler<'_> {
    /// Adds the template of `node`, which is in the block `outer`, and
    /// returns the block of its copies. `for_at` and `if_at` tell where its
    /// `data-for` and `data-if` are.
    ///
    /// `None` if a limit leaves the template out. The element then stays in
    /// the document.
    pub(super) fn template(
        &mut self,
        node: NodeId,
        outer: usize,
        for_at: Option<Location>,
        if_at: Option<Location>,
    ) -> Option<usize> {
        let mut loops = self.blocks[outer].loops.clone();
        let list = for_at.map(|at| (self.loop_list(node, at, &mut loops), at));
        let condition = if_at.map(|at| (self.condition(node, at), at));
        let never_copied = self.blocks[outer].never_copied
            || list.as_ref().is_some_and(|(list, _)| list.is_none());

        let expressions = [
            list.as_ref().map(|list| (list, &self.blocks[outer].loops)),
            condition.as_ref().map(|condition| (condition, &loops)),
        ];
        let wanted: Vec<Wanted> = expressions
            .into_iter()
            .flatten()
            .map(|((expression, _), loops)| match expression {
                Some(expression) if !never_copied => Wanted::expression(expression, loops),
                // Nothing in a block that is never copied is evaluated.
                _ => Wanted::nothing(),
            })
            .collect();
        let at = for_at.or(if_at)?;
        let mut reads = self
            .admission
            .admit(&wanted, at, self.diagnostics)?
            .into_iter();
        let mut with_reads = |(expression, location): ParsedAt| TemplateExpression {
            expression,
            location,
            reads: reads.next().unwrap_or_default(),
        };
        let list = list.map(&mut with_reads);
        let condition = condition.map(&mut with_reads);

        self.leave_out_of_prototype(outer, node);
        let (prototype, node_indices) = prototype(self.dom, node);
        let block = self.blocks.len();
        let place = TemplatePlace {
            block: outer,
            index: self.blocks[outer].templates.len(),
            element: node,
        };
        self.blocks[outer].templates.push(TemplateDef {
            // Known once all templates are, see `place_templates`.
            parent: 0,
            next: None,
            list,
            condition,
            prototype,
            block,
            sources: Vec::new(),
        });
        self.blocks.push(BlockDef {
            loops,
            never_copied,
            ..BlockDef::default()
        });
        self.origins.push(BlockOrigin {
            node_indices,
            template: Some(place),
        });
        Some(block)
    }

    /// Parses the `data-for` of `node` and adds its names to `loops`.
    /// Returns its list. `None`, which is reported, if it does not parse.
    fn loop_list(
        &mut self,
        node: NodeId,
        at: Location,
        loops: &mut Vec<LoopDef>,
    ) -> Option<Expression> {
        let text = self.dom.attribute(node, "data-for").unwrap_or("");
        match syntax::parse_loop(text) {
            Ok(parsed) => {
                loops.push(LoopDef {
                    item: parsed.item.into(),
                    index: parsed.index.map(Into::into),
                    writable: super::binding::is_writable(&parsed.list, loops),
                });
                Some(parsed.list)
            }
            Err(error) => {
                self.report_binding(text, at, &error);
                None
            }
        }
    }

    /// Parses the `data-if` of `node`. `None`, which is reported, if it does
    /// not parse.
    fn condition(&mut self, node: NodeId, at: Location) -> Option<Expression> {
        let text = self.dom.attribute(node, "data-if").unwrap_or("");
        Expression::parse(text)
            .inspect_err(|error| self.report_binding(text, at, error))
            .ok()
    }

    /// Leaves the template `node` out of the copies of `block`, which the
    /// template is in.
    fn leave_out_of_prototype(&mut self, block: usize, node: NodeId) {
        let origin = &self.origins[block];
        if let Some(around) = origin.template
            && let Some(&index) = origin.node_indices.get(&node)
        {
            let template = &mut self.blocks[around.block].templates[around.index];
            template.prototype[index].is_template = true;
        }
    }

    /// Sets the parent and the next sibling of every template. This has to
    /// wait until all templates are known, as the next sibling is one that
    /// stays in the tree.
    pub(super) fn place_templates(&mut self) {
        let places: Vec<TemplatePlace> = self
            .origins
            .iter()
            .filter_map(|origin| origin.template)
            .collect();
        let elements: HashSet<NodeId> = places.iter().map(|place| place.element).collect();
        for place in places {
            let next = std::iter::successors(self.dom.next_sibling(place.element), |&node| {
                self.dom.next_sibling(node)
            })
            .find(|node| !elements.contains(node));
            let parent = self.dom.parent(place.element);
            let parent = parent.map_or(0, |parent| self.node_index(place.block, parent));
            let next = next.map(|next| self.node_index(place.block, next));
            let template = &mut self.blocks[place.block].templates[place.index];
            template.parent = parent;
            template.next = next;
        }
    }

    /// Collects what every template reads, with the templates in it.
    pub(super) fn collect_template_sources(&mut self) {
        // A block comes after the one it is in, so this does inner ones first.
        for (block, origin) in self.origins.iter().enumerate().rev() {
            let Some(place) = origin.template else {
                continue;
            };
            let mut sources = Vec::new();
            let def = &self.blocks[block];
            let template = &self.blocks[place.block].templates[place.index];
            let read = template
                .list
                .iter()
                .chain(&template.condition)
                .flat_map(|expression| &expression.reads.sources)
                .chain(def.targets.iter().flat_map(|target| &target.sources))
                .chain(def.templates.iter().flat_map(|inner| &inner.sources));
            for &source in read {
                push_new(&mut sources, source);
            }
            self.blocks[place.block].templates[place.index].sources = sources;
        }
    }
}

/// The nodes of `element` and in it, in tree order, and the index of each.
fn prototype(dom: &Dom, element: NodeId) -> (Vec<PrototypeNode>, HashMap<NodeId, usize>) {
    let mut prototype: Vec<PrototypeNode> = Vec::new();
    let mut indices = HashMap::new();
    let mut stack = vec![(element, None)];
    while let Some((node, parent)) = stack.pop() {
        let index = prototype.len();
        indices.insert(node, index);
        let data = match dom.kind(node) {
            Some(NodeKind::Text(text)) => PrototypeData::Text(text.to_owned()),
            _ => PrototypeData::Element {
                tag: dom.tag(node).unwrap_or("div").into(),
                attributes: dom
                    .attributes(node)
                    .map(|(name, value)| (name.into(), value.to_owned()))
                    .collect(),
            },
        };
        prototype.push(PrototypeNode {
            parent,
            end: index + 1,
            data,
            is_template: false,
        });
        let children: Vec<NodeId> = dom.children(node).collect();
        stack.extend(children.into_iter().rev().map(|child| (child, Some(index))));
    }
    // Children come after their parents, so sizes add up backwards.
    for index in (1..prototype.len()).rev() {
        if let Some(parent) = prototype[index].parent {
            prototype[parent].end += prototype[index].end - index;
        }
    }
    (prototype, indices)
}
