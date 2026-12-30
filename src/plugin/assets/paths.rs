//! Which file a URL names, and messages that name a file.

use crate::{Diagnostic, Location};
use std::{
    fmt::Display,
    path::{Component, Path, PathBuf},
};
use tracing::warn;

/// `message` with the path of its file in front, as `path:line:column: text`.
///
/// `message` is a [`Diagnostic`] or an [`HtmlError`](crate::html::HtmlError),
/// which start with the line and column.
pub(in crate::plugin) fn located(file: &Path, message: &impl Display) -> String {
    format!("{}:{message}", file.display())
}

/// Like [`resolve_url`], but logs the error, at `location` in `file`.
pub(super) fn resolve_logged(file: &Path, url: &str, location: Location) -> Option<PathBuf> {
    resolve_url(file, url)
        .map_err(|message| warn!("{}", located(file, &Diagnostic { location, message })))
        .ok()
}

/// The path of the file that `url` names, from the asset root.
///
/// `file` is the file that contains the URL. The URL is relative to its folder,
/// or to the asset root if it starts with `/`. The query and the fragment are
/// ignored. Percent escapes are decoded before the path is checked.
///
/// The error says why the URL loads nothing:
///
/// - It has a scheme, or starts with `//`, which would name another host.
/// - It leaves the asset root. This includes a path that has a root of its own
///   after decoding.
/// - A percent escape is invalid, or the bytes are not UTF-8.
/// - It names no file.
pub(in crate::plugin) fn resolve_url(file: &Path, url: &str) -> Result<PathBuf, String> {
    let url = url.trim_ascii();
    if url.is_empty() {
        return Err("an empty URL loads nothing".into());
    }
    if has_scheme(url) || url.starts_with("//") {
        return Err(format!(
            "\"{url}\" is not loaded: only paths within the asset folder are"
        ));
    }
    let part = url.split(['?', '#']).next().unwrap_or_default();
    if part.is_empty() {
        return Err(format!("\"{url}\" names no file"));
    }
    let decoded = percent_decode(part)
        .ok_or_else(|| format!("\"{url}\" has a percent escape that is not valid or not UTF-8"))?;
    let leaves = || format!("\"{url}\" leaves the asset folder: nothing is loaded");
    let (folder, rest) = match decoded.strip_prefix('/') {
        Some(rooted) => (Path::new(""), rooted),
        None => (file.parent().unwrap_or(Path::new("")), decoded.as_str()),
    };
    // An escaped slash or a drive letter gives the rest a root of its own, which
    // would replace the folder.
    if matches!(
        Path::new(rest).components().next(),
        Some(Component::RootDir | Component::Prefix(_))
    ) {
        return Err(leaves());
    }
    // On Windows a colon in a name opens a data stream of another file.
    if cfg!(windows) && rest.contains(':') {
        return Err(format!(
            "\"{url}\" has a colon, which no file name on Windows has"
        ));
    }
    // Joined by `/`, so that a path reads the same on every platform.
    let joined = folder.join(rest);
    let mut names = Vec::new();
    for component in joined.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if names.pop().is_none() {
                    return Err(leaves());
                }
            }
            Component::Normal(name) => names.push(name.to_string_lossy()),
            Component::RootDir | Component::Prefix(_) => return Err(leaves()),
        }
    }
    if names.is_empty() {
        return Err(format!("\"{url}\" names no file"));
    }
    Ok(PathBuf::from(names.join("/")))
}

/// Whether `url` starts with a scheme, such as `https:`.
fn has_scheme(url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    })
}

/// `text` with each `%` and its two hex digits replaced by the byte they name.
///
/// `None` if a `%` has no two hex digits, or if the bytes are not UTF-8.
fn percent_decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%' {
            let digits = std::str::from_utf8(tail.get(..2)?).ok()?;
            if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
                return None;
            }
            bytes.push(u8::from_str_radix(digits, 16).ok()?);
            rest = &tail[2..];
        } else {
            bytes.push(byte);
            rest = tail;
        }
    }
    String::from_utf8(bytes).ok()
}
