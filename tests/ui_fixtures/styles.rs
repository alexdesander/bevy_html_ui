//! The computed values that `.props` files name.

use std::path::Path;

use bevy_html_ui::{
    css::{PropertyId, PseudoElement},
    dump,
};

use crate::{
    nodes::{SameNode, read_back, same_nodes},
    report::{CaseInGroup, Report, cases_with},
    ui_common::{AhemFonts, Difference, Fixture, Kind, case_name, sidecar, styled_document},
};

/// The group whose cases exist for their computed styles.
const STYLE_GROUP: &str = "cascade";

#[test]
fn every_computed_style_equals_chromiums() {
    let mut report = Report::new(Kind::Style);
    let mut fonts = AhemFonts::new();
    let mut case_count = 0;
    for CaseInGroup { group, case } in cases_with("props") {
        if report.add(check_styles(&case, &mut fonts)) && group == STYLE_GROUP {
            case_count += 1;
        }
    }
    if case_count < 30 {
        report.failures.push(format!(
            "group {STYLE_GROUP} has {case_count} cases with computed styles that compare, fewer than 30"
        ));
    }
    report.finish();
}

/// Compares the listed computed values of every element with Chromium's.
fn check_styles(case: &Path, fonts: &mut AhemFonts) -> Result<Vec<Difference>, String> {
    let name = case_name(case);
    let fixture = Fixture::of(case)?;
    let listed = ListedProperties::of(case, &name)?;
    for node in &fixture.nodes {
        let recorded = node.props.iter().map(|(name, _)| name);
        if !node.is_text() && !recorded.eq(&listed.names) {
            return Err(format!(
                "{name}: the fixture's properties are not those of the .props file; record it"
            ));
        }
    }
    let mut document = styled_document(case)?;
    // Some values follow from the boxes.
    document.update_layout(&mut fonts.env());
    let dump = read_back(&name, &dump::styles(&document, &listed.properties))?;
    Ok(same_nodes(&fixture, &dump)
        .filter(|node| node.actual.props != node.expected.props)
        .map(|node| style_difference(&name, &fixture, node))
        .collect())
}

fn style_difference(name: &str, fixture: &Fixture, node: SameNode) -> Difference {
    let values: Vec<String> = node
        .expected
        .props
        .iter()
        .zip(&node.actual.props)
        .filter(|(expected, actual)| expected != actual)
        .map(|((property, expected), (_, actual))| {
            format!("  {property}: chromium {expected}, ours {actual}")
        })
        .collect();
    Difference {
        case: name.to_owned(),
        message: format!(
            "{name}: line {} of the fixture (node {} {}) differs:\n{}",
            fixture.line_number(node.index),
            node.path,
            node.expected.line,
            values.join("\n")
        ),
        path: node.path,
    }
}

/// The content of a `.props` file.
#[derive(Default)]
pub struct ListedProperties {
    /// The lines, such as `opacity` or `::before color`.
    pub names: Vec<String>,
    /// What they name, as `dump::styles` takes it.
    pub properties: Vec<(Option<PseudoElement>, PropertyId)>,
}

impl ListedProperties {
    /// The properties of `case`, whose name is `name`.
    pub fn of(case: &Path, name: &str) -> Result<ListedProperties, String> {
        let names = sidecar(case, "props")?;
        let properties = names
            .iter()
            .map(|line| {
                read_property(line)
                    .ok_or_else(|| format!("{name}: bevy_html_ui has no property `{line}`"))
            })
            .collect::<Result<_, _>>()?;
        Ok(ListedProperties { names, properties })
    }
}

fn read_property(line: &str) -> Option<(Option<PseudoElement>, PropertyId)> {
    let (pseudo, property) = match line.split_once(' ') {
        Some((pseudo, property)) => {
            let mut known = PseudoElement::ALL.into_iter();
            (
                Some(known.find(|known| known.as_str() == pseudo)?),
                property,
            )
        }
        None => (None, line),
    };
    Some((pseudo, PropertyId::from_name(property)?))
}
