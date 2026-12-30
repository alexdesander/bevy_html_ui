//! The case directory: groups of cases, and the files beside a case.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// The group of cases that the parser must refuse. It has no fixtures.
pub const ERROR_GROUP: &str = "html-errors";

/// Marker file of a group whose fixtures leave out the boxes.
pub const TREE_ONLY: &str = "tree-only";

/// Marker file of a group that is recorded with classic scrollbars, which
/// take room in the layout.
///
/// Every case with an `.input` file is recorded so too. The tests compare
/// only the groups in `SCROLLED_GROUPS` as layout cases.
pub const SCROLLBARS: &str = "scrollbars";

/// The extensions of the files that belong to the `.html` case of their name:
/// the fixture and the optional files. The picture is not among them.
pub const CASE_FILES: [&str; 5] = ["expected", "props", "selectors", "points", "input"];

/// The groups with a [`SCROLLBARS`] file that [`groups`] lists.
///
/// Their cases have only `scroll` steps. The exceptions are the two picture
/// groups, whose steps the picture test replays in its own way.
const SCROLLED_GROUPS: [&str; 6] = [
    "pictures-scrollbars",
    "pictures-viewport-bars",
    "scroll",
    "scroll-hit",
    "scrollbar-parts",
    "viewport-bars",
];

pub fn cases_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ui/cases")
}

/// The groups of recorded cases that are compared as layout cases, sorted.
///
/// Leaves out the error group and the groups that replay input (`interact`),
/// which have tests of their own.
pub fn groups() -> Vec<String> {
    let mut groups: Vec<String> = fs::read_dir(cases_dir())
        .unwrap()
        .map(|entry| entry.unwrap())
        .filter(|entry| entry.file_type().unwrap().is_dir())
        .filter(|entry| {
            !entry.path().join(SCROLLBARS).exists()
                || SCROLLED_GROUPS
                    .iter()
                    .any(|group| entry.file_name() == *group)
        })
        .map(|entry| entry.file_name().into_string().unwrap())
        .filter(|name| name != ERROR_GROUP)
        .collect();
    groups.sort();
    groups
}

/// The cases of a group, sorted.
pub fn cases(group: &str) -> Vec<PathBuf> {
    html_files(&cases_dir().join(group))
}

/// The `.html` files in `dir`, sorted.
///
/// Leaves out a directory with such a name, which [`layout_problems`]
/// reports.
pub fn html_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = entries(dir);
    files.retain(|path| {
        path.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension == "html")
    });
    files
}

/// What is in `dir`, sorted.
pub(super) fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("{}: {error}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    paths
}

/// The path of a case below the cases directory, as `group/name.html`.
pub fn case_name(case: &Path) -> String {
    let relative = case.strip_prefix(cases_dir()).unwrap();
    // The same on every platform.
    relative.to_string_lossy().replace('\\', "/")
}

/// A message for each file outside a group and each directory inside one:
/// cases are exactly `<dir>/<group>/<name>.html`.
pub fn layout_problems(dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for group in entries(dir) {
        if !group.is_dir() {
            problems.push(format!(
                "{}: a file outside a group; cases go in <group>/<name>.html",
                group.display()
            ));
            continue;
        }
        for path in entries(&group) {
            if path.is_dir() {
                problems.push(format!(
                    "{}: a directory inside a group; groups are one level deep",
                    path.display()
                ));
            }
        }
    }
    problems
}

/// The lines of the file beside `case` with `extension`, trimmed and without
/// the empty ones. A missing file has none.
pub fn sidecar(case: &Path, extension: &str) -> Result<Vec<String>, String> {
    let path = case.with_extension(extension);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

/// The points that the lines of a `.points` file name, each `x y` in CSS px.
pub fn points(lines: &[String]) -> Result<Vec<[f64; 2]>, String> {
    lines
        .iter()
        .map(|line| {
            let numbers: Option<Vec<f64>> = line
                .split_whitespace()
                .map(|number| number.parse().ok())
                .collect();
            match numbers.as_deref() {
                Some(&[x, y]) if x.is_finite() && y.is_finite() => Ok([x, y]),
                _ => Err(format!("`{line}` in a .points file is not `x y`")),
            }
        })
        .collect()
}
