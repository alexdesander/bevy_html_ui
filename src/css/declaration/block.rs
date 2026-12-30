//! Lists of declarations: finds each declaration, expands it into longhands,
//! and drops it with a diagnostic if it is wrong.

use std::sync::Arc;

use cssparser::{
    AtRuleParser, BasicParseErrorKind, CowRcStr, DeclarationParser, Delimiter, ParseError,
    ParseErrorKind, Parser, ParserState, QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser,
    Token,
};

use super::{
    Declaration, DeclarationBlock, Declared, css_wide, entirely, fail_message,
    value_text::ValueText,
};
use crate::{
    Location,
    css::{
        parsing::{Fail, short, skip_past},
        properties::{self, PropertyId},
        shorthands::Shorthand,
        source::Source,
    },
    limits::MAX_DECLARATIONS,
};

/// A `@starting-style` block nested in the declarations of a style rule.
pub(in crate::css) struct NestedStartingStyle {
    /// How many of the rule's own declarations come before it.
    pub(in crate::css) declarations_before: usize,
    pub(in crate::css) block: DeclarationBlock,
}

/// Parses declarations until `input` ends, and records a diagnostic in
/// `source` for each one dropped.
///
/// `input` must run over the text of `source`. The first declaration that
/// would take the block past [`MAX_DECLARATIONS`] longhands ends it.
///
/// Only a style rule passes `nested`, which collects the `@starting-style`
/// blocks among the declarations, also those inside each other. Without it
/// they are dropped like any other at-rule.
pub(in crate::css) fn parse_declaration_list<'i>(
    input: &mut Parser<'i>,
    source: &mut Source<'i>,
    mut nested: Option<&mut Vec<NestedStartingStyle>>,
) -> DeclarationBlock {
    let mut block = DeclarationBlock::default();
    loop {
        input.skip_whitespace();
        let start = input.state();
        match input.next() {
            Err(_) => return block,
            Ok(Token::Semicolon) => continue,
            Ok(Token::AtKeyword(name)) if name.eq_ignore_ascii_case("starting-style") => {
                if let Some(nested) = nested.as_deref_mut() {
                    let before = block.declarations.len();
                    parse_starting_style(input, source, &start, before, nested);
                    continue;
                }
                input.reset(&start);
            }
            // cssparser skips a stray `}`. Outside of a block it starts a
            // declaration, which is dropped, as in a `style` attribute.
            Ok(Token::CloseCurlyBracket) => {
                skip_past(input, Delimiter::Semicolon);
                source.warn(start.position().byte_index(), NOT_A_DECLARATION);
                continue;
            }
            Ok(_) => input.reset(&start),
        }
        match RuleBodyParser::new(input, &mut Declarations).next() {
            None => return block,
            Some(Ok(parsed)) => {
                if !append(&mut block, parsed, source) {
                    return block;
                }
            }
            Some(Err((error, text, _))) => {
                let message = match error.kind {
                    ParseErrorKind::Custom(message) => message,
                    ParseErrorKind::Basic(BasicParseErrorKind::AtRuleInvalid) => {
                        "at-rules are not allowed among declarations".to_owned()
                    }
                    ParseErrorKind::Basic(_) => NOT_A_DECLARATION.to_owned(),
                };
                source.warn(source.offset_of(text), &message);
            }
        }
    }
}

const NOT_A_DECLARATION: &str = "expected a declaration `name: value`";

/// Parses the block of a `@starting-style` whose name `input` just returned,
/// and adds it and those inside it to `nested`.
///
/// The at-rule starts at `start`, after `declarations_before` declarations.
fn parse_starting_style<'i>(
    input: &mut Parser<'i>,
    source: &mut Source<'i>,
    start: &ParserState,
    declarations_before: usize,
    nested: &mut Vec<NestedStartingStyle>,
) {
    let after_name = input.state();
    if !matches!(input.next(), Ok(Token::CurlyBracketBlock)) {
        input.reset(&after_name);
        skip_past(input, Delimiter::Semicolon | Delimiter::CurlyBracketBlock);
        source.warn(
            start.position().byte_index(),
            "`@starting-style` in a style rule takes only a block: it is left out",
        );
        return;
    }
    let mut deeper = Vec::new();
    let block = input.parse_nested_block(|input| {
        Ok::<_, ParseError<()>>(parse_declaration_list(input, source, Some(&mut deeper)))
    });
    nested.push(NestedStartingStyle {
        declarations_before,
        block: block.unwrap_or_default(),
    });
    nested.extend(deeper.into_iter().map(|inner| NestedStartingStyle {
        declarations_before,
        ..inner
    }));
}

/// Appends the longhands of one declaration to `block`. Returns false, with a
/// diagnostic, if they do not all fit.
fn append(block: &mut DeclarationBlock, parsed: Parsed, source: &mut Source) -> bool {
    let (text, mut declarations) = parsed;
    let offset = source.offset_of(text);
    if block.declarations.len() + declarations.len() > MAX_DECLARATIONS {
        source.warn(
            offset,
            &format!(
                "a block holds at most {MAX_DECLARATIONS} declarations: the rest of it is left out"
            ),
        );
        return false;
    }
    // Finding a location takes time, so only the values that need one get it.
    if declarations.iter().any(|d| d.value.holds_location()) {
        let location = source.location(offset);
        for declaration in &mut declarations {
            declaration.value.set_location(location);
        }
    }
    block.declarations.extend(declarations);
    true
}

/// The parser of one declaration, for cssparser.
struct Declarations;

/// The text of a declaration from its name on, and its longhands.
type Parsed<'i> = (&'i str, Vec<Declaration>);

impl<'i> DeclarationParser<'i> for Declarations {
    type Declaration = Parsed<'i>;
    type Error = String;

    fn parse_value(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
        start: &ParserState,
    ) -> Result<Parsed<'i>, ParseError<String>> {
        let declarations = declaration(&name, input, start.position().byte_index() as u32)
            .map_err(ParseError::custom)?;
        Ok((input.slice_from(start.position()), declarations))
    }
}

impl<'i> AtRuleParser<'i> for Declarations {
    type Prelude = ();
    type AtRule = Parsed<'i>;
    type Error = String;
}

impl<'i> QualifiedRuleParser<'i> for Declarations {
    type Prelude = ();
    type QualifiedRule = Parsed<'i>;
    type Error = String;
}

impl<'i> RuleBodyItemParser<'i, Parsed<'i>, String> for Declarations {
    fn parse_declarations(&self) -> bool {
        true
    }

    fn parse_qualified(&self) -> bool {
        false
    }
}

/// What the name of a declaration stands for.
enum Target {
    Longhand(PropertyId, properties::ParseFn),
    Shorthand(Shorthand),
    Custom(PropertyId),
}

/// Parses the value of the declaration of `name`, after its colon. The error
/// says why the declaration is dropped.
fn declaration(name: &str, input: &mut Parser, start: u32) -> Result<Vec<Declaration>, String> {
    let target = match (Shorthand::from_name(name), PropertyId::from_name(name)) {
        (Some(shorthand), _) => Target::Shorthand(shorthand),
        (None, Some(property)) => match property.parser() {
            Some(parse) => Target::Longhand(property, parse),
            None => Target::Custom(property),
        },
        (None, None) if properties::unsupported(name) => {
            return Err(format!("the property `{}` is not supported", short(name)));
        }
        (None, None) => return Err(format!("unknown property `{}`", short(name))),
    };
    declared(target, input, start).map_err(|fail| fail_message(name, fail))
}

/// The longhand declarations that a value sets on `target`. A value that
/// records a location gets 1:1, which [`append`] corrects.
fn declared(target: Target, input: &mut Parser, start: u32) -> Result<Vec<Declaration>, Fail> {
    let written = ValueText::read(input).map_err(|()| Fail::Invalid)?;
    let declare = |property: PropertyId, value: Declared| Declaration {
        span: start..written.end,
        property,
        value,
        important: written.important,
    };
    let keyword = css_wide(written.text)?;
    Ok(match target {
        Target::Custom(property) => {
            let value = match keyword {
                Some(keyword) => Declared::Keyword(keyword),
                None => Declared::Custom {
                    text: written.text.into(),
                    location: Location::START,
                },
            };
            vec![declare(property, value)]
        }
        Target::Longhand(property, parse) => {
            let value = if let Some(keyword) = keyword {
                Declared::Keyword(keyword)
            } else if written.variables {
                Declared::WithVariables {
                    text: written.text.into(),
                    shorthand: None,
                    location: Location::START,
                }
            } else {
                Declared::Value(entirely(written.text, parse)?)
            };
            vec![declare(property, value)]
        }
        Target::Shorthand(shorthand) => {
            let longhands = shorthand.longhands().iter().cloned();
            if let Some(keyword) = keyword {
                longhands
                    .map(|property| declare(property, Declared::Keyword(keyword)))
                    .collect()
            } else if written.variables {
                let text: Arc<str> = written.text.into();
                longhands
                    .map(|property| {
                        let value = Declared::WithVariables {
                            text: text.clone(),
                            shorthand: Some(shorthand),
                            location: Location::START,
                        };
                        declare(property, value)
                    })
                    .collect()
            } else {
                let values = entirely(written.text, shorthand.expander())?;
                longhands
                    .zip(values)
                    .map(|(property, value)| declare(property, Declared::Value(value)))
                    .collect()
            }
        }
    })
}
