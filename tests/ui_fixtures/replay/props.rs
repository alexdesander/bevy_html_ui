//! Comparing the computed values of the `.props` file.

use bevy_html_ui::{Document, dump};

use super::Replay;
use crate::{
    nodes::read_back,
    styles::ListedProperties,
    ui_common::{StepRecord, path_text},
};

impl Replay<'_> {
    pub(super) fn compare_props(&mut self, step: &str, record: &StepRecord) -> Result<(), String> {
        let found = compare_step_props(&self.name, step, &self.document, &self.listed, record)?;
        self.differences.extend(found);
        Ok(())
    }
}

/// Compares the `listed` computed values of every element with those recorded
/// after `step`. Returns a message for each that differs, or an error if the
/// recording has not exactly these properties.
pub(super) fn compare_step_props(
    name: &str,
    step: &str,
    document: &Document,
    listed: &ListedProperties,
    record: &StepRecord,
) -> Result<Vec<String>, String> {
    let stale = || {
        format!(
            "{name}: the fixture's properties after `{step}` are not those of the .props file; record it"
        )
    };
    if listed.names.is_empty() != record.props.is_empty() {
        return Err(stale());
    }
    if listed.names.is_empty() {
        return Ok(Vec::new());
    }
    let dump = read_back(name, &dump::styles(document, &listed.properties))?;
    let paths = dump.paths();
    let mut differences = Vec::new();
    // The values are recorded element by element.
    for props in record.props.chunks(listed.names.len()) {
        let element = &props[0].element;
        if !props.iter().map(|prop| &prop.name).eq(&listed.names)
            || props.iter().any(|prop| prop.element != *element)
        {
            return Err(stale());
        }
        let Ok(index) = paths.binary_search(element) else {
            differences.push(format!(
                "{name}: after `{step}` bevy_html_ui has no element {}",
                path_text(element)
            ));
            continue;
        };
        for (expected, (_, actual)) in props.iter().zip(&dump.nodes[index].props) {
            if expected.value != *actual {
                differences.push(format!(
                    "{name}: after `{step}` {} of node {} differs:\n  chromium: {}\n  ours:     {actual}",
                    expected.name,
                    path_text(element),
                    expected.value
                ));
            }
        }
    }
    Ok(differences)
}
