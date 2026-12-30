//! Resolving custom properties whose values refer to each other.

use std::{collections::HashMap, sync::Arc};

use smol_str::SmolStr;

use super::substitution::{Found, Piece, Walk, is_whitespace, parse_template};
use crate::{
    Location,
    css::{CssWide, css_wide},
    style::{Report, StyleOrigin, styler::Budget},
};

/// A custom property of one element whose value holds `var()`.
pub(super) struct Pending<'a> {
    name: &'a str,
    text: Arc<str>,
    source: StyleOrigin,
    location: Location,
    state: State,
}

impl<'a> Pending<'a> {
    pub(super) fn new(
        name: &'a str,
        text: Arc<str>,
        source: StyleOrigin,
        location: Location,
    ) -> Pending<'a> {
        Pending {
            name,
            text,
            source,
            location,
            state: State::Waiting,
        }
    }
}

enum State {
    Waiting,
    /// The frame at this index is substituting it.
    Resolving(usize),
    /// Resolved to a value, or to none if it is invalid.
    Done(Option<Arc<str>>),
}

/// The substitution of one pending property. It pauses while a property that
/// it refers to is resolved.
struct Frame {
    /// The index of the property in [`Resolver::pending`].
    entry: usize,
    pieces: Vec<Piece>,
    walk: Walk,
    /// Whether the property turned out to be part of a cycle.
    in_cycle: bool,
}

/// Resolves the pending properties of one element.
///
/// This is the recursion that the standard describes, with an explicit stack
/// so that a long chain of properties cannot overflow the thread's:
///
/// - A `var()` of a property that is not resolved yet pauses the
///   substitution, and that property is resolved first.
/// - A `var()` of a property that is being substituted closes a cycle. Every
///   frame from that property to the top of the stack becomes invalid.
/// - A property on a cycle takes no more fallbacks.
/// - Every `var()` is followed, even after one has failed, so that every
///   cycle is found.
///
/// Each value is read once.
pub(super) struct Resolver<'a, 'b> {
    pending: Vec<Pending<'a>>,
    /// The index in `pending` of each name.
    index: HashMap<&'a str, usize>,
    /// The values that need no substitution, inherited or declared.
    values: &'b HashMap<SmolStr, Arc<str>>,
    /// The substitutions under way. Each one waits for the next.
    frames: Vec<Frame>,
    budget: &'b mut Budget,
    report: &'b mut Report<'b>,
}

impl<'a, 'b> Resolver<'a, 'b> {
    pub(super) fn new(
        pending: Vec<Pending<'a>>,
        values: &'b HashMap<SmolStr, Arc<str>>,
        budget: &'b mut Budget,
        report: &'b mut Report<'b>,
    ) -> Resolver<'a, 'b> {
        let names = pending.iter().enumerate();
        Resolver {
            index: names.map(|(index, entry)| (entry.name, index)).collect(),
            pending,
            values,
            frames: Vec::new(),
            budget,
            report,
        }
    }

    /// The value of each pending property, or none if it is invalid.
    pub(super) fn resolve_all(
        mut self,
    ) -> impl Iterator<Item = (&'a str, Option<Arc<str>>)> + use<'a> {
        // The highest precedence comes first. Starting from the lowest gives
        // the diagnostics of one block in the order of its declarations.
        for entry in (0..self.pending.len()).rev() {
            self.resolve(entry);
        }
        self.pending.into_iter().map(|entry| match entry.state {
            State::Done(value) => (entry.name, value),
            State::Waiting | State::Resolving(_) => (entry.name, None),
        })
    }

    /// Resolves the pending property `entry` and those it refers to.
    fn resolve(&mut self, entry: usize) {
        if !matches!(self.pending[entry].state, State::Waiting) {
            return;
        }
        self.start(entry);
        while let Some(mut frame) = self.frames.pop() {
            let text = self.pending[frame.entry].text.clone();
            let mut wait = None;
            let in_cycle = &mut frame.in_cycle;
            let done = frame.walk.run(&frame.pieces, &text, &mut |name| {
                let Some(&entry) = self.index.get(name) else {
                    return match self.values.get(name) {
                        Some(value) => Found::Value(value.clone()),
                        None => Found::Absent {
                            fallback: !*in_cycle,
                        },
                    };
                };
                match &self.pending[entry].state {
                    State::Done(Some(value)) => Found::Value(value.clone()),
                    State::Done(None) => Found::Absent {
                        fallback: !*in_cycle,
                    },
                    State::Waiting => {
                        wait = Some(entry);
                        Found::Wait
                    }
                    &State::Resolving(at) => {
                        // The cycle is the frames from that one up, and this
                        // one, which is off the stack.
                        self.budget.spend(self.frames.len() - at + 1);
                        for frame in &mut self.frames[at..] {
                            frame.in_cycle = true;
                        }
                        *in_cycle = true;
                        Found::Absent { fallback: false }
                    }
                }
            });
            match wait {
                Some(entry) if !done => {
                    self.frames.push(frame);
                    self.start(entry);
                }
                _ => self.finish(frame, text.len()),
            }
        }
    }

    /// Starts substituting `entry`, or settles it at once if that cannot work.
    fn start(&mut self, entry: usize) {
        if self.budget.exhausted() {
            self.pending[entry].state = State::Done(None);
            return;
        }
        let pending = &mut self.pending[entry];
        match parse_template(&pending.text) {
            Ok(pieces) => {
                pending.state = State::Resolving(self.frames.len());
                self.frames.push(Frame {
                    entry,
                    pieces,
                    walk: Walk::default(),
                    in_cycle: false,
                });
            }
            Err(invalid) => {
                if let Some(message) = invalid.message(pending.name) {
                    (self.report)(pending.source, pending.location, message);
                }
                pending.state = State::Done(None);
            }
        }
    }

    /// Settles the property of `frame`, whose substitution has ended after
    /// reading `read` bytes.
    fn finish(&mut self, frame: Frame, read: usize) {
        let (result, produced) = frame.walk.finish();
        self.budget.spend(read + produced);
        let entry = &mut self.pending[frame.entry];
        let name = entry.name;
        let value = match result {
            _ if frame.in_cycle => {
                (self.report)(
                    entry.source,
                    entry.location,
                    format!("`{name}` is part of a `var()` cycle, so it is invalid"),
                );
                None
            }
            // A substitution can leave a CSS-wide keyword, which applies as
            // one.
            Ok(value) => match css_wide(&value) {
                Ok(Some(CssWide::Initial)) => None,
                Ok(Some(CssWide::Inherit | CssWide::Unset)) => self.values.get(name).cloned(),
                _ => Some(Arc::from(value.trim_matches(is_whitespace))),
            },
            Err(invalid) => {
                if let Some(message) = invalid.message(name) {
                    (self.report)(entry.source, entry.location, message);
                }
                None
            }
        };
        entry.state = State::Done(value);
    }
}
