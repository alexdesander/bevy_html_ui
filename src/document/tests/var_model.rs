//! The resolver of custom properties against a simple recursive model, on
//! random sets of properties.

use super::*;
use crate::test_support::Random;
use std::collections::{HashMap, HashSet};

/// A piece of a generated custom property value.
enum Piece {
    Literal(&'static str),
    /// `var(name)`, or `var(name, fallback)`.
    Var(&'static str, Option<Vec<Piece>>),
}

fn pieces_css(pieces: &[Piece]) -> String {
    let pieces: Vec<String> = pieces
        .iter()
        .map(|piece| match piece {
            Piece::Literal(literal) => literal.to_string(),
            Piece::Var(name, None) => format!("var({name})"),
            Piece::Var(name, Some(fallback)) => {
                format!("var({name}, {})", pieces_css(fallback))
            }
        })
        .collect();
    pieces.join(" ")
}

/// The properties that a generated element may declare. Its parent declares
/// `--p` and `--q` too.
const DECLARABLE: [&str; 8] = ["--a", "--b", "--c", "--d", "--e", "--f", "--p", "--q"];
/// The properties that a generated value may refer to. Only the parent declares
/// `--r`, and nothing declares `--m`.
const REFERABLE: [&str; 10] = [
    "--a", "--b", "--c", "--d", "--e", "--f", "--p", "--q", "--r", "--m",
];
const PARENT: [(&str, &str); 3] = [("--p", "p1"), ("--q", "q1"), ("--r", "r1")];

impl Random {
    /// A random value of `least` to three pieces.
    fn value(&mut self, depth: usize, least: usize) -> Vec<Piece> {
        let count = least + self.below(4 - least);
        (0..count)
            .map(|_| match self.below(5) {
                0 | 1 => Piece::Literal(["1px", "x", "y2"][self.below(3)]),
                2 => Piece::Var(REFERABLE[self.below(REFERABLE.len())], None),
                _ => {
                    let fallback = (depth < 3).then(|| self.value(depth + 1, 0));
                    Piece::Var(REFERABLE[self.below(REFERABLE.len())], fallback)
                }
            })
            .collect()
    }
}

/// The reference model. It resolves custom properties as the standard describes
/// it, recursively and without limits.
///
/// A fallback is followed only if its property has no value. A property is
/// invalid if it is on a cycle of the references that are followed.
///
/// Two rules are those of Chromium 158: a property that is known to be on a
/// cycle follows no more fallbacks, and every `var()` of a value is followed,
/// even after one of them failed.
struct Model<'a> {
    declared: &'a HashMap<&'static str, Vec<Piece>>,
    done: HashMap<&'static str, Option<String>>,
    stack: Vec<&'static str>,
    in_cycle: HashSet<&'static str>,
}

impl Model<'_> {
    fn resolve(&mut self, name: &'static str) -> Option<String> {
        let Some(value) = self.declared.get(name) else {
            return PARENT
                .iter()
                .find(|(parent, _)| *parent == name)
                .map(|(_, value)| value.to_string());
        };
        if let Some(result) = self.done.get(name) {
            return result.clone();
        }
        if let Some(start) = self.stack.iter().position(|&on| on == name) {
            self.in_cycle.extend(&self.stack[start..]);
            return None;
        }
        self.stack.push(name);
        let result = self.substitute(value);
        self.stack.pop();
        let result = result.filter(|_| !self.in_cycle.contains(name));
        self.done.insert(name, result.clone());
        result
    }

    /// Whether the property being resolved is known to be on a cycle.
    fn on_cycle(&self) -> bool {
        self.stack
            .last()
            .is_some_and(|name| self.in_cycle.contains(name))
    }

    fn substitute(&mut self, pieces: &[Piece]) -> Option<String> {
        let mut out = Some(Vec::new());
        for piece in pieces {
            let text = match piece {
                Piece::Literal(literal) => Some(literal.to_string()),
                Piece::Var(name, fallback) => match (self.resolve(name), fallback) {
                    (Some(value), _) => Some(value),
                    (None, Some(fallback)) if !self.on_cycle() => self.substitute(fallback),
                    (None, _) => None,
                },
            };
            out = out.zip(text).map(|(mut out, text)| {
                out.push(text);
                out
            });
        }
        out.map(|out| out.join(" "))
    }
}

/// The value that the model gives to every name in [`REFERABLE`], with each run
/// of whitespace as one space. The model resolves the properties in `order`
/// first.
fn model_results(
    declared: &HashMap<&'static str, Vec<Piece>>,
    order: &[&'static str],
) -> Vec<Option<String>> {
    let mut model = Model {
        declared,
        done: HashMap::new(),
        stack: Vec::new(),
        in_cycle: HashSet::new(),
    };
    for &name in order {
        model.resolve(name);
    }
    REFERABLE
        .map(|name| model.resolve(name).as_deref().map(normal))
        .into()
}

fn normal(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Styles the property set of `seed` and compares every custom property with
/// the model.
///
/// `Ok(true)` means that all are the same. `Ok(false)` means that the results
/// of the model depend on the order in which it resolves the properties. Those
/// of Chromium depend on their names in the same way. An error lists the
/// differences.
fn resolver_agrees_with_the_model(seed: u64) -> Result<bool, String> {
    let mut random = Random::new(seed);
    let mut names = DECLARABLE.to_vec();
    let shuffle = |names: &mut Vec<&'static str>, random: &mut Random| {
        for i in (1..names.len()).rev() {
            names.swap(i, random.below(i + 1));
        }
    };
    // The declaration order is the order of `names`.
    shuffle(&mut names, &mut random);
    names.truncate(2 + random.below(DECLARABLE.len() - 1));
    let declared: Vec<(&'static str, Vec<Piece>)> = names
        .iter()
        .map(|&name| (name, random.value(0, 1)))
        .collect();
    let css = format!(
        "#p {{ {} }} #a {{ {} }}",
        PARENT
            .map(|(name, value)| format!("{name}: {value}"))
            .join("; "),
        declared
            .iter()
            .map(|(name, value)| format!("{name}: {}", pieces_css(value)))
            .collect::<Vec<_>>()
            .join("; ")
    );
    let declared: HashMap<_, _> = declared.into_iter().collect();
    let expected = model_results(&declared, &names);
    let mut order = names.clone();
    for _ in 0..8 {
        shuffle(&mut order, &mut random);
        if model_results(&declared, &order) != expected {
            return Ok(false);
        }
    }
    let (document, _) = styled(&css, "<div id=\"p\"><p id=\"a\"></p></div>");
    let custom = &document
        .style(document.dom().element_by_id("a").unwrap())
        .unwrap()
        .custom;
    let differences: Vec<String> = REFERABLE
        .into_iter()
        .zip(expected)
        .map(|(name, expected)| (name, expected, custom.get(name).map(normal)))
        .filter(|(_, expected, found)| expected != found)
        .map(|(name, expected, found)| format!("{name}: model {expected:?}, resolver {found:?}"))
        .collect();
    match differences.is_empty() {
        true => Ok(true),
        false => Err(format!(
            "seed {seed}: {css}\n  {}",
            differences.join("\n  ")
        )),
    }
}

#[test]
fn the_resolver_agrees_with_a_recursive_model_on_random_property_sets() {
    let results: Vec<_> = (0..4000).map(resolver_agrees_with_the_model).collect();
    let compared = results
        .iter()
        .filter(|result| result != &&Ok(false))
        .count();
    // Sets whose result depends on the order are left out. They must be few.
    assert!(compared >= 3600, "{compared}");
    let failures: Vec<&String> = results
        .iter()
        .filter_map(|result| result.as_ref().err())
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {compared} differ, first ones:\n{}",
        failures.len(),
        failures[..failures.len().min(10)]
            .iter()
            .map(|failure| failure.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn random_set_3337_follows_the_vars_after_one_without_a_value_into_a_cycle() {
    // Reduced: in `--b: var(--m) var(--c); --c: var(--b, 1px)` Chromium finds the cycle.
    assert_eq!(resolver_agrees_with_the_model(3337), Ok(true));
}

#[test]
fn random_set_3720_follows_no_fallback_of_a_property_found_on_a_cycle() {
    // Reduced: in `--a: var(--b, var(--c)); --b: var(--a); --c: var(--a, 1px)` Chromium gives `--c` 1px.
    assert_eq!(resolver_agrees_with_the_model(3720), Ok(true));
}
