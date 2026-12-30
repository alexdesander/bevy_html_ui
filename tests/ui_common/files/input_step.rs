//! `.input` files: the steps that the recorder plays in Chromium and the
//! tests in this crate. `tests/ui/input-steps.md` describes them for authors
//! of cases.

use std::fmt;

use super::{
    Key,
    text::{finite, number_text},
};

/// A line of an `.input` file. Positions and distances are CSS px in the
/// viewport.
///
/// A step with a selector does what a script would do to the first element
/// that matches it.
#[derive(Clone, PartialEq, Debug)]
pub enum InputStep {
    /// `move X Y`
    Move { x: f32, y: f32 },
    /// `down X Y [button [count]]`: a press. `count` is its place in a row of
    /// clicks, so 2 for the second press of a double click.
    Down {
        x: f32,
        y: f32,
        button: MouseButton,
        count: u32,
    },
    /// `up X Y [button]`
    Up { x: f32, y: f32, button: MouseButton },
    /// `click X Y [count]`: a press and a release of the left button.
    Click { x: f32, y: f32, count: u32 },
    /// `wheel X Y DX DY`
    Wheel { x: f32, y: f32, dx: f32, dy: f32 },
    /// `leave`: the pointer leaves the page.
    Leave,
    /// `key NAME`: a press and a release.
    Key(Key),
    /// `keydown NAME`
    KeyDown(Key),
    /// `keyup NAME`
    KeyUp(Key),
    /// `type TEXT`: a key press for each character.
    Type(String),
    /// `compose TEXT [START END]`: sets the composition of the input method.
    /// The range of the cursor counts characters.
    Compose(String, Option<(usize, usize)>),
    /// `compose-cancel`
    ComposeCancel,
    /// `commit TEXT`: the input method inserts text.
    Commit(String),
    /// `wait MS`: the clock of the page moves forward by exactly this many
    /// milliseconds.
    Wait(f32),
    /// `focus SELECTOR`
    Focus(String),
    /// `scroll SELECTOR X Y`: `scrollTo`. `html` scrolls the viewport.
    Scroll { selector: String, x: f32, y: f32 },
    /// `remove SELECTOR`
    Remove(String),
    /// `hide SELECTOR`: sets `display: none` in the `style` attribute.
    Hide(String),
    /// `show SELECTOR`: removes `display` from the `style` attribute.
    Show(String),
    /// `class SELECTOR +name -name ...`: adds classes, then removes others.
    Class {
        selector: String,
        add: Vec<String>,
        remove: Vec<String>,
    },
    /// `style SELECTOR PROPERTY [VALUE]`: sets a property of the `style`
    /// attribute. An empty value removes it.
    Style {
        selector: String,
        property: String,
        value: String,
    },
    /// `select SELECTOR START END`: `setSelectionRange`.
    Select {
        selector: String,
        start: u32,
        end: u32,
    },
    /// `value SELECTOR TEXT`
    Value { selector: String, text: String },
    /// `check SELECTOR on|off`
    Check { selector: String, checked: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

/// The steps that the lines of an `.input` file name, as
/// [`sidecar`](super::sidecar) gives them. A line that starts with `#` is a
/// comment.
pub fn input_steps(lines: &[String]) -> Result<Vec<InputStep>, String> {
    lines
        .iter()
        .filter(|line| !line.starts_with('#'))
        .map(|line| InputStep::parse(line))
        .collect()
}

impl InputStep {
    /// Reads a line without white space around it.
    pub fn parse(line: &str) -> Result<InputStep, String> {
        InputStep::read(line).ok_or_else(|| {
            format!(
                "`{line}` in a .input file is not a step: move X Y, down X Y [button [count]], up X Y [button], click X Y [count], wheel X Y DX DY, key NAME, keydown NAME, keyup NAME, focus SELECTOR, scroll SELECTOR X Y, remove SELECTOR, hide SELECTOR, show SELECTOR, wait MS, class SELECTOR +name -name ..., style SELECTOR PROPERTY [VALUE], leave, type TEXT, compose TEXT [START END], compose-cancel, commit TEXT, select SELECTOR START END, value SELECTOR TEXT or check SELECTOR on|off (the selector of class and style holds no space)"
            )
        })
    }

    fn read(line: &str) -> Option<InputStep> {
        let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
        match name {
            // The spaces around these texts belong to them.
            "type" => typed_text(rest).map(InputStep::Type),
            "commit" => typed_text(rest).map(InputStep::Commit),
            "compose" => InputStep::read_compose(rest),
            "value" => InputStep::read_value(rest),
            _ => InputStep::read_trimmed(name, rest.trim()),
        }
    }

    fn read_trimmed(name: &str, rest: &str) -> Option<InputStep> {
        let args = Arguments(rest.split_whitespace().collect());
        let selector = || (!rest.is_empty()).then(|| rest.to_owned());
        let step = match (name, args.0.len()) {
            ("move", 2) => InputStep::Move {
                x: args.number(0)?,
                y: args.number(1)?,
            },
            ("down", 2..=4) => InputStep::Down {
                x: args.number(0)?,
                y: args.number(1)?,
                button: args.button(2)?,
                count: args.count(3)?,
            },
            ("up", 2 | 3) => InputStep::Up {
                x: args.number(0)?,
                y: args.number(1)?,
                button: args.button(2)?,
            },
            ("click", 2 | 3) => InputStep::Click {
                x: args.number(0)?,
                y: args.number(1)?,
                count: args.count(2)?,
            },
            ("wheel", 4) => InputStep::Wheel {
                x: args.number(0)?,
                y: args.number(1)?,
                dx: args.number(2)?,
                dy: args.number(3)?,
            },
            ("leave", 0) => InputStep::Leave,
            ("key", 1) => InputStep::Key(Key::parse(args.0[0])?),
            ("keydown", 1) => InputStep::KeyDown(Key::parse(args.0[0])?),
            ("keyup", 1) => InputStep::KeyUp(Key::parse(args.0[0])?),
            ("compose-cancel", 0) => InputStep::ComposeCancel,
            ("wait", 1) => InputStep::Wait(args.number(0).filter(|ms| *ms >= 0.0)?),
            ("focus", _) => InputStep::Focus(selector()?),
            ("remove", _) => InputStep::Remove(selector()?),
            ("hide", _) => InputStep::Hide(selector()?),
            ("show", _) => InputStep::Show(selector()?),
            ("scroll", _) => {
                let (selector, [x, y]) = selector_and_pair(rest)?;
                InputStep::Scroll {
                    selector,
                    x: finite(x)?,
                    y: finite(y)?,
                }
            }
            ("select", _) => {
                let (selector, [start, end]) = selector_and_pair(rest)?;
                InputStep::Select {
                    selector,
                    start: start.parse().ok()?,
                    end: end.parse().ok()?,
                }
            }
            ("class", _) => InputStep::read_class(&args.0)?,
            ("style", _) => InputStep::read_style(rest)?,
            ("check", _) => InputStep::read_check(rest)?,
            _ => return None,
        };
        Some(step)
    }

    /// Reads a text, which may end with the two offsets of the cursor. A text
    /// that has spaces needs the offsets.
    fn read_compose(rest: &str) -> Option<InputStep> {
        let rest = typed_text(rest)?;
        if !rest.contains(' ') {
            return Some(InputStep::Compose(rest, None));
        }
        let mut from_end = rest.rsplitn(3, ' ');
        let end = from_end.next()?.parse().ok()?;
        let start = from_end.next()?.parse().ok()?;
        let text = from_end.next().filter(|text| !text.is_empty())?;
        (start <= end && end <= text.chars().count())
            .then(|| InputStep::Compose(text.to_owned(), Some((start, end))))
    }

    /// Reads a selector without spaces and a text, which may be missing.
    fn read_value(rest: &str) -> Option<InputStep> {
        let (selector, text) = rest.split_once(' ').unwrap_or((rest, ""));
        (!selector.is_empty()).then(|| InputStep::Value {
            selector: selector.to_owned(),
            text: text.to_owned(),
        })
    }

    fn read_class(words: &[&str]) -> Option<InputStep> {
        let (selector, changes) = words.split_first()?;
        let (mut add, mut remove) = (Vec::new(), Vec::new());
        for change in changes {
            let (list, name) = match change.split_at_checked(1)? {
                ("+", name) => (&mut add, name),
                ("-", name) => (&mut remove, name),
                _ => return None,
            };
            if name.is_empty() {
                return None;
            }
            list.push(name.to_owned());
        }
        (!changes.is_empty()).then(|| InputStep::Class {
            selector: (*selector).to_owned(),
            add,
            remove,
        })
    }

    fn read_style(rest: &str) -> Option<InputStep> {
        let (selector, rest) = rest.split_once(' ')?;
        let rest = rest.trim_start();
        let (property, value) = rest.split_once(' ').unwrap_or((rest, ""));
        Some(InputStep::Style {
            selector: selector.to_owned(),
            property: property.to_owned(),
            value: value.trim().to_owned(),
        })
    }

    fn read_check(rest: &str) -> Option<InputStep> {
        let (selector, state) = rest.rsplit_once(' ')?;
        Some(InputStep::Check {
            selector: selector.trim_end().to_owned(),
            checked: match state {
                "on" => true,
                "off" => false,
                _ => return None,
            },
        })
    }

    /// Where the pointer is for the step, if the step has a position.
    pub fn position(&self) -> Option<[f32; 2]> {
        match *self {
            InputStep::Move { x, y }
            | InputStep::Down { x, y, .. }
            | InputStep::Up { x, y, .. }
            | InputStep::Click { x, y, .. }
            | InputStep::Wheel { x, y, .. } => Some([x, y]),
            _ => None,
        }
    }
}

/// `text`, unless it is empty or has a control character.
fn typed_text(text: &str) -> Option<String> {
    (!text.is_empty() && !text.chars().any(char::is_control)).then(|| text.to_owned())
}

/// Splits a selector, which may have spaces, from the two words after it.
fn selector_and_pair(rest: &str) -> Option<(String, [&str; 2])> {
    let mut from_end = rest.rsplitn(3, ' ');
    let (second, first) = (from_end.next()?, from_end.next()?);
    let selector = from_end.next()?.trim_end();
    (!selector.is_empty()).then(|| (selector.to_owned(), [first, second]))
}

/// The words after the name of a step.
struct Arguments<'a>(Vec<&'a str>);

impl Arguments<'_> {
    fn number(&self, index: usize) -> Option<f32> {
        finite(self.0.get(index)?)
    }

    /// The left button if there is no such word.
    fn button(&self, index: usize) -> Option<MouseButton> {
        match self.0.get(index) {
            None => Some(MouseButton::Left),
            Some(name) => MouseButton::ALL
                .into_iter()
                .find(|button| button.name() == *name),
        }
    }

    /// A number of clicks. 1 if there is no such word.
    fn count(&self, index: usize) -> Option<u32> {
        match self.0.get(index) {
            None => Some(1),
            Some(count) => count.parse().ok().filter(|count| *count > 0),
        }
    }
}

impl MouseButton {
    pub const ALL: [MouseButton; 3] = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];

    /// The name in an `.input` file and in the DevTools protocol.
    pub fn name(self) -> &'static str {
        match self {
            MouseButton::Left => "left",
            MouseButton::Right => "right",
            MouseButton::Middle => "middle",
        }
    }
}

/// Writes the step as [`InputStep::parse`] reads it, with numbers in their
/// shortest form. Fixtures name their steps so.
impl fmt::Display for InputStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = |number: &f32| number_text(*number);
        match self {
            InputStep::Move { x, y } => write!(f, "move {} {}", n(x), n(y)),
            InputStep::Down {
                x,
                y,
                button,
                count,
            } => {
                write!(f, "down {} {} {}", n(x), n(y), button.name())?;
                match count {
                    1 => Ok(()),
                    count => write!(f, " {count}"),
                }
            }
            InputStep::Up { x, y, button } => write!(f, "up {} {} {}", n(x), n(y), button.name()),
            InputStep::Click { x, y, count } => write!(f, "click {} {} {count}", n(x), n(y)),
            InputStep::Wheel { x, y, dx, dy } => {
                write!(f, "wheel {} {} {} {}", n(x), n(y), n(dx), n(dy))
            }
            InputStep::Leave => write!(f, "leave"),
            InputStep::Key(key) => write!(f, "key {key}"),
            InputStep::KeyDown(key) => write!(f, "keydown {key}"),
            InputStep::KeyUp(key) => write!(f, "keyup {key}"),
            InputStep::Type(text) => write!(f, "type {text}"),
            InputStep::Compose(text, None) => write!(f, "compose {text}"),
            InputStep::Compose(text, Some((start, end))) => {
                write!(f, "compose {text} {start} {end}")
            }
            InputStep::ComposeCancel => write!(f, "compose-cancel"),
            InputStep::Commit(text) => write!(f, "commit {text}"),
            InputStep::Wait(ms) => write!(f, "wait {}", n(ms)),
            InputStep::Focus(selector) => write!(f, "focus {selector}"),
            InputStep::Scroll { selector, x, y } => {
                write!(f, "scroll {selector} {} {}", n(x), n(y))
            }
            InputStep::Remove(selector) => write!(f, "remove {selector}"),
            InputStep::Hide(selector) => write!(f, "hide {selector}"),
            InputStep::Show(selector) => write!(f, "show {selector}"),
            InputStep::Class {
                selector,
                add,
                remove,
            } => {
                write!(f, "class {selector}")?;
                add.iter().try_for_each(|name| write!(f, " +{name}"))?;
                remove.iter().try_for_each(|name| write!(f, " -{name}"))
            }
            InputStep::Style {
                selector,
                property,
                value,
            } => {
                write!(f, "style {selector} {property}")?;
                write_optional(f, value)
            }
            InputStep::Select {
                selector,
                start,
                end,
            } => write!(f, "select {selector} {start} {end}"),
            InputStep::Value { selector, text } => {
                write!(f, "value {selector}")?;
                write_optional(f, text)
            }
            InputStep::Check { selector, checked } => {
                write!(
                    f,
                    "check {selector} {}",
                    if *checked { "on" } else { "off" }
                )
            }
        }
    }
}

/// Writes a last argument, which is left out if it is empty.
fn write_optional(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
    if text.is_empty() {
        Ok(())
    } else {
        write!(f, " {text}")
    }
}
