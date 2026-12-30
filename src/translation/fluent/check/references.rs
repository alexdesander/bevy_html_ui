//! Checks the references between the patterns of a language.

use std::collections::{HashMap, HashSet};

use super::{Patterns, ReferenceProblem, Report, entry};
use crate::translation::Language;

/// Reports references to nothing, and patterns that refer to themselves,
/// directly or through others.
pub(super) fn check_references(language: &Language, patterns: &Patterns, report: &mut Report) {
    let mut referrers = HashMap::<&str, Vec<&str>>::new();
    for (id, info) in patterns {
        for reference in &info.references {
            if patterns.contains_key(reference) {
                referrers.entry(reference).or_default().push(id);
            } else {
                report.undefined_references.push(ReferenceProblem {
                    language: language.clone(),
                    file: info.file.into(),
                    id: id.clone(),
                    reference: reference.clone(),
                });
            }
        }
    }
    for id in patterns_in_cycles(patterns, &referrers) {
        report.cycles.push(entry(language, patterns[id].file, id));
    }
}

/// The patterns that take part in a cycle, without those that only refer to
/// one.
///
/// Two patterns are in a cycle if each leads to the other. The algorithm of
/// Kosaraju groups such patterns. It is iterative here, as a chain of
/// references can be longer than the stack is deep.
fn patterns_in_cycles<'p>(
    patterns: &'p Patterns,
    referrers: &HashMap<&'p str, Vec<&'p str>>,
) -> Vec<&'p str> {
    let mut in_cycles = Vec::new();
    let mut unassigned: HashSet<&str> = patterns.keys().map(String::as_str).collect();
    for start in referred_first(patterns).into_iter().rev() {
        if !unassigned.remove(start) {
            continue;
        }
        let mut group = vec![start];
        let mut next = 0;
        while next < group.len() {
            if let Some(referrers) = referrers.get(group[next]) {
                group.extend(referrers.iter().copied().filter(|id| unassigned.remove(id)));
            }
            next += 1;
        }
        if group.len() > 1 || patterns[start].references.contains(start) {
            in_cycles.extend(group);
        }
    }
    in_cycles
}

/// All patterns, each after those that a depth-first walk reaches from it.
fn referred_first<'p>(patterns: &'p Patterns) -> Vec<&'p str> {
    let mut seen = HashSet::new();
    let mut order = Vec::new();
    for start in patterns.keys() {
        // Each pattern is pushed again to be added after its references.
        let mut stack = vec![(start.as_str(), false)];
        while let Some((id, is_done)) = stack.pop() {
            if is_done {
                order.push(id);
            } else if seen.insert(id) {
                stack.push((id, true));
                let references = patterns[id].references.iter();
                stack.extend(
                    references
                        .filter(|reference| patterns.contains_key(*reference))
                        .map(|reference| (reference.as_str(), false)),
                );
            }
        }
    }
    order
}
