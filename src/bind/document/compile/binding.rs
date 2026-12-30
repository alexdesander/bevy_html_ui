//! Compiles the bindings of texts and attributes.

use super::{Compiler, admission::Wanted, first_location, location_in};
use crate::{
    ControlKind, Location, NodeId,
    bind::{
        Expression, ExpressionError, Template,
        document::{
            definition::{BindingDef, Code, ControlProperty, LoopDef, Role},
            scope::{Name, resolve},
        },
        openings,
    },
};

/// The text of a binding, before it is parsed.
struct Markup {
    role: Role,
    text: String,
    /// Whether the text is a template with `{{...}}`, and not an expression.
    is_template: bool,
}

/// Whether a two-way binding can write to `expression`, which is inside of
/// `loops`: whether it is a path from a source or from the entry of a loop
/// over such a path.
pub(super) fn is_writable(expression: &Expression, loops: &[LoopDef]) -> bool {
    let Some((name, _)) = expression.writable_path() else {
        return false;
    };
    match resolve(loops.iter(), name) {
        Name::Source => true,
        Name::Item(level) => loops[level].writable,
        Name::Index(_) => false,
    }
}

impl Compiler<'_> {
    /// The binding of the attribute `name` of `node`, or of its text for
    /// `None`. `None` if it is no binding or an invalid one, which is
    /// reported, or if a limit leaves it out.
    pub(super) fn binding(
        &mut self,
        node: NodeId,
        block: usize,
        name: Option<&str>,
        locations: &[Location],
    ) -> Option<BindingDef> {
        let at = first_location(locations);
        let markup = match name {
            Some(name) => self.attribute_markup(node, name, at)?,
            None => Markup {
                role: Role::Text,
                text: self.dom.text(node)?.to_owned(),
                is_template: true,
            },
        };
        let code = if markup.is_template {
            self.template_code(&markup.text, locations)?
        } else {
            self.expression_code(&markup, name.unwrap_or(""), at, block)?
        };
        let wanted = Wanted::code(&code, &self.blocks[block].loops);
        let reads = self
            .admission
            .admit(&[wanted], at, self.diagnostics)?
            .pop()
            .unwrap_or_default();
        self.two_way |= matches!(markup.role, Role::TwoWay(_));
        Some(BindingDef {
            role: markup.role,
            code,
            locations: locations.to_vec(),
            reads,
        })
    }

    /// What the attribute `name` of `node`, whose value starts at `at`,
    /// binds.
    fn attribute_markup(&mut self, node: NodeId, name: &str, at: Location) -> Option<Markup> {
        let text = self.dom.attribute(node, name)?.to_owned();
        let suffix = |prefix: &str| name.strip_prefix(prefix).filter(|rest| !rest.is_empty());
        let role = if name == "data-show" {
            Role::Show
        } else if name == "data-value" || name == "data-checked" {
            let kind = self.dom.control_kind(node);
            match control_property(name, kind) {
                Ok(property) => Role::TwoWay(property),
                Err(message) => {
                    self.diagnostics.push(at, message);
                    return None;
                }
            }
        } else if name.starts_with("data-class-") {
            Role::Class(suffix("data-class-")?.into())
        } else if name.starts_with("data-style-") {
            Role::Style(suffix("data-style-")?.into())
        } else if name.starts_with("data-attr-") {
            attribute_role(suffix("data-attr-")?)
        } else {
            let winner = format!("data-attr-{name}");
            if self.dom.attribute(node, &winner).is_some() {
                let message = format!("`{name}` holds `{{{{` and has a `{winner}`, which wins");
                self.diagnostics.push(at, &message);
                return None;
            }
            return Some(Markup {
                role: attribute_role(name),
                text,
                is_template: true,
            });
        };
        Some(Markup {
            role,
            text,
            is_template: false,
        })
    }

    /// Parses a text with `{{...}}`, each of which is at one of the
    /// `locations`. `None` if it holds none.
    fn template_code(&mut self, text: &str, locations: &[Location]) -> Option<Code> {
        let error = match Template::parse(text) {
            Ok(template) => return template.map(Code::Template),
            Err(error) => error,
        };
        // Count from the `{{` before the error, as only these have locations.
        let (part, open) = openings(text)
            .enumerate()
            .take_while(|&(_, open)| open <= error.offset)
            .last()
            .unwrap_or((0, 0));
        let start = locations.get(part).or(locations.last());
        let error = ExpressionError::new(error.offset - open, error.message);
        self.report_binding(
            text.get(open..).unwrap_or(""),
            start.copied().unwrap_or(Location::START),
            &error,
        );
        Some(Code::Broken)
    }

    /// Parses the expression of the binding attribute `name`, which is at
    /// `at`. `None` if it is two-way and nothing that can be written to.
    fn expression_code(
        &mut self,
        markup: &Markup,
        name: &str,
        at: Location,
        block: usize,
    ) -> Option<Code> {
        let text = &markup.text;
        let expression = match Expression::parse(text) {
            Ok(expression) => expression,
            Err(error) => {
                self.report_binding(text, at, &error);
                return Some(Code::Broken);
            }
        };
        if matches!(markup.role, Role::TwoWay(_))
            && !is_writable(&expression, &self.blocks[block].loops)
        {
            let (location, message) = match expression.translation_offset {
                Some(offset) => (
                    location_in(text, at, offset),
                    format!("`t()` cannot be used in a writable `{name}` path"),
                ),
                None => (
                    at,
                    format!(
                        "`{name}` is a path that can be written to: a source, its fields, `.0` and `[index]` steps, or a loop's entry of such a list"
                    ),
                ),
            };
            self.diagnostics.push(location, &message);
            return None;
        }
        Some(Code::Expression(expression))
    }
}

/// The role of what gives the whole attribute `name`.
fn attribute_role(name: &str) -> Role {
    match name {
        "class" => Role::ClassBase,
        "style" => Role::StyleBase,
        _ => Role::Attribute(name.into()),
    }
}

/// What `data-value` or `data-checked` shows in a control of `kind`, or the
/// message that it does not apply to one.
fn control_property(
    name: &str,
    kind: Option<ControlKind>,
) -> Result<ControlProperty, &'static str> {
    use ControlKind::*;
    match (name, kind) {
        ("data-value", Some(Text | Textarea | Password | Range | Select)) => {
            Ok(ControlProperty::Value)
        }
        ("data-value", _) => Err(
            "`data-value` applies to text and password fields, textareas, range sliders and selects",
        ),
        (_, Some(Checkbox)) => Ok(ControlProperty::Checkbox),
        (_, Some(Radio)) => Ok(ControlProperty::Radio),
        _ => Err("`data-checked` applies to checkboxes and radio buttons"),
    }
}
