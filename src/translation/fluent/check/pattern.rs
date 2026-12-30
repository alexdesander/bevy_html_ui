//! Finds the variables and references in a pattern.

use std::collections::BTreeSet;

use fluent_syntax::ast::{CallArguments, Expression, InlineExpression, Pattern, PatternElement};

/// What a pattern mentions. A pattern is the text of a message, a term or an
/// attribute.
#[derive(Default)]
pub(super) struct PatternInfo<'a> {
    pub(super) file: &'a str,
    /// The variables it uses, without the `$`.
    pub(super) variables: BTreeSet<String>,
    /// The messages, terms and attributes it refers to, as in `-brand.gender`.
    pub(super) references: BTreeSet<String>,
}

impl<'a> PatternInfo<'a> {
    pub(super) fn of(pattern: &Pattern<&str>, file: &'a str) -> PatternInfo<'a> {
        let mut info = PatternInfo {
            file,
            ..Default::default()
        };
        info.pattern(pattern);
        info
    }

    fn pattern(&mut self, pattern: &Pattern<&str>) {
        for element in &pattern.elements {
            if let PatternElement::Placeable { expression } = element {
                self.expression(expression);
            }
        }
    }

    fn expression(&mut self, expression: &Expression<&str>) {
        match expression {
            Expression::Inline(inline) => self.inline(inline),
            Expression::Select { selector, variants } => {
                self.inline(selector);
                for variant in variants {
                    self.pattern(&variant.value);
                }
            }
        }
    }

    fn inline(&mut self, inline: &InlineExpression<&str>) {
        use InlineExpression::*;
        match inline {
            VariableReference { id } => {
                self.variables.insert(id.name.into());
            }
            MessageReference { id, attribute } | TermReference { id, attribute, .. } => {
                let mut name = id.name.to_owned();
                if let TermReference { arguments, .. } = inline {
                    name.insert(0, '-');
                    if let Some(args) = arguments {
                        self.arguments(args);
                    }
                }
                if let Some(attribute) = attribute {
                    name.push('.');
                    name.push_str(attribute.name);
                }
                self.references.insert(name);
            }
            FunctionReference { arguments, .. } => self.arguments(arguments),
            Placeable { expression } => self.expression(expression),
            StringLiteral { .. } | NumberLiteral { .. } => {}
        }
    }

    fn arguments(&mut self, args: &CallArguments<&str>) {
        for argument in args
            .positional
            .iter()
            .chain(args.named.iter().map(|argument| &argument.value))
        {
            self.inline(argument);
        }
    }
}
