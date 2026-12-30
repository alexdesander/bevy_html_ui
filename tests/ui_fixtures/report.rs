//! Collects what a comparison found over its cases.

use std::path::PathBuf;

use crate::ui_common::{Difference, Kind, cases, check_differences, exceptions, groups};

/// What the comparison `kind` found.
pub struct Report {
    kind: Kind,
    /// Why a case could not be compared, or what a group lacks.
    pub failures: Vec<String>,
    differences: Vec<Difference>,
}

impl Report {
    pub fn new(kind: Kind) -> Report {
        Report {
            kind,
            failures: Vec::new(),
            differences: Vec::new(),
        }
    }

    /// Adds the result of one case. Returns whether the case was compared.
    pub fn add(&mut self, checked: Result<Vec<Difference>, String>) -> bool {
        match checked {
            Ok(found) => {
                self.differences.extend(found);
                true
            }
            Err(failure) => {
                self.failures.push(failure);
                false
            }
        }
    }

    /// Panics if there is a failure, or if `exceptions.txt` does not name
    /// exactly the differences.
    pub fn finish(mut self) {
        if let Err(failure) = check_differences(self.kind, &self.differences, &exceptions()) {
            self.failures.push(failure);
        }
        assert!(
            self.failures.is_empty(),
            "\n{}\n\nA difference bevy_html_ui keeps needs a line `{} <case> <node> — <reason>` in tests/ui/exceptions.txt (see tests/ui/README.md).",
            self.failures.join("\n"),
            self.kind.name()
        );
    }
}

/// The cases that have a file with `extension` beside them.
pub fn cases_with(extension: &str) -> Vec<CaseInGroup> {
    let mut found = Vec::new();
    for group in groups() {
        for case in cases(&group) {
            if case.with_extension(extension).exists() {
                found.push(CaseInGroup {
                    group: group.clone(),
                    case,
                });
            }
        }
    }
    found
}

pub struct CaseInGroup {
    pub group: String,
    pub case: PathBuf,
}
