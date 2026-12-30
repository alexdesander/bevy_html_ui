//! The elements that the selectors of `.selectors` files match.

use std::path::Path;

use bevy_html_ui::{Dom, css::SelectorList};

use crate::{
    nodes::{node_path, paths_text},
    report::{CaseInGroup, Report, cases_with},
    ui_common::{
        Difference, Fixture, FixtureSelector, Kind, NodePath, case_name, parsed, path_text, sidecar,
    },
};

/// The group whose cases exist for their selectors.
const SELECTOR_GROUP: &str = "selectors";

#[test]
fn every_selector_matches_the_elements_chromium_matched() {
    let mut report = Report::new(Kind::Selector);
    let (mut case_count, mut selector_count) = (0, 0);
    for CaseInGroup { group, case } in cases_with("selectors") {
        if report.add(check_selectors(&case)) && group == SELECTOR_GROUP {
            case_count += 1;
            selector_count += sidecar(&case, "selectors").unwrap().len();
        }
    }
    if case_count < 25 || selector_count < 150 {
        report.failures.push(format!(
            "group {SELECTOR_GROUP} has {case_count} cases with {selector_count} selectors that compare, fewer than 25 with 150"
        ));
    }
    report.finish();
}

/// Compares what each selector of a case matches with what Chromium matched.
///
/// Both sides must reject the same selectors. A difference is reported at the
/// first element that only one side matched. If one side rejects the
/// selector, it is the first element that the other side matched, or `html`.
fn check_selectors(case: &Path) -> Result<Vec<Difference>, String> {
    let name = case_name(case);
    let dom = parsed(case)?.dom;
    let fixture = Fixture::of(case)?;
    let recorded = fixture.selectors.iter().map(|selector| &selector.selector);
    if !recorded.eq(&sidecar(case, "selectors")?) {
        return Err(format!(
            "{name}: the fixture's selectors are not those of the .selectors file; record it"
        ));
    }
    Ok(fixture
        .selectors
        .iter()
        .filter_map(|selector| compare_selector(&name, &dom, selector))
        .collect())
}

fn compare_selector(name: &str, dom: &Dom, recorded: &FixtureSelector) -> Option<Difference> {
    let selector = &recorded.selector;
    let actual = matches(dom, selector);
    let path = match (&recorded.matches, &actual) {
        (None, Err(_)) => return None,
        (Some(expected), Ok(actual)) if expected == actual => return None,
        (Some(expected), Ok(actual)) => first_difference(expected, actual),
        (Some(paths), Err(_)) | (None, Ok(paths)) => {
            paths.first().cloned().unwrap_or_else(|| vec![0])
        }
    };
    let chromium = match &recorded.matches {
        Some(paths) => paths_text(paths, ", "),
        None => "invalid (rejected)".to_owned(),
    };
    let ours = match &actual {
        Ok(paths) => paths_text(paths, ", "),
        Err(error) => format!("invalid ({error})"),
    };
    Some(Difference {
        case: name.to_owned(),
        path: path_text(&path),
        message: format!(
            "{name}: `{selector}` differs (node {}):\n  chromium: {chromium}\n  ours:     {ours}",
            path_text(&path),
        ),
    })
}

/// The elements that `selector` matches in this crate, or why it is invalid.
fn matches(dom: &Dom, selector: &str) -> Result<Vec<NodePath>, String> {
    let list = SelectorList::parse(selector).map_err(|error| error.message)?;
    Ok(dom
        .query_selector_all(dom.root(), &list)
        .into_iter()
        .map(|node| node_path(dom, node))
        .collect())
}

/// The first path in tree order that only one of two different lists has.
fn first_difference(expected: &[NodePath], actual: &[NodePath]) -> NodePath {
    let missing = expected.iter().filter(|path| !actual.contains(path));
    let extra = actual.iter().filter(|path| !expected.contains(path));
    missing.chain(extra).min().unwrap().clone()
}
