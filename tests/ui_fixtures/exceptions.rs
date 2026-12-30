//! How `ui_common` matches differences with the lines of `exceptions.txt`.

use crate::{
    tree::compare_tree,
    ui_common::{
        Difference, Fixture, Kind, PictureBound, PictureDifference, check_differences,
        check_pictures,
    },
};

/// A difference of the tree at `path` in `html/case.html`.
fn difference(path: &str) -> Difference {
    compare_tree(
        "html/case.html",
        &Fixture::parse("# chromium 1 viewport 800x600\nhtml\n  p\n  p\n").unwrap(),
        "html\n  div\n  div\n",
    )
    .into_iter()
    .find(|difference| difference.path == path)
    .unwrap()
}

#[test]
fn an_excepted_difference_passes() {
    let exceptions = "# comment\n\ntree html/case.html 0/0 — this crate lacks the feature\n";
    assert_eq!(
        check_differences(Kind::Tree, &[difference("0/0")], exceptions),
        Ok(())
    );
}

#[test]
fn a_second_difference_in_an_excepted_case_still_fails() {
    let exceptions = "tree html/case.html 0/0 — this crate lacks the feature\n";
    let error = check_differences(
        Kind::Tree,
        &[difference("0/0"), difference("0/1")],
        exceptions,
    )
    .unwrap_err();
    assert_eq!(error, difference("0/1").message);
}

#[test]
fn a_stale_exception_fails() {
    let exceptions = "tree html/case.html 0/0 — this crate lacks the feature\ntree html/other.html 0/0 — the same\n";
    let error = check_differences(Kind::Tree, &[difference("0/0")], exceptions).unwrap_err();
    assert_eq!(
        error,
        "exceptions.txt line 2: stale exception `tree html/other.html 0/0 — the same`: this crate matches Chromium there"
    );
}

#[test]
fn a_malformed_exception_fails() {
    for line in [
        "tree html/case.html 0/0 this crate lacks the feature",
        "tree html/case.html 0/0 —",
        "tree html/case.html body — a tag is not a path",
        "html/case.html 0/0 — the kind is missing",
    ] {
        // A malformed line fails whatever the caller's kind.
        for kind in Kind::ALL {
            let error = check_differences(kind, &[], line).unwrap_err();
            assert!(
                error.contains("is not `<kind> <case> <element path> — <reason>`"),
                "{error}"
            );
        }
    }
}

#[test]
fn an_exception_of_another_kind_neither_excuses_a_difference_nor_counts_as_stale() {
    let exceptions = "style html/case.html 0/0 — this crate lacks the property\nbox html/other.html 0/1 — the same\n";
    let error = check_differences(Kind::Tree, &[difference("0/0")], exceptions).unwrap_err();
    assert_eq!(error, difference("0/0").message);
    assert_eq!(check_differences(Kind::Tree, &[], exceptions), Ok(()));
}

#[test]
fn an_exception_for_another_node_of_the_case_neither_excuses_nor_passes() {
    let exceptions = "tree html/case.html 0/1/0 — this crate lacks the feature\n";
    let error = check_differences(Kind::Tree, &[difference("0/0")], exceptions).unwrap_err();
    assert_eq!(
        error,
        format!(
            "exceptions.txt line 1: stale exception `tree html/case.html 0/1/0 — this crate lacks the feature`: this crate matches Chromium there\n{}",
            difference("0/0").message
        )
    );
}

#[test]
fn an_exception_of_an_unknown_kind_fails() {
    let exceptions = "layout html/case.html 0/0 — this crate lacks the feature\n";
    for kind in Kind::ALL {
        let error = check_differences(kind, &[], exceptions).unwrap_err();
        assert_eq!(
            error,
            "exceptions.txt line 1: unknown kind `layout` (one of tree, selector, style, box, order, picture)"
        );
    }
}

/// The picture of `pictures/case.html` that differs so much.
fn picture(percent: f64, difference: u8) -> PictureDifference {
    PictureDifference {
        case: "pictures/case.html".to_owned(),
        percent,
        difference,
        message: format!("pictures/case.html: {percent} {difference}"),
    }
}

#[test]
fn a_picture_passes_up_to_the_default_bound_and_not_beyond_it() {
    let PictureBound {
        percent,
        difference,
    } = PictureBound::DEFAULT;
    assert_eq!((percent, difference), (0.5, 96));
    for (picture, passes) in [
        (picture(0.0, 0), true),
        (picture(0.5, 96), true),
        (picture(0.51, 20), false),
        (picture(0.01, 97), false),
    ] {
        let expected = if passes {
            Ok(())
        } else {
            Err(picture.message.clone())
        };
        assert_eq!(check_pictures(&[picture], ""), expected);
    }
}

#[test]
fn a_picture_exception_allows_its_own_bound_and_fails_when_it_is_not_needed() {
    let line = "picture pictures/case.html 1.5/120 — edges";
    assert_eq!(check_pictures(&[picture(1.5, 120)], line), Ok(()));
    for over in [picture(1.6, 20), picture(0.1, 121)] {
        assert_eq!(
            check_pictures(std::slice::from_ref(&over), line),
            Err(over.message.clone())
        );
    }
    let stale =
        |pictures: &[PictureDifference], lines: &str| check_pictures(pictures, lines).unwrap_err();
    assert_eq!(
        stale(&[picture(0.5, 96)], line),
        format!("exceptions.txt line 1: stale exception `{line}`: the picture passes without it")
    );
    assert_eq!(
        stale(&[], line),
        format!(
            "exceptions.txt line 1: stale exception `{line}`: no picture of the case was compared"
        )
    );
    assert_eq!(
        stale(&[picture(1.0, 100)], &format!("{line}\n{line}")),
        format!("exceptions.txt line 2: stale exception `{line}`: another line names the case")
    );
    // A line of another kind excuses no picture, and one of this kind no
    // other difference.
    let tree = "tree pictures/case.html 0/0 — a tree";
    assert_eq!(stale(&[picture(1.0, 100)], tree), picture(1.0, 100).message);
    assert_eq!(check_differences(Kind::Tree, &[], line), Ok(()));
}

#[test]
fn a_picture_exception_excuses_only_its_own_case_and_every_failure_is_reported() {
    let of = |case: &str, percent: f64, difference: u8| PictureDifference {
        case: case.to_owned(),
        message: format!("{case} differs"),
        ..picture(percent, difference)
    };
    let pictures = [
        of("pictures/a.html", 1.0, 100),
        of("pictures/b.html", 0.1, 20),
        of("pictures/c.html", 1.0, 100),
        of("pictures/d.html", 2.0, 100),
    ];
    let lines = "# a comment\n\n\
        picture pictures/c.html 1/100 — c\n\
        picture pictures/d.html 1/100 — d\n\
        picture pictures/e.html 1/100 — e\n\
        picture pictures/b.html 1 — b\n\
        box pictures/a.html 0/1 — another kind";
    assert_eq!(
        check_pictures(&pictures, lines).unwrap_err(),
        "exceptions.txt line 6: `picture pictures/b.html 1 — b` is not `picture <case> <max percent>/<max difference> — <reason>`\n\
         exceptions.txt line 5: stale exception `picture pictures/e.html 1/100 — e`: no picture of the case was compared\n\
         pictures/a.html differs\n\
         pictures/d.html differs"
    );
}

#[test]
fn a_malformed_picture_exception_fails_whatever_the_comparison() {
    for line in [
        "picture pictures/case.html 1.5 — one number",
        "picture pictures/case.html 1.5/256 — out of range",
        "picture pictures/case.html 101/20 — out of range",
        "picture pictures/case.html nan/20 — no number",
        "picture pictures/case.html -1/20 — negative",
        "picture pictures/case.html 1/20 no dash",
        "picture pictures/case.html 1/20 —",
    ] {
        let expected = format!(
            "exceptions.txt line 1: `{line}` is not `picture <case> <max percent>/<max difference> — <reason>`"
        );
        assert_eq!(check_pictures(&[], line), Err(expected.clone()));
        assert_eq!(check_differences(Kind::Box, &[], line), Err(expected));
    }
}
