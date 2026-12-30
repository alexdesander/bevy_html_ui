//! Reads data that `bevy_reflect` describes: numbers and texts, the entries
//! of lists and maps, and what kind of data a message names.

use std::{any::TypeId, borrow::Cow};

use bevy_reflect::{
    PartialReflect, ReflectRef,
    array::Array,
    enums::{Enum, VariantInfo},
    list::List,
    map::Map,
};
use smol_str::SmolStr;

use super::{EvalError, Number, Value, value::strictly_equal};

/// Whether `type_path` is that of an [`Option`].
pub(super) fn is_option(type_path: &str) -> bool {
    type_path.starts_with("core::option::Option<")
}

/// The number that `value` is, if it is of a number type.
pub(super) fn number(value: &dyn PartialReflect) -> Option<Number> {
    macro_rules! integers {
        ($from:ident: $($type:ty),*) => {
            $(if let Some(&number) = value.try_downcast_ref::<$type>() {
                return Some(Number::$from(number as _));
            })*
        };
    }
    integers!(from_i128: i8, i16, i32, i64, i128, isize);
    integers!(from_u128: u8, u16, u32, u64, u128, usize);
    if let Some(&number) = value.try_downcast_ref::<f32>() {
        return Some(Number::from_f32(number));
    }
    value
        .try_downcast_ref::<f64>()
        .map(|&number| Number::from_f64(number))
}

/// The text that `value` is, if it is of a text type.
pub(super) fn string(value: &dyn PartialReflect) -> Option<&str> {
    if let Some(string) = value.try_downcast_ref::<String>() {
        return Some(string);
    }
    if let Some(string) = value.try_downcast_ref::<SmolStr>() {
        return Some(string);
    }
    if let Some(string) = value.try_downcast_ref::<&'static str>() {
        return Some(string);
    }
    value
        .try_downcast_ref::<Cow<'static, str>>()
        .map(|string| &**string)
}

/// A list or an array.
#[derive(Clone, Copy)]
pub(super) enum Sequence<'a> {
    List(&'a dyn List),
    Array(&'a dyn Array),
}

impl<'a> Sequence<'a> {
    pub(super) fn of(data: &'a dyn PartialReflect) -> Option<Sequence<'a>> {
        match data.reflect_ref() {
            ReflectRef::List(list) => Some(Sequence::List(list)),
            ReflectRef::Array(array) => Some(Sequence::Array(array)),
            _ => None,
        }
    }

    pub(super) fn len(self) -> usize {
        match self {
            Sequence::List(list) => list.len(),
            Sequence::Array(array) => array.len(),
        }
    }

    pub(super) fn get(self, index: usize) -> Option<&'a dyn PartialReflect> {
        match self {
            Sequence::List(list) => list.get(index),
            Sequence::Array(array) => array.get(index),
        }
    }
}

/// Whether some variant of the enum of `value` has the field `name`. `index`
/// is the name as a number, if it is one.
pub(super) fn any_variant_has(value: &dyn Enum, name: &str, index: Option<usize>) -> bool {
    let Some(info) = value.get_represented_enum_info() else {
        return false;
    };
    info.iter().any(|variant| match variant {
        VariantInfo::Struct(variant) => variant.field(name).is_some(),
        VariantInfo::Tuple(variant) => index.is_some_and(|index| index < variant.field_len()),
        VariantInfo::Unit(_) => false,
    })
}

/// The value at `key` in `map`.
///
/// It is looked up directly if the map has text or integer keys. For other
/// key types, such as an enum, `key` is compared with the value that every
/// key reads as.
pub(super) fn map_get<'a>(
    map: &'a dyn Map,
    key: &Value<'_>,
) -> Result<Option<&'a dyn PartialReflect>, EvalError> {
    let key_type = map
        .get_represented_map_info()
        .map(|info| info.key_ty().id());
    match key {
        Value::String(string) => {
            // Only a key of the map's own type is built, as each costs an
            // allocation.
            if key_type == Some(TypeId::of::<String>()) {
                return Ok(map.get(&string.to_string()));
            }
            if key_type == Some(TypeId::of::<SmolStr>()) {
                return Ok(map.get(&SmolStr::new(string)));
            }
            if key_type == Some(TypeId::of::<Cow<'static, str>>()) {
                return Ok(map.get(&Cow::<'static, str>::Owned(string.to_string())));
            }
        }
        Value::Number(number) => {
            if let Some(found) = number
                .integer()
                .and_then(|integer| map_get_integer(map, integer))
            {
                return Ok(Some(found));
            }
            if key_type.is_some_and(is_integer) {
                return Ok(None);
            }
        }
        _ => {
            return Err(EvalError::wrong_type(format!(
                "a map is indexed by a string or an integer, not {}",
                key.describe()
            )));
        }
    }
    Ok(map
        .iter()
        .find(|(candidate, _)| strictly_equal(&Value::from_reflect(*candidate), key) == Ok(true))
        .map(|(_, value)| value))
}

/// The value at the integer `key`, of whatever integer type the keys are.
fn map_get_integer(map: &dyn Map, key: i128) -> Option<&dyn PartialReflect> {
    macro_rules! as_types {
        ($($type:ty),*) => {
            $(if let Some(found) = <$type>::try_from(key).ok().and_then(|key| map.get(&key)) {
                return Some(found);
            })*
        };
    }
    as_types!(
        i128, i8, i16, i32, i64, isize, u8, u16, u32, u64, u128, usize
    );
    None
}

fn is_integer(id: TypeId) -> bool {
    macro_rules! is_one_of {
        ($($type:ty),*) => {
            $(id == TypeId::of::<$type>())||*
        };
    }
    is_one_of!(
        i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
    )
}

/// What kind of data `data` is, for messages.
pub(super) fn describe(data: &dyn PartialReflect) -> &'static str {
    match data.reflect_ref() {
        ReflectRef::Struct(_) => "a struct",
        ReflectRef::TupleStruct(_) => "a tuple struct",
        ReflectRef::Tuple(_) => "a tuple",
        ReflectRef::List(_) => "a list",
        ReflectRef::Array(_) => "an array",
        ReflectRef::Map(_) => "a map",
        ReflectRef::Set(_) => "a set",
        ReflectRef::Enum(_) => "an enum with fields",
        _ => "an opaque value",
    }
}
