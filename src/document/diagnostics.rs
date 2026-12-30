//! The diagnostics that a document returns, each of them once.

use std::collections::HashSet;

use super::Document;
use crate::{
    Diagnostic, Location,
    limits::MAX_DIAGNOSTICS,
    style::{StyleDiagnostic, StyleOrigin},
};

/// How many diagnostics a document remembers as returned. Once that many are
/// remembered, new ones are left out until the sheets are set again.
pub(super) const MAX_REPORTED: usize = MAX_DIAGNOSTICS * 4;

/// A diagnostic about the whole document.
fn about_document(message: String) -> StyleDiagnostic {
    StyleDiagnostic {
        origin: StyleOrigin::Document,
        diagnostic: Diagnostic {
            location: Location::START,
            message,
        },
    }
}

/// Collects the diagnostics of one styling pass, at most [`MAX_DIAGNOSTICS`].
pub(super) struct Collector {
    /// The diagnostics that the document returned before, and the new ones.
    reported: HashSet<StyleDiagnostic>,
    found: Vec<StyleDiagnostic>,
    /// Whether the pass found more than it returns.
    left_out: bool,
    /// Whether this pass filled `reported`.
    filled: bool,
}

impl Collector {
    /// Starts a pass of a document that returned `reported` before.
    pub(super) fn new(reported: HashSet<StyleDiagnostic>) -> Collector {
        Collector {
            reported,
            found: Vec::new(),
            left_out: false,
            filled: false,
        }
    }

    /// Adds a problem, unless it was returned before.
    fn add(&mut self, origin: StyleOrigin, location: Location, message: String) {
        let diagnostic = StyleDiagnostic {
            origin,
            diagnostic: Diagnostic { location, message },
        };
        if self.reported.len() < MAX_REPORTED && self.reported.insert(diagnostic.clone()) {
            if self.found.len() < MAX_DIAGNOSTICS {
                self.found.push(diagnostic);
            } else {
                self.left_out = true;
            }
            self.filled = self.reported.len() == MAX_REPORTED;
        }
    }

    /// Adds a problem of the whole document.
    pub(super) fn add_about_document(&mut self, message: String) {
        self.add(StyleOrigin::Document, Location::START, message);
    }

    /// [`add`](Self::add) as the function that the style module reports to.
    pub(super) fn report(&mut self) -> impl FnMut(StyleOrigin, Location, String) {
        |origin, location, message| self.add(origin, location, message)
    }

    /// Ends the pass. Returns its diagnostics and all that the document has
    /// returned so far.
    ///
    /// If problems were left out, the last diagnostic says so.
    pub(super) fn finish(mut self) -> (Vec<StyleDiagnostic>, HashSet<StyleDiagnostic>) {
        let notice = if self.filled {
            format!(
                "more than {MAX_REPORTED} warnings: further new ones are not reported until the stylesheets change"
            )
        } else if self.left_out {
            format!("more than {MAX_DIAGNOSTICS} warnings: further ones are left out")
        } else {
            return (self.found, self.reported);
        };
        if self.found.len() == MAX_DIAGNOSTICS {
            self.found.pop();
        }
        self.found.push(about_document(notice));
        (self.found, self.reported)
    }
}

impl Document {
    /// Adds `message`, a problem of the whole document that layout or paint
    /// found, to `diagnostics`, unless it was returned before.
    pub(super) fn report(&mut self, message: String, diagnostics: &mut Vec<StyleDiagnostic>) {
        let diagnostic = about_document(message);
        if diagnostics.len() < MAX_DIAGNOSTICS
            && self.reported.len() < MAX_REPORTED
            && self.reported.insert(diagnostic.clone())
        {
            diagnostics.push(diagnostic);
        }
    }
}
