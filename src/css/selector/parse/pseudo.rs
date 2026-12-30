//! Pseudo-classes and pseudo-elements.

use cssparser::{Parser, Token};

use super::{
    super::Nth, Component, Fail, Parsed, PseudoElement, SelectorBuilder, SelectorFeatures,
    SelectorList, Specificity, fail, fail_at, nested, parse_forgiving_list, parse_inner,
    parse_list_of,
};
use crate::{ElementState, css::parsing::short};

impl SelectorBuilder<'_> {
    /// Parses a pseudo-class or a pseudo-element. Its first `:` is at the
    /// offset `at`, and `input` just returned it.
    pub(super) fn parse_pseudo(&mut self, input: &mut Parser, at: usize) -> Parsed<()> {
        match input.next_including_whitespace().cloned() {
            Ok(Token::Colon) => {
                let pseudo = parse_pseudo_element(input, at)?;
                self.add_pseudo_element(pseudo);
                Ok(())
            }
            Ok(Token::Ident(name)) => self.pseudo_class(&name.to_ascii_lowercase(), at),
            Ok(Token::Function(name)) => {
                self.parse_functional(input, &name.to_ascii_lowercase(), at)
            }
            _ => fail_at(at, "`:` must be followed by a pseudo-class"),
        }
    }

    fn add_pseudo_element(&mut self, pseudo: PseudoElement) {
        self.pseudo = Some(pseudo);
        self.specificity = self.specificity.add(Specificity::new(0, 0, 1));
    }

    /// Adds a pseudo-class that reads `features`.
    fn add_pseudo_class(&mut self, component: Component, features: SelectorFeatures) {
        self.features |= features;
        self.add(component, Specificity::new(0, 1, 0));
    }

    /// Adds the pseudo-class `name`, which has no arguments.
    fn pseudo_class(&mut self, name: &str, at: usize) -> Parsed<()> {
        if let Some((component, features)) = simple_pseudo_class(name) {
            self.add_pseudo_class(component, features);
            return Ok(());
        }
        match name {
            // CSS 2 wrote these pseudo-elements with a single colon.
            "before" | "after" | "first-line" | "first-letter" => {
                let pseudo = pseudo_element(name, false, at)?;
                self.add_pseudo_element(pseudo);
                Ok(())
            }
            _ if UNSUPPORTED_PSEUDO_CLASSES.contains(&name) => {
                fail_at(at, format!("the pseudo-class `:{name}` is not supported"))
            }
            _ => fail_at(at, format!("unknown pseudo-class `:{}`", short(name))),
        }
    }

    /// Parses the arguments of the pseudo-class `name`, whose opening
    /// parenthesis `input` just returned, and adds it.
    fn parse_functional(&mut self, input: &mut Parser, name: &str, at: usize) -> Parsed<()> {
        let nth = match name {
            "nth-child" => Component::NthChild(parse_nth(input, true, at)?),
            "nth-last-child" => Component::NthLastChild(parse_nth(input, true, at)?),
            "nth-of-type" => Component::NthOfType(parse_nth(input, false, at)?),
            "nth-last-of-type" => Component::NthLastOfType(parse_nth(input, false, at)?),
            "not" => {
                let list = nested(input, |input| {
                    parse_list_of(input, |input| parse_inner(input, self.warnings))
                })?;
                let specificity = self.add_features_of(&list);
                self.add(Component::Not(list), specificity);
                return Ok(());
            }
            "is" | "where" => {
                let list = nested(input, |input| parse_forgiving_list(input, self.warnings))?;
                let specificity = self.add_features_of(&list);
                let specificity = match name {
                    "is" => specificity,
                    _ => Specificity::default(),
                };
                self.add(Component::Is(list), specificity);
                return Ok(());
            }
            _ if UNSUPPORTED_FUNCTIONS.contains(&name) => {
                return fail_at(at, format!("the pseudo-class `:{name}()` is not supported"));
            }
            _ => return fail_at(at, format!("unknown pseudo-class `:{}()`", short(name))),
        };
        self.add_pseudo_class(nth, SelectorFeatures::STRUCTURAL);
        Ok(())
    }

    /// Adds the features of the selectors in `list`, and returns the highest
    /// specificity among them.
    fn add_features_of(&mut self, list: &SelectorList) -> Specificity {
        for selector in list.selectors() {
            self.features |= selector.features;
        }
        let specificities = list.selectors().iter().map(|selector| selector.specificity);
        specificities.max().unwrap_or_default()
    }

    /// Parses the `:hover` and `:active` that may follow `pseudo` if it is a
    /// part of a scrollbar or a control. No other pseudo-class may follow it.
    pub(super) fn parse_part_states(
        &mut self,
        input: &mut Parser,
        pseudo: PseudoElement,
    ) -> Parsed<()> {
        let others_refused = if pseudo.is_scrollbar() {
            "only `:hover` and `:active` may follow a scrollbar pseudo-element"
        } else if pseudo.is_control_part() {
            "only `:hover` and `:active` may follow a control pseudo-element"
        } else {
            return Ok(());
        };
        loop {
            let state = input.state();
            if !matches!(input.next_including_whitespace(), Ok(Token::Colon)) {
                input.reset(&state);
                break;
            }
            self.part_states |= match input.next_including_whitespace() {
                Ok(Token::Ident(name)) if name.eq_ignore_ascii_case("hover") => ElementState::HOVER,
                Ok(Token::Ident(name)) if name.eq_ignore_ascii_case("active") => {
                    ElementState::ACTIVE
                }
                _ => return fail_at(state.position().byte_index(), others_refused),
            };
            self.specificity = self.specificity.add(Specificity::new(0, 1, 0));
        }
        // The states of a part of a control are those of its element.
        if pseudo.is_control_part() && !self.part_states.is_empty() {
            self.features |= SelectorFeatures::STATE;
        }
        Ok(())
    }
}

/// The supported pseudo-class `name` without arguments, and what it depends on.
fn simple_pseudo_class(name: &str) -> Option<(Component, SelectorFeatures)> {
    let state = |flag| (Component::State(flag), SelectorFeatures::STATE);
    Some(match name {
        "root" => (Component::Root, SelectorFeatures::empty()),
        "empty" => (
            Component::Empty,
            SelectorFeatures::STRUCTURAL | SelectorFeatures::EMPTY,
        ),
        "first-child" => (Component::FirstChild, SelectorFeatures::STRUCTURAL),
        "last-child" => (Component::LastChild, SelectorFeatures::STRUCTURAL),
        "only-child" => (Component::OnlyChild, SelectorFeatures::STRUCTURAL),
        "first-of-type" => (Component::FirstOfType, SelectorFeatures::STRUCTURAL),
        "last-of-type" => (Component::LastOfType, SelectorFeatures::STRUCTURAL),
        "only-of-type" => (Component::OnlyOfType, SelectorFeatures::STRUCTURAL),
        "hover" => state(ElementState::HOVER),
        "active" => state(ElementState::ACTIVE),
        "focus" => state(ElementState::FOCUS),
        "focus-visible" => state(ElementState::FOCUS_VISIBLE),
        "disabled" => state(ElementState::DISABLED),
        "checked" => state(ElementState::CHECKED),
        "indeterminate" => state(ElementState::INDETERMINATE),
        "placeholder-shown" => state(ElementState::PLACEHOLDER_SHOWN),
        "read-write" => state(ElementState::READ_WRITE),
        "open" => state(ElementState::OPEN),
        "enabled" => (Component::Enabled, SelectorFeatures::STATE),
        "read-only" => (Component::ReadOnly, SelectorFeatures::STATE),
        "focus-within" => (Component::FocusWithin, SelectorFeatures::STATE),
        _ => return None,
    })
}

/// Parses the name of a pseudo-element after its `::`, which is at the offset
/// `at`.
fn parse_pseudo_element(input: &mut Parser, at: usize) -> Parsed<PseudoElement> {
    match input.next_including_whitespace().cloned() {
        Ok(Token::Ident(name)) => pseudo_element(&name, false, at),
        // Only `select` has a picker.
        Ok(Token::Function(name)) if name.eq_ignore_ascii_case("picker") => {
            nested(input, |input| {
                let select = input.expect_ident_matching("select").is_ok();
                if !select || !input.is_exhausted() {
                    return fail(input, "`::picker()` takes only `select`");
                }
                Ok(PseudoElement::Picker)
            })
        }
        Ok(Token::Function(name)) => pseudo_element(&name, true, at),
        _ => fail_at(at, "`::` must be followed by a name"),
    }
}

/// The pseudo-element `name`. No supported one but `::picker()` is a
/// `function`.
fn pseudo_element(name: &str, function: bool, at: usize) -> Parsed<PseudoElement> {
    let name = name.to_ascii_lowercase();
    let known = PseudoElement::ALL
        .into_iter()
        .find(|known| known.as_str().strip_prefix("::") == Some(&name));
    match known {
        Some(pseudo) if !function => Ok(pseudo),
        _ if UNSUPPORTED_PSEUDO_ELEMENTS.contains(&name.as_str()) => fail_at(
            at,
            format!("the pseudo-element `::{name}` is not supported"),
        ),
        _ => fail_at(at, format!("unknown pseudo-element `::{}`", short(&name))),
    }
}

/// Parses the `An+B` in `:nth-child()` and the like. `of` says whether the
/// standard allows `of <selectors>` after it, which is not supported.
fn parse_nth(input: &mut Parser, of: bool, at: usize) -> Parsed<Nth> {
    const EXPECTED: &str = "expected `An+B`, `odd` or `even`";
    nested(input, |input| {
        let Ok((a, b)) = cssparser::parse_nth(input) else {
            return fail(input, EXPECTED);
        };
        match input.next() {
            Err(_) => Ok(Nth { a, b }),
            Ok(Token::Ident(word)) if of && word.eq_ignore_ascii_case("of") => {
                fail(input, "`of` in `:nth-child()` is not supported")
            }
            Ok(_) => fail(input, EXPECTED),
        }
    })
    // The whole pseudo-class is at fault, not a place inside of it.
    .map_err(|fail| Fail { offset: at, ..fail })
}

/// Pseudo-classes that are valid CSS but not supported.
const UNSUPPORTED_PSEUDO_CLASSES: &[&str] = &[
    "active-view-transition",
    "any-link",
    "autofill",
    "blank",
    "buffering",
    "default",
    "defined",
    "focus-within-visible",
    "fullscreen",
    "future",
    "host",
    "in-range",
    "invalid",
    "link",
    "modal",
    "muted",
    "optional",
    "out-of-range",
    "past",
    "paused",
    "picture-in-picture",
    "playing",
    "popover-open",
    "required",
    "scope",
    "seeking",
    "stalled",
    "target",
    "target-within",
    "user-invalid",
    "user-valid",
    "valid",
    "visited",
    "volume-locked",
    "xr-overlay",
];

/// Functional pseudo-classes that are valid CSS but not supported.
const UNSUPPORTED_FUNCTIONS: &[&str] = &[
    "active-view-transition-type",
    "dir",
    "has",
    "host",
    "host-context",
    "lang",
    "state",
];

/// Pseudo-elements that are valid CSS but not supported.
const UNSUPPORTED_PSEUDO_ELEMENTS: &[&str] = &[
    "-webkit-resizer",
    "-webkit-scrollbar-button",
    "-webkit-scrollbar-track-piece",
    "backdrop",
    "cue",
    "file-selector-button",
    "first-letter",
    "first-line",
    "grammar-error",
    "highlight",
    "marker",
    "part",
    "slotted",
    "spelling-error",
    "target-text",
    "view-transition",
];
