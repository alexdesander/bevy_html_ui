//! Records how headless Chromium builds and lays out the UI test cases, as
//! the `.expected` fixtures that the tests of this crate compare against
//! without a browser.
//!
//! `ui-fixtures record <cases dir>` writes the fixtures, and
//! `ui-fixtures check <cases dir>` compares them with new recordings. A case
//! is a file `<cases dir>/<group>/<name>.html`, and no other layout is
//! accepted.
//!
//! # How a case is recorded
//!
//! Each directory of cases is copied into a temporary directory, together
//! with the Ahem font and the images of `tests/ui/images`, so that a case
//! finds the files it links. A script follows the case's `</html>`. It waits
//! until every font of the case has loaded, measures the document during the
//! load event, and leaves the result as JSON.
//!
//! There are two ways to run Chromium:
//!
//! - A plain case is recorded with `--dump-dom`: Chromium prints the document
//!   with the result in it.
//! - A case with an `.input` file, or in a group with a file named
//!   `scrollbars`, is recorded in a [`session`]. The script also logs
//!   the events of the page. After the load and after each step of the input,
//!   the fixture gets what changed.
//!
//! A group with a file named `tree-only` gets fixtures without boxes. One
//! with a file named `pictures` also gets a [`screenshot`] of each case.
//!
//! | Module | What it holds |
//! | --- | --- |
//! | `options` | the command line |
//! | `case_files` | the files of the cases on disk |
//! | `temp_dir` | temporary directories |
//! | `chromium` | starting Chromium |
//! | `page` | the pages that Chromium loads, with `script.js` and `picture.js` |
//! | `session` | a browser that the recorder drives |
//! | `record` | recording one case |
//! | `screenshot` | the picture of a case |
//! | `fixture`, `step_lines`, `values` | the scripts' results as text of a fixture |
//! | `difference` | how a file on disk and a new recording differ |

mod case_files;
#[path = "../../cdp.rs"]
mod cdp;
mod chromium;
mod difference;
mod fixture;
#[path = "../../../src/render/png.rs"]
mod image;
mod options;
mod page;
mod record;
mod screenshot;
mod session;
// The formats of the case files, which the tests of this crate read with the
// same code. Its paths below `CARGO_MANIFEST_DIR` are of no use here, because
// the tool takes the cases directory from its arguments.
#[allow(dead_code)]
#[path = "../../../tests/ui_common/files/mod.rs"]
mod shared;
mod step_lines;
mod temp_dir;
#[cfg(test)]
mod tests;
mod values;

use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use case_files::{IMAGES, copy_files, find_cases, orphans, read, relative};
use chromium::{Visit, chromium_version};
use difference::{first_difference, picture_difference};
use options::Options;
use record::{Recorded, record};
use temp_dir::TempDir;

/// How many browsers run at once.
const BROWSERS: usize = 4;

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("ui-fixtures: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Returns whether every case was recorded and, for `check`, matched.
fn run() -> Result<bool, String> {
    let options = Options::read(std::env::args().skip(1))?;
    let cases = selected_cases(&options)?;
    if !accepted(&cases, options.strict)? {
        return Ok(false);
    }
    let mut ok = !options.check || no_orphans(&options.cases)?;
    for (case, result) in cases.iter().zip(record_all(&cases, &options)?) {
        let problems = match result {
            Ok(recorded) if options.check => compare(case, &recorded),
            Ok(recorded) => save(case, &recorded),
            Err(error) => vec![error],
        };
        for problem in problems {
            eprintln!("{}: {problem}", case.display());
            ok = false;
        }
    }
    Ok(ok)
}

fn selected_cases(options: &Options) -> Result<Vec<PathBuf>, String> {
    let mut cases = find_cases(&options.cases)?;
    if let Some(only) = &options.only {
        cases.retain(|case| {
            let name = relative(case, &options.cases).to_string_lossy();
            name.contains(only.as_str())
        });
    }
    if cases.is_empty() {
        return Err(format!("no cases in {}", options.cases.display()));
    }
    Ok(cases)
}

/// Prints the cases that this crate's parser rejects. Returns whether they
/// can be recorded, which `strict` refuses if there is one.
fn accepted(cases: &[PathBuf], strict: bool) -> Result<bool, String> {
    let mut accepted = true;
    for case in cases {
        let Err(error) = bevy_html_ui::html::parse(&read(case)?) else {
            continue;
        };
        if strict {
            eprintln!("{}: bevy_html_ui rejects it: {error}", case.display());
            accepted = false;
        } else {
            eprintln!(
                "{}: bevy_html_ui rejects it ({error}); recording it anyway",
                case.display()
            );
        }
    }
    Ok(accepted)
}

/// Prints the files below `cases` that belong to no case. Returns whether
/// there are none.
fn no_orphans(cases: &Path) -> Result<bool, String> {
    let orphans = orphans(cases)?;
    for orphan in &orphans {
        let cause = if orphan.with_extension("html").exists() {
            "its group has no `pictures` file"
        } else {
            "there is no .html case for it"
        };
        eprintln!("{}: {cause}", orphan.display());
    }
    Ok(orphans.is_empty())
}

/// Records each of `cases`, with several browsers at once.
fn record_all(
    cases: &[PathBuf],
    options: &Options,
) -> Result<Vec<Result<Recorded, String>>, String> {
    let version = chromium_version(&options.chromium)?;
    let pages = TempDir::new()?;
    // Not in the directory of the pages, where a group could have a
    // browser's name.
    let browsers = TempDir::new()?;
    let mut dirs: Vec<&Path> = cases.iter().filter_map(|case| case.parent()).collect();
    dirs.sort_unstable();
    dirs.dedup();
    for dir in dirs {
        let to = pages.0.join(relative(dir, &options.cases));
        copy_files(dir, Path::new(IMAGES), &to)?;
    }

    let results: Vec<Mutex<Option<Result<Recorded, String>>>> =
        cases.iter().map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        for _ in 0..BROWSERS.min(cases.len()) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(case) = cases.get(index) else { break };
                    let visit = Visit {
                        chromium: &options.chromium,
                        // A short name, because Chromium puts its sockets
                        // below it, and the path of a socket has at most 107
                        // bytes.
                        browser: &browsers.0.join(format!("b{index}")),
                        page: &pages.0.join(relative(case, &options.cases)),
                    };
                    *results[index].lock().unwrap() = Some(record(case, visit, &version));
                }
            });
        }
    });
    Ok(results
        .into_iter()
        .map(|result| result.into_inner().unwrap().expect("every case was run"))
        .collect())
}

/// The differences between the files of `case` and what was recorded.
fn compare(case: &Path, recorded: &Recorded) -> Vec<String> {
    let old = fs::read_to_string(case.with_extension("expected")).unwrap_or_default();
    let mut problems = Vec::from_iter(first_difference(&old, &recorded.fixture));
    if let Some(new) = &recorded.picture {
        problems.extend(match fs::read(case.with_extension("png")) {
            Ok(old) => picture_difference(&old, new),
            Err(_) => Some("no picture".into()),
        });
    }
    problems
}

/// Writes the files of `case`. Returns the errors.
fn save(case: &Path, recorded: &Recorded) -> Vec<String> {
    let write = |extension: &str, bytes: &[u8]| {
        let path = case.with_extension(extension);
        fs::write(&path, bytes)
            .err()
            .map(|error| format!("cannot write {}: {error}", path.display()))
    };
    let mut problems = Vec::from_iter(write("expected", recorded.fixture.as_bytes()));
    if let Some(new) = &recorded.picture {
        problems.extend(write("png", new));
    }
    problems
}
