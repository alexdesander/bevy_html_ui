//! The elements at the points of `.points` files, and scroll offsets.

use std::path::Path;

use bevy_html_ui::{Document, ElementState, Formatters, Input, MemoryClipboard, ScrollBehavior};

use crate::{
    boxes::BOX_TOLERANCE,
    nodes::{find, node_path, paths_at, paths_text},
    replay::{CONTROL_GROUP, NoSources},
    report::{CaseInGroup, Report, cases_with},
    ui_common::{
        AhemFonts, Difference, Fixture, FixturePoint, InputStep, Kind, ScrollOffset, case_name,
        cases_dir, path_text, points, sidecar, styled_document,
    },
};

/// The group whose cases exist for the elements at their points.
const ORDER_GROUP: &str = "paint";

#[test]
fn every_point_hits_the_elements_chromium_hit_in_its_order() {
    let mut report = Report::new(Kind::Order);
    let (mut case_count, mut point_count) = (0, 0);
    let mut fonts = AhemFonts::new();
    for CaseInGroup { group, case } in cases_with("points") {
        // The replay of these cases compares their points.
        if group == CONTROL_GROUP {
            continue;
        }
        if report.add(check_points(&case, &mut fonts)) && group == ORDER_GROUP {
            case_count += 1;
            point_count += sidecar(&case, "points").unwrap().len();
        }
    }
    if case_count < 40 || point_count < 160 {
        report.failures.push(format!(
            "group {ORDER_GROUP} has {case_count} cases with {point_count} points that compare, fewer than 40 with 160"
        ));
    }
    let case = cases_dir().join("pictures-scrollbars/styled-scrollbar-hovered-and-scrolled.html");
    report.add(check_scrollbar_points(&case, &mut fonts));
    report.finish();
}

/// Compares the elements at each point of a case with those that Chromium
/// found.
///
/// A case with steps, which are all `scroll` steps, is compared again after
/// each, together with its scroll offsets.
fn check_points(case: &Path, fonts: &mut AhemFonts) -> Result<Vec<Difference>, String> {
    let name = case_name(case);
    let fixture = Fixture::of(case)?;
    let listed = points(&sidecar(case, "points")?).map_err(|error| format!("{name}: {error}"))?;
    check_recorded_points(&name, &fixture, &listed)?;

    let mut document = styled_document(case)?;
    document.update(&mut fonts.env());
    let mut differences = Vec::new();
    compare_points(&name, "", &document, &fixture.points, &mut differences)?;
    for record in &fixture.steps {
        let after = match &record.step {
            None => " after the load".to_owned(),
            Some(step) => format!(" after `{step}`"),
        };
        match &record.step {
            None => {}
            Some(InputStep::Scroll { selector, x, y }) => {
                let node = find(&name, &document, selector)?;
                document.scroll_to_with(node, *x, *y, ScrollBehavior::Instant);
                document.update(&mut fonts.env());
            }
            Some(step) => return Err(format!("{name}: `{step}` does not replay here")),
        }
        compare_offsets(&name, &after, &document, &record.offsets, &mut differences);
        compare_points(&name, &after, &document, &record.points, &mut differences)?;
    }
    Ok(differences)
}

/// Fails unless the fixture has exactly the `listed` points, at the start and
/// after each step.
fn check_recorded_points(name: &str, fixture: &Fixture, listed: &[[f64; 2]]) -> Result<(), String> {
    // A fixture is read with this precision.
    let listed: Vec<[f32; 2]> = listed.iter().map(|&[x, y]| [x as f32, y as f32]).collect();
    let after_steps = fixture.steps.iter().map(|step| &step.points);
    for points in std::iter::once(&fixture.points).chain(after_steps) {
        let recorded = points.iter().map(|point| [point.x, point.y]);
        if !recorded.eq(listed.iter().copied()) {
            return Err(format!(
                "{name}: the fixture's points are not those of the .points file; record it"
            ));
        }
    }
    Ok(())
}

/// Compares the elements at the position of each pointer step of a case with
/// scrollbars, and the offsets after the step. Some positions are on the
/// scrollbars.
fn check_scrollbar_points(case: &Path, fonts: &mut AhemFonts) -> Result<Vec<Difference>, String> {
    let name = case_name(case);
    let fixture = Fixture::of(case)?;
    let mut document = styled_document(case)?;
    document.update(&mut fonts.env());
    let mut differences = Vec::new();
    for record in &fixture.steps {
        let Some(step) = &record.step else {
            continue;
        };
        let (x, y) = match *step {
            InputStep::Move { x, y } => (x, y),
            InputStep::Wheel { x, y, dx, dy } => {
                document.handle(
                    Input::Wheel { x, y, dx, dy },
                    &NoSources,
                    &Formatters::new(),
                    &mut MemoryClipboard::default(),
                );
                document.update(&mut fonts.env());
                (x, y)
            }
            _ => return Err(format!("{name}: `{step}` does not replay here")),
        };
        let after = format!(" after `{step}`");
        compare_offsets(&name, &after, &document, &record.offsets, &mut differences);
        let elements = record.at.clone().unwrap_or_default();
        let point = FixturePoint { x, y, elements };
        compare_points(&name, &after, &document, &[point], &mut differences)?;
    }
    Ok(differences)
}

/// Adds a difference for each element whose scroll offset is not the recorded
/// one, up to [`BOX_TOLERANCE`]. `after` says when, for the message.
pub fn compare_offsets(
    name: &str,
    after: &str,
    document: &Document,
    recorded: &[ScrollOffset],
    differences: &mut Vec<Difference>,
) {
    let dom = document.dom();
    for node in dom.descendants(dom.root()) {
        // Chromium's open picker scrolls apart from any element's offset.
        if dom.state(node).contains(ElementState::OPEN) {
            continue;
        }
        let path = node_path(dom, node);
        // A box that is not scrolled has no recorded offset.
        let expected = recorded
            .iter()
            .find(|offset| match &offset.element {
                Some(element) => *element == path,
                None => document.scroller() == Some(node),
            })
            .map_or((0.0, 0.0), |offset| (offset.x, offset.y));
        let actual = document.scroll_offset(node).unwrap_or_default();
        if (expected.0 - actual.0).abs() <= BOX_TOLERANCE
            && (expected.1 - actual.1).abs() <= BOX_TOLERANCE
        {
            continue;
        }
        differences.push(Difference {
            case: name.to_owned(),
            path: path_text(&path),
            message: format!(
                "{name}: the scroll offset of node {}{after} differs:\n  chromium: {} {}\n  ours:     {} {}",
                path_text(&path),
                expected.0,
                expected.1,
                actual.0,
                actual.1
            ),
        });
    }
}

/// Adds a difference for each of `points` where `document` finds other
/// elements than Chromium did. `after` says when, for the message.
///
/// The difference is reported at the first element where the lists part:
/// Chromium's, or this crate's if Chromium's list ends there.
pub fn compare_points(
    name: &str,
    after: &str,
    document: &Document,
    points: &[FixturePoint],
    differences: &mut Vec<Difference>,
) -> Result<(), String> {
    for point in points {
        let expected = &point.elements;
        let actual = paths_at(document, point.x, point.y);
        let topmost = document.hit_test(point.x, point.y);
        let is_consistent = match actual.first() {
            Some(first) => {
                topmost.map(|node| node_path(document.dom(), node)).as_ref() == Some(first)
            }
            // Over the viewport's scrollbars nothing is found, and pointer
            // events go to the root element.
            None => topmost == document.dom().document_element(),
        };
        if !is_consistent {
            return Err(format!(
                "{name}: hit_test at {} {}{after} is not the first of elements_at",
                point.x, point.y
            ));
        }
        if actual == *expected {
            continue;
        }
        let at = expected
            .iter()
            .zip(&actual)
            .position(|(expected, actual)| expected != actual)
            .unwrap_or(expected.len().min(actual.len()));
        let path = expected.get(at).or(actual.get(at));
        let path = path.map_or(String::new(), |path| path_text(path));
        differences.push(Difference {
            case: name.to_owned(),
            message: format!(
                "{name}: the elements at {} {}{after} differ (node {path}):\n  chromium: {}\n  ours:     {}",
                point.x,
                point.y,
                paths_text(expected, " "),
                paths_text(&actual, " ")
            ),
            path,
        });
    }
    Ok(())
}
