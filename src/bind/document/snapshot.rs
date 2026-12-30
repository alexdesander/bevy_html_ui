//! Copies of loop entries, which tell whether an entry changed.
//!
//! A source only says that something in it changed. To leave the copies of
//! unchanged entries alone, a loop compares each entry with a snapshot. What
//! the snapshots of a document hold is bounded, so an entry gets one only if
//! its size can be told.

use std::borrow::Cow;

use bevy_reflect::{PartialReflect, ReflectRef};
use smol_str::SmolStr;

use crate::limits::MAX_SNAPSHOT_VALUES;

/// What is known about the last value of a loop entry.
#[derive(Default)]
pub(super) enum Snapshot {
    /// There was no value: the entry is new, or the list had none for it.
    #[default]
    Missing,
    /// A copy of the value.
    Kept {
        value: Box<dyn PartialReflect>,
        /// The estimated size of the copy in bytes.
        size: usize,
    },
    /// The value was too big, or of a type whose size is not known. The
    /// entry then counts as changed whenever its list is evaluated again.
    NotKept,
}

impl Snapshot {
    /// Copies `value` if that takes at most `limit` bytes.
    pub(super) fn of(value: Option<&dyn PartialReflect>, limit: usize) -> Snapshot {
        let Some(value) = value else {
            return Snapshot::Missing;
        };
        let Some(size) = size_of_copy(value, limit) else {
            return Snapshot::NotKept;
        };
        match value.to_dynamic() {
            Ok(value) => Snapshot::Kept { value, size },
            Err(_) => Snapshot::NotKept,
        }
    }

    /// The estimated bytes it holds.
    pub(super) fn size(&self) -> usize {
        match self {
            Snapshot::Kept { size, .. } => *size,
            Snapshot::Missing | Snapshot::NotKept => 0,
        }
    }

    /// Whether `value` differs from the last value of the entry.
    /// `list_changed` tells whether the list can have other entries since.
    pub(super) fn differs(&self, value: Option<&dyn PartialReflect>, list_changed: bool) -> bool {
        match (self, value) {
            (Snapshot::Kept { value: last, .. }, Some(value)) => {
                list_changed && value.reflect_partial_eq(&**last) != Some(true)
            }
            (Snapshot::NotKept, Some(_)) => list_changed,
            _ => true,
        }
    }
}

/// The estimated bytes that every value in a copy takes: the boxed value
/// with its table, the names of its fields and its slot in the container.
const BYTES_PER_VALUE: usize = 64;

#[cfg(test)]
thread_local! {
    /// How many values [`size_of_copy`] visited on this thread.
    pub(crate) static SNAPSHOT_STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The estimated bytes that a dynamic copy of `value` holds.
///
/// `None` if they are more than `limit`, if it holds more than
/// [`MAX_SNAPSHOT_VALUES`] values, or if it holds a type that may own memory
/// that cannot be counted. The walk stops as soon as it knows.
fn size_of_copy(value: &dyn PartialReflect, limit: usize) -> Option<usize> {
    let mut size = BYTES_PER_VALUE;
    let mut values = 1;
    let mut stack = vec![value];
    while let Some(value) = stack.pop() {
        #[cfg(test)]
        SNAPSHOT_STEPS.with(|steps| steps.set(steps.get() + 1));
        // The children count before they are pushed, so that the stack stays
        // within the limit too.
        let children = match child_count(value) {
            Some(children) => children,
            None => {
                size = size.saturating_add(std::mem::size_of_val(value) + heap_of_leaf(value)?);
                0
            }
        };
        values += children;
        size = size.saturating_add(children.saturating_mul(BYTES_PER_VALUE));
        if values > MAX_SNAPSHOT_VALUES || size > limit {
            return None;
        }
        push_children(value, &mut stack);
    }
    Some(size)
}

/// How many values `value` is made of. `None` for a leaf.
fn child_count(value: &dyn PartialReflect) -> Option<usize> {
    Some(match value.reflect_ref() {
        ReflectRef::Struct(value) => value.field_len(),
        ReflectRef::TupleStruct(value) => value.field_len(),
        ReflectRef::Tuple(value) => value.field_len(),
        ReflectRef::List(value) => value.len(),
        ReflectRef::Array(value) => value.len(),
        ReflectRef::Map(value) => value.len().saturating_mul(2),
        ReflectRef::Enum(value) => value.field_len(),
        _ => return None,
    })
}

fn push_children<'a>(value: &'a dyn PartialReflect, stack: &mut Vec<&'a dyn PartialReflect>) {
    match value.reflect_ref() {
        ReflectRef::Struct(value) => stack.extend(value.iter_fields().map(|(_, field)| field)),
        ReflectRef::TupleStruct(value) => stack.extend(value.iter_fields()),
        ReflectRef::Tuple(value) => stack.extend(value.iter_fields()),
        ReflectRef::List(value) => stack.extend(value.iter()),
        ReflectRef::Array(value) => stack.extend(value.iter()),
        ReflectRef::Map(value) => stack.extend(value.iter().flat_map(|(key, value)| [key, value])),
        ReflectRef::Enum(value) => stack.extend(value.iter_fields().map(|field| field.value())),
        _ => {}
    }
}

/// The bytes that a copy of the leaf `value` holds on the heap. `None` if its
/// type is not one of those known to hold nothing else there.
fn heap_of_leaf(value: &dyn PartialReflect) -> Option<usize> {
    macro_rules! without_heap {
        ($($type:ty),*) => {
            $(if value.try_downcast_ref::<$type>().is_some() {
                return Some(0);
            })*
        };
    }
    without_heap!(
        bool,
        char,
        u8,
        u16,
        u32,
        u64,
        u128,
        usize,
        i8,
        i16,
        i32,
        i64,
        i128,
        isize,
        f32,
        f64,
        &'static str
    );
    if let Some(text) = value.try_downcast_ref::<String>() {
        return Some(text.len());
    }
    if let Some(text) = value.try_downcast_ref::<Cow<'static, str>>() {
        return Some(match text {
            Cow::Borrowed(_) => 0,
            Cow::Owned(text) => text.len(),
        });
    }
    // The copies of a long `SmolStr` share its text. It counts as if each
    // had its own.
    let text = value.try_downcast_ref::<SmolStr>()?;
    Some(if text.is_heap_allocated() {
        text.len()
    } else {
        0
    })
}
