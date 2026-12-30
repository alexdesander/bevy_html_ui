use fluent_syntax::ast;
use fluent_syntax::parser::{ParserError, parse_runtime};

use self_cell::self_cell;

type Resource<'s> = ast::Resource<&'s str>;

self_cell!(
    pub struct InnerFluentResource {
        owner: String,

        #[covariant]
        dependent: Resource,
    }

    impl {Debug}
);

/// A resource containing a list of localization messages.
///
/// [`FluentResource`] wraps an [`Abstract Syntax Tree`](../fluent_syntax/ast/index.html) produced by the
/// [`parser`](../fluent_syntax/parser/index.html) and provides an access to a list
/// of its entries.
///
/// A good mental model for a resource is a single FTL file, but in the future
/// there's nothing preventing a resource from being stored in a data base,
/// pre-parsed format or in some other structured form.
///
/// # Ownership
///
/// A resource owns the source string and the AST contains references
/// to the slices of the source.
#[derive(Debug)]
pub struct FluentResource(InnerFluentResource);

impl FluentResource {
    /// A fallible constructor of a new [`FluentResource`].
    ///
    /// It takes an encoded `Fluent Translation List` string, parses
    /// it and stores both, the input string and the AST view of it,
    /// for runtime use.
    ///
    /// # Errors
    ///
    /// The method will return the resource irrelevant of parse errors
    /// encountered during parsing of the source, but in case of errors,
    /// the `Err` variant will contain both the structure and a vector
    /// of errors.
    pub fn try_new(source: String) -> Result<Self, (Self, Vec<ParserError>)> {
        let mut errors = None;

        let res = InnerFluentResource::new(source, |source| match parse_runtime(source.as_str()) {
            Ok(ast) => ast,
            Err((mut ast, err)) => {
                errors = Some(err);
                // A failed attribute can appear as separate junk after a partial entry.
                for i in 1..ast.body.len() {
                    let ast::Entry::Junk { content } = ast.body[i] else {
                        continue;
                    };
                    if !content.trim_start_matches(' ').starts_with('.') {
                        continue;
                    }
                    let start = match &ast.body[i - 1] {
                        ast::Entry::Message(m) => m.id.name.as_ptr() as usize,
                        ast::Entry::Term(t) => t.id.name.as_ptr() as usize - 1,
                        _ => continue,
                    } - source.as_ptr() as usize;
                    let end = content.as_ptr() as usize - source.as_ptr() as usize;
                    let entry = &source[start..end];
                    if !entry.lines().any(|line| line.starts_with('#')) {
                        ast.body[i - 1] = ast::Entry::Junk { content: entry };
                    }
                }
                ast
            }
        });

        match errors {
            None => Ok(Self(res)),
            Some(err) => Err((Self(res), err)),
        }
    }

    /// Returns a reference to the source string that was used
    /// to construct the [`FluentResource`].
    pub fn source(&self) -> &str {
        self.0.borrow_owner()
    }

    /// Returns an iterator over [`entries`](fluent_syntax::ast::Entry) of the [`FluentResource`].
    pub fn entries(&self) -> impl Iterator<Item = &ast::Entry<&str>> {
        self.0.borrow_dependent().body.iter()
    }

    /// Returns an [`Entry`](fluent_syntax::ast::Entry) at the
    /// given index out of the [`FluentResource`].
    pub fn get_entry(&self, idx: usize) -> Option<&ast::Entry<&str>> {
        self.0.borrow_dependent().body.get(idx)
    }
}
