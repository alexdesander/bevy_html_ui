//! Parses the rules of a sheet: style rules and at-rules, also those inside
//! `@media` and `@starting-style`.

use std::sync::Arc;

use cssparser::{
    AtRuleParser, BasicParseErrorKind, CowRcStr, DeclarationParser, ParseError, Parser,
    ParserState, QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, SourceLocation,
    StyleSheetParser, Token,
};
use smol_str::SmolStr;

use super::{
    ImportRule, MediaRule, Rule, StyleRule,
    font_face::parse_font_face,
    keyframes::{parse_keyframes, parse_keyframes_name},
};
use crate::{
    Location,
    css::{
        declaration::{DeclarationBlock, NestedStartingStyle, parse_declaration_list},
        media::{self, MediaQueryList},
        parsing::{own_error, parser, short},
        selector::{self, SelectorList},
        source::Source,
    },
    limits::{MAX_CSS_NESTING, MAX_RULE_NESTING, MAX_RULES},
};

/// Parses `text`, which `source` is about, into rules.
pub(super) fn parse_rules<'i>(text: &'i str, source: &mut Source<'i>) -> Vec<Rule> {
    let mut parser = parser(text);
    let mut state = Rules {
        text: Arc::from(text),
        source,
        depth: 0,
        count: 0,
        full: false,
        imports_allowed: true,
        left_out: None,
        pending: Vec::new(),
    };
    let mut rules = Vec::new();
    let mut sheet = StyleSheetParser::new(&mut parser, &mut state);
    while let Some(item) = sheet.next() {
        sheet.parser.take(item, &mut rules);
    }
    rules
}

/// The parser of rule lists, for cssparser. It keeps track of what matters
/// across rules.
struct Rules<'s, 'i> {
    /// The text of the whole sheet.
    text: Arc<str>,
    source: &'s mut Source<'i>,
    /// How many `@media` and `@starting-style` blocks the rules being
    /// parsed are in.
    depth: usize,
    /// Rules started so far, nested and invalid ones included.
    count: usize,
    /// Whether [`MAX_RULES`] was reached and reported.
    full: bool,
    /// Whether an `@import` may still come. Only other `@import`s, `@charset`
    /// and `@layer` statements may come before one.
    imports_allowed: bool,
    /// Why the current rule is left out, where the error that cssparser gives
    /// for it cannot say so: `rule_without_block` refused it, or its selectors
    /// are invalid.
    left_out: Option<LeftOut>,
    /// The rules that come right after the style rule that was just parsed,
    /// because it has a `@starting-style` nested in it.
    pending: Vec<Rule>,
}

/// Why a rule is left out.
enum LeftOut {
    /// For this reason, which is still to be reported where the rule starts.
    Because(String),
    /// For a reason that was already reported.
    Reported,
}

/// The error of a rule that is left out because of `message`.
fn left_out<T>(message: impl Into<String>) -> Result<T, ParseError<LeftOut>> {
    Err(ParseError::custom(LeftOut::Because(message.into())))
}

/// What cssparser gives for a rule. The text of a rule that failed starts where
/// the rule does.
type Item<'i> = Result<Rule, (ParseError<LeftOut>, &'i str, SourceLocation)>;

impl<'i> Rules<'_, 'i> {
    /// Adds a rule that was parsed to `rules`, or reports why it is left out.
    fn take(&mut self, item: Item<'i>, rules: &mut Vec<Rule>) {
        let (error, text) = match item {
            Ok(rule) => {
                rules.push(rule);
                rules.append(&mut self.pending);
                return;
            }
            Err((error, text, _)) => (error, text),
        };
        let reason = self.left_out.take().unwrap_or_else(|| {
            own_error(error, |kind| {
                LeftOut::Because(match kind {
                    BasicParseErrorKind::TooManyNestedBlocks => format!(
                        "blocks nest deeper than {MAX_CSS_NESTING} levels: the rule is left out"
                    ),
                    _ => "invalid rule: it is left out".to_owned(),
                })
            })
        });
        if let LeftOut::Because(message) = reason {
            let offset = self.source.offset_of(text);
            self.source.warn(offset, &message);
        }
    }

    /// Counts `rules` rules that start at the position of `input`. Fails if
    /// this would pass [`MAX_RULES`]. The first time, this is reported, and the
    /// sheet is full from then on.
    fn count_rules(&mut self, input: &Parser, rules: usize) -> Result<(), ParseError<LeftOut>> {
        if self.count + rules <= MAX_RULES {
            self.count += rules;
            return Ok(());
        }
        self.count = MAX_RULES;
        if !self.full {
            self.full = true;
            self.source.warn(
                input.position().byte_index(),
                &format!("a stylesheet holds at most {MAX_RULES} rules: the rest is left out"),
            );
        }
        Err(ParseError::custom(LeftOut::Reported))
    }

    fn location(&mut self, start: &ParserState) -> Location {
        self.source.location(start.position().byte_index())
    }

    /// Parses the rules in the block of an at-rule.
    fn nested_rules(&mut self, input: &mut Parser<'i>) -> Vec<Rule> {
        self.depth += 1;
        let mut rules = Vec::new();
        let mut body = RuleBodyParser::new(input, self);
        while let Some(item) = body.next() {
            body.parser.take(item, &mut rules);
        }
        self.depth -= 1;
        rules
    }
}

/// Style rules. The prelude is `None` for selectors that are invalid, which is
/// reported already. It does not fail, so that `parse_block` sees every rule
/// that has a block.
impl<'i> QualifiedRuleParser<'i> for Rules<'_, 'i> {
    type Prelude = Option<SelectorList>;
    type QualifiedRule = Rule;
    type Error = LeftOut;

    fn parse_prelude(
        &mut self,
        input: &mut Parser<'i>,
    ) -> Result<Option<SelectorList>, ParseError<LeftOut>> {
        self.count_rules(input, 1)?;
        let mut warnings = Vec::new();
        let list = match selector::parse_list(input, &mut warnings) {
            Ok(list) => list,
            Err(fail) => {
                let message = format!("{}: the rule is left out", fail.message);
                self.source.warn(fail.offset, &message);
                // If no block follows, cssparser gives an error of its own for
                // the rule, which must not be reported as well.
                self.left_out = Some(LeftOut::Reported);
                while input.next().is_ok() {}
                return Ok(None);
            }
        };
        for warning in warnings {
            self.source.warn(warning.offset, &warning.message);
        }
        Ok(Some(list))
    }

    fn parse_block(
        &mut self,
        selectors: Option<SelectorList>,
        start: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<Rule, ParseError<LeftOut>> {
        self.imports_allowed = false;
        let Some(selectors) = selectors else {
            return Err(ParseError::custom(LeftOut::Reported));
        };
        let location = self.location(start);
        let mut nested = Vec::new();
        let declarations = parse_declaration_list(input, self.source, Some(&mut nested));
        // Each nested block copies the selectors into up to two rules. A copy
        // counts as one rule per selector.
        let copies = 2 * selectors.selectors().len();
        let fits = nested
            .iter()
            .take_while(|_| self.count_rules(input, copies).is_ok())
            .count();
        nested.truncate(fits);
        let mut rule = StyleRule {
            source: self.text.clone(),
            selectors,
            declarations,
            location,
        };
        self.pending
            .extend(split_at_starting_styles(&mut rule, nested));
        Ok(Rule::Style(rule))
    }
}

/// Turns the `@starting-style` blocks nested in `rule` into rules that come
/// after it.
///
/// As in Chromium, the declarations after a nested `@starting-style` leave
/// `rule` and form a rule of their own after the block, so that they win over
/// it.
fn split_at_starting_styles(rule: &mut StyleRule, nested: Vec<NestedStartingStyle>) -> Vec<Rule> {
    let mut after = Vec::new();
    for starting in nested.into_iter().rev() {
        let declarations = &mut rule.declarations.declarations;
        let rest = declarations.split_off(starting.declarations_before);
        let copy = |declarations| {
            Rule::Style(StyleRule {
                source: rule.source.clone(),
                selectors: rule.selectors.clone(),
                declarations,
                location: rule.location,
            })
        };
        if !rest.is_empty() {
            after.push(copy(DeclarationBlock { declarations: rest }));
        }
        after.push(Rule::StartingStyle(vec![copy(starting.block)]));
    }
    after.reverse();
    after
}

/// What comes before the block or the `;` of a known at-rule.
enum AtPrelude {
    Media(MediaQueryList),
    Import(String, MediaQueryList),
    FontFace,
    Keyframes(SmolStr),
    StartingStyle,
    /// A valid at-rule that is not supported, with the message that says so.
    Unsupported(String),
}

/// Why an `@import` after other rules is left out.
pub(super) const IMPORT_TOO_LATE: &str =
    "`@import` must come before all other rules: it is ignored";

/// Valid at-rules that are not supported.
const UNSUPPORTED_AT_RULES: &[&str] = &[
    "container",
    "counter-style",
    "font-feature-values",
    "font-palette-values",
    "layer",
    "namespace",
    "page",
    "position-try",
    "property",
    "scope",
    "supports",
    "view-transition",
];

impl<'i> AtRuleParser<'i> for Rules<'_, 'i> {
    type Prelude = AtPrelude;
    type AtRule = Rule;
    type Error = LeftOut;

    fn parse_prelude(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
    ) -> Result<AtPrelude, ParseError<LeftOut>> {
        self.count_rules(input, 1)?;
        let name = name.to_ascii_lowercase();
        // An `@layer` ends the imports too if it has a block.
        if !matches!(name.as_str(), "import" | "charset" | "layer") {
            self.imports_allowed = false;
        }
        match name.as_str() {
            "media" | "starting-style" if self.depth >= MAX_RULE_NESTING => left_out(format!(
                "`@{name}` nests deeper than {MAX_RULE_NESTING} levels: it is left out"
            )),
            "starting-style" | "font-face" if !input.is_exhausted() => left_out(format!(
                "`@{name}` takes nothing before its block: it is left out"
            )),
            "media" => Ok(AtPrelude::Media(media::parse_list(input, self.source))),
            "starting-style" => Ok(AtPrelude::StartingStyle),
            "font-face" => Ok(AtPrelude::FontFace),
            "import" if self.depth > 0 || !self.imports_allowed => left_out(IMPORT_TOO_LATE),
            "import" => self.import(input),
            "keyframes" | "-webkit-keyframes" => match parse_keyframes_name(input) {
                Some(name) => Ok(AtPrelude::Keyframes(name)),
                None => left_out(format!("invalid name of `@{name}`: the rule is left out")),
            },
            "charset" => left_out("`@charset` must be the first rule: it is ignored"),
            _ if UNSUPPORTED_AT_RULES.contains(&name.as_str()) => {
                while input.next().is_ok() {}
                Ok(AtPrelude::Unsupported(format!(
                    "the at-rule `@{name}` is not supported"
                )))
            }
            _ => left_out(format!(
                "unknown at-rule `@{}`: it is skipped",
                short(&name)
            )),
        }
    }

    fn rule_without_block(&mut self, prelude: AtPrelude, start: &ParserState) -> Result<Rule, ()> {
        match prelude {
            AtPrelude::Import(url, query) => {
                let location = self.location(start);
                Ok(Rule::Import(ImportRule {
                    url,
                    query,
                    location,
                }))
            }
            AtPrelude::Unsupported(message) => {
                self.left_out = Some(LeftOut::Because(message));
                Err(())
            }
            AtPrelude::Media(_)
            | AtPrelude::FontFace
            | AtPrelude::Keyframes(_)
            | AtPrelude::StartingStyle => Err(()),
        }
    }

    fn parse_block(
        &mut self,
        prelude: AtPrelude,
        start: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<Rule, ParseError<LeftOut>> {
        match prelude {
            AtPrelude::Media(query) => {
                let rules = self.nested_rules(input);
                Ok(Rule::Media(MediaRule { query, rules }))
            }
            AtPrelude::StartingStyle => Ok(Rule::StartingStyle(self.nested_rules(input))),
            AtPrelude::Keyframes(name) => {
                let location = self.location(start);
                let rule = parse_keyframes(name, location, input, self.source);
                Ok(Rule::Keyframes(rule))
            }
            AtPrelude::FontFace => {
                let location = self.location(start);
                match parse_font_face(location, input, self.source) {
                    Some(rule) => Ok(Rule::FontFace(rule)),
                    None => left_out(
                        "`@font-face` without `font-family` or a `url()` in `src` is left out",
                    ),
                }
            }
            AtPrelude::Import(..) => left_out("`@import` takes no block: it is left out"),
            AtPrelude::Unsupported(message) => {
                // This is where an `@layer` turns out to have a block.
                self.imports_allowed = false;
                left_out(message)
            }
        }
    }
}

impl<'i> Rules<'_, 'i> {
    /// Parses what follows `@import`: a URL and a media query.
    fn import(&mut self, input: &mut Parser<'i>) -> Result<AtPrelude, ParseError<LeftOut>> {
        let Ok(url) = input.expect_url_or_string() else {
            return left_out("`@import` must be followed by a URL or a string");
        };
        let url = url.to_string();
        let state = input.state();
        match input.next() {
            Ok(Token::Ident(word) | Token::Function(word))
                if word.eq_ignore_ascii_case("layer") =>
            {
                return left_out("`layer` in `@import` is not supported");
            }
            Ok(Token::Function(word)) if word.eq_ignore_ascii_case("supports") => {
                return left_out("`supports()` in `@import` is not supported");
            }
            _ => input.reset(&state),
        }
        let query = media::parse_list(input, self.source);
        Ok(AtPrelude::Import(url, query))
    }
}

/// cssparser asks for this one. No declarations are parsed among rules, see
/// `parse_declarations` below.
impl<'i> DeclarationParser<'i> for Rules<'_, 'i> {
    type Declaration = Rule;
    type Error = LeftOut;
}

impl<'i> RuleBodyItemParser<'i, Rule, LeftOut> for Rules<'_, 'i> {
    fn parse_declarations(&self) -> bool {
        false
    }

    fn parse_qualified(&self) -> bool {
        true
    }
}
