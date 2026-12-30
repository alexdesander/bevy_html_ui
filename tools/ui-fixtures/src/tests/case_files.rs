use std::{fs, path::PathBuf};

use crate::{
    case_files::{copy_files, find_cases, orphans},
    shared::{ERROR_GROUP, PICTURES},
    temp_dir::TempDir,
};

#[test]
fn cases_are_found_only_one_level_below_the_cases_directory() {
    let temp = TempDir::new().unwrap();
    for dir in ["a", "b/nested", ERROR_GROUP] {
        fs::create_dir_all(temp.0.join(dir)).unwrap();
    }
    for file in [
        "a/2.html",
        "a/1.html",
        "a/1.css",
        "b/3.html",
        "html-errors/4.html",
    ] {
        fs::write(temp.0.join(file), "").unwrap();
    }
    assert_eq!(
        find_cases(&temp.0).unwrap_err(),
        format!(
            "only <cases dir>/<group>/<file> may be below the cases directory, not: {}",
            temp.0.join("b/nested").display()
        )
    );
    fs::remove_dir(temp.0.join("b/nested")).unwrap();
    assert_eq!(
        find_cases(&temp.0).unwrap(),
        ["a/1.html", "a/2.html", "b/3.html"].map(|file| temp.0.join(file))
    );
    fs::write(temp.0.join("stray.html"), "").unwrap();
    fs::create_dir(temp.0.join("a/nested")).unwrap();
    let error = find_cases(&temp.0).unwrap_err();
    assert!(
        error.ends_with(&format!(
            "{}, {}",
            temp.0.join("a/nested").display(),
            temp.0.join("stray.html").display()
        )),
        "{error}"
    );
}

#[test]
fn a_fixture_or_sidecar_without_its_case_is_an_orphan() {
    let temp = TempDir::new().unwrap();
    let group = temp.0.join("group");
    fs::create_dir(&group).unwrap();
    for file in [
        "a.html",
        "a.expected",
        "a.props",
        "b.expected",
        "c.selectors",
        "d.css",
        "e.points",
        "a.png",
        "f.png",
    ] {
        fs::write(group.join(file), "").unwrap();
    }
    let files =
        |names: &[&str]| -> Vec<PathBuf> { names.iter().map(|name| group.join(name)).collect() };
    let expected = files(&["a.png", "b.expected", "c.selectors", "e.points", "f.png"]);
    assert_eq!(orphans(&temp.0).unwrap(), expected);
    fs::write(group.join(PICTURES), "1x1").unwrap();
    assert_eq!(orphans(&temp.0).unwrap(), expected[1..]);
}

#[test]
fn an_image_file_of_the_name_of_a_picture_or_another_file_is_refused() {
    let temp = TempDir::new().unwrap();
    let [cases, images, to] = ["cases", "images", "to"].map(|name| temp.0.join(name));
    fs::create_dir(&cases).unwrap();
    fs::create_dir(&images).unwrap();
    fs::write(images.join("a.png"), b"a").unwrap();
    fs::write(cases.join("b.html"), b"").unwrap();
    fs::write(cases.join("b.css"), b"").unwrap();
    copy_files(&cases, &images, &to).unwrap();
    for copied in ["a.png", "b.css", "ahem.ttf"] {
        assert!(to.join(copied).is_file(), "{copied}");
    }
    for name in ["b.png", "b.css"] {
        fs::write(images.join(name), b"").unwrap();
        let error = copy_files(&cases, &images, &to).unwrap_err();
        assert!(error.contains("rename one of them"), "{error}");
        fs::remove_file(images.join(name)).unwrap();
    }
}

#[test]
fn each_run_gets_a_new_temporary_directory_that_is_removed_after_it() {
    let first = TempDir::new().unwrap();
    let second = TempDir::new().unwrap();
    assert_ne!(first.0, second.0);
    let path = first.0.clone();
    fs::write(path.join("file"), "x").unwrap();
    drop(first);
    assert!(!path.exists());
}
