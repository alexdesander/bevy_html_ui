//! Differences from Chromium, and the exceptions that excuse them.
//!
//! `tests/ui/exceptions.txt` has a line for each known difference:
//!
//! ```text
//! <kind> <case> <element path> — <reason>
//! picture <case> <max percent>/<max difference> — <reason>
//! ```
//!
//! A line that excuses nothing is an error, so the file always lists exactly
//! the real differences.

use std::{fs, path::Path};

/// The text of `tests/ui/exceptions.txt`.
pub fn exceptions() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ui/exceptions.txt");
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The comparison that finds a difference. An exception starts with its name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Tree,
    Selector,
    Style,
    Box,
    Order,
    Picture,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Tree,
        Kind::Selector,
        Kind::Style,
        Kind::Box,
        Kind::Order,
        Kind::Picture,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Tree => "tree",
            Kind::Selector => "selector",
            Kind::Style => "style",
            Kind::Box => "box",
            Kind::Order => "order",
            Kind::Picture => "picture",
        }
    }
}

/// A node of a case where this crate differs from Chromium.
#[derive(Clone, PartialEq, Debug)]
pub struct Difference {
    /// The case, as `group/name.html`.
    pub case: String,
    /// The path of the node, as `0/1/3`.
    pub path: String,
    /// What differs, as the test reports it.
    pub message: String,
}

/// How much the picture of a case differs from Chromium's.
#[derive(Clone, PartialEq, Debug)]
pub struct PictureDifference {
    /// The case, as `group/name.html`.
    pub case: String,
    /// How many of the pixels differ, in percent.
    pub percent: f64,
    /// The farthest that a pixel is off in a channel, of 255.
    pub difference: u8,
    /// What differs, as the test reports it.
    pub message: String,
}

impl PictureDifference {
    /// Whether the picture passes without an exception.
    pub fn is_small(&self) -> bool {
        PictureBound::DEFAULT.holds(self)
    }
}

/// How much a picture may differ from Chromium's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PictureBound {
    /// How many of the pixels may differ, in percent.
    pub percent: f64,
    /// How far a pixel may be off in a channel, of 255.
    pub difference: u8,
}

impl PictureBound {
    /// The bound of a picture without an exception.
    pub const DEFAULT: PictureBound = PictureBound {
        percent: 0.5,
        difference: 96,
    };

    /// Reads `<max percent>/<max difference>`, such as `1.5/120`.
    fn parse(text: &str) -> Option<PictureBound> {
        let (percent, difference) = text.split_once('/')?;
        let percent: f64 = percent.parse().ok()?;
        (0.0..=100.0).contains(&percent).then_some(())?;
        Some(PictureBound {
            percent,
            difference: difference.parse().ok()?,
        })
    }

    fn holds(self, picture: &PictureDifference) -> bool {
        picture.percent <= self.percent && picture.difference <= self.difference
    }
}

/// Passes if `exceptions` names exactly `differences`, which the comparison
/// `kind` found.
///
/// Fails with each difference that has no exception, each exception of this
/// kind without a difference, and each malformed line of any kind. Pictures
/// have [`check_pictures`].
pub fn check_differences(
    kind: Kind,
    differences: &[Difference],
    exceptions: &str,
) -> Result<(), String> {
    let (mut exceptions, mut failures) = read_exceptions(exceptions);
    exceptions.retain(|exception| exception.kind == kind);
    let excuses = |exception: &Exception, difference: &Difference| {
        exception.case == difference.case && exception.target == difference.path
    };
    for exception in &exceptions {
        if !differences
            .iter()
            .any(|difference| excuses(exception, difference))
        {
            failures.push(exception.stale("this crate matches Chromium there"));
        }
    }
    for difference in differences {
        if !exceptions
            .iter()
            .any(|exception| excuses(exception, difference))
        {
            failures.push(difference.message.clone());
        }
    }
    result(failures)
}

/// Passes if each of `pictures` is within [`PictureBound::DEFAULT`], or
/// within the bound of its one exception. `pictures` has every picture case.
///
/// Fails with each other picture, each exception for a picture that needs
/// none, has another or is missing, and each malformed line of any kind.
pub fn check_pictures(pictures: &[PictureDifference], exceptions: &str) -> Result<(), String> {
    let (mut exceptions, mut failures) = read_exceptions(exceptions);
    exceptions.retain(|exception| exception.kind == Kind::Picture);
    for (index, exception) in exceptions.iter().enumerate() {
        let picture = pictures
            .iter()
            .find(|picture| picture.case == exception.case);
        let repeated = exceptions[..index]
            .iter()
            .any(|other| other.case == exception.case);
        match picture {
            None => failures.push(exception.stale("no picture of the case was compared")),
            Some(picture) if picture.is_small() => {
                failures.push(exception.stale("the picture passes without it"));
            }
            Some(_) if repeated => failures.push(exception.stale("another line names the case")),
            Some(_) => {}
        }
    }
    for picture in pictures {
        let excused = exceptions
            .iter()
            .find(|exception| exception.case == picture.case)
            .and_then(|exception| PictureBound::parse(exception.target))
            .is_some_and(|bound| bound.holds(picture));
        if !picture.is_small() && !excused {
            failures.push(picture.message.clone());
        }
    }
    result(failures)
}

fn result(failures: Vec<String>) -> Result<(), String> {
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

/// A line of `exceptions.txt`.
struct Exception<'a> {
    number: usize,
    line: &'a str,
    kind: Kind,
    case: &'a str,
    /// The path of an element, or the bound of a picture.
    target: &'a str,
}

/// The exceptions of all kinds, and a message for each malformed line.
fn read_exceptions(exceptions: &str) -> (Vec<Exception<'_>>, Vec<String>) {
    let (mut found, mut failures) = (Vec::new(), Vec::new());
    for (line, number) in exceptions.lines().zip(1..) {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        match Exception::parse(line, number) {
            Ok(exception) => found.push(exception),
            Err(problem) => failures.push(format!("exceptions.txt line {number}: {problem}")),
        }
    }
    (found, failures)
}

impl<'a> Exception<'a> {
    fn parse(line: &'a str, number: usize) -> Result<Exception<'a>, String> {
        let words: Vec<&str> = line.split_whitespace().take(5).collect();
        let kind = Kind::ALL
            .into_iter()
            .find(|kind| Some(&kind.name()) == words.first());
        let (case, target) = match words[..] {
            [_, case, target, "—", _] if is_target(kind, target) => (case, target),
            _ => {
                let format = match kind {
                    Some(Kind::Picture) => "picture <case> <max percent>/<max difference>",
                    _ => "<kind> <case> <element path>",
                };
                return Err(format!("`{line}` is not `{format} — <reason>`"));
            }
        };
        let kind = kind.ok_or_else(|| {
            format!(
                "unknown kind `{}` (one of {})",
                words[0],
                Kind::ALL.map(Kind::name).join(", ")
            )
        })?;
        Ok(Exception {
            number,
            line,
            kind,
            case,
            target,
        })
    }

    /// The message that the exception is not needed.
    fn stale(&self, reason: &str) -> String {
        format!(
            "exceptions.txt line {}: stale exception `{}`: {reason}",
            self.number, self.line
        )
    }
}

/// Whether a line of `kind` may have `target` after its case.
fn is_target(kind: Option<Kind>, target: &str) -> bool {
    match kind {
        Some(Kind::Picture) => PictureBound::parse(target).is_some(),
        _ => target
            .split('/')
            .all(|index| index.parse::<usize>().is_ok()),
    }
}
