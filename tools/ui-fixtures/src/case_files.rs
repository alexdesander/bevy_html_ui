//! The files of the cases on disk: which cases there are, which files belong
//! to no case, and what a page needs beside it.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::shared::{CASE_FILES, ERROR_GROUP, PICTURES};

/// The image files that every case finds beside it.
pub const IMAGES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/ui/images");

/// The `.html` files of `<dir>/<group>/` in a stable order, without those of
/// the error group.
///
/// Fails on a file directly in `dir` and on a directory in a group, because
/// groups are exactly one level deep.
pub fn find_cases(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut cases = Vec::new();
    let mut strays = Vec::new();
    for group in entries(dir)? {
        if !group.is_dir() {
            strays.push(group);
            continue;
        }
        let error_group = group.file_name().is_some_and(|name| name == ERROR_GROUP);
        for path in entries(&group)? {
            if path.is_dir() {
                strays.push(path);
            } else if !error_group && is_html(&path) {
                cases.push(path);
            }
        }
    }
    if strays.is_empty() {
        return Ok(cases);
    }
    let strays: Vec<String> = strays
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    Err(format!(
        "only <cases dir>/<group>/<file> may be below the cases directory, not: {}",
        strays.join(", ")
    ))
}

fn is_html(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "html")
}

/// The paths in `dir`, sorted.
pub fn entries(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .and_then(|entries| {
            entries
                .map(|entry| entry.map(|entry| entry.path()))
                .collect()
        })
        .map_err(|error| format!("{}: {error}", dir.display()))?;
    paths.sort();
    Ok(paths)
}

/// The fixtures, sidecars and pictures below `dir` that have no `.html` case
/// beside them, and the pictures in groups without a `pictures` file.
pub fn orphans(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let mut found = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|error| format!("{}: {error}", dir.display()))?
            .path();
        if path.is_dir() {
            found.extend(orphans(&path)?);
        } else if is_orphan(&path) {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}

fn is_orphan(file: &Path) -> bool {
    let of_case = file.with_extension("html").exists();
    match file.extension().and_then(|extension| extension.to_str()) {
        Some("png") => !of_case || !file.with_file_name(PICTURES).exists(),
        Some(extension) => CASE_FILES.contains(&extension) && !of_case,
        None => false,
    }
}

/// A path that [`find_cases`] found below the cases directory, without it.
pub fn relative<'a>(path: &'a Path, cases: &Path) -> &'a Path {
    path.strip_prefix(cases)
        .expect("a case is below the cases directory")
}

/// Copies what the cases of `from` may link into `to`: the files beside them,
/// the image files in `images` and the Ahem font. The cases themselves are
/// written by [`record`](crate::record::record).
///
/// Fails on an image with the name of another file, and on one with the name
/// of a case, because that is the name of the case's picture.
pub fn copy_files(from: &Path, images: &Path, to: &Path) -> Result<(), String> {
    let io = |error: std::io::Error| {
        format!(
            "cannot copy {} to {}: {error}",
            from.display(),
            to.display()
        )
    };
    fs::create_dir_all(to).map_err(io)?;
    for entry in fs::read_dir(from).map_err(io)? {
        let entry = entry.map_err(io)?;
        let path = entry.path();
        if path.is_file() && !is_html(&path) {
            fs::copy(&path, to.join(entry.file_name())).map_err(io)?;
        }
    }
    for image in entries(images)? {
        let name = image.file_name().unwrap_or_default();
        let case = from.join(name).with_extension("html");
        for taken in [case, from.join(name)] {
            if taken.exists() {
                return Err(format!(
                    "{} clashes with {}: rename one of them",
                    image.display(),
                    taken.display()
                ));
            }
        }
        fs::copy(&image, to.join(name)).map_err(io)?;
    }
    fs::write(to.join("ahem.ttf"), font_test_data::AHEM).map_err(io)
}

pub fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}
