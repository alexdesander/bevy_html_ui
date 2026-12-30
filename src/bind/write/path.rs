//! Walks the path of a write into reflected data.
//!
//! Every step exists twice, once to read and once to change the data.

use std::{any::TypeId, borrow::Cow};

use bevy_reflect::{PartialReflect, ReflectMut, ReflectRef, map::Map};
use smol_str::SmolStr;

use super::{Key, Step, WriteError, WriteErrorKind};
use crate::bind::reflect::is_option;

/// The value at `path` below `value`.
pub(super) fn walk<'a>(
    mut value: &'a dyn PartialReflect,
    path: &[Step],
) -> Result<&'a dyn PartialReflect, WriteError> {
    for step in path {
        value = unwrap_option(value)?;
        value = match step {
            Step::Field(name) => {
                field(value, name).ok_or_else(|| missing(value, &format!("field `{name}`")))?
            }
            Step::Index(key) => {
                entry(value, key).ok_or_else(|| missing(value, &format!("entry {key}")))?
            }
        };
    }
    Ok(value)
}

/// The value at `path` below `value`, to change it.
pub(super) fn walk_mut<'a>(
    mut value: &'a mut dyn PartialReflect,
    path: &[Step],
) -> Result<&'a mut dyn PartialReflect, WriteError> {
    // The read-only walk reports what is wrong with the path. After it, the
    // walk below finds every step.
    walk(value, path)?;
    for step in path {
        value = unwrap_option_mut(value)?;
        value = match step {
            Step::Field(name) => field_mut(value, name),
            Step::Index(key) => entry_mut(value, key),
        }
        .ok_or_else(|| WriteError::new(WriteErrorKind::Path, "the path changed"))?;
    }
    Ok(value)
}

fn missing(value: &dyn PartialReflect, what: &str) -> WriteError {
    WriteError::new(
        WriteErrorKind::Path,
        format!("{} has no {what}", value.reflect_type_path()),
    )
}

fn null() -> WriteError {
    WriteError::new(WriteErrorKind::Path, "the path passes through null")
}

/// The content of an `Option`, also a nested one. Any other value is itself.
fn unwrap_option(mut value: &dyn PartialReflect) -> Result<&dyn PartialReflect, WriteError> {
    while is_option(value.reflect_type_path()) {
        value = match value.reflect_ref() {
            ReflectRef::Enum(option) => option.field_at(0).ok_or_else(null)?,
            _ => return Err(null()),
        };
    }
    Ok(value)
}

fn unwrap_option_mut(
    mut value: &mut dyn PartialReflect,
) -> Result<&mut dyn PartialReflect, WriteError> {
    while is_option(value.reflect_type_path()) {
        value = match value.reflect_mut() {
            ReflectMut::Enum(option) => option.field_at_mut(0).ok_or_else(null)?,
            _ => return Err(null()),
        };
    }
    Ok(value)
}

fn field<'a>(value: &'a dyn PartialReflect, name: &str) -> Option<&'a dyn PartialReflect> {
    let index = name.parse::<usize>().ok();
    match value.reflect_ref() {
        ReflectRef::Struct(value) => value.field(name),
        ReflectRef::TupleStruct(value) => value.field(index?),
        ReflectRef::Tuple(value) => value.field(index?),
        ReflectRef::Enum(value) => match index {
            Some(index) => value.field_at(index),
            None => value.field(name),
        },
        _ => None,
    }
}

fn field_mut<'a>(
    value: &'a mut dyn PartialReflect,
    name: &str,
) -> Option<&'a mut dyn PartialReflect> {
    let index = name.parse::<usize>().ok();
    match value.reflect_mut() {
        ReflectMut::Struct(value) => value.field_mut(name),
        ReflectMut::TupleStruct(value) => value.field_mut(index?),
        ReflectMut::Tuple(value) => value.field_mut(index?),
        ReflectMut::Enum(value) => match index {
            Some(index) => value.field_at_mut(index),
            None => value.field_mut(name),
        },
        _ => None,
    }
}

fn entry<'a>(value: &'a dyn PartialReflect, key: &Key) -> Option<&'a dyn PartialReflect> {
    match value.reflect_ref() {
        ReflectRef::List(list) => list.get(key.as_index()?),
        ReflectRef::Array(array) => array.get(key.as_index()?),
        ReflectRef::Map(map) => map.get(&*key.of_map(map)?),
        _ => None,
    }
}

fn entry_mut<'a>(
    value: &'a mut dyn PartialReflect,
    key: &Key,
) -> Option<&'a mut dyn PartialReflect> {
    match value.reflect_mut() {
        ReflectMut::List(list) => list.get_mut(key.as_index()?),
        ReflectMut::Array(array) => array.get_mut(key.as_index()?),
        ReflectMut::Map(map) => {
            let key = key.of_map(map)?;
            map.get_mut(&*key)
        }
        _ => None,
    }
}

impl Key {
    fn as_index(&self) -> Option<usize> {
        match self {
            Key::Integer(index) => usize::try_from(*index).ok(),
            Key::Text(_) => None,
        }
    }

    /// The key as a value of the key type of `map`, if that is a text or an
    /// integer type that can hold it.
    fn of_map(&self, map: &dyn Map) -> Option<Box<dyn PartialReflect>> {
        let key_type = map.get_represented_map_info()?.key_ty().id();
        match self {
            Key::Text(text) => text_of_type(text, key_type),
            Key::Integer(integer) => integer_of_type(*integer, key_type),
        }
    }
}

fn text_of_type(text: &str, id: TypeId) -> Option<Box<dyn PartialReflect>> {
    if id == TypeId::of::<String>() {
        return Some(Box::new(text.to_owned()));
    }
    if id == TypeId::of::<SmolStr>() {
        return Some(Box::new(SmolStr::new(text)));
    }
    if id == TypeId::of::<Cow<'static, str>>() {
        return Some(Box::new(Cow::<'static, str>::Owned(text.to_owned())));
    }
    None
}

fn integer_of_type(integer: i128, id: TypeId) -> Option<Box<dyn PartialReflect>> {
    macro_rules! try_types {
        ($($type:ty),*) => {
            $(if id == TypeId::of::<$type>() {
                return <$type>::try_from(integer).ok().map(|integer| Box::new(integer) as _);
            })*
        };
    }
    try_types!(
        i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
    );
    None
}
