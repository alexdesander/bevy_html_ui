//! Media queries, as `@media`, `@import` and the `media` attribute have them.
//!
//! Media types, `width` and `height` with their `min-` and `max-` forms and
//! the range syntax, `and`, `or`, `not` and lists separated by commas are
//! supported.
//!
//! As the standard says, a part of a query with a feature or a value that is
//! not understood is unknown. It never matches, not even under `not`. A query
//! that breaks the grammar never matches either. The others in its list are
//! kept.

mod parse;
#[cfg(test)]
mod tests;

pub(super) use parse::parse_list;

use super::{parsing::parser, source::Source};
use crate::{Diagnostic, Location, Viewport, limits::MAX_CSS_BYTES};

/// A list of media queries separated by commas. It matches if any query does.
/// An empty list always matches.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct MediaQueryList {
    queries: Vec<MediaQuery>,
}

#[derive(Clone, PartialEq, Debug)]
enum MediaQuery {
    /// A query that breaks the grammar. It never matches.
    Invalid,
    Valid {
        negated: bool,
        /// Whether the media type is `all` or `screen`. Documents are always
        /// shown on a screen.
        screen: bool,
        condition: Option<Condition>,
    },
}

#[derive(Clone, PartialEq, Debug)]
enum Condition {
    /// A comparison of `width` or `height` with a length.
    Compare(Axis, Comparison, MediaLength),
    Not(Box<Condition>),
    And(Vec<Condition>),
    Or(Vec<Condition>),
    /// A feature or a value that is not understood.
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Axis {
    Width,
    Height,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Comparison {
    Less,
    LessOrEqual,
    Equal,
    GreaterOrEqual,
    Greater,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct MediaLength {
    value: f32,
    unit: Unit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Unit {
    Px,
    /// `em` and `rem`, which in a media query are the initial font size.
    Em,
    Vw,
    Vh,
    Vmin,
    Vmax,
}

/// The initial font size in px, which `em` and `rem` stand for in a query.
const INITIAL_FONT_SIZE: f32 = 16.0;

impl MediaQueryList {
    /// Parses a list of media queries, such as the value of a `media`
    /// attribute. `start` is where `input` starts in its file. Each query that
    /// breaks the grammar gives a diagnostic and never matches.
    pub fn parse(input: &str, start: Location) -> (MediaQueryList, Vec<Diagnostic>) {
        let mut source = Source::new(input, start);
        if input.len() > MAX_CSS_BYTES {
            source.warn(
                0,
                "a media query list this long is ignored and never matches",
            );
            let list = MediaQueryList {
                queries: vec![MediaQuery::Invalid],
            };
            return (list, source.into_diagnostics());
        }
        let list = parse_list(&mut parser(input), &mut source);
        (list, source.into_diagnostics())
    }

    /// Whether the list matches a document shown in `viewport`.
    pub fn matches(&self, viewport: &Viewport) -> bool {
        self.queries.is_empty() || self.queries.iter().any(|query| query.matches(viewport))
    }
}

impl MediaQuery {
    fn matches(&self, viewport: &Viewport) -> bool {
        let MediaQuery::Valid {
            negated,
            screen,
            condition,
        } = self
        else {
            return false;
        };
        let result = if *screen {
            condition
                .as_ref()
                .map_or(Some(true), |condition| condition.evaluate(viewport))
        } else {
            Some(false)
        };
        // Unknown stays unknown under `not`, and unknown never matches.
        result.map(|result| result != *negated) == Some(true)
    }
}

impl Condition {
    /// Whether the condition holds, or `None` if it is unknown.
    fn evaluate(&self, viewport: &Viewport) -> Option<bool> {
        match self {
            Condition::Compare(axis, comparison, length) => {
                let size = match axis {
                    Axis::Width => viewport.width,
                    Axis::Height => viewport.height,
                };
                Some(comparison.holds(size, length.px(viewport)))
            }
            Condition::Not(inner) => inner.evaluate(viewport).map(|result| !result),
            Condition::And(all) => evaluate_all(all, false, viewport),
            Condition::Or(any) => evaluate_all(any, true, viewport),
            Condition::Unknown => None,
        }
    }
}

/// Evaluates conditions that are joined by `and` or `or`. A single result that
/// equals `decisive` is the result of all of them. Otherwise a single unknown
/// one makes the result unknown.
fn evaluate_all(conditions: &[Condition], decisive: bool, viewport: &Viewport) -> Option<bool> {
    let mut combined = Some(!decisive);
    for condition in conditions {
        match condition.evaluate(viewport) {
            Some(result) if result == decisive => return Some(decisive),
            Some(_) => {}
            None => combined = None,
        }
    }
    combined
}

impl Comparison {
    fn holds(self, a: f32, b: f32) -> bool {
        match self {
            Comparison::Less => a < b,
            Comparison::LessOrEqual => a <= b,
            Comparison::Equal => a == b,
            Comparison::GreaterOrEqual => a >= b,
            Comparison::Greater => a > b,
        }
    }

    /// The comparison with its sides swapped: `a < b` is `b > a`.
    fn flipped(self) -> Self {
        match self {
            Comparison::Less => Comparison::Greater,
            Comparison::LessOrEqual => Comparison::GreaterOrEqual,
            Comparison::Equal => Comparison::Equal,
            Comparison::GreaterOrEqual => Comparison::LessOrEqual,
            Comparison::Greater => Comparison::Less,
        }
    }
}

impl MediaLength {
    const ZERO: Self = Self {
        value: 0.0,
        unit: Unit::Px,
    };

    fn px(self, viewport: &Viewport) -> f32 {
        let (width, height) = (viewport.width / 100.0, viewport.height / 100.0);
        self.value
            * match self.unit {
                Unit::Px => 1.0,
                Unit::Em => INITIAL_FONT_SIZE,
                Unit::Vw => width,
                Unit::Vh => height,
                Unit::Vmin => width.min(height),
                Unit::Vmax => width.max(height),
            }
    }
}
