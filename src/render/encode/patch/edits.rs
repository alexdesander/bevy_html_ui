//! Finds the items that a change replaces.

use crate::paint::{DisplayList, Item, ListChange, Splice};

/// The items that have to be encoded again, in order and without overlap: the
/// splices of `change`, and each text item whose runs changed.
///
/// `count` is the number of items of the old list. Returns `None` if the
/// change does not fit the two lists.
pub(super) fn edits(change: &ListChange, list: &DisplayList, count: usize) -> Option<Vec<Splice>> {
    let mut edits = change.splices.clone();
    if !change.texts.is_empty() {
        for (index, item) in list.items.iter().enumerate() {
            if let Item::Text { inline, .. } = item
                && change.texts.contains(inline)
                && let Some(old) = old_index(change, index)
            {
                edits.push(Splice {
                    old: old..old + 1,
                    new: index..index + 1,
                });
            }
        }
        edits.sort_by_key(|edit| edit.old.start);
    }
    fits(&edits, count, list.items.len()).then_some(edits)
}

/// Where the item `index` of the new list was in the old one. `None` if a
/// splice added it.
fn old_index(change: &ListChange, index: usize) -> Option<usize> {
    let mut old = index as i64;
    for splice in &change.splices {
        if splice.new.contains(&index) {
            return None;
        }
        if splice.new.end <= index {
            old -= splice.new.len() as i64 - splice.old.len() as i64;
        }
    }
    usize::try_from(old).ok()
}

/// Whether `edits` turn a list of `old_count` items into one of `new_count`:
/// they are in order, and as many items are between them in both lists.
fn fits(edits: &[Splice], old_count: usize, new_count: usize) -> bool {
    let (mut old_end, mut new_end) = (0, 0);
    for Splice { old, new } in edits {
        let in_order = old_end <= old.start
            && old.start <= old.end
            && new_end <= new.start
            && new.start <= new.end;
        if !in_order || old.start - old_end != new.start - new_end {
            return false;
        }
        (old_end, new_end) = (old.end, new.end);
    }
    old_end <= old_count && new_end <= new_count && old_count - old_end == new_count - new_end
}
