//! The files of the case directory: every case has the files it needs, and
//! every file belongs to a case.

use std::{ffi::OsStr, fs, path::PathBuf};

use bevy_html_ui::html;

use crate::{
    scratch::Scratch,
    ui_common::{
        CASE_FILES, ERROR_GROUP, Fixture, case_name, cases, cases_dir, html_files, image_problems,
        images_dir, input_steps, layout_problems, sidecar,
    },
};

#[test]
fn every_error_case_is_refused_and_has_no_fixture() {
    for case in cases(ERROR_GROUP) {
        let source = fs::read_to_string(&case).unwrap();
        let name = case_name(&case);
        assert!(
            html::parse(&source).is_err(),
            "{name}: bevy_html_ui accepts it"
        );
        assert!(
            !case.with_extension("expected").exists(),
            "{name} has a fixture"
        );
    }
}

#[test]
fn the_cases_directory_holds_only_groups_of_files() {
    let problems = layout_problems(&cases_dir());
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

#[test]
fn a_stray_file_or_a_nested_directory_is_a_layout_problem() {
    let dir = Scratch::new("layout");
    dir.create_dir("group/nested");
    dir.create_dir("group/dir.html");
    dir.write("group/case.html", "");
    dir.write("stray.html", "");
    assert_eq!(
        html_files(&dir.path("group")),
        [dir.path("group/case.html")]
    );
    assert_eq!(
        layout_problems(dir.root()),
        [
            format!(
                "{}: a directory inside a group; groups are one level deep",
                dir.path("group/dir.html").display()
            ),
            format!(
                "{}: a directory inside a group; groups are one level deep",
                dir.path("group/nested").display()
            ),
            format!(
                "{}: a file outside a group; cases go in <group>/<name>.html",
                dir.path("stray.html").display()
            ),
        ]
    );
}

/// The cases of every group. [`groups`](crate::ui_common::groups) leaves out
/// most of those with scrollbars.
pub fn all_cases() -> impl Iterator<Item = PathBuf> {
    fs::read_dir(cases_dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|dir| dir.is_dir())
        .flat_map(|dir| html_files(&dir))
}

#[test]
fn every_fixture_holds_the_steps_of_its_input_file() {
    let mut stale = Vec::new();
    for case in all_cases().filter(|case| case.with_extension("input").exists()) {
        let name = case_name(&case);
        let steps = sidecar(&case, "input").and_then(|lines| input_steps(&lines));
        let recorded = Fixture::of(&case).map(|fixture| {
            fixture
                .steps
                .into_iter()
                .filter_map(|record| record.step)
                .collect::<Vec<_>>()
        });
        match (steps, recorded) {
            (Ok(steps), Ok(recorded)) if steps == recorded => {}
            (Err(error), _) | (_, Err(error)) => stale.push(format!("{name}: {error}")),
            _ => stale.push(format!(
                "{name}: the fixture's steps are not those of the .input file; record it"
            )),
        }
    }
    assert!(stale.is_empty(), "{}", stale.join("\n"));
}

#[test]
fn every_fixture_and_sidecar_has_its_case() {
    let mut orphans = Vec::new();
    for group in fs::read_dir(cases_dir()).unwrap() {
        let group = group.unwrap().path();
        // A stray file is reported by `the_cases_directory_holds_only_groups_of_files`.
        if !group.is_dir() {
            continue;
        }
        for file in fs::read_dir(group).unwrap() {
            let path = file.unwrap().path();
            let recorded = path
                .extension()
                .is_some_and(|extension| CASE_FILES.map(OsStr::new).contains(&extension));
            if recorded && !path.with_extension("html").exists() {
                orphans.push(case_name(&path));
            }
        }
    }
    assert!(
        orphans.is_empty(),
        "files without their .html case: {orphans:?}"
    );
}

#[test]
fn no_image_file_has_the_name_of_a_cases_picture() {
    let problems = image_problems(&cases_dir(), &images_dir());
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));

    let dir = Scratch::new("images");
    dir.create_dir("cases/group");
    dir.create_dir("images");
    for file in [
        "cases/group/a.html",
        "cases/group/b.html",
        "images/b.png",
        "images/c.png",
    ] {
        dir.write(file, "");
    }
    let expected = format!(
        "{}: named as the picture of {}; rename one of them",
        dir.path("images/b.png").display(),
        dir.path("cases/group/b.html").display()
    );
    assert_eq!(
        image_problems(&dir.path("cases"), &dir.path("images")),
        [expected]
    );
}
