//! Finds which sources and loops an expression reads, and admits bindings
//! only within the limits of a document.

use super::push_new;
use crate::{
    Location,
    bind::{
        Expression, Template,
        document::{
            definition::{Code, LoopDef, Reads},
            scope::{Name, resolve},
            source_table::{SourceTable, TRANSLATOR},
        },
    },
    diagnostic::Diagnostics,
    limits::{MAX_BINDINGS, MAX_SOURCES},
};

/// What a binding asks for.
pub(super) struct Wanted<'w> {
    names: Vec<&'w str>,
    /// Whether it calls `t()`.
    translates: bool,
    /// The loops around it.
    loops: &'w [LoopDef],
}

impl<'w> Wanted<'w> {
    /// A binding that reads nothing. It still counts as one.
    pub(super) fn nothing() -> Self {
        Wanted {
            names: Vec::new(),
            translates: false,
            loops: &[],
        }
    }

    pub(super) fn expression(expression: &'w Expression, loops: &'w [LoopDef]) -> Self {
        Wanted {
            names: expression.names().collect(),
            translates: expression.translates(),
            loops,
        }
    }

    fn template(template: &'w Template, loops: &'w [LoopDef]) -> Self {
        Wanted {
            names: template.names().collect(),
            translates: template
                .expressions()
                .any(|(_, expression)| expression.translates()),
            loops,
        }
    }

    pub(super) fn code(code: &'w Code, loops: &'w [LoopDef]) -> Self {
        match code {
            Code::Template(template) => Wanted::template(template, loops),
            Code::Expression(expression) => Wanted::expression(expression, loops),
            Code::Broken => Wanted::nothing(),
        }
    }

    /// The names that stand for sources.
    fn source_names(&self) -> impl Iterator<Item = &'w str> {
        self.names
            .iter()
            .copied()
            .filter(|name| matches!(resolve(self.loops.iter(), name), Name::Source))
    }
}

/// Counts the bindings and the sources against the limits.
pub(super) struct Admission {
    pub(super) sources: SourceTable,
    bindings: usize,
    /// Whether a limit was reached. All bindings after it are left out.
    full: bool,
}

impl Admission {
    pub(super) fn new() -> Admission {
        Admission {
            sources: SourceTable::default(),
            bindings: 0,
            full: false,
        }
    }

    /// Admits all of `wanted`, which are at `at`, and returns what each
    /// reads. If they do not all fit, returns `None`, and reports that for
    /// the first time.
    pub(super) fn admit(
        &mut self,
        wanted: &[Wanted<'_>],
        at: Location,
        diagnostics: &mut Diagnostics,
    ) -> Option<Vec<Reads>> {
        if self.full {
            return None;
        }
        if self.bindings + wanted.len() > MAX_BINDINGS
            || self.sources.named_count() + self.new_sources(wanted) > MAX_SOURCES
        {
            self.full = true;
            let message = format!(
                "the document has more than {MAX_BINDINGS} bindings or reads more than {MAX_SOURCES} sources: the bindings from here on are left out"
            );
            diagnostics.push(at, &message);
            return None;
        }
        self.bindings += wanted.len();
        Some(wanted.iter().map(|wanted| self.reads(wanted, at)).collect())
    }

    /// How many sources `wanted` read that no binding before did.
    fn new_sources(&self, wanted: &[Wanted<'_>]) -> usize {
        let mut new: Vec<&str> = Vec::new();
        for name in wanted.iter().flat_map(Wanted::source_names) {
            if self.sources.find(name).is_none() && !new.contains(&name) {
                new.push(name);
            }
        }
        new.len()
    }

    fn reads(&mut self, wanted: &Wanted<'_>, at: Location) -> Reads {
        let mut reads = Reads::default();
        for name in &wanted.names {
            match resolve(wanted.loops.iter(), name) {
                Name::Item(level) => push_new(&mut reads.loops, level),
                Name::Index(_) => {}
                Name::Source => push_new(&mut reads.sources, self.sources.find_or_add(name, at)),
            }
        }
        if wanted.translates {
            reads.sources.push(TRANSLATOR);
        }
        reads
    }
}
