//! Puts the sheets of a document in cascade order, with the sheets that they
//! import.

use std::sync::Arc;

use super::{Rule, Stylesheet};
use crate::{
    Diagnostic, ImageBase, Location, css::media::MediaQueryList, diagnostic::Diagnostics,
    html::StyleSource, limits::MAX_STYLESHEETS,
};

/// A stylesheet in the cascade of a document.
#[derive(Clone, PartialEq, Debug)]
pub struct SheetEntry {
    /// The parsed sheet.
    pub sheet: Arc<Stylesheet>,
    /// The media query lists that must all match for the sheet to apply: that
    /// of a `media` attribute, and those of the `@import`s that led to it.
    pub conditions: Vec<MediaQueryList>,
    /// What the URLs of its values are relative to.
    pub base: ImageBase,
}

/// A sheet as a [`SheetLoader`] gives it.
#[derive(Clone, PartialEq, Debug)]
pub struct LoadedSheet {
    /// The parsed sheet.
    pub sheet: Arc<Stylesheet>,
    /// The resolved URL of the sheet. It tells sheets apart, and the URLs of
    /// the sheets that this one imports are relative to it.
    pub url: String,
}

/// What gives [`expand_sheets`] the sheet at a URL, or `None` if there is none.
///
/// The first argument is the URL as a `<link>` or an `@import` writes it. The
/// second one is the resolved URL of the importing sheet, as an earlier call
/// returned it. It is `None` for a `<link>` and for an `@import` in a
/// `<style>`, whose URLs are relative to the document.
pub type SheetLoader<'a> = dyn FnMut(&str, Option<&str>) -> Option<LoadedSheet> + 'a;

/// The author stylesheets of a document in cascade order.
///
/// The sheets come in the order of `sources`. The sheets that a sheet imports
/// come before it, depth first. `inline` parses the text of a `<style>`, which
/// starts at the given location.
///
/// An `@import` is ignored if its resolved URL is that of a sheet which led to
/// it. At most [`MAX_STYLESHEETS`] sheets are kept. The diagnostics are those
/// of the `media` attributes, and one for each source whose sheets passed the
/// limit. They are at the locations of their sources.
pub fn expand_sheets(
    sources: &[StyleSource],
    load: &mut SheetLoader<'_>,
    inline: &mut dyn FnMut(&str, Location) -> Arc<Stylesheet>,
) -> (Vec<SheetEntry>, Vec<Diagnostic>) {
    let mut expansion = Expansion {
        load,
        entries: Vec::new(),
        started: 0,
        left_out: false,
        chain: Vec::new(),
    };
    let mut diagnostics = Diagnostics::default();
    for source in sources {
        let (sheet, media, location) = match source {
            StyleSource::Link {
                href,
                media,
                location,
            } => {
                let loaded = (expansion.load)(href, None);
                let sheet = loaded.map(|loaded| (loaded.sheet, Some(loaded.url)));
                (sheet, media, *location)
            }
            StyleSource::Inline {
                css,
                media,
                location,
            } => (Some((inline(css, *location), None)), media, *location),
        };
        let mut conditions = Vec::new();
        if let Some(media) = media {
            let (query, warnings) = MediaQueryList::parse(media, location);
            for warning in warnings {
                diagnostics.push(location, &warning.message);
            }
            conditions.push(query);
        }
        if let Some((sheet, url)) = sheet {
            expansion.expand(sheet, url, conditions);
        }
        if std::mem::take(&mut expansion.left_out) {
            diagnostics.push(
                location,
                &format!(
                    "a document takes at most {MAX_STYLESHEETS} stylesheets: the rest is left out"
                ),
            );
        }
    }
    (expansion.entries, diagnostics.into_vec())
}

/// The state of [`expand_sheets`].
struct Expansion<'a> {
    load: &'a mut SheetLoader<'a>,
    entries: Vec<SheetEntry>,
    /// The number of sheets so far, including those that are being expanded.
    started: usize,
    /// Whether a sheet past [`MAX_STYLESHEETS`] was left out.
    left_out: bool,
    /// The resolved URLs of the sheets that are being expanded, the outermost
    /// first.
    chain: Vec<String>,
}

impl Expansion<'_> {
    /// Adds the sheets that `sheet` imports, and then `sheet`. `url` is its
    /// resolved URL, or `None` for a `<style>`.
    fn expand(
        &mut self,
        sheet: Arc<Stylesheet>,
        url: Option<String>,
        conditions: Vec<MediaQueryList>,
    ) {
        if self.started >= MAX_STYLESHEETS {
            self.left_out = true;
            return;
        }
        self.started += 1;
        let pushed = url.is_some();
        let base = match &url {
            Some(url) => ImageBase::Sheet(url.as_str().into()),
            None => ImageBase::Document,
        };
        self.chain.extend(url.clone());
        for rule in &sheet.rules {
            let Rule::Import(import) = rule else {
                continue;
            };
            if let Some(imported) = (self.load)(&import.url, url.as_deref())
                && !self.chain.contains(&imported.url)
            {
                let mut conditions = conditions.clone();
                conditions.push(import.query.clone());
                self.expand(imported.sheet, Some(imported.url), conditions);
            }
        }
        if pushed {
            self.chain.pop();
        }
        self.entries.push(SheetEntry {
            sheet,
            conditions,
            base,
        });
    }
}
