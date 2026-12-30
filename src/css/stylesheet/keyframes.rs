//! Parses `@keyframes`.

use cssparser::{
    AtRuleParser, BasicParseErrorKind, DeclarationParser, Delimiter, ParseError, Parser,
    ParserState, QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, Token,
};
use smol_str::SmolStr;

use super::{Keyframe, KeyframesRule};
use crate::{
    Location,
    css::{
        declaration::{CssWide, Declaration, DeclarationBlock, Declared, parse_declaration_list},
        motion::{Easing, animatable},
        parsing::{own_error, reserved_name, skip_past},
        properties::{PropertyId, PropertyValue},
        shorthands::Shorthand,
        source::Source,
    },
    limits::MAX_KEYFRAMES,
};

/// Parses the name of a `@keyframes` rule: an identifier other than `none` and
/// the CSS-wide keywords, or a string. Nothing may follow it.
pub(super) fn parse_keyframes_name(input: &mut Parser) -> Option<SmolStr> {
    let name = match input.next().ok()? {
        Token::QuotedString(name) => SmolStr::new(&**name),
        Token::Ident(name) if reserved_name(name) || name.eq_ignore_ascii_case("none") => {
            return None;
        }
        Token::Ident(name) => SmolStr::new(&**name),
        _ => return None,
    };
    input.is_exhausted().then_some(name)
}

/// Parses the block of a `@keyframes` rule.
pub(super) fn parse_keyframes<'i>(
    name: SmolStr,
    location: Location,
    input: &mut Parser<'i>,
    source: &mut Source<'i>,
) -> KeyframesRule {
    let mut parser = KeyframesBody {
        source,
        count: 0,
        full: false,
    };
    let mut frames = Vec::new();
    let mut body = RuleBodyParser::new(input, &mut parser);
    loop {
        while let Some(offset) = skip_after_semicolon(body.input) {
            body.parser.source.warn(offset, INVALID_SELECTOR);
        }
        match body.next() {
            None => break,
            Some(Ok(frame)) => frames.extend(frame),
            Some(Err((error, text, _))) => {
                let message = own_error(error, |kind| match kind {
                    BasicParseErrorKind::AtRuleInvalid => {
                        "at-rules are not allowed in `@keyframes`".to_owned()
                    }
                    _ => "invalid keyframe: it is left out".to_owned(),
                });
                let offset = body.parser.source.offset_of(text);
                body.parser.source.warn(offset, &message);
            }
        }
    }
    KeyframesRule {
        name,
        frames,
        location,
    }
}

const INVALID_SELECTOR: &str = "invalid keyframe selector: the keyframe is left out";

/// Skips a keyframe that starts with a `;`, and returns its offset.
///
/// cssparser would only skip the `;`. Chromium 158 takes it as part of the
/// keyframe's selector, which is then invalid.
fn skip_after_semicolon(input: &mut Parser) -> Option<usize> {
    input.skip_whitespace();
    let start = input.state();
    if !matches!(input.next(), Ok(Token::Semicolon)) {
        input.reset(&start);
        return None;
    }
    if input.is_exhausted() {
        return None;
    }
    skip_past(input, Delimiter::CurlyBracketBlock);
    Some(start.position().byte_index())
}

/// The parser of the block, for cssparser. It gives `None` for a keyframe that
/// is left out because of [`MAX_KEYFRAMES`], which is reported once.
struct KeyframesBody<'s, 'i> {
    source: &'s mut Source<'i>,
    /// The number of offsets of all keyframes so far.
    count: usize,
    /// Whether [`MAX_KEYFRAMES`] was passed and reported.
    full: bool,
}

impl<'i> QualifiedRuleParser<'i> for KeyframesBody<'_, 'i> {
    type Prelude = Vec<f32>;
    type QualifiedRule = Option<Keyframe>;
    type Error = String;

    fn parse_prelude(&mut self, input: &mut Parser<'i>) -> Result<Vec<f32>, ParseError<String>> {
        input
            .parse_comma_separated(|input| {
                Ok::<_, ParseError<()>>(match input.next()? {
                    Token::Ident(word) if word.eq_ignore_ascii_case("from") => 0.0,
                    Token::Ident(word) if word.eq_ignore_ascii_case("to") => 1.0,
                    Token::Percentage { unit_value, .. } if (0.0..=1.0).contains(unit_value) => {
                        *unit_value
                    }
                    _ => return Err(ParseError::custom(())),
                })
            })
            .map_err(|_| ParseError::custom(INVALID_SELECTOR.to_owned()))
    }

    fn parse_block(
        &mut self,
        offsets: Vec<f32>,
        start: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<Option<Keyframe>, ParseError<String>> {
        let offset = start.position().byte_index();
        let block = parse_declaration_list(input, self.source, None);
        self.count += offsets.len();
        if self.count > MAX_KEYFRAMES {
            if !self.full {
                self.full = true;
                self.source.warn(
                    offset,
                    &format!(
                        "a `@keyframes` holds at most {MAX_KEYFRAMES} keyframes: \
                         the rest is left out"
                    ),
                );
            }
            return Ok(None);
        }
        let mut frame = Keyframe {
            offsets,
            easing: None,
            inherits_easing: false,
            declarations: DeclarationBlock::default(),
        };
        let animation = Shorthand::Animation.longhands();
        let mut rest = &block.declarations[..];
        while let Some((declaration, after)) = rest.split_first() {
            // The longhands of the `animation` shorthand come in a row. As in
            // Chromium 158, the shorthand is ignored as a whole, including its
            // easing function.
            let run = rest.get(..animation.len()).unwrap_or_default();
            if run.iter().map(|d| &d.property).eq(animation) {
                self.source.warn(
                    offset,
                    "`animation` cannot be animated: it is ignored in `@keyframes`",
                );
                rest = &rest[animation.len()..];
                continue;
            }
            rest = after;
            if let Err(message) = add(&mut frame, declaration) {
                self.source.warn(offset, &message);
            }
        }
        Ok(Some(frame))
    }
}

/// Adds a declaration to `frame`. The error says why it is left out.
fn add(frame: &mut Keyframe, declaration: &Declaration) -> Result<(), String> {
    let name = declaration.property.name();
    if declaration.important {
        return Err(format!(
            "`!important` is ignored in `@keyframes`: `{name}` is left out"
        ));
    }
    if declaration.property == PropertyId::AnimationTimingFunction {
        (frame.easing, frame.inherits_easing) = match &declaration.value {
            Declared::Value(PropertyValue::Easings(easings)) => (easings.first().cloned(), false),
            Declared::Keyword(CssWide::Inherit) => (None, true),
            Declared::Keyword(_) => (Some(Easing::Ease), false),
            _ => {
                return Err(
                    "`animation-timing-function` in a keyframe takes only an easing function"
                        .to_owned(),
                );
            }
        };
        return Ok(());
    }
    if !animatable(&declaration.property) {
        return Err(format!(
            "`{name}` cannot be animated: it is ignored in `@keyframes`"
        ));
    }
    frame.declarations.declarations.push(declaration.clone());
    Ok(())
}

impl<'i> AtRuleParser<'i> for KeyframesBody<'_, 'i> {
    type Prelude = ();
    type AtRule = Option<Keyframe>;
    type Error = String;
}

impl<'i> DeclarationParser<'i> for KeyframesBody<'_, 'i> {
    type Declaration = Option<Keyframe>;
    type Error = String;
}

impl<'i> RuleBodyItemParser<'i, Option<Keyframe>, String> for KeyframesBody<'_, 'i> {
    fn parse_declarations(&self) -> bool {
        false
    }

    fn parse_qualified(&self) -> bool {
        true
    }
}
